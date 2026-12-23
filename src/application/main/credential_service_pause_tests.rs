// SPDX-License-Identifier: AGPL-3.0-only

// What the credential commands do to the installed service: a rotation gives a
// running service back, and an account that cannot work on the data folder is
// refused before anything is stopped.

#[derive(Default)]
struct FakeCredentialService {
    running: bool,
    refuse_pause: bool,
    refuse_resume: bool,
    calls: Vec<&'static str>,
}

impl CredentialService for FakeCredentialService {
    fn is_running(&mut self) -> Result<bool, Box<dyn std::error::Error>> { Ok(self.running) }
    fn stop(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.calls.push("stop");
        self.running = false;
        Ok(())
    }
    fn pause(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.calls.push("pause");
        if self.refuse_pause { return Err("pause-refused".into()); }
        self.running = false;
        Ok(())
    }
    fn resume(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        self.calls.push("resume");
        if self.refuse_resume { return Err("resume-refused".into()); }
        self.running = true;
        Ok(())
    }
}

fn running_service() -> FakeCredentialService {
    FakeCredentialService { running: true, ..FakeCredentialService::default() }
}

#[test]
fn key_rotation_starts_a_running_service_again() {
    let root = root(); store_owner(root.path(), "access-0001", "refresh-0001");
    let config = command_config(root.path());
    let mut service = running_service();
    let result = run_credential_command(&config, &ControlCommand::RotateCredentialKey, &mut service, test_bridge).expect("rotation");
    assert_eq!(result, serde_json::json!({"status":"rotated", "rows":1, "keyAgeDays":0, "service":"started"}));
    assert_eq!(service.calls, ["pause", "resume"], "never the persistent stop");

    // One that was stopped stays stopped.
    let mut service = FakeCredentialService::default();
    let result = run_credential_command(&config, &ControlCommand::RotateCredentialKey, &mut service, test_bridge).expect("rotation");
    assert_eq!(result["service"], "stopped");
    assert!(service.calls.is_empty());
}

#[test]
fn a_failed_key_rotation_still_starts_the_service_again() {
    let root = root(); store_owner(root.path(), "access-0001", "refresh-0001");
    let config = command_config(root.path());
    // A second Hub process holds the data folder, so the rotation is refused.
    let held = AdmittedUserHub::admit(root.path()).expect("held");
    let mut service = running_service();
    assert!(run_credential_command(&config, &ControlCommand::RotateCredentialKey, &mut service, test_bridge).is_err());
    assert_eq!(service.calls, ["pause", "resume"]);
    assert!(service.running);
    drop(held);

    // A start that fails is never reported as a plain success.
    let mut service = FakeCredentialService { refuse_resume: true, ..running_service() };
    let error = run_credential_command(&config, &ControlCommand::RotateCredentialKey, &mut service, test_bridge).unwrap_err().to_string();
    assert!(error.contains("was rotated") && error.contains("not running") && error.contains("resume-refused"), "{error}");

    // A refused stop leaves the service running: only that is reported.
    let mut service = FakeCredentialService { refuse_pause: true, ..running_service() };
    let error = run_credential_command(&config, &ControlCommand::RotateCredentialKey, &mut service, test_bridge).unwrap_err().to_string();
    assert_eq!(error, "pause-refused");
    assert_eq!(service.calls, ["pause"]);
}

#[test]
fn credential_commands_refuse_a_foreign_data_folder_before_they_stop_the_service() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = root(); store_owner(root.path(), "access-0001", "refresh-0001");
    let config = command_config(root.path());
    // The same check that refuses root on a folder of the service account.
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o755)).expect("folder mode");
    for command in [ControlCommand::SignOut, ControlCommand::RotateCredentialKey] {
        let mut service = running_service();
        let error = run_credential_command(&config, &command, &mut service, test_bridge).unwrap_err().to_string();
        assert_eq!(error, CREDENTIAL_CONTROL_ACCOUNT);
        assert!(service.running && service.calls.is_empty(), "nothing was stopped");
    }
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).expect("folder mode");
    assert_eq!(count(root.path(), "SELECT count(*) FROM credential_pairs"), 1);
}
