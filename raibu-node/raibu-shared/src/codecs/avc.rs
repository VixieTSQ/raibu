use std::{fmt, ops::Deref, sync::Arc};

use base64::{display::Base64Display, engine::general_purpose::STANDARD};
use bytes::{Buf, Bytes};
use thiserror::Error;

use crate::time::Timestamp;

mod sequence_parameter_set;

pub const CLOCK_RATE_HERTZ: u32 = 90000;

#[derive(Clone, PartialEq, Eq)]
pub struct AccessUnit {
    decoding_time: Timestamp,
    presentation_time: Timestamp,

    avcc: Bytes,
    nalus: Arc<[Nalu]>,
    is_idr: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Nalu {
    data: Bytes,
}

impl Nalu {
    const NRI_MASK: u8 = 0b0110_0000;
    const TYPE_MASK: u8 = 0b0001_1111;

    fn new(data: Bytes) -> Result<Self, NaluParseError> {
        // TODO: Maybe check nalu type? See if it's in the correct range? For the rtp encoder

        if !data.has_remaining() {
            return Err(NaluParseError::TooSmall);
        }

        Ok(Self { data })
    }

    pub fn is_idr(&self) -> bool {
        (self.data[0] & 0x1F) == 5
    }

    pub fn nri(&self) -> u8 {
        self.data[0] & Self::NRI_MASK
    }

    pub fn kind(&self) -> u8 {
        self.data[0] & Self::TYPE_MASK
    }

    pub fn into_inner(self) -> Bytes {
        self.data
    }
}

impl fmt::Debug for Nalu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Nalu").finish()
    }
}

impl AccessUnit {
    const MAX_ACCESS_UNIT_SIZE_BYTES: usize = 8 * 1024 * 1024;
    const MAX_NALUS_PER_ACCESS_UNIT: usize = 25;

    /// Deserializes an AVCC encoded access unit.
    ///
    /// # Errors
    ///
    /// This will return an error if it failed to parse the AVCC stream, or
    /// tried to parse an access unit larger than tolerated.
    pub fn deserialize_from_avcc(
        data: &mut Bytes,
        decoding_time: Timestamp,
        composition_time_offset: u32,
    ) -> Result<Self, AvccParseError> {
        let avcc = data.clone();

        let mut nalus = Vec::new();
        let mut total_au_size_bytes = 0;

        while data.has_remaining() {
            if nalus.len() >= Self::MAX_NALUS_PER_ACCESS_UNIT {
                return Err(AvccParseError::TooManyNalus);
            }

            if data.remaining() < 4 {
                return Err(AvccParseError::TooSmall);
            }
            let nalu_length_bytes: usize = data.get_u32() as usize;

            total_au_size_bytes += nalu_length_bytes;
            if total_au_size_bytes > Self::MAX_ACCESS_UNIT_SIZE_BYTES {
                return Err(AvccParseError::AccessUnitTooLarge);
            }

            if data.remaining() < nalu_length_bytes {
                return Err(AvccParseError::TooSmall);
            }
            nalus.push(Nalu::new(data.split_to(nalu_length_bytes))?);
        }

        if nalus.is_empty() {
            return Err(AvccParseError::TooSmall);
        }

        let is_idr = nalus.iter().any(Nalu::is_idr);

        Ok(Self {
            decoding_time,
            presentation_time: decoding_time + composition_time_offset,
            avcc,
            nalus: Arc::from(nalus),
            is_idr,
        })
    }

    pub fn into_avcc(self) -> Bytes {
        self.avcc
    }

    pub const fn as_avcc(&self) -> &Bytes {
        &self.avcc
    }

    pub fn into_nalus(self) -> Arc<[Nalu]> {
        self.nalus
    }

    pub const fn as_nalus(&self) -> &Arc<[Nalu]> {
        &self.nalus
    }

    pub const fn is_idr(&self) -> bool {
        self.is_idr
    }
}

impl super::Sample for AccessUnit {
    fn decoding_time(&self) -> Timestamp {
        self.decoding_time
    }

    fn presentation_time(&self) -> Timestamp {
        self.presentation_time
    }

    fn is_sync(&self) -> bool {
        self.is_idr()
    }

    fn into_mp4_payload(self) -> Bytes {
        self.as_avcc().clone()
    }
}

impl fmt::Debug for AccessUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessUnit")
            .field("decoding_time", &self.decoding_time)
            .field("presentation_time", &self.presentation_time)
            .field("nalus", &self.nalus)
            .field("is_idr", &self.is_idr)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Configuration {
    decoding_time: Timestamp,

    // We keep the RTMP Sequence header around so we don't have to
    // allocate to serialize it back in the case of an RTMP viewer.
    sequence_header: Bytes,

    profile_indication: u8,
    constraint_flags: u8,
    level_indication: u8,

    sps: Nalu,
    pps: Nalu,

    width_pixels: u16,
    height_pixels: u16,
}

impl Configuration {
    const DEFAULT_SPS: [u8; 25] = [
        0x67, 0x42, 0xc0, 0x28, 0xd9, 0x00, 0x78, 0x02, 0x27, 0xe5, 0x84, 0x00, 0x00, 0x03, 0x00,
        0x04, 0x00, 0x00, 0x03, 0x00, 0xf0, 0x3c, 0x60, 0xc9, 0x20,
    ];
    const DEFAULT_PPS: [u8; 4] = [0x08, 0x06, 0x07, 0x08];
    const DEFAULT_SEQUENCE_HEADER: [u8; 40] = [
        0x01,
        0x42,
        0xc0,
        0x28,
        3 | 0xFC,
        1 | 0xE0,
        0,
        25,
        0x67,
        0x42,
        0xc0,
        0x28,
        0xd9,
        0x00,
        0x78,
        0x02,
        0x27,
        0xe5,
        0x84,
        0x00,
        0x00,
        0x03,
        0x00,
        0x04,
        0x00,
        0x00,
        0x03,
        0x00,
        0xf0,
        0x3c,
        0x60,
        0xc9,
        0x20,
        1,
        0,
        4,
        0x08,
        0x06,
        0x07,
        0x08,
    ];

    /// Deserializes an AVC configuration from an `AVCDecoderConfigurationRecord`.
    ///
    /// # Errors
    ///
    /// This will return an error if it fails to parse the sequence header.
    pub fn deserialize_from_decoder_configuration_record(
        sequence_header: Bytes,
        decoding_time: Timestamp,
    ) -> Result<Self, ConfigurationError> {
        let mut data = sequence_header.clone();

        if data.remaining() < 6 {
            return Err(ConfigurationError::TooSmall);
        }

        data.advance(1);

        let profile_indication = data.get_u8();
        let constraint_flags = data.get_u8();
        let level_indication = data.get_u8();

        data.advance(1);

        {
            let number_of_sps = data.get_u8() & 0x1F;
            if number_of_sps != 1 {
                return Err(ConfigurationError::NonSingularSps);
            }
        }

        let sps = {
            if data.remaining() < 2 {
                return Err(ConfigurationError::TooSmall);
            }
            let sps_length_bytes: usize = data.get_u16().into();

            if data.remaining() < sps_length_bytes {
                return Err(ConfigurationError::TooSmall);
            }
            data.split_to(sps_length_bytes)
        };

        let (width_pixels, height_pixels) =
            sequence_parameter_set::deserialize_resolution(sps.clone())?;

        let sps = Nalu::new(sps)?;

        if !data.has_remaining() {
            return Err(ConfigurationError::TooSmall);
        }
        if data.get_u8() != 1 {
            return Err(ConfigurationError::NonSingularPps);
        }

        let pps = {
            if data.remaining() < 2 {
                return Err(ConfigurationError::TooSmall);
            }
            let pps_length_bytes: usize = data.get_u16().into();

            if data.remaining() < pps_length_bytes {
                return Err(ConfigurationError::TooSmall);
            }
            data.split_to(pps_length_bytes)
        };
        let pps = Nalu::new(pps)?;

        Ok(Self {
            decoding_time,
            sequence_header,
            profile_indication,
            constraint_flags,
            level_indication,
            sps,
            pps,
            width_pixels,
            height_pixels,
        })
    }

    pub const fn as_decoder_configuration_record(&self) -> &Bytes {
        &self.sequence_header
    }

    pub const fn get_sps(&self) -> &Nalu {
        &self.sps
    }

    pub const fn get_pps(&self) -> &Nalu {
        &self.pps
    }
}

impl super::TimingParameters for Configuration {
    fn decoding_time(&self) -> Timestamp {
        self.decoding_time
    }

    fn get_clock_rate_hertz(&self) -> u32 {
        CLOCK_RATE_HERTZ
    }
}

impl super::Configuration for Configuration {
    const DEBUG_NAME: &'static str = "AVC";

    const SDP_PAYLOAD_TYPE: u8 = 96;
    const SDP_ENCODING_NAME: &'static str = "H264";

    type Sample = AccessUnit;

    fn get_format_identifier(&self) -> impl fmt::Display {
        FormatIdentifier(self)
    }

    fn get_sdp_fmtp_parameters(&self) -> impl fmt::Display {
        FmtpParameters(self)
    }
}

impl super::VideoConfiguration for Configuration {
    fn get_width_pixels(&self) -> u16 {
        self.width_pixels
    }

    fn get_height_pixels(&self) -> u16 {
        self.height_pixels
    }
}

impl Default for Configuration {
    fn default() -> Self {
        // TODO: Should probably hardcode this.
        let (width_pixels, height_pixels) =
            sequence_parameter_set::deserialize_resolution(Bytes::from_static(&Self::DEFAULT_SPS))
                .unwrap();

        Self {
            decoding_time: Timestamp(0),
            sequence_header: Bytes::from_static(&Self::DEFAULT_SEQUENCE_HEADER),

            profile_indication: 0x42,
            constraint_flags: 0xc0,
            level_indication: 0x28,

            sps: Nalu::new(Bytes::from_static(&Self::DEFAULT_SPS))
                .expect("default SPS to be valid"),
            pps: Nalu::new(Bytes::from_static(&Self::DEFAULT_PPS))
                .expect("default PPS to be valid"),

            width_pixels,
            height_pixels,
        }
    }
}

pub struct FormatIdentifier<'a>(&'a Configuration);

impl fmt::Display for FormatIdentifier<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "avc1.{:02x}{:02x}{:02x}",
            self.0.profile_indication, self.0.constraint_flags, self.0.level_indication
        )?;

        Ok(())
    }
}

pub struct FmtpParameters<'a>(&'a Configuration);

impl fmt::Display for FmtpParameters<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "packetization-mode=1;sprop-parameter-sets={},{}",
            Base64Display::new(self.0.get_sps(), &STANDARD),
            Base64Display::new(self.0.get_pps(), &STANDARD),
        )
    }
}

impl Deref for Nalu {
    type Target = Bytes;

    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl fmt::Debug for Configuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Configuration")
            .field("decoding_time", &self.decoding_time)
            .field("profile_indication", &self.profile_indication)
            .field("constraint_flags", &self.constraint_flags)
            .field("level_indication", &self.level_indication)
            .field("width_pixels", &self.width_pixels)
            .field("height_pixels", &self.height_pixels)
            .finish_non_exhaustive()
    }
}

impl From<sequence_parameter_set::Error> for ConfigurationError {
    fn from(value: sequence_parameter_set::Error) -> Self {
        match value {
            sequence_parameter_set::Error::TooSmall => Self::TooSmall,
            sequence_parameter_set::Error::ResolutionTooLarge => Self::ResolutionTooLarge,
        }
    }
}

#[derive(Debug, Error)]
pub enum ConfigurationError {
    #[error("Sequence header was too small to parse")]
    TooSmall,

    #[error("Sequence header had a number of SPSs other than one")]
    NonSingularSps,

    #[error("Sequence header had a number of PPSs other than one")]
    NonSingularPps,

    #[error("Sequence header contained a SPS with a specified resolution larger than supported")]
    ResolutionTooLarge,

    #[error(transparent)]
    Nalu(#[from] NaluParseError),
}

#[derive(Debug, Error)]
pub enum AvccParseError {
    #[error("AVCC stream was too small to parse")]
    TooSmall,

    #[error("AVCC stream contained zero NALUs")]
    ZeroNalus,

    #[error("AVCC stream contained too many NALUs in a single access unit")]
    TooManyNalus,

    #[error("AVCC stream contained an access unit too large in total bytes")]
    AccessUnitTooLarge,

    #[error(transparent)]
    Nalu(#[from] NaluParseError),
}

#[derive(Debug, Error)]
pub enum NaluParseError {
    #[error("NALU was too small to parse")]
    TooSmall,
}
