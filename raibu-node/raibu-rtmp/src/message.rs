#![allow(clippy::module_name_repetitions)]

use std::{collections::VecDeque, fmt::Debug};

use audio::deserialize_audio;
use bytes::{Buf, BufMut, Bytes, BytesMut};
use raibu_shared::{
    codecs::{self, Packet},
    time::Timestamp,
};
use thiserror::Error;
use video::deserialize_video;

use crate::{
    message::{
        audio::{serialize_audio, serialize_legacy_audio},
        command::ClientCommandMessage,
        video::{serialize_legacy_video, serialize_video},
    },
    MessageTypeId,
};

use self::{
    command::{RtmpCommandMessageError, ServerCommandMessage},
    data::Data,
};

pub use audio::AudioPacket;
pub use video::VideoPacket;

mod audio;
pub mod command;
pub mod data;
pub mod protocol_control_message;
pub mod status_code;
mod video;

///  0                   1                   2                   3
///  0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
///  +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
///  | Message Type  |                Payload length                 |
///  |    (1 byte)   |                   (3 bytes)                   |
///  +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
///  |                           Timestamp                           |
///  |                           (4 bytes)                           |
///  +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
///  |                 Stream ID                     |
///  |                 (3 bytes)                     |
///  +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
///
/// Message Type: One byte field to represent the message type. A range of type IDs (1-6) are reserved for protocol control messages.
/// Length: Three-byte field that represents the size of the payload in bytes.
/// Timestamp: Four-byte field that contains a timestamp of the message.
/// Message Stream Id: Three-byte field that identifies the stream of the message.
#[derive(Debug)]
pub(crate) struct RtmpMessageHeader {
    pub message_type: MessageTypeId,
    pub message_length: usize,
}

/// Represents a message that you can send to the client, or receive from the client.
#[derive(Clone, Debug)]
pub enum RtmpMessage<Command> {
    /// Command messages carry the AMF-encoded commands between the client and the server.
    Command {
        command: Command,
        stream_id: u32,
    },

    /// The client or the server sends this message to send Metadata or any user data to the peer.
    Data {
        data: Option<Data>,
        stream_id: u32,
    },

    /// The client or the server sends this message to send audio data to the peer.
    Audio {
        packet: Packet<codecs::aac::Configuration>,
        stream_id: u32,
    },
    ExtendedAudio {
        packet: AudioPacket,
        stream_id: u32,
    },

    /// The client or the server sends this message to send video data to the peer.
    Video {
        packet: Packet<codecs::avc::Configuration>,
        stream_id: u32,
    },
    ExtendedVideo {
        packet: VideoPacket,
        stream_id: u32,
    },

    /// An aggregate message is a single message that contains a series of RTMP sub-messages.
    /// From a deserialized aggregate message, it is guaranteed that `messages` does not
    /// contain another aggregate message.
    Aggregate {
        messages: VecDeque<Self>,
        stream_id: u32,
    },

    /// The client or the server sends this message to notify the peer about the user control events.
    UserControl(UserControlEvent),
}

pub type ClientRtmpMessage = RtmpMessage<ClientCommandMessage>;
pub type ServerRtmpMessage = RtmpMessage<ServerCommandMessage>;

/// The client or the server sends this message to notify the peer about the user control events.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UserControlEvent {
    /// The server sends this event to notify the client that a stream
    /// has become functional and can be used for communication.
    StreamBegin { stream_id: u32 },

    /// The server sends this event to notify the client that the playback of data
    /// is over as requested on this stream. No more data is sent without issuing additional commands.
    StreamEof { stream_id: u32 },

    /// The server sends this event to notify the client that there is no more data on the stream.
    StreamDry { stream_id: u32 },

    /// The client sends this event to inform the server of the buffer size (in milliseconds)
    /// that is used to buffer any data coming over a stream.
    SetBufferLength { stream_id: u32, buffer_length: u32 },

    /// The server sends this event to notify the client that the stream is a recorded stream.
    StreamLsRecorded { stream_id: u32 },

    /// The server sends this event to test whether the client is reachable.
    /// The client responds with [`UserControlEvent::PingResponse`] on receiving
    /// [`UserControlEvent::PingRequest`].
    PingRequest { timestamp: u32 },

    /// The client sends this event to the server in response to the ping request.
    PingResponse { timestamp: u32 },
}

impl<T> RtmpMessage<T> {
    pub(crate) const fn get_message_type_id(&self) -> MessageTypeId {
        match self {
            Self::Command { .. } => MessageTypeId::Command(crate::Amf::Amf0),
            Self::Data { .. } => MessageTypeId::Data(crate::Amf::Amf0),
            Self::Audio { .. } | Self::ExtendedAudio { .. } => MessageTypeId::Audio,
            Self::Video { .. } | Self::ExtendedVideo { .. } => MessageTypeId::Video,
            Self::Aggregate { .. } => MessageTypeId::Aggregate,
            Self::UserControl(_) => MessageTypeId::UserControlEvent,
        }
    }
}

impl ClientRtmpMessage {
    /// Assumes `data.remaining()` is the message length.
    pub(crate) fn deserialize(
        mut data: Bytes,
        message_type: MessageTypeId,
        timestamp: Timestamp,
        message_stream_id: u32,
        num_of_recursion: u8,
    ) -> Result<Option<Self>, RtmpMessageError> {
        if num_of_recursion >= 2 {
            return Err(RtmpMessageError::ReachedRecursionLimit);
        }

        match message_type {
            MessageTypeId::Command(amf) => Ok(Some(Self::Command {
                command: ClientCommandMessage::deserialize(&match amf {
                    crate::Amf::Amf0 => crate::amf::amf0::Deserializer::deserialize(&mut data)?,
                    crate::Amf::Amf3 => crate::amf::amf3::Deserializer::deserialize(&mut data)?,
                })?,
                stream_id: message_stream_id,
            })),
            MessageTypeId::Data(amf) => Ok(Some(Self::Data {
                data: Data::deserialize(match amf {
                    crate::Amf::Amf0 => crate::amf::amf0::Deserializer::deserialize(&mut data)?,
                    crate::Amf::Amf3 => crate::amf::amf3::Deserializer::deserialize(&mut data)?,
                }),
                stream_id: message_stream_id,
            })),
            MessageTypeId::Audio => {
                let packet = deserialize_audio(&mut data, timestamp)?;

                packet
                    .map(|packet| {
                        Ok(Self::ExtendedAudio {
                            packet,
                            stream_id: message_stream_id,
                        })
                    })
                    .transpose()
            }
            MessageTypeId::Video => {
                let packet = deserialize_video(&mut data, timestamp)?;

                packet
                    .map(|packet| {
                        Ok(Self::ExtendedVideo {
                            packet,
                            stream_id: message_stream_id,
                        })
                    })
                    .transpose()
            }
            MessageTypeId::Aggregate => {
                let mut messages = VecDeque::new();

                while data.has_remaining() {
                    let header = RtmpMessageHeader::deserialize(&mut data)?;
                    if header.message_length + 3 < data.remaining() {
                        return Err(RtmpMessageError::NotEnoughBytes);
                    }

                    let message = Self::deserialize(
                        data.split_to(header.message_length),
                        header.message_type,
                        timestamp,
                        message_stream_id,
                        num_of_recursion + 1,
                    )?;
                    data.advance(3); // We don't care for the back pointer

                    if let Some(message) = message {
                        messages.push_front(message);
                    }
                }

                Ok(Some(Self::Aggregate {
                    messages,
                    stream_id: message_stream_id,
                }))
            }
            MessageTypeId::UserControlEvent => Ok(Some(Self::UserControl(
                UserControlEvent::deserialize(data)?,
            ))),
            MessageTypeId::SetPeerBandwidth
            | MessageTypeId::Unknown(_)
            | MessageTypeId::AcknowledgementWindowSize
            | MessageTypeId::Acknowledgement
            | MessageTypeId::AbortMessage
            | MessageTypeId::SetChunkSize => Err(RtmpMessageError::InvalidMessageType),
        }
    }
}

impl ServerRtmpMessage {
    pub(crate) const fn get_message_stream_id(&self) -> u32 {
        match self {
            Self::Command { stream_id, .. }
            | Self::Data { stream_id, .. }
            | Self::Audio { stream_id, .. }
            | Self::ExtendedAudio { stream_id, .. }
            | Self::Video { stream_id, .. }
            | Self::ExtendedVideo { stream_id, .. }
            | Self::Aggregate { stream_id, .. } => *stream_id,
            Self::UserControl(_) => 0,
        }
    }

    /// Serialize the message into the returned Bytes.
    ///
    /// # Panics
    ///
    /// Panics if `self` is `Data` and `None` or if `self` is `Aggregate`.
    /// Panics if `self` contains a [`ServerCommandMessage`] that contains a
    /// [`crate::amf::Value::Dictionary`] or [`crate::amf::Value::Vector`].
    /// Panics if `self` contains a string longer than [`u32::MAX`].
    pub(crate) fn serialize(self) -> Bytes {
        let mut output = BytesMut::new();

        match self {
            // This is okay because of the function's panic safety contract.
            Self::Command { command, .. } => command.serialize(&mut output),
            Self::Data { data, .. } => {
                if let Some(data) = data {
                    data.serialize(&mut output);
                } else {
                    unimplemented!("Attempted to serialize data message containing None");
                }
            }
            Self::Audio { packet, .. } => {
                serialize_legacy_audio(packet, &mut output);
            }
            Self::ExtendedAudio { packet, .. } => {
                serialize_audio(packet, &mut output);
            }
            Self::Video { packet, .. } => {
                serialize_legacy_video(packet, &mut output);
            }
            Self::ExtendedVideo { packet, .. } => {
                serialize_video(packet, &mut output);
            }
            Self::Aggregate { .. } => unimplemented!("Attempted to serialize aggregate message"),
            Self::UserControl(event) => event.serialize(&mut output),
        }

        output.freeze()
    }
}

impl UserControlEvent {
    const MINIMUM_LENGTH: usize = 6;

    fn deserialize(mut data: Bytes) -> Result<Self, RtmpMessageError> {
        if data.remaining() < Self::MINIMUM_LENGTH {
            return Err(RtmpMessageError::NotEnoughBytes);
        }

        let event_type = data.get_u16();
        match event_type {
            0 => Ok(Self::StreamBegin {
                stream_id: data.get_u32(),
            }),
            1 => Ok(Self::StreamEof {
                stream_id: data.get_u32(),
            }),
            2 => Ok(Self::StreamDry {
                stream_id: data.get_u32(),
            }),
            3 => {
                if data.remaining() < Self::MINIMUM_LENGTH + 2 {
                    Err(RtmpMessageError::NotEnoughBytes)
                } else {
                    Ok(Self::SetBufferLength {
                        stream_id: data.get_u32(),
                        buffer_length: data.get_u32(),
                    })
                }
            }
            4 => Ok(Self::StreamLsRecorded {
                stream_id: data.get_u32(),
            }),
            6 => Ok(Self::PingRequest {
                timestamp: data.get_u32(),
            }),
            7 => Ok(Self::PingResponse {
                timestamp: data.get_u32(),
            }),
            _ => Err(RtmpMessageError::InvalidUserControlEvent),
        }
    }

    fn serialize(self, output: &mut BytesMut) {
        match self {
            Self::StreamBegin { stream_id } => {
                output.put_u16(0);
                output.put_u32(stream_id);
            }
            Self::StreamEof { stream_id } => {
                output.put_u16(1);
                output.put_u32(stream_id);
            }
            Self::StreamDry { stream_id } => {
                output.put_u16(2);
                output.put_u32(stream_id);
            }
            Self::SetBufferLength {
                stream_id,
                buffer_length,
            } => {
                output.put_u16(3);
                output.put_u32(stream_id);
                output.put_u32(buffer_length);
            }
            Self::StreamLsRecorded { stream_id } => {
                output.put_u16(4);
                output.put_u32(stream_id);
            }
            Self::PingRequest { timestamp } => {
                output.put_u16(6);
                output.put_u32(timestamp);
            }
            Self::PingResponse { timestamp } => {
                output.put_u16(7);
                output.put_u32(timestamp);
            }
        }
    }
}

impl RtmpMessageHeader {
    const LENGTH: usize = 11;

    fn deserialize(data: &mut Bytes) -> Result<Self, RtmpMessageError> {
        if data.remaining() < Self::LENGTH {
            return Err(RtmpMessageError::NotEnoughBytes);
        }

        let message_type = MessageTypeId::deserialize(data.get_u8());
        let message_length =
            usize::from_be_bytes([0, 0, 0, 0, 0, data.get_u8(), data.get_u8(), data.get_u8()]);
        data.advance(7);

        Ok(Self {
            message_type,
            message_length,
        })
    }
}

#[derive(Error, Debug)]
pub enum RtmpMessageError {
    #[error("There were not enough bytes to finish this message")]
    NotEnoughBytes,
    #[error("An unsupported message type was used")]
    InvalidMessageType,
    #[error("An unsupported user control event id was used")]
    InvalidUserControlEvent,
    #[error("Received a message that recursed too many times")]
    ReachedRecursionLimit,
    #[error("Received an unsupported codec in AV message")]
    UnsupportedCodec,
    #[error("Received an AV message with a weird packet type")]
    UnknownPacketType,
    #[error("Received an AV message that was too short")]
    AVMessageTooShort,
    #[error(transparent)]
    AudioParse(#[from] audio::Error),
    #[error(transparent)]
    VideoParse(#[from] video::Error),
    #[error(transparent)]
    Amf(#[from] crate::amf::Error),
    #[error(transparent)]
    RtmpSpecialMessageError(#[from] RtmpCommandMessageError),
}
