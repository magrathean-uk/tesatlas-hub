// SPDX-License-Identifier: AGPL-3.0-only

//! The credential tests that need the library as a production build links it,
//! without `cfg(test)`. They share one executable, so they also share a process:
//! a test that changes process state, such as the environment, the working folder
//! or the umask, belongs in a target of its own.
//!
//! Run one group with its module name:
//! `cargo test --locked --test credentials credential_file_custody`.

#[path = "credentials/credential_decode_zeroise.rs"]
mod credential_decode_zeroise;
#[path = "credentials/credential_file_custody.rs"]
mod credential_file_custody;
#[path = "credentials/credential_vault_production_claims.rs"]
mod credential_vault_production_claims;
