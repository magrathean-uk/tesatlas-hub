// SPDX-License-Identifier: AGPL-3.0-only

//! Shared listener policy and its in-memory boundary tests.

use std::{
    collections::HashMap,
    future::Future,
    io,
    net::{IpAddr, SocketAddr},
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
    task::{Context, Poll},
    time::Duration,
};

use axum_server::accept::Accept;
use hyper_util::rt::TokioTimer;
use tokio::{
    io::{AsyncRead, AsyncWrite, ReadBuf},
    net::TcpStream,
    sync::{OwnedSemaphorePermit, Semaphore},
    time::Sleep,
};

const MAX_CONNECTIONS: usize = 128;
/// The most connections one address may hold, so no single device can keep the
/// others off the listener. It leaves room for a household whose devices all
/// arrive through one translated address.
const MAX_CONNECTIONS_PER_ADDRESS: usize = 32;
const READ_DEADLINE: Duration = Duration::from_secs(30);
const HTTP2_PREFACE: &[u8] = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n";

pub(super) fn configure_http_server<A>(
    mut server: axum_server::Server<SocketAddr, A>,
) -> axum_server::Server<SocketAddr, ConnectionAcceptor<A>> {
    server
        .http_builder()
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(READ_DEADLINE);
    server
        .http_builder()
        .http2()
        .timer(TokioTimer::new())
        .keep_alive_interval(READ_DEADLINE)
        .keep_alive_timeout(Duration::from_secs(10));
    server.map(|inner| ConnectionAcceptor {
        inner,
        slots: Arc::new(Semaphore::new(MAX_CONNECTIONS)),
        addresses: AddressSlots::default(),
    })
}

#[derive(Clone)]
pub(super) struct ConnectionAcceptor<A> {
    inner: A,
    slots: Arc<Semaphore>,
    addresses: AddressSlots,
}

/// The remote address a connection is counted under.
pub(super) trait RemoteAddress {
    fn remote_address(&self) -> Option<IpAddr>;
}

impl RemoteAddress for TcpStream {
    fn remote_address(&self) -> Option<IpAddr> {
        self.peer_addr().ok().map(|address| address.ip())
    }
}

#[cfg(test)]
impl RemoteAddress for tokio::io::DuplexStream {
    fn remote_address(&self) -> Option<IpAddr> {
        None
    }
}

/// The connections each remote address holds now.
#[derive(Clone, Default)]
struct AddressSlots {
    held: Arc<Mutex<HashMap<IpAddr, usize>>>,
}

impl AddressSlots {
    /// A slot for one more connection of `address`, or `None` when it already
    /// holds the most it may. This computer is not counted: its own clients and
    /// a proxy in front of the Hub share its address.
    fn acquire(&self, address: Option<IpAddr>) -> Option<AddressSlot> {
        let address = address
            .map(|address| address.to_canonical())
            .filter(|address| !address.is_loopback());
        if let Some(address) = address {
            let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
            let count = held.entry(address).or_default();
            if *count >= MAX_CONNECTIONS_PER_ADDRESS {
                return None;
            }
            *count += 1;
        }
        Some(AddressSlot {
            address,
            slots: self.clone(),
        })
    }
}

struct AddressSlot {
    address: Option<IpAddr>,
    slots: AddressSlots,
}

impl Drop for AddressSlot {
    fn drop(&mut self) {
        let Some(address) = self.address else {
            return;
        };
        let mut held = self.slots.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = held.get_mut(&address) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                held.remove(&address);
            }
        }
    }
}

impl<I, S, A> Accept<I, S> for ConnectionAcceptor<A>
where
    I: RemoteAddress,
    A: Accept<I, S>,
    A::Future: Send + 'static,
    A::Stream: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    A::Service: Send + 'static,
{
    type Stream = ConnectionIo<A::Stream>;
    type Service = A::Service;
    type Future = Pin<Box<dyn Future<Output = io::Result<(Self::Stream, Self::Service)>> + Send>>;

    fn accept(&self, stream: I, service: S) -> Self::Future {
        let (Some(address), Ok(permit)) = (
            self.addresses.acquire(stream.remote_address()),
            self.slots.clone().try_acquire_owned(),
        ) else {
            return Box::pin(async {
                Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "listener is at capacity",
                ))
            });
        };
        // Admission also covers the inner acceptor's bounded TLS handshake.
        let accepted = self.inner.accept(stream, service);
        Box::pin(async move {
            let (inner, service) = accepted.await?;
            Ok((
                ConnectionIo {
                    inner,
                    _permit: permit,
                    _address: address,
                    initial_deadline: Box::pin(tokio::time::sleep(READ_DEADLINE)),
                    write_deadline: None,
                    matched_preface_bytes: 0,
                    detected: false,
                },
                service,
            ))
        })
    }
}

pub(super) struct ConnectionIo<I> {
    inner: I,
    _permit: OwnedSemaphorePermit,
    _address: AddressSlot,
    initial_deadline: Pin<Box<Sleep>>,
    write_deadline: Option<Pin<Box<Sleep>>>,
    matched_preface_bytes: usize,
    detected: bool,
}

impl<I: AsyncRead + Unpin> AsyncRead for ConnectionIo<I> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        // The HTTP builder's timer starts after protocol detection. Bound the
        // preceding read as well, without consuming or changing any bytes.
        if !this.detected && this.initial_deadline.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "listener read deadline",
            )));
        }
        let before = buffer.filled().len();
        let result = Pin::new(&mut this.inner).poll_read(cx, buffer);
        if matches!(result, Poll::Ready(Ok(()))) && !this.detected {
            let bytes = &buffer.filled()[before..];
            let length = bytes
                .len()
                .min(HTTP2_PREFACE.len() - this.matched_preface_bytes);
            let end = this.matched_preface_bytes + length;
            this.detected = bytes[..length] != HTTP2_PREFACE[this.matched_preface_bytes..end]
                || end == HTTP2_PREFACE.len();
            this.matched_preface_bytes = end;
        }
        result
    }
}

impl<I> ConnectionIo<I> {
    // Hyper may hold a frame without polling its body again. Bound the
    // blocked write itself, across both write methods and spurious wakes.
    fn write_progress(
        &mut self,
        cx: &mut Context<'_>,
        result: Poll<io::Result<usize>>,
    ) -> Poll<io::Result<usize>> {
        match result {
            Poll::Pending => {
                let deadline = self.write_deadline.get_or_insert_with(|| {
                    Box::pin(tokio::time::sleep(super::PACK_STREAM_IDLE_TIMEOUT))
                });
                if deadline.as_mut().poll(cx).is_ready() {
                    return Poll::Ready(Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "listener write stalled",
                    )));
                }
            }
            Poll::Ready(Ok(n)) if n > 0 => self.write_deadline = None,
            _ => {}
        }
        result
    }
}

impl<I: AsyncWrite + Unpin> AsyncWrite for ConnectionIo<I> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let result = Pin::new(&mut this.inner).poll_write(cx, bytes);
        this.write_progress(cx, result)
    }
    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let result = Pin::new(&mut this.inner).poll_write_vectored(cx, bytes);
        this.write_progress(cx, result)
    }
    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }
    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }
    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum_server::accept::Accept;
    use hyper_util::{rt::TokioIo, service::TowerToHyperService};
    use std::{convert::Infallible, time::Duration};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test(start_paused = true)]
    async fn http_connection_policy_is_bounded() {
        // The builder reports an unfinished exchange as an error. It ends a
        // connection that never sent a byte without one, at the same deadline.
        for (input, unfinished) in [
            (b"GET /healthz HTTP/1.1\r\nHost: fixture\r\n".as_slice(), true),
            (b"PRI * ".as_slice(), true),
            (b"".as_slice(), false),
            (b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".as_slice(), true),
        ] {
            // bind constructs a builder; serve is never called and no socket is opened.
            let mut server =
                configure_http_server(axum_server::bind(SocketAddr::from(([127, 0, 0, 1], 1))));
            let (mut peer, io) = tokio::io::duplex(4096);
            peer.write_all(input).await.expect("fixture input");
            let service = tower::service_fn(|_| async {
                Ok::<_, Infallible>(axum::response::Response::new(Body::empty()))
            });
            let (io, service) = server
                .get_ref()
                .accept(io, service)
                .await
                .expect("admission");
            let connection = server.http_builder().serve_connection_with_upgrades(
                TokioIo::new(io),
                TowerToHyperService::new(service),
            );
            let started = tokio::time::Instant::now();
            let result = tokio::time::timeout(Duration::from_secs(61), connection).await;
            assert!(
                result.is_ok(),
                "connection outlives the resource-policy deadline"
            );
            assert!(
                started.elapsed() >= READ_DEADLINE,
                "connection ended before the resource-policy deadline"
            );
            assert_eq!(
                result.unwrap().is_err(),
                unfinished,
                "an unfinished exchange must not succeed: {input:?}"
            );
            drop(peer);
        }
    }

    #[tokio::test]
    async fn http_connection_policy_releases_capacity() {
        let server =
            configure_http_server(axum_server::bind(SocketAddr::from(([127, 0, 0, 1], 1))));
        let mut held = Vec::new();
        for _ in 0..128 {
            let (peer, io) = tokio::io::duplex(64);
            let (io, ()) = server
                .get_ref()
                .accept(io, ())
                .await
                .expect("available admission");
            held.push((peer, io));
        }
        let (_peer, io) = tokio::io::duplex(64);
        assert!(
            server.get_ref().accept(io, ()).await.is_err(),
            "admission must have a finite bound"
        );
        drop(held.pop());
        let (_peer, io) = tokio::io::duplex(64);
        assert!(
            server.get_ref().accept(io, ()).await.is_ok(),
            "closed connection releases admission"
        );
    }

    #[test]
    fn one_address_cannot_hold_every_connection() {
        let slots = AddressSlots::default();
        let noisy = Some(IpAddr::from([192, 0, 2, 1]));
        let mut held: Vec<_> = (0..MAX_CONNECTIONS_PER_ADDRESS)
            .map(|_| slots.acquire(noisy).expect("below the bound"))
            .collect();
        assert!(slots.acquire(noisy).is_none(), "the address has its share");
        // The same address in its IPv6 form is the same device.
        let mapped = std::net::Ipv4Addr::new(192, 0, 2, 1).to_ipv6_mapped();
        assert!(slots.acquire(Some(mapped.into())).is_none());
        assert!(slots.acquire(Some(IpAddr::from([192, 0, 2, 2]))).is_some());
        held.pop();
        assert!(slots.acquire(noisy).is_some(), "a closed connection frees its slot");
        held.clear();
        assert!(slots.held.lock().unwrap().is_empty(), "idle addresses are forgotten");
        // Local clients and a local proxy are bounded by the total alone.
        let local: Vec<_> = (0..MAX_CONNECTIONS)
            .map(|_| slots.acquire(Some(IpAddr::from([127, 0, 0, 1]))))
            .collect();
        assert!(local.iter().all(Option::is_some));
    }

    #[tokio::test]
    async fn http_connection_policy_preserves_http1() {
        let mut server =
            configure_http_server(axum_server::bind(SocketAddr::from(([127, 0, 0, 1], 1))));
        let (mut peer, io) = tokio::io::duplex(4096);
        let service = tower::service_fn(|_| async {
            Ok::<_, Infallible>(axum::response::Response::new(Body::from("fixture-ok")))
        });
        let (io, service) = server
            .get_ref()
            .accept(io, service)
            .await
            .expect("admission");
        let connection = server
            .http_builder()
            .serve_connection_with_upgrades(TokioIo::new(io), TowerToHyperService::new(service));
        let client = async {
            peer.write_all(b"GET /fixture HTTP/1.1\r\nHost: fixture\r\nConnection: close\r\n\r\n")
                .await
                .expect("request");
            let mut response = String::new();
            peer.read_to_string(&mut response).await.expect("response");
            assert!(response.starts_with("HTTP/1.1 200 OK\r\n"));
            assert!(response.ends_with("fixture-ok"));
        };
        let (served, ()) = tokio::time::timeout(Duration::from_secs(2), async {
            tokio::join!(connection, client)
        })
        .await
        .expect("complete exchange");
        served.expect("server exchange");
    }
    #[tokio::test]
    async fn http_connection_policy_preserves_http2() {
        let mut server =
            configure_http_server(axum_server::bind(SocketAddr::from(([127, 0, 0, 1], 1))));
        let (mut peer, io) = tokio::io::duplex(4096);
        let service = tower::service_fn(|_| async {
            Ok::<_, Infallible>(axum::response::Response::new(Body::from("fixture-ok")))
        });
        let (io, service) = server
            .get_ref()
            .accept(io, service)
            .await
            .expect("admission");
        let connection = server
            .http_builder()
            .serve_connection_with_upgrades(TokioIo::new(io), TowerToHyperService::new(service));
        let client = async move {
            // A SETTINGS frame and a complete GET / on stream 1. The header
            // block uses static HPACK entries plus a synthetic authority.
            let mut request = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".to_vec();
            request.extend_from_slice(&[0, 0, 0, 4, 0, 0, 0, 0, 0]);
            let mut block = vec![0x82, 0x86, 0x84, 0x01, 7];
            block.extend_from_slice(b"fixture");
            request.extend_from_slice(&[0, 0, block.len() as u8, 1, 5, 0, 0, 0, 1]);
            request.extend_from_slice(&block);
            peer.write_all(&request).await.expect("HTTP/2 request");
            let mut body = Vec::new();
            loop {
                let mut header = [0_u8; 9];
                peer.read_exact(&mut header)
                    .await
                    .expect("HTTP/2 frame header");
                let length = (usize::from(header[0]) << 16)
                    | (usize::from(header[1]) << 8)
                    | usize::from(header[2]);
                let stream_id = u32::from_be_bytes(header[5..9].try_into().unwrap()) & 0x7fff_ffff;
                let mut payload = vec![0; length];
                peer.read_exact(&mut payload)
                    .await
                    .expect("HTTP/2 frame payload");
                assert!(
                    header[3] != 3 || stream_id != 1,
                    "ordinary request must not be reset"
                );
                if stream_id == 1 && header[3] == 0 {
                    body.extend_from_slice(&payload);
                }
                if stream_id == 1 && matches!(header[3], 0 | 1) && header[4] & 1 != 0 {
                    break;
                }
            }
            assert_eq!(body, b"fixture-ok");
        };
        let (_served, ()) = tokio::time::timeout(Duration::from_secs(2), async {
            tokio::join!(connection, client)
        })
        .await
        .expect("complete HTTP/2 exchange");
    }
}
