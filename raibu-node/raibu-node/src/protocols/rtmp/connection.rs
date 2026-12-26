use std::collections::HashMap;

use async_speed_limit::clock::StandardClock;
use bitrate_limiter::BitrateLimiter;
use net_stream_list::NetStreamList;
use raibu_rtmp::connection::{Receiver, RtmpError};
use raibu_rtmp::message::command::{
    CapsEx, ClientCommandMessage, FourCcCapabilities, FourCcCapabilitiesMap, InfoObject,
    ServerCommandMessage,
};
use raibu_rtmp::message::status_code::StatusCode;
use raibu_shared::codecs::four_cc;
use tokio::net::tcp::OwnedReadHalf;
use tokio::net::TcpStream;
use tokio::select;

use raibu_rtmp::message::{
    AudioPacket, ClientRtmpMessage, RtmpMessage, ServerRtmpMessage, UserControlEvent, VideoPacket,
};

use async_speed_limit::Resource;
use thiserror::Error;
use tracing::debug;

use crate::protocols::NodeContext;

mod bitrate_limiter;
mod net_stream;
mod net_stream_list;

pub struct Connection {
    sender: raibu_rtmp::connection::SendHandle,
    net_streams: NetStreamList,
    node_context: NodeContext,
}

impl Connection {
    pub async fn accept(node_context: NodeContext, connection: TcpStream) -> Result<(), Error> {
        let limiter = BitrateLimiter::new();
        let (read_half, write_half) = connection.into_split();

        let (send_handle, receiver_handle) =
            raibu_rtmp::connection::new(write_half, limiter.limit(read_half)).await?;
        let mut user = Self {
            net_streams: NetStreamList::new(
                send_handle.clone(),
                limiter.clone(),
                node_context.clone(),
            ),
            sender: send_handle,
            node_context,
        };

        let res = user.main_loop(receiver_handle).await;

        user.sender
            .send_message_and_close(ServerRtmpMessage::Command {
                command: if user.node_context.cancel.is_cancelled() {
                    ServerCommandMessage::OnStatusResponse(InfoObject {
                        status_code: StatusCode::ConnectionConnectAppShutdown,
                        status_description: "Server shutting down".into(),
                    })
                } else {
                    ServerCommandMessage::OnStatusResponse(InfoObject {
                        status_code: StatusCode::ConnectionConnectClosed,
                        status_description: "Connection closed".into(),
                    })
                },
                stream_id: 0,
            })
            .await
            .ok();

        user.node_context.cancel.cancel();
        drop(user.net_streams);

        res?;

        Ok(())
    }

    async fn main_loop(
        &mut self,
        mut receiver: Receiver<Resource<OwnedReadHalf, StandardClock>>,
    ) -> Result<(), Error> {
        loop {
            select! {
                biased;

                () = self.node_context.cancel.cancelled() => {
                    break Ok(());
                }

                message = receiver.receive_message() => {
                    let message = message?;
                    if !(matches!(message, ClientRtmpMessage::ExtendedAudio { .. })
                        | matches!(message, ClientRtmpMessage::ExtendedVideo { .. }))
                    {
                        debug!("Received message: {message:?}");
                    }

                    if let RtmpMessage::Aggregate { mut messages, .. } = message {
                        while let Some(message) = messages.pop_front() {
                            self.handle_message(message).await?;
                        }
                    } else {
                        self.handle_message(message).await?;
                    }
                }

                result = self.net_streams.on_job() => {
                    result?.handle(&mut self.sender).await?;
                }
            }
        }
    }

    async fn handle_message(&mut self, message: ClientRtmpMessage) -> Result<(), Error> {
        match message {
            RtmpMessage::Command {
                command:
                    ClientCommandMessage::Connect {
                        transaction_id,
                        four_cc_list,
                        video_four_cc_capabilities_map,
                        audio_four_cc_capabilities_map,
                        caps_ex,
                        ..
                    },
                ..
            } => {
                self.handle_connect(
                    transaction_id,
                    match (
                        four_cc_list,
                        video_four_cc_capabilities_map,
                        audio_four_cc_capabilities_map,
                    ) {
                        (_, Some(_), Some(_)) | (Some(_), _, _) => {
                            ClientCapabilities::Enhanced { caps_ex }
                        }
                        _ => ClientCapabilities::Legacy,
                    },
                )
                .await?;
            }
            RtmpMessage::Command {
                command: ClientCommandMessage::Call { transaction_id, .. },
                ..
            } => {
                self.handle_call(transaction_id).await?;
            }
            RtmpMessage::Command {
                command: ClientCommandMessage::CallResponse { .. },
                ..
            }
            | RtmpMessage::UserControl(UserControlEvent::PingResponse { .. }) => {
                // We don't ever make any calls or send any pings, so we'll just ignore these.
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            RtmpMessage::Command {
                command: ClientCommandMessage::DeleteStream { stream_id },
                ..
            } => self.net_streams.delete_stream(stream_id as u32),
            RtmpMessage::Command {
                command: ClientCommandMessage::CloseStream,
                stream_id,
            } => self.net_streams.delete_stream(stream_id),
            RtmpMessage::Command {
                command: ClientCommandMessage::CreateStream { transaction_id, .. },
                ..
            } => {
                self.sender
                    .send_message(ServerRtmpMessage::Command {
                        command: ServerCommandMessage::CreateStreamResponse {
                            result: Ok(self.net_streams.next_id().into()),
                            transaction_id,
                        },
                        stream_id: 0,
                    })
                    .await?;
            }
            RtmpMessage::UserControl(UserControlEvent::SetBufferLength {
                buffer_length,
                stream_id,
            }) => {
                self.net_streams
                    .set_buffer_length(stream_id, buffer_length)?;
            }
            RtmpMessage::UserControl(_) => (), // We, as the server, should never get these. So just ignore it if we do.
            RtmpMessage::Aggregate { .. } => return Err(Error::TooManyLevelsOfRecursion),
            RtmpMessage::Command { command, stream_id } => {
                self.net_streams.handle_command(stream_id, command).await?;
            }
            RtmpMessage::Data { data, stream_id } => {
                if let Some(data) = data {
                    self.net_streams.handle_data(stream_id, data).await?;
                }
            }
            RtmpMessage::Audio { packet, stream_id } => {
                self.net_streams
                    .on_audio(stream_id, AudioPacket::Aac(packet))
                    .await?;
            }
            RtmpMessage::Video { packet, stream_id } => {
                self.net_streams
                    .on_video(stream_id, VideoPacket::Avc(packet))
                    .await?;
            }
            RtmpMessage::ExtendedAudio { packet, stream_id } => {
                self.net_streams.on_audio(stream_id, packet).await?;
            }
            RtmpMessage::ExtendedVideo { packet, stream_id } => {
                self.net_streams.on_video(stream_id, packet).await?;
            }
        }

        Ok(())
    }

    async fn handle_connect(
        &mut self,
        transaction_id: f64,
        client_capabilities: ClientCapabilities,
    ) -> Result<(), Error> {
        self.net_streams
            .set_client_capabilities(&client_capabilities);

        self.sender
            .send_message(ServerRtmpMessage::UserControl(
                UserControlEvent::StreamBegin { stream_id: 0 },
            ))
            .await?;

        self.sender
            .send_message(ServerRtmpMessage::Command {
                command: ServerCommandMessage::ConnectResponse {
                    transaction_id,
                    four_cc_list: vec!["avc1".into(), "av01".into(), "mp4a".into(), "Opus".into()],
                    video_four_cc_capabilities_map: FourCcCapabilitiesMap {
                        glob: None,
                        four_ccs: HashMap::from([
                            (
                                four_cc(b"avc1"),
                                FourCcCapabilities {
                                    can_forward: true,
                                    ..Default::default()
                                },
                            ),
                            (
                                four_cc(b"av01"),
                                FourCcCapabilities {
                                    can_forward: true,
                                    ..Default::default()
                                },
                            ),
                        ]),
                    },
                    audio_four_cc_capabilities_map: FourCcCapabilitiesMap {
                        glob: None,
                        four_ccs: HashMap::from([
                            (
                                four_cc(b"mp4a"),
                                FourCcCapabilities {
                                    can_forward: true,
                                    ..Default::default()
                                },
                            ),
                            (
                                four_cc(b"Opus"),
                                FourCcCapabilities {
                                    can_forward: true,
                                    ..Default::default()
                                },
                            ),
                        ]),
                    },
                    caps_ex: CapsEx {
                        mod_ex: true,
                        ..Default::default()
                    },
                    info: InfoObject {
                        status_code: StatusCode::ConnectionConnectSuccess,
                        status_description: "Connection succeeded".into(),
                    },
                },
                stream_id: 0,
            })
            .await?;

        Ok(())
    }

    async fn handle_call(&mut self, transaction_id: f64) -> Result<(), Error> {
        self.sender
            .send_message(ServerRtmpMessage::Command {
                command: ServerCommandMessage::CallResponse {
                    result: Err(InfoObject {
                        status_code: StatusCode::ConnectionCallFailed,
                        status_description: "Method not found".into(),
                    }),
                    transaction_id,
                    command_info: None,
                },
                stream_id: 0,
            })
            .await?;

        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
enum ClientCapabilities {
    #[default]
    Legacy,
    Enhanced {
        caps_ex: Option<CapsEx>,
    },
}

impl ClientCapabilities {
    pub const fn is_enhanced(&self) -> bool {
        matches!(self, Self::Enhanced { .. })
    }

    // TODO: Passthrough nanosecond timestamp offsets when supported.
    pub const fn supports_timestamp_nano_offset(&self) -> bool {
        matches!(
            self,
            Self::Enhanced {
                caps_ex: Some(CapsEx {
                    mod_ex: true,
                    timestamp_nano_offset: true,
                    ..
                })
            }
        )
    }
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("Received a message with two or more levels of aggregate messages")]
    TooManyLevelsOfRecursion,
    #[error(transparent)]
    NetStream(#[from] net_stream::Error),
    #[error(transparent)]
    Rtmp(#[from] RtmpError),
}
