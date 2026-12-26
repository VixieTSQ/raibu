//! Implemented as specified by <https://rtmp.veriskope.com/docs/spec/#5311-chunk-basic-header>.
//!
//! +--------------+----------------+--------------------+
//! | Basic Header | Message Header | Extended Timestamp |
//! +--------------+----------------+--------------------+
//! |                                                    |
//! |<------------------- Chunk Header ----------------->|
//!
//! Basic Header (1 to 3 bytes): This field encodes the chunk stream ID and the chunk type.
//! Chunk type determines the format of the message header. The length depends on the Fmt it encodes.
//!
//! Message Header (0, 3, 7, or 11 bytes): This field encodes information about the message being sent.
//! The length can be determined using Fmt.
//!
//! Extended Timestamp (0 or 4 bytes): This field is present if the timestamp or timestamp delta in Message Header
//! overflows.

use std::collections::HashMap;
use std::fmt::Debug;

use bytes::{Buf, BufMut, Bytes, BytesMut};
use proptest_derive::Arbitrary;
use raibu_shared::time::Timestamp;

use crate::MessageTypeId;

use super::chunk_stream_receiver::ChunkStream;

#[derive(Debug, Clone)]
pub struct ChunkHeader {
    basic_header: BasicHeader,
    pub message_header: MessageHeader,
}

/// `OneByte`:
///  0 1 2 3 4 5 6 7
/// +-+-+-+-+-+-+-+-+
/// |fmt|   cs id   |
/// +-+-+-+-+-+-+-+-+
///
/// `TwoByte`:
///  0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5
/// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
/// |fmt|0 0 0 0 0 0|   cs id - 64  |
/// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
///
/// `ThreeByte`:
///  0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3
/// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
/// |fmt|0 0 0 0 0 1|          cs id - 64           |
/// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
#[derive(PartialEq, Debug, Clone)]
enum BasicHeader {
    /// For chunk stream IDs 2-63.
    OneByte { chunk_stream_id: u8 },
    /// For chunk stream IDs 64-319.
    TwoBytes { chunk_stream_id: u8 },
    /// For chunk stream IDs 64-65599.
    ThreeBytes { chunk_stream_id: u16 },
}

#[derive(PartialEq, Eq, Debug, Clone)]
pub enum MessageHeader {
    Type3 {
        extended_timestamp: Option<u32>,
    },
    Type2 {
        timestamp_delta: u32,
    },
    Type1 {
        timestamp_delta: u32,
        message_type: MessageTypeId,
        message_length: u32,
    },
    Type0 {
        timestamp: Timestamp,
        message_type: MessageTypeId,
        message_id: u32,
        message_length: u32,
    },
}

#[derive(Clone, Debug, Copy, Arbitrary)]
pub enum Fmt {
    Type0,
    Type1,
    Type2,
    Type3,
}

impl BasicHeader {
    /// Creates a new `BasicHeader`.
    ///
    /// # Panics
    ///
    /// Panics if `stream_id` is outside the range of 2-65599.
    #[allow(clippy::cast_possible_truncation)] // We checked the bounds, so this is okay.
    fn new(stream_id: u32) -> Self {
        if stream_id < 2 {
            panic!("Attempted to create ChunkHeader with stream_id below 2");
        } else if stream_id <= 63 {
            Self::OneByte {
                chunk_stream_id: stream_id as u8,
            }
        } else if stream_id <= 319 {
            Self::TwoBytes {
                chunk_stream_id: (stream_id - 64) as u8,
            }
        } else if stream_id <= 65599 {
            Self::ThreeBytes {
                chunk_stream_id: (stream_id - 64) as u16,
            }
        } else {
            panic!("Attempted to create ChunkHeader with stream_id above 65599");
        }
    }

    /// Serializes self into `output`.
    ///
    /// # Panics
    ///
    /// May panic is self is `OneByte` and outside of the range `1..=63`.
    fn serialize(self, fmt: Fmt, output: &mut BytesMut) {
        let fmt = match fmt {
            Fmt::Type0 => 0b0000_0000,
            Fmt::Type1 => 0b0100_0000,
            Fmt::Type2 => 0b1000_0000,
            Fmt::Type3 => 0b1100_0000,
        };

        match self {
            Self::OneByte { chunk_stream_id } => {
                debug_assert!((1..=63).contains(&chunk_stream_id));
                output.put_u8(chunk_stream_id | fmt);
            }
            Self::TwoBytes { chunk_stream_id } => {
                output.put_u8(fmt);
                output.put_u8(chunk_stream_id);
            }
            Self::ThreeBytes { chunk_stream_id } => {
                output.put_u8(fmt | 0b0000_0001);
                let id_bytes = chunk_stream_id.to_be_bytes();
                output.extend_from_slice(&id_bytes);
            }
        }
    }

    pub fn get_chunk_stream_id(&self) -> u32 {
        match self {
            Self::OneByte { chunk_stream_id } => (*chunk_stream_id).into(),
            Self::TwoBytes { chunk_stream_id } => u32::from(*chunk_stream_id) + 64,
            Self::ThreeBytes { chunk_stream_id } => u32::from(*chunk_stream_id) + 64,
        }
    }

    const fn byte_length(&self) -> usize {
        match self {
            Self::OneByte { .. } => 1,
            Self::TwoBytes { .. } => 2,
            Self::ThreeBytes { .. } => 3,
        }
    }
}

impl Default for BasicHeader {
    fn default() -> Self {
        Self::OneByte { chunk_stream_id: 0 }
    }
}

impl MessageHeader {
    pub const MAX_TIMESTAMP: u32 = 0x00FF_FFFF;

    pub fn serialize(self, output: &mut BytesMut) {
        match self {
            Self::Type0 {
                timestamp,
                message_type,
                message_id: message_stream_id,
                message_length,
            } => {
                if timestamp.0 >= Self::MAX_TIMESTAMP {
                    output.put_uint(Self::MAX_TIMESTAMP.into(), 3);
                } else {
                    output.put_uint(timestamp.0.into(), 3);
                }

                output.put(&message_length.to_be_bytes()[1..]);
                output.put_u8(message_type.serialize());
                output.put_u32_le(message_stream_id);

                if timestamp.0 >= Self::MAX_TIMESTAMP {
                    output.put_u32(timestamp.0);
                }
            }
            Self::Type1 {
                timestamp_delta,
                message_type,
                message_length,
            } => {
                if timestamp_delta >= Self::MAX_TIMESTAMP {
                    output.put_uint(Self::MAX_TIMESTAMP.into(), 3);
                } else {
                    output.put_uint(timestamp_delta.into(), 3);
                }

                output.put(&message_length.to_be_bytes()[1..]);
                output.put_u8(message_type.serialize());

                if timestamp_delta >= Self::MAX_TIMESTAMP {
                    output.put_u32(timestamp_delta);
                }
            }
            Self::Type2 { timestamp_delta } => {
                if timestamp_delta >= Self::MAX_TIMESTAMP {
                    output.put_uint(Self::MAX_TIMESTAMP.into(), 3);

                    output.put_u32(timestamp_delta);
                } else {
                    output.put_uint(timestamp_delta.into(), 3);
                }
            }
            Self::Type3 { extended_timestamp } => {
                if let Some(timestamp) = extended_timestamp {
                    output.put_u32(timestamp);
                }
            }
        }
    }
}

impl ChunkHeader {
    /// Creates a new format 0 `ChunkHeader`.
    ///
    /// # Panics
    ///
    /// Panics if `stream_id` is outside the range of 2-65599 or if `message_length_left` is above 16777215.
    pub fn new_format_0(
        stream_id: u32,
        timestamp: Timestamp,
        message_type: MessageTypeId,
        message_length_left: u32,
        message_id: u32,
    ) -> Self {
        // This are okay because of the functions panic safety contract.
        let basic_header = BasicHeader::new(stream_id);

        // This are okay because of the functions panic safety contract.
        assert!(
            message_length_left <= 16_777_215,
            "Attempted to create ChunkHeader with message_length_left above 16777215"
        );

        Self {
            basic_header,
            message_header: MessageHeader::Type0 {
                timestamp,
                message_type,
                message_id,
                message_length: message_length_left,
            },
        }
    }

    /// Creates a new format 1 `ChunkHeader`.
    ///
    /// # Panics
    ///
    /// Panics if `stream_id` is outside the range of 2-65599 or if `message_length_left` is above 16777215.
    pub fn new_format_1(
        stream_id: u32,
        timestamp_delta: u32,
        message_type: MessageTypeId,
        message_length_left: u32,
    ) -> Self {
        // This are okay because of the functions panic safety contract.
        let basic_header = BasicHeader::new(stream_id);

        // This are okay because of the functions panic safety contract.
        assert!(
            message_length_left <= 16_777_215,
            "Attempted to create ChunkHeader with message_length_left above 16777215"
        );

        Self {
            basic_header,
            message_header: MessageHeader::Type1 {
                timestamp_delta,
                message_type,
                message_length: message_length_left,
            },
        }
    }

    /// Creates a new format 2 `ChunkHeader`.
    ///
    /// # Panics
    ///
    /// Panics if `stream_id` is outside the range of 2-65599.
    pub fn new_format_2(stream_id: u32, timestamp_delta: u32) -> Self {
        // This are okay because of the functions panic safety contract.
        let basic_header = BasicHeader::new(stream_id);

        Self {
            basic_header,
            message_header: MessageHeader::Type2 { timestamp_delta },
        }
    }

    /// Creates a new format 3 `ChunkHeader`.
    ///
    /// # Panics
    ///
    /// Panics if `stream_id` is outside the range of 2-65599.
    pub fn new_format_3(stream_id: u32, timestamp_delta: Option<u32>) -> Self {
        // This are okay because of the functions panic safety contract.
        let basic_header = BasicHeader::new(stream_id);

        Self {
            basic_header,
            message_header: MessageHeader::Type3 {
                extended_timestamp: timestamp_delta,
            },
        }
    }

    pub fn serialize(self) -> Bytes {
        let mut output = BytesMut::new();

        let fmt = self.get_chunk_format();

        // This is okay because the only way to construct a `BasicHeader`
        // is with it's `new` function, and it guarantees the bounds are
        // correct.
        self.basic_header.serialize(fmt, &mut output);
        self.message_header.serialize(&mut output);

        output.freeze()
    }

    pub fn get_chunk_stream_id(&self) -> u32 {
        self.basic_header.get_chunk_stream_id()
    }

    pub const fn get_chunk_format(&self) -> Fmt {
        match self.message_header {
            MessageHeader::Type3 { .. } => Fmt::Type3,
            MessageHeader::Type2 { .. } => Fmt::Type2,
            MessageHeader::Type1 { .. } => Fmt::Type1,
            MessageHeader::Type0 { .. } => Fmt::Type0,
        }
    }

    pub const fn has_extended_timestamp(&self) -> bool {
        match self.message_header {
            MessageHeader::Type3 { extended_timestamp } => extended_timestamp.is_some(),
            MessageHeader::Type2 { timestamp_delta } => {
                timestamp_delta >= MessageHeader::MAX_TIMESTAMP
            }
            MessageHeader::Type1 {
                timestamp_delta, ..
            } => timestamp_delta >= MessageHeader::MAX_TIMESTAMP,
            MessageHeader::Type0 { timestamp, .. } => timestamp.0 >= MessageHeader::MAX_TIMESTAMP,
        }
    }

    /// Guaranteed to be done deserializing consuming a maximum of [`MAXIMUM_CHUNK_HEADER_SIZE`] bytes.
    pub fn deserialize(
        input: &mut BytesMut,
        chunk_streams: &HashMap<u32, ChunkStream>,
    ) -> Option<Self> {
        if !input.has_remaining() {
            return None;
        }

        let fmt = match input[0] & 0b1100_0000 {
            0b1100_0000 => Fmt::Type3,
            0b1000_0000 => Fmt::Type2,
            0b0100_0000 => Fmt::Type1,
            0b0000_0000 => Fmt::Type0,
            _ => unreachable!(),
        };

        let basic_header = match input[0] & 0b0011_1111 {
            0 => {
                if input.remaining() < 2 {
                    return None;
                }

                BasicHeader::TwoBytes {
                    chunk_stream_id: input[1],
                }
            }
            1 => {
                if input.remaining() < 3 {
                    return None;
                }

                BasicHeader::ThreeBytes {
                    chunk_stream_id: u16::from_be_bytes(input[1..].try_into().unwrap()),
                }
            }
            _ => BasicHeader::OneByte {
                chunk_stream_id: input[0] & 0b0011_1111,
            },
        };

        {
            let input_after_basic = &input[basic_header.byte_length()..];
            let rest_length = match fmt {
                Fmt::Type0
                    if input_after_basic.len() >= 3
                        && input_after_basic[..3] == [0xff, 0xff, 0xff] =>
                {
                    15
                }
                Fmt::Type0 => 11,
                Fmt::Type1
                    if input_after_basic.len() >= 3
                        && input_after_basic[..3] == [0xff, 0xff, 0xff] =>
                // TODO: range end index 4 out of range for slice of length 3
                {
                    11
                }
                Fmt::Type1 => 7,
                Fmt::Type2
                    if input_after_basic.len() >= 3
                        && input_after_basic[..3] == [0xff, 0xff, 0xff] =>
                {
                    7
                }
                Fmt::Type2 => 3,
                Fmt::Type3
                    if chunk_streams
                        .get(&basic_header.get_chunk_stream_id())
                        .is_some_and(|chunk_stream| {
                            chunk_stream.is_last_chunk_extended_timestamp()
                        }) =>
                {
                    4
                }
                Fmt::Type3 => 0,
            };

            if input.remaining() < basic_header.byte_length() + rest_length {
                return None;
            }
        }

        input.advance(basic_header.byte_length());

        let message_header = match fmt {
            Fmt::Type3 => MessageHeader::Type3 {
                extended_timestamp: if chunk_streams
                    .get(&basic_header.get_chunk_stream_id())
                    .is_some_and(
                        super::chunk_stream_receiver::ChunkStream::is_last_chunk_extended_timestamp,
                    ) {
                    Some(input.get_u32())
                } else {
                    None
                },
            },
            Fmt::Type0 => {
                let mut timestamp = input.get_uint(3).try_into().unwrap();
                let message_length = input.get_uint(3).try_into().unwrap();
                let message_type = MessageTypeId::deserialize(input.get_u8());
                let message_id = input.get_u32_le();

                if timestamp == MessageHeader::MAX_TIMESTAMP {
                    timestamp = input.get_u32();
                }

                MessageHeader::Type0 {
                    timestamp: Timestamp(timestamp),
                    message_length,
                    message_type,
                    message_id,
                }
            }
            Fmt::Type1 => {
                let mut timestamp_delta: u32 = input.get_uint(3).try_into().unwrap();
                let message_length = input.get_uint(3).try_into().unwrap();
                let message_type = MessageTypeId::deserialize(input.get_u8());

                if timestamp_delta == MessageHeader::MAX_TIMESTAMP {
                    timestamp_delta = input.get_u32();
                }

                MessageHeader::Type1 {
                    timestamp_delta,
                    message_length,
                    message_type,
                }
            }
            Fmt::Type2 => {
                let mut timestamp_delta: u32 = input.get_uint(3).try_into().unwrap();

                if timestamp_delta == MessageHeader::MAX_TIMESTAMP {
                    timestamp_delta = input.get_u32();
                }

                MessageHeader::Type2 { timestamp_delta }
            }
        };

        Some(Self {
            basic_header,
            message_header,
        })
    }
}
