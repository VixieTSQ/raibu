#![warn(clippy::pedantic, clippy::nursery, clippy::enum_glob_use)]
#![allow(clippy::too_many_lines)]

#[cfg(not(target_pointer_width = "64"))]
compile_error!("Target must be 64bit");

pub mod amf;
mod chunks;
pub mod connection;
pub mod message;

pub use connection::SendHandle;
use proptest_derive::Arbitrary;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Arbitrary)]
enum MessageTypeId {
    Command(Amf),
    Data(Amf),
    Audio,
    #[default]
    Video,
    Aggregate,
    UserControlEvent,
    SetChunkSize,
    AbortMessage,
    Acknowledgement,
    AcknowledgementWindowSize,
    SetPeerBandwidth,
    Unknown(#[proptest(strategy = "23u8..")] u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Arbitrary)]
pub enum Amf {
    Amf0,
    Amf3,
}

impl MessageTypeId {
    pub const fn serialize(self) -> u8 {
        match self {
            Self::Command(amf) => match amf {
                Amf::Amf0 => 20,
                Amf::Amf3 => 17,
            },
            Self::Data(amf) => match amf {
                Amf::Amf0 => 18,
                Amf::Amf3 => 15,
            },
            Self::Audio => 8,
            Self::Video => 9,
            Self::Aggregate => 22,
            Self::UserControlEvent => 4,
            Self::SetChunkSize => 1,
            Self::AbortMessage => 2,
            Self::Acknowledgement => 3,
            Self::AcknowledgementWindowSize => 5,
            Self::SetPeerBandwidth => 6,
            Self::Unknown(id) => id,
        }
    }

    pub const fn deserialize(id: u8) -> Self {
        match id {
            20 => Self::Command(Amf::Amf0),
            17 => Self::Command(Amf::Amf3),
            18 => Self::Data(Amf::Amf0),
            15 => Self::Data(Amf::Amf3),
            // Shared objects are not supported.
            // 19 => unimplemented!(),
            // 16 => unimplemented!(),
            8 => Self::Audio,
            9 => Self::Video,
            22 => Self::Aggregate,
            6 => Self::SetPeerBandwidth,
            5 => Self::AcknowledgementWindowSize,
            4 => Self::UserControlEvent,
            3 => Self::Acknowledgement,
            2 => Self::AbortMessage,
            1 => Self::SetChunkSize,
            _ => Self::Unknown(id),
        }
    }
}

#[cfg(test)]
fn arb_bytes(max: usize) -> impl proptest::prelude::Strategy<Value = bytes::BytesMut> {
    use proptest::collection::vec;
    use proptest::prelude::*;

    vec(any::<u8>(), 0..max).prop_map(|vec| bytes::BytesMut::from(&vec[..]))
}
