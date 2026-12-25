// SPDX-License-Identifier: AGPL-3.0-only

//! The history-only start of a store that no always-on era explains. Sign-out
//! keeps the keyring, so an owner who takes the login over and then changes
//! their mind has one: the store is admitted only when that keyring reads and
//! the catalogue proves both credential slots empty.

use std::{io, path::Path};

use crate::{
    auth::credential_keys,
    db::{HubStore, StoredLogin},
    platform::private_directory,
};

/// How an owner removes a stored login: `control sign-out` is refused under a
/// history-only configuration.
macro_rules! way_out {
    () => {
        "run `tesatlas-hub --config FILE control sign-out`, where FILE is a configuration for this \
         data folder whose [import_source] mode is not \"history-only\" (such as the one the login \
         was stored with), then start history-only again"
    };
}

/// The refusal of a stored pair in a store that has no keyring file.
pub(super) const PAIR_WITHOUT_KEYRING: &str =
    concat!("history-only Hub cannot hold provider credentials: ", way_out!());

pub(super) const NO_CATALOGUE: &str = "history-only Hub cannot hold a provider credential keyring \
    without a catalogue that shows that no login is stored";

/// The refusal of an open window or a held grant outside an always-on era.
/// The running service closes a window, so the order matters. A state that
/// cannot be read is refused here too: closing does not repair that one.
pub(super) const WINDOW_OPEN: &str = "history-only Hub cannot start while a collection window is \
    open or holds a grant, or while its state cannot be read: start the Hub with a configuration for this data folder whose \
    [import_source] mode is not \"history-only\", run `window close`, stop the Hub, run \
    `control sign-out`, then start history-only again. If this is refused again, the state cannot \
    be read: install a new trust document with `window trust` before `window close`";

fn refused(message: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub(super) fn require_readable_keyring(data_dir: &Path) -> io::Result<()> {
    let readable = private_directory::open_validated_read_only(&data_dir.join("secrets"))
        .ok()
        .flatten()
        .is_some_and(|secrets| credential_keys::check_keyring(&secrets).is_ok());
    if !readable {
        return Err(refused(
            "history-only Hub cannot read its provider credential keyring secrets/credential-keys, \
             so it cannot prove that no login is stored: stop the Hub, move that file to another \
             folder without deleting it, then start again",
        ));
    }
    Ok(())
}

pub(super) fn require_no_login(store: &HubStore) -> io::Result<()> {
    let now_ms = super::preflight_clock_ms().map_err(io::Error::other)?;
    let login = store.stored_login(now_ms).map_err(|error| {
        refused(format!(
            "history-only Hub cannot hold a provider credential keyring: whether a login is stored \
             cannot be read from the catalogue: {error}"
        ))
    })?;
    match login {
        StoredLogin::None => Ok(()),
        StoredLogin::Stored => Err(refused(concat!(
            "history-only Hub cannot hold a provider credential keyring while a login is stored: ",
            way_out!()
        ))),
        StoredLogin::RefreshUnresolved => Err(refused(concat!(
            "history-only Hub cannot hold a provider credential keyring while a token refresh has \
             no known outcome: ",
            way_out!()
        ))),
        StoredLogin::SignInPending => Err(refused(
            "history-only Hub cannot hold a provider credential keyring while a sign-in was started \
             and not finished: it expires 10 minutes after it began; start again then",
        )),
    }
}
