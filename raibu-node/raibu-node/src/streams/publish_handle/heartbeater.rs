use std::{sync::Arc, time::Duration};

use futures::StreamExt;
use tokio::{
    task::JoinHandle,
    time::{interval, Interval, MissedTickBehavior},
};
use tracing::warn;

use crate::streams::{
    db::{
        get_stream, heartbeat_stream, set_stream_ready, start_stream, stop_stream, ActiveStreamId,
    },
    viewer_count::{ViewerCount, ViewerCountOwner},
    DatabaseError, PublishError, QueryWrapper, Streams,
};

#[derive(Debug)]
pub struct Heartbeater {
    implementation: HeartbeaterImplementation,
    heartbeat_interval: Interval,
    capabilities: Capabilities,
    viewer_count: ViewerCountOwner,
    streams: Streams,
}

#[derive(Debug)]
enum HeartbeaterImplementation {
    Database {
        stream_id: ActiveStreamId,
        stream_query: QueryWrapper<get_stream::Args<'static>>,
        last_heartbeat: Option<JoinHandle<()>>,
    },
    Noop,
}

impl Heartbeater {
    const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(30);

    #[allow(clippy::new_ret_no_self)]
    pub async fn new(
        streams: Streams,
        private_stream_key: String,
    ) -> Result<Result<NewHeartbeaterResult, PublishError>, DatabaseError> {
        let (implementation, capabilities, public_stream_key) =
            if cfg!(debug_assertions) && private_stream_key == "testing" {
                (
                    HeartbeaterImplementation::Noop,
                    Capabilities {
                        max_bitrate_kbps: 8000,
                        max_concurrent_viewers: 80,
                    },
                    "testing".into(),
                )
            } else {
                let mut db = streams.db.clone();

                let publish_result = db
                    .mutation(start_stream::Args {
                        api_key: streams.api_key,
                        private_stream_key,
                    })
                    .await?;
                let (public_stream_key, active_stream_id, capabilities) = match publish_result {
                    start_stream::Result::Error { error } => return Ok(Err(error)),
                    start_stream::Result::Success {
                        public_stream_key,
                        active_stream_id,
                        capabilities,
                    } => (public_stream_key, active_stream_id, capabilities),
                };

                let get_stream_query = db
                    .query(get_stream::Args {
                        api_key: streams.api_key,
                        active_stream_id: active_stream_id.clone(),
                    })
                    .await?;

                (
                    HeartbeaterImplementation::Database {
                        stream_id: active_stream_id,
                        stream_query: get_stream_query,
                        last_heartbeat: None,
                    },
                    Capabilities::from(capabilities),
                    public_stream_key,
                )
            };

        let viewer_count = ViewerCountOwner::new(capabilities.max_concurrent_viewers);

        let heartbeat_interval = {
            let mut heartbeat_interval = interval(Self::HEARTBEAT_INTERVAL);

            heartbeat_interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
            heartbeat_interval.reset();

            heartbeat_interval
        };

        Ok(Ok(NewHeartbeaterResult {
            heartbeater: Self {
                implementation,
                heartbeat_interval,
                capabilities,
                viewer_count,
                streams,
            },
            public_stream_key,
        }))
    }

    pub const fn get_capabilities(&self) -> &Capabilities {
        &self.capabilities
    }

    pub async fn on_update(&mut self) -> Result<StreamEvent, DatabaseError> {
        Ok(loop {
            match &mut self.implementation {
                HeartbeaterImplementation::Database {
                    stream_id,
                    stream_query,
                    ..
                } => tokio::select! {
                    biased;

                    stream = stream_query.next() => {
                        let Some(stream) = stream else {
                            panic!("Convex query returned a None. This shouldn't happen unless the convex worker thread was somehow dropped?");
                        };

                        match stream? {
                            None => break StreamEvent::Stopped,
                            Some(stream) if stream.current_stream.as_ref() != Some(&*stream_id) => break StreamEvent::Stopped,
                            Some(stream) => {
                                let capabilities = Capabilities::from(stream.capabilities);
                                if capabilities != self.capabilities {
                                    self.capabilities = capabilities.clone();

                                    self.viewer_count.set_max_viewers(capabilities.max_concurrent_viewers);

                                    break StreamEvent::CapabilitiesUpdate(capabilities);
                                }
                            }
                        }
                    }

                    _ = self.heartbeat_interval.tick() => {
                        self.heartbeat().await;
                    }
                },
                HeartbeaterImplementation::Noop => {
                    self.heartbeat_interval.tick().await;

                    self.heartbeat().await;
                }
            }
        })
    }

    async fn heartbeat(&mut self) {
        match &mut self.implementation {
            HeartbeaterImplementation::Database {
                stream_id,
                last_heartbeat,
                ..
            } => {
                if let Some(last_heartbeat) = last_heartbeat {
                    // If we didn't finish the heartbeat within one `Self::HEARTBEAT_INTERVAL`,
                    // something is wrong. This might get cancelled, but I'm alright with
                    // even just crashing this point.

                    last_heartbeat.await.expect("panicked while heartbeating");
                }

                let stream_id = stream_id.clone();
                let mut streams = self.streams.clone();

                *last_heartbeat = Some(tokio::spawn(async move {
                    let result = streams
                        .db
                        .mutation(heartbeat_stream::Args {
                            api_key: streams.api_key,
                            active_stream_id: &stream_id,
                        })
                        .await;

                    // We also have the query, so this should be okay to ignore.
                    let result = match result {
                        Ok(result) => result,
                        Err(error) => {
                            warn!("Got error while heartbeating: {error}");

                            return;
                        }
                    };

                    if let heartbeat_stream::Result::Error { error } = result {
                        warn!("Got error while heartbeating: {error}");
                    }
                }));
            }
            HeartbeaterImplementation::Noop => {}
        }
    }

    pub fn set_ready(&self) {
        match &self.implementation {
            HeartbeaterImplementation::Database { stream_id, .. } => {
                let stream_id = stream_id.clone();
                let mut streams = self.streams.clone();

                tokio::spawn(async move {
                    let result = streams
                        .db
                        .mutation(set_stream_ready::Args {
                            api_key: streams.api_key,
                            active_stream_id: &stream_id,
                        })
                        .await;

                    let result = match result {
                        Ok(result) => result,
                        Err(error) => {
                            warn!(
                                "Got mutation error `{error}` while attempting to set stream ready"
                            );

                            return;
                        }
                    };

                    if let set_stream_ready::Result::Error { error } = result {
                        warn!("Got mutation error `{error}` while attempting to set stream ready");
                    }
                });
            }
            HeartbeaterImplementation::Noop => {}
        }
    }

    pub fn get_viewer_count_handle(&self) -> ViewerCount {
        self.viewer_count.get_handle()
    }
}

impl Drop for Heartbeater {
    fn drop(&mut self) {
        match &self.implementation {
            HeartbeaterImplementation::Database { stream_id, .. } => {
                let stream_id = stream_id.clone();
                let mut streams = self.streams.clone();

                tokio::spawn(async move {
                    let result = streams
                        .db
                        .mutation(stop_stream::Args {
                            api_key: streams.api_key,
                            active_stream_id: &stream_id,
                        })
                        .await;

                    // If there's an error here, the stream will
                    // get deallocated eventually anyways because
                    // we aren't heartbeating anymore.
                    let result = match result {
                        Ok(result) => result,
                        Err(error) => {
                            warn!("Got mutation error `{error}` while attempting to gracefully end stream");

                            return;
                        }
                    };

                    if let stop_stream::Result::Error { error } = result {
                        warn!("Got mutation error `{error}` while attempting to gracefully end stream");
                    }
                });
            }
            HeartbeaterImplementation::Noop => {}
        }
    }
}
pub struct NewHeartbeaterResult {
    pub heartbeater: Heartbeater,
    pub public_stream_key: Arc<str>,
}

#[derive(Debug)]
pub enum StreamEvent {
    Stopped,
    CapabilitiesUpdate(Capabilities),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capabilities {
    pub max_bitrate_kbps: u32,
    pub max_concurrent_viewers: u32,
}

impl Capabilities {
    /// Returns the bitrate in bytes per second.
    pub const fn get_bitrate_bytes(&self) -> u32 {
        (self.max_bitrate_kbps * 1000) / 8
    }
}

impl From<get_stream::Capabilities> for Capabilities {
    fn from(value: get_stream::Capabilities) -> Self {
        Self {
            max_bitrate_kbps: match value.max_bitrate {
                get_stream::Bitrate::Kbps3000 => 3000,
                get_stream::Bitrate::Kbps6000 => 6000,
                get_stream::Bitrate::Kbps8000 => 8000,
            },
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            max_concurrent_viewers: value.max_concurrent_viewers.round() as u32,
        }
    }
}
