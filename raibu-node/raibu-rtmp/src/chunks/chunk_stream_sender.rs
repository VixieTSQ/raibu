use std::cmp::min;

use bytes::{buf::Chain, Buf, Bytes};
use raibu_shared::time::Timestamp;

use crate::{
    message::{command::ServerCommandMessage, RtmpMessage},
    MessageTypeId,
};

use super::{
    chunk_header::{ChunkHeader, Fmt},
    Message,
};

pub struct Send {
    id: u32,
    last_rtmp_timestamp: Timestamp,
    last_message_header: Option<LastMessageHeader>,
}

#[derive(Default)]
struct LastMessageHeader {
    message_length: u32,
    message_type: MessageTypeId,
    message_id: u32,
    was_multi_chunk: bool,
}

pub type ServerMessage = Message<ServerCommandMessage>;

impl Send {
    /// Creates a new send chunk stream.
    ///
    /// # Panics
    ///
    /// May panic if `stream_id` is greater than `65599`.
    pub const fn new(id: u32) -> Self {
        // This is okay because of the functions panic safety contract.
        debug_assert!(id <= 65599);

        Self {
            id,
            last_rtmp_timestamp: Timestamp(0),
            last_message_header: None,
        }
    }

    /// Serializes and chunk encodes the `message`, updating chunk stream state.
    ///
    /// # Panics
    ///
    /// Panics if `message`, when serialized, is `0` bytes long, or greater than `16777215` bytes long.
    /// Panics if `message` contains a `stream_id` greater than `65599`
    /// Panics if `max_chunk_size` is `0`.
    /// Panics if `message` is an `RtmpMessage` and Data and None or if self is an `Aggregate` `RtmpMessage`.
    /// May panic if `message` is `SetChunkSize` `ProtocolControlMessage` and has a value bigger than 2147483647
    /// and is non-zero.
    /// Panics if `self` contains a [`ServerCommandMessage`] that contains a
    /// [`crate::amf::Value::Dictionary`] or [`crate::amf::Value::Vector`].
    /// Panics if `self` contains a [`ServerCommandMessage`] that contains a string longer than [`u32::MAX`].
    pub(crate) fn encode_message(
        &mut self,
        message: ServerMessage,
        max_chunk_size: usize,
    ) -> Vec<Chain<Bytes, Bytes>> {
        let timestamp = match &message {
            Message::RtmpMessage(RtmpMessage::Audio { packet, .. }) => packet.decoding_time(),
            Message::RtmpMessage(RtmpMessage::Video { packet, .. }) => packet.decoding_time(),
            Message::RtmpMessage(RtmpMessage::ExtendedAudio { packet, .. }) => {
                packet.decoding_time()
            }
            Message::RtmpMessage(RtmpMessage::ExtendedVideo { packet, .. }) => {
                packet.decoding_time()
            }
            _ => self.last_rtmp_timestamp,
        };
        let timestamp_delta = timestamp - self.last_rtmp_timestamp;
        let is_timestamp_backwards = timestamp < self.last_rtmp_timestamp;
        self.last_rtmp_timestamp = timestamp;

        let message_type = match &message {
            Message::RtmpMessage(message) => message.get_message_type_id(),
            Message::ProtocolControlMessage(message) => {
                message.get_protocol_message_type_id().into()
            }
        };
        let message_stream_id = match &message {
            Message::RtmpMessage(message) => message.get_message_stream_id(),
            Message::ProtocolControlMessage(_) => 0,
        };
        // This is okay because of the functions panic safety contract.
        let mut message = Self::serialize_message(message);

        // This expect is okay because the functions panic safety contract
        // guarantees the serialized message is no greater than 16777215 bytes long.
        let total_message_length = message
            .remaining()
            .try_into()
            .expect("message to be no greater than 16777215 when serialized");

        let number_of_chunks = message.remaining().div_ceil(max_chunk_size);
        let mut chunks = Vec::with_capacity(number_of_chunks);

        let first_chunk_header = match (&self.last_message_header, is_timestamp_backwards) {
            // total_message_length and message_stream_id are below 16777215 and 65599 respectively
            // as guaranteed for this functions panic safety contract.
            // self.id is below 65599 because new is the only way to construct a Self
            // and it guarantees self.id is below 65599.
            (_, true) | (None, _) => ChunkHeader::new_format_0(
                self.id,
                timestamp,
                message_type,
                total_message_length,
                message_stream_id,
            ),
            (Some(last_header), false) => {
                if last_header.message_id == 0
                    && last_header.message_length == total_message_length
                    && last_header.message_type == message_type
                    && !last_header.was_multi_chunk
                {
                    // self.id is below 65599 because new is the only way to construct a Self
                    // and it guarantees self.id is below 65599.
                    ChunkHeader::new_format_2(self.id, timestamp_delta)
                } else if last_header.message_id == 0 && !last_header.was_multi_chunk {
                    // total_message_length is below 16777215
                    // as guaranteed for this functions panic safety contract.
                    // self.id is below 65599 because new is the only way to construct a Self
                    // and it guarantees self.id is below 65599.
                    ChunkHeader::new_format_1(
                        self.id,
                        timestamp_delta,
                        message_type,
                        total_message_length,
                    )
                } else {
                    // total_message_length and message_stream_id are below 16777215 and 65599 respectively
                    // as guaranteed for this functions panic safety contract.
                    // self.id is below 65599 because new is the only way to construct a Self
                    // and it guarantees self.id is below 65599.
                    ChunkHeader::new_format_0(
                        self.id,
                        timestamp,
                        message_type,
                        total_message_length,
                        message_stream_id,
                    )
                }
            }
        };
        let first_chunk_header_format = first_chunk_header.get_chunk_format();
        let mut first_chunk_header_has_extended_timestamp =
            first_chunk_header.has_extended_timestamp();
        chunks.push(Buf::chain(
            first_chunk_header.serialize(),
            message.split_to(min(max_chunk_size, message.remaining())),
        ));

        let mut is_multi_chunk = false;
        while message.has_remaining() {
            is_multi_chunk = true;
            chunks.push(Buf::chain(
                ChunkHeader::new_format_3(
                    self.id,
                    if (!matches!(first_chunk_header_format, Fmt::Type3))
                        && first_chunk_header_has_extended_timestamp
                    {
                        Some(timestamp_delta)
                    } else {
                        None
                    },
                )
                .serialize(),
                message.split_to(min(max_chunk_size, message.remaining())),
            ));
            first_chunk_header_has_extended_timestamp = false;
        }

        self.last_message_header = Some(LastMessageHeader {
            message_length: total_message_length,
            message_type,
            message_id: message_stream_id,
            was_multi_chunk: is_multi_chunk,
        });

        chunks
    }

    /// Serializes the `message` into the returned `Bytes`.
    ///
    /// # Panics
    ///
    /// Panics if self is an `RtmpMessage` and Data and None or if self is an `Aggregate` `RtmpMessage`.
    /// May panic if self is `SetChunkSize` `ProtocolControlMessage` and has a value bigger than 2147483647
    /// and is non-zero.
    /// Panics if `self` contains a [`ServerCommandMessage`] that contains a
    /// [`crate::amf::Value::Dictionary`] or [`crate::amf::Value::Vector`].
    /// Panics if `self` contains a [`ServerCommandMessage`] that contains a string longer than [`u32::MAX`].
    fn serialize_message(message: ServerMessage) -> Bytes {
        // These are okay by the function's panic safety contract.
        match message {
            Message::RtmpMessage(message) => message.serialize(),
            Message::ProtocolControlMessage(message) => message.serialize(),
        }
    }
}
