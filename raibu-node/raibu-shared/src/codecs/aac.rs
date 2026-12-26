use std::{fmt, ops::Deref};

use bytes::{Buf, Bytes};
use thiserror::Error;

use crate::time::Timestamp;

#[derive(Clone, PartialEq, Eq)]
pub struct Configuration {
    pub decoding_time: Timestamp,
    pub data: Bytes,
    audio_object_type: AudioObjectType,
    sample_rate: AudioSpecificConfigSampleRate,

    #[allow(clippy::struct_field_names)]
    channel_configuration: AudioSpecificChannelConfiguration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AudioObjectType {
    Null,
    AacMain,
    AacLc,
    AacSsr,
    AacLtp,
    AacScalable,
    TwinVq,
    Celp,
    Hvxc,
    Ttsi,
    MainSynthetic,
    WaveTableSynthesis,
    GeneralMidi,
    AlgorithmicSynthesisAndAudioFx,
    ErAacLc,
    ErAacLtp,
    ErAacScalable,
    ErTwinVq,
    ErBsac,
    ErAacLd,
    ErCelp,
    ErHvxc,
    ErHiln,
    ErParametric,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AudioSpecificConfigSampleRate {
    Hz96000,
    Hz88200,
    Hz64000,
    Hz48000,
    Hz44100,
    Hz32000,
    Hz24000,
    Hz22050,
    Hz16000,
    Hz12000,
    Hz11025,
    Hz8000,
    Hz7350,
    Custom(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AudioSpecificChannelConfiguration {
    One,
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
}

impl Configuration {
    /// Deserializes the AAC configuration from an `AudioSpecificConfig`.
    ///
    /// # Errors
    ///
    /// This will return an error if it fails to parse the `AudioSpecificConfig`.
    pub fn deserialize_from_audio_specific_config(
        mut data: Bytes,
        decoding_time: Timestamp,
    ) -> Result<Self, ConfigurationError> {
        let whole = data.clone();

        if data.remaining() < 2 {
            return Err(ConfigurationError::TooSmall);
        }

        let first_byte = data.get_u8();

        let audio_object_type = match first_byte >> 3 {
            0 => AudioObjectType::Null,
            1 => AudioObjectType::AacMain,
            2 => AudioObjectType::AacLc,
            3 => AudioObjectType::AacSsr,
            4 => AudioObjectType::AacLtp,
            6 => AudioObjectType::AacScalable,
            7 => AudioObjectType::TwinVq,
            8 => AudioObjectType::Celp,
            9 => AudioObjectType::Hvxc,
            12 => AudioObjectType::Ttsi,
            13 => AudioObjectType::MainSynthetic,
            14 => AudioObjectType::WaveTableSynthesis,
            15 => AudioObjectType::GeneralMidi,
            16 => AudioObjectType::AlgorithmicSynthesisAndAudioFx,
            17 => AudioObjectType::ErAacLc,
            19 => AudioObjectType::ErAacLtp,
            20 => AudioObjectType::ErAacScalable,
            21 => AudioObjectType::ErTwinVq,
            22 => AudioObjectType::ErBsac,
            23 => AudioObjectType::ErAacLd,
            24 => AudioObjectType::ErCelp,
            25 => AudioObjectType::ErHvxc,
            26 => AudioObjectType::ErHiln,
            27 => AudioObjectType::ErParametric,
            _ => return Err(ConfigurationError::InvalidAudioObjectType),
        };

        let second_byte = data.get_u8();

        let mut channel_configuration_id = (second_byte & 0b0111_1000) >> 3;

        let sample_rate_index =
            ((first_byte & 0b0000_0111) << 1) | ((second_byte & 0b1000_0000) >> 7);
        let sample_rate = match sample_rate_index {
            0x0 => AudioSpecificConfigSampleRate::Hz96000,
            0x1 => AudioSpecificConfigSampleRate::Hz88200,
            0x2 => AudioSpecificConfigSampleRate::Hz64000,
            0x3 => AudioSpecificConfigSampleRate::Hz48000,
            0x4 => AudioSpecificConfigSampleRate::Hz44100,
            0x5 => AudioSpecificConfigSampleRate::Hz32000,
            0x6 => AudioSpecificConfigSampleRate::Hz24000,
            0x7 => AudioSpecificConfigSampleRate::Hz22050,
            0x8 => AudioSpecificConfigSampleRate::Hz16000,
            0x9 => AudioSpecificConfigSampleRate::Hz12000,
            0xa => AudioSpecificConfigSampleRate::Hz11025,
            0xb => AudioSpecificConfigSampleRate::Hz8000,
            0xc => AudioSpecificConfigSampleRate::Hz7350,
            0xf => {
                if data.remaining() < 3 {
                    return Err(ConfigurationError::TooSmall);
                }

                let third_byte = data.get_u8();
                let fourth_byte = data.get_u8();
                let fifth_byte = data.get_u8();

                let sample_rate = (u32::from(second_byte & 0b0111_1111) << 17)
                    | (u32::from(third_byte) << 9)
                    | (u32::from(fourth_byte) << 1)
                    | (u32::from(fifth_byte & 0b1000_0000) >> 7);

                channel_configuration_id = (fifth_byte & 0b0111_1000) >> 3;

                AudioSpecificConfigSampleRate::Custom(sample_rate)
            }
            _ => return Err(ConfigurationError::InvalidSampleRateIndex),
        };

        let channel_configuration = match channel_configuration_id {
            0 => return Err(ConfigurationError::UnsupportedChannelConfigurationId),
            1 => AudioSpecificChannelConfiguration::One,
            2 => AudioSpecificChannelConfiguration::Two,
            3 => AudioSpecificChannelConfiguration::Three,
            4 => AudioSpecificChannelConfiguration::Four,
            5 => AudioSpecificChannelConfiguration::Five,
            6 => AudioSpecificChannelConfiguration::Six,
            7 => AudioSpecificChannelConfiguration::Seven,
            _ => return Err(ConfigurationError::InvalidChannelConfigurationId),
        };

        Ok(Self {
            decoding_time,
            sample_rate,
            audio_object_type,
            channel_configuration,
            data: whole,
        })
    }
}

impl super::TimingParameters for Configuration {
    fn decoding_time(&self) -> Timestamp {
        self.decoding_time
    }

    fn get_clock_rate_hertz(&self) -> u32 {
        self.sample_rate.into()
    }
}

impl super::Configuration for Configuration {
    const DEBUG_NAME: &'static str = "AAC";

    const SDP_PAYLOAD_TYPE: u8 = 97;
    const SDP_ENCODING_NAME: &'static str = "mpeg4-generic";

    type Sample = AccessUnit;

    fn get_format_identifier(&self) -> impl fmt::Display {
        FormatIdentifier(self)
    }

    fn get_sdp_fmtp_parameters(&self) -> impl fmt::Display {
        FmtpParameters(self)
    }
}

impl super::AudioConfiguration for Configuration {
    fn get_number_of_channels(&self) -> u8 {
        self.channel_configuration.get_number_of_channels()
    }
}

pub struct FmtpParameters<'a>(&'a Configuration);

impl fmt::Display for FmtpParameters<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "streamtype=5;profile-level-id=1;mode=AAC-hbr;sizeLength=13;indexLength=3;indexDeltaLength=3;config={:X}",
            self.0.data
        )
    }
}

impl From<AudioObjectType> for u8 {
    fn from(value: AudioObjectType) -> Self {
        match value {
            AudioObjectType::Null => 0,
            AudioObjectType::AacMain => 1,
            AudioObjectType::AacLc => 2,
            AudioObjectType::AacSsr => 3,
            AudioObjectType::AacLtp => 4,
            AudioObjectType::AacScalable => 6,
            AudioObjectType::TwinVq => 7,
            AudioObjectType::Celp => 8,
            AudioObjectType::Hvxc => 9,
            AudioObjectType::Ttsi => 12,
            AudioObjectType::MainSynthetic => 13,
            AudioObjectType::WaveTableSynthesis => 14,
            AudioObjectType::GeneralMidi => 15,
            AudioObjectType::AlgorithmicSynthesisAndAudioFx => 16,
            AudioObjectType::ErAacLc => 17,
            AudioObjectType::ErAacLtp => 19,
            AudioObjectType::ErAacScalable => 20,
            AudioObjectType::ErTwinVq => 21,
            AudioObjectType::ErBsac => 22,
            AudioObjectType::ErAacLd => 23,
            AudioObjectType::ErCelp => 24,
            AudioObjectType::ErHvxc => 25,
            AudioObjectType::ErHiln => 26,
            AudioObjectType::ErParametric => 27,
        }
    }
}

impl From<AudioSpecificConfigSampleRate> for u32 {
    fn from(val: AudioSpecificConfigSampleRate) -> Self {
        match val {
            AudioSpecificConfigSampleRate::Hz96000 => 96000,
            AudioSpecificConfigSampleRate::Hz88200 => 88200,
            AudioSpecificConfigSampleRate::Hz64000 => 64000,
            AudioSpecificConfigSampleRate::Hz48000 => 48000,
            AudioSpecificConfigSampleRate::Hz44100 => 44100,
            AudioSpecificConfigSampleRate::Hz32000 => 32000,
            AudioSpecificConfigSampleRate::Hz24000 => 24000,
            AudioSpecificConfigSampleRate::Hz22050 => 22050,
            AudioSpecificConfigSampleRate::Hz16000 => 16000,
            AudioSpecificConfigSampleRate::Hz12000 => 12000,
            AudioSpecificConfigSampleRate::Hz11025 => 11025,
            AudioSpecificConfigSampleRate::Hz8000 => 8000,
            AudioSpecificConfigSampleRate::Hz7350 => 7350,
            AudioSpecificConfigSampleRate::Custom(sample_rate) => sample_rate,
        }
    }
}

impl AudioSpecificChannelConfiguration {
    const fn get_number_of_channels(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
            Self::Five => 5,
            Self::Six => 6,
            Self::Seven => 8,
        }
    }
}

pub struct FormatIdentifier<'a>(&'a Configuration);

impl fmt::Display for FormatIdentifier<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let audio_object_type: u8 = self.0.audio_object_type.into();

        write!(f, "mp4a.40.{audio_object_type}")?;

        Ok(())
    }
}

impl fmt::Debug for Configuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Configuration")
            .field("decoding_time", &self.decoding_time)
            .field("audio_object_type", &self.audio_object_type)
            .field("sample_rate", &self.sample_rate)
            .field("channel_configuration", &self.channel_configuration)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct AccessUnit {
    decoding_time: Timestamp,
    access_unit: Bytes,
}

impl AccessUnit {
    const MAX_LENGTH_BYTES: usize = 0b1_1111_1111_1111;

    /// Gets the length in bytes of the access unit padded to the right
    /// with 3 bits.
    pub fn len_in_significant_bits(&self) -> u16 {
        let Ok(len) = u16::try_from(self.access_unit.len()) else {
            unreachable!();
        };

        len << 3
    }

    pub fn into_inner(self) -> Bytes {
        self.access_unit
    }

    /// Creates a new [`AccessUnit`] from audio `data` and `decoding_time`.
    ///
    /// # Errors
    ///
    /// This will return an [`AccessUnitError`] if the audio `data` is larger than
    /// [`Self::MAX_LENGTH_BYTES`];
    pub fn new(data: Bytes, decoding_time: Timestamp) -> Result<Self, AccessUnitError> {
        if data.len() > Self::MAX_LENGTH_BYTES {
            Err(AccessUnitError)
        } else {
            Ok(Self {
                access_unit: data,
                decoding_time,
            })
        }
    }

    pub const fn decoding_time(&self) -> Timestamp {
        self.decoding_time
    }
}

impl super::Sample for AccessUnit {
    fn decoding_time(&self) -> Timestamp {
        self.decoding_time
    }

    fn into_mp4_payload(self) -> Bytes {
        self.into_inner()
    }
}

impl Deref for AccessUnit {
    type Target = Bytes;

    fn deref(&self) -> &Self::Target {
        &self.access_unit
    }
}

impl fmt::Debug for AccessUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessUnit")
            .field("decoding_time", &self.decoding_time)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Error)]
#[error("AAC stream contained an access unit too large in total bytes")]
pub struct AccessUnitError;

#[derive(Debug, Error)]
pub enum ConfigurationError {
    #[error("AAC configuration was too small to parse")]
    TooSmall,

    #[error("AAC configuration contained an invalid AudioObjectType")]
    InvalidAudioObjectType,

    #[error("AAC configuration contained an invalid sample rate index")]
    InvalidSampleRateIndex,

    #[error("AAC configuration contained an invalid channel configuration ID")]
    InvalidChannelConfigurationId,

    #[error("AAC configuration contained a channel configuration ID indicating to parse the GASpecificConfig, which isn't yet supported")]
    UnsupportedChannelConfigurationId,
}
