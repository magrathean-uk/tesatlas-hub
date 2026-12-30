// SPDX-License-Identifier: AGPL-3.0-only
#![forbid(unsafe_code)]

//! Safe observations of the zeroising wrapper and invalid second-token path.

use std::{cell::RefCell, rc::Rc};

use tesatlas_hub::credentials::{CredentialError, OwnerTokens};
use tesatlas_hub::auth::credential_sign_in::observe_file_token_drops;
use zeroize::Zeroizing;

#[test]
fn invalid_refresh_is_rejected_after_a_valid_access_input() {
    let observed = Rc::new(RefCell::new(Vec::new()));
    let output = Rc::clone(&observed);
    let result = observe_file_token_drops(
        move |before, after| output.borrow_mut().push((before, after)),
        || OwnerTokens::from_file_bytes(
            Zeroizing::new(vec![b'X'; 12_347]),
            Zeroizing::new(vec![0xff]),
        ),
    );
    assert!(matches!(result, Err(CredentialError::InvalidTokenBytes)));
    assert_eq!(&*observed.borrow(), &[(12_347, 0)]);
}
