// SPDX-License-Identifier: AGPL-3.0-only

// The room that the files of a killed import hold, for the start check of the
// next one. Included by `import_publication.rs`.

/// The bytes that the next import frees before it stages anything: the store's
/// opening takes the spool and the unfinished packs, `settle_interrupted_imports`
/// the captures. Reads only, so a refusal that follows changes nothing. What
/// cannot be read is not counted, and neither is an archive that a killed first
/// import had already moved to the kept folder, which goes only later.
pub fn interrupted_import_bytes(data_dir: &std::path::Path) -> u64 {
    let (holds, candidates) = match HubStore::kept_import_files(data_dir) {
        Ok(Some(kept)) => kept,
        Ok(None) => return 0,
        Err(error) => {
            tracing::warn!(%error, "could not count what an interrupted import left");
            return 0;
        }
    };
    let mut bytes = crate::import_projection_state::stale_import_generation_spool_bytes(
        &data_dir.join("import-spool"),
    );
    // The opening leaves the pack staging alone while a hand-back names it.
    if !candidates.iter().any(|path| path.starts_with(".staging")) {
        bytes = bytes.saturating_add(crate::hub_pack::stale_pack_staging_bytes(&data_dir.join("packs")));
    }
    // The import's own staging folder: every file of these names goes.
    for (name, path) in folder_entries(&data_dir.join("imports").join(".staging")) {
        if crate::source_db_stage::direct_capture_file(&name) || capture_candidate(&name) {
            bytes = bytes.saturating_add(file_bytes(&path));
        } else if name.starts_with(HISTORY_POSITION_REUSE_PREFIX) {
            for (_, file) in folder_entries(&path) {
                bytes = bytes.saturating_add(file_bytes(&file));
            }
        }
    }
    // The captures under the packs directory that nothing holds.
    let relative = std::path::Path::new(IMPORT_PUBLICATION_DIRECTORY);
    let directory = data_dir.join("packs").join(relative);
    for (name, path) in folder_entries(&directory) {
        if let Some((vehicle_id, generation)) = crate::db::capture_file_owner(&name)
            && !holds.holds(vehicle_id, generation)
            && !candidates.contains(&relative.join(&name))
        {
            bytes = bytes.saturating_add(file_bytes(&path));
        }
    }
    for (name, path) in folder_entries(&directory.join(".staging")) {
        if capture_candidate(&name) && !candidates.contains(&relative.join(".staging").join(&name)) {
            bytes = bytes.saturating_add(file_bytes(&path));
        }
    }
    bytes
}

/// The named entries of a real folder; none when it is a link or unreadable.
fn folder_entries(folder: &std::path::Path) -> Vec<(String, std::path::PathBuf)> {
    if !std::fs::symlink_metadata(folder).is_ok_and(|metadata| metadata.is_dir()) {
        return Vec::new();
    }
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path())))
        .collect()
}

/// The space a regular file takes on the volume.
fn file_bytes(path: &std::path::Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(path)
        .ok()
        .filter(std::fs::Metadata::is_file)
        .map_or(0, |metadata| metadata.blocks().saturating_mul(512))
}
