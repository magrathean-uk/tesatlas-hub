// SPDX-License-Identifier: AGPL-3.0-only

//! A plaintext retry may reuse space from its own interrupted attempt. The
//! proof lives beside the payload, so publication never transfers it. Check
//! it through held descriptors under the same lock as the writer. Old stages,
//! encrypted restores and ambiguous trees have no eligible proof.

use sha2::{Digest, Sha256};
use std::io::{Read, Write};

use super::*;
use crate::data_recovery::{
    canonical_pack_filename, canonical_schema_22_noop_filename, kept_member_filename,
};

const MARKER: &str = ".plaintext-restore-v1";

pub(in crate::storage::data_recovery) struct PlaintextRetry([u8; 32]);

impl PlaintextRetry {
    pub(in crate::storage::data_recovery) fn before_admission(
        parent: &AdmittedDirectory,
        source: &Path,
        manifest: &[u8],
        destination: &Path,
    ) -> Self {
        let mut digest = Sha256::new();
        for bytes in [
            source.as_os_str().as_encoded_bytes(),
            manifest,
            destination.as_os_str().as_encoded_bytes(),
        ] {
            digest.update(Sha256::digest(bytes));
        }
        let retry = Self(digest.finalize().into());
        if let Ok(entries) = Dir::read_from(&parent.fd) {
            for entry in entries.map_while(Result::ok) {
                let Ok(name) = entry.file_name().to_str() else {
                    continue;
                };
                if uuid_between(name, RESTORE_STAGING_PREFIX, STAGING_SUFFIX)
                    && !source.starts_with(parent.path.join(name))
                {
                    // Missing, busy, unrecognised and unreadable entries stay.
                    // The subsequent capacity check uses real free space.
                    let _ = retry.reclaim(parent, name);
                }
            }
        }
        retry
    }

    fn proof(&self, name: &str, ids: [Identity; 4]) -> [u8; 32] {
        let mut digest = Sha256::new();
        digest.update(MARKER);
        digest.update(self.0);
        digest.update(name);
        for (device, inode) in ids {
            digest.update(device.to_le_bytes());
            digest.update(inode.to_le_bytes());
        }
        digest.finalize().into()
    }

    /// Finish and sync the proof before the first member is copied.
    pub(in crate::storage::data_recovery) fn record(
        &self,
        staging: &HeldStaging,
    ) -> Result<(), DataRecoveryError> {
        let stage = &staging.container;
        staging.check_bound()?;
        let persist = || -> io::Result<()> {
            let mut marker = File::from(openat(
                &stage.directory,
                MARKER,
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::from_raw_mode(PRIVATE_FILE_MODE as _),
            )?);
            fchmod(&marker, Mode::from_raw_mode(PRIVATE_FILE_MODE as _))?;
            let ids = [
                stage.parent_identity,
                stage.identity,
                staging.data_identity,
                identity(&fstat(&marker)?),
            ];
            marker.write_all(&self.proof(&stage.name, ids))?;
            marker.sync_all()?;
            fsync(&stage.directory)?;
            fsync(&stage.parent.fd)?;
            Ok(())
        };
        persist().map_err(|error| {
            io_error("recording plaintext restore staging", stage.shown(), error)
        })?;
        staging.check_bound()
    }

    fn reclaim(&self, parent: &AdmittedDirectory, name: &str) -> Option<()> {
        let shown = parent.path.join(name);
        let stage = open_directory_at(&parent.fd, name).ok()?;
        flock(&stage, FlockOperation::NonBlockingLockExclusive).ok()?;
        admit_private_directory(&stage, &shown).ok()?;
        let parent_id = identity(&fstat(&parent.fd).ok()?);
        let stage_id = identity(&fstat(&stage).ok()?);
        let stat = statat(&stage, MARKER, AtFlags::SYMLINK_NOFOLLOW).ok()?;
        if !private_file(&stat, parent_id.0) || stat.st_size != 32 {
            return None;
        }
        let marker = File::from(
            openat(
                &stage,
                MARKER,
                OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
                Mode::empty(),
            )
            .ok()?,
        );
        let marker_id = identity(&stat);
        if identity(&fstat(&marker).ok()?) != marker_id {
            return None;
        }
        let data = open_directory_at(&stage, STAGED_DATA).ok()?;
        admit_private_directory(&data, &shown.join(STAGED_DATA)).ok()?;
        let data_id = identity(&fstat(&data).ok()?);
        let mut bytes = [0; 32];
        (&marker).read_exact(&mut bytes).ok()?;
        if bytes != self.proof(name, [parent_id, stage_id, data_id, marker_id])
            || stage_id.0 != parent_id.0
            || data_id.0 != parent_id.0
        {
            return None;
        }
        let bound = || {
            named_identity(&rustix::fs::CWD, parent.path.as_os_str()) == Some(parent_id)
                && named_identity(&parent.fd, name.as_ref()) == Some(stage_id)
                && named_identity(&stage, MARKER.as_ref()) == Some(marker_id)
                && named_identity(&stage, STAGED_DATA.as_ref()) == Some(data_id)
        };
        if !bound() {
            return None;
        }
        for entry in Dir::read_from(&stage).ok()? {
            if !matches!(
                entry.ok()?.file_name().to_str().ok()?,
                "." | ".." | STAGED_DATA | MARKER
            ) {
                return None;
            }
        }
        // No mutation until the whole tree passes. Keep the marker until
        // the last member is gone so another interruption can be retried.
        visit(&data, "data", data_id.0, false)?;
        if !bound() {
            return None;
        }
        visit(&data, "data", data_id.0, true)?;
        if !bound() {
            return None;
        }
        unlinkat(&stage, STAGED_DATA, AtFlags::REMOVEDIR).ok()?;
        unlinkat(&stage, MARKER, AtFlags::empty()).ok()?;
        if named_identity(&parent.fd, name.as_ref()) == Some(stage_id) {
            unlinkat(&parent.fd, name, AtFlags::REMOVEDIR).ok()?;
            fsync(&parent.fd).ok()?;
        }
        Some(())
    }
}

fn private_file(stat: &Stat, device: u64) -> bool {
    FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile
        && stat.st_uid == getuid().as_raw()
        && stat.st_nlink == 1
        && identity(stat).0 == device
        && Mode::from_raw_mode(stat.st_mode) == Mode::from_raw_mode(PRIVATE_FILE_MODE as _)
}

fn member(dir: &str, name: &str) -> bool {
    match dir {
        "data" => matches!(
            name,
            "hub.sqlite"
                | "hub.sqlite-wal"
                | "hub.sqlite-shm"
                | "hub.sqlite-journal"
                | "hub.sqlite.rebuilt"
                | "hub.sqlite.rebuilt-journal"
        ),
        "secrets" => name == "hub-cursor.key",
        "sha256" => canonical_pack_filename(name),
        "noop" => canonical_schema_22_noop_filename(name),
        "physical-kept" => {
            kept_member_filename(&format!("data/packs/physical-kept/{name}")).is_some()
        }
        _ => false,
    }
}

fn visit(dir: &OwnedFd, kind: &str, device: u64, remove: bool) -> Option<()> {
    for entry in Dir::read_from(dir).ok()? {
        let entry = entry.ok()?;
        let name = entry.file_name().to_str().ok()?;
        if matches!(name, "." | "..") {
            continue;
        }
        let stat = statat(dir, name, AtFlags::SYMLINK_NOFOLLOW).ok()?;
        let id = identity(&stat);
        let flags = if matches!(
            (kind, name),
            ("data", "packs" | "secrets") | ("packs", "sha256" | "noop" | "physical-kept")
        ) {
            let child = open_directory_at(dir, name).ok()?;
            if id.0 != device || id != identity(&fstat(&child).ok()?) {
                return None;
            }
            admit_private_directory(&child, Path::new(name)).ok()?;
            visit(&child, name, device, remove)?;
            AtFlags::REMOVEDIR
        } else if private_file(&stat, device) && member(kind, name) {
            AtFlags::empty()
        } else {
            return None;
        };
        if remove {
            if named_identity(dir, name.as_ref()) != Some(id) {
                return None;
            }
            unlinkat(dir, name, flags).ok()?;
        }
    }
    Some(())
}
