// SPDX-License-Identifier: AGPL-3.0-only

//! Test only (issue #466): an experiment that keeps the connection of a public
//! drive page for the next one. A Hub never runs it: outside the tests every
//! page opens its own connection, and in them a store keeps one only after
//! [`HubStore::keep_drive_page_reader`].
//!
//! At most one idle connection is kept, between read transactions. A page
//! takes it out, so a second page running at the same time opens its own and
//! never waits. A page that fails closes its connection.

use std::{
    fs,
    ops::{Deref, DerefMut},
    os::unix::fs::MetadataExt,
    path::Path,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use rusqlite::Connection;

use super::{HubStore, StoreError, admit_catalogue_paths};

/// The device and inode of a catalogue file. An open connection keeps its file
/// alive, so no other file can have the same pair while it is kept.
type CatalogueFile = (u64, u64);

fn catalogue_file(path: &Path) -> Option<CatalogueFile> {
    fs::symlink_metadata(path)
        .ok()
        .map(|metadata| (metadata.dev(), metadata.ino()))
}

#[derive(Debug, Default)]
pub(crate) struct DrivePageReader {
    enabled: AtomicBool,
    idle: Mutex<Option<(CatalogueFile, Connection)>>,
    reuses: AtomicUsize,
}

/// The connection of one drive page.
pub(super) struct DrivePageConnection<'a> {
    reader: &'a DrivePageReader,
    connection: Connection,
    /// The file `connection` reads, when it may be kept.
    file: Option<CatalogueFile>,
}

impl HubStore {
    /// Let this store and its clones keep the connection of a drive page.
    pub(crate) fn keep_drive_page_reader(&self) {
        self.instrumentation
            .drive_page_reader
            .enabled
            .store(true, Ordering::SeqCst);
    }

    /// How many drive pages used a kept connection.
    pub(crate) fn drive_page_reuses(&self) -> usize {
        self.instrumentation
            .drive_page_reader
            .reuses
            .load(Ordering::SeqCst)
    }

    pub(super) fn drive_page_connection(&self) -> Result<DrivePageConnection<'_>, StoreError> {
        let reader = &self.instrumentation.drive_page_reader;
        if !reader.enabled.load(Ordering::SeqCst) || self.immutable_snapshot.is_some() {
            return Ok(DrivePageConnection {
                reader,
                connection: self.open_read_only_connection()?,
                file: None,
            });
        }
        // The checks of an open run for a kept connection too.
        let _ = admit_catalogue_paths(&self.database_path)?;
        let named = catalogue_file(&self.database_path);
        let idle = reader.idle().take();
        if let Some((file, connection)) = idle
            && named == Some(file)
        {
            reader.reuses.fetch_add(1, Ordering::SeqCst);
            return Ok(DrivePageConnection { reader, connection, file: Some(file) });
        }
        let connection = self.open_read_only_connection()?;
        // Keep it only when the path named one file before and after the open.
        let file = named.filter(|file| catalogue_file(&self.database_path) == Some(*file));
        Ok(DrivePageConnection { reader, connection, file })
    }
}

impl DrivePageReader {
    fn idle(&self) -> std::sync::MutexGuard<'_, Option<(CatalogueFile, Connection)>> {
        self.idle.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl DrivePageConnection<'_> {
    /// Keep the connection for the next page, once this one's transaction has
    /// ended. When another page has already left one, this one is closed, after
    /// the lock is released so that no other page waits for the close.
    pub(super) fn keep(self) {
        let Some(file) = self.file else {
            return;
        };
        let mut idle = self.reader.idle();
        if idle.is_none() {
            *idle = Some((file, self.connection));
        } else {
            drop(idle);
            drop(self.connection);
        }
    }
}

impl Deref for DrivePageConnection<'_> {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.connection
    }
}

impl DerefMut for DrivePageConnection<'_> {
    fn deref_mut(&mut self) -> &mut Connection {
        &mut self.connection
    }
}
