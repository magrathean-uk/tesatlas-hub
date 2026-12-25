// SPDX-License-Identifier: AGPL-3.0-only

//! The key registered for the owner's Fleet domain, separate from the Hub's
//! LAN TLS identity.
//!
//! Tesla asks an application's domain for a public key, whose private half
//! would sign vehicle commands. The Hub sends none, so only the public half is
//! ever stored, and a key pair that an earlier Hub stored is reduced to it.
//!
//! Library-owned PEM and DER buffers are bounded and wiped. rcgen keeps an
//! internal DER vector and signing key without a wiping API; that dependency
//! residue cannot be erased here. Avoid its PEM parser/serializer, which would
//! introduce additional unwiped DER and base64 allocations.

use std::{
    fmt,
    fs::File,
    io::{Read, Write},
    os::unix::fs::MetadataExt,
    path::Path,
};

#[cfg(not(test))]
use crate::auth::credential_keys::SystemBackupExclusion;
use crate::auth::credential_keys::{BackupExclusion, ExclusionState};
use crate::platform::private_directory::{self, EntryState, PrivateDirectory};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use zeroize::Zeroizing;

const PRIVATE_KEY_BEGIN: &str = concat!("-----BEGIN ", "PRIVATE KEY-----");
const PRIVATE_KEY_END: &str = concat!("-----END ", "PRIVATE KEY-----");
const PUBLIC_KEY_BEGIN: &str = "-----BEGIN PUBLIC KEY-----";
const PUBLIC_KEY_END: &str = "-----END PUBLIC KEY-----";
/// What comes before the point in every P-256 SubjectPublicKeyInfo (RFC 5480).
const P256_PUBLIC_KEY_PREFIX: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];
/// An uncompressed P-256 point: 0x04, then X and Y.
const P256_POINT_BYTES: usize = 65;

const KEY_NAME: &str = "fleet-command-key.pem";
const LOCK_NAME: &str = "fleet-command-key.lock";
const MAX_KEY_BYTES: u64 = 4096;

/// The public half, which is all the Hub keeps.
pub struct CommandPublicKey {
    pem: String,
    /// The uncompressed P-256 point, as Tesla reports a registered key.
    point: Vec<u8>,
}

impl CommandPublicKey {
    fn of(key: &rcgen::KeyPair) -> Self {
        Self {
            pem: key.public_key_pem(),
            point: key.public_key_raw().to_vec(),
        }
    }

    pub fn public_pem(&self) -> &str {
        &self.pem
    }

    /// The public point as lowercase hex, the form Tesla's partner
    /// `public_key` answer uses.
    pub fn public_point_hex(&self) -> String {
        self.point
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn synthetic_for_test(point: Vec<u8>) -> Self {
        Self {
            pem: String::new(),
            point,
        }
    }
}

impl fmt::Debug for CommandPublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CommandPublicKey([redacted])")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FleetKeyError {
    #[error("fleet_partner_key_storage")]
    Storage,
    #[error("fleet_partner_key_backup_exclusion")]
    BackupExclusion,
    #[error("fleet_partner_key_unsafe")]
    Unsafe,
    #[error("fleet_partner_key_invalid")]
    Invalid,
    #[error("fleet_partner_key_busy")]
    Busy,
    #[error("fleet_partner_key_generation")]
    Generation,
}

/// Create once, or export the existing P-256 identity after verifying backup
/// exclusion and durability. The private half of a new key is dropped at once,
/// and that of a key pair an earlier Hub stored is replaced by the public one:
/// the registered key stays the same. An empty or torn legacy file is refused with
/// `fleet_partner_key_invalid`, left unchanged, and never silently rotated.
pub fn ensure_command_key(data_dir: &Path) -> Result<CommandPublicKey, FleetKeyError> {
    #[cfg(not(test))]
    let exclusion = SystemBackupExclusion;
    // Unit tests cannot run platform tools. Explicit refusal and ordering tests
    // exercise the same barrier through the injected adapter below.
    #[cfg(test)]
    let exclusion = TestExclusion;
    ensure_command_key_with(data_dir, &exclusion)
}

/// Drops the private half of a key pair that an earlier Hub stored. Creates
/// nothing where no key is stored.
pub(crate) fn drop_stored_private_half(data_dir: &Path) -> Result<(), FleetKeyError> {
    let Some(secrets) = private_directory::open_validated_read_only(&data_dir.join("secrets"))
        .map_err(|_| FleetKeyError::Storage)?
    else {
        return Ok(());
    };
    match secrets
        .inspect_entry(KEY_NAME)
        .map_err(|_| FleetKeyError::Storage)?
    {
        EntryState::Absent => Ok(()),
        EntryState::Unsafe(_) => Err(FleetKeyError::Unsafe),
        EntryState::Regular(fd) => {
            if read_key(&File::from(fd))?.private_half {
                ensure_command_key(data_dir)?;
            }
            Ok(())
        }
    }
}

pub(crate) fn ensure_command_key_with(
    data_dir: &Path,
    exclusion: &dyn BackupExclusion,
) -> Result<CommandPublicKey, FleetKeyError> {
    let parent =
        private_directory::open_validated(data_dir, false).map_err(|_| FleetKeyError::Storage)?;
    let directory = private_directory::open_validated(&data_dir.join("secrets"), true)
        .map_err(|_| FleetKeyError::Storage)?;
    sync_directory(&parent)?;
    // Identical barrier to credential_keys::ensure_backup: verify even when
    // secrets/ is new and no credential vault has ever opened it for writing.
    let state = exclusion
        .ensure_excluded(directory.path())
        .map_err(|_| FleetKeyError::BackupExclusion)?;
    if cfg!(target_os = "macos") && state != ExclusionState::Verified {
        return Err(FleetKeyError::BackupExclusion);
    }
    let lock = match directory
        .inspect_entry(LOCK_NAME)
        .map_err(|_| FleetKeyError::Storage)?
    {
        EntryState::Absent => directory.create_exclusive(LOCK_NAME).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                FleetKeyError::Busy
            } else {
                FleetKeyError::Storage
            }
        })?,
        EntryState::Regular(fd) => File::from(fd),
        EntryState::Unsafe(_) => return Err(FleetKeyError::Unsafe),
    };
    validate_file(&lock)?;
    let _lock = CommandKeyLock::acquire(lock)?;
    // Only our UUID-named abandoned staging files are removed, under the lock.
    for name in directory
        .entry_names()
        .map_err(|_| FleetKeyError::Storage)?
    {
        if name
            .strip_prefix("fleet-command-key-")
            .and_then(|name| name.strip_suffix(".tmp"))
            .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok())
        {
            match directory
                .inspect_entry(&name)
                .map_err(|_| FleetKeyError::Storage)?
            {
                EntryState::Regular(fd) => validate_file(&File::from(fd))?,
                EntryState::Absent => continue,
                EntryState::Unsafe(_) => return Err(FleetKeyError::Unsafe),
            }
            directory
                .remove(&name)
                .map_err(|_| FleetKeyError::Storage)?;
        }
    }
    match directory
        .inspect_entry(KEY_NAME)
        .map_err(|_| FleetKeyError::Storage)?
    {
        EntryState::Regular(fd) => {
            let file = File::from(fd);
            let stored = read_key(&file)?;
            if stored.private_half {
                store_public_key(&directory, &stored.public)?;
                return Ok(stored.public);
            }
            private_directory::durable_sync_fd(std::os::fd::AsFd::as_fd(&file))
                .map_err(|_| FleetKeyError::Storage)?;
            sync_directory(&directory)?;
            Ok(stored.public)
        }
        EntryState::Unsafe(_) => Err(FleetKeyError::Unsafe),
        EntryState::Absent => create_key(&directory),
    }
}

/// The lock on the command key, held for the life of the value.
struct CommandKeyLock(File);

impl Drop for CommandKeyLock {
    /// Releases the lock itself instead of only closing the file. A child that
    /// another thread is starting holds a copy of the descriptor until it runs
    /// its own program, and would keep the lock busy for that moment.
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

impl CommandKeyLock {
    fn acquire(file: File) -> Result<Self, FleetKeyError> {
        if !private_directory::try_lock_exclusive(&file).map_err(|_| FleetKeyError::Storage)? {
            return Err(FleetKeyError::Busy);
        }
        Ok(Self(file))
    }
}

fn sync_directory(directory: &PrivateDirectory) -> Result<(), FleetKeyError> {
    #[cfg(test)]
    if FAIL_DIRECTORY_SYNC.with(|fail| fail.get()) {
        return Err(FleetKeyError::Storage);
    }
    directory.durable_sync().map_err(|_| FleetKeyError::Storage)
}

#[cfg(test)]
thread_local! {
    static FAIL_DIRECTORY_SYNC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
struct TestExclusion;
#[cfg(test)]
impl BackupExclusion for TestExclusion {
    fn ensure_excluded(
        &self,
        _: &Path,
    ) -> Result<ExclusionState, crate::auth::credential_keys::CredentialKeyError> {
        Ok(ExclusionState::Verified)
    }
}

fn validate_file(file: &File) -> Result<(), FleetKeyError> {
    let m = file.metadata().map_err(|_| FleetKeyError::Storage)?;
    if !m.is_file()
        || m.uid() != rustix::process::geteuid().as_raw()
        || m.nlink() != 1
        || m.mode() & 0o7777 != 0o600
    {
        return Err(FleetKeyError::Unsafe);
    }
    Ok(())
}

/// The key file as it was found.
struct StoredKey {
    public: CommandPublicKey,
    /// The file is an earlier Hub's and holds the whole key pair.
    private_half: bool,
}

/// The base64 body between two PEM markers, or `None` when they are not there.
fn pem_body<'a>(pem: &'a str, begin: &str, end: &str) -> Option<&'a str> {
    pem.trim()
        .strip_prefix(begin)
        .and_then(|body| body.strip_suffix(end))
}

fn read_key(file: &File) -> Result<StoredKey, FleetKeyError> {
    validate_file(file)?;
    let mut pem = Zeroizing::new(String::with_capacity(MAX_KEY_BYTES as usize + 1));
    file.take(MAX_KEY_BYTES + 1)
        .read_to_string(&mut pem)
        .map_err(|_| FleetKeyError::Invalid)?;
    if pem.len() as u64 > MAX_KEY_BYTES {
        return Err(FleetKeyError::Invalid);
    }
    let (encoded, private_half) =
        if let Some(body) = pem_body(&pem, PUBLIC_KEY_BEGIN, PUBLIC_KEY_END) {
            (body, false)
        } else {
            let body = pem_body(&pem, PRIVATE_KEY_BEGIN, PRIVATE_KEY_END);
            (body.ok_or(FleetKeyError::Invalid)?, true)
        };
    let mut base64 = Zeroizing::new(Vec::with_capacity(MAX_KEY_BYTES as usize));
    base64.extend(encoded.bytes().filter(|b| !b.is_ascii_whitespace()));
    let mut der = Zeroizing::new(vec![0u8; MAX_KEY_BYTES as usize]);
    let len = STANDARD
        .decode_slice(&base64, &mut der)
        .map_err(|_| FleetKeyError::Invalid)?;
    der.truncate(len);
    if !private_half {
        let point = der
            .strip_prefix(&P256_PUBLIC_KEY_PREFIX)
            .filter(|point| point.len() == P256_POINT_BYTES && point[0] == 0x04)
            .ok_or(FleetKeyError::Invalid)?;
        let public = CommandPublicKey {
            pem: pem.to_string(),
            point: point.to_vec(),
        };
        return Ok(StoredKey {
            public,
            private_half,
        });
    }
    let key = rcgen::KeyPair::from_pkcs8_der_and_sign_algo(
        &rustls::pki_types::PrivatePkcs8KeyDer::from(der.as_slice()),
        &rcgen::PKCS_ECDSA_P256_SHA256,
    )
    .map_err(|_| FleetKeyError::Invalid)?;
    Ok(StoredKey {
        public: CommandPublicKey::of(&key),
        private_half,
    })
}

fn create_key(directory: &PrivateDirectory) -> Result<CommandPublicKey, FleetKeyError> {
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256)
        .map_err(|_| FleetKeyError::Generation)?;
    let public = CommandPublicKey::of(&key);
    store_public_key(directory, &public)?;
    Ok(public)
}

/// Writes the public half beside the key file, makes it durable and renames it
/// into place, over a key pair that an earlier Hub stored if there is one.
fn store_public_key(
    directory: &PrivateDirectory,
    public: &CommandPublicKey,
) -> Result<(), FleetKeyError> {
    let name = format!("fleet-command-key-{}.tmp", uuid::Uuid::new_v4());
    let mut file = directory
        .create_exclusive(&name)
        .map_err(|_| FleetKeyError::Storage)?;
    let result = (|| {
        file.write_all(public.pem.as_bytes())
            .map_err(|_| FleetKeyError::Storage)?;
        private_directory::durable_sync_fd(std::os::fd::AsFd::as_fd(&file))
            .map_err(|_| FleetKeyError::Storage)?;
        directory
            .rename(&name, KEY_NAME)
            .map_err(|_| FleetKeyError::Storage)?;
        sync_directory(directory)
    })();
    if result.is_err() {
        // A complete renamed file remains recoverable when the final directory
        // barrier fails. Never remove an identity that may already be durable.
        let _ = directory.remove(&name);
        let _ = sync_directory(directory);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key pair as an earlier Hub stored it.
    fn store_key_pair(data_dir: &Path) -> rcgen::KeyPair {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let dir = private_directory::open_validated(&data_dir.join("secrets"), true).unwrap();
        dir.create_exclusive(KEY_NAME)
            .unwrap()
            .write_all(Zeroizing::new(key.serialize_pem()).as_bytes())
            .unwrap();
        key
    }

    fn stored_text(data_dir: &Path) -> Zeroizing<String> {
        Zeroizing::new(std::fs::read_to_string(data_dir.join("secrets").join(KEY_NAME)).unwrap())
    }

    #[test]
    fn fleet_keys_is_p256_public_only_and_reused() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = crate::private_tempdir().expect("synthetic data directory");
        let first = ensure_command_key(tmp.path()).expect("create test key");
        let second = ensure_command_key(tmp.path()).expect("reuse test key");
        assert!(first.public_pem() == second.public_pem());
        assert!(first.public_pem().starts_with("-----BEGIN PUBLIC KEY-----"));
        let path = tmp.path().join("secrets/fleet-command-key.pem");
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(
            stored_text(tmp.path()).as_str() == first.public_pem(),
            "the file holds the public half alone"
        );
        // The uncompressed point Tesla reports: 0x04, then X and Y.
        let hex = first.public_point_hex();
        assert!(hex.len() == 130 && hex.starts_with("04") && hex == second.public_point_hex());
        assert!(
            crate::storage::data_recovery::CAR_CONTROL_SECRET_FILES
                .contains(&"fleet-command-key.pem")
        );
    }

    #[test]
    fn fleet_keys_keep_the_identity_and_drop_the_private_half_of_an_earlier_key_pair() {
        // By the owner's next key export or registration, and by a sign-out.
        for by_sign_out in [false, true] {
            let tmp = crate::private_tempdir().unwrap();
            let key = store_key_pair(tmp.path());
            if by_sign_out {
                drop_stored_private_half(tmp.path()).unwrap();
            } else {
                assert!(
                    ensure_command_key(tmp.path()).unwrap().public_pem() == key.public_key_pem()
                );
            }
            assert!(stored_text(tmp.path()).as_str() == key.public_key_pem());
            let stored = ensure_command_key(tmp.path()).unwrap();
            assert!(stored.public_pem() == key.public_key_pem());
            let point: String = key
                .public_key_raw()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            assert_eq!(stored.public_point_hex(), point);
        }
    }

    #[test]
    fn fleet_keys_sign_out_creates_no_key() {
        let tmp = crate::private_tempdir().unwrap();
        drop_stored_private_half(tmp.path()).unwrap();
        assert!(!tmp.path().join("secrets").exists());
        private_directory::open_validated(&tmp.path().join("secrets"), true).unwrap();
        drop_stored_private_half(tmp.path()).unwrap();
        assert!(
            std::fs::read_dir(tmp.path().join("secrets"))
                .unwrap()
                .next()
                .is_none()
        );
    }

    #[test]
    fn fleet_keys_refuses_invalid_material_without_replacing_it() {
        for contents in [
            String::new(),
            format!("{PRIVATE_KEY_BEGIN}\nMIGH"),
            "synthetic-invalid-pem".to_owned(),
            "x".repeat(4097),
            rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P384_SHA384)
                .unwrap()
                .serialize_pem(),
            rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P384_SHA384)
                .unwrap()
                .public_key_pem(),
        ] {
            let tmp = crate::private_tempdir().unwrap();
            let dir = private_directory::open_validated(&tmp.path().join("secrets"), true).unwrap();
            dir.create_exclusive(KEY_NAME)
                .unwrap()
                .write_all(contents.as_bytes())
                .unwrap();
            assert!(matches!(
                ensure_command_key(tmp.path()),
                Err(FleetKeyError::Invalid)
            ));
            assert!(
                std::fs::read_to_string(tmp.path().join("secrets").join(KEY_NAME)).unwrap()
                    == contents
            );
        }
    }

    #[test]
    fn fleet_keys_refuses_symlinks_directories_and_hardlinks() {
        use std::os::unix::fs::symlink;
        for kind in 0..4 {
            let tmp = crate::private_tempdir().unwrap();
            let dir = private_directory::open_validated(&tmp.path().join("secrets"), true).unwrap();
            let path = dir.path().join(KEY_NAME);
            let outside = tmp.path().join("synthetic-target");
            std::fs::write(&outside, "synthetic-unchanged").unwrap();
            match kind {
                0 => symlink(&outside, &path).unwrap(),
                1 => std::fs::create_dir(&path).unwrap(),
                2 => std::fs::hard_link(&outside, &path).unwrap(),
                _ => symlink(&outside, dir.path().join(LOCK_NAME)).unwrap(),
            }
            assert!(matches!(
                ensure_command_key(tmp.path()),
                Err(FleetKeyError::Unsafe)
            ));
            assert!(std::fs::read_to_string(&outside).unwrap() == "synthetic-unchanged");
        }
    }

    #[test]
    fn fleet_keys_refuses_wide_permissions_and_busy_writer() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = crate::private_tempdir().unwrap();
        ensure_command_key(tmp.path()).unwrap();
        let path = tmp.path().join("secrets").join(KEY_NAME);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(matches!(
            ensure_command_key(tmp.path()),
            Err(FleetKeyError::Unsafe)
        ));
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let lock = File::open(tmp.path().join("secrets").join(LOCK_NAME)).unwrap();
        assert!(private_directory::try_lock_exclusive(&lock).unwrap());
        assert!(matches!(
            ensure_command_key(tmp.path()),
            Err(FleetKeyError::Busy)
        ));
    }

    /// A child that is just starting still holds a copy of the descriptor: the
    /// key is free all the same once its holder lets it go.
    #[test]
    fn fleet_keys_lock_is_free_while_a_copy_of_its_descriptor_lives() {
        let tmp = crate::private_tempdir().unwrap();
        ensure_command_key(tmp.path()).unwrap();
        let path = tmp.path().join("secrets").join(LOCK_NAME);
        let held = CommandKeyLock::acquire(File::open(&path).unwrap()).unwrap();
        let copy = held.0.try_clone().unwrap();
        assert!(matches!(
            ensure_command_key(tmp.path()),
            Err(FleetKeyError::Busy)
        ));
        drop(held);
        assert!(ensure_command_key(tmp.path()).is_ok());
        drop(copy);
    }

    #[test]
    fn fleet_keys_refuses_unavailable_storage_and_directory_symlink() {
        let tmp = crate::private_tempdir().unwrap();
        let file = tmp.path().join("synthetic-file");
        std::fs::write(&file, "synthetic-data").unwrap();
        assert!(matches!(
            ensure_command_key(&file),
            Err(FleetKeyError::Storage)
        ));
        let target = tmp.path().join("synthetic-directory");
        std::fs::create_dir(&target).unwrap();
        std::os::unix::fs::symlink(&target, tmp.path().join("secrets")).unwrap();
        assert!(matches!(
            ensure_command_key(tmp.path()),
            Err(FleetKeyError::Storage)
        ));
        assert!(std::fs::read_dir(target).unwrap().next().is_none());
    }

    #[test]
    fn fleet_keys_barriers_are_ordered_before_export_and_on_reuse() {
        use std::{cell::RefCell, rc::Rc};
        let tmp = crate::private_tempdir().unwrap();
        let events = Rc::new(RefCell::new(Vec::new()));
        let observed = events.clone();
        let data = tmp.path().to_owned();
        let _observer = private_directory::observe_for_test(Box::new(move |operation, path| {
            if operation == "directory_barrier" && path == data {
                // A parent sync before mkdir would fail this assertion.
                assert!(data.join("secrets").is_dir());
            }
            observed
                .borrow_mut()
                .push((operation.to_owned(), path.to_owned()));
        }));
        struct OrderedExclusion(Rc<RefCell<Vec<(String, std::path::PathBuf)>>>);
        impl BackupExclusion for OrderedExclusion {
            fn ensure_excluded(
                &self,
                path: &Path,
            ) -> Result<ExclusionState, crate::auth::credential_keys::CredentialKeyError>
            {
                assert!(path.is_dir());
                assert!(!path.join(KEY_NAME).exists());
                self.0
                    .borrow_mut()
                    .push(("exclusion".to_owned(), path.to_owned()));
                Ok(ExclusionState::Verified)
            }
        }
        let exclusion = OrderedExclusion(events.clone());
        ensure_command_key_with(tmp.path(), &exclusion).unwrap();
        let events_ref = events.borrow();
        let parent = events_ref
            .iter()
            .position(|(op, path)| op == "directory_barrier" && path == tmp.path())
            .unwrap();
        let exclusion = events_ref
            .iter()
            .position(|(op, _)| op == "exclusion")
            .unwrap();
        let create = events_ref
            .iter()
            .position(|(op, path)| {
                op == "create" && path.extension().is_some_and(|ext| ext == "tmp")
            })
            .unwrap();
        let file = events_ref
            .iter()
            .position(|(op, _)| op == "file_barrier")
            .unwrap();
        let rename = events_ref
            .iter()
            .position(|(op, _)| op == "rename")
            .unwrap();
        let final_sync = events_ref
            .iter()
            .rposition(|(op, path)| {
                op == "directory_barrier" && path == &tmp.path().join("secrets")
            })
            .unwrap();
        assert!(
            parent < exclusion
                && exclusion < create
                && create < file
                && file < rename
                && rename < final_sync
        );
        drop(events_ref);
        events.borrow_mut().clear();
        ensure_command_key(tmp.path()).unwrap();
        let events = events.borrow();
        let file = events
            .iter()
            .position(|(op, _)| op == "file_barrier")
            .unwrap();
        let final_sync = events
            .iter()
            .rposition(|(op, path)| {
                op == "directory_barrier" && path == &tmp.path().join("secrets")
            })
            .unwrap();
        assert!(file < final_sync);
        assert!(
            !events
                .iter()
                .any(|(op, _)| op == "create" || op == "rename")
        );
    }

    #[test]
    fn fleet_keys_refusing_exclusion_never_publishes_or_exports() {
        struct Refuse(bool);
        impl BackupExclusion for Refuse {
            fn ensure_excluded(
                &self,
                path: &Path,
            ) -> Result<ExclusionState, crate::auth::credential_keys::CredentialKeyError>
            {
                assert!(path.is_dir());
                if self.0 {
                    Err(crate::auth::credential_keys::CredentialKeyError::BackupExclusionFailed)
                } else {
                    Ok(ExclusionState::NotApplicable)
                }
            }
        }
        let tmp = crate::private_tempdir().unwrap();
        assert!(matches!(
            ensure_command_key_with(tmp.path(), &Refuse(true)),
            Err(FleetKeyError::BackupExclusion)
        ));
        assert!(!tmp.path().join("secrets").join(KEY_NAME).exists());
        #[cfg(target_os = "macos")]
        assert!(matches!(
            ensure_command_key_with(tmp.path(), &Refuse(false)),
            Err(FleetKeyError::BackupExclusion)
        ));
        ensure_command_key(tmp.path()).unwrap();
        assert!(matches!(
            ensure_command_key_with(tmp.path(), &Refuse(true)),
            Err(FleetKeyError::BackupExclusion)
        ));
    }

    #[test]
    fn fleet_keys_directory_failure_exports_nothing_and_preserves_complete_key() {
        struct FailAfterExclusion;
        impl BackupExclusion for FailAfterExclusion {
            fn ensure_excluded(
                &self,
                _: &Path,
            ) -> Result<ExclusionState, crate::auth::credential_keys::CredentialKeyError>
            {
                FAIL_DIRECTORY_SYNC.with(|fail| fail.set(true));
                Ok(ExclusionState::Verified)
            }
        }
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                FAIL_DIRECTORY_SYNC.with(|fail| fail.set(false));
            }
        }
        for reuse in [false, true] {
            let tmp = crate::private_tempdir().unwrap();
            let before = reuse.then(|| ensure_command_key(tmp.path()).unwrap());
            let reset = Reset;
            assert!(matches!(
                ensure_command_key_with(tmp.path(), &FailAfterExclusion),
                Err(FleetKeyError::Storage)
            ));
            drop(reset);
            let file = File::open(tmp.path().join("secrets").join(KEY_NAME)).unwrap();
            let preserved = read_key(&file).unwrap().public;
            let recovered = ensure_command_key(tmp.path()).unwrap();
            assert_eq!(preserved.public_pem(), recovered.public_pem());
            if let Some(before) = before {
                assert_eq!(before.public_pem(), recovered.public_pem());
            }
        }
    }

    #[test]
    fn fleet_keys_removes_crash_temporaries_and_never_publishes_before_file_barrier() {
        let tmp = crate::private_tempdir().unwrap();
        let dir = private_directory::open_validated(&tmp.path().join("secrets"), true).unwrap();
        let stale = format!("fleet-command-key-{}.tmp", uuid::Uuid::new_v4());
        dir.create_exclusive(&stale)
            .unwrap()
            .write_all(b"torn")
            .unwrap();
        let (result, _) =
            private_directory::with_sync_faults(true, || ensure_command_key(tmp.path()));
        assert!(matches!(result, Err(FleetKeyError::Storage)));
        assert!(!dir.path().join(KEY_NAME).exists());
        assert!(!dir.path().join(stale).exists());
        assert!(
            !dir.entry_names()
                .unwrap()
                .iter()
                .any(|name| name.ends_with(".tmp"))
        );
        ensure_command_key(tmp.path()).unwrap();
    }

    #[test]
    fn fleet_keys_first_caller_race_is_busy_not_storage() {
        use std::sync::{Arc, Barrier};
        let tmp = crate::private_tempdir().unwrap();
        private_directory::open_validated(&tmp.path().join("secrets"), true).unwrap();
        let barrier = Arc::new(Barrier::new(2));
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let path = tmp.path().to_owned();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    let _observer =
                        private_directory::observe_for_test(Box::new(move |op, path| {
                            if op == "create"
                                && path.file_name().is_some_and(|name| name == LOCK_NAME)
                            {
                                barrier.wait(); // Both have observed Absent before either creates.
                            }
                        }));
                    ensure_command_key(&path)
                })
            })
            .collect();
        let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|r| matches!(r, Err(FleetKeyError::Busy)))
                .count(),
            1
        );
    }

    #[test]
    fn fleet_keys_durability_failure_exports_nothing_and_can_retry() {
        let tmp = crate::private_tempdir().unwrap();
        let (result, _) =
            private_directory::with_sync_faults(true, || ensure_command_key(tmp.path()));
        assert!(matches!(result, Err(FleetKeyError::Storage)));
        assert!(!tmp.path().join("secrets").join(KEY_NAME).exists());
        assert!(ensure_command_key(tmp.path()).is_ok());
    }
}
