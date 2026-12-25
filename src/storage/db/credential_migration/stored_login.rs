// SPDX-License-Identifier: AGPL-3.0-only

use super::*;

/// What the catalogue holds of a provider login in either slot, for the
/// history-only start beside a credential keyring. A refresh fence alone is
/// none of these: it records a spent token and protects no stored one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StoredLogin {
    None,
    /// A pair, or an older format's tokens still to be converted.
    Stored,
    /// A token refresh without a known outcome.
    RefreshUnresolved,
    /// An unexpired sign-in that has stored no pair.
    SignInPending,
}

impl HubStore {
    /// Reads both slots in one snapshot. An error means that it cannot be
    /// told, a store older than the credential format included.
    pub(crate) fn stored_login(&self, now_ms: i64) -> Result<StoredLogin, StoreError> {
        let connection = self.open_read_only_connection()?;
        let transaction = Transaction::new_unchecked(&connection, TransactionBehavior::Deferred)
            .map_err(StoreError::Begin)?;
        let format = credential_migration_state_on(&transaction)?;
        let exists = |sql: &str| {
            transaction
                .query_row(sql, [], |row| row.get::<_, bool>(0))
                .map_err(StoreError::CredentialPairStore)
        };
        if exists(
            "SELECT EXISTS(SELECT 1 FROM credential_refresh_attempts a
               JOIN outbound_request_receipts r ON r.id=a.receipt_id WHERE r.outcome='started')",
        )? {
            return Ok(StoredLogin::RefreshUnresolved);
        }
        // The same of an older format whose records still wait to be mapped.
        if format.fences_pending {
            for table in ["legacy_refresh_receipt_bindings", "fleet_refresh_receipt_bindings"] {
                if exists(&format!(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='{table}')"
                ))? && exists(&format!(
                    "SELECT EXISTS(SELECT 1 FROM {table} b
                       JOIN outbound_request_receipts r ON r.id=b.receipt_id WHERE r.outcome='started')"
                ))? {
                    return Ok(StoredLogin::RefreshUnresolved);
                }
            }
        }
        // Fences of an older format that still wait to be mapped protect nothing
        // by themselves: a token row that is left makes its slot pending.
        if format.owner_api_state == CredentialSlotFormatState::Pending
            || format.fleet_api_state == CredentialSlotFormatState::Pending
            || exists("SELECT EXISTS(SELECT 1 FROM credential_pairs)")?
        {
            return Ok(StoredLogin::Stored);
        }
        let pending: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM credential_sign_ins WHERE expires_at_ms > ?1)",
                [now_ms],
                |row| row.get(0),
            )
            .map_err(StoreError::CredentialPairStore)?;
        Ok(if pending { StoredLogin::SignInPending } else { StoredLogin::None })
    }
}
