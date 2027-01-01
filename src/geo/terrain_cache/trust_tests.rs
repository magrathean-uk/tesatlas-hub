// SPDX-License-Identifier: AGPL-3.0-only

//! G2-3f: the cache root must be a trusted private directory, and a cached
//! tile is used only when its digest matches the one recorded at download.
//! Every root here is a temporary directory; nothing reads or writes the real
//! user's cache.

use std::os::unix::fs::{PermissionsExt, symlink};

use super::*;

/// An HGT whose cell at (51.5, -0.1) holds `elevation` metres.
fn tile_with_elevation(elevation: i16) -> Vec<u8> {
    let mut bytes = hgt_bytes();
    let row = 600_usize;
    let column = 1_080_usize;
    let offset = (row * SRTM3_SIDE + column) * 2;
    bytes[offset..offset + 2].copy_from_slice(&elevation.to_be_bytes());
    bytes
}

fn zip_of(bytes: &[u8]) -> Vec<u8> {
    let mut output = std::io::Cursor::new(Vec::new());
    let mut archive = zip::ZipWriter::new(&mut output);
    archive
        .start_file("N51W001.hgt", zip::write::SimpleFileOptions::default())
        .unwrap();
    archive.write_all(bytes).unwrap();
    archive.finish().unwrap();
    output.into_inner()
}

/// A provider that has no AWS copy and serves `bytes` from ESA, counting
/// every request it receives.
async fn serving(bytes: Vec<u8>) -> (String, Arc<AtomicUsize>, tokio::task::JoinHandle<()>) {
    let requests = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&requests);
    let archive = zip_of(&bytes);
    let (endpoint, task) = server(move |uri| {
        counted.fetch_add(1, Ordering::SeqCst);
        if uri.path().ends_with(".gz") {
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Body::empty())
                .unwrap()
        } else {
            Response::new(Body::from(archive.clone()))
        }
    })
    .await;
    (endpoint, requests, task)
}

fn tile_id() -> TileId {
    TileId::from_coordinates(51.5, -0.1).unwrap()
}

fn unusable(root: &Path, store: &HubStore) -> TerrainCacheError {
    match TerrainCache::new(options(root, "http://127.0.0.1:1/", store)) {
        Ok(_) => panic!("the cache root {} must be rejected", root.display()),
        Err(error) => error,
    }
}

// ---- cache root trust ----------------------------------------------------

#[test]
fn a_symlinked_root_is_rejected_and_nothing_is_created_through_it() {
    let base = tempdir().unwrap();
    let (_data, store) = test_store();
    let real = base.path().join("real");
    fs::create_dir(&real).unwrap();
    fs::set_permissions(&real, fs::Permissions::from_mode(0o700)).unwrap();
    let link = base.path().join("link");
    symlink(&real, &link).unwrap();

    let error = unusable(&link, &store);

    assert!(
        matches!(&error, TerrainCacheError::UntrustedRoot(PrivateDirectoryError::Symlink(path))
            if path.ends_with("link")),
        "{error:?}"
    );
    assert_eq!(fs::read_dir(&real).unwrap().count(), 0);
}

/// The ACL entries `ls -le` shows for `path`.
#[cfg(target_os = "macos")]
fn acl_entries(path: &Path) -> Vec<String> {
    let output = std::process::Command::new("/bin/ls")
        .arg("-lde")
        .arg(path)
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .skip(1)
        .map(|line| line.trim().to_owned())
        .collect()
}

#[cfg(target_os = "macos")]
fn mode_of(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o7777
}

#[cfg(target_os = "macos")]
#[test]
fn a_root_whose_acl_admits_others_is_cleared_when_the_cache_opens() {
    let base = tempdir().unwrap();
    let (_data, store) = test_store();
    let root = base.path().join("terrain");
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    let status = std::process::Command::new("/bin/chmod")
        .arg("+a")
        .arg("group:everyone allow list,search,add_file,delete_child")
        .arg(&root)
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(acl_entries(&root).len(), 1, "the fixture ACL is in place");

    TerrainCache::new(options(&root, "http://127.0.0.1:1/", &store))
        .expect("an owner-only root with a stray ACL is cleaned, not refused");

    assert!(acl_entries(&root).is_empty());
    assert_eq!(mode_of(&root), 0o700);
}

// ---- tile admission by recorded digest -------------------------------------

#[tokio::test]
async fn a_valid_length_unrecorded_tile_is_not_used_and_is_fetched_again() {
    let dir = tempdir().unwrap();
    let (_data, store) = test_store();
    let tile = tile_id();
    let path = dir.path().join(format!("{}.hgt", tile.name()));
    fs::write(&path, hgt_bytes()).unwrap();
    let served = tile_with_elevation(123);
    let (endpoint, requests, task) = serving(served.clone()).await;
    let cache = TerrainCache::new(options(dir.path(), &endpoint, &store)).unwrap();

    let result = cache
        .lookup(51.5, -0.1, Duration::from_secs(5))
        .await
        .unwrap();

    // The planted file reads 0 m; the answer is the provider's tile.
    assert_eq!(result.elevation_m, Some(123));
    assert_eq!(result.tile_hash, sha256_hex(&served));
    assert_eq!(fs::read(&path).unwrap(), served);
    assert_eq!(requests.load(Ordering::SeqCst), 2);
    let recorded = store.terrain_tile_digest(&tile.name()).unwrap().unwrap();
    assert_eq!(recorded.sha256, sha256_hex(&served));
    task.abort();
}

#[tokio::test]
async fn an_unrecorded_tile_is_never_used_when_no_provider_is_reachable() {
    let dir = tempdir().unwrap();
    let (_data, store) = test_store();
    let tile = tile_id();
    let path = dir.path().join(format!("{}.hgt", tile.name()));
    fs::write(&path, hgt_bytes()).unwrap();
    let cache = TerrainCache::new(options(dir.path(), "http://127.0.0.1:1/", &store)).unwrap();

    assert!(cache.get(tile).await.is_err());
    assert!(
        cache
            .lookup(51.5, -0.1, Duration::from_secs(1))
            .await
            .is_err()
    );

    assert!(!path.exists(), "the unproven file is discarded");
    assert!(store.terrain_tile_digest(&tile.name()).unwrap().is_none());
}

#[tokio::test]
async fn a_tile_that_does_not_match_its_record_is_discarded_and_fetched_again() {
    let dir = tempdir().unwrap();
    let (_data, store) = test_store();
    let tile = tile_id();
    let path = dir.path().join(format!("{}.hgt", tile.name()));
    fs::write(&path, hgt_bytes()).unwrap();
    // The record belongs to some other content.
    record_digest(&store, tile, &tile_with_elevation(5));
    let served = tile_with_elevation(200);
    let (endpoint, requests, task) = serving(served.clone()).await;
    let cache = TerrainCache::new(options(dir.path(), &endpoint, &store)).unwrap();

    let result = cache
        .lookup(51.5, -0.1, Duration::from_secs(5))
        .await
        .unwrap();

    assert_eq!(result.elevation_m, Some(200));
    assert_eq!(fs::read(&path).unwrap(), served);
    assert_eq!(requests.load(Ordering::SeqCst), 2);
    let recorded = store.terrain_tile_digest(&tile.name()).unwrap().unwrap();
    assert_eq!(
        recorded.sha256,
        sha256_hex(&served),
        "the new download replaced the stale record"
    );
    task.abort();
}

#[tokio::test]
async fn a_download_records_the_digest_of_the_stored_bytes_and_is_then_used_offline() {
    let dir = tempdir().unwrap();
    let (_data, store) = test_store();
    let tile = tile_id();
    let served = tile_with_elevation(321);
    let (endpoint, requests, task) = serving(served.clone()).await;
    let cache = TerrainCache::new(options(dir.path(), &endpoint, &store)).unwrap();
    assert!(store.terrain_tile_digest(&tile.name()).unwrap().is_none());

    let first = cache
        .lookup(51.5, -0.1, Duration::from_secs(5))
        .await
        .unwrap();

    let stored = fs::read(dir.path().join(format!("{}.hgt", tile.name()))).unwrap();
    assert_eq!(stored, served);
    let recorded = store.terrain_tile_digest(&tile.name()).unwrap().unwrap();
    assert_eq!(recorded.sha256, sha256_hex(&stored));
    assert!(recorded.recorded_at_ms > 0);
    assert_eq!(first.tile_hash, recorded.sha256);
    assert_eq!(first.dataset_source, "esa");
    assert_eq!(requests.load(Ordering::SeqCst), 2);

    // A second cache over the same root and store (a restart) trusts the record
    // and needs no provider.
    task.abort();
    let restarted = TerrainCache::new(options(dir.path(), "http://127.0.0.1:1/", &store)).unwrap();
    let second = restarted
        .lookup(51.5, -0.1, Duration::from_secs(1))
        .await
        .unwrap();
    assert_eq!(second.elevation_m, Some(321));
    assert_eq!(second.tile_hash, recorded.sha256);
}

#[tokio::test]
async fn a_recorded_tile_rewritten_in_place_is_unproven_even_with_its_mtime_restored() {
    let dir = tempdir().unwrap();
    let (_data, store) = test_store();
    let tile = tile_id();
    let path = dir.path().join(format!("{}.hgt", tile.name()));
    fs::write(&path, hgt_bytes()).unwrap();
    record_digest(&store, tile, &hgt_bytes());
    let cache = TerrainCache::new(options(dir.path(), "http://127.0.0.1:1/", &store)).unwrap();
    cache
        .lookup(51.5, -0.1, Duration::from_secs(1))
        .await
        .unwrap();

    // Same inode, same length, same modification time: only the status-change
    // time moves. (Wait out a coarse filesystem clock tick so it can.)
    std::thread::sleep(Duration::from_millis(30));
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    let file = File::options().write(true).open(&path).unwrap();
    std::os::unix::fs::FileExt::write_all_at(&file, &[0x7f, 0x7f], 0).unwrap();
    file.set_times(FileTimes::new().set_modified(modified))
        .unwrap();
    drop(file);
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);

    assert!(
        cache
            .lookup(51.5, -0.1, Duration::from_secs(1))
            .await
            .is_err(),
        "the cached digest must not vouch for a rewritten file"
    );
    assert!(!path.exists());
}

#[tokio::test]
async fn sampling_uses_the_descriptor_that_was_admitted() {
    let dir = tempdir().unwrap();
    let (_data, store) = test_store();
    let tile = tile_id();
    let path = dir.path().join(format!("{}.hgt", tile.name()));
    let original = tile_with_elevation(88);
    fs::write(&path, &original).unwrap();
    record_digest(&store, tile, &original);
    let cache = TerrainCache::new(options(dir.path(), "http://127.0.0.1:1/", &store)).unwrap();

    let admitted = cache.get(tile).await.unwrap();
    let replacement = dir.path().join("replacement.hgt");
    fs::write(&replacement, tile_with_elevation(99)).unwrap();
    fs::rename(&replacement, &path).unwrap();

    assert_eq!(admitted.elevation_at(51.5, -0.1).unwrap(), Some(88));
    assert_eq!(admitted.sha256_hex().unwrap(), sha256_hex(&original));
}

#[tokio::test]
async fn a_record_of_another_tile_does_not_admit_this_one() {
    let dir = tempdir().unwrap();
    let (_data, store) = test_store();
    let tile = tile_id();
    let neighbour = TileId::from_coordinates(52.5, -0.1).unwrap();
    let path = dir.path().join(format!("{}.hgt", tile.name()));
    fs::write(&path, hgt_bytes()).unwrap();
    // The bytes are right, but the record is for the tile next door.
    record_digest(&store, neighbour, &hgt_bytes());
    let cache = TerrainCache::new(options(dir.path(), "http://127.0.0.1:1/", &store)).unwrap();

    assert!(cache.get(tile).await.is_err());

    assert!(!path.exists());
    assert!(store.terrain_tile_digest(&tile.name()).unwrap().is_none());
    assert!(
        store
            .terrain_tile_digest(&neighbour.name())
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn an_unreadable_digest_store_fails_closed_and_keeps_the_tile() {
    let dir = tempdir().unwrap();
    let (_data, store) = test_store();
    let tile = tile_id();
    let path = dir.path().join(format!("{}.hgt", tile.name()));
    fs::write(&path, hgt_bytes()).unwrap();
    record_digest(&store, tile, &hgt_bytes());
    let cache = TerrainCache::new(options(dir.path(), "http://127.0.0.1:1/", &store)).unwrap();
    store
        .open()
        .unwrap()
        .execute_batch("DROP TABLE terrain_tile_digests")
        .unwrap();

    let error = cache.get(tile).await.err().expect("no digest, no tile");

    assert!(matches!(error, TerrainCacheError::Store(_)), "{error:?}");
    assert!(path.exists(), "a store failure does not delete the tile");
}

#[test]
fn a_passing_open_failure_keeps_the_tile_and_an_unusable_entry_is_removed() {
    let dir = tempdir().unwrap();
    let (_data, store) = test_store();
    let tile = tile_id();
    let path = dir.path().join(format!("{}.hgt", tile.name()));
    fs::write(&path, hgt_bytes()).unwrap();
    record_digest(&store, tile, &hgt_bytes());
    let cache = TerrainCache::new(options(dir.path(), "http://127.0.0.1:1/", &store)).unwrap();
    let admit = || cache.admit(tile, &crate::geocoder::UnguardedEgress);

    for errno in [Errno::MFILE, Errno::NFILE, Errno::IO, Errno::PERM] {
        OPEN_ERROR.with(|error| error.set(Some(errno.raw_os_error())));
        assert!(matches!(admit(), Err(TerrainCacheError::Io(_))), "{errno:?}");
        assert!(path.exists(), "{errno:?}");
    }
    assert!(admit().unwrap().is_some());

    OPEN_ERROR.with(|error| error.set(Some(Errno::ACCESS.raw_os_error())));
    assert!(admit().unwrap().is_none());
    assert!(!path.exists());
}

#[tokio::test]
async fn a_tile_rewritten_after_admission_fails_the_final_identity_check() {
    let dir = tempdir().unwrap();
    let (_data, store) = test_store();
    let tile = tile_id();
    let path = dir.path().join(format!("{}.hgt", tile.name()));
    fs::write(&path, hgt_bytes()).unwrap();
    record_digest(&store, tile, &hgt_bytes());
    let cache = TerrainCache::new(options(dir.path(), "http://127.0.0.1:1/", &store)).unwrap();
    let admitted = cache
        .admit(tile, &crate::geocoder::UnguardedEgress)
        .unwrap()
        .expect("recorded tile");
    admitted.confirm_unchanged().unwrap();

    std::thread::sleep(Duration::from_millis(30));
    std::os::unix::fs::FileExt::write_all_at(
        &File::options().write(true).open(&path).unwrap(),
        &[0x01, 0x01],
        0,
    )
    .unwrap();

    assert!(matches!(
        admitted.confirm_unchanged(),
        Err(TerrainCacheError::InvalidTile(_))
    ));
}

#[tokio::test]
async fn a_symlinked_tile_is_discarded_and_never_followed() {
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let (_data, store) = test_store();
    let tile = tile_id();
    let elsewhere = outside.path().join("elsewhere.hgt");
    fs::write(&elsewhere, hgt_bytes()).unwrap();
    record_digest(&store, tile, &hgt_bytes());
    let path = dir.path().join(format!("{}.hgt", tile.name()));
    symlink(&elsewhere, &path).unwrap();
    let cache = TerrainCache::new(options(dir.path(), "http://127.0.0.1:1/", &store)).unwrap();

    assert!(cache.get(tile).await.is_err());

    assert!(path.symlink_metadata().is_err(), "the link was removed");
    assert_eq!(
        fs::read(&elsewhere).unwrap(),
        hgt_bytes(),
        "the link's target is untouched"
    );
}

// ---- operations stay inside the validated root -----------------------------

#[tokio::test]
async fn downloads_stay_inside_the_validated_directory_when_its_path_is_swapped() {
    let base = tempdir().unwrap();
    let (_data, store) = test_store();
    let root = base.path().join("cache");
    let served = tile_with_elevation(42);
    let (endpoint, _requests, task) = serving(served.clone()).await;
    let cache = TerrainCache::new(options(&root, &endpoint, &store)).unwrap();

    // After validation the path is moved aside and a symlink to another
    // directory takes its place.
    let held = base.path().join("held");
    let elsewhere = base.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::rename(&root, &held).unwrap();
    symlink(&elsewhere, &root).unwrap();

    let result = cache
        .lookup(51.5, -0.1, Duration::from_secs(5))
        .await
        .unwrap();

    assert_eq!(result.elevation_m, Some(42));
    assert_eq!(
        fs::read(held.join("N51W001.hgt")).unwrap(),
        served,
        "the tile is written to the directory that was validated"
    );
    assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
    task.abort();
}

#[tokio::test]
async fn a_completed_download_leaves_only_the_tile_and_its_source_marker() {
    let dir = tempdir().unwrap();
    let (_data, store) = test_store();
    let (endpoint, _requests, task) = serving(tile_with_elevation(1)).await;
    let cache = TerrainCache::new(options(dir.path(), &endpoint, &store)).unwrap();

    cache.get(tile_id()).await.unwrap();

    let mut names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["N51W001.hgt", "N51W001.source"]);
    task.abort();
}

#[test]
fn startup_cleanup_does_not_follow_a_symlinked_temporary_name() {
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let (_data, store) = test_store();
    let target = outside.path().join("precious");
    fs::write(&target, b"keep").unwrap();
    let stale = dir.path().join(".archive.123.0.tmp");
    symlink(&target, &stale).unwrap();

    TerrainCache::new(options(dir.path(), "http://127.0.0.1:1/", &store)).unwrap();

    assert_eq!(fs::read(&target).unwrap(), b"keep");
    assert!(
        stale.symlink_metadata().is_ok(),
        "only owned regular files are cleaned"
    );
}

// ---- the archive is read through the descriptor it was written through ----

/// `download` cannot be paused between writing the archive and decompressing
/// it, so no test can swap the entry at that point. The wiring is pinned
/// instead: the descriptor the archive was written through is the one handed
/// to decompression (`decompress_to_hgt` takes a `File`, not a name).
#[test]
fn the_downloader_hands_the_written_descriptor_to_decompression() {
    let source = include_str!("../terrain_cache.rs");
    for call in [
        "let archive = output.into_std().await;",
        "decompress_to_hgt(&self.root, archive, aws, &name, &may_remove)",
    ] {
        assert!(
            source.contains(call),
            "terrain_cache.rs no longer contains `{call}`"
        );
    }
}

// ---- the gzip (AWS) archive, read through the same retained descriptor -------

fn gzip_of(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

#[tokio::test]
async fn an_aws_gzip_download_is_stored_recorded_and_sourced_as_aws() {
    let dir = tempdir().unwrap();
    let (_data, store) = test_store();
    let tile = tile_id();
    let served = tile_with_elevation(150);
    let archive = gzip_of(&served);
    let requests = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&requests);
    let (endpoint, task) = server(move |uri| {
        counted.fetch_add(1, Ordering::SeqCst);
        if uri.path().ends_with(".gz") {
            Response::new(Body::from(archive.clone()))
        } else {
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Body::empty())
                .unwrap()
        }
    })
    .await;
    let cache = TerrainCache::new(options(dir.path(), &endpoint, &store)).unwrap();

    let result = cache
        .lookup(51.5, -0.1, Duration::from_secs(5))
        .await
        .unwrap();

    assert_eq!(result.elevation_m, Some(150));
    assert_eq!(result.dataset_source, "aws");
    assert_eq!(requests.load(Ordering::SeqCst), 1, "no ESA fallback");
    let stored = fs::read(dir.path().join(format!("{}.hgt", tile.name()))).unwrap();
    assert_eq!(stored, served);
    let recorded = store.terrain_tile_digest(&tile.name()).unwrap().unwrap();
    assert_eq!(recorded.sha256, sha256_hex(&served));
    task.abort();
}
