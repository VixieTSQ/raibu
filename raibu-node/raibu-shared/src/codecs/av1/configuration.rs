use std::{fmt, io, sync::Arc};

use bytes::{Buf, Bytes};
use thiserror::Error;

use crate::{
    bit_stream::BitStream,
    codecs::av1::{Obu, ObuIter, ObuIterError, ObuType, TemporalUnit, CLOCK_RATE_HERTZ},
    convert::IntoUsize64Ext,
    time::Timestamp,
};

#[derive(Clone, PartialEq, Eq)]
pub struct Configuration {
    decoding_timestamp: Timestamp,
    data: Bytes,
    profile: Profile,
    level: Level,
    tier: bool,
    config_obus: Arc<[Obu]>,
    color_config: ColorConfig,
    max_frame_width: u16,
    max_frame_height: u16,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, PartialEq, Eq)]

struct ColorConfig {
    high_bit_depth: bool,
    twelve_bit: bool,
    monochrome: bool,

    chroma_sub_sampling: u8,

    color_primaries: ColorPrimaries,
    transfer_characteristics: TransferCharacteristics,
    matrix_coefficients: MatrixCoefficients,

    color_range: bool,
}

struct SequenceHeaderParseResult {
    color_config: ColorConfig,
    max_frame_width: u16,
    max_frame_height: u16,
}

impl Configuration {
    /// Parses an `AV1CodecConfigurationRecord` into a [`Configuration`].
    ///
    /// # Errors
    ///
    /// May return an `Err` if the configuration record is malformed.
    pub fn deserialize_from_configuration_record(
        decoding_timestamp: Timestamp,
        mut data: Bytes,
    ) -> Result<Self, Error> {
        let original = data.clone();

        if data.remaining() < 4 {
            return Err(Error::TooSmall);
        }

        {
            let first_byte = data.get_u8();
            if (first_byte & 0b1000_0000) == 0 {
                return Err(Error::MarkerBitUnset);
            }
            if (first_byte & 0b0111_1111) != 1 {
                return Err(Error::UnknownVersion);
            }
        }

        let (profile, level) = {
            let profile_byte = data.get_u8();

            (
                Profile::try_from(profile_byte >> 5)?,
                Level::try_from(profile_byte & 0b0001_1111)?,
            )
        };

        let (mut color_config, tier) = {
            let third_byte = data.get_u8();

            let tier = (third_byte & 0b1000_0000) != 0;

            (
                ColorConfig {
                    high_bit_depth: (third_byte & 0b0100_0000) != 0,
                    twelve_bit: (third_byte & 0b0010_0000) != 0,
                    monochrome: (third_byte & 0b0001_0000) != 0,
                    chroma_sub_sampling: third_byte & 0b0000_1111,

                    color_primaries: ColorPrimaries::Bt709,
                    transfer_characteristics: TransferCharacteristics::Bt709,
                    matrix_coefficients: MatrixCoefficients::Bt709,
                    color_range: false,
                },
                tier,
            )
        };

        data.advance(1);

        // TODO: No clue if defaulting to this is sane at all. We basically should never
        // get a configuration record without a sequence header I think, and the decoder
        // will see the real values when they get a sequence header anyways. Ugh, annoying.
        let mut max_frame_width = 1920;
        let mut max_frame_height = 1080;

        let mut config_obus = Vec::new();
        for result in ObuIter::new(&mut data) {
            let result = result?;

            if !matches!(result.obu_type, ObuType::SequenceHeader) {
                config_obus.push(result.whole_obu);

                continue;
            }

            {
                let result = Self::deserialize_sequence_header_payload(
                    BitStream::new(result.payload.reader()),
                    profile,
                    color_config,
                )?;

                color_config = result.color_config;
                max_frame_width = result.max_frame_width;
                max_frame_height = result.max_frame_height;
            }
        }

        Ok(Self {
            decoding_timestamp,
            data: original,
            profile,
            level,
            tier,
            config_obus: config_obus.into(),
            color_config,
            max_frame_width,
            max_frame_height,
        })
    }

    fn deserialize_sequence_header_payload(
        mut sequence_header_payload: BitStream<bytes::buf::Reader<Bytes>>,
        profile: Profile,
        mut color_config: ColorConfig,
    ) -> Result<SequenceHeaderParseResult, Error> {
        sequence_header_payload.read_n_bits(4)?;

        let reduced_still_picture_header = sequence_header_payload.read_n_bits(1)? != 0;
        if reduced_still_picture_header {
            sequence_header_payload.read_n_bits(5)?;
        } else {
            let is_timing_info_present = sequence_header_payload.read_n_bits(1)? != 0;
            let buffer_delay_length = if is_timing_info_present {
                sequence_header_payload.read_n_bits(32)?;
                sequence_header_payload.read_n_bits(32)?;

                {
                    let is_equal_picture_interval = sequence_header_payload.read_n_bits(1)? != 0;
                    if is_equal_picture_interval {
                        sequence_header_payload.read_uvlc()?;
                    }
                }

                {
                    let is_decoder_model_info_present =
                        sequence_header_payload.read_n_bits(1)? != 0;
                    if is_decoder_model_info_present {
                        let buffer_delay_length = sequence_header_payload.read_n_bits(5)?;
                        sequence_header_payload.read_n_bits(32)?;
                        sequence_header_payload.read_n_bits(5)?;
                        sequence_header_payload.read_n_bits(5)?;

                        Some(buffer_delay_length + 1)
                    } else {
                        None
                    }
                }
            } else {
                None
            };

            {
                let is_initial_display_delay_present = sequence_header_payload.read_n_bits(1)? != 0;

                let number_of_operating_points = sequence_header_payload.read_n_bits(5)? + 1;
                for _ in 0..number_of_operating_points {
                    sequence_header_payload.read_n_bits(12)?;

                    let level = sequence_header_payload.read_n_bits(5)?;
                    if level > 7 {
                        sequence_header_payload.read_n_bits(1)?;
                    }

                    if let Some(buffer_delay_length) = buffer_delay_length {
                        let is_decoder_model_present_for_this_op =
                            sequence_header_payload.read_n_bits(1)? != 0;
                        if is_decoder_model_present_for_this_op {
                            sequence_header_payload
                                .read_n_bits(buffer_delay_length.into_usize())?;
                            sequence_header_payload
                                .read_n_bits(buffer_delay_length.into_usize())?;
                            sequence_header_payload.read_n_bits(1)?;
                        }
                    }
                    if is_initial_display_delay_present {
                        let is_initial_display_delay_present_for_this_op =
                            sequence_header_payload.read_n_bits(1)? != 0;
                        if is_initial_display_delay_present_for_this_op {
                            sequence_header_payload.read_n_bits(4)?;
                        }
                    }
                }
            }
        }

        let frame_width_bits = sequence_header_payload.read_n_bits(4)? + 1;
        let frame_height_bits = sequence_header_payload.read_n_bits(4)? + 1;

        let Ok(max_frame_width) =
            u16::try_from(sequence_header_payload.read_n_bits(frame_width_bits.into_usize())? + 1)
        else {
            unreachable!();
        };
        let Ok(max_frame_height) =
            u16::try_from(sequence_header_payload.read_n_bits(frame_height_bits.into_usize())? + 1)
        else {
            unreachable!();
        };

        if !reduced_still_picture_header {
            let is_frame_id_numbers_present = sequence_header_payload.read_n_bits(1)? != 0;
            if is_frame_id_numbers_present {
                sequence_header_payload.read_n_bits(4)?;
                sequence_header_payload.read_n_bits(3)?;
            }
        }

        sequence_header_payload.read_n_bits(1)?;
        sequence_header_payload.read_n_bits(1)?;
        sequence_header_payload.read_n_bits(1)?;

        if !reduced_still_picture_header {
            sequence_header_payload.read_n_bits(1)?;
            sequence_header_payload.read_n_bits(1)?;
            sequence_header_payload.read_n_bits(1)?;
            sequence_header_payload.read_n_bits(1)?;

            let is_enable_order_hint = sequence_header_payload.read_n_bits(1)? != 0;
            if is_enable_order_hint {
                sequence_header_payload.read_n_bits(1)?;
                sequence_header_payload.read_n_bits(1)?;
            }

            let is_seq_choose_screen_contents_tools = sequence_header_payload.read_n_bits(1)? != 0;
            let seq_force_screen_contents_tools = if is_seq_choose_screen_contents_tools {
                2
            } else {
                sequence_header_payload.read_n_bits(1)?
            };

            if seq_force_screen_contents_tools > 0 {
                let is_seq_choose_integer_mv = sequence_header_payload.read_n_bits(1)? != 0;
                if !is_seq_choose_integer_mv {
                    sequence_header_payload.read_n_bits(1)?;
                }
            }

            if is_enable_order_hint {
                sequence_header_payload.read_n_bits(3)?;
            }
        }

        sequence_header_payload.read_n_bits(1)?;
        sequence_header_payload.read_n_bits(1)?;
        sequence_header_payload.read_n_bits(1)?;

        let high_bitdepth = sequence_header_payload.read_n_bits(1)? != 0;
        if high_bitdepth && profile == Profile::Professional {
            sequence_header_payload.read_n_bits(1)?;
        }

        if profile != Profile::High {
            sequence_header_payload.read_n_bits(1)?;
        }

        let is_color_description_present = sequence_header_payload.read_n_bits(1)? != 0;
        if is_color_description_present {
            color_config.color_primaries = ColorPrimaries::try_from(
                u8::try_from(sequence_header_payload.read_n_bits(8)?).unwrap(),
            )?;
            color_config.transfer_characteristics = TransferCharacteristics::try_from(
                u8::try_from(sequence_header_payload.read_n_bits(8)?).unwrap(),
            )?;
            color_config.matrix_coefficients = MatrixCoefficients::try_from(
                u8::try_from(sequence_header_payload.read_n_bits(8)?).unwrap(),
            )?;
        } else {
            color_config.color_primaries = ColorPrimaries::Unspecified;
            color_config.transfer_characteristics = TransferCharacteristics::Unspecified;
            color_config.matrix_coefficients = MatrixCoefficients::Unspecified;
        }

        if color_config.color_primaries == ColorPrimaries::Bt709
            && color_config.transfer_characteristics == TransferCharacteristics::Srgb
            && color_config.matrix_coefficients == MatrixCoefficients::Identity
        {
            color_config.color_range = true;
        } else {
            color_config.color_range = sequence_header_payload.read_n_bits(1)? != 0;
        }

        Ok(SequenceHeaderParseResult {
            color_config,
            max_frame_width,
            max_frame_height,
        })
    }

    const fn bit_depth(&self) -> u8 {
        if matches!(self.profile, Profile::Professional) && self.color_config.high_bit_depth {
            if self.color_config.twelve_bit {
                12
            } else {
                10
            }
        } else if self.color_config.high_bit_depth {
            10
        } else {
            8
        }
    }

    pub const fn get_profile(&self) -> Profile {
        self.profile
    }

    pub const fn get_level(&self) -> Level {
        self.level
    }

    pub const fn get_tier(&self) -> bool {
        self.tier
    }

    pub const fn as_configuration_record(&self) -> &Bytes {
        &self.data
    }

    pub fn into_inner(self) -> Bytes {
        self.data
    }

    pub const fn as_config_obus(&self) -> &Arc<[Obu]> {
        &self.config_obus
    }
}

impl super::super::TimingParameters for Configuration {
    fn decoding_time(&self) -> Timestamp {
        self.decoding_timestamp
    }

    fn get_clock_rate_hertz(&self) -> u32 {
        CLOCK_RATE_HERTZ
    }
}

impl super::super::Configuration for Configuration {
    const DEBUG_NAME: &'static str = "AV1";

    const SDP_PAYLOAD_TYPE: u8 = 99;
    const SDP_ENCODING_NAME: &'static str = "AV1";

    type Sample = TemporalUnit;

    fn get_format_identifier(&self) -> impl fmt::Display {
        FormatIdentifier(self)
    }

    fn get_sdp_fmtp_parameters(&self) -> impl fmt::Display {
        FmtpParameters(self)
    }
}

impl super::super::VideoConfiguration for Configuration {
    fn get_width_pixels(&self) -> u16 {
        self.max_frame_width
    }

    fn get_height_pixels(&self) -> u16 {
        self.max_frame_height
    }
}

pub struct FormatIdentifier<'a>(&'a Configuration);

impl fmt::Display for FormatIdentifier<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tier = if self.0.tier { "H" } else { "M" };

        write!(
            f,
            "av01.{}.{:02x}{tier}.{:02x}",
            u8::from(self.0.profile),
            u8::from(self.0.level),
            self.0.bit_depth(),
        )?;

        if self.0.color_config.monochrome
            || self.0.color_config.chroma_sub_sampling.wrapping_shr(1) != 0b1100
            || !matches!(self.0.color_config.color_primaries, ColorPrimaries::Bt709)
            || !matches!(
                self.0.color_config.transfer_characteristics,
                TransferCharacteristics::Bt709
            )
            || !matches!(
                self.0.color_config.matrix_coefficients,
                MatrixCoefficients::Bt709
            )
            || self.0.color_config.color_range
        {
            write!(
                f,
                ".{}.{:03b}.{:02x}.{:02x}.{:02x}.{}",
                u8::from(self.0.color_config.monochrome),
                self.0.color_config.chroma_sub_sampling.wrapping_shr(1),
                u8::from(self.0.color_config.color_primaries),
                u8::from(self.0.color_config.transfer_characteristics),
                u8::from(self.0.color_config.matrix_coefficients),
                u8::from(self.0.color_config.color_range)
            )?;
        }

        Ok(())
    }
}

pub struct FmtpParameters<'a>(&'a Configuration);

impl fmt::Display for FmtpParameters<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "profile={};level-idx={};tier={}",
            u8::from(self.0.get_profile()),
            u8::from(self.0.get_level()),
            u8::from(self.0.get_tier())
        )
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum ColorPrimaries {
    Bt709,
    #[default]
    Unspecified,
    Bt470M,
    Bt470BG,
    Bt601,
    Smpte240,
    GenericFilm,
    Bt2020,
    Xyz,
    Smpte431,
    Smpte432,
    Ebu3213,
}

impl From<ColorPrimaries> for u8 {
    fn from(value: ColorPrimaries) -> Self {
        match value {
            ColorPrimaries::Bt709 => 1,
            ColorPrimaries::Unspecified => 2,
            ColorPrimaries::Bt470M => 4,
            ColorPrimaries::Bt470BG => 5,
            ColorPrimaries::Bt601 => 6,
            ColorPrimaries::Smpte240 => 7,
            ColorPrimaries::GenericFilm => 8,
            ColorPrimaries::Bt2020 => 9,
            ColorPrimaries::Xyz => 10,
            ColorPrimaries::Smpte431 => 11,
            ColorPrimaries::Smpte432 => 12,
            ColorPrimaries::Ebu3213 => 22,
        }
    }
}

impl TryFrom<u8> for ColorPrimaries {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Bt709),
            2 => Ok(Self::Unspecified),
            4 => Ok(Self::Bt470M),
            5 => Ok(Self::Bt470BG),
            6 => Ok(Self::Bt601),
            7 => Ok(Self::Smpte240),
            8 => Ok(Self::GenericFilm),
            9 => Ok(Self::Bt2020),
            10 => Ok(Self::Xyz),
            11 => Ok(Self::Smpte431),
            12 => Ok(Self::Smpte432),
            22 => Ok(Self::Ebu3213),
            _ => Err(Error::UnknownColorPrimaries),
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum TransferCharacteristics {
    Bt709,
    #[default]
    Unspecified,
    Bt470M,
    Bt470BG,
    Bt601,
    Smpte240,
    Linear,
    Log100,
    Log100Sqrt10,
    Iec61966,
    Bt1361,
    Srgb,
    Bt2020Bit10,
    Bt2020Bit12,
    Smpte2084,
    Smpte428,
    Hlg,
}

impl From<TransferCharacteristics> for u8 {
    fn from(value: TransferCharacteristics) -> Self {
        match value {
            TransferCharacteristics::Bt709 => 1,
            TransferCharacteristics::Unspecified => 2,
            TransferCharacteristics::Bt470M => 4,
            TransferCharacteristics::Bt470BG => 5,
            TransferCharacteristics::Bt601 => 6,
            TransferCharacteristics::Smpte240 => 7,
            TransferCharacteristics::Linear => 8,
            TransferCharacteristics::Log100 => 9,
            TransferCharacteristics::Log100Sqrt10 => 10,
            TransferCharacteristics::Iec61966 => 11,
            TransferCharacteristics::Bt1361 => 12,
            TransferCharacteristics::Srgb => 13,
            TransferCharacteristics::Bt2020Bit10 => 14,
            TransferCharacteristics::Bt2020Bit12 => 15,
            TransferCharacteristics::Smpte2084 => 16,
            TransferCharacteristics::Smpte428 => 17,
            TransferCharacteristics::Hlg => 18,
        }
    }
}

impl TryFrom<u8> for TransferCharacteristics {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Bt709),
            2 => Ok(Self::Unspecified),
            4 => Ok(Self::Bt470M),
            5 => Ok(Self::Bt470BG),
            6 => Ok(Self::Bt601),
            7 => Ok(Self::Smpte240),
            8 => Ok(Self::Linear),
            9 => Ok(Self::Log100),
            10 => Ok(Self::Log100Sqrt10),
            11 => Ok(Self::Iec61966),
            12 => Ok(Self::Bt1361),
            13 => Ok(Self::Srgb),
            14 => Ok(Self::Bt2020Bit10),
            15 => Ok(Self::Bt2020Bit12),
            16 => Ok(Self::Smpte2084),
            17 => Ok(Self::Smpte428),
            18 => Ok(Self::Hlg),
            _ => Err(Error::UnknownTransferCharacteristics),
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum MatrixCoefficients {
    Identity,
    Bt709,
    #[default]
    Unspecified,
    Fcc,
    Bt470BG,
    Bt601,
    Smpte240,
    SmpteYcgco,
    Bt2020Ncl,
    Bt2020Cl,
    Smpte2085,
    ChromatNcl,
    ChromatCl,
    Ictcp,
}

impl From<MatrixCoefficients> for u8 {
    fn from(value: MatrixCoefficients) -> Self {
        match value {
            MatrixCoefficients::Identity => 0,
            MatrixCoefficients::Bt709 => 1,
            MatrixCoefficients::Unspecified => 2,
            MatrixCoefficients::Fcc => 4,
            MatrixCoefficients::Bt470BG => 5,
            MatrixCoefficients::Bt601 => 6,
            MatrixCoefficients::Smpte240 => 7,
            MatrixCoefficients::SmpteYcgco => 8,
            MatrixCoefficients::Bt2020Ncl => 9,
            MatrixCoefficients::Bt2020Cl => 10,
            MatrixCoefficients::Smpte2085 => 11,
            MatrixCoefficients::ChromatNcl => 12,
            MatrixCoefficients::ChromatCl => 13,
            MatrixCoefficients::Ictcp => 14,
        }
    }
}

impl TryFrom<u8> for MatrixCoefficients {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Identity),
            1 => Ok(Self::Bt709),
            2 => Ok(Self::Unspecified),
            4 => Ok(Self::Fcc),
            5 => Ok(Self::Bt470BG),
            6 => Ok(Self::Bt601),
            7 => Ok(Self::Smpte240),
            8 => Ok(Self::SmpteYcgco),
            9 => Ok(Self::Bt2020Ncl),
            10 => Ok(Self::Bt2020Cl),
            11 => Ok(Self::Smpte2085),
            12 => Ok(Self::ChromatNcl),
            13 => Ok(Self::ChromatCl),
            14 => Ok(Self::Ictcp),
            _ => Err(Error::UnknownMatrixCoefficients),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Main,
    High,
    Professional,
}

impl From<Profile> for u8 {
    fn from(value: Profile) -> Self {
        match value {
            Profile::Main => 0,
            Profile::High => 1,
            Profile::Professional => 2,
        }
    }
}

impl TryFrom<u8> for Profile {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Main),
            1 => Ok(Self::High),
            2 => Ok(Self::Professional),
            _ => Err(Error::UnknownProfile),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelX {
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelY {
    Zero,
    One,
    Two,
    Three,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Unconstrained,
    Id { x: LevelX, y: LevelY },
}

impl From<Level> for u8 {
    fn from(value: Level) -> Self {
        match value {
            Level::Unconstrained => 31,
            Level::Id { x, y } => {
                let y = match y {
                    LevelY::Zero => 0,
                    LevelY::One => 1,
                    LevelY::Two => 2,
                    LevelY::Three => 3,
                };

                let x = (match x {
                    LevelX::Two => 2,
                    LevelX::Three => 3,
                    LevelX::Four => 4,
                    LevelX::Five => 5,
                    LevelX::Six => 6,
                    LevelX::Seven => 7,
                } - 2)
                    << 2;

                y | x
            }
        }
    }
}

impl TryFrom<u8> for Level {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if value == 31 {
            return Ok(Self::Unconstrained);
        }

        let y = match value & 3 {
            0 => LevelY::Zero,
            1 => LevelY::One,
            2 => LevelY::Two,
            3 => LevelY::Three,
            _ => return Err(Error::UnknownLevel),
        };

        let x = match value >> 2 {
            0 => LevelX::Two,
            1 => LevelX::Three,
            2 => LevelX::Four,
            3 => LevelX::Five,
            4 => LevelX::Six,
            5 => LevelX::Seven,
            _ => return Err(Error::UnknownLevel),
        };

        Ok(Self::Id { x, y })
    }
}

impl fmt::Debug for Configuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Configuration")
            .field("decoding_timestamp", &self.decoding_timestamp)
            .field("profile", &self.profile)
            .field("level", &self.level)
            .field("tier", &self.tier)
            .field("config_obus", &self.config_obus)
            .field("color_config", &self.color_config)
            .field("max_frame_width", &self.max_frame_width)
            .field("max_frame_height", &self.max_frame_height)
            .finish_non_exhaustive()
    }
}

impl From<ObuIterError> for Error {
    fn from(value: ObuIterError) -> Self {
        match value {
            ObuIterError::TooSmall => Self::TooSmall,
            ObuIterError::NoSizeField => Self::NoSizeField,
        }
    }
}

impl From<io::Error> for Error {
    fn from(_: io::Error) -> Self {
        Self::TooSmall
    }
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("Configuration record was too small to parse")]
    TooSmall,
    #[error("Sequence header contained an unknown profile level")]
    UnknownLevel,
    #[error("Sequence header contained an unknown profile")]
    UnknownProfile,
    #[error("Sequence header contained an unknown color primaries ID")]
    UnknownColorPrimaries,
    #[error("Sequence header contained an unknown transfer characteristics ID")]
    UnknownTransferCharacteristics,
    #[error("Sequence header contained an unknown matrix coefficients ID")]
    UnknownMatrixCoefficients,
    #[error("Configuration record did not have it's marker bit set")]
    MarkerBitUnset,
    #[error("Configuration record was of an unknown version")]
    UnknownVersion,
    #[error("Configuration record contained an OBU without a size field")]
    NoSizeField,
}
