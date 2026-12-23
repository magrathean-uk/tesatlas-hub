// SPDX-License-Identifier: AGPL-3.0-only

use super::*;

#[test]
fn a_rejected_refresh_still_requires_sign_in_after_receipt_expiry() {
    use OwnerRefreshProgress::{AttemptRecorded, NoneSent, SignInRequired};
    let mut f = Fixture::new();
    let pair = f.pair(CredentialSlot::OwnerApi, 1, "synthetic-input");
    f.put(&pair, ReplacePolicy::OnlyIfEmpty).unwrap();
    assert_eq!(f.store.owner_refresh_progress().unwrap(), Some(NoneSent));
    let id = f.begin(CredentialSlot::OwnerApi, 1);
    assert_eq!(
        f.store.owner_refresh_progress().unwrap(),
        Some(AttemptRecorded)
    );
    f.conn
        .close_credential_refresh_attempt(
            id,
            generation(1),
            OutboundRequestOutcome::AuthenticationRejected,
            Some(400),
            None,
            false,
        )
        .unwrap();
    f.conn.credential_durability_barrier().unwrap();
    assert_eq!(
        f.store.owner_refresh_progress().unwrap(),
        Some(SignInRequired)
    );
    f.conn.test_connection().execute("UPDATE outbound_request_receipts SET started_at_ms=0,completed_at_ms=1,duration_ms=1 WHERE id=?1",[id.0]).unwrap();
    let tx = Transaction::new_unchecked(f.conn.test_connection(), TransactionBehavior::Immediate)
        .unwrap();
    prune_expired_outbound_request_receipts(&tx).unwrap();
    tx.commit().unwrap();
    assert_eq!(f.count("credential_refresh_attempts"), 0);
    assert_eq!(f.count("credential_refresh_fences"), 1);
    assert_refusal(
        f.conn
            .begin_credential_refresh(CredentialSlot::OwnerApi, generation(1)),
        BeginRefusal::TokenSpent,
    );
    assert_eq!(
        f.store.owner_refresh_progress().unwrap(),
        Some(SignInRequired)
    );

    // The old fence cannot keep an independent replacement in a stopped state.
    let replacement = f.pair(CredentialSlot::OwnerApi, 2, "replacement-input");
    f.put(&replacement, ReplacePolicy::ReplaceAny).unwrap();
    assert_eq!(f.store.owner_refresh_progress().unwrap(), Some(NoneSent));
}
