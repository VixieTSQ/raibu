use bytes::{Buf, BufMut, BytesMut};
use proptest_derive::Arbitrary;
use thiserror::Error;

use crate::MessageTypeId;

/// A `SetChunkSize` message must not be bigger than 2147483647.
#[derive(Debug, Arbitrary, Clone, PartialEq, Eq)]
pub enum ProtocolControlMessage {
    SetChunkSize(#[proptest(strategy = "1..2147483647u32")] u32),
    AbortMessage {
        chunk_stream_id: u32,
    },
    Acknowledgement {
        sequence_number: u32,
    },
    AcknowledgementWindowSize {
        window_size: u32,
    },
    SetPeerBandwidth {
        window_size: u32,
        limit_type: LimitType,
    },
}

#[derive(Debug, Arbitrary, PartialEq, Eq, Clone)]
pub enum LimitType {
    Hard,
    Soft,
    Dynamic,
}

#[derive(Arbitrary, Debug)]
pub enum TypeId {
    SetChunkSize,
    AbortMessage,
    Acknowledgement,
    AcknowledgementWindowSize,
    SetPeerBandwidth,
}

const MAXIMUM_MAX_CHUNK_SIZE: u32 = 0x7FFF_FFFF;

impl ProtocolControlMessage {
    pub(crate) fn deserialize(mut payload: impl Buf, message_type: &TypeId) -> Result<Self, Error> {
        match message_type {
            TypeId::SetChunkSize => {
                if payload.remaining() < 4 {
                    return Err(Error::NotEnoughBytes);
                }

                let chunk_size = payload.get_u32();
                if 0 == chunk_size || chunk_size > MAXIMUM_MAX_CHUNK_SIZE {
                    Err(Error::OutsideCorrectMaxChunkSizeRange)
                } else {
                    Ok(Self::SetChunkSize(chunk_size))
                }
            }
            TypeId::AbortMessage => {
                if payload.remaining() < 4 {
                    return Err(Error::NotEnoughBytes);
                }

                Ok(Self::AbortMessage {
                    chunk_stream_id: payload.get_u32(),
                })
            }
            TypeId::Acknowledgement => {
                if payload.remaining() < 4 {
                    return Err(Error::NotEnoughBytes);
                }

                Ok(Self::Acknowledgement {
                    sequence_number: payload.get_u32(),
                })
            }
            TypeId::AcknowledgementWindowSize => {
                if payload.remaining() < 4 {
                    return Err(Error::NotEnoughBytes);
                }

                Ok(Self::AcknowledgementWindowSize {
                    window_size: payload.get_u32(),
                })
            }
            TypeId::SetPeerBandwidth => {
                if payload.remaining() < 5 {
                    return Err(Error::NotEnoughBytes);
                }

                let window_size = payload.get_u32();
                let limit_type = LimitType::deserialize(payload.get_u8())?;

                Ok(Self::SetPeerBandwidth {
                    window_size,
                    limit_type,
                })
            }
        }
    }

    /// Serializes the protocol message into the returned `Bytes`.
    ///
    /// # Panics
    ///
    /// May panic if `self` is `SetChunkSize` and has a value bigger than `2147483647`
    /// and is non-zero.
    pub(crate) fn serialize(self) -> bytes::Bytes {
        let mut output = BytesMut::new();

        match self {
            Self::SetChunkSize(size) => {
                // These is okay because of the functions panic safety contract.
                debug_assert!(size <= MAXIMUM_MAX_CHUNK_SIZE, "Tried to serialize set chunk size protocol control message with value bigger than {MAXIMUM_MAX_CHUNK_SIZE}");
                debug_assert_ne!(size, 0, "Tried to serialize set chunk size protocol control message with value equal to 0");

                output.put_u32(size);
            }
            Self::AbortMessage { chunk_stream_id } => output.put_u32(chunk_stream_id),
            Self::Acknowledgement { sequence_number } => output.put_u32(sequence_number),
            Self::AcknowledgementWindowSize { window_size } => output.put_u32(window_size),
            Self::SetPeerBandwidth {
                window_size,
                limit_type,
            } => {
                output.put_u32(window_size);
                output.put_u8(limit_type.serialize());
            }
        }

        output.freeze()
    }

    pub(crate) const fn get_protocol_message_type_id(&self) -> TypeId {
        match self {
            Self::SetChunkSize(_) => TypeId::SetChunkSize,
            Self::AbortMessage { .. } => TypeId::AbortMessage,
            Self::Acknowledgement { .. } => TypeId::Acknowledgement,
            Self::AcknowledgementWindowSize { .. } => TypeId::AcknowledgementWindowSize,
            Self::SetPeerBandwidth { .. } => TypeId::SetPeerBandwidth,
        }
    }
}

impl LimitType {
    pub(crate) const fn serialize(self) -> u8 {
        match self {
            Self::Hard => 0,
            Self::Soft => 1,
            Self::Dynamic => 2,
        }
    }

    pub(crate) const fn deserialize(data: u8) -> Result<Self, Error> {
        match data {
            0 => Ok(Self::Hard),
            1 => Ok(Self::Soft),
            2 => Ok(Self::Dynamic),
            _ => Err(Error::InvalidLimitType),
        }
    }
}

impl From<TypeId> for MessageTypeId {
    fn from(val: TypeId) -> Self {
        match val {
            TypeId::SetChunkSize => Self::SetChunkSize,
            TypeId::AbortMessage => Self::AbortMessage,
            TypeId::Acknowledgement => Self::Acknowledgement,
            TypeId::AcknowledgementWindowSize => Self::AcknowledgementWindowSize,
            TypeId::SetPeerBandwidth => Self::SetPeerBandwidth,
        }
    }
}

#[derive(Error, Debug)]
pub enum Error {
    #[error("Not enough bytes to deserialize the message")]
    NotEnoughBytes,
    #[error("While deserializing a set chunk size message, the new size was not in the range of acceptable max chunk sizes")]
    OutsideCorrectMaxChunkSizeRange,
    #[error("While deserializing a set peer bandwidth message, the limit type was not valid")]
    InvalidLimitType,
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::{arbitrary::any, proptest};

    proptest! {
        #[test]
        fn deserialize_does_not_crash(
            input in crate::arb_bytes(5),
            type_id in any::<TypeId>()
        ) {
            ProtocolControlMessage::deserialize(input, &type_id).ok();
        }

        #[test]
        fn arbitrary_round_trip(
            message in any::<ProtocolControlMessage>(),
        ) {
            let serialized = message.clone().serialize();
            let deserialized = ProtocolControlMessage::deserialize(serialized, &message.get_protocol_message_type_id()).unwrap();
            assert_eq!(deserialized, message);
        }
    }
}
