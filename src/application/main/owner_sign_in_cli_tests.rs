// SPDX-License-Identifier: AGPL-3.0-only

// `setup begin` and `setup complete`: their grammar, and what the command
// forwards of the address the owner brings back.

#[test]
fn owner_sign_in_setup_grammar_keeps_the_old_form_and_takes_no_code_argument() {
    use operator::cli::OwnerSetupStep;
    let parse = |args: &[&str]| Cli::try_parse_from([&["tesatlas-hub"][..], args].concat()).map(|cli| cli.command);
    assert!(matches!(parse(&["setup"]).expect("material"), Command::Setup { step: None, vehicle_id: None, all_vehicles: false }));
    assert!(matches!(parse(&["setup", "--vehicle-id", "70"]).expect("material"), Command::Setup { step: None, vehicle_id: Some(70), all_vehicles: false }));
    assert!(matches!(parse(&["setup", "begin"]).expect("begin"), Command::Setup { step: Some(OwnerSetupStep::Begin), .. }));
    assert!(matches!(parse(&["setup", "complete", "--all-vehicles"]).expect("complete"),
        Command::Setup { step: Some(OwnerSetupStep::Complete { vehicle_id: None, all_vehicles: true }), .. }));
    for args in [&["setup", "complete", "tesla://auth/callback?code=x"][..], &["setup", "complete", "--code", "x"], &["setup", "complete", "--state", "x"],
        &["setup", "begin", "--all-vehicles"], &["setup", "--all-vehicles", "complete"], &["setup", "complete", "--vehicle-id", "70", "--all-vehicles"]] {
        assert!(parse(args).is_err(), "{args:?}");
    }
    for args in [&["setup", "begin"][..], &["setup", "complete"]] {
        let command = parse(args).expect("parses");
        assert_eq!(operator::admission::route(&command), operator::admission::Route::Service);
        assert!(!operator::admission::requires_user_hub_admission(&command), "forwarded, never the lifetime lock");
    }
}

#[test]
fn owner_sign_in_returned_address_is_checked_before_it_is_forwarded() {
    for accepted in ["tesla://auth/callback?code=synthetic-code-0001&state=synthetic-state\n",
        "{\"code\":\"synthetic-code-0001\",\"state\":\"synthetic-state\"}\n"] {
        let input = owner_return_input(accepted.as_bytes()).unwrap_or_else(|refusal| panic!("{}", refusal.code));
        assert_eq!(input.0, accepted);
        assert!(!format!("{input:?}").contains("synthetic-code-0001"));
    }
    for (refused, code) in [
        ("tesla://auth/callback?code=synthetic-code-0001", "sign_in_state_missing"),
        ("synthetic-code-0001", "sign_in_material_invalid"),
        ("{\"code\":\"synthetic-code-0001\",\"state\":\"s\",\"access_token\":\"x\"}", "source_credential_disabled"),
        ("", "sign_in_material_invalid"),
    ] {
        let refusal = owner_return_input(refused.as_bytes()).unwrap_err();
        assert_eq!(refusal.code, code, "{refused}");
        assert!(!refusal.message.contains("synthetic-code-0001"), "no code in the refusal");
    }
}

#[test]
fn owner_sign_in_prompt_passes_on_a_failed_echo_restoration() {
    use tesatlas_hub::data_recovery::DataRecoveryError;
    let text = "terminal echo could not be restored after the password prompt; run `stty sane` before typing anything else";
    let refusal = prompt_refusal(DataRecoveryError::PasswordInput(text));
    assert_eq!(refusal.code, operator::admission::SETUP_INPUT_INVALID);
    assert!(refusal.message.contains(text), "{}", refusal.message);
}

#[test]
fn owner_sign_in_report_names_setup_begin_after_a_failed_discovery() {
    for code in ["discovery_selection_required", "discovery_vehicle_not_listed", "discovery_unavailable", "window_closed"] {
        let mut report = serde_json::json!({"status": "signed_in", "vehicleDiscovery": "failed", "discoveryCode": code, "discoveryMessage": "run setup again"});
        name_next_steps(&mut report, 300);
        let text = report["discoveryMessage"].as_str().expect("text");
        assert!(text.contains("setup begin") && !text.contains("run setup again"), "{code}: {text}");
        assert_eq!(report["discoveryCode"], code);
    }
}

/// With no car configured and no interval, setting the interval alone would
/// still record nothing, so the report gives both steps.
#[test]
fn owner_sign_in_report_names_both_steps_when_no_car_and_no_interval_are_set() {
    let mut report = serde_json::json!({"status": "signed_in", "vehicleDiscovery": "failed", "discoveryCode": "discovery_selection_required", "discoveryMessage": "run setup again"});
    name_next_steps(&mut report, 0);
    assert_eq!(report["collectionCode"], "collection_interval_unavailable", "{report}");
    assert!(report["discoveryMessage"].as_str().is_some_and(|text| text.contains("setup begin")), "{report}");
}

#[test]
fn owner_sign_in_report_says_when_collection_stays_off() {
    let signed_in = serde_json::json!({"status": "signed_in", "vehicleDiscovery": "configured", "vehiclesConfigured": 1});
    let mut report = signed_in.clone();
    name_next_steps(&mut report, 0);
    assert_eq!(report["collectionState"], "off", "{report}");
    assert_eq!(report["collectionCode"], "collection_interval_unavailable", "{report}");
    let text = report["collectionMessage"].as_str().expect("text");
    assert!(text.contains("interval_seconds = 300 in the [collector] table") && text.contains("restart"), "{text}");
    for (mut on, interval) in [(signed_in.clone(), 300), (signed_in, 0)] {
        if interval == 0 {
            // The fresh install that just set the interval.
            on["collectionIntervalSeconds"] = 300.into();
        }
        let before = on.clone();
        name_next_steps(&mut on, interval);
        assert_eq!(on, before);
    }
}
