use std::{sync::Arc, time::Duration};

use crate::{
    protocols::{NodeContext, rtmp::connection::ClientCapabilities},
    streams::{
        DatabaseError, PublishError,
        publish_handle::{self, PublishHandle, StreamEvent},
        track_description::sequence::{AudioSequencePlayer, VideoSequencePlayer},
        viewer_count::ViewerCountAllocation,
    },
};
use futures::{StreamExt, future::pending};
use raibu_rtmp::{
    SendHandle, amf,
    connection::RtmpError,
    message::{
        AudioPacket, ServerRtmpMessage, UserControlEvent, VideoPacket,
        command::{ClientCommandMessage, InfoObject, ServerCommandMessage, StreamStartOffset},
        data::{AudioCodecId, Data, VideoCodecId},
        status_code::StatusCode,
    },
};
use raibu_shared::codecs::{Packet, four_cc};
use thiserror::Error;
use tokio::{
    task::JoinError,
    time::{Interval, MissedTickBehavior, interval},
};

use super::bitrate_limiter::{BitrateAllocation, BitrateLimiter};

#[derive(Debug)]
pub struct NetStream {
    id: u32,
    buffer_length: Option<u32>,
    state: State,
    send_handle: SendHandle,
    bitrate_limiter: BitrateLimiter,
    client_capabilities: ClientCapabilities,
    node_context: NodeContext,
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Created,
    Playing(Box<Playing>),
    Publishing {
        stream_handle: Box<PublishHandle>,
        bitrate_allocation: BitrateAllocation,
    },
}

#[derive(Debug)]
struct Playing {
    stream_name: Arc<str>,
    video: VideoSequencePlayer,
    audio: AudioSequencePlayer,
    viewer_count: ViewerCountAllocation,
    dry_timeout: Option<Interval>,
}

pub struct Job<'a>(JobType<'a>);

enum JobType<'a> {
    Simple(ServerRtmpMessage),
    HandleSequenceEnd(&'a mut NetStream, SequenceType),
    UnpublishUnexpectedly(u32),
}

enum SequenceType {
    Video,
    Audio,
}

impl NetStream {
    pub fn new(
        id: u32,
        node_context: NodeContext,
        send_handle: SendHandle,
        client_capabilities: ClientCapabilities,
        bitrate_limiter: BitrateLimiter,
    ) -> Self {
        Self {
            id,
            buffer_length: None,
            state: State::default(),
            send_handle,
            bitrate_limiter,
            client_capabilities,
            node_context,
        }
    }

    pub const fn id(&self) -> u32 {
        self.id
    }

    pub const fn is_idle(&self) -> bool {
        matches!(self.state, State::Created)
    }

    pub async fn get_job(&mut self) -> Result<Job<'_>, Error> {
        loop {
            match &mut self.state {
                State::Created => pending().await,
                State::Playing(playing) => {
                    let maybe_message = if let Some(timeout) = &mut playing.dry_timeout {
                        tokio::select! {
                            biased;

                            () = playing.viewer_count.on_stop() => {
                                self.state = State::Created;

                                break Ok(Job(JobType::Simple(ServerRtmpMessage::Command {
                                    command: ServerCommandMessage::OnStatusResponse(InfoObject {
                                        status_code: StatusCode::StreamPlayStop,
                                        status_description: "Stream has ended".into(),
                                    }),
                                    stream_id: self.id,
                                })));
                            }

                            _ = timeout.tick() => {
                                playing.dry_timeout = None;

                                break Ok(Job(JobType::Simple(ServerRtmpMessage::UserControl(
                                    UserControlEvent::StreamDry { stream_id: self.id },
                                ))));
                            }

                            maybe_message = Self::get_next_playback_message(&mut playing.video, &mut playing.audio, self.client_capabilities.is_enhanced(), self.id) => {
                                timeout.reset();

                                maybe_message
                            }
                        }
                    } else {
                        let maybe_message = tokio::select! {
                            biased;

                            () = playing.viewer_count.on_stop() => {
                                self.state = State::Created;

                                break Ok(Job(JobType::Simple(ServerRtmpMessage::Command {
                                    command: ServerCommandMessage::OnStatusResponse(InfoObject {
                                        status_code: StatusCode::StreamPlayStop,
                                        status_description: "Stream has ended".into(),
                                    }),
                                    stream_id: self.id,
                                })));
                            }

                            maybe_message = Self::get_next_playback_message(&mut playing.video, &mut playing.audio, self.client_capabilities.is_enhanced(), self.id) => {
                                maybe_message
                            }
                        };

                        playing.dry_timeout =
                            Some(get_dry_timeout(self.buffer_length.unwrap_or(5000)));

                        maybe_message
                    };

                    match maybe_message {
                        Ok(message) => break Ok(Job(JobType::Simple(message))),
                        Err(kind) => break Ok(Job(JobType::HandleSequenceEnd(self, kind))),
                    }
                }
                State::Publishing {
                    stream_handle,
                    bitrate_allocation,
                } => match stream_handle.on_update().await? {
                    StreamEvent::Stopped => {
                        self.state = State::Created;

                        break Ok(Job(JobType::UnpublishUnexpectedly(self.id)));
                    }
                    StreamEvent::CapabilitiesUpdate(capabilities) => {
                        bitrate_allocation.set(f64::from(capabilities.get_bitrate_bytes()));
                    }
                },
            }
        }
    }

    async fn get_next_playback_message(
        video_sequence_player: &mut VideoSequencePlayer,
        audio_sequence_player: &mut AudioSequencePlayer,
        is_enhanced: bool,
        id: u32,
    ) -> Result<ServerRtmpMessage, SequenceType> {
        let video = async {
            Some(match video_sequence_player {
                VideoSequencePlayer::Av1(player) => ServerRtmpMessage::ExtendedVideo {
                    packet: VideoPacket::Av1(Packet::Sample(player.next().await?.sample)),
                    stream_id: id,
                },
                VideoSequencePlayer::Avc(player) if is_enhanced => {
                    ServerRtmpMessage::ExtendedVideo {
                        packet: VideoPacket::Avc(Packet::Sample(player.next().await?.sample)),
                        stream_id: id,
                    }
                }
                VideoSequencePlayer::Avc(player) => ServerRtmpMessage::Video {
                    packet: Packet::Sample(player.next().await?.sample),
                    stream_id: id,
                },
            })
        };

        let audio = async {
            Some(match audio_sequence_player {
                AudioSequencePlayer::Aac(player) if is_enhanced => {
                    ServerRtmpMessage::ExtendedAudio {
                        packet: AudioPacket::Aac(Packet::Sample(player.next().await?.sample)),
                        stream_id: id,
                    }
                }
                AudioSequencePlayer::Aac(player) => ServerRtmpMessage::Audio {
                    packet: Packet::Sample(player.next().await?.sample),
                    stream_id: id,
                },
                AudioSequencePlayer::Opus(player) => ServerRtmpMessage::ExtendedAudio {
                    packet: AudioPacket::Opus(Packet::Sample(player.next().await?.sample)),
                    stream_id: id,
                },
            })
        };

        // TODO: Might starve video track? I wanna prefer audio though
        tokio::select! {
            biased;

            message = audio => {
                message.ok_or(SequenceType::Audio)
            }

            message = video => {
                message.ok_or(SequenceType::Video)
            }
        }
    }

    pub async fn on_video(&mut self, packet: VideoPacket) -> Result<(), Error> {
        if let State::Publishing { stream_handle, .. } = &mut self.state
            && let Err(err) = stream_handle.on_video(packet)
        {
            self.handle_stream_handle_write_error(err).await?;
        }

        Ok(())
    }

    pub async fn on_audio(&mut self, packet: AudioPacket) -> Result<(), Error> {
        if let State::Publishing { stream_handle, .. } = &mut self.state
            && let Err(err) = stream_handle.on_audio(packet)
        {
            self.handle_stream_handle_write_error(err).await?;
        }

        Ok(())
    }

    async fn handle_stream_handle_write_error(
        &mut self,
        err: publish_handle::Error,
    ) -> Result<(), Error> {
        match err {
            publish_handle::Error::DifferentCodec => {
                self.send_handle
                        .send_message(ServerRtmpMessage::Command {
                            command: ServerCommandMessage::OnStatusResponse(InfoObject {
                                status_code: StatusCode::StreamFailed,
                                status_description: "Stream tried to send a packet on a track already using a different codec".into(),
                            }),
                            stream_id: self.id,
                        })
                        .await?;
            }
        }

        Ok(())
    }

    pub fn set_buffer_length(&mut self, length: u32) {
        self.buffer_length = Some(length);

        if let State::Playing(playing) = &mut self.state
            && playing.dry_timeout.is_some()
        {
            playing.dry_timeout = Some(get_dry_timeout(length));
        }
    }

    pub const fn set_client_capabilities(&mut self, client_capabilities: ClientCapabilities) {
        self.client_capabilities = client_capabilities;
    }

    pub async fn handle_data(&mut self, data: Data) -> Result<(), Error> {
        let State::Publishing { stream_handle, .. } = &mut self.state else {
            self.send_handle
                .send_message(ServerRtmpMessage::Command {
                    command: ServerCommandMessage::OnStatusResponse(InfoObject {
                        status_code: StatusCode::StreamFailed,
                        status_description: "NetStream is not publishing".into(),
                    }),
                    stream_id: self.id,
                })
                .await?;

            return Ok(());
        };

        stream_handle.on_data(&data);

        Ok(())
    }

    /// `command` must not be command for `NetConnection`.
    pub async fn handle_command(&mut self, command: ClientCommandMessage) -> Result<(), Error> {
        match command {
            ClientCommandMessage::Play {
                stream_name,
                start,
                reset,
                ..
            } => self.handle_play(stream_name, &start, reset).await?,
            ClientCommandMessage::Publish { stream_name, .. } => {
                self.handle_publish(&stream_name).await?;
            }
            ClientCommandMessage::Seek { .. } => {
                self.send_handle
                    .send_message(ServerRtmpMessage::Command {
                        command: ServerCommandMessage::OnStatusResponse(InfoObject {
                            status_code: StatusCode::StreamSeekFailed,
                            status_description: "Stream is not seekable".into(),
                        }),
                        stream_id: self.id,
                    })
                    .await?;
            }
            ClientCommandMessage::Pause { .. }
            | ClientCommandMessage::ReceiveVideo(_)
            | ClientCommandMessage::ReceiveAudio(_)
            | ClientCommandMessage::Play2(_) => {
                // These are basically never used, so we'll just ignore them.
            }
            _ => panic!("NetStream got command not intended for NetStream"),
        }

        Ok(())
    }

    async fn handle_publish(&mut self, stream_name: &amf::String) -> Result<(), Error> {
        let result = self
            .node_context
            .streams
            .publish_stream((**stream_name).to_owned(), self.node_context.clone())
            .await;

        match result? {
            Ok(handle) => {
                let bitrate_bytes_per_second =
                    f64::from(handle.get_capabilities().get_bitrate_bytes());
                self.state = State::Publishing {
                    stream_handle: Box::new(handle),
                    bitrate_allocation: self.bitrate_limiter.allocate(bitrate_bytes_per_second),
                };

                self.send_handle
                    .send_message(ServerRtmpMessage::Command {
                        command: ServerCommandMessage::OnStatusResponse(InfoObject {
                            status_code: StatusCode::StreamPublishStart,
                            status_description: "Publish successful".into(),
                        }),
                        stream_id: self.id,
                    })
                    .await?;
            }
            Err(error) => {
                let status_description: String = match error {
                    PublishError::StreamNotFound => "You are not authorized to publish".into(),
                    PublishError::TooManyConcurrentStreams => {
                        "You are already publishing the max amount of streams you are allowed to"
                            .into()
                    }
                    PublishError::StreamAlreadyActive => "Stream already exists".into(),
                    PublishError::Unknown => {
                        return Err(Error::Database(DatabaseError::UnexpectedFunctionError(
                            "function returned unknown error".into(),
                        )));
                    }
                };

                let status_code = if matches!(error, PublishError::StreamAlreadyActive) {
                    StatusCode::StreamPublishBadName
                } else {
                    StatusCode::StreamFailed
                };

                self.send_handle
                    .send_message(ServerRtmpMessage::Command {
                        command: ServerCommandMessage::OnStatusResponse(InfoObject {
                            status_code,
                            status_description: status_description.into(),
                        }),
                        stream_id: self.id,
                    })
                    .await?;
            }
        }

        Ok(())
    }

    async fn handle_play(
        &mut self,
        stream_name: amf::String,
        start: &StreamStartOffset,
        reset: bool,
    ) -> Result<(), RtmpError> {
        if let StreamStartOffset::RecordedOnly { .. } = start {
            self.send_handle
                .send_message(ServerRtmpMessage::Command {
                    command: ServerCommandMessage::OnStatusResponse(InfoObject {
                        status_code: StatusCode::StreamFailed,
                        status_description: "Recorded streams are not supported".into(),
                    }),
                    stream_id: self.id,
                })
                .await?;

            return Ok(());
        }

        match &mut self.state {
            State::Created => {}
            State::Playing(_) => {
                if reset {
                    self.send_handle
                        .send_message(ServerRtmpMessage::Command {
                            command: ServerCommandMessage::OnStatusResponse(InfoObject {
                                status_code: StatusCode::StreamPlayReset,
                                status_description: "Playlist cleared".into(),
                            }),
                            stream_id: self.id,
                        })
                        .await?;
                } else {
                    self.send_handle
                        .send_message(ServerRtmpMessage::Command {
                            command: ServerCommandMessage::OnStatusResponse(InfoObject {
                                status_code: StatusCode::StreamFailed,
                                status_description: "Playlist action is not supported".into(),
                            }),
                            stream_id: self.id,
                        })
                        .await?;

                    return Ok(());
                }
            }
            State::Publishing { .. } => {
                self.send_handle
                .send_message(ServerRtmpMessage::Command {
                    command: ServerCommandMessage::OnStatusResponse(InfoObject {
                        status_code: StatusCode::StreamFailed,
                        status_description:
                            "NetStream is already publishing. Can't play and publish at the same time."
                                .into(),
                    }),
                    stream_id: self.id,
                }).await?;

                return Ok(());
            }
        }

        let streams = self.node_context.streams.clone();
        let stream = streams.get_stream(&stream_name);
        let Some(stream) = stream else {
            // NOTE: The spec says we should wait for the stream to become available, but
            // no client I've encountered will actually wait.

            drop(stream);

            self.send_handle
                .send_message(ServerRtmpMessage::Command {
                    command: ServerCommandMessage::OnStatusResponse(InfoObject {
                        status_code: StatusCode::StreamPlayStreamNotFound,
                        status_description: "Stream does not exist".into(),
                    }),
                    stream_id: self.id,
                })
                .await?;

            return Ok(());
        };

        let Some(viewer_count) = stream.viewer_count.try_get_allocation() else {
            drop(stream);

            self.send_handle
                .send_message(ServerRtmpMessage::Command {
                    command: ServerCommandMessage::OnStatusResponse(InfoObject {
                        status_code: StatusCode::StreamFailed,
                        status_description: "Stream has reached viewer count limit".into(),
                    }),
                    stream_id: self.id,
                })
                .await?;

            return Ok(());
        };

        self.state = State::Playing(Box::new(Playing {
            stream_name: stream.get_public_key().clone(),
            video: stream.video.read().play(),
            audio: stream.audio.read().play(),
            viewer_count,
            dry_timeout: Some(get_dry_timeout(self.buffer_length.unwrap_or(5000))),
        }));

        drop(stream);

        self.send_handle
            .send_message(ServerRtmpMessage::Command {
                command: ServerCommandMessage::OnStatusResponse(InfoObject {
                    status_code: StatusCode::StreamPlayStart,
                    status_description: "Stream started".into(),
                }),
                stream_id: self.id,
            })
            .await?;

        self.send_handle
            .send_message(ServerRtmpMessage::UserControl(
                UserControlEvent::StreamBegin { stream_id: self.id },
            ))
            .await?;

        self.send_configuration().await?;

        Ok(())
    }

    async fn send_configuration(&mut self) -> Result<(), RtmpError> {
        let State::Playing(playing) = &self.state else {
            return Ok(());
        };

        // TODO: stupid
        let video_codec_id = match &playing.video {
            VideoSequencePlayer::Av1(_) => VideoCodecId::Av1,
            VideoSequencePlayer::Avc(_) if self.client_capabilities.is_enhanced() => {
                VideoCodecId::Unknown(f64::from(four_cc(b"avc1")))
            }
            VideoSequencePlayer::Avc(_) => VideoCodecId::H264,
        };
        let audio_codec_id = match &playing.audio {
            AudioSequencePlayer::Aac(_) if self.client_capabilities.is_enhanced() => {
                AudioCodecId::Unknown(f64::from(four_cc(b"mp4a")))
            }
            AudioSequencePlayer::Aac(_) => AudioCodecId::Aac,
            AudioSequencePlayer::Opus(_) => AudioCodecId::Opus,
        };
        self.send_handle
            .send_message(ServerRtmpMessage::Data {
                data: Some(Data {
                    video_width: Some(f64::from(
                        playing.video.get_video_configuration().get_width_pixels(),
                    )),
                    video_height: Some(f64::from(
                        playing.video.get_video_configuration().get_height_pixels(),
                    )),
                    video_codec_id: Some(video_codec_id),
                    video_frame_rate: None,
                    video_bitrate_kbps: None,
                    audio_codec_id: Some(audio_codec_id),
                    audio_bitrate_kbps: None,
                    audio_sample_rate: None,
                    audio_channels: Some(f64::from(
                        playing
                            .audio
                            .get_audio_configuration()
                            .get_number_of_channels(),
                    )),
                    audio_is_stereo: None,
                    encoder: None,
                }),
                stream_id: self.id,
            })
            .await?;

        self.send_handle
            .send_message(match &playing.video {
                VideoSequencePlayer::Av1(sequence) => ServerRtmpMessage::ExtendedVideo {
                    packet: VideoPacket::Av1(Packet::Configuration(
                        sequence.get_configuration().clone(),
                    )),
                    stream_id: self.id,
                },
                VideoSequencePlayer::Avc(sequence) if self.client_capabilities.is_enhanced() => {
                    ServerRtmpMessage::ExtendedVideo {
                        packet: VideoPacket::Avc(Packet::Configuration(
                            sequence.get_configuration().clone(),
                        )),
                        stream_id: self.id,
                    }
                }
                VideoSequencePlayer::Avc(sequence) => ServerRtmpMessage::Video {
                    packet: Packet::Configuration(sequence.get_configuration().clone()),
                    stream_id: self.id,
                },
            })
            .await?;

        self.send_handle
            .send_message(match &playing.audio {
                AudioSequencePlayer::Opus(sequence) => ServerRtmpMessage::ExtendedAudio {
                    packet: AudioPacket::Opus(Packet::Configuration(
                        sequence.get_configuration().clone(),
                    )),
                    stream_id: self.id,
                },
                AudioSequencePlayer::Aac(sequence) if self.client_capabilities.is_enhanced() => {
                    ServerRtmpMessage::ExtendedAudio {
                        packet: AudioPacket::Aac(Packet::Configuration(
                            sequence.get_configuration().clone(),
                        )),
                        stream_id: self.id,
                    }
                }
                AudioSequencePlayer::Aac(sequence) => ServerRtmpMessage::Audio {
                    packet: Packet::Configuration(sequence.get_configuration().clone()),
                    stream_id: self.id,
                },
            })
            .await?;

        Ok(())
    }

    async fn handle_sequence_end(&mut self, sequence_type: SequenceType) -> Result<(), RtmpError> {
        let State::Playing(playing) = &mut self.state else {
            return Ok(());
        };

        let streams = self.node_context.streams.clone();
        let stream = streams.get_stream(&playing.stream_name);
        let Some(stream) = stream else {
            // NOTE: The spec says we should wait for the stream to become available, but
            // no client I've encountered will actually wait.

            drop(stream);

            self.send_handle
                .send_message(ServerRtmpMessage::Command {
                    command: ServerCommandMessage::OnStatusResponse(InfoObject {
                        status_code: StatusCode::StreamPlayStop,
                        status_description: "Stream has ended".into(),
                    }),
                    stream_id: self.id,
                })
                .await?;
            self.send_handle
                .send_message(ServerRtmpMessage::UserControl(
                    UserControlEvent::StreamEof { stream_id: self.id },
                ))
                .await?;

            self.state = State::Created;

            return Ok(());
        };

        match sequence_type {
            SequenceType::Video => playing.video = stream.video.read().play(),
            SequenceType::Audio => playing.audio = stream.audio.read().play(),
        }

        drop(stream);

        self.send_configuration().await?;

        Ok(())
    }
}

impl Drop for NetStream {
    fn drop(&mut self) {
        match &self.state {
            State::Publishing { .. } => {
                self.send_handle
                    .try_send_message(&ServerRtmpMessage::Command {
                        command: ServerCommandMessage::OnStatusResponse(InfoObject {
                            status_code: StatusCode::StreamUnpublishSuccess,
                            status_description: "Stopping publish".into(),
                        }),
                        stream_id: self.id,
                    })
                    .ok();
            }
            State::Created => {}
            State::Playing { .. } => {
                self.send_handle
                    .try_send_message(&ServerRtmpMessage::Command {
                        command: ServerCommandMessage::OnStatusResponse(InfoObject {
                            status_code: StatusCode::StreamPlayStop,
                            status_description: "Stopping playback".into(),
                        }),
                        stream_id: self.id,
                    })
                    .ok();

                self.send_handle
                    .try_send_message(&ServerRtmpMessage::UserControl(
                        UserControlEvent::StreamEof { stream_id: self.id },
                    ))
                    .ok();
            }
        }
    }
}

impl Job<'_> {
    pub async fn handle(self, send_handle: &mut SendHandle) -> Result<(), Error> {
        match self.0 {
            JobType::Simple(message) => send_handle.send_message(message).await?,
            JobType::HandleSequenceEnd(net_stream, sequence_type) => {
                net_stream.handle_sequence_end(sequence_type).await?;
            }
            JobType::UnpublishUnexpectedly(stream_id) => {
                send_handle
                    .send_message(ServerRtmpMessage::Command {
                        command: ServerCommandMessage::OnStatusResponse(InfoObject {
                            status_code: StatusCode::StreamFailed,
                            status_description: "Stream was unexpectedly unpublished".into(),
                        }),
                        stream_id,
                    })
                    .await?;
                send_handle
                    .send_message(ServerRtmpMessage::Command {
                        command: ServerCommandMessage::OnStatusResponse(InfoObject {
                            status_code: StatusCode::StreamUnpublishSuccess,
                            status_description: "Stream was unexpectedly unpublished".into(),
                        }),
                        stream_id,
                    })
                    .await?;
            }
        }

        Ok(())
    }
}

fn get_dry_timeout(buffer_length_milliseconds: u32) -> Interval {
    let mut dry_timeout = interval(Duration::from_millis(buffer_length_milliseconds.into()));

    dry_timeout.set_missed_tick_behavior(MissedTickBehavior::Delay);
    dry_timeout.reset();

    dry_timeout
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("Client attempted to create more than allowed number of net streams")]
    TooManyNetStreams,
    #[error(transparent)]
    TaskPanic(#[from] JoinError),
    #[error(transparent)]
    Database(#[from] DatabaseError),
    #[error(transparent)]
    Rtmp(#[from] RtmpError),
}
