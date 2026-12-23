// SPDX-License-Identifier: AGPL-3.0-only

//! Hash-chained append-only JSON-lines ledgers and atomic file helpers.
//!
//! Each line holds its number, the previous line's digest, the entry and its
//! own digest over the canonical form of the first three. Files are 0600 and
//! every append and replace is synced, with the directory synced after a
//! create or rename. A last line without its newline was cut short by a full
//! disk or a power loss before its writer was told it was kept: readers leave
//! it out and the next append removes it.

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};

pub const GENESIS_DIGEST: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedgerError {
    Missing,
    Broken,
    Io,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line<E> {
    pub n: u64,
    pub prev: String,
    pub entry: E,
    pub digest: String,
}

#[derive(Serialize)]
struct Unsealed<'a, E> {
    n: u64,
    prev: &'a str,
    entry: &'a E,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn seal<E: Serialize>(n: u64, prev: &str, entry: E) -> Result<Line<E>, LedgerError> {
    let canonical = serde_jcs::to_vec(&Unsealed {
        n,
        prev,
        entry: &entry,
    })
    .map_err(|_| LedgerError::Io)?;
    Ok(Line {
        n,
        prev: prev.to_owned(),
        digest: sha256_hex(&canonical),
        entry,
    })
}

/// Reads the whole ledger and verifies numbering, links and digests. A last
/// line that was cut short is left out.
pub fn read<E: Serialize + DeserializeOwned>(path: &Path) -> Result<Vec<Line<E>>, LedgerError> {
    let bytes = read_bytes(path)?;
    verify(&bytes[..whole_lines(&bytes)])
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, LedgerError> {
    fs::read(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => LedgerError::Missing,
        _ => LedgerError::Io,
    })
}

/// The length up to and including the last newline.
fn whole_lines(bytes: &[u8]) -> usize {
    bytes
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |end| end + 1)
}

fn verify<E: Serialize + DeserializeOwned>(whole: &[u8]) -> Result<Vec<Line<E>>, LedgerError> {
    let text = std::str::from_utf8(whole).map_err(|_| LedgerError::Broken)?;
    if text.is_empty() {
        return Err(LedgerError::Broken);
    }
    let mut lines: Vec<Line<E>> = Vec::new();
    let mut prev = GENESIS_DIGEST.to_owned();
    for (index, raw) in text.lines().enumerate() {
        let line: Line<E> = serde_json::from_str(raw).map_err(|_| LedgerError::Broken)?;
        let expected = seal(index as u64 + 1, &prev, &line.entry)?;
        if line.n != expected.n || line.prev != prev || line.digest != expected.digest {
            return Err(LedgerError::Broken);
        }
        prev = line.digest.clone();
        lines.push(line);
    }
    Ok(lines)
}

fn encode<E: Serialize>(line: &Line<E>) -> Result<Vec<u8>, LedgerError> {
    let mut bytes = serde_json::to_vec(line).map_err(|_| LedgerError::Io)?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub(super) fn parent_dir(path: &Path) -> Result<&Path, LedgerError> {
    let parent = path.parent().ok_or(LedgerError::Io)?;
    Ok(if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    })
}

pub fn sync_parent(path: &Path) -> Result<(), LedgerError> {
    File::open(parent_dir(path)?)
        .and_then(|dir| dir.sync_all())
        .map_err(|_| LedgerError::Io)
}

/// Creates a new ledger with its first entry; fails if the file exists. A
/// file whose first entry could not be written is removed, so that a later
/// attempt is not refused because of it.
pub fn create<E: Serialize>(path: &Path, first: E) -> Result<Line<E>, LedgerError> {
    let line = seal(1, GENESIS_DIGEST, first)?;
    let bytes = encode(&line)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|_| LedgerError::Io)?;
    if file.write_all(&bytes).and_then(|()| file.sync_all()).is_err() {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(LedgerError::Io);
    }
    sync_parent(path)?;
    Ok(line)
}

/// Removes a ledger that does not hold even its first line in full: a power
/// loss stopped its creation, so nothing in it was ever confirmed. Only the
/// ledger's one writer may call this, before it creates the ledger.
pub fn remove_unfinished(path: &Path) -> Result<(), LedgerError> {
    match read_bytes(path) {
        Ok(bytes) if whole_lines(&bytes) == 0 => {
            fs::remove_file(path).map_err(|_| LedgerError::Io)?;
            sync_parent(path)
        }
        Ok(_) | Err(LedgerError::Missing) => Ok(()),
        Err(error) => Err(error),
    }
}

/// Verifies the chain, appends one line and syncs it. Only the ledger's one
/// writer may call this: it first removes a last line that was cut short, and
/// it cuts its own line back when that cannot be written and synced.
pub fn append<E: Serialize + DeserializeOwned + Clone>(
    path: &Path,
    entry: E,
) -> Result<Line<E>, LedgerError> {
    let existing = read_bytes(path)?;
    let whole = whole_lines(&existing);
    let lines = verify::<E>(&existing[..whole])?;
    let head = lines.last().ok_or(LedgerError::Broken)?;
    let line = seal(head.n + 1, &head.digest, entry)?;
    let bytes = encode(&line)?;
    let mut file = OpenOptions::new()
        .append(true)
        .open(path)
        .map_err(|_| LedgerError::Io)?;
    let length = whole as u64;
    if whole < existing.len() {
        file.set_len(length).map_err(|_| LedgerError::Io)?;
        tracing::warn!("removed a last window ledger line that was cut short");
    }
    if file.write_all(&bytes).and_then(|()| file.sync_all()).is_err() {
        let _ = file.set_len(length).and_then(|()| file.sync_all());
        return Err(LedgerError::Io);
    }
    Ok(line)
}

/// The temporary sibling `write_atomic` stages `path` in.
pub fn temp_path(path: &Path) -> PathBuf {
    path.with_extension("tmp")
}

/// Writes `bytes` to the temporary sibling of `path` (0600) and syncs it.
pub fn write_temp(path: &Path, bytes: &[u8]) -> Result<PathBuf, LedgerError> {
    let temporary = temp_path(path);
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&temporary)
        .map_err(|_| LedgerError::Io)?;
    file.write_all(bytes).map_err(|_| LedgerError::Io)?;
    file.sync_all().map_err(|_| LedgerError::Io)?;
    Ok(temporary)
}

/// Replaces `path` atomically with `bytes` (0600), syncing file and directory.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), LedgerError> {
    let temporary = write_temp(path, bytes)?;
    fs::rename(&temporary, path).map_err(|_| LedgerError::Io)?;
    sync_parent(path)
}

/// Creates the directory (and parents) with mode 0700.
pub fn create_private_dir(path: &Path) -> Result<(), LedgerError> {
    fs::create_dir_all(path).map_err(|_| LedgerError::Io)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(|_| LedgerError::Io)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_parent_handles_a_filename_in_the_working_directory() {
        assert_eq!(sync_parent(Path::new("grant.json")), Ok(()));
        assert_eq!(sync_parent(Path::new("./grant.json")), Ok(()));
        assert_eq!(sync_parent(Path::new("/")), Err(LedgerError::Io));
    }

    #[test]
    fn a_last_line_cut_short_is_left_out_and_removed_by_the_next_append() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.jsonl");
        create(&path, "first".to_owned()).unwrap();
        append(&path, "second".to_owned()).unwrap();
        let acknowledged = fs::read(&path).unwrap();
        // The next line cut after each byte before its newline, and a tail that
        // is not text.
        append(&path, "third é".to_owned()).unwrap();
        let complete = fs::read(&path).unwrap();
        let mut tails: Vec<Vec<u8>> = (acknowledged.len() + 1..complete.len())
            .map(|length| complete[..length].to_vec())
            .collect();
        tails.push([acknowledged.as_slice(), &[0, 0xff]].concat());
        for cut in tails {
            fs::write(&path, &cut).unwrap();
            assert_eq!(read::<String>(&path).unwrap().len(), 2);
            append(&path, "third é".to_owned()).unwrap();
            assert_eq!(fs::read(&path).unwrap(), complete);
        }
    }

    #[test]
    fn a_whole_line_that_does_not_verify_is_never_repaired() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger.jsonl");
        create(&path, "first".to_owned()).unwrap();
        append(&path, "second".to_owned()).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        for damaged in [
            text.replace("first", "other"),
            format!("{text}{{\"n\":3\n"),
            format!("{}{{\"n\":3", text.replace("second", "other")),
            text[..text.find('\n').unwrap()].to_owned(),
            String::new(),
        ] {
            fs::write(&path, &damaged).unwrap();
            assert_eq!(read::<String>(&path), Err(LedgerError::Broken));
            assert_eq!(append(&path, "third".to_owned()), Err(LedgerError::Broken));
            assert_eq!(fs::read_to_string(&path).unwrap(), damaged);
        }
    }
}
