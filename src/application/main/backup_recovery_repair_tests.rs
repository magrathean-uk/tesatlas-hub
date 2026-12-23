// SPDX-License-Identifier: AGPL-3.0-only

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

use tesatlas_hub::{
    db::HubStore,
    runtime::backup_schedule::{BackupJob, BackupRunner, StoreBackupRunner},
};

use crate::{Cli, Command, run, set_operator_home, set_password_input};

const PASSWORD: &str = "correct horse battery staple";
/// A password file the schedule accepts today that one line cannot
/// carry: LF, CR and NUL inside, and a trailing line end it keeps.
const SCHEDULED_PASSWORD_FILE: &[u8] = b"line one\nline two\rcarriage\0nul end\n\n";
/// The first line that selects the password-file mode.
const FILE_HEADER: &[u8] = b"#pw-file\n";

fn private_directory(path: &Path) {
    fs::create_dir_all(path).expect("directory");
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("private directory");
}

fn line(password: &str) -> Vec<u8> {
    format!("{password}\n").into_bytes()
}

struct Fixture {
    _temporary: tempfile::TempDir,
    root: PathBuf,
    data: PathBuf,
    config: PathBuf,
    installation_id: uuid::Uuid,
}

/// A synthetic Hub under `base` (the configured temporary folder when
/// `None`).
fn fixture_in(base: Option<&Path>) -> Fixture {
    let temporary = match base {
        Some(base) => tempfile::Builder::new().prefix("m06-t14-").tempdir_in(base),
        None => tempfile::tempdir(),
    }
    .expect("temporary root");
    let root = temporary.path().canonicalize().expect("canonical root");
    private_directory(&root);
    let data = root.join("data");
    private_directory(&data);
    let installation_id = HubStore::initialize(&data)
        .expect("store")
        .installation_id()
        .expect("installation");
    let config = root.join("config.toml");
    fs::write(&config, format!("data_dir = {data:?}\nbind = '127.0.0.1:18443'\n")).expect("config");
    fs::set_permissions(&config, fs::Permissions::from_mode(0o600)).expect("private config");
    private_directory(&root.join("home"));
    Fixture {
        _temporary: temporary,
        root,
        data,
        config,
        installation_id,
    }
}

impl Fixture {
    /// Runs one command with `input` offered as standard input.
    async fn run(&self, command: Command, input: Vec<u8>) -> Result<(), Box<dyn std::error::Error>> {
        set_password_input(Some(input));
        set_operator_home(Some(self.root.join("home")));
        let outcome = run(Cli {
            config: Some(self.config.clone()),
            command,
        })
        .await;
        set_operator_home(None);
        set_password_input(None);
        outcome
    }

    fn bundles(&self, destination: &Path) -> usize {
        fs::read_dir(destination)
            .expect("destination listing")
            .filter(|entry| {
                entry
                    .as_ref()
                    .is_ok_and(|entry| entry.path().extension().is_some_and(|extension| extension == "tlbk"))
            })
            .count()
    }
}

fn verify(source: &Path) -> Command {
    Command::VerifyBackup {
        source: source.to_path_buf(),
        plaintext_directory: false,
    }
}

/// Finding 1: a bundle the scheduled runner wrote with a password holding
/// LF, CR and NUL verifies and restores through the shipped commands in
/// the password-file mode; the line mode refuses that input, it does not
/// guess at it.
#[tokio::test]
async fn backup_f1_scheduled_bundle_with_line_ends_verifies_and_restores() {
    let hub = fixture_in(None);
    let destination = hub.root.join("backups");
    private_directory(&destination);
    let password_file = hub.root.join("backup-password");
    fs::write(&password_file, SCHEDULED_PASSWORD_FILE).expect("password file");
    fs::set_permissions(&password_file, fs::Permissions::from_mode(0o600)).expect("mode 0600");
    let report = StoreBackupRunner::new(HubStore::initialize(&hub.data).expect("store"))
        .run(&BackupJob {
            destination: destination.clone(),
            password: tesatlas_hub::runtime::backup_schedule::PasswordSource::File(password_file),
            keep: None,
            cancel: Arc::new(AtomicBool::new(false)),
            scratch: Default::default(),
        })
        .expect("the scheduled runner writes a bundle");
    let bundle = PathBuf::from(report["path"].as_str().expect("bundle path"));
    let mut input = FILE_HEADER.to_vec();
    input.extend_from_slice(SCHEDULED_PASSWORD_FILE);

    hub.run(verify(&bundle), input.clone())
        .await
        .expect("verify-backup takes the schedule's password");
    let restored = hub.root.join("restored");
    hub.run(
        Command::RestoreData {
            source: bundle.clone(),
            destination: restored.clone(),
            plaintext_directory: false,
        },
        input,
    )
    .await
    .expect("restore-data takes the schedule's password");
    let store = HubStore::initialize(&restored).expect("restored Hub opens");
    assert_eq!(store.installation_id().expect("installation"), hub.installation_id);

    let error = hub
        .run(verify(&bundle), SCHEDULED_PASSWORD_FILE.to_vec())
        .await
        .expect_err("the line mode refuses input after the first line");
    assert!(!error.to_string().contains("line one"), "the password is never echoed");
}

/// Finding 2: `backup` refuses a destination that is a symbolic link to a
/// private folder, and writes nothing behind it.
#[tokio::test]
async fn backup_f2_command_refuses_a_destination_link() {
    let hub = fixture_in(None);
    let target = hub.root.join("private-target");
    private_directory(&target);
    let link = hub.root.join("backups-link");
    std::os::unix::fs::symlink(&target, &link).expect("link");
    let error = hub
        .run(Command::Backup { destination: link }, line(PASSWORD))
        .await
        .expect_err("a destination link is refused");
    assert!(error.to_string().contains("symbolic link"), "{error}");
    assert_eq!(hub.bundles(&target), 0, "nothing written behind the link");
    hub.run(Command::Backup { destination: target.clone() }, line(PASSWORD))
        .await
        .expect("the folder itself");
    assert_eq!(hub.bundles(&target), 1);
}

/// Finding 4: on a volume that enforces ownership, `backup` refuses a
/// destination that other accounts can read, list or search, by mode or
/// by an ACL, and admits an owner-only folder.
#[tokio::test]
async fn backup_f4_command_destination_must_be_owner_only() {
    let Some(base) = ownership_enforcing_base() else {
        assert!(
            std::env::var_os("TESATLAS_HUB_ALLOW_SKIPPED_TESTS").is_some(),
            "no temporary folder on a volume that enforces ownership; set TMPDIR to one, or set TESATLAS_HUB_ALLOW_SKIPPED_TESTS to go without this check"
        );
        return;
    };
    let hub = fixture_in(Some(&base));
    for mode in [0o755, 0o750, 0o711] {
        let destination = hub.root.join(format!("mode-{mode:o}"));
        fs::create_dir(&destination).expect("folder");
        fs::set_permissions(&destination, fs::Permissions::from_mode(mode)).expect("mode");
        let error = hub
            .run(Command::Backup { destination: destination.clone() }, line(PASSWORD))
            .await
            .expect_err("foreign access is refused");
        assert!(error.to_string().contains("private folder"), "{mode:o}: {error}");
        assert_eq!(hub.bundles(&destination), 0, "{mode:o}: nothing written");
    }
    #[cfg(target_os = "macos")]
    {
        let listed = hub.root.join("acl-list");
        private_directory(&listed);
        let status = std::process::Command::new("/bin/chmod")
            .args(["+a", "group:everyone allow list,search"])
            .arg(&listed)
            .status()
            .expect("chmod");
        assert!(status.success(), "ACL set");
        let error = hub
            .run(Command::Backup { destination: listed.clone() }, line(PASSWORD))
            .await
            .expect_err("an ACL grant is refused");
        assert!(error.to_string().contains("private folder"), "{error}");
        assert_eq!(hub.bundles(&listed), 0, "nothing written");
    }
    let private = hub.root.join("private");
    private_directory(&private);
    hub.run(Command::Backup { destination: private.clone() }, line(PASSWORD))
        .await
        .expect("an owner-only folder");
    assert_eq!(hub.bundles(&private), 1);
}

/// A temporary base on a local volume that enforces ownership: the
/// configured temporary folder may be on one that ignores it, where the
/// POSIX checks rightly do not apply.
fn ownership_enforcing_base() -> Option<PathBuf> {
    let candidates = std::iter::once(std::env::temp_dir());
    #[cfg(target_os = "macos")]
    let candidates = candidates.chain(
        std::process::Command::new("/usr/bin/getconf")
            .arg("DARWIN_USER_TEMP_DIR")
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| PathBuf::from(String::from_utf8_lossy(&output.stdout).trim())),
    );
    let mut candidates = candidates;
    candidates.find(|candidate| enforces_ownership(candidate))
}

#[cfg(target_os = "macos")]
fn enforces_ownership(path: &Path) -> bool {
    // <sys/mount.h> flags as statfs(2) reports them.
    const MNT_LOCAL: u32 = 0x0000_1000;
    const MNT_IGNORE_OWNERSHIP: u32 = 0x0020_0000;
    rustix::fs::statfs(path)
        .is_ok_and(|stats| stats.f_flags & MNT_LOCAL != 0 && stats.f_flags & MNT_IGNORE_OWNERSHIP == 0)
}

#[cfg(not(target_os = "macos"))]
fn enforces_ownership(path: &Path) -> bool {
    path.is_dir()
}
