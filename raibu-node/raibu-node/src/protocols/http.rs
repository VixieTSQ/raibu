use std::io;

use hyper::service::service_fn;
use hyper_util::{
    rt::{TokioExecutor, TokioIo, TokioTimer},
    server::conn::auto,
};
use service::segmented_service;
use tokio::net::{TcpListener, TcpStream};
use tracing::{debug, info};

use super::Protocol;

mod service;

// TODO: Use TLS.

// TODO: Getting stuttering using OPUS on HLS.

pub struct Listener {
    tcp_listener: TcpListener,
}

impl Listener {
    pub async fn new() -> io::Result<Self> {
        Ok(Self {
            tcp_listener: TcpListener::bind("0.0.0.0:80").await?,
        })
    }
}

impl Protocol for Listener {
    type ListenResult = TcpStream;

    const PROTOCOL_NAME: &'static str = "HTTP";

    async fn listen(&mut self) -> Self::ListenResult {
        loop {
            match self.tcp_listener.accept().await {
                Ok((stream, _)) => break stream,
                Err(err) => info!("Failed to accept TCP stream. Moving on. Error: {err}"),
            }
        }
    }

    async fn accept(tcp_stream: Self::ListenResult, node_context: super::NodeContext) {
        let mut builder = auto::Builder::new(TokioExecutor::new());

        builder.http1().timer(TokioTimer::new());
        builder.http2().timer(TokioTimer::new());

        let connection = builder.serve_connection(
            TokioIo::new(tcp_stream),
            service_fn(|request| segmented_service(request, node_context.clone())),
        );
        tokio::pin!(connection);

        let mut is_cancelled = false;
        loop {
            tokio::select! {
                biased;

                () = node_context.cancel.cancelled(), if !is_cancelled => {
                    connection.as_mut().graceful_shutdown();

                    is_cancelled = true;
                }

                result = &mut connection => {
                    if let Err(err) = result {
                        debug!("HLS error: {err}");
                    }

                    break;
                }
            }
        }

        info!("User disconnected");
    }
}
