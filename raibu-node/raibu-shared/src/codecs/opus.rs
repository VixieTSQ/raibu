use std::{fmt, sync::Arc};

use bytes::{Buf, Bytes};
use thiserror::Error;

use crate::time::Timestamp;

pub const EXTERIOR_CLOCK_RATE_HERTZ: u32 = 48000;

#[derive(Clone, PartialEq, Eq)]
pub struct OpusPackets {
    decoding_time: Timestamp,
    packets: Bytes,
}

impl OpusPackets {
    pub const fn new(data: Bytes, decoding_time: Timestamp) -> Self {
        Self {
            decoding_time,
            packets: data,
        }
    }

    pub fn into_inner(self) -> Bytes {
        self.packets
    }
}

impl super::Sample for OpusPackets {
    fn decoding_time(&self) -> Timestamp {
        self.decoding_time
    }

    fn into_mp4_payload(self) -> Bytes {
        self.packets
    }
}

impl fmt::Debug for OpusPackets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpusPackets")
            .field("decoding_time", &self.decoding_time)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Configuration {
    decoding_time: Timestamp,
    data: Bytes,
    channels: Channels,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Channels {
    Simple(MonoOrStereo),
    Vorbis {
        number_of_mono_streams: u8,
        number_of_stereo_streams: u8,
        channel_mappings: VorbisChannelMappings,
    },
    Arbitrary {
        number_of_mono_streams: u8,
        number_of_stereo_streams: u8,
        channel_mappings: Arc<[u8]>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MonoOrStereo {
    Mono,
    Stereo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum VorbisChannelMappings {
    Monomorphic {
        mono: u8,
    },
    Stereo {
        left: u8,
        right: u8,
    },
    LinearSurround {
        left: u8,
        center: u8,
        right: u8,
    },
    Quadraphonic {
        front_left: u8,
        front_right: u8,
        rear_left: u8,
        rear_right: u8,
    },
    FivePointSurround {
        front_left: u8,
        front_center: u8,
        front_right: u8,
        rear_left: u8,
        rear_right: u8,
    },
    FiveAndOnePointSurround {
        front_left: u8,
        front_center: u8,
        front_right: u8,
        rear_left: u8,
        rear_right: u8,
        lfe: u8,
    },
    SixAndOnePointSurround {
        front_left: u8,
        front_center: u8,
        front_right: u8,
        rear_left: u8,
        rear_right: u8,
        rear_center: u8,
        lfe: u8,
    },
    SevenAndOnePointSurround {
        front_left: u8,
        front_center: u8,
        front_right: u8,
        side_left: u8,
        side_right: u8,
        rear_left: u8,
        rear_right: u8,
        lfe: u8,
    },
}

impl Configuration {
    pub const CLOCK_RATE_HERTZ: u32 = 48000;

    const MAGIC_SIGNATURE: u64 = u64::from_be_bytes(*b"OpusHead");

    const DEFAULT_DATA: Bytes = Bytes::from_static(&[
        b'O', b'p', b'u', b's', b'H', b'e', b'a', b'd', 1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ]);

    /// Deserializes a RFC 7845 Opus ID header into a `Self`.
    ///
    /// # Errors
    ///
    /// This function may return an error if the `id_header` is invalid.
    pub fn deserialize(
        mut id_header: Bytes,
        decoding_time: Timestamp,
    ) -> Result<Self, ConfigurationError> {
        if id_header.remaining() == 0 {
            return Ok(Self::default());
        }

        if id_header.remaining() < 9 {
            return Err(ConfigurationError::TooSmall);
        }

        let original = id_header.clone();

        if id_header.get_u64() != Self::MAGIC_SIGNATURE {
            return Err(ConfigurationError::MismatchedMagicSignature);
        }

        let is_different_minor_version = {
            let version = id_header.get_u8();
            if (version & 0b1111_0000) != 0 {
                return Err(ConfigurationError::MismatchedVersion);
            }

            version != 1
        };

        let output_channel_count = id_header.get_u8();

        id_header.advance(2 + 4 + 2);

        let channels = match id_header.get_u8() {
            0 => Channels::Simple(match output_channel_count {
                1 => MonoOrStereo::Mono,
                2 => MonoOrStereo::Stereo,
                _ => return Err(ConfigurationError::InvalidNumberOfChannels),
            }),
            1 => {
                if (2 + usize::from(output_channel_count)) < id_header.remaining() {
                    return Err(ConfigurationError::TooSmall);
                }

                let stream_count = id_header.get_u8();
                let number_of_stereo_streams = id_header.get_u8();
                let Some(number_of_mono_streams) =
                    stream_count.checked_sub(number_of_stereo_streams)
                else {
                    return Err(ConfigurationError::InvalidNumberOfCoupledChannels);
                };

                let mut get_index = || {
                    let index = id_header.get_u8();

                    if index != u8::MAX && index > stream_count {
                        Err(ConfigurationError::InvalidChannelMappingIndex)
                    } else {
                        Ok(index)
                    }
                };

                let channel_mappings = match output_channel_count {
                    1 => VorbisChannelMappings::Monomorphic { mono: get_index()? },
                    2 => VorbisChannelMappings::Stereo {
                        left: get_index()?,
                        right: get_index()?,
                    },
                    3 => VorbisChannelMappings::LinearSurround {
                        left: get_index()?,
                        center: get_index()?,
                        right: get_index()?,
                    },
                    4 => VorbisChannelMappings::Quadraphonic {
                        front_left: get_index()?,
                        front_right: get_index()?,
                        rear_left: get_index()?,
                        rear_right: get_index()?,
                    },
                    5 => VorbisChannelMappings::FivePointSurround {
                        front_left: get_index()?,
                        front_center: get_index()?,
                        front_right: get_index()?,
                        rear_left: get_index()?,
                        rear_right: get_index()?,
                    },
                    6 => VorbisChannelMappings::FiveAndOnePointSurround {
                        front_left: get_index()?,
                        front_center: get_index()?,
                        front_right: get_index()?,
                        rear_left: get_index()?,
                        rear_right: get_index()?,
                        lfe: get_index()?,
                    },
                    7 => VorbisChannelMappings::SixAndOnePointSurround {
                        front_left: get_index()?,
                        front_center: get_index()?,
                        front_right: get_index()?,
                        rear_left: get_index()?,
                        rear_right: get_index()?,
                        rear_center: get_index()?,
                        lfe: get_index()?,
                    },
                    8 => VorbisChannelMappings::SevenAndOnePointSurround {
                        front_left: get_index()?,
                        front_center: get_index()?,
                        front_right: get_index()?,
                        side_left: get_index()?,
                        side_right: get_index()?,
                        rear_left: get_index()?,
                        rear_right: get_index()?,
                        lfe: get_index()?,
                    },
                    _ => return Err(ConfigurationError::InvalidNumberOfChannels),
                };

                Channels::Vorbis {
                    number_of_mono_streams,
                    number_of_stereo_streams,
                    channel_mappings,
                }
            }

            // 255 or other
            _ => {
                if (2 + usize::from(output_channel_count)) < id_header.remaining() {
                    return Err(ConfigurationError::TooSmall);
                }

                let stream_count = id_header.get_u8();
                let number_of_stereo_streams = id_header.get_u8();
                let Some(number_of_mono_streams) =
                    stream_count.checked_sub(number_of_stereo_streams)
                else {
                    return Err(ConfigurationError::InvalidNumberOfCoupledChannels);
                };

                let channel_mappings = (1..=output_channel_count)
                    .map(|_| {
                        let index = id_header.get_u8();

                        if index != u8::MAX && index > stream_count {
                            Err(ConfigurationError::InvalidChannelMappingIndex)
                        } else {
                            Ok(index)
                        }
                    })
                    .collect::<Result<_, _>>()?;

                Channels::Arbitrary {
                    number_of_mono_streams,
                    number_of_stereo_streams,
                    channel_mappings,
                }
            }
        };

        if !is_different_minor_version && id_header.has_remaining() {
            return Err(ConfigurationError::TooLarge);
        }

        if !matches!(channels, Channels::Simple(_)) {
            return Err(ConfigurationError::MultichannelUnsupported);
        }

        Ok(Self {
            data: original,
            decoding_time,
            channels,
        })
    }

    pub fn into_id_header(self) -> Bytes {
        self.data
    }

    pub const fn as_id_header(&self) -> &Bytes {
        &self.data
    }

    pub fn get_number_of_streams(&self) -> u8 {
        self.channels.get_number_of_streams()
    }
}

impl Default for Configuration {
    fn default() -> Self {
        Self {
            decoding_time: Timestamp::default(),
            data: Self::DEFAULT_DATA,

            // Well, which is it? Mono or stereo?
            channels: Channels::Simple(MonoOrStereo::Stereo),
        }
    }
}

impl super::TimingParameters for Configuration {
    fn decoding_time(&self) -> Timestamp {
        self.decoding_time
    }

    fn get_clock_rate_hertz(&self) -> u32 {
        Self::CLOCK_RATE_HERTZ
    }
}

impl super::Configuration for Configuration {
    const DEBUG_NAME: &'static str = "Opus";

    const SDP_PAYLOAD_TYPE: u8 = 98;
    const SDP_ENCODING_NAME: &'static str = "opus";

    type Sample = OpusPackets;

    fn get_format_identifier(&self) -> impl fmt::Display {
        FormatIdentifier
    }

    fn get_sdp_fmtp_parameters(&self) -> impl fmt::Display {
        FmtpParameters
    }
}

impl super::AudioConfiguration for Configuration {
    fn get_number_of_channels(&self) -> u8 {
        self.channels.get_number_of_channels()
    }
}

pub struct FormatIdentifier;

impl fmt::Display for FormatIdentifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Opus")
    }
}

pub struct FmtpParameters;

impl fmt::Display for FmtpParameters {
    fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
        Ok(())
    }
}

impl Channels {
    fn get_number_of_channels(&self) -> u8 {
        match self {
            Self::Simple(MonoOrStereo::Mono) => 1,
            Self::Simple(MonoOrStereo::Stereo) => 2,
            Self::Vorbis {
                channel_mappings, ..
            } => channel_mappings.get_number_of_channels(),
            Self::Arbitrary {
                channel_mappings, ..
            } => {
                let Ok(number_of_channels) = channel_mappings.len().try_into() else {
                    unreachable!();
                };

                number_of_channels
            }
        }
    }

    fn get_number_of_streams(&self) -> u8 {
        match self {
            Self::Simple(_) => 1,
            Self::Vorbis {
                number_of_mono_streams,
                number_of_stereo_streams,
                ..
            }
            | Self::Arbitrary {
                number_of_mono_streams,
                number_of_stereo_streams,
                ..
            } => {
                let Some(number_of_streams) =
                    number_of_mono_streams.checked_add(*number_of_stereo_streams)
                else {
                    unreachable!();
                };

                number_of_streams
            }
        }
    }
}

impl VorbisChannelMappings {
    const fn get_number_of_channels(&self) -> u8 {
        match self {
            Self::Monomorphic { .. } => 1,
            Self::Stereo { .. } => 2,
            Self::LinearSurround { .. } => 3,
            Self::Quadraphonic { .. } => 4,
            Self::FivePointSurround { .. } => 5,
            Self::FiveAndOnePointSurround { .. } => 6,
            Self::SixAndOnePointSurround { .. } => 7,
            Self::SevenAndOnePointSurround { .. } => 8,
        }
    }
}

impl fmt::Debug for Configuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Configuration")
            .field("decoding_time", &self.decoding_time)
            .field("channels", &self.channels)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Error)]
pub enum ConfigurationError {
    #[error("ID header was too small to parse")]
    TooSmall,

    #[error("ID header was larger than expected")]
    TooLarge,

    #[error("ID header had incorrect signature")]
    MismatchedMagicSignature,

    #[error("ID header is of an incompatible version")]
    MismatchedVersion,

    #[error("ID header has more output channels than supported for it's channel family")]
    InvalidNumberOfChannels,

    #[error("ID header has more coupled channels than mono channels")]
    InvalidNumberOfCoupledChannels,

    #[error("ID header has channel mapping to an invalid output channel")]
    InvalidChannelMappingIndex,

    #[error("ID header has multichannel setup, but this is not yet supported")]
    MultichannelUnsupported,
}
