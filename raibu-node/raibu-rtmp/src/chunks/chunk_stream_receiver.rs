use std::{
    cmp::min,
    collections::{
        HashMap,
        hash_map::{Entry, OccupiedEntry},
    },
};

use bytes::BytesMut;
use raibu_shared::{convert::IntoUsize64Ext, time::Timestamp};

use super::{
    Error, Message,
    chunk_header::{self, ChunkHeader},
};
use crate::{
    MessageTypeId,
    message::{
        RtmpMessage,
        command::ClientCommandMessage,
        protocol_control_message::{self, ProtocolControlMessage},
    },
};

const MAX_ACCEPTABLE_NUMBER_OF_MESSAGE_STREAMS: usize = 3;
const MAX_ACCEPTABLE_MESSAGE_SIZE_IN_BYTES: usize = 1_000_000;
pub const MAX_ACCEPTABLE_NUMBER_OF_CHUNK_STREAMS: usize = 15;

pub type ClientMessage = Message<ClientCommandMessage>;

struct MessageStream {
    buffer: BytesMut,
    header: MessageHeader,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MessageHeader {
    message_length: u32,
    message_type: MessageTypeId,
    timestamp: Timestamp,
}

pub struct ChunkStream {
    message_streams: HashMap<u32, MessageStream>,
    current_message_stream_id: Option<u32>,
    last_timestamp_delta: u32,
    last_chunk_had_extended_timestamp: LastExtendedTimestampType,
    last_message_header: Option<MessageHeader>,
}

#[derive(Debug, PartialEq, Eq)]
enum LastExtendedTimestampType {
    None,
    Delta,
    Absolute,
}

pub struct OnChunkResult<'a> {
    entry: OccupiedEntry<'a, u32, MessageStream>,
}

impl ChunkStream {
    pub fn new() -> Self {
        Self {
            message_streams: HashMap::new(),
            current_message_stream_id: None,
            last_timestamp_delta: 0,
            last_chunk_had_extended_timestamp: LastExtendedTimestampType::None,
            last_message_header: None,
        }
    }

    pub fn on_chunk<'a>(
        &'a mut self,
        chunk_header: &ChunkHeader,
    ) -> Result<OnChunkResult<'a>, Error> {
        self.handle_chunk_header(chunk_header)?;

        let Some(message_stream_id) = self.current_message_stream_id else {
            return Err(Error::ExpectedPreviousMessageId);
        };

        let Some(message_header) = &mut self.last_message_header else {
            return Err(Error::ExpectedPreviousMessageHeader);
        };

        let message_streams_length = self.message_streams.len();
        let message_stream = match self.message_streams.entry(message_stream_id) {
            Entry::Occupied(occupied) => occupied,
            Entry::Vacant(vacant) => {
                if message_streams_length >= MAX_ACCEPTABLE_NUMBER_OF_MESSAGE_STREAMS {
                    return Err(Error::TooManyMessageStreams);
                }

                message_header.timestamp = message_header.timestamp + self.last_timestamp_delta;

                vacant.insert_entry(MessageStream {
                    buffer: BytesMut::with_capacity(message_header.message_length.into_usize()),
                    header: message_header.clone(),
                })
            }
        };

        if message_stream.get().header != *message_header {
            return Err(Error::UnexpectedNewMessage);
        }

        Ok(OnChunkResult {
            entry: message_stream,
        })
    }

    fn handle_chunk_header(&mut self, chunk_header: &ChunkHeader) -> Result<(), Error> {
        match chunk_header.message_header {
            chunk_header::MessageHeader::Type3 { extended_timestamp } => {
                match (extended_timestamp, &self.last_chunk_had_extended_timestamp) {
                    (Some(extended_timestamp), LastExtendedTimestampType::Absolute) => {
                        if let Some(message_header) = &self.last_message_header
                            && extended_timestamp != message_header.timestamp.0
                        {
                            return Err(Error::UnexpectedNewMessage);
                        }
                    }
                    (Some(extended_timestamp_delta), LastExtendedTimestampType::Delta) => {
                        if extended_timestamp_delta != self.last_timestamp_delta {
                            return Err(Error::UnexpectedNewMessage);
                        }
                    }
                    (None, LastExtendedTimestampType::None) => {}
                    (
                        None,
                        LastExtendedTimestampType::Absolute | LastExtendedTimestampType::Delta,
                    ) => return Err(Error::ExpectedExtendedTimestamp),
                    (Some(_), LastExtendedTimestampType::None) => {
                        panic!("Unexpected extended timestamp")
                    }
                }

                if self.last_message_header.is_none() {
                    return Err(Error::ExpectedPreviousMessageHeader);
                }
            }
            chunk_header::MessageHeader::Type2 { timestamp_delta } => {
                if timestamp_delta >= chunk_header::MessageHeader::MAX_TIMESTAMP {
                    self.last_chunk_had_extended_timestamp = LastExtendedTimestampType::Delta;
                } else {
                    self.last_chunk_had_extended_timestamp = LastExtendedTimestampType::None;
                }

                self.last_timestamp_delta = timestamp_delta;

                if self.last_message_header.is_none() {
                    return Err(Error::ExpectedPreviousMessageHeader);
                }
            }
            chunk_header::MessageHeader::Type1 {
                timestamp_delta,
                message_type,
                message_length,
            } => {
                if timestamp_delta >= chunk_header::MessageHeader::MAX_TIMESTAMP {
                    self.last_chunk_had_extended_timestamp = LastExtendedTimestampType::Delta;
                } else {
                    self.last_chunk_had_extended_timestamp = LastExtendedTimestampType::None;
                }

                self.last_timestamp_delta = timestamp_delta;

                let Some(message_header) = &mut self.last_message_header else {
                    return Err(Error::ExpectedPreviousMessageHeader);
                };

                if message_length.into_usize() > MAX_ACCEPTABLE_MESSAGE_SIZE_IN_BYTES {
                    return Err(Error::MessageTooBig);
                }

                message_header.message_type = message_type;
                message_header.message_length = message_length;
            }
            super::chunk_header::MessageHeader::Type0 {
                timestamp,
                message_type,
                message_id,
                message_length,
            } => {
                if timestamp.0 >= chunk_header::MessageHeader::MAX_TIMESTAMP {
                    self.last_chunk_had_extended_timestamp = LastExtendedTimestampType::Absolute;
                } else {
                    self.last_chunk_had_extended_timestamp = LastExtendedTimestampType::None;
                }

                self.last_timestamp_delta = 0;
                self.current_message_stream_id = Some(message_id);

                if message_length.into_usize() > MAX_ACCEPTABLE_MESSAGE_SIZE_IN_BYTES {
                    return Err(Error::MessageTooBig);
                }

                self.last_message_header = Some(MessageHeader {
                    message_length,
                    message_type,
                    timestamp,
                });
            }
        }

        Ok(())
    }

    pub const fn is_last_chunk_extended_timestamp(&self) -> bool {
        !matches!(
            self.last_chunk_had_extended_timestamp,
            LastExtendedTimestampType::None
        )
    }
}

impl OnChunkResult<'_> {
    pub fn get_buffer(&mut self, max_chunk_size: u32) -> &mut [u8] {
        let message_stream = self.entry.get_mut();

        let old_buffer_length_bytes = message_stream.buffer.len();
        let message_length_bytes_remaining =
            message_stream.header.message_length.into_usize() - old_buffer_length_bytes;
        let chunk_payload_length = min(message_length_bytes_remaining, max_chunk_size.into_usize());

        message_stream
            .buffer
            .resize(old_buffer_length_bytes + chunk_payload_length, 0);

        &mut message_stream.buffer[old_buffer_length_bytes..]
    }

    pub fn try_get_message(self) -> Result<Option<ClientMessage>, Error> {
        let message_stream = self.entry.get();

        if message_stream.buffer.len() == message_stream.header.message_length.into_usize() {
            let (message_stream_id, message_stream) = self.entry.remove_entry();

            Ok(Self::deserialize_message(
                message_stream_id,
                message_stream,
            )?)
        } else {
            Ok(None)
        }
    }

    fn deserialize_message(
        message_stream_id: u32,
        message_stream: MessageStream,
    ) -> Result<Option<ClientMessage>, Error> {
        let maybe_protocol_message = match message_stream.header.message_type {
            MessageTypeId::SetChunkSize => Some(protocol_control_message::TypeId::SetChunkSize),
            MessageTypeId::AbortMessage => Some(protocol_control_message::TypeId::AbortMessage),
            MessageTypeId::Acknowledgement => {
                Some(protocol_control_message::TypeId::Acknowledgement)
            }
            MessageTypeId::AcknowledgementWindowSize => {
                Some(protocol_control_message::TypeId::AcknowledgementWindowSize)
            }
            MessageTypeId::SetPeerBandwidth => {
                Some(protocol_control_message::TypeId::SetPeerBandwidth)
            }
            MessageTypeId::Unknown(_) => return Err(Error::UnknownMessageType),
            _ => None,
        };

        if let Some(protocol_message_type) = maybe_protocol_message {
            Ok(Some(Message::ProtocolControlMessage(
                ProtocolControlMessage::deserialize(
                    message_stream.buffer.freeze(),
                    &protocol_message_type,
                )?,
            )))
        } else {
            let message = RtmpMessage::deserialize(
                message_stream.buffer.freeze(),
                message_stream.header.message_type,
                message_stream.header.timestamp,
                message_stream_id,
                0,
            )?;

            message.map_or_else(
                || Ok(None),
                |message| Ok(Some(Message::RtmpMessage(message))),
            )
        }
    }
}
