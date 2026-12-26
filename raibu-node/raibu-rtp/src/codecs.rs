use std::fmt::Debug;

use bytes::Bytes;
use raibu_shared::codecs::Configuration;
use rand::Rng;
use rand::thread_rng;

use crate::rtcp::PacketReport;

pub mod aac;
pub mod av1;
pub mod avc;
pub mod opus;

pub trait RtpEncoder: Debug {
    type Configuration: Configuration;

    fn new(configuration: &Self::Configuration) -> Self;

    fn serialize_sample(
        &mut self,
        sample: <Self::Configuration as Configuration>::Sample,
    ) -> impl Iterator<Item = RtpPacket> + '_;

    fn set_configuration(&mut self, configuration: &Self::Configuration);
}

pub trait RtpEncodableCodec {
    type Encoder: RtpEncoder<Configuration = Self>;
}

#[derive(Debug)]
struct SequenceNumber(u16);

impl SequenceNumber {
    pub fn new() -> Self {
        Self(thread_rng().r#gen())
    }

    pub const fn take(&mut self) -> u16 {
        let current = self.0;

        self.0 = self.0.wrapping_add(1);

        current
    }
}

#[derive(Debug)]
struct TimestampOffset(u32);

impl TimestampOffset {
    pub fn new() -> Self {
        Self(thread_rng().r#gen())
    }

    pub const fn by(&self, presentation_time: u32) -> u32 {
        self.0.wrapping_add(presentation_time)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpPacket {
    pub packet: Bytes,
    pub report: PacketReport,
}
