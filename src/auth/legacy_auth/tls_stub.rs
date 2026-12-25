// SPDX-License-Identifier: AGPL-3.0-only

//! Test only: a loopback TLS server that writes its HTTP/2 frames by hand, so
//! a test can refuse a stream, send GOAWAY, reset a stream or cut the
//! connection at a chosen point, and count what the client sent. It also
//! stands in for servers the sign-in client must send nothing to.

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    time::Duration,
};

use rustls::{ServerConfig, ServerConnection, StreamOwned, server::Acceptor};
use url::Url;

/// What the server says in ALPN.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Alpn {
    H2,
    Http11,
    /// The server takes no notice of ALPN and selects nothing.
    Ignored,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Version {
    Tls12,
    Tls13,
}

/// The HTTP/2 error codes the tests use (RFC 9113 section 7).
pub(crate) const NO_ERROR: u32 = 0;
pub(crate) const INTERNAL_ERROR: u32 = 2;
pub(crate) const REFUSED_STREAM: u32 = 7;
pub(crate) const CANCEL: u32 = 8;

/// How the answer is cut after its status and a part of its body.
#[derive(Clone, Copy)]
pub(crate) enum Cut {
    Reset(u32),
    GoAway(u32),
    Close,
}

#[derive(Clone)]
pub(crate) enum Script {
    Answer { status: u16, body: Vec<u8> },
    /// GOAWAY as soon as the connection opens.
    GoAwayFirst,
    /// RST_STREAM with this code after the whole request.
    Reset(u32),
    /// GOAWAY with this code, naming no stream, after the whole request.
    GoAway(u32),
    Close,
    Silent,
    Partial(Cut),
}

#[derive(Default)]
pub(crate) struct Seen {
    pub connections: usize,
    /// The ALPN list of each client hello.
    pub offered: Vec<Vec<String>>,
    /// HEADERS frames, one per request.
    pub requests: usize,
    /// Bytes received inside TLS.
    pub application_bytes: usize,
}

pub(crate) struct Stub {
    pub url: Url,
    pub certificate: reqwest::Certificate,
    seen: Arc<Mutex<Seen>>,
}

impl Stub {
    pub(crate) fn spawn(alpn: Alpn, version: Version, script: Script) -> Self {
        // For the client that a test builds next.
        crate::crypto::install_default_provider();
        let identity = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_owned()]).unwrap();
        let version = match version {
            Version::Tls12 => &rustls::version::TLS12,
            Version::Tls13 => &rustls::version::TLS13,
        };
        let mut config = ServerConfig::builder_with_provider(Arc::new(crate::crypto::provider()))
            .with_protocol_versions(&[version])
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![identity.cert.der().clone()],
                rustls::pki_types::PrivateKeyDer::try_from(identity.signing_key.serialize_der())
                    .unwrap(),
            )
            .unwrap();
        config.alpn_protocols = match alpn {
            Alpn::H2 => vec![b"h2".to_vec()],
            Alpn::Http11 => vec![b"http/1.1".to_vec()],
            Alpn::Ignored => Vec::new(),
        };
        let config = Arc::new(config);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = Url::parse(&format!(
            "https://{}/oauth2/v3/token",
            listener.local_addr().unwrap()
        ))
        .unwrap();
        let seen = Arc::new(Mutex::new(Seen::default()));
        let shared = Arc::clone(&seen);
        std::thread::spawn(move || {
            for socket in listener.incoming() {
                let Ok(socket) = socket else { break };
                shared.lock().unwrap().connections += 1;
                let (config, script, seen) =
                    (Arc::clone(&config), script.clone(), Arc::clone(&shared));
                std::thread::spawn(move || serve(socket, config, alpn, script, &seen));
            }
        });
        Self {
            url,
            certificate: reqwest::Certificate::from_pem(identity.cert.pem().as_bytes()).unwrap(),
            seen,
        }
    }

    /// What arrived, read after a short pause so that the server's threads have
    /// taken in all the client wrote.
    pub(crate) async fn seen<T>(&self, read: impl FnOnce(&Seen) -> T) -> T {
        tokio::time::sleep(Duration::from_millis(300)).await;
        read(&self.seen.lock().unwrap())
    }
}

fn serve(
    mut socket: TcpStream,
    config: Arc<ServerConfig>,
    alpn: Alpn,
    script: Script,
    seen: &Mutex<Seen>,
) {
    socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut acceptor = Acceptor::default();
    let accepted = loop {
        if !matches!(acceptor.read_tls(&mut socket), Ok(read) if read > 0) {
            return;
        }
        match acceptor.accept() {
            Ok(Some(accepted)) => break accepted,
            Ok(None) => {}
            Err(_) => return,
        }
    };
    let offered = accepted
        .client_hello()
        .alpn()
        .map(|names| {
            names
                .map(|name| String::from_utf8_lossy(name).into_owned())
                .collect()
        })
        .unwrap_or_default();
    seen.lock().unwrap().offered.push(offered);
    let connection: ServerConnection = match accepted.into_connection(config) {
        Ok(connection) => connection,
        Err((_, mut alert)) => {
            let _ = alert.write_all(&mut socket);
            return;
        }
    };
    let mut stream = StreamOwned::new(connection, socket);
    if alpn != Alpn::H2 {
        let mut buffer = [0_u8; 4096];
        while let Ok(read @ 1..) = stream.read(&mut buffer) {
            seen.lock().unwrap().application_bytes += read;
        }
        return;
    }
    let _ = speak_h2(&mut stream, &script, seen);
}

type Stream = StreamOwned<ServerConnection, TcpStream>;

const DATA: u8 = 0;
const HEADERS: u8 = 1;
const RST_STREAM: u8 = 3;
const SETTINGS: u8 = 4;
const PING: u8 = 6;
const GOAWAY: u8 = 7;
const END_STREAM: u8 = 1;
const ACK: u8 = 1;
const END_HEADERS: u8 = 4;

fn frame(stream: &mut Stream, kind: u8, flags: u8, id: u32, payload: &[u8]) -> std::io::Result<()> {
    let length = u32::try_from(payload.len()).unwrap().to_be_bytes();
    let mut bytes = vec![length[1], length[2], length[3], kind, flags];
    bytes.extend_from_slice(&id.to_be_bytes());
    bytes.extend_from_slice(payload);
    stream.write_all(&bytes)?;
    stream.flush()
}

/// An HPACK block of `:status` alone: literal, name from the static table.
fn status_block(status: u16) -> Vec<u8> {
    let mut block = vec![0x08, 3];
    block.extend_from_slice(status.to_string().as_bytes());
    block
}

fn go_away(stream: &mut Stream, code: u32) -> std::io::Result<()> {
    let mut payload = 0_u32.to_be_bytes().to_vec();
    payload.extend_from_slice(&code.to_be_bytes());
    frame(stream, GOAWAY, 0, 0, &payload)
}

fn speak_h2(stream: &mut Stream, script: &Script, seen: &Mutex<Seen>) -> std::io::Result<()> {
    let mut preface = [0_u8; 24];
    stream.read_exact(&mut preface)?;
    seen.lock().unwrap().application_bytes += preface.len();
    frame(stream, SETTINGS, 0, 0, &[])?;
    if matches!(script, Script::GoAwayFirst) {
        go_away(stream, NO_ERROR)?;
    }
    loop {
        let mut head = [0_u8; 9];
        stream.read_exact(&mut head)?;
        let length = u32::from_be_bytes([0, head[0], head[1], head[2]]) as usize;
        let (kind, flags) = (head[3], head[4]);
        let id = u32::from_be_bytes([head[5], head[6], head[7], head[8]]) & 0x7fff_ffff;
        let mut payload = vec![0_u8; length];
        stream.read_exact(&mut payload)?;
        {
            let mut seen = seen.lock().unwrap();
            seen.application_bytes += head.len() + length;
            seen.requests += usize::from(kind == HEADERS);
        }
        match kind {
            SETTINGS if flags & ACK == 0 => frame(stream, SETTINGS, ACK, 0, &[])?,
            PING if flags & ACK == 0 => frame(stream, PING, ACK, 0, &payload)?,
            HEADERS | DATA if flags & END_STREAM != 0 => answer(stream, script, id)?,
            _ => {}
        }
    }
}

fn answer(stream: &mut Stream, script: &Script, id: u32) -> std::io::Result<()> {
    match script {
        Script::Answer { status, body } => {
            frame(stream, HEADERS, END_HEADERS, id, &status_block(*status))?;
            let mut chunks = body.chunks(16_000).peekable();
            while let Some(chunk) = chunks.next() {
                let flags = if chunks.peek().is_none() { END_STREAM } else { 0 };
                frame(stream, DATA, flags, id, chunk)?;
            }
            Ok(())
        }
        Script::Reset(code) => frame(stream, RST_STREAM, 0, id, &code.to_be_bytes()),
        Script::GoAway(code) => {
            go_away(stream, *code)?;
            Err(std::io::ErrorKind::ConnectionAborted.into())
        }
        Script::Close => Err(std::io::ErrorKind::ConnectionAborted.into()),
        Script::GoAwayFirst | Script::Silent => Ok(()),
        Script::Partial(cut) => {
            frame(stream, HEADERS, END_HEADERS, id, &status_block(200))?;
            frame(stream, DATA, 0, id, br#"{"access_token":"#)?;
            std::thread::sleep(Duration::from_millis(50));
            match cut {
                Cut::Reset(code) => frame(stream, RST_STREAM, 0, id, &code.to_be_bytes()),
                Cut::GoAway(code) => {
                    go_away(stream, *code)?;
                    Err(std::io::ErrorKind::ConnectionAborted.into())
                }
                Cut::Close => Err(std::io::ErrorKind::ConnectionAborted.into()),
            }
        }
    }
}
