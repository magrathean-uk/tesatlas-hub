// SPDX-License-Identifier: AGPL-3.0-only

// The step that switches collection on: the interval in the configuration
// file, and what `setup-fleet activate` needs before it.

/// The collection interval the fresh-install setup sets (M02-T21, DEC-116):
/// the `[collector] interval_seconds` value the configuration guide documents.
#[cfg(unix)]
const SUPPORTED_COLLECTION_INTERVAL_SECONDS: u64 = 300;

/// Sets `[collector] interval_seconds` line by line, by the same rule as the
/// Mac app's `settingCollectorInterval`, so every other line stays as written.
#[cfg(unix)]
fn setting_collector_interval(content: &str, seconds: u64) -> String {
    fn uncommented(line: &str) -> &str {
        line.split('#').next().unwrap_or_default().trim()
    }
    fn is_table_header(line: &str) -> bool {
        let value = uncommented(line);
        value.starts_with('[') && value.contains(']')
    }
    fn is_interval(line: &str) -> bool {
        uncommented(line)
            .split_once('=')
            .is_some_and(|(key, _)| key.trim() == "interval_seconds")
    }
    let mut lines: Vec<String> = content.split('\n').map(str::to_owned).collect();
    let setting = format!("interval_seconds = {seconds}");
    if let Some(table) = lines.iter().position(|line| uncommented(line) == "[collector]") {
        let end = lines[table + 1..]
            .iter()
            .position(|line| is_table_header(line))
            .map_or(lines.len(), |offset| table + 1 + offset);
        match lines[table + 1..end].iter().position(|line| is_interval(line)) {
            Some(offset) => {
                let line = &mut lines[table + 1 + offset];
                let indentation: String = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
                *line = format!("{indentation}{setting}");
            }
            None => lines.insert(table + 1, setting),
        }
    } else {
        if lines.last().is_some_and(|line| !line.is_empty()) {
            lines.push(String::new());
        }
        lines.push("[collector]".to_owned());
        lines.push(setting);
    }
    if content.ends_with('\n') && lines.last().is_some_and(|line| !line.is_empty()) {
        lines.push(String::new());
    }
    lines.join("\n")
}

/// Writes the collection interval into the configuration file: the result is
/// parsed as a Hub configuration before it replaces the file, written 0600
/// through a synced temporary file beside it, and returned.
#[cfg(unix)]
fn write_collector_interval(
    config_path: &Path,
    seconds: u64,
) -> Result<HubConfig, Box<dyn std::error::Error>> {
    use std::os::unix::fs::OpenOptionsExt as _;
    let content = fs::read_to_string(config_path)?;
    let updated = setting_collector_interval(&content, seconds);
    let folder = config_path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let staged = folder.join(format!(".config.{}.tmp", uuid::Uuid::new_v4()));
    let written = (|| -> Result<HubConfig, Box<dyn std::error::Error>> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&staged)?;
        file.write_all(updated.as_bytes())?;
        file.sync_all()?;
        let config = HubConfig::load(&staged)?;
        fs::rename(&staged, config_path)?;
        fs::File::open(folder)?.sync_all()?;
        Ok(config)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&staged);
    }
    written
}

/// The refusal when the interval cannot be written. The packaged Linux service
/// and the container may read their configuration file but not change it, so
/// that case names the line the owner adds and the restart that applies it.
#[cfg(unix)]
fn interval_write_refusal(error: &(dyn std::error::Error + 'static), seconds: u64) -> OperatorRefusal {
    use std::io::ErrorKind;
    let read_only = error.downcast_ref::<std::io::Error>().is_some_and(|error| {
        matches!(
            error.kind(),
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem | ErrorKind::ResourceBusy
        )
    });
    let message = if read_only {
        format!(
            "collection is still off, because the service may not change its configuration file: \
             set interval_seconds = {seconds} in the [collector] table of config.toml yourself, then \
             restart the service (Debian: systemctl restart tesatlas-hub.service; Docker: docker \
             compose restart hub); nothing else is missing"
        )
    } else {
        format!("the collection interval could not be written: {error}")
    };
    OperatorRefusal::new("collection_interval_unavailable", message)
}

/// What a Fleet Hub still misses before collection may be switched on: its
/// own sign-in first, then a car.
#[cfg(unix)]
fn fleet_activation_refusal(signed_in: bool, has_car: bool) -> Option<OperatorRefusal> {
    if !signed_in {
        Some(OperatorRefusal::new(
            "fleet_sign_in_required",
            "sign in with your Fleet application (setup-fleet begin, then setup-fleet) before collection is switched on",
        ))
    } else if !has_car {
        Some(OperatorRefusal::new(
            "fleet_vehicles_required",
            "no car is configured; find the cars (setup-fleet discover) before collection is switched on",
        ))
    } else {
        None
    }
}

/// The same two checks where there is no macOS serve admission to ask, read
/// from the service's own store.
#[cfg(all(unix, not(target_os = "macos")))]
fn require_fleet_sign_in_and_car(store: &HubStore, data_dir: &Path) -> Result<(), OperatorRefusal> {
    let unavailable = |message: String| OperatorRefusal::new("fleet_activation_unavailable", message);
    let now_ms = current_epoch_ms().map_err(|error| unavailable(error.to_string()))?;
    let signed_in = tesatlas_hub::auth::credential_sign_in::credential_status(store, data_dir, now_ms)
        .map_err(|error| unavailable(error.to_string()))?
        .fleet_credentials
        .present;
    let has_car = !store
        .configured_tesla_vehicles()
        .map_err(|error| unavailable(error.to_string()))?
        .is_empty();
    fleet_activation_refusal(signed_in, has_car).map_or(Ok(()), Err)
}

#[cfg(all(test, unix))]
mod collection_interval_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    #[test]
    fn a_configuration_the_service_may_not_change_names_the_line_and_the_restart() {
        for kind in [
            std::io::ErrorKind::PermissionDenied,
            std::io::ErrorKind::ReadOnlyFilesystem,
            std::io::ErrorKind::ResourceBusy,
        ] {
            let refusal = interval_write_refusal(&std::io::Error::from(kind), 300);
            assert_eq!(refusal.code, "collection_interval_unavailable");
            let text = refusal.to_string();
            assert!(text.contains("interval_seconds = 300 in the [collector] table"), "{text}");
            assert!(text.contains("systemctl restart tesatlas-hub.service"), "{text}");
        }
        let other = interval_write_refusal(&std::io::Error::from(std::io::ErrorKind::InvalidData), 300);
        assert!(!other.to_string().contains("restart"), "{other}");
    }

    #[test]
    fn a_read_only_configuration_folder_is_recognised_and_left_as_it_is() {
        // Root may write anywhere, so it cannot meet this refusal.
        if rustix::process::geteuid().is_root() {
            return;
        }
        let root = tempfile::tempdir().expect("root");
        let folder = root.path().join("etc");
        fs::create_dir(&folder).expect("folder");
        let path = folder.join("config.toml");
        let content = format!("data_dir = {:?}\nbind = \"127.0.0.1:8080\"\n", root.path().join("data"));
        fs::write(&path, &content).expect("config");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("config mode");
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o500)).expect("read-only folder");
        let error = write_collector_interval(&path, 300).expect_err("the folder cannot be written");
        let refusal = interval_write_refusal(&*error, 300);
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)).expect("folder mode");
        assert!(refusal.to_string().contains("restart the service"), "{refusal}");
        assert_eq!(fs::read_to_string(&path).expect("config"), content);
    }

    #[test]
    fn activation_needs_the_sign_in_and_then_a_car() {
        let code = |signed_in, has_car| fleet_activation_refusal(signed_in, has_car).map(|refusal| refusal.code);
        assert_eq!(code(false, false).as_deref(), Some("fleet_sign_in_required"));
        assert_eq!(code(false, true).as_deref(), Some("fleet_sign_in_required"));
        assert_eq!(code(true, false).as_deref(), Some("fleet_vehicles_required"));
        assert_eq!(code(true, true), None);
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn activation_is_refused_on_a_store_without_a_sign_in() {
        let root = tempfile::tempdir().expect("root");
        fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).expect("private root");
        let store = HubStore::initialize(root.path()).expect("store");
        let refusal = require_fleet_sign_in_and_car(&store, root.path()).expect_err("no sign-in");
        assert_eq!(refusal.code, "fleet_sign_in_required");
    }
}
