use std::fmt;

use bytes::Bytes;
use indoc::writedoc;

use crate::time::Timestamp;

pub mod aac;
pub mod opus;

pub mod av1;
pub mod avc;

pub trait Sample: Clone + fmt::Debug + PartialEq + Eq + Send {
    fn decoding_time(&self) -> Timestamp;
    fn presentation_time(&self) -> Timestamp {
        self.decoding_time()
    }
    fn composition_time_offset(&self) -> u32 {
        self.presentation_time() - self.decoding_time()
    }

    fn is_sync(&self) -> bool {
        true
    }

    fn into_mp4_payload(self) -> Bytes;
}

pub trait TimingParameters: Send + Sync + fmt::Debug {
    fn decoding_time(&self) -> Timestamp;
    fn get_clock_rate_hertz(&self) -> u32;
}

pub trait Configuration: Clone + fmt::Debug + TimingParameters {
    const DEBUG_NAME: &'static str;

    const SDP_PAYLOAD_TYPE: u8;
    const SDP_ENCODING_NAME: &'static str;

    type Sample: Sample;

    fn get_format_identifier(&self) -> impl fmt::Display;
    fn get_sdp_fmtp_parameters(&self) -> impl fmt::Display;
}

pub trait AudioConfiguration {
    fn get_number_of_channels(&self) -> u8;

    /// Writes a description of this configuration as an SDP track
    /// to `f`.
    ///
    /// # Errors
    ///
    /// Will pass through the result of any writes to `f`.
    fn fmt_as_sdp_track(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    where
        Self: Configuration,
    {
        writedoc!(
            f,
            "
            m=audio 0 RTP/AVP {payload_type}
            a=control:audio
            a=rtpmap:{payload_type} {encoding_name}/{clock_rate}/{channels}
            a=fmtp:{payload_type} {parameters}",
            payload_type = Self::SDP_PAYLOAD_TYPE,
            encoding_name = Self::SDP_ENCODING_NAME,
            clock_rate = self.get_clock_rate_hertz(),
            channels = self.get_number_of_channels(),
            parameters = self.get_sdp_fmtp_parameters()
        )
    }
}

pub trait VideoConfiguration {
    fn get_width_pixels(&self) -> u16;
    fn get_height_pixels(&self) -> u16;

    /// Writes a description of this configuration as an SDP track
    /// to `f`.
    ///
    /// # Errors
    ///
    /// Will pass through the result of any writes to `f`.
    fn fmt_as_sdp_track(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    where
        Self: Configuration,
    {
        writedoc!(
            f,
            "
            m=video 0 RTP/AVP {payload_type}
            a=control:video
            a=rtpmap:{payload_type} {encoding_name}/{clock_rate}
            a=fmtp:{payload_type} {parameters}",
            payload_type = Self::SDP_PAYLOAD_TYPE,
            encoding_name = Self::SDP_ENCODING_NAME,
            clock_rate = self.get_clock_rate_hertz(),
            parameters = self.get_sdp_fmtp_parameters()
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Packet<C: Configuration> {
    Configuration(C),
    Sample(C::Sample),
}

impl<C: Configuration> Packet<C> {
    pub fn decoding_time(&self) -> Timestamp {
        match self {
            Self::Configuration(configuration) => configuration.decoding_time(),
            Self::Sample(sample) => sample.decoding_time(),
        }
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)]
#[must_use]
pub const fn four_cc(ident: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*ident)
}
