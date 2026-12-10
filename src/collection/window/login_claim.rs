// SPDX-License-Identifier: AGPL-3.0-only

//! The host-wide claim on a Tesla login (H4 and H5 of the second always-on
//! review).
//!
//! A refresh token is single use: two Hubs that refresh copies of one login
//! spend it twice, and the second is refused for good. The per-user host
//! claim keeps two Hubs of one user apart only while both see the same home
//! and the holder lives. This claim is keyed on the login itself and lives in
//! one directory for the whole host, whatever `HOME` says:
//!
//! - the login is the fingerprint of the refresh token that began the
//!   credential chain (the token a take-over copied in, followed back through
//!   the chain's successful refreshes), so every Hub that took over the same
//!   source login computes the same key, whatever it refreshed since;
//! - `login-<key>.lock` is held (`flock`) for the always-on controller's life
//!   and serialises the owner check;
//! - `login-<key>.owner` names the data directory that took the login first.
//!   Another data directory is refused while that directory still holds a
//!   store, also after its Hub stopped or crashed, so a waiting Hub never
//!   replays a token the owner may already have spent.
//!
//! Rule: one Hub per Tesla login per host. To move a login to another data
//! directory, stop the old Hub and remove its data directory (or its owner
//! record in the claim directory). Files another user created are not opened
//! and refuse the claim.

use std::{
    fs,
    io::{Read, Write},
    os::{
        fd::OwnedFd,
        unix::fs::{MetadataExt, PermissionsExt},
    },
    path::{Path, PathBuf},
};

use rusqlite::{Connection, OptionalExtension};
use rustix::{
    fs::{FlockOperation, Mode, OFlags, flock, open},
    io::Errno,
};

/// Why the login claim was not taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginClaimRefusal {
    /// Another Hub on this host holds the login now.
    Busy,
    /// The login belongs to the Hub of another data directory.
    Taken,
    /// The claim directory or its files cannot be used safely.
    Unusable,
}

impl LoginClaimRefusal {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Busy => "login_claim_busy",
            Self::Taken => "login_taken_by_another_hub",
            Self::Unusable => "login_claim_unusable",
        }
    }
}

/// A held login claim: the lock lives as long as the value.
#[derive(Debug)]
pub struct LoginClaim {
    _lock: OwnedFd,
    key: String,
}

/// The fixed host-wide claim directory.
pub fn default_login_claim_dir() -> PathBuf {
    PathBuf::from("/var/tmp/tesatlas-hub-logins")
}

/// The login of the store's Owner API pair: the fingerprint of the refresh
/// token that began its chain; `None` when no pair with a refresh token is
/// stored (or the store predates the credential tables).
pub fn owner_login_key(connection: &Connection) -> rusqlite::Result<Option<[u8; 32]>> {
    let present: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'credential_pairs')",
        [],
        |row| row.get(0),
    )?;
    if !present {
        return Ok(None);
    }
    let root: Option<Option<Vec<u8>>> = connection
        .query_row(
            "WITH RECURSIVE chain(generation, fingerprint, depth) AS (
                 SELECT generation, refresh_fingerprint, 0 FROM credential_pairs
                  WHERE account_id = 1 AND slot = 'owner_api'
                 UNION ALL
                 SELECT a.input_generation, f.fingerprint, chain.depth + 1
                   FROM credential_refresh_attempts a
                   JOIN outbound_request_receipts r ON r.id = a.receipt_id AND r.outcome = 'success'
                   JOIN credential_refresh_fences f ON f.fence_id = a.fence_id
                   JOIN chain ON a.output_generation = chain.generation
                  WHERE a.account_id = 1 AND a.slot = 'owner_api' AND chain.depth < 1000000
             )
             SELECT fingerprint FROM chain ORDER BY depth DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(root
        .flatten()
        .and_then(|bytes| <[u8; 32]>::try_from(bytes.as_slice()).ok()))
}

/// The claim key of a login: a hash of its fingerprint, so the file names
/// say nothing about the token.
fn claim_key(login: &[u8; 32]) -> String {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(b"tesatlas-hub login claim v1\n");
    hash.update(login);
    hex::encode(&hash.finalize()[..16])
}

fn own_uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

/// Makes or checks the claim directory: a real directory (never a link),
/// either this user's or sticky, so no other user can replace this user's
/// files in it.
fn prepare_dir(dir: &Path) -> Result<(), LoginClaimRefusal> {
    match fs::symlink_metadata(dir) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            match fs::create_dir(dir) {
                Ok(()) => {
                    fs::set_permissions(dir, fs::Permissions::from_mode(0o1777))
                        .map_err(|_| LoginClaimRefusal::Unusable)?;
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(_) => return Err(LoginClaimRefusal::Unusable),
            }
        }
        Err(_) => return Err(LoginClaimRefusal::Unusable),
    }
    let metadata = fs::symlink_metadata(dir).map_err(|_| LoginClaimRefusal::Unusable)?;
    let sticky = metadata.mode() & 0o1000 != 0;
    let foreign_writable = metadata.mode() & 0o022 != 0;
    if !metadata.file_type().is_dir()
        || (metadata.uid() != own_uid() && metadata.uid() != 0 && !sticky)
        || (foreign_writable && !sticky)
    {
        return Err(LoginClaimRefusal::Unusable);
    }
    Ok(())
}

/// Opens a file of this user in the claim directory, never through a link.
fn open_own(path: &Path, flags: OFlags) -> Result<OwnedFd, LoginClaimRefusal> {
    let fd = open(path, flags | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::from_raw_mode(0o600))
        .map_err(|_| LoginClaimRefusal::Taken)?;
    let file = fs::File::from(fd);
    let metadata = file.metadata().map_err(|_| LoginClaimRefusal::Unusable)?;
    if !metadata.file_type().is_file() || metadata.uid() != own_uid() {
        return Err(LoginClaimRefusal::Taken);
    }
    Ok(OwnedFd::from(file))
}

fn canonical(data_dir: &Path) -> PathBuf {
    fs::canonicalize(data_dir).unwrap_or_else(|_| data_dir.to_path_buf())
}

impl LoginClaim {
    /// Claims `login` for the Hub of `data_dir` in `dir`.
    pub fn acquire(dir: &Path, login: &[u8; 32], data_dir: &Path) -> Result<Self, LoginClaimRefusal> {
        prepare_dir(dir)?;
        let key = claim_key(login);
        let lock = open_own(
            &dir.join(format!("login-{key}.lock")),
            OFlags::RDWR | OFlags::CREATE,
        )?;
        match flock(&lock, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => {}
            Err(Errno::WOULDBLOCK) => return Err(LoginClaimRefusal::Busy),
            Err(_) => return Err(LoginClaimRefusal::Unusable),
        }
        let claim = Self { _lock: lock, key };
        claim.check_owner(dir, data_dir)?;
        Ok(claim)
    }

    /// Whether this claim is for `login`.
    pub fn is_for(&self, login: &[u8; 32]) -> bool {
        self.key == claim_key(login)
    }

    /// Checks (and, when free, writes) the owner record under the lock: the
    /// login stays the first data directory's while that one holds a store.
    /// Read again at every check, so the record never ages out of a
    /// temporary-files sweep while its Hub runs.
    pub fn check_owner(&self, dir: &Path, data_dir: &Path) -> Result<(), LoginClaimRefusal> {
        let path = dir.join(format!("login-{}.owner", self.key));
        let me = canonical(data_dir);
        match open_own(&path, OFlags::RDONLY) {
            Ok(fd) => {
                let mut text = String::new();
                fs::File::from(fd)
                    .read_to_string(&mut text)
                    .map_err(|_| LoginClaimRefusal::Unusable)?;
                let owner = PathBuf::from(text.trim_end_matches('\n'));
                if owner == me {
                    return Ok(());
                }
                if owner.join("hub.sqlite").exists() {
                    return Err(LoginClaimRefusal::Taken);
                }
                tracing::warn!(
                    "login claim: the Hub that held this login has no store any more; this Hub takes it"
                );
            }
            Err(LoginClaimRefusal::Taken) if fs::symlink_metadata(&path).is_ok() => {
                return Err(LoginClaimRefusal::Taken);
            }
            Err(_) => {}
        }
        let staging = dir.join(format!(
            "login-{}.owner.{}.{}",
            self.key,
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        let written = (|| -> Result<(), LoginClaimRefusal> {
            let fd = open_own(&staging, OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL)?;
            let mut file = fs::File::from(fd);
            let mut line = me.as_os_str().as_encoded_bytes().to_vec();
            line.push(b'\n');
            file.write_all(&line).map_err(|_| LoginClaimRefusal::Unusable)?;
            file.sync_all().map_err(|_| LoginClaimRefusal::Unusable)?;
            fs::rename(&staging, &path).map_err(|_| LoginClaimRefusal::Taken)
        })();
        if written.is_err() {
            let _ = fs::remove_file(&staging);
        }
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOGIN: [u8; 32] = [7; 32];

    fn data(root: &Path, name: &str) -> PathBuf {
        let dir = root.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("hub.sqlite"), b"").unwrap();
        dir
    }

    /// H4: the login stays the first data directory's after its Hub let the
    /// lock go (a stop or a crash), until that directory's store is gone.
    #[test]
    fn a_login_stays_with_its_first_data_directory() {
        let root = tempfile::tempdir().unwrap();
        let claims = root.path().join("logins");
        let (first, second) = (data(root.path(), "first"), data(root.path(), "second"));
        let held = LoginClaim::acquire(&claims, &LOGIN, &first).unwrap();
        assert_eq!(
            LoginClaim::acquire(&claims, &LOGIN, &second).unwrap_err(),
            LoginClaimRefusal::Busy
        );
        drop(held);
        assert_eq!(
            LoginClaim::acquire(&claims, &LOGIN, &second).unwrap_err(),
            LoginClaimRefusal::Taken,
            "the waiting Hub took a login the stopped one may have spent"
        );
        // The first Hub restarts and takes it again; another login is free.
        drop(LoginClaim::acquire(&claims, &LOGIN, &first).unwrap());
        assert!(LoginClaim::acquire(&claims, &[8; 32], &second).is_ok());
        // Its store gone, the first Hub's login passes on.
        fs::remove_file(first.join("hub.sqlite")).unwrap();
        assert!(LoginClaim::acquire(&claims, &LOGIN, &second).is_ok());
        assert_eq!(
            LoginClaim::acquire(&claims, &LOGIN, &first).unwrap_err(),
            LoginClaimRefusal::Taken
        );
    }

    /// The claim directory is used only when no other user can swap files
    /// in it, and a link never stands for a claim file.
    #[test]
    fn the_claim_directory_is_checked() {
        let root = tempfile::tempdir().unwrap();
        let first = data(root.path(), "first");
        let claims = root.path().join("logins");
        drop(LoginClaim::acquire(&claims, &LOGIN, &first).unwrap());
        let mode = fs::symlink_metadata(&claims).unwrap().mode() & 0o7777;
        assert_eq!(mode, 0o1777, "made sticky and shared");
        // A world-writable directory that is not sticky is refused.
        let open_dir = root.path().join("open");
        fs::create_dir(&open_dir).unwrap();
        fs::set_permissions(&open_dir, fs::Permissions::from_mode(0o777)).unwrap();
        assert_eq!(
            LoginClaim::acquire(&open_dir, &LOGIN, &first).unwrap_err(),
            LoginClaimRefusal::Unusable
        );
        // A link in place of the lock file is never followed.
        let linked = root.path().join("linked");
        fs::create_dir(&linked).unwrap();
        let key = claim_key(&LOGIN);
        std::os::unix::fs::symlink(root.path().join("elsewhere"), linked.join(format!("login-{key}.lock")))
            .unwrap();
        assert!(LoginClaim::acquire(&linked, &LOGIN, &first).is_err());
        assert!(!root.path().join("elsewhere").exists());
    }
}
