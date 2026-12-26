use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};

use tokio::sync::watch;
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use tracing::{info, info_span, Instrument};

use crate::streams::Streams;

pub mod http;
pub mod rtmp;
pub mod rtsp;

pub trait Protocol {
    type ListenResult: Send;

    const PROTOCOL_NAME: &'static str;

    /// Must be cancel-safe.
    #[must_use]
    async fn listen(&mut self) -> Self::ListenResult;

    fn accept(
        result: Self::ListenResult,
        node_context: NodeContext,
    ) -> impl std::future::Future<Output = ()> + Send;
}

#[derive(Debug)]
pub struct NodeContext {
    pub cancel: CancellationToken,
    pub streams: Streams,
    pub node_domain: watch::Receiver<Arc<str>>,
}

impl Clone for NodeContext {
    fn clone(&self) -> Self {
        Self {
            cancel: self.cancel.child_token(),
            streams: self.streams.clone(),
            node_domain: self.node_domain.clone(),
        }
    }
}

pub struct Listener<Protocol> {
    current_user_id: &'static AtomicUsize,
    is_node_overloaded: watch::Receiver<bool>,
    node_context: NodeContext,
    protocol: Protocol,
}

impl<P: Protocol + Send + 'static> Listener<P> {
    pub const fn new(
        protocol: P,
        node_context: NodeContext,
        is_node_overloaded: watch::Receiver<bool>,
        current_user_id: &'static AtomicUsize,
    ) -> Self {
        Self {
            current_user_id,
            is_node_overloaded,
            node_context,
            protocol,
        }
    }

    pub async fn run(mut self) {
        let tasks = TaskTracker::new();

        loop {
            let is_disabled = *self.is_node_overloaded.borrow_and_update();

            tokio::select! {
                biased;

                () = self.node_context.cancel.cancelled() => {
                    break;
                }

                result = self.is_node_overloaded.changed() => {
                    if result.is_err() {
                        break;
                    }
                }

                result = self.protocol.listen(), if !is_disabled => {
                    let accept_span = info_span!(
                        "Connection",
                        protocol = P::PROTOCOL_NAME,
                        id = self.current_user_id.fetch_add(1, Ordering::Relaxed)
                    );

                    let ctx = self.node_context.clone();

                    tasks.spawn(async move {
                        info!("Accepting connection");

                        P::accept(result, ctx).await;
                    }.instrument(accept_span));
                }
            }
        }

        tasks.close();
        self.node_context.cancel.cancel();

        tasks.wait().await;
    }
}
