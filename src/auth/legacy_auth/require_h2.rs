// SPDX-License-Identifier: AGPL-3.0-only

//! The connector layer that drops a connection on which HTTP/2 was not agreed.
//!
//! `http2_prior_knowledge` offers only `h2` in ALPN and then speaks HTTP/2
//! whatever the server answered. A server that selects no protocol at all
//! completes the handshake, and the request would follow. This layer looks at
//! the finished connection and fails it in the connection phase instead, so
//! that nothing is sent and the failure is classed as not sent (R33).

use std::{future::Future, pin::Pin, task::Context, task::Poll};

use hyper_util::client::legacy::connect::Connection;
use tower::{BoxError, Layer, Service};

#[derive(Clone, Copy)]
pub(super) struct RequireH2;

impl<S> Layer<S> for RequireH2 {
    type Service = H2Only<S>;

    fn layer(&self, inner: S) -> Self::Service {
        H2Only(inner)
    }
}

#[derive(Clone)]
pub(super) struct H2Only<S>(S);

impl<S, R> Service<R> for H2Only<S>
where
    S: Service<R, Error = BoxError>,
    S::Response: Connection,
    S::Future: Send + 'static,
{
    type Response = S::Response;
    type Error = BoxError;
    type Future = Pin<Box<dyn Future<Output = Result<S::Response, BoxError>> + Send>>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), BoxError>> {
        self.0.poll_ready(context)
    }

    fn call(&mut self, request: R) -> Self::Future {
        let connecting = self.0.call(request);
        Box::pin(async move {
            let connection = connecting.await?;
            if !connection.connected().is_negotiated_h2() {
                return Err("the sign-in host did not agree to HTTP/2".into());
            }
            Ok(connection)
        })
    }
}
