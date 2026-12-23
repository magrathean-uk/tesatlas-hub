// SPDX-License-Identifier: AGPL-3.0-only

//! Admission of encrypted-backup destinations and archive files (M06-T02).
//!
//! Every generation carries an authenticated manifest (inside the archive,
//! under the password-derived key), so what a destination holds is trusted
//! only once it authenticates. POSIX ownership, permission and ACL checks add
//! a second line wherever the volume enforces ownership, removable or not: an
//! APFS or HFS+ disk with ownership enabled enforces owners and modes whether
//! it is internal or plugged in. Network shares and volumes whose ownership is
//! ignored or synthesised (`noowners`, exFAT, FAT, NTFS: every file shows as
//! the current user's) report owners and modes that mean nothing; there the
//! Hub relies on the authenticated encryption alone, skips the POSIX checks
//! and never deletes anything (see `encrypted_backup::retention`).
//!
//! On macOS an extended ACL can let another account write a file, or add and
//! delete entries in a directory, that its mode bits show as private. The ACL
//! is read for the object the Hub holds open, addressed by its identity on
//! its volume rather than by a pathname (M06-T11), and an `allow` entry that
//! grants any write, add or delete right refuses the object.
//!
//! A destination is opened as named, never through a symbolic link at its
//! end, and every check applies to the directory actually opened (M06-T14):
//! its ownership, mode and ACL by descriptor, and whether it lies inside the
//! live data directory by walking `..` from that descriptor, so a parent
//! folder renamed or replaced around the open cannot redirect the run. The
//! shipped `backup` command asks for an owner-only destination: no access at
//! all for other accounts, by mode or by ACL.

use std::{
    fs::{self, File},
    io,
    os::{
        fd::{AsFd, BorrowedFd, OwnedFd},
        unix::fs::MetadataExt,
    },
    path::{Component, Path, PathBuf},
};

use rustix::{
    fs::{AtFlags, Mode, OFlags, StatFs, fstatfs, open, stat, statat},
    process::getuid,
};

use super::{DataRecoveryError, invalid};

/// What a destination volume's file metadata can be trusted for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VolumeTrust {
    /// A local volume that enforces ownership: POSIX admission applies, and
    /// a protected namespace for removals can be made.
    Posix,
    /// A network or ownership-ignoring volume: only the authenticated
    /// encryption is relied on, and nothing is ever deleted there.
    EncryptionOnly,
}

/// Group and other write bits: another local user could replace an entry.
const FOREIGN_WRITE_BITS: u32 = 0o022;
/// Any group or other access: a protected namespace is the owner's alone.
const FOREIGN_ACCESS_BITS: u32 = 0o077;

/// How private a destination must be on a volume that enforces ownership.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DestinationAccess {
    /// No other account may write to it, by mode or by ACL (the service's
    /// schedule, M06-T02).
    NoForeignWrite,
    /// No other account may have any access, by mode or by ACL (the shipped
    /// `backup` command's private folder, M06-T14).
    OwnerOnly,
}

/// Which ACL `allow` entries refuse an object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AclRule {
    /// Entries that grant any write, add or delete right.
    NoWrite,
    /// Every `allow` entry.
    NoAccess,
}

/// The deepest destination whose ancestry is checked; a deeper one is
/// refused.
const MAX_DESTINATION_DEPTH: usize = 256;

/// A destination folder admitted for a run, held open for the whole run.
pub(crate) struct AdmittedDirectory {
    pub(crate) fd: OwnedFd,
    pub(crate) path: PathBuf,
    pub(crate) trust: VolumeTrust,
}

/// Classify the volume that holds `path`.
pub(crate) fn classify(path: &Path) -> Result<VolumeTrust, DataRecoveryError> {
    #[cfg(test)]
    if let Some(forced) = test_seam::forced() {
        return Ok(forced);
    }
    rustix::fs::statfs(path)
        .map(|stats| platform_trust(&stats))
        .map_err(|source| DataRecoveryError::DestinationUnavailable {
            path: path.to_path_buf(),
            source: source.into(),
        })
}

fn classify_held(fd: BorrowedFd<'_>, path: &Path) -> Result<VolumeTrust, DataRecoveryError> {
    #[cfg(test)]
    if let Some(forced) = test_seam::forced() {
        return Ok(forced);
    }
    fstatfs(fd)
        .map(|stats| platform_trust(&stats))
        .map_err(|source| DataRecoveryError::DestinationUnavailable {
            path: path.to_path_buf(),
            source: source.into(),
        })
}

#[cfg(target_os = "macos")]
fn platform_trust(stats: &StatFs) -> VolumeTrust {
    let type_name: String = stats
        .f_fstypename
        .iter()
        .take_while(|byte| **byte != 0)
        .map(|byte| char::from(*byte as u8))
        .collect();
    trust_for_mount(stats.f_flags, &type_name)
}

/// The trust a macOS mount's `statfs(2)` flags and type allow. Removability
/// is not a criterion: removable APFS or HFS+ media with ownership enabled
/// enforce owners and permissions like an internal disk.
#[cfg(target_os = "macos")]
pub(crate) fn trust_for_mount(flags: u32, type_name: &str) -> VolumeTrust {
    // <sys/mount.h> mount flags as statfs(2) reports them.
    const MNT_LOCAL: u32 = 0x0000_1000;
    const MNT_IGNORE_OWNERSHIP: u32 = 0x0020_0000;
    // File systems whose owners and modes are synthesised, not stored.
    const SYNTHETIC_PERMISSIONS: [&str; 5] = ["msdos", "exfat", "ntfs", "cd9660", "udf"];
    if flags & MNT_LOCAL == 0
        || flags & MNT_IGNORE_OWNERSHIP != 0
        || SYNTHETIC_PERMISSIONS.contains(&type_name)
    {
        VolumeTrust::EncryptionOnly
    } else {
        VolumeTrust::Posix
    }
}

#[cfg(target_os = "linux")]
fn platform_trust(stats: &StatFs) -> VolumeTrust {
    // statfs(2) magic numbers of network file systems and of file systems
    // without stored POSIX ownership.
    const ENCRYPTION_ONLY: [u64; 12] = [
        0x6969,      // NFS
        0x517B,      // SMB
        0xFF53_4D42, // CIFS
        0xFE53_4D42, // SMB2
        0x0102_1997, // 9P
        0x00C3_6400, // Ceph
        0x5346_414F, // AFS
        0x6573_5546, // FUSE (sshfs, rclone and similar)
        0x4D44,      // FAT
        0x2011_BAB0, // exFAT
        0x5346_544E, // NTFS
        0x9660,      // ISO 9660
    ];
    #[allow(clippy::unnecessary_cast, clippy::cast_sign_loss)]
    let magic = (stats.f_type as u64) & 0xFFFF_FFFF;
    if ENCRYPTION_ONLY.contains(&magic) {
        VolumeTrust::EncryptionOnly
    } else {
        VolumeTrust::Posix
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn platform_trust(_stats: &StatFs) -> VolumeTrust {
    VolumeTrust::Posix
}

/// Admit a destination folder before anything is written to it, and hold it
/// open: every later operation of the run is relative to this descriptor.
///
/// The folder is opened as named, refusing a symbolic link as its last
/// component; its canonical path is kept for reports and run records only,
/// and must name the opened directory. On a POSIX volume it must be a real
/// directory owned by the Hub's user that no other account can write to (or,
/// with [`DestinationAccess::OwnerOnly`], reach at all), by mode or by ACL,
/// so no other local account can plant, swap or delete a generation.
pub(crate) fn admit_destination(
    destination: &Path,
    access: DestinationAccess,
) -> Result<AdmittedDirectory, DataRecoveryError> {
    let unavailable = |source: io::Error| DataRecoveryError::DestinationUnavailable {
        path: destination.to_path_buf(),
        source,
    };
    // Without a trailing `/` or `.`, which would make the open follow a
    // link at the end of the name.
    let named: PathBuf = destination.components().collect();
    let link_refused = || invalid("the backup destination must be a folder, not a symbolic link");
    #[cfg(test)]
    test_seam::destination("before_open");
    let fd = match open(
        &named,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(error) => {
            if fs::symlink_metadata(&named).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
                return Err(link_refused());
            }
            return Err(unavailable(error.into()));
        }
    };
    #[cfg(test)]
    test_seam::destination("after_open");
    let held = File::from(fd.try_clone().map_err(unavailable)?)
        .metadata()
        .map_err(unavailable)?;
    let same = |metadata: &fs::Metadata| metadata.dev() == held.dev() && metadata.ino() == held.ino();
    // The name, and then the canonical path, must still lead to the
    // directory opened; neither is used to reach it again.
    let named_now = fs::symlink_metadata(&named).map_err(unavailable)?;
    if named_now.file_type().is_symlink() {
        return Err(link_refused());
    }
    let canonical = named.canonicalize().map_err(unavailable)?;
    if !same(&named_now) || !fs::metadata(&canonical).is_ok_and(|metadata| same(&metadata)) {
        return Err(invalid(
            "the backup destination changed while it was opened; nothing was written",
        ));
    }
    let trust = classify_held(fd.as_fd(), &canonical)?;
    if trust == VolumeTrust::Posix {
        let (bits, rule, message) = match access {
            DestinationAccess::NoForeignWrite => (
                FOREIGN_WRITE_BITS,
                AclRule::NoWrite,
                "must be owned by the Hub's user and not writable by other accounts, by its \
                 mode or by an access control list",
            ),
            DestinationAccess::OwnerOnly => (
                FOREIGN_ACCESS_BITS,
                AclRule::NoAccess,
                "must be a private folder: owned by the Hub's user, with no access for other \
                 accounts by its mode (use 0700) or by an access control list",
            ),
        };
        admit_held_directory(&fd, &canonical, bits, rule).map_err(|error| match error {
            DataRecoveryError::InvalidBackup(_) => invalid(format!(
                "destination_not_owned: the backup destination {} {message}. Fix: {}",
                canonical.display(),
                ownership_fix(&canonical, &[])
            )),
            other => other,
        })?;
    }
    Ok(AdmittedDirectory {
        fd,
        path: canonical,
        trust,
    })
}

/// Whether a folder the Hub refused may be repaired by giving it to the Hub's
/// user, or is shared with other accounts or with the system and must be
/// left alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FolderRepair {
    /// The folder lies inside the Hub's own data folder: giving it to the
    /// Hub's user and making it private is the repair.
    Own,
    /// Any other folder (a system folder, a login account's home, anything
    /// inside `/root`, an operator-named destination such as `/var/backups`,
    /// a sticky world-writable folder): changing its owner or mode would
    /// break the host or hand it over, so the operator makes a dedicated
    /// folder instead.
    Shared,
}

/// Folders every account on a host shares or the system owns, exactly. A
/// folder below one of these (such as `/var/lib/tesatlas-hub`) is not shared.
const SHARED_SYSTEM_FOLDERS: [&str; 41] = [
    "/",
    "/Applications",
    "/Library",
    "/System",
    "/Users",
    "/Volumes",
    "/bin",
    "/boot",
    "/dev",
    "/etc",
    "/home",
    "/lib",
    "/lib64",
    "/media",
    "/mnt",
    "/opt",
    "/private",
    "/private/etc",
    "/private/tmp",
    "/private/var",
    "/proc",
    "/root",
    "/run",
    "/sbin",
    "/srv",
    "/sys",
    "/tmp",
    "/usr",
    "/usr/bin",
    "/usr/lib",
    "/usr/local",
    "/usr/sbin",
    "/usr/share",
    "/var",
    "/var/cache",
    "/var/lib",
    "/var/log",
    "/var/mail",
    "/var/run",
    "/var/spool",
    "/var/tmp",
];

/// Home folders of the login accounts in a `passwd` listing: root and the
/// accounts from uid 1000 (not `nobody`), never the service accounts.
fn login_homes(passwd: &str) -> Vec<PathBuf> {
    passwd
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            let uid: u32 = fields.get(2)?.parse().ok()?;
            let home = fields.get(5).filter(|home| home.starts_with('/'))?;
            (uid == 0 || (1000..65534).contains(&uid)).then(|| PathBuf::from(home))
        })
        .collect()
}

/// Classify `path` by its name alone (no metadata): see [`FolderRepair`].
fn shared_by_name(path: &Path, logins: &[PathBuf]) -> bool {
    let path: PathBuf = path.components().collect();
    SHARED_SYSTEM_FOLDERS.iter().any(|shared| path == Path::new(shared))
        || path.starts_with("/root")
        || logins.contains(&path)
        || path
            .parent()
            .is_some_and(|parent| parent == Path::new("/home") || parent == Path::new("/Users"))
}

/// Decide whether `path` may be repaired by `chown` and `chmod`. It may only
/// when its resolved path lies inside one of `hub_owned` (the Hub's data
/// folders, resolved too) and is not itself a shared system path, a login
/// account's home, `/root` or anything under it, or a sticky world-writable
/// folder. Everything else is [`FolderRepair::Shared`].
pub(crate) fn folder_repair(path: &Path, hub_owned: &[&Path]) -> FolderRepair {
    let canonical = path.canonicalize().ok();
    let names: Vec<&Path> = std::iter::once(path).chain(canonical.as_deref()).collect();
    let logins = fs::read_to_string("/etc/passwd")
        .map(|passwd| login_homes(&passwd))
        .unwrap_or_default();
    let sticky_shared = fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_dir() && metadata.mode() & 0o1002 == 0o1002);
    if sticky_shared || names.iter().any(|name| shared_by_name(name, &logins)) {
        return FolderRepair::Shared;
    }
    // A folder that cannot be resolved is judged by its name, and a name with
    // `..` in it is never trusted to stay inside the data folder.
    let resolved = canonical.unwrap_or_else(|| path.components().collect());
    let inside = !resolved.components().any(|part| part == Component::ParentDir)
        && hub_owned.iter().any(|own| {
            let own = own.canonicalize().unwrap_or_else(|_| own.components().collect());
            resolved.starts_with(own)
        });
    if inside { FolderRepair::Own } else { FolderRepair::Shared }
}

/// The dedicated folder to suggest for backups and restored data.
pub(crate) const DEDICATED_BACKUP_FOLDER: &str = "/srv/tesatlas-hub-backups";

/// What to do about a folder that is not the Hub's own: leave it, make a folder that is the
/// Hub's alone (exact command) and use that.
pub(crate) fn dedicated_folder_fix(suggested: &str) -> String {
    if cfg!(target_os = "linux") {
        format!(
            "this folder is not inside the Hub's own data folder, so do not change its owner or mode; as root, install -d -o tesatlas -g tesatlas -m 0700 {suggested} and use that folder (or one inside it) instead; run the Hub command as that user with runuser -u tesatlas -- /usr/bin/tesatlas-hub ..., not as root"
        )
    } else {
        let _ = suggested;
        "this folder is not inside the Hub's own data folder, so do not change its owner or mode; make a dedicated one with mkdir -m 0700 ~/tesatlas-hub-backups as the user that runs the Hub and use that folder (or one inside it) instead".to_owned()
    }
}

/// The exact repair for a destination folder the Hub's user cannot use:
/// `chown` and `chmod` only for a folder inside the Hub's own data folders
/// (`hub_owned`), otherwise a dedicated folder.
pub(crate) fn ownership_fix(path: &Path, hub_owned: &[&Path]) -> String {
    if folder_repair(path, hub_owned) == FolderRepair::Shared {
        return dedicated_folder_fix(DEDICATED_BACKUP_FOLDER);
    }
    let shown = path.display();
    if cfg!(target_os = "linux") {
        format!(
            "as root, chown tesatlas:tesatlas '{shown}' && chmod 0700 '{shown}'; run the Hub command as that user with runuser -u tesatlas -- /usr/bin/tesatlas-hub ..., not as root"
        )
    } else {
        format!("chmod 0700 '{shown}' as the user that runs the Hub")
    }
}

/// The exact command that makes a missing destination parent.
pub(crate) fn create_fix(path: &Path) -> String {
    let shown = path.display();
    if cfg!(target_os = "linux") {
        format!("as root, install -d -o tesatlas -g tesatlas -m 0700 '{shown}'")
    } else {
        format!("mkdir -m 0700 '{shown}' as the user that runs the Hub")
    }
}

/// Both restore formats and directory backups write private plaintext.
pub(super) fn admit_plaintext_destination(path: &Path) -> Result<AdmittedDirectory, DataRecoveryError> {
    let parent = admit_destination(path, DestinationAccess::NoForeignWrite)?;
    if parent.trust != VolumeTrust::Posix {
        return Err(invalid(
            "the destination folder is on a volume that does not enforce ownership (a network \
             share or a disk that ignores ownership); choose a folder on a local volume that does",
        ));
    }
    Ok(parent)
}

#[cfg(target_os = "macos")]
fn file_id_path(metadata: &fs::Metadata) -> PathBuf {
    PathBuf::from(format!("/.vol/{}/{}", metadata.dev(), metadata.ino()))
}

/// Bind path-only callers (including SQLite) to the held, private directory.
/// Darwin's file-ID path reaches the held inode without naming its ancestors.
/// Elsewhere use a canonical path whose entries are protected against changes
/// by other accounts from the root down.
pub(super) fn held_directory_path(fd: &OwnedFd, shown: &Path) -> Result<PathBuf, DataRecoveryError> {
    let failed = |error| super::io_error("binding private staging directory", shown, error);
    let held = File::from(fd.try_clone().map_err(failed)?).metadata().map_err(failed)?;
    #[cfg(target_os = "macos")]
    let path = file_id_path(&held);
    #[cfg(not(target_os = "macos"))]
    let path = {
        let owner = getuid().as_raw();
        for component in shown.ancestors().collect::<Vec<_>>().into_iter().rev() {
            let metadata = fs::symlink_metadata(component).map_err(failed)?;
            let trusted_owner = metadata.uid() == 0 || metadata.uid() == owner;
            // A sticky directory limits removal and renames to trusted
            // owners because the next component is also owned by root or us.
            let protected_entries = metadata.mode() & FOREIGN_WRITE_BITS == 0
                || metadata.mode() & 0o1000 != 0;
            if !metadata.is_dir() || !trusted_owner || !protected_entries
                || classify(component)? != VolumeTrust::Posix
            {
                return Err(invalid(format!(
                    "a directory in the staging path cannot protect its entries: {}",
                    component.display()
                )));
            }
        }
        shown.to_path_buf()
    };
    let bound = fs::symlink_metadata(&path).map_err(failed)?;
    if !bound.is_dir() || bound.dev() != held.dev() || bound.ino() != held.ino() {
        return Err(invalid("the staging path does not identify the held private directory"));
    }
    Ok(path)
}

/// Refuse an admitted destination that is the live data directory or lies
/// inside it. The ancestry is that of the directory held open, read by
/// walking `..` from its descriptor, so it holds whatever its old path names
/// now. Renaming the held directory into the live data directory needs write
/// access to that private directory.
pub(crate) fn refuse_inside(admitted: &AdmittedDirectory, live: &Path) -> Result<(), DataRecoveryError> {
    let live = stat(live).map_err(|source| super::io_error("inspecting live Hub data directory", live, source.into()))?;
    let unreadable = |source: rustix::io::Errno| DataRecoveryError::DestinationUnavailable {
        path: admitted.path.clone(),
        source: source.into(),
    };
    let mut ancestor = String::from(".");
    let mut below = None;
    for _ in 0..MAX_DESTINATION_DEPTH {
        let current = statat(&admitted.fd, ancestor.as_str(), AtFlags::empty()).map_err(unreadable)?;
        if current.st_dev == live.st_dev && current.st_ino == live.st_ino {
            return Err(invalid(
                "backup destination must not be inside the live Hub data directory",
            ));
        }
        let identity = (current.st_dev, current.st_ino);
        // The root is its own parent.
        if below == Some(identity) {
            return Ok(());
        }
        below = Some(identity);
        ancestor = if ancestor == "." { String::from("..") } else { format!("{ancestor}/..") };
    }
    Err(invalid("the backup destination is nested too deeply to check"))
}

/// Admit a directory the Hub made for its own removals: owned by the Hub's
/// user, no access for anyone else by mode, and no ACL write grant.
pub(crate) fn admit_protected_directory(fd: &OwnedFd, path: &Path) -> Result<(), DataRecoveryError> {
    admit_held_directory(fd, path, FOREIGN_ACCESS_BITS, AclRule::NoWrite)
}

/// Admit a directory the Hub made to hold restored plaintext: owned by the
/// Hub's user, with no access for any other account by its mode or by an
/// access control list, an entry inherited from its folder included.
pub(crate) fn admit_private_directory(fd: &OwnedFd, path: &Path) -> Result<(), DataRecoveryError> {
    admit_held_directory(fd, path, FOREIGN_ACCESS_BITS, AclRule::NoAccess)
}

fn admit_held_directory(
    fd: &OwnedFd,
    path: &Path,
    forbidden_bits: u32,
    rule: AclRule,
) -> Result<(), DataRecoveryError> {
    let metadata = File::from(
        fd.try_clone()
            .map_err(|source| DataRecoveryError::DestinationUnavailable {
                path: path.to_path_buf(),
                source,
            })?,
    )
    .metadata()
    .map_err(|source| DataRecoveryError::DestinationUnavailable {
        path: path.to_path_buf(),
        source,
    })?;
    if !metadata.file_type().is_dir()
        || metadata.uid() != getuid().as_raw()
        || metadata.mode() & forbidden_bits != 0
    {
        return Err(invalid(format!(
            "{} must be a directory owned by the Hub's user and not writable by other accounts",
            path.display()
        )));
    }
    refuse_foreign_acl(fd.as_fd(), &metadata, path, rule)
}

/// Admit an opened archive (or partial) file and return its metadata. On a
/// POSIX volume it must be owned by the Hub's user, writable by no one else
/// (by mode or by ACL) and have one link; every volume additionally requires
/// the archive to authenticate before it is trusted, rotated or restored.
pub(crate) fn admit_archive_file(
    file: &File,
    path: &Path,
    trust: VolumeTrust,
) -> Result<fs::Metadata, DataRecoveryError> {
    let metadata = file
        .metadata()
        .map_err(|source| super::io_error("inspecting backup archive", path, source))?;
    if !metadata.file_type().is_file() {
        return Err(invalid("a backup archive must be a regular file"));
    }
    if trust == VolumeTrust::Posix {
        if metadata.uid() != getuid().as_raw()
            || metadata.mode() & FOREIGN_WRITE_BITS != 0
            || metadata.nlink() != 1
        {
            return Err(invalid(
                "a backup archive on a local volume must be owned by the Hub's user, not \
                 writable by other accounts and have a single link",
            ));
        }
        refuse_foreign_acl(file.as_fd(), &metadata, path, AclRule::NoWrite)?;
    }
    Ok(metadata)
}

/// The rights an `allow` ACL entry must not grant on an admitted object: any
/// that writes, appends, adds or deletes an entry, or changes the object's
/// attributes, security or owner.
#[cfg(target_os = "macos")]
const UNSAFE_ACL_RIGHTS: [&str; 10] = [
    "write",
    "append",
    "add_file",
    "add_subdirectory",
    "delete",
    "delete_child",
    "writeattr",
    "writeextattr",
    "writesecurity",
    "chown",
];

/// The rights of each `allow` entry in an `ls -le` listing. The first line
/// is the object itself; each ACL entry follows on its own line, numbered
/// `0:`, `1:`..., ending in `allow <rights>` or `deny <rights>` (an inherited
/// entry says `inherited` before it).
#[cfg(target_os = "macos")]
fn acl_allow_entries(listing: &str) -> impl Iterator<Item = Vec<&str>> {
    listing.lines().skip(1).filter_map(|line| {
        let line = line.trim_start();
        let digits = line.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 || !line[digits..].starts_with(':') {
            return None;
        }
        let tokens: Vec<&str> = line[digits + 1..].split_whitespace().collect();
        let position = tokens.iter().rposition(|token| *token == "allow")?;
        Some(
            tokens[position + 1..]
                .iter()
                .flat_map(|rights| rights.split(','))
                .map(str::trim)
                .collect(),
        )
    })
}

/// Whether an `ls -le` listing holds an `allow` entry with an unsafe right.
#[cfg(target_os = "macos")]
pub(crate) fn acl_listing_grants_write(listing: &str) -> bool {
    acl_allow_entries(listing).any(|rights| rights.iter().any(|right| UNSAFE_ACL_RIGHTS.contains(right)))
}

/// Whether an `ls -le` listing holds any `allow` entry: on an owner-only
/// folder, every grant is access for someone else.
#[cfg(target_os = "macos")]
pub(crate) fn acl_listing_grants_access(listing: &str) -> bool {
    acl_allow_entries(listing).next().is_some()
}

/// Refuse the held object when its ACL lets anyone write, add or delete
/// (or, under [`AclRule::NoAccess`], grants anything at all).
/// macOS has no safe descriptor-based ACL call and the crate forbids unsafe
/// code, so `ls -lde` lists the held object by its identity on its volume,
/// `/.vol/<device>/<inode>`. The kernel resolves that path by file ID, through
/// no directory, so renaming an ancestor cannot put another object under it;
/// the held descriptor keeps the inode allocated, so its number cannot pass to
/// another file while it is listed. A volume without file-ID lookup fails the
/// listing, and the object is refused.
#[cfg(target_os = "macos")]
fn refuse_foreign_acl(
    fd: BorrowedFd<'_>,
    held: &fs::Metadata,
    path: &Path,
    rule: AclRule,
) -> Result<(), DataRecoveryError> {
    use std::process::{Command, Stdio};

    let refuse = || {
        invalid(format!(
            "an access control list on {} lets another account {} it, or its access control \
             list could not be read",
            path.display(),
            match rule {
                AclRule::NoWrite => "write to",
                AclRule::NoAccess => "reach",
            }
        ))
    };
    let same = |metadata: &fs::Metadata| metadata.dev() == held.dev() && metadata.ino() == held.ino();
    // `held` describes the descriptor's object.
    let now = File::from(fd.try_clone_to_owned().map_err(|_| refuse())?)
        .metadata()
        .map_err(|_| refuse())?;
    if !same(&now) {
        return Err(refuse());
    }
    let identity = file_id_path(held);
    #[cfg(test)]
    test_seam::acl_listing("before_listing");
    let output = Command::new("/bin/ls")
        .arg("-lde")
        .arg(&identity)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| refuse())?;
    #[cfg(test)]
    test_seam::acl_listing("after_listing");
    let listed = fs::symlink_metadata(&identity).map_err(|_| refuse())?;
    if !output.status.success() || !same(&listed) {
        return Err(refuse());
    }
    let listing = String::from_utf8_lossy(&output.stdout);
    let granted = match rule {
        AclRule::NoWrite => acl_listing_grants_write(&listing),
        AclRule::NoAccess => acl_listing_grants_access(&listing),
    };
    if granted {
        return Err(refuse());
    }
    Ok(())
}

/// Elsewhere a POSIX ACL's mask is the group bits, which the mode check
/// already requires to be free of write access (or, owner-only, of any).
#[cfg(not(target_os = "macos"))]
#[allow(clippy::unnecessary_wraps)]
fn refuse_foreign_acl(
    _fd: BorrowedFd<'_>,
    _held: &fs::Metadata,
    _path: &Path,
    _rule: AclRule,
) -> Result<(), DataRecoveryError> {
    Ok(())
}

#[cfg(test)]
pub(crate) mod test_seam {
    use std::cell::{Cell, RefCell};

    use super::VolumeTrust;

    type AclHook = Box<dyn FnMut(&str)>;

    thread_local! {
        static FORCED: Cell<Option<VolumeTrust>> = const { Cell::new(None) };
        static ACL_HOOK: RefCell<Option<AclHook>> = const { RefCell::new(None) };
        static DESTINATION_HOOK: RefCell<Option<AclHook>> = const { RefCell::new(None) };
    }

    /// Run `hook` on this thread just before ("before_open") and just after
    /// ("after_open") a destination is opened, until reset with `None`.
    pub(crate) fn on_destination<F: FnMut(&str) + 'static>(hook: Option<F>) {
        DESTINATION_HOOK.with(|slot| {
            *slot.borrow_mut() = hook.map(|hook| Box::new(hook) as AclHook);
        });
    }

    pub(super) fn destination(stage: &str) {
        DESTINATION_HOOK.with(|slot| {
            if let Some(hook) = slot.borrow_mut().as_mut() {
                hook(stage);
            }
        });
    }

    /// Run `hook` on this thread just before ("before_listing") and just
    /// after ("after_listing") each ACL listing, until reset with `None`.
    pub(crate) fn on_acl_listing<F: FnMut(&str) + 'static>(hook: Option<F>) {
        ACL_HOOK.with(|slot| {
            *slot.borrow_mut() = hook.map(|hook| Box::new(hook) as AclHook);
        });
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub(super) fn acl_listing(stage: &str) {
        ACL_HOOK.with(|slot| {
            if let Some(hook) = slot.borrow_mut().as_mut() {
                hook(stage);
            }
        });
    }

    /// Classify every volume as `trust` on this thread until reset.
    pub(crate) fn force(trust: Option<VolumeTrust>) {
        FORCED.with(|slot| slot.set(trust));
    }

    pub(super) fn forced() -> Option<VolumeTrust> {
        FORCED.with(Cell::get)
    }
}

#[cfg(test)]
mod repair_tests {
    use std::{fs, os::unix::fs::PermissionsExt, path::Path};

    use super::{FolderRepair, folder_repair, login_homes};
    #[cfg(target_os = "linux")]
    use super::{dedicated_folder_fix, ownership_fix};

    #[cfg(target_os = "linux")]
    fn assert_no_root_repair(advice: &str, shown: &str) {
        assert!(!advice.contains("chown"), "{shown}: {advice}");
        assert!(!advice.contains("chmod"), "{shown}: {advice}");
    }

    #[cfg(target_os = "linux")]
    fn assert_dedicated(advice: &str, shown: &str) {
        assert_no_root_repair(advice, shown);
        assert!(
            advice.contains("install -d -o tesatlas -g tesatlas -m 0700 /srv/tesatlas-hub-backups"),
            "{shown}: {advice}"
        );
    }

    /// System folders and the home folders of login accounts are never
    /// repaired in place; the advice is a dedicated folder.
    #[cfg(target_os = "linux")]
    #[test]
    fn shared_system_folders_get_a_dedicated_folder_not_a_chown() {
        for shared in [
            "/", "/tmp", "/var/tmp", "/root", "/home", "/etc", "/usr", "/var", "/srv", "/opt",
            "/var/lib", "/root/backups", "/root/.local/state/tesatlas-hub", "/home/alice",
            "/tmp/", "/tmp/.", "/var/backups", "/etc/tesatlas", "/usr/local/bin", "/boot/efi",
            "/var/lib/postgresql", "/var/lib/tesatlas-hub/../../../etc",
        ] {
            let path = Path::new(shared);
            assert_eq!(folder_repair(path, &[]), FolderRepair::Shared, "{shared}");
            assert_dedicated(&ownership_fix(path, &[]), shared);
        }
    }

    /// The dedicated-folder advice is the exact command, and never mentions
    /// a root repair of the shared folder.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_dedicated_folder_advice_is_the_exact_install_line() {
        let advice = dedicated_folder_fix("/var/lib/tesatlas-hub");
        assert!(advice.contains("install -d -o tesatlas -g tesatlas -m 0700 /var/lib/tesatlas-hub"), "{advice}");
        assert_no_root_repair(&advice, "home");
    }

    /// A sticky world-writable folder anywhere is shared; so is a login
    /// account's home named by `passwd`, wherever it is.
    #[test]
    fn sticky_world_writable_and_login_home_folders_are_shared() {
        let temporary = tempfile::tempdir().expect("tempdir");
        let sticky = temporary.path().join("sticky");
        fs::create_dir(&sticky).expect("sticky");
        fs::set_permissions(&sticky, fs::Permissions::from_mode(0o1777)).expect("mode");
        assert_eq!(folder_repair(&sticky, &[]), FolderRepair::Shared);
        // An ordinary operator-named folder outside the data folder is not
        // repaired in place either.
        let plain = temporary.path().join("plain");
        fs::create_dir(&plain).expect("plain");
        fs::set_permissions(&plain, fs::Permissions::from_mode(0o755)).expect("mode");
        assert_eq!(folder_repair(&plain, &[]), FolderRepair::Shared);
        assert_eq!(folder_repair(&plain, &[temporary.path()]), FolderRepair::Own);

        let passwd = "root:x:0:0:root:/root:/bin/bash\n\
                      tesatlas:x:998:998::/var/lib/tesatlas-hub:/usr/sbin/nologin\n\
                      alice:x:1000:1000:Alice:/srv/alice:/bin/bash\n\
                      nobody:x:65534:65534:nobody:/nonexistent:/usr/sbin/nologin\n\
                      broken line\n";
        let homes = login_homes(passwd);
        assert_eq!(
            homes,
            [Path::new("/root"), Path::new("/srv/alice")].map(Path::to_path_buf),
            "service accounts are not login homes"
        );
        assert!(super::shared_by_name(Path::new("/srv/alice"), &homes));
        assert!(!super::shared_by_name(Path::new("/srv/alice/backups"), &homes));
        assert!(!super::shared_by_name(Path::new("/var/lib/tesatlas-hub"), &homes));
    }

    /// Only a folder inside the Hub's data folder keeps the chown; an
    /// operator-named destination gets the dedicated folder.
    #[cfg(target_os = "linux")]
    #[test]
    fn only_folders_inside_the_data_folder_keep_the_chown() {
        let temporary = tempfile::tempdir().expect("tempdir");
        let data = temporary.path().join("data");
        let inside = data.join("backups");
        fs::create_dir_all(&inside).expect("inside");
        let advice = ownership_fix(&inside, &[&data]);
        assert!(advice.contains("chown tesatlas:tesatlas"), "{advice}");
        assert!(advice.contains("chmod 0700"), "{advice}");
        assert!(advice.contains(&inside.display().to_string()), "{advice}");
        assert_dedicated(&ownership_fix(temporary.path(), &[&data]), "above the data folder");
        // A link inside the data folder to somewhere else is not inside it.
        let link = data.join("out");
        std::os::unix::fs::symlink("/var/backups", &link).expect("link");
        assert_dedicated(&ownership_fix(&link, &[&data]), "link");

        let own = Path::new("/var/lib/tesatlas-hub/.local/state/tesatlas-hub");
        assert_eq!(folder_repair(own, &[Path::new("/var/lib/tesatlas-hub")]), FolderRepair::Own);
        assert_eq!(folder_repair(Path::new("/var/lib/tesatlas-hub"), &[]), FolderRepair::Shared);
        // A system folder or login home stays shared even when it is the data folder.
        assert_eq!(folder_repair(Path::new("/tmp"), &[Path::new("/tmp")]), FolderRepair::Shared);
        for shared in ["/home/alice", "/root/.local/state/tesatlas-hub"] {
            let shared = Path::new(shared);
            assert_eq!(folder_repair(shared, &[shared]), FolderRepair::Shared, "{shared:?}");
        }
    }
}
