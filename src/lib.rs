// SPDX-License-Identifier: AGPL-3.0-only

#![forbid(unsafe_code)]
// Intentional API surface: multi-arg import/finalize and complex store
// closures are preferred over artificial parameter objects for now.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

/// `test_limit!(name, TEST_NAME: T = value)` makes `name()` the production limit
/// `value`. In a test build, `TEST_NAME` is that limit for the current thread: a test
/// that sets it crosses the limit with little data, and tests beside it are not
/// touched, because each runs on a thread of its own.
macro_rules! test_limit {
    ($name:ident, $test:ident: $type:ty = $value:expr) => {
        #[cfg(test)]
        thread_local! {
            #[allow(clippy::missing_const_for_thread_local)]
            pub(crate) static $test: std::cell::Cell<$type> = std::cell::Cell::new($value);
        }
        #[cfg(test)]
        fn $name() -> $type {
            $test.get()
        }
        #[cfg(not(test))]
        fn $name() -> $type {
            $value
        }
    };
}

pub mod api;
pub mod auth;
pub mod collection;
pub mod geo;
pub mod import;
pub mod platform;
pub mod runtime;
pub mod storage;
pub mod sync;

#[path = "../source_identity.rs"]
mod source_identity;

// Module paths kept for the Hub binaries and the integration tests. The library
// is internal to this repository, not a supported external API: public items
// may change or disappear without notice. New code should prefer the domain
// paths above.
pub use api::{fleet_api, http_range, owner_api, protocol, server, transport};
pub use auth::{
    credential_recovery, credentials, crypto, fleet_credentials, legacy_auth,
    legacy_owner_credentials, source_token_envelope,
};
pub use auth::credential_vault::entry::{open_credential_vault_for_entry, CredentialVaultEntry, CredentialVaultEntryError, SourceTakeoverOutcome};

pub use collection::{collector, current_state, fleet_telemetry, tesla_stream};
pub use geo::{geocoder, gpx, location, terrain, terrain_cache};
pub use import::source_db::{
    direct as source_db_direct, fragments as source_db_fragments, importer as source_db_import,
    parity as source_db_parity, progress as source_db_progress, projection as source_db_projection,
    projection_state as import_projection_state, reader as source_db_reader,
    schema as source_db_schema, source as source_db_connection, stage as source_db_stage,
};
#[cfg(unix)]
#[doc(hidden)]
pub use platform::hub_user_process;
#[cfg(target_os = "linux")]
pub use platform::linux_systemd;
#[cfg(target_os = "macos")]
pub use platform::mac_serve_admission;
pub use runtime::{config, diagnostics, lifecycle};
pub use storage::{data_recovery, db};
pub use sync::{
    hub_pack, physical_fragments, physical_publication, updates_delivery, updates_logical,
};

#[cfg(unix)]
pub(crate) use platform::user_lifetime_lock;
pub(crate) use storage::durability_fault;
pub(crate) use sync::manifest_signing;

pub const BUILD_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const SOURCE_URL: &str = "https://github.com/magrathean-uk/tesatlas-hub";
pub const UNBOUND_SOURCE_ERROR: &str = "this non-distributable developer build has no exact \
source identity; rebuild with TESATLAS_HUB_SOURCE_COMMIT set to a pushed 40-hex commit";
const SOURCE_COMMIT_RAW: &str = env!("TESATLAS_HUB_SOURCE_COMMIT");

/// Exact source commit embedded by an explicit build input.
pub fn source_commit() -> Option<&'static str> {
    source_identity::is_exact_commit(SOURCE_COMMIT_RAW).then_some(SOURCE_COMMIT_RAW)
}

fn corresponding_source_url_for(source_commit: &str) -> Option<String> {
    source_identity::is_exact_commit(source_commit)
        .then(|| format!("{SOURCE_URL}/tree/{source_commit}"))
}

/// Immutable Corresponding Source URL, absent for an unbound developer build.
pub fn corresponding_source_url() -> Option<String> {
    corresponding_source_url_for(SOURCE_COMMIT_RAW)
}

fn discovery_source_url_for(source_commit: &str) -> String {
    corresponding_source_url_for(source_commit).unwrap_or_else(|| SOURCE_URL.to_owned())
}

/// Discovery remains profile-compatible while distinguishing an unbound build.
pub fn discovery_source_url() -> String {
    discovery_source_url_for(SOURCE_COMMIT_RAW)
}

#[cfg(test)]
pub(crate) fn private_tempdir() -> std::io::Result<tempfile::TempDir> {
    use std::os::unix::fs::PermissionsExt;

    tempfile::Builder::new()
        .prefix("v")
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
}

/// Byte search for tests that look for a secret in whole files. A `windows` scan of
/// a large file takes minutes in an unoptimised build.
#[cfg(test)]
pub(crate) mod test_bytes {
    pub(crate) fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        assert!(!needle.is_empty(), "every file holds an empty needle");
        memchr::memmem::find(haystack, needle).is_some()
    }
}

#[cfg(test)]
pub(crate) mod test_assertions {
    /// Assert the result condition before extracting its value for later checks.
    pub(crate) trait LabelledResult<T, E> {
        #[track_caller]
        fn labelled_ok(self, test: &str, condition: &str) -> T;
        #[track_caller]
        fn labelled_err(self, test: &str, condition: &str) -> E;
    }

    impl<T, E: std::fmt::Debug> LabelledResult<T, E> for Result<T, E> {
        #[track_caller]
        fn labelled_ok(self, test: &str, condition: &str) -> T {
            assert!(
                self.is_ok(),
                "assertion failed: {test}: {condition}; error={:?}",
                self.as_ref().err()
            );
            match self {
                Ok(value) => value,
                Err(_) => unreachable!("labelled success assertion passed"),
            }
        }

        #[track_caller]
        fn labelled_err(self, test: &str, condition: &str) -> E {
            assert!(self.is_err(), "assertion failed: {test}: {condition}");
            match self {
                Err(error) => error,
                Ok(_) => unreachable!("labelled refusal assertion passed"),
            }
        }
    }
}

/// One process-wide log capture for tests. Tests that read their own log lines
/// share it, because a process may install only one global `tracing` subscriber:
/// two helpers that each installed their own made whichever ran second fail, so
/// the outcome depended on test order. The subscriber is installed once, at
/// `TRACE`, and writes each event to a buffer of the thread that emitted it, so
/// every callsite stays enabled for every thread (a scoped subscriber would let a
/// callsite first reached by another thread cache as disabled) and a thread that
/// has not armed a buffer captures nothing.
#[cfg(test)]
pub(crate) mod test_log_capture {
    use std::{
        collections::HashMap,
        io::Write,
        sync::{LazyLock, Mutex, Once},
        thread::{self, ThreadId},
    };

    static BUFFERS: LazyLock<Mutex<HashMap<ThreadId, Vec<u8>>>> = LazyLock::new(Default::default);

    #[derive(Clone, Copy)]
    struct Capture;

    // Keep level delimiters, but omit wall time. At 10.5 and 20.5 seconds
    // past the minute the real timer matches the privacy sentinels used
    // by the terrain tests, even with a completely empty event payload.
    impl tracing_subscriber::fmt::time::FormatTime for Capture {
        fn format_time(
            &self,
            writer: &mut tracing_subscriber::fmt::format::Writer<'_>,
        ) -> std::fmt::Result {
            writer.write_str("test")
        }
    }

    #[test]
    fn captured_lines_keep_decimal_event_fields_without_a_wall_clock() {
        arm();
        tracing::debug!(sample = 10.5, second = 20.5, "test event");
        let captured = disarm();
        assert!(captured.starts_with("test DEBUG "));
        assert!(captured.contains("sample=10.5"));
        assert!(captured.contains("second=20.5"));
    }

    impl Write for Capture {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if let Some(buffer) = BUFFERS
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get_mut(&thread::current().id())
            {
                buffer.extend_from_slice(bytes);
            }
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Capture {
        type Writer = Capture;

        fn make_writer(&'a self) -> Self::Writer {
            *self
        }
    }

    /// Install the capture (once) and start an empty buffer for this thread.
    pub(crate) fn arm() {
        static INSTALL: Once = Once::new();
        INSTALL.call_once(|| {
            tracing::subscriber::set_global_default(
                tracing_subscriber::fmt()
                    .with_ansi(false)
                    .with_max_level(tracing::Level::TRACE)
                    .with_timer(Capture)
                    .with_writer(Capture)
                    .finish(),
            )
            .expect("no test installs a global subscriber but this one");
        });
        BUFFERS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(thread::current().id(), Vec::new());
    }

    /// Capture this thread using the shared subscriber. A private
    /// subscriber can miss the first event at a call site when another
    /// test reaches it at the same time.
    pub(crate) fn during(action: impl FnOnce()) -> String {
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                disarm();
            }
        }
        arm();
        let _guard = Guard;
        action();
        read()
    }

    /// What this thread has logged since `arm`.
    pub(crate) fn read() -> String {
        let buffers = BUFFERS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        String::from_utf8_lossy(
            buffers
                .get(&thread::current().id())
                .map_or(&[][..], Vec::as_slice),
        )
        .into_owned()
    }

    /// Stop capturing for this thread and return what it logged.
    pub(crate) fn disarm() -> String {
        let captured = BUFFERS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(&thread::current().id())
            .unwrap_or_default();
        String::from_utf8_lossy(&captured).into_owned()
    }
}

/// Interactive legal notice printed by `tesatlas-hub legal`.
pub fn legal_notice() -> String {
    let corresponding_source = corresponding_source_url().unwrap_or_else(|| {
        "UNBOUND DEVELOPMENT BUILD; rebuild with TESATLAS_HUB_SOURCE_COMMIT before distribution"
            .to_owned()
    });
    format!(
        "Tesatlas Hub {BUILD_VERSION}\n\
         Copyright © 2026 MAGRATHEAN UK LTD\n\
         License: AGPL-3.0-only\n\
         Tesatlas Hub — originally authored by György Bolyki and published by MAGRATHEAN UK LTD. Source: {SOURCE_URL}\n\
         Corresponding Source: {corresponding_source}\n\
         Unofficial; not affiliated with Tesla, Inc. or with the makers of software it can import from; no warranty."
    )
}

#[cfg(test)]
mod legal_notice_tests {
    use super::{
        BUILD_VERSION, SOURCE_COMMIT_RAW, SOURCE_URL, UNBOUND_SOURCE_ERROR,
        corresponding_source_url, corresponding_source_url_for, discovery_source_url_for,
        legal_notice, source_commit, source_identity,
    };

    #[test]
    fn source_identity_is_an_exact_commit_or_explicitly_unbound() {
        assert_eq!(BUILD_VERSION, "2026.36.2");
        if let Some(commit) = source_commit() {
            assert!(source_identity::is_exact_commit(commit));
            assert_eq!(
                corresponding_source_url(),
                Some(format!("{SOURCE_URL}/tree/{commit}"))
            );
        } else {
            assert_eq!(SOURCE_COMMIT_RAW, source_identity::UNBOUND_SOURCE_COMMIT);
            assert_eq!(corresponding_source_url(), None);
        }
    }

    #[test]
    fn commit_validation_rejects_ambiguous_or_noncanonical_inputs() {
        assert!(source_identity::is_exact_commit(&"a".repeat(40)));
        for invalid in [
            "",
            "a",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
            "gggggggggggggggggggggggggggggggggggggggg",
            "../../aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        ] {
            assert!(!source_identity::is_exact_commit(invalid), "{invalid}");
        }
    }

    #[test]
    fn canonical_discovery_source_covers_bound_and_unbound_builds() {
        let commit = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            corresponding_source_url_for(commit),
            Some(format!("{SOURCE_URL}/tree/{commit}"))
        );
        assert_eq!(
            discovery_source_url_for(commit),
            format!("{SOURCE_URL}/tree/{commit}")
        );
        assert_eq!(corresponding_source_url_for("UNBOUND"), None);
        assert_eq!(discovery_source_url_for("UNBOUND"), SOURCE_URL);
        assert!(UNBOUND_SOURCE_ERROR.contains("non-distributable"));
    }

    #[test]
    fn legal_notice_attribution_line_equals_additional_terms() {
        let reference = include_str!("../docs/legal/additional-terms.md");
        let section = reference
            .split_once("## 1.")
            .expect("original reference has section 1")
            .1
            .split("\n## ")
            .next()
            .expect("section 1 text");
        let expected = section
            .lines()
            .find_map(|line| line.strip_prefix("> "))
            .expect("section 1 quotes the required notice");
        let notice = legal_notice();
        let actual = notice
            .lines()
            .find(|line| line.starts_with("Tesatlas Hub ") && line.contains("Source: "))
            .expect("interactive notice has an attribution line");
        assert_eq!(actual.as_bytes(), expected.as_bytes());
    }

    #[test]
    fn legal_notice_identifies_agpl_only_and_notice_facts() {
        let notice = legal_notice();
        assert!(
            notice.starts_with(&format!("Tesatlas Hub {BUILD_VERSION}\n")),
            "notice must identify the running package version: {notice}"
        );
        assert!(
            notice.contains("License: AGPL-3.0-only"),
            "notice must name AGPL-3.0-only: {notice}"
        );
        assert!(
            !notice.contains("AGPL-3.0-or-later"),
            "notice must not offer or-later: {notice}"
        );
        assert!(
            notice.contains("Copyright © 2026 MAGRATHEAN UK LTD\n"),
            "notice must name the company copyright: {notice}"
        );
        assert!(
            notice.contains("originally authored by György Bolyki")
                && notice.contains("published by MAGRATHEAN UK LTD"),
            "notice must carry the founder/company attribution: {notice}"
        );
        assert!(
            notice.contains(SOURCE_URL),
            "notice must offer the source URL: {notice}"
        );
        match corresponding_source_url() {
            Some(url) => assert!(
                notice.contains(&url),
                "notice must offer exact Corresponding Source: {notice}"
            ),
            None => assert!(
                notice.contains("UNBOUND DEVELOPMENT BUILD"),
                "unbound notice must fail closed: {notice}"
            ),
        }
        assert!(
            notice.contains("no warranty") && notice.contains("not affiliated with Tesla, Inc."),
            "notice must state no-warranty and unofficial status: {notice}"
        );
    }
}
