// SPDX-License-Identifier: AGPL-3.0-only

//! Access to the plain loopback listener: one expected Host and one bearer,
//! which the Hub keeps in its data folder for the owner's local clients.

use super::*;
use std::{
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
};

const TOKEN_FILE: &str = "local-api-token";
/// Named relative to the data folder, so the message carries no private path.
const INVALID_TOKEN_FILE: &str = "local API bearer file secrets/local-api-token is invalid; \
     delete it and start the Hub again to have a new one made";

#[derive(Clone)]
pub(super) struct LocalLoopbackAccess {
    expected_host: String,
    token_digest: Sha256Digest,
}

impl LocalLoopbackAccess {
    pub(super) fn load_or_create(
        data_dir: &FsPath,
        bind: std::net::SocketAddr,
    ) -> std::io::Result<Self> {
        let secrets = data_dir.join("secrets");
        match fs::DirBuilder::new().mode(0o700).create(&secrets) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
        let directory = fs::symlink_metadata(&secrets)?;
        if !directory.file_type().is_dir()
            || directory.uid() != getuid().as_raw()
            || directory.mode() & 0o077 != 0
        {
            return Err(std::io::Error::other(
                "local API secret directory is unsafe",
            ));
        }
        let path = secrets.join(TOKEN_FILE);
        match fs::symlink_metadata(&path) {
            // An earlier version made the file under its final name before it
            // wrote the token, so a start that was cut short left it empty. No
            // client can hold a token from it.
            Ok(existing) if existing.file_type().is_file() && existing.len() == 0 => {
                create_token(&secrets, &path)?;
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                create_token(&secrets, &path)?;
            }
            Err(error) => return Err(error),
        }
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.nlink() != 1 || metadata.mode() & 0o777 != 0o600 {
            return Err(std::io::Error::other("local API bearer file is unsafe"));
        }
        let token = read_tls_identity_file(&path, 65, true)?;
        let token = token
            .strip_suffix(b"\n")
            .ok_or_else(|| std::io::Error::other(INVALID_TOKEN_FILE))?;
        if token.len() != 64 || !token.iter().all(u8::is_ascii_hexdigit) {
            return Err(std::io::Error::other(INVALID_TOKEN_FILE));
        }
        Ok(Self {
            expected_host: bind.to_string(),
            token_digest: Sha256Digest::of_bytes(token),
        })
    }
}

/// Writes a new token beside its final name and moves it there once it is on
/// disk, so an interrupted start leaves a whole token or none.
fn create_token(secrets: &FsPath, path: &FsPath) -> std::io::Result<()> {
    let mut random = [0_u8; 32];
    getrandom::fill(&mut random)
        .map_err(|_| std::io::Error::other("local API entropy is unavailable"))?;
    // One Hub at a time holds the data folder, so a file under this name was
    // left by a start that was cut short.
    let temporary = secrets.join(format!(".{TOKEN_FILE}.tmp"));
    match fs::remove_file(&temporary) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let published = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        file.write_all(format!("{}\n", hex::encode(random)).as_bytes())?;
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if published.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    published?;
    fs::File::open(secrets)?.sync_all()
}

/// A browser asks with this request, which never carries a bearer, whether it
/// may send the real one. The CORS layer answers it and calls no handler.
fn is_cors_preflight(request: &Request<Body>) -> bool {
    request.method() == axum::http::Method::OPTIONS
        && request.headers().contains_key(header::ORIGIN)
        && request
            .headers()
            .contains_key(header::ACCESS_CONTROL_REQUEST_METHOD)
}

pub(super) async fn require_local_loopback_access(
    State(access): State<LocalLoopbackAccess>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let mut hosts = request.headers().get_all(header::HOST).iter();
    let host_is_expected = hosts
        .next()
        .and_then(|value| value.to_str().ok())
        .is_some_and(|host| host == access.expected_host)
        && hosts.next().is_none();
    if !host_is_expected
        || request
            .uri()
            .authority()
            .is_some_and(|authority| authority.as_str() != access.expected_host)
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    if matches!(
        request.uri().path(),
        "/healthz" | "/readyz" | "/.well-known/teslatlas-hub" | "/v1/internal/fleet-telemetry"
    ) || crate::platform::name_migration::wire::is_discovery_path(request.uri().path())
        || is_cors_preflight(&request)
    {
        return next.run(request).await;
    }
    if request
        .headers()
        .get_all(header::AUTHORIZATION)
        .iter()
        .count()
        != 1
        || !bearer_from_headers(request.headers())
            .is_some_and(|bearer| access.token_digest.matches(bearer.as_bytes()))
    {
        return unauthorized();
    }
    next.run(request).await
}
