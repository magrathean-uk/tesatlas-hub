// SPDX-License-Identifier: AGPL-3.0-only

//! The host-wide claim on a Tesla login (H4 and H5 of the second always-on
//! review).
//!
//! A refresh token is single use: two Hubs that refresh copies of one login
//! spend it twice, and the second is refused for good. The per-user host
//! claim keeps two Hubs of one user apart only while both see the same home
//! and the holder lives. This claim is keyed on the login itself and lives
//! beside the per-user claim, under the home the system's user database
//! gives the account ([`account_home`]), whatever `HOME` a process was
//! started with:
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
//!   replays a token the owner may already have spent. A path that cannot be
//!   read keeps the claim; an unmounted volume that looks empty counts as
//!   removed.
//!
//! Rule: one Hub per Tesla login on a host, run by one OS user. To move a
//! login to another data directory, stop the old Hub and remove its data
//! directory (or its owner record in the claim directory). Hubs of different
//! OS users keep separate claims (the Debian service runs as its own user and
//! may write nothing outside its state directory), so they must not share a
//! login.

use std::{
    fs,
    io::{Read, Write},
    os::{fd::OwnedFd, unix::fs::MetadataExt},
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
    /// The login belongs to the Hub of another data directory, which cannot
    /// be read, so nobody knows whether its store is gone.
    Unreadable,
    /// The claim directory or its files cannot be used safely.
    Unusable,
}

impl LoginClaimRefusal {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Busy => "login_claim_busy",
            Self::Taken => "login_taken_by_another_hub",
            Self::Unreadable => "login_claim_owner_unreadable",
            Self::Unusable => "login_claim_unusable",
        }
    }
}

/// A held login claim: the lock lives as long as the value.
#[derive(Debug)]
pub struct LoginClaim {
    lock: OwnedFd,
    key: String,
}

impl Drop for LoginClaim {
    /// Releases the lock itself, as [`super::claim::FileLock`] does.
    fn drop(&mut self) {
        let _ = flock(&self.lock, FlockOperation::Unlock);
    }
}

/// The login claims of the user whose per-user host claim is `claim_path`:
/// a `logins` folder beside it.
pub fn login_claim_dir(claim_path: &Path) -> PathBuf {
    claim_path
        .parent()
        .map_or_else(|| PathBuf::from("logins"), |parent| parent.join("logins"))
}

/// The home directory the system's user database (`/etc/passwd`) gives the
/// effective user, when it lists one that exists: the claims of one OS user
/// are then found at one path whatever `HOME` a process was started with
/// (H5 of the second always-on review). `None` on macOS, whose Hub uses no
/// always-on claim.
pub fn account_home() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return None;
    }
    let passwd = fs::read_to_string("/etc/passwd").ok()?;
    home_for_uid(&passwd, own_uid()).filter(|home| home.is_dir())
}

fn home_for_uid(passwd: &str, uid: u32) -> Option<PathBuf> {
    passwd.lines().find_map(|line| {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() < 7 || fields[2].parse::<u32>().ok() != Some(uid) {
            return None;
        }
        let home = Path::new(fields[5]);
        home.is_absolute().then(|| home.to_path_buf())
    })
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

/// Makes or checks the claim directory: a real directory (never a link) of
/// this user that no other user can write.
fn prepare_dir(dir: &Path) -> Result<(), LoginClaimRefusal> {
    use std::os::unix::fs::DirBuilderExt;
    if fs::symlink_metadata(dir).is_err() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(|_| LoginClaimRefusal::Unusable)?;
    }
    let metadata = fs::symlink_metadata(dir).map_err(|_| LoginClaimRefusal::Unusable)?;
    if !metadata.file_type().is_dir() || metadata.uid() != own_uid() || metadata.mode() & 0o022 != 0 {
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
        let claim = Self { lock, key };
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
                // Only a store known to be gone passes the login on. There is
                // none below a path of which a part is a file.
                match owner.join("hub.sqlite").try_exists() {
                    Ok(false) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::NotADirectory => {}
                    Ok(true) => return Err(LoginClaimRefusal::Taken),
                    Err(_) => return Err(LoginClaimRefusal::Unreadable),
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
    use std::os::unix::fs::PermissionsExt;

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

    /// A first directory whose store cannot be looked at keeps its login: only
    /// a store known to be gone passes it on. A link to itself gives an error
    /// for every user, root included.
    #[test]
    fn a_data_directory_that_cannot_be_read_keeps_its_login() {
        let root = tempfile::tempdir().unwrap();
        let claims = root.path().join("logins");
        let (first, second) = (data(root.path(), "first"), data(root.path(), "second"));
        drop(LoginClaim::acquire(&claims, &LOGIN, &first).unwrap());
        fs::remove_dir_all(&first).unwrap();
        std::os::unix::fs::symlink(&first, &first).unwrap();
        assert!(first.join("hub.sqlite").try_exists().is_err());
        assert_eq!(
            LoginClaim::acquire(&claims, &LOGIN, &second).unwrap_err(),
            LoginClaimRefusal::Unreadable
        );
        // A file in its place holds no store, so the login passes on.
        fs::remove_file(&first).unwrap();
        fs::write(&first, b"").unwrap();
        assert!(LoginClaim::acquire(&claims, &LOGIN, &second).is_ok());
    }

    /// A child that is just starting still holds a copy of the descriptor: the
    /// login is free all the same once its Hub lets it go.
    #[test]
    fn a_released_login_is_free_while_a_copy_of_its_descriptor_lives() {
        let root = tempfile::tempdir().unwrap();
        let claims = root.path().join("logins");
        let hub = data(root.path(), "hub");
        let held = LoginClaim::acquire(&claims, &LOGIN, &hub).unwrap();
        let copy = held.lock.try_clone().unwrap();
        assert_eq!(LoginClaim::acquire(&claims, &LOGIN, &hub).unwrap_err(), LoginClaimRefusal::Busy);
        drop(held);
        assert!(LoginClaim::acquire(&claims, &LOGIN, &hub).is_ok());
        drop(copy);
    }

    /// The claim directory is private to the user, one another user can
    /// write is refused, and a link never stands for a claim file.
    #[test]
    fn the_claim_directory_is_checked() {
        let root = tempfile::tempdir().unwrap();
        let first = data(root.path(), "first");
        let claims = login_claim_dir(&root.path().join("state/tesatlas-hub/host-claim.lock"));
        assert_eq!(claims, root.path().join("state/tesatlas-hub/logins"));
        drop(LoginClaim::acquire(&claims, &LOGIN, &first).unwrap());
        let mode = fs::symlink_metadata(&claims).unwrap().mode() & 0o7777;
        assert_eq!(mode, 0o700, "made private");
        // A directory others can write is refused.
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

    /// H5: the claims of an OS user are found from the user database, not
    /// from `HOME`.
    #[test]
    fn the_account_home_comes_from_the_user_database() {
        let passwd = "root:x:0:0:root:/root:/bin/sh\n\
                      tesatlas:x:998:998::/var/lib/tesatlas-hub:/usr/sbin/nologin\n\
                      odd:x:997:997::relative:/bin/sh\n";
        assert_eq!(home_for_uid(passwd, 998), Some(PathBuf::from("/var/lib/tesatlas-hub")));
        assert_eq!(home_for_uid(passwd, 0), Some(PathBuf::from("/root")));
        assert_eq!(home_for_uid(passwd, 997), None, "a relative home is not used");
        assert_eq!(home_for_uid(passwd, 5), None);
    }
}
