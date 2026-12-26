#![warn(clippy::pedantic, clippy::nursery, clippy::enum_glob_use)]
#![allow(
    clippy::too_many_lines,
    clippy::needless_question_mark,
    clippy::duration_suboptimal_units
)]

#[cfg(not(target_pointer_width = "64"))]
compile_error!("Target must be 64bit");

mod protocols;
mod streams;
mod system_overload_listener;

use std::sync::atomic::AtomicUsize;
use std::time::Duration;
use std::{env, panic};

use futures::future::{join_all, select_all};
use protocols::NodeContext;
use system_overload_listener::SystemOverloadListener;
use tokio::sync::watch;
use tokio::{select, signal, time};
use tokio_stream::StreamExt;
use tokio_util::sync::CancellationToken;
use tracing::warn;
use tracing::{error, info};

use crate::streams::Streams;

// TODO: Use IO uring somehow. Tokio's uring implementation isn't really all that performant I hear.

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();
    panic::set_hook(Box::new(|info| warn!("{info}")));

    match main_loop().await {
        Ok(()) => info!("Server shutdown"),
        Err(err) => error!("Got fatal error: {err}"),
    }
}

#[allow(
    clippy::redundant_pub_crate,
    clippy::cognitive_complexity,
    clippy::similar_names
)]
async fn main_loop() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let system_overload_listener = SystemOverloadListener::builder();

    let streams = {
        let database_url = env::var("DATABASE_URL")?;
        let api_key = env::var("API_KEY")?;

        Streams::new(&database_url, api_key).await?
    };

    let mut server_query = streams.get_server().await?;
    let (domain_tx, domain_rx) = {
        let domain = if let Some(server) = server_query
            .next()
            .await
            .expect("query streams never end")?
        {
            server.domain
        } else {
            error!("Couldn't authenticate with database. Does this server still exist?");

            return Ok(());
        };

        watch::channel(domain.into())
    };

    let node_context = NodeContext {
        cancel: CancellationToken::new(),
        streams: streams.clone(),
        node_domain: domain_rx,
    };

    let mut system_overload_listener = system_overload_listener.ready().await;

    let user_id = &*Box::leak(Box::new(AtomicUsize::new(0))); // This is just for tracing.
    let mut listeners = {
        let rtmp = protocols::Listener::new(
            protocols::rtmp::Listener::new().await?,
            node_context.clone(),
            system_overload_listener.is_overloaded(),
            user_id,
        );

        let rtsp = protocols::Listener::new(
            protocols::rtsp::Listener::new().await?,
            node_context.clone(),
            system_overload_listener.is_overloaded(),
            user_id,
        );

        let http = protocols::Listener::new(
            protocols::http::Listener::new().await?,
            node_context.clone(),
            system_overload_listener.is_overloaded(),
            user_id,
        );

        vec![
            tokio::spawn(rtmp.run()),
            tokio::spawn(rtsp.run()),
            tokio::spawn(http.run()),
        ]
    };

    info!("Ready");
    loop {
        select! {
            biased;


            res = signal::ctrl_c() => {
                res?;

                break;
            }

            result = select_all(listeners.iter_mut()) => {
                error!("Protocol listener task returned prematurely with: {result:?}");

                break;
            }

            result = server_query.next() => {
                match result.expect("a query stream will never end") {
                    Ok(Some(result)) => {
                        domain_tx.send_replace(result.domain.into());
                    },
                    Ok(None) => {
                        error!("Couldn't authenticate with database. Does this server still exist?");

                        break;
                    }
                    Err(err) => {
                        error!("Failed to listen to updates from the database. Couldn't authenticate with database? Does this server still exist? Error: {err}");

                        break;
                    },
                }
            }

            () = system_overload_listener.update() => {}
        };
    }

    info!("Shutting down server");
    node_context.cancel.cancel();

    select! {
        biased;

        _ = time::timeout(Duration::from_secs(15), join_all(listeners)) => {}

        res = signal::ctrl_c() => {
            res?;

            info!("Closing immediately without graceful shutdown");
        }
    }

    Ok(())
}
