// SPDX-License-Identifier: AGPL-3.0-only

//! The owner sign-in the service begins and completes itself (`setup begin`
//! and `setup complete`), for a server without a screen: the owner signs in
//! in any browser and brings back the address it landed on.
//!
//! It is the Fleet begin's model with the owner client. The service holds the
//! one pending sign-in in memory, with the vault's binding behind it (ten
//! minutes); the PKCE verifier is derived from the binding's secret and is
//! never written, printed or logged. A newer begin replaces the pending one.
//! The address is built by the shared sign-in protocol ([`SignInSettings`]),
//! and the exchange is the owner code exchange of [`super::exchange`].
//!
//! Order, so that a refusal sends nothing:
//! 1. the returned address (or code and state) is read locally;
//! 2. its state is compared with the pending sign-in's: missing, used, not
//!    begun, another's and expired are each refused under their own code, and
//!    the pending sign-in is kept;
//! 3. the vault is asked whether it can store a login now;
//! 4. the sign-in is used up and the code is exchanged: a code that may have
//!    been sent is never sent again. An exchange proven to have sent nothing
//!    (no window at the send, or no connection) gives the sign-in back, unless
//!    a newer one has begun meanwhile.

use std::sync::Mutex;

use url::Url;

use crate::CredentialVaultEntry;
use crate::fleet_api::egress::{self, PermitKind, Provider};
use super::{CredentialCommandError, OwnerSignIn, SecretText, pkce_verifier, refuse_token_keys};
use super::exchange::{SIGN_IN_MATERIAL_INVALID, WINDOW_CLOSED, code_is_valid, exchange_at};
use super::owner_client::{OWNER_REDIRECT_URI, OWNER_TOKEN_ENDPOINT};
use super::protocol::{SignInSettings, encoded_state, redirect_fields, state_and_code, state_matches};
use super::super::{credential_envelope::CredentialSlot, credential_vault::{CredentialStoreError, SignInError, SignInRefusalCode, SignInSession, WriteAuthority}};

/// No sign-in is pending: none was begun, or the service restarted since.
pub const SIGN_IN_NOT_BEGUN: &str = "sign_in_not_begun";
/// The returned address, or the input, carries no state.
pub const SIGN_IN_STATE_MISSING: &str = "sign_in_state_missing";
/// The state is that of a sign-in whose code may already have been sent.
pub const SIGN_IN_STATE_USED: &str = "sign_in_state_used";

fn failure(error: SignInError) -> CredentialCommandError { CredentialStoreError::SignIn(error).into() }

/// The refusal of a `setup complete` that keeps the pending sign-in: a closed
/// window says to run it again, not to start the sign-in again.
fn sign_in_kept(error: CredentialCommandError) -> CredentialCommandError {
    if error.code() == WINDOW_CLOSED { CredentialCommandError::owner_sign_in(WINDOW_CLOSED) } else { error }
}

fn now_ms() -> Result<i64, CredentialCommandError> {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()
        .and_then(|value| i64::try_from(value.as_millis()).ok())
        .ok_or_else(|| failure(SignInError::Unavailable))
}

/// A begun owner sign-in that waits for the returned address. Its state and
/// grant secret are wiped when it is dropped.
pub struct OwnerSignInBinding {
    settings: SignInSettings,
    session: SignInSession,
}

impl OwnerSignInBinding {
    /// When it expires, in Unix seconds.
    pub fn expires_at_s(&self) -> i64 { self.session.expires_at_ms().div_euclid(1000) }

    /// The address the owner opens to sign in with Tesla: the public owner
    /// client, its redirect, the state and the S256 PKCE challenge.
    pub fn authorization_url(&self) -> SecretText { self.settings.authorization_url(&self.session) }
}

impl std::fmt::Debug for OwnerSignInBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("OwnerSignInBinding { .. }") }
}

/// Records a sign-in binding for the owner slot. It is written only while the
/// window's egress gate grants a permit (`window_closed` otherwise); nothing
/// is sent to Tesla.
pub fn begin_owner_sign_in(entry: &CredentialVaultEntry) -> Result<OwnerSignInBinding, CredentialCommandError> {
    begin_at(entry, OWNER_TOKEN_ENDPOINT)
}

/// `endpoint` is the token endpoint the completion will use.
fn begin_at(entry: &CredentialVaultEntry, endpoint: &str) -> Result<OwnerSignInBinding, CredentialCommandError> {
    let settings = SignInSettings::owner()?;
    let permit = egress::ask(endpoint, Provider::Legacy, PermitKind::Request)
        .map_err(|_| CredentialCommandError::new(WINDOW_CLOSED))?;
    let live = || permit.check().is_ok();
    let session = entry.vault().begin_sign_in_under(CredentialSlot::OwnerApi, WriteAuthority::of(&live))?;
    Ok(OwnerSignInBinding { settings, session })
}

/// What the owner brought back: the state, and the code or the refusal.
pub struct OwnerReturn {
    state: SecretText,
    code: Option<SecretText>,
    error: Option<SecretText>,
}

impl std::fmt::Debug for OwnerReturn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("OwnerReturn { .. }") }
}

/// Reads one input line: the address the browser landed on, or an object with
/// `code` and `state`. A key naming a token is refused as a source
/// credential. Nothing of the input is in a refusal.
pub fn parse_owner_return(line: &[u8]) -> Result<OwnerReturn, CredentialCommandError> {
    let line = line.trim_ascii();
    let unusable = || CredentialCommandError::owner_sign_in(SIGN_IN_MATERIAL_INVALID);
    let (state, code, error) = if line.starts_with(b"{") {
        refuse_token_keys(line)?;
        let (state, code) = state_and_code(line).ok_or_else(unusable)?;
        (state, Some(code), None)
    } else {
        let address = std::str::from_utf8(line).map_err(|_| unusable())?;
        let fields = redirect_fields(address, OWNER_REDIRECT_URI).ok_or_else(unusable)?;
        (fields.state, fields.code, fields.error)
    };
    let state = state.filter(|state| !state.is_empty()).ok_or_else(|| CredentialCommandError::new(SIGN_IN_STATE_MISSING))?;
    Ok(OwnerReturn { state, code, error })
}

/// The service's one pending owner sign-in, and the state of the last one
/// used, so that its repeat is told apart from a stranger's.
#[derive(Default)]
pub struct OwnerSignInSlot {
    state: Mutex<SlotState>,
}

#[derive(Default)]
struct SlotState {
    pending: Option<OwnerSignInBinding>,
    used: Option<SecretText>,
}

impl std::fmt::Debug for OwnerSignInSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("OwnerSignInSlot { .. }") }
}

impl SlotState {
    fn check(&self, returned: &OwnerReturn, now_ms: i64) -> Result<(), CredentialCommandError> {
        if self.used.as_ref().is_some_and(|used| crate::protocol::constant_time_eq(returned.state.as_bytes(), used.as_bytes())) {
            return Err(CredentialCommandError::new(SIGN_IN_STATE_USED));
        }
        let Some(pending) = &self.pending else { return Err(CredentialCommandError::new(SIGN_IN_NOT_BEGUN)) };
        if !state_matches(&pending.session, &returned.state) { return Err(CredentialCommandError::owner_sign_in("sign_in_state_mismatch")); }
        if pending.session.expires_at_ms() <= now_ms { return Err(failure(SignInError::Expired)); }
        match (&returned.code, &returned.error) {
            (Some(code), None) if code_is_valid(code) => Ok(()),
            (None, Some(error)) if !error.is_empty() => Err(failure(SignInError::Refused(SignInRefusalCode::from_issuer_code(error)))),
            _ => Err(CredentialCommandError::owner_sign_in(SIGN_IN_MATERIAL_INVALID)),
        }
    }
}

impl OwnerSignInSlot {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, SlotState>, CredentialCommandError> {
        self.state.lock().map_err(|_| super::sign_in_unavailable())
    }

    /// A begin: `binding` replaces the pending sign-in, which is abandoned.
    pub fn publish(&self, entry: &CredentialVaultEntry, binding: OwnerSignInBinding) -> Result<(), CredentialCommandError> {
        if let Some(earlier) = self.lock()?.pending.replace(binding) {
            entry.vault().abandon_sign_in_under(earlier.session.id(), WriteAuthority::UNBOUNDED);
        }
        Ok(())
    }

    /// Whether `returned` finishes the pending sign-in now. Changes nothing,
    /// so it is asked before collection is paused for the sign-in.
    pub fn check(&self, returned: &OwnerReturn) -> Result<(), CredentialCommandError> {
        self.lock()?.check(returned, now_ms()?)
    }

    /// Checks again and uses the pending sign-in up, in one step.
    fn take(&self, returned: &OwnerReturn, now_ms: i64) -> Result<OwnerSignInBinding, CredentialCommandError> {
        let mut state = self.lock()?;
        state.check(returned, now_ms)?;
        let binding = state.pending.take().ok_or_else(|| CredentialCommandError::new(SIGN_IN_NOT_BEGUN))?;
        state.used = Some(encoded_state(&binding.session));
        Ok(binding)
    }

    /// Gives back a sign-in [`Self::take`] used up whose exchange sent
    /// nothing. A newer sign-in, pending or already used, is left as it is.
    /// Answers whether it was given back.
    fn restore(&self, binding: OwnerSignInBinding) -> bool {
        let Ok(mut state) = self.lock() else { return false };
        let own = encoded_state(&binding.session);
        if state.pending.is_none() && state.used.as_ref().is_some_and(|used| used.as_bytes() == own.as_bytes()) {
            state.used = None;
            state.pending = Some(binding);
            return true;
        }
        false
    }
}

/// Exchanges the returned code with the pending sign-in's verifier and stores
/// the answer as the Hub's own owner pair, as `setup` does.
pub async fn complete_owner_sign_in(entry: &CredentialVaultEntry, slot: &OwnerSignInSlot, returned: OwnerReturn) -> Result<OwnerSignIn, CredentialCommandError> {
    let endpoint = Url::parse(OWNER_TOKEN_ENDPOINT).map_err(|_| failure(SignInError::SettingsInvalid))?;
    redeem(entry, slot, returned, endpoint, false, now_ms()?).await
}

/// The completion against a loopback stub token endpoint, for the binary's
/// tests. It still asks the process-wide egress gate.
#[cfg(debug_assertions)]
#[doc(hidden)]
pub async fn complete_owner_sign_in_with_stub_for_test(entry: &CredentialVaultEntry, slot: &OwnerSignInSlot, returned: OwnerReturn, stub: &str) -> Result<OwnerSignIn, CredentialCommandError> {
    redeem(entry, slot, returned, super::exchange::stub_endpoint(stub)?, true, now_ms()?).await
}

async fn redeem(entry: &CredentialVaultEntry, slot: &OwnerSignInSlot, returned: OwnerReturn, endpoint: Url, loopback: bool, now_ms: i64) -> Result<OwnerSignIn, CredentialCommandError> {
    slot.lock()?.check(&returned, now_ms)?;
    let (binding, verifier) = {
        // A vault that cannot store the answer refuses before the sign-in is
        // used up.
        let open = || egress::ask(endpoint.as_str(), Provider::Legacy, PermitKind::TokenExchange).is_ok();
        let authority = WriteAuthority::of(&open);
        entry.vault().check_sign_in_writable(authority).map_err(|error| sign_in_kept(error.into()))?;
        let binding = slot.take(&returned, now_ms)?;
        // The exchange records a binding of its own for what it stores.
        entry.vault().abandon_sign_in_under(binding.session.id(), authority);
        let verifier = pkce_verifier(binding.session.grant_secret());
        (binding, verifier)
    };
    let code = returned.code.ok_or_else(|| CredentialCommandError::new(SIGN_IN_MATERIAL_INVALID))?;
    let mut unsent = false;
    let outcome = exchange_at(entry, &code, &verifier, OWNER_REDIRECT_URI, endpoint, loopback, &mut unsent).await;
    if unsent && slot.restore(binding) { return outcome.map_err(sign_in_kept); }
    outcome
}

#[cfg(test)]
async fn complete_at(entry: &CredentialVaultEntry, slot: &OwnerSignInSlot, returned: OwnerReturn, stub: &str, now_ms: i64) -> Result<OwnerSignIn, CredentialCommandError> {
    redeem(entry, slot, returned, super::exchange::stub_endpoint(stub)?, true, now_ms).await
}

#[cfg(test)]
#[path = "owner_session_tests.rs"]
mod tests;
