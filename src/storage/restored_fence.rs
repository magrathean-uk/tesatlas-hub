// SPDX-License-Identifier: AGPL-3.0-only

//! The mark a restore leaves among the pre-upgrade fences.

use rusqlite::Connection;

/// Reserved in `credential_legacy_fences`: no stored sign-in has this generation.
pub(crate) const RESTORED_FENCE_GENERATION: &str = "ffffffff-ffff-4fff-bfff-ffffffffffff";

/// Records, at a restore, that sign-ins may have been used after the backup
/// was made. As an `opaque` fence it makes the Hub store new sign-ins only
/// from its own login. The fixed generation keeps repeated restores at one row.
pub(crate) fn record_restored_fence(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT OR IGNORE INTO credential_legacy_fences(legacy_generation,identity,fenced_at_ms)
         VALUES(?1,'opaque',0)",
        [RESTORED_FENCE_GENERATION],
    )?;
    Ok(())
}
