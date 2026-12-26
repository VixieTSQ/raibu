//! +--------------+--------------+
//! | Chunk Header |  Chunk Data  |
//! +-------------+--------------+
//!
//! Chunk header (1 to 18 bytes): This field encodes information about the chunk such as
//! the chunk stream ID, timestamp, type of Chunk Data, and message stream ID.
//!
//! Chunk Data (variable size): The payload of this chunk, up to the configured maximum chunk size.

use thiserror::Error;

use crate::message::{
    protocol_control_message::{self, ProtocolControlMessage},
    RtmpMessage, RtmpMessageError,
};

mod chunk_header;
pub mod chunk_stream_receiver;
pub mod chunk_stream_sender;
pub mod handshake;

pub use chunk_header::ChunkHeader;

#[derive(Debug)]
pub enum Message<Direction> {
    RtmpMessage(RtmpMessage<Direction>),
    ProtocolControlMessage(ProtocolControlMessage),
}

pub const DEFAULT_MAX_CHUNK_SIZE: u32 = 128;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Client tried to create too many chunk streams")]
    TooManyChunkStreams,
    #[error("Received a message that was potentially over the max acceptable message length")]
    MessageTooBig,
    #[error("Client attempted to create too many message streams")]
    TooManyMessageStreams,
    #[error("A prior chunk with a message id was expected")]
    ExpectedPreviousMessageId,
    #[error(
        "A chunk seemingly starts a new message in the midst of an in progress message stream"
    )]
    UnexpectedNewMessage,
    #[error("A prior type 0 chunk")]
    ExpectedPreviousMessageHeader,
    #[error(
        "A chunk without an extended timestamp that was expected to have one was encountered."
    )]
    ExpectedExtendedTimestamp,
    #[error(transparent)]
    ProtocolControlMessage(#[from] protocol_control_message::Error),
    #[error(transparent)]
    RtmpMessage(#[from] RtmpMessageError),
    #[error("There was a chunk with an invalid message type")]
    UnknownMessageType,
}
