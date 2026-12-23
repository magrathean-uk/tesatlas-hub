// SPDX-License-Identifier: AGPL-3.0-only

//! The encrypted temporary copy for catalogues above the in-memory cap
//! (M06-T07, DEC-079).
//!
//! A catalogue larger than [`super::encrypted_backup::MAX_CATALOGUE_IMAGE_BYTES`]
//! cannot be copied, sealed and serialised in memory within the Hub's 1 GiB
//! peak, so it is copied into a private scratch volume whose blocks are
//! encrypted on disk: a sparse disk image with AES-256 encryption, created
//! and attached with a passphrase that exists only in this process (random,
//! handed to `hdiutil` on standard input, never stored), attached without
//! browsing (no Finder, no Spotlight) and owned by the Hub's user with its
//! root at mode 0700. SQLite reads and writes plain pages through the
//! attached volume; the disk only ever holds the image's encrypted blocks. The
//! volume is detached and the image removed when the run ends, also when a
//! stopping signal ends it: the signal cancels the run and the run unwinds
//! ([`super::stopped_run`]). A run killed outright cannot detach. Its key died
//! with it, but a volume stays attached without the process that attached it,
//! so its content stays readable to this user under `/Volumes` until the next
//! run or service start detaches and removes it, guided by a lock that a live
//! run holds for as long as its scratch exists, or until the Mac restarts.
//!
//! The folder that holds the scratch is the one admitted for the run, held
//! open from its admission (M06-T21): the sweep, the private folder, its lock
//! and mount record, and their removal are relative to that descriptor, and
//! hdiutil reaches the image through the held folder's identity path
//! (`/.vol/<device>/<inode>`), so a folder renamed or replaced by a link
//! after its admission is never followed.
//!
//! Linux has no unprivileged encrypted volume, and the crate forbids the
//! unsafe code a page-encrypting SQLite VFS would need (H8 design note), so
//! there the working copy is a confined plaintext folder instead: made 0700 by
//! the Hub's user in an admitted scratch folder on the same filesystem as the
//! live data directory (the run refuses any other), its files pre-created 0600
//! through the held descriptor (O_EXCL, no links followed), the copy unlinked
//! once the sealed file is built and the sealed file once it is open for
//! streaming. Only the pre-creation and the open of the sealed file go through
//! the held folder itself (`/proc/self/fd/<fd>`). SQLite resolves that path
//! to the folder's current textual path before it opens its files, so the
//! database opens rest on the folder being 0700 and owned by the Hub's user
//! (nobody else can rename or replace anything inside its private parent),
//! not on the held descriptor. Drop empties and removes it on every error path; a
//! killed run's folder (its lock gone with the process) is emptied and removed
//! by the next run's sweep and by [`sweep_location`] when the service starts.
//! Its live data and this copy share a filesystem, an owner and a mode, so the
//! copy adds no reader and no device the live catalogue does not already have.
//!
//! Other platforms refuse a catalogue above the cap.
#![cfg_attr(not(target_os = "macos"), allow(unused_imports))]
#![cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::{
        fd::OwnedFd,
        unix::fs::{MetadataExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, SystemTime},
};

use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, fstat, mkdirat, openat, statat, unlinkat};
use uuid::Uuid;
use zeroize::Zeroizing;

use super::{
    DataRecoveryError, PRIVATE_DIRECTORY_MODE, backup_admission::AdmittedDirectory, invalid,
    io_error,
};

/// The private folder of one scratch volume in the user's temporary
/// directory: the image, the lock and the mount record.
const SCRATCH_PREFIX: &str = "teslatlas-hub-backup-scratch-"; // rename:keep
const VOLUME_PREFIX: &str = "TeslatlasHubBackupScratch-"; // rename:keep
const IMAGE_NAME: &str = "scratch.sparseimage";
const LOCK_NAME: &str = "lock";
const MOUNT_RECORD: &str = "mount";
/// Written, with the volume's name, before hdiutil attaches anything: a stop
/// between the attach and the mount record still leaves this behind, so the
/// next start can find and detach the volume (#216).
const ATTACH_INTENT: &str = "attach-intent";
#[cfg(target_os = "macos")]
const HDIUTIL: &str = "/usr/bin/hdiutil";
/// A scratch folder without a lock is someone's run starting up, unless it is
/// this old.
const ORPHAN_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// One attached encrypted scratch volume.
pub(super) struct EncryptedScratch {
    /// The approved folder, held open since its admission (M06-T21).
    parent: OwnedFd,
    /// The private folder's name in `parent`, and the folder, held open.
    name: String,
    folder: OwnedFd,
    /// The private folder's path when it was made, for messages and tests;
    /// nothing is reached through it.
    root: PathBuf,
    /// Empty until the volume is attached.
    mount: PathBuf,
    /// Held (exclusively locked) for the scratch's whole life.
    lock: Option<File>,
}

impl EncryptedScratch {
    /// Create and attach a scratch volume that can hold `capacity_bytes` in
    /// the user's temporary folder. Stale scratch volumes of killed runs are
    /// removed first.
    #[cfg(all(test, target_os = "macos"))]
    pub(super) fn create(capacity_bytes: u64) -> Result<Self, DataRecoveryError> {
        Self::create_at(std::env::temp_dir(), capacity_bytes)
    }

    /// [`Self::create`] in `path`.
    #[cfg(test)]
    pub(super) fn create_at(path: PathBuf, capacity_bytes: u64) -> Result<Self, DataRecoveryError> {
        let fd = rustix::fs::open(
            &path,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(at_error("opening the temporary folder", &path))?;
        let parent = AdmittedDirectory {
            fd,
            path,
            trust: super::backup_admission::VolumeTrust::Posix,
        };
        Self::create_in(&parent, capacity_bytes)
    }

    /// [`Self::create`] in `parent`, the run's admitted scratch location
    /// (M06-T21), through its held descriptor; stale scratch volumes of
    /// killed runs there go first.
    pub(super) fn create_in(
        parent: &AdmittedDirectory,
        capacity_bytes: u64,
    ) -> Result<Self, DataRecoveryError> {
        let held = parent
            .fd
            .try_clone()
            .map_err(|source| io_error("holding the backup scratch folder", &parent.path, source))?;
        sweep_stale(&held);
        create(held, &parent.path, capacity_bytes)
    }

    /// A path inside the attached volume (macOS) or the private working
    /// folder (Linux).
    pub(super) fn path(&self, name: &str) -> PathBuf {
        self.mount.join(name)
    }

    /// Create the empty database file `name` readable and writable by its
    /// owner only, before SQLite opens it: SQLite gives a database it creates
    /// the process's default mode, and its journals take the database's mode.
    /// On the Mac the volume is private as a whole.
    pub(super) fn create_private_file(&self, name: &str) -> Result<(), DataRecoveryError> {
        #[cfg(target_os = "linux")]
        {
            let file = openat(
                &self.folder,
                name,
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::RUSR | Mode::WUSR,
            )
            .map_err(at_error("creating a backup scratch file", &self.root.join(name)))?;
            rustix::fs::fchmod(&file, Mode::RUSR | Mode::WUSR)
                .map_err(at_error("protecting a backup scratch file", &self.root.join(name)))?;
        }
        #[cfg(not(target_os = "linux"))]
        let _ = name;
        Ok(())
    }

    /// Unlink the database `name` and its side files from the working folder
    /// as soon as the run no longer needs them by name; an open descriptor
    /// still reads it, and a later crash leaves nothing of it. Only the Linux
    /// folder holds plaintext; the Mac volume goes as a whole.
    pub(super) fn discard(&self, name: &str) -> Result<(), DataRecoveryError> {
        #[cfg(target_os = "linux")]
        for suffix in ["", "-journal", "-wal", "-shm"] {
            let entry = format!("{name}{suffix}");
            match unlinkat(&self.folder, entry.as_str(), AtFlags::empty()) {
                Ok(()) | Err(rustix::io::Errno::NOENT) => {}
                Err(source) => {
                    return Err(io_error(
                        "removing a backup scratch file",
                        self.root.join(&entry),
                        source.into(),
                    ));
                }
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = name;
        Ok(())
    }

    /// The private folder that holds the encrypted image.
    #[cfg(test)]
    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    /// The encrypted image file: what the disk holds.
    #[cfg(test)]
    pub(super) fn image(&self) -> PathBuf {
        self.root.join(IMAGE_NAME)
    }

    /// Where the decrypted view of the volume is attached.
    #[cfg(all(test, target_os = "macos"))]
    pub(super) fn mount(&self) -> &Path {
        &self.mount
    }
}

impl Drop for EncryptedScratch {
    fn drop(&mut self) {
        // A volume that cannot be detached now (still busy) stays readable to
        // this user until the next run's sweep. One whose attachment
        // failed part-way is found through its mount record.
        let known = (!self.mount.as_os_str().is_empty()).then(|| self.mount.clone());
        if release(&self.folder, &self.name, known, &SystemAttacher) {
            remove_root(&self.parent, &self.name, &self.folder);
        }
        // The lock goes last, so a sweep never finds this folder unlocked
        // while its volume is still attached.
        drop(self.lock.take());
    }
}

/// Make this run's private folder in the held `parent` and take its lock.
/// From the moment it exists a failure unwinds through Drop, which removes it.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn new_run_folder(
    parent: OwnedFd,
    parent_path: &Path,
) -> Result<(EncryptedScratch, String), DataRecoveryError> {
    let id = Uuid::new_v4().simple().to_string();
    let name = format!("{SCRATCH_PREFIX}{id}");
    let root = parent_path.join(&name);
    mkdirat(&parent, name.as_str(), Mode::RWXU)
        .map_err(at_error("creating the backup scratch folder", &root))?;
    let folder = match openat(&parent, name.as_str(), FOLDER_FLAGS, Mode::empty()) {
        Ok(folder) => folder,
        Err(source) => {
            let _ = unlinkat(&parent, name.as_str(), AtFlags::REMOVEDIR);
            return Err(io_error("opening the backup scratch folder", &root, source.into()));
        }
    };
    // From here a failure unwinds through Drop: detach what was attached and
    // remove the folder.
    let mut scratch = EncryptedScratch {
        parent,
        name,
        folder,
        root,
        mount: PathBuf::new(),
        lock: None,
    };
    let lock = openat(
        &scratch.folder,
        LOCK_NAME,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::RUSR | Mode::WUSR,
    )
    .map_err(at_error("creating the backup scratch lock", &scratch.root.join(LOCK_NAME)))?;
    let lock = File::from(lock);
    if lock.try_lock().is_err() {
        return Err(invalid("the backup scratch lock is held by another process"));
    }
    scratch.lock = Some(lock);
    Ok((scratch, id))
}

#[cfg(target_os = "macos")]
fn create(
    parent: OwnedFd,
    parent_path: &Path,
    capacity_bytes: u64,
) -> Result<EncryptedScratch, DataRecoveryError> {
    let (mut scratch, id) = new_run_folder(parent, parent_path)?;
    scratch.mount = attach_new_volume(&scratch.folder, &scratch.root, &id, capacity_bytes)?;
    Ok(scratch)
}

/// The Linux working folder: this run's private folder itself, checked to be
/// owned by this user, mode 0700 and on the held parent's filesystem, and
/// reached through its identity path. The run's size is bounded by the copy's
/// room (`step_backup`) and the admission of the scratch need.
#[cfg(target_os = "linux")]
fn create(
    parent: OwnedFd,
    parent_path: &Path,
    _capacity_bytes: u64,
) -> Result<EncryptedScratch, DataRecoveryError> {
    let (mut scratch, _) = new_run_folder(parent, parent_path)?;
    rustix::fs::fchmod(&scratch.folder, Mode::RWXU)
        .map_err(at_error("protecting the backup scratch folder", &scratch.root))?;
    let held = fstat(&scratch.folder)
        .map_err(at_error("inspecting the backup scratch folder", &scratch.root))?;
    let holder = fstat(&scratch.parent)
        .map_err(at_error("inspecting the backup scratch folder", &scratch.root))?;
    if FileType::from_raw_mode(held.st_mode) != FileType::Directory
        || held.st_uid != rustix::process::getuid().as_raw()
        || held.st_mode & 0o7777 != PRIVATE_DIRECTORY_MODE
        || held.st_dev != holder.st_dev
    {
        return Err(invalid(
            "the backup scratch folder is not a private folder of this user",
        ));
    }
    scratch.mount = identity_path(&scratch.folder, &scratch.root)?;
    Ok(scratch)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn create(
    _parent: OwnedFd,
    _parent_path: &Path,
    _capacity_bytes: u64,
) -> Result<EncryptedScratch, DataRecoveryError> {
    Err(invalid(format!(
        "the Hub catalogue is larger than the {} MiB that an encrypted backup may hold in \
         memory, and this platform has no backup scratch for it yet",
        super::encrypted_backup::MAX_CATALOGUE_IMAGE_BYTES / (1024 * 1024)
    )))
}

const FOLDER_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

fn at_error<'a>(
    operation: &'static str,
    path: &'a Path,
) -> impl Fn(rustix::io::Errno) -> DataRecoveryError + 'a {
    move |source| io_error(operation, path, source.into())
}

/// The held folder's identity path, `/.vol/<device>/<inode>`. hdiutil takes
/// a path, and this one names the held folder itself, whatever has become of
/// the path it was made under (REV-CX-B3-STORAGE F3). A volume that cannot
/// name its folders this way is refused.
#[cfg(target_os = "macos")]
fn identity_path(folder: &OwnedFd, root: &Path) -> Result<PathBuf, DataRecoveryError> {
    let held = fstat(folder).map_err(at_error("inspecting the backup scratch folder", root))?;
    let path = PathBuf::from(format!("/.vol/{}/{}", held.st_dev, held.st_ino));
    match rustix::fs::stat(&path) {
        Ok(named) if named.st_dev == held.st_dev && named.st_ino == held.st_ino => Ok(path),
        _ => Err(invalid(
            "the backup scratch folder is on a volume that cannot name it by its identity; \
             choose a scratch folder on an APFS or Mac OS Extended volume",
        )),
    }
}

/// The held folder's identity path, `/proc/self/fd/<fd>`: a path that names
/// the held folder itself through the kernel, whatever has become of the path
/// it was made under. SQLite resolves it to the folder's textual path, so it
/// does not pin SQLite's own opens (see the module note). A system without
/// `/proc` is refused.
#[cfg(target_os = "linux")]
fn identity_path(folder: &OwnedFd, root: &Path) -> Result<PathBuf, DataRecoveryError> {
    use std::os::fd::AsRawFd;
    let held = fstat(folder).map_err(at_error("inspecting the backup scratch folder", root))?;
    let path = PathBuf::from(format!("/proc/self/fd/{}", folder.as_raw_fd()));
    match rustix::fs::stat(&path) {
        Ok(named) if named.st_dev == held.st_dev && named.st_ino == held.st_ino => Ok(path),
        _ => Err(invalid(
            "the backup scratch folder cannot be named by its identity (is /proc mounted?)",
        )),
    }
}

#[cfg(target_os = "macos")]
fn attach_new_volume(
    folder: &OwnedFd,
    root: &Path,
    id: &str,
    capacity_bytes: u64,
) -> Result<PathBuf, DataRecoveryError> {
    let image = identity_path(folder, root)?.join(IMAGE_NAME);
    let volume = format!("{VOLUME_PREFIX}{}", &id[..16]);
    // 32 random bytes, hex: the volume's key material lives only here and in
    // hdiutil while it runs.
    let mut entropy = Zeroizing::new([0_u8; 32]);
    getrandom::fill(entropy.as_mut_slice())
        .map_err(|error| invalid(format!("system randomness is unavailable: {error}")))?;
    let passphrase = Zeroizing::new(hex::encode(entropy.as_slice()));
    let size_mib = capacity_bytes.div_ceil(1024 * 1024).max(64);
    hdiutil(
        &[
            "create",
            "-quiet",
            "-size",
            &format!("{size_mib}m"),
            "-type",
            "SPARSE",
            "-fs",
            "APFS",
            "-volname",
            &volume,
            "-encryption",
            "AES-256",
            "-stdinpass",
        ],
        &image,
        passphrase.as_bytes(),
        "creating the encrypted backup scratch image",
    )?;
    protect_file(folder, IMAGE_NAME, root)?;
    let mount = attach_image(
        folder,
        root,
        &volume,
        &image,
        passphrase.as_bytes(),
        &SystemAttacher,
    )?;
    // The volume must be a separate, empty file system that only this user
    // can enter.
    let mounted = fs::symlink_metadata(&mount)
        .map_err(|source| io_error("inspecting the backup scratch volume", &mount, source))?;
    let holder = fstat(folder).map_err(at_error("inspecting the backup scratch folder", root))?;
    if !mounted.is_dir()
        || mounted.dev() == holder.st_dev as u64
        || mounted.uid() != rustix::process::getuid().as_raw()
    {
        return Err(invalid(
            "the encrypted backup scratch volume is not a private volume of this user",
        ));
    }
    fs::set_permissions(&mount, fs::Permissions::from_mode(PRIVATE_DIRECTORY_MODE))
        .map_err(|source| io_error("protecting the backup scratch volume", &mount, source))?;
    Ok(mount)
}

/// What attaching, finding and detaching a scratch volume needs from the
/// system. The Hub uses `hdiutil`; tests use a fake that never touches a disk.
trait Attacher {
    /// Attach `image` with `passphrase`; returns the tool's output.
    #[cfg(any(target_os = "macos", test))]
    fn attach(&self, image: &Path, passphrase: &[u8]) -> Result<String, DataRecoveryError>;
    /// Mounted volumes of this user whose name starts with `volume`.
    fn attached_under(&self, volume: &str) -> Vec<PathBuf>;
    /// Detach the volume at `mount`; true when nothing is attached there.
    fn detach(&self, mount: &Path) -> bool;
}

struct SystemAttacher;

impl Attacher for SystemAttacher {
    #[cfg(target_os = "macos")]
    fn attach(&self, image: &Path, passphrase: &[u8]) -> Result<String, DataRecoveryError> {
        hdiutil(
            &[
                "attach",
                "-nobrowse",
                "-noautoopen",
                "-noverify",
                "-owners",
                "on",
                "-stdinpass",
            ],
            image,
            passphrase,
            "attaching the encrypted backup scratch image",
        )
    }

    /// Test builds off macOS never attach through the system; only the fake does.
    #[cfg(all(test, not(target_os = "macos")))]
    fn attach(&self, _image: &Path, _passphrase: &[u8]) -> Result<String, DataRecoveryError> {
        unreachable!("the system attacher only attaches on macOS")
    }

    #[cfg(target_os = "macos")]
    fn attached_under(&self, volume: &str) -> Vec<PathBuf> {
        let uid = rustix::process::getuid().as_raw();
        let (Ok(parent), Ok(entries)) = (fs::metadata("/Volumes"), fs::read_dir("/Volumes")) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(volume))
            .map(|entry| entry.path())
            .filter(|path| {
                fs::symlink_metadata(path).is_ok_and(|found| {
                    found.is_dir() && found.uid() == uid && found.dev() != parent.dev()
                })
            })
            .collect()
    }

    #[cfg(not(target_os = "macos"))]
    fn attached_under(&self, _volume: &str) -> Vec<PathBuf> {
        Vec::new()
    }

    fn detach(&self, mount: &Path) -> bool {
        detach(mount)
    }
}

/// The volume name a scratch folder named `folder_name` was given.
fn volume_for(folder_name: &str) -> Option<String> {
    let id = folder_name.strip_prefix(SCRATCH_PREFIX)?;
    (id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| format!("{VOLUME_PREFIX}{}", &id[..16]))
}

/// Persist the intent to attach `volume`, durably, before anything attaches.
#[cfg(any(target_os = "macos", test))]
fn write_attach_intent(
    folder: &OwnedFd,
    root: &Path,
    volume: &str,
) -> Result<(), DataRecoveryError> {
    let path = root.join(ATTACH_INTENT);
    let file = openat(
        folder,
        ATTACH_INTENT,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::RUSR | Mode::WUSR,
    )
    .map_err(at_error(
        "recording the backup scratch attach intent",
        &path,
    ))?;
    let mut file = File::from(file);
    file.write_all(volume.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|source| io_error("recording the backup scratch attach intent", &path, source))
}

/// The volume named by the intent, accepted only when it is the one this
/// folder's own name implies.
fn read_attach_intent(folder: &OwnedFd, folder_name: &str) -> Option<String> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let file = openat(folder, ATTACH_INTENT, flags, Mode::empty()).ok()?;
    let mut bytes = Vec::new();
    File::from(file).take(256).read_to_end(&mut bytes).ok()?;
    let volume = String::from_utf8(bytes).ok()?;
    (volume_for(folder_name)? == volume).then_some(volume)
}

/// Attach `image`, with the intent on disk first and the mount recorded as
/// soon as it is known. Any failure after the attach leaves the intent, which
/// [`release`] uses to find the volume.
#[cfg(any(target_os = "macos", test))]
fn attach_image(
    folder: &OwnedFd,
    root: &Path,
    volume: &str,
    image: &Path,
    passphrase: &[u8],
    attacher: &dyn Attacher,
) -> Result<PathBuf, DataRecoveryError> {
    write_attach_intent(folder, root, volume)?;
    let output = attacher.attach(image, passphrase)?;
    let mount = mount_point(&output, volume).ok_or_else(|| {
        invalid("the encrypted backup scratch volume was attached without a mount point")
    })?;
    // Recorded before anything is written there, so a later sweep can detach
    // it if this process dies.
    let record = root.join(MOUNT_RECORD);
    let file = openat(
        folder,
        MOUNT_RECORD,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::RUSR | Mode::WUSR,
    )
    .map_err(at_error("recording the backup scratch mount", &record))?;
    File::from(file)
        .write_all(mount.as_os_str().as_encoded_bytes())
        .map_err(|source| io_error("recording the backup scratch mount", &record, source))?;
    Ok(mount)
}

/// Detach everything this scratch folder may have attached: the mount it
/// knows, the recorded one, and any volume of the folder's own name found
/// through the attach intent. True when nothing is left attached, so the
/// folder may go.
fn release(
    folder: &OwnedFd,
    folder_name: &str,
    known: Option<PathBuf>,
    attacher: &dyn Attacher,
) -> bool {
    let mut mounts: Vec<PathBuf> = known.into_iter().collect();
    mounts.extend(read_mount_record(folder));
    if let Some(volume) = read_attach_intent(folder, folder_name) {
        mounts.extend(attacher.attached_under(&volume));
    }
    mounts.sort();
    mounts.dedup();
    // Every mount is tried, even after one refuses to detach.
    let mut clear = true;
    for mount in &mounts {
        clear &= attacher.detach(mount);
    }
    clear
}

/// Make `name` in the held folder readable and writable by its owner only.
#[cfg(target_os = "macos")]
fn protect_file(folder: &OwnedFd, name: &str, root: &Path) -> Result<(), DataRecoveryError> {
    let path = root.join(name);
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let file = openat(folder, name, flags, Mode::empty())
        .map_err(at_error("protecting a backup scratch file", &path))?;
    rustix::fs::fchmod(&file, Mode::RUSR | Mode::WUSR)
        .map_err(at_error("protecting a backup scratch file", &path))
}

/// Run hdiutil with `passphrase` on standard input; returns its output.
#[cfg(target_os = "macos")]
fn hdiutil(
    arguments: &[&str],
    image: &Path,
    passphrase: &[u8],
    operation: &'static str,
) -> Result<String, DataRecoveryError> {
    let mut child = Command::new(HDIUTIL)
        .args(arguments)
        .arg(image)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| io_error(operation, image, source))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(passphrase)
            .map_err(|source| io_error(operation, image, source))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|source| io_error(operation, image, source))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        let detail = detail
            .lines()
            .filter(|line| !line.contains("deprecated"))
            .collect::<Vec<_>>()
            .join(" ");
        return Err(io_error(
            operation,
            image,
            io::Error::other(format!("hdiutil failed ({}): {}", output.status, detail.trim())),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The mount point hdiutil printed for the volume named `volume`.
#[cfg(any(target_os = "macos", test))]
fn mount_point(output: &str, volume: &str) -> Option<PathBuf> {
    output.lines().find_map(|line| {
        let field = line.split('\t').map(str::trim).next_back()?;
        let path = Path::new(field);
        (path.is_absolute()
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(volume)))
        .then(|| path.to_path_buf())
    })
}

/// A recorded mount point in the held scratch folder, accepted only when it
/// names one of the Hub's own scratch volumes.
fn read_mount_record(folder: &OwnedFd) -> Option<PathBuf> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let file = openat(folder, MOUNT_RECORD, flags, Mode::empty()).ok()?;
    let mut bytes = Vec::new();
    File::from(file).read_to_end(&mut bytes).ok()?;
    let mount = PathBuf::from(String::from_utf8(bytes).ok()?);
    let name = mount.file_name()?.to_str()?;
    (mount.is_absolute() && name.starts_with(VOLUME_PREFIX)).then_some(mount)
}

/// Detach the volume at `mount`; true when nothing is attached there any
/// more.
#[cfg(target_os = "macos")]
fn detach(mount: &Path) -> bool {
    let attached = |mount: &Path| {
        match (fs::symlink_metadata(mount), mount.parent().map(fs::metadata)) {
            (Ok(volume), Some(Ok(parent))) => volume.dev() != parent.dev(),
            _ => false,
        }
    };
    for force in [false, true, true] {
        if !attached(mount) {
            return true;
        }
        let mut command = Command::new(HDIUTIL);
        command.args(["detach", "-quiet"]);
        if force {
            command.arg("-force");
        }
        let _ = command
            .arg(mount)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    !attached(mount)
}

#[cfg(not(target_os = "macos"))]
fn detach(_mount: &Path) -> bool {
    true
}

/// The order a scratch folder's files go in: the lock last. A kill part way
/// through then leaves the lock, so the sweep treats the folder as a killed
/// run's at once instead of keeping the remaining plaintext copy for
/// [`ORPHAN_AGE`].
fn removal_order(names: Vec<String>) -> Vec<String> {
    [IMAGE_NAME, MOUNT_RECORD, ATTACH_INTENT]
        .into_iter()
        .map(str::to_owned)
        .chain(names.into_iter().filter(|name| name != LOCK_NAME))
        .chain([LOCK_NAME.to_owned()])
        .collect()
}

/// Remove the held scratch folder `folder`, named `name` in `parent`, and
/// its files. A name that now leads somewhere else is left alone.
fn remove_root(parent: &OwnedFd, name: &str, folder: &OwnedFd) {
    // The Mac folder holds the image, the mount record and the lock; the
    // Linux one the working copies, their journals and the lock. Every file
    // the held folder holds goes; a folder inside it (never made) keeps it.
    let mut names = Vec::new();
    if let Ok(entries) = Dir::read_from(folder) {
        for entry in entries.flatten() {
            if entry.file_type() != FileType::Directory
                && let Ok(entry_name) = entry.file_name().to_str()
            {
                names.push(entry_name.to_owned());
            }
        }
    }
    for entry in removal_order(names) {
        let _ = unlinkat(folder, entry.as_str(), AtFlags::empty());
    }
    if let (Ok(named), Ok(held)) = (statat(parent, name, AtFlags::SYMLINK_NOFOLLOW), fstat(folder))
        && (named.st_dev, named.st_ino) == (held.st_dev, held.st_ino)
    {
        let _ = unlinkat(parent, name, AtFlags::REMOVEDIR);
    }
}

/// Sweep the scratch folders of killed runs in `location` (a scratch
/// location, opened as named, never through a link at its end, and owned by
/// this user). Nothing happens when the location does not exist. The service
/// calls this at start, so a run killed before it could clean up loses its
/// working copy at the next start even if no backup runs again.
pub(super) fn sweep_location(location: &Path) {
    let Ok(parent) = rustix::fs::open(location, FOLDER_FLAGS, Mode::empty()) else {
        return;
    };
    if fstat(&parent).is_ok_and(|held| held.st_uid == rustix::process::getuid().as_raw()) {
        sweep_stale(&parent);
    }
}

/// [`sweep_location`] in an admitted scratch folder, through its held
/// descriptor.
pub(super) fn sweep_held(place: &AdmittedDirectory) {
    sweep_stale(&place.fd);
}

/// Detach and remove the scratch volumes of killed runs in the held folder
/// `parent`: a scratch folder of this user whose lock nobody holds. A folder
/// whose lock is held belongs to a live run and stays.
fn sweep_stale(parent: &OwnedFd) {
    sweep_stale_with(parent, &SystemAttacher);
}

fn sweep_stale_with(parent: &OwnedFd, attacher: &dyn Attacher) {
    let Ok(entries) = Dir::read_from(parent) else {
        return;
    };
    let uid = rustix::process::getuid().as_raw();
    for entry in entries.flatten() {
        let Some(name) = entry
            .file_name()
            .to_str()
            .ok()
            .filter(|name| name.starts_with(SCRATCH_PREFIX))
            .map(str::to_owned)
        else {
            continue;
        };
        let Ok(metadata) = statat(parent, name.as_str(), AtFlags::SYMLINK_NOFOLLOW) else {
            continue;
        };
        if FileType::from_raw_mode(metadata.st_mode) != FileType::Directory
            || metadata.st_uid != uid
        {
            continue;
        }
        let Ok(folder) = openat(parent, name.as_str(), FOLDER_FLAGS, Mode::empty()) else {
            continue;
        };
        let flags = OFlags::WRONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let lock = match openat(&folder, LOCK_NAME, flags, Mode::empty()) {
            Ok(lock) => File::from(lock),
            Err(rustix::io::Errno::NOENT) => {
                let old = u64::try_from(metadata.st_mtime)
                    .ok()
                    .and_then(|seconds| {
                        SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
                    })
                    .and_then(|modified| SystemTime::now().duration_since(modified).ok())
                    .is_some_and(|age| age > ORPHAN_AGE);
                if old {
                    remove_root(parent, &name, &folder);
                }
                continue;
            }
            Err(_) => continue,
        };
        if lock.try_lock().is_err() {
            continue;
        }
        if release(&folder, &name, None, attacher) {
            remove_root(parent, &name, &folder);
        }
    }
}

#[cfg(test)]
pub(super) mod test_support {
    use super::*;

    /// Leave `scratch` as a killed process would: attached, its image and
    /// lock file in place, its lock released.
    pub(in crate::storage::data_recovery) fn abandon(mut scratch: EncryptedScratch) -> PathBuf {
        let root = scratch.root.clone();
        drop(scratch.lock.take());
        std::mem::forget(scratch);
        root
    }

    pub(in crate::storage::data_recovery) fn mount_of(root: &Path) -> Option<PathBuf> {
        let folder = rustix::fs::open(root, FOLDER_FLAGS, Mode::empty()).ok()?;
        read_mount_record(&folder)
    }
}

#[cfg(test)]
mod removal_order_tests {
    use super::{IMAGE_NAME, LOCK_NAME, MOUNT_RECORD, removal_order};

    #[test]
    fn the_lock_goes_last_so_a_kill_never_leaves_working_files_without_it() {
        let order = removal_order(vec![
            "catalogue.sqlite".to_owned(),
            LOCK_NAME.to_owned(),
            "sealed.sqlite-journal".to_owned(),
        ]);
        assert_eq!(order.last().map(String::as_str), Some(LOCK_NAME));
        assert_eq!(order.iter().filter(|name| *name == LOCK_NAME).count(), 1);
        for name in [IMAGE_NAME, MOUNT_RECORD, "catalogue.sqlite", "sealed.sqlite-journal"] {
            assert!(order.iter().any(|entry| entry == name), "{name} is removed");
        }
    }
}

#[cfg(test)]
mod attach_intent_tests {
    use std::{cell::RefCell, os::fd::OwnedFd};

    use super::*;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    /// An attacher that records what it was asked and touches no disk.
    #[derive(Default)]
    struct Fake {
        /// Volumes it reports as attached (the OS did attach them).
        attached: RefCell<Vec<PathBuf>>,
        /// Print no mount point, as if the output could not be parsed.
        silent: bool,
        detached: RefCell<Vec<PathBuf>>,
        /// Refuse to detach until this many attempts have been made.
        busy: RefCell<u32>,
        attach_calls: RefCell<u32>,
    }

    impl Attacher for Fake {
        fn attach(&self, _image: &Path, _passphrase: &[u8]) -> Result<String, DataRecoveryError> {
            *self.attach_calls.borrow_mut() += 1;
            let mount = PathBuf::from(format!("/Volumes/{}", volume()));
            self.attached.borrow_mut().push(mount.clone());
            Ok(if self.silent {
                "nothing useful".to_owned()
            } else {
                format!("/dev/disk9s1\tApple_APFS\t{}", mount.display())
            })
        }

        fn attached_under(&self, volume: &str) -> Vec<PathBuf> {
            self.attached
                .borrow()
                .iter()
                .filter(|mount| {
                    mount
                        .file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with(volume))
                })
                .cloned()
                .collect()
        }

        fn detach(&self, mount: &Path) -> bool {
            if *self.busy.borrow() > 0 {
                *self.busy.borrow_mut() -= 1;
                return false;
            }
            self.attached.borrow_mut().retain(|kept| kept != mount);
            self.detached.borrow_mut().push(mount.to_path_buf());
            true
        }
    }

    fn name() -> String {
        format!("{SCRATCH_PREFIX}{ID}")
    }

    fn volume() -> String {
        volume_for(&name()).expect("a well formed scratch folder name")
    }

    /// A scratch folder `name()` under a fresh parent, both held open.
    fn scratch() -> (tempfile::TempDir, PathBuf, OwnedFd, OwnedFd) {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = dir.path().join(name());
        fs::create_dir(&root).expect("scratch folder");
        // The lock a killed run left behind: present, and held by nobody.
        fs::write(root.join(LOCK_NAME), b"").expect("lock file");
        let parent = rustix::fs::open(dir.path(), FOLDER_FLAGS, Mode::empty()).expect("parent");
        let folder = rustix::fs::open(&root, FOLDER_FLAGS, Mode::empty()).expect("folder");
        (dir, root, parent, folder)
    }

    fn attach(folder: &OwnedFd, root: &Path, fake: &Fake) -> Result<PathBuf, DataRecoveryError> {
        attach_image(
            folder,
            root,
            &volume(),
            Path::new("/x/scratch.sparseimage"),
            b"key",
            fake,
        )
    }

    #[test]
    fn the_intent_is_on_disk_before_the_attacher_runs() {
        struct Peek<'a>(&'a Path);
        impl Attacher for Peek<'_> {
            fn attach(&self, _: &Path, _: &[u8]) -> Result<String, DataRecoveryError> {
                assert!(self.0.join(ATTACH_INTENT).exists(), "intent written first");
                Err(invalid("stopped"))
            }
            fn attached_under(&self, _: &str) -> Vec<PathBuf> {
                Vec::new()
            }
            fn detach(&self, _: &Path) -> bool {
                true
            }
        }
        let (_dir, root, _parent, folder) = scratch();
        let result = attach_image(
            &folder,
            &root,
            &volume(),
            Path::new("/x"),
            b"k",
            &Peek(&root),
        );
        assert!(result.is_err());
        assert_eq!(read_attach_intent(&folder, &name()), Some(volume()));
    }

    #[test]
    fn a_stop_after_attach_without_a_mount_point_is_still_detached() {
        let (_dir, root, parent, folder) = scratch();
        let fake = Fake {
            silent: true,
            ..Fake::default()
        };
        assert!(attach(&folder, &root, &fake).is_err());
        assert!(
            read_mount_record(&folder).is_none(),
            "no mount record exists"
        );
        assert_eq!(fake.attached.borrow().len(), 1);

        assert!(release(&folder, &name(), None, &fake));
        assert!(
            fake.attached.borrow().is_empty(),
            "the attachment was detached"
        );
        remove_root(&parent, &name(), &folder);
        assert!(!root.exists(), "the folder and its intent are removed");
    }

    #[test]
    fn a_failed_mount_record_write_is_found_through_the_intent() {
        let (_dir, root, _parent, folder) = scratch();
        // A record already in place makes the exclusive create fail after the attach.
        fs::write(root.join(MOUNT_RECORD), b"").expect("blocking record");
        let fake = Fake::default();
        assert!(attach(&folder, &root, &fake).is_err());
        // The blocking record names nothing usable, so only the intent can find it.
        assert!(read_mount_record(&folder).is_none());
        assert!(release(&folder, &name(), None, &fake));
        assert_eq!(fake.detached.borrow().len(), 1);
    }

    #[test]
    fn the_sweep_reclaims_an_interrupted_attachment_and_removes_the_folder() {
        let (dir, root, parent, folder) = scratch();
        let fake = Fake {
            silent: true,
            ..Fake::default()
        };
        assert!(attach(&folder, &root, &fake).is_err());
        drop(folder);

        sweep_stale_with(&parent, &fake);
        assert!(fake.attached.borrow().is_empty());
        assert!(!root.exists());
        drop(dir);
    }

    #[test]
    fn a_volume_that_will_not_detach_keeps_the_folder_and_its_intent() {
        let (_dir, root, parent, folder) = scratch();
        let fake = Fake {
            silent: true,
            busy: RefCell::new(1),
            ..Fake::default()
        };
        assert!(attach(&folder, &root, &fake).is_err());
        drop(folder);

        sweep_stale_with(&parent, &fake);
        assert!(root.join(ATTACH_INTENT).exists(), "kept for the next start");
        assert_eq!(fake.attached.borrow().len(), 1);

        sweep_stale_with(&parent, &fake);
        assert!(fake.attached.borrow().is_empty());
        assert!(!root.exists());
    }

    #[test]
    fn an_intent_naming_another_volume_detaches_nothing() {
        let (_dir, root, _parent, folder) = scratch();
        let fake = Fake::default();
        fake.attached.borrow_mut().push(PathBuf::from(format!(
            "/Volumes/{VOLUME_PREFIX}ffffffffffffffff"
        )));
        fs::write(
            root.join(ATTACH_INTENT),
            format!("{VOLUME_PREFIX}ffffffffffffffff"),
        )
        .expect("forged");
        assert_eq!(read_attach_intent(&folder, &name()), None);
        assert!(release(&folder, &name(), None, &fake));
        assert!(fake.detached.borrow().is_empty());
        assert_eq!(fake.attached.borrow().len(), 1);
    }

    #[test]
    fn a_clean_attach_records_the_mount_and_one_attach_runs() {
        let (_dir, root, _parent, folder) = scratch();
        let fake = Fake::default();
        let mount = attach(&folder, &root, &fake).expect("attached");
        assert_eq!(read_mount_record(&folder), Some(mount.clone()));
        assert_eq!(*fake.attach_calls.borrow(), 1);
        assert!(release(&folder, &name(), Some(mount), &fake));
        assert_eq!(
            fake.detached.borrow().len(),
            1,
            "the known and recorded mount detach once"
        );
    }
}
