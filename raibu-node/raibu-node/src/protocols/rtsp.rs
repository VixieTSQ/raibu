mod connection;

use std::io::{self, ErrorKind};

use tokio::net::{TcpListener, TcpStream};
use tracing::{debug, info};

use super::Protocol;

pub struct Listener {
    tcp_listener: TcpListener,
}

impl Listener {
    pub async fn new() -> io::Result<Self> {
        Ok(Self {
            tcp_listener: TcpListener::bind("0.0.0.0:554").await?,
        })
    }
}

impl Protocol for Listener {
    type ListenResult = TcpStream;

    const PROTOCOL_NAME: &'static str = "RTSP";

    async fn listen(&mut self) -> Self::ListenResult {
        loop {
            match self.tcp_listener.accept().await {
                Ok((stream, _)) => break stream,
                Err(err) => info!("Failed to accept TCP stream. Moving on. Error: {err}"),
            }
        }
    }

    async fn accept(result: Self::ListenResult, node_context: super::NodeContext) {
        match connection::Connection::accept(node_context, result).await {
            Ok(()) | Err(connection::Error::ConnectionClosed) => {
                info!("User disconnected");
            }
            Err(connection::Error::Io(err)) if matches!(err.kind(), ErrorKind::ConnectionReset) => {
                info!("User disconnected");
            }
            Err(err) => debug!("RTSP error: {err}"),
        }
    }
}
