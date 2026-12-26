use bytes::{Buf, BufMut, Bytes, BytesMut};
use raibu_shared::{
    codecs::{aac, four_cc, opus, Packet},
    convert::IntoUsize64Ext,
    time::Timestamp,
};
use thiserror::Error;

use super::RtmpMessageError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioPacket {
    Aac(Packet<aac::Configuration>),
    Opus(Packet<opus::Configuration>),
}

impl AudioPacket {
    pub fn decoding_time(&self) -> Timestamp {
        match self {
            Self::Aac(packet) => packet.decoding_time(),
            Self::Opus(packet) => packet.decoding_time(),
        }
    }
}

pub fn serialize_legacy_audio(packet: Packet<aac::Configuration>, output: &mut BytesMut) {
    match packet {
        Packet::Configuration(configuration) => {
            output.reserve(configuration.data.len().saturating_add(2));
            output.put_u8(0b1010_1111);
            output.put_u8(0);
            // TODO: I HATE THIS
            output.put(configuration.data);
        }
        Packet::Sample(access_unit) => {
            let data = access_unit.into_inner();

            output.reserve(data.len().saturating_add(2));
            output.put_u8(0b1010_1111);
            output.put_u8(1);
            // TODO: I HATE THIS
            output.put(data);
        }
    }
}

pub fn serialize_audio(packet: AudioPacket, output: &mut BytesMut) {
    match packet {
        AudioPacket::Aac(Packet::Configuration(configuration)) => {
            output.put_u8(9 << 4);
            output.put_u32(FourCC::AAC_FOUR_CC);

            output.put(configuration.data);
        }
        AudioPacket::Aac(Packet::Sample(access_unit)) => {
            output.put_u8((9 << 4) | 1);
            output.put_u32(FourCC::AAC_FOUR_CC);

            output.put(access_unit.into_inner());
        }
        AudioPacket::Opus(Packet::Configuration(configuration)) => {
            output.put_u8(9 << 4);
            output.put_u32(FourCC::OPUS_FOUR_CC);

            output.put(configuration.into_id_header());
        }
        AudioPacket::Opus(Packet::Sample(opus_packets)) => {
            output.put_u8((9 << 4) | 1);
            output.put_u32(FourCC::OPUS_FOUR_CC);

            output.put(opus_packets.into_inner());
        }
    }
    output.put_u8(9 << 4);
}

pub fn deserialize_audio(
    data: &mut Bytes,
    timestamp: Timestamp,
) -> Result<Option<AudioPacket>, RtmpMessageError> {
    if !data.has_remaining() {
        return Err(RtmpMessageError::AVMessageTooShort);
    }

    let first_byte = data.get_u8();

    let sound_format = SoundFormat::try_from(first_byte >> 4)?;

    Ok(match sound_format {
        SoundFormat::Aac => Some(deserialize_legacy_aac(data, timestamp)?),
        SoundFormat::ExHeader => {
            deserialize_ex_header((first_byte & 0b0000_1111).try_into()?, data, timestamp)?
        }
    })
}

fn deserialize_legacy_aac(data: &mut Bytes, timestamp: Timestamp) -> Result<AudioPacket, Error> {
    if !data.has_remaining() {
        return Err(Error::NotEnoughBytes);
    }

    Ok(AudioPacket::Aac(if data.get_u8() == 0 {
        Packet::Configuration(aac::Configuration::deserialize_from_audio_specific_config(
            data.clone(),
            timestamp,
        )?)
    } else {
        Packet::Sample(aac::AccessUnit::new(data.clone(), timestamp)?)
    }))
}

fn deserialize_ex_header(
    mut audio_packet_type: AudioPacketType,
    data: &mut Bytes,
    timestamp: Timestamp,
) -> Result<Option<AudioPacket>, Error> {
    loop {
        match audio_packet_type {
            AudioPacketType::SequenceStart
            | AudioPacketType::CodedFrames
            | AudioPacketType::SequenceEnd
            | AudioPacketType::MultichannelConfig => {
                let four_cc = FourCC::try_from(data.get_u32())?;

                break deserialize_ex_body(audio_packet_type, four_cc, data, timestamp);
            }
            AudioPacketType::Multitrack => return Err(Error::MultitrackIsUnsupported),
            AudioPacketType::ModEx => {
                let mod_ex_data_length_bytes = {
                    let mut mod_ex_data_length_bytes: u32 = u32::from(data.get_u8());

                    if mod_ex_data_length_bytes == u32::from(u8::MAX) {
                        mod_ex_data_length_bytes = u32::from(data.get_u16());
                    }

                    mod_ex_data_length_bytes + 1
                };

                let mut mod_ex_data = data.split_to(mod_ex_data_length_bytes.into_usize());

                let byte = data.get_u8();
                let mod_ex_type = ModExType::try_from(byte >> 4)?;
                audio_packet_type = AudioPacketType::try_from(byte & 0b0000_1111)?;

                match mod_ex_type {
                    ModExType::TimestampOffsetNano => {
                        if mod_ex_data.remaining() < 3 {
                            return Err(Error::ModExDataTooShort);
                        }

                        // TODO: Use this
                        let timestamp_offset_nanos = mod_ex_data.get_uint(3);
                        if timestamp_offset_nanos >= 1_000_000 {
                            return Err(Error::NanosecondOffsetOverflow);
                        }
                    }
                }
            }
        }
    }
}

fn deserialize_ex_body(
    audio_packet_type: AudioPacketType,
    four_cc: FourCC,
    data: &mut Bytes,
    timestamp: Timestamp,
) -> Result<Option<AudioPacket>, Error> {
    let result = match audio_packet_type {
        AudioPacketType::SequenceStart => match four_cc {
            FourCC::Aac => {
                let config = aac::Configuration::deserialize_from_audio_specific_config(
                    data.clone(),
                    timestamp,
                )?;
                data.clear();

                Some(AudioPacket::Aac(Packet::Configuration(config)))
            }
            FourCC::Opus => {
                let config = opus::Configuration::deserialize(data.clone(), timestamp)?;
                data.clear();

                Some(AudioPacket::Opus(Packet::Configuration(config)))
            }
        },
        AudioPacketType::CodedFrames => match four_cc {
            FourCC::Aac => {
                let access_unit = aac::AccessUnit::new(data.clone(), timestamp)?;
                data.clear();

                Some(AudioPacket::Aac(Packet::Sample(access_unit)))
            }
            FourCC::Opus => {
                let opus_packets = opus::OpusPackets::new(data.clone(), timestamp);
                data.clear();

                Some(AudioPacket::Opus(Packet::Sample(opus_packets)))
            }
        },
        AudioPacketType::MultichannelConfig => {
            // TODO: Pass this through if we can!

            // TODO: If the Opus sequence start payload is empty, use the
            // AudioPacketType.MultichannelConfig signal for channel
            // mapping when present; otherwise, default to mono/stereo mode.

            if data.remaining() < 2 {
                return Err(Error::NotEnoughBytes);
            }

            let audio_channel_order = AudioChannelOrder::try_from(data.get_u8())?;
            let channel_count = data.get_u8();

            match audio_channel_order {
                AudioChannelOrder::Unspecified => {}
                AudioChannelOrder::Native => {
                    if data.remaining() < 4 {
                        return Err(Error::NotEnoughBytes);
                    }
                    data.get_u32();
                }
                AudioChannelOrder::Custom => {
                    if data.remaining() < channel_count.into() {
                        return Err(Error::NotEnoughBytes);
                    }

                    data.advance(channel_count.into());
                }
            }

            None
        }
        AudioPacketType::SequenceEnd => None,
        AudioPacketType::Multitrack | AudioPacketType::ModEx => {
            return Err(Error::ExtraUnexpectedData);
        }
    };

    if data.has_remaining() {
        return Err(Error::ExtraUnexpectedData);
    }

    Ok(result)
}

enum SoundFormat {
    Aac,
    ExHeader,
}

impl TryFrom<u8> for SoundFormat {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 11 | 14 | 15 => Err(Error::UnsupportedCodec),
            9 => Ok(Self::ExHeader),
            10 => Ok(Self::Aac),
            other => Err(Error::UnknownSoundFormat(other)),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum AudioPacketType {
    SequenceStart,
    CodedFrames,
    SequenceEnd,
    MultichannelConfig,
    Multitrack,
    ModEx,
}

impl TryFrom<u8> for AudioPacketType {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::SequenceStart),
            1 => Ok(Self::CodedFrames),
            2 => Ok(Self::SequenceEnd),
            4 => Ok(Self::MultichannelConfig),
            5 => Ok(Self::Multitrack),
            7 => Ok(Self::ModEx),
            other => Err(Error::UnknownAudioPacketType(other)),
        }
    }
}

enum ModExType {
    TimestampOffsetNano,
}

impl TryFrom<u8> for ModExType {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::TimestampOffsetNano),
            other => Err(Error::UnknownModExType(other)),
        }
    }
}

#[derive(Clone, Copy)]
enum FourCC {
    Aac,
    Opus,
}

impl FourCC {
    const AAC_FOUR_CC: u32 = four_cc(b"mp4a");
    const OPUS_FOUR_CC: u32 = four_cc(b"Opus");
}

impl TryFrom<u32> for FourCC {
    type Error = Error;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            Self::AAC_FOUR_CC => Ok(Self::Aac),
            Self::OPUS_FOUR_CC => Ok(Self::Opus),
            _ => Err(Error::UnsupportedCodec),
        }
    }
}

enum AudioChannelOrder {
    Unspecified,
    Native,
    Custom,
}

impl TryFrom<u8> for AudioChannelOrder {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Unspecified),
            1 => Ok(Self::Native),
            2 => Ok(Self::Custom),
            _ => Err(Error::UnknownAudioChannelOrder(value)),
        }
    }
}

#[derive(Error, Debug)]
pub enum Error {
    #[error("There were not enough bytes to finish this message")]
    NotEnoughBytes,
    #[error("Encountered unknown audio packet type {0} while parsing audio message")]
    UnknownAudioPacketType(u8),
    #[error("Encountered unknown ModEx type {0} while parsing audio message")]
    UnknownModExType(u8),
    #[error("Encountered unknown sound format {0} while parsing audio message")]
    UnknownSoundFormat(u8),
    #[error("Encountered unknown audio channel order {0} while parsing audio message")]
    UnknownAudioChannelOrder(u8),
    #[error("Encountered unsupported codec while parsing audio message")]
    UnsupportedCodec,
    #[error("Encountered multitrack audio packet while parsing audio message")]
    MultitrackIsUnsupported,
    #[error(
        "Encountered a mod ex packet with data too short to parse while parsing audio message"
    )]
    ModExDataTooShort,
    #[error("Encountered nanosecond offset >= 1ms while parsing audio message")]
    NanosecondOffsetOverflow,
    #[error("Encountered unparsed data while parsing audio message")]
    ExtraUnexpectedData,
    #[error(transparent)]
    AacAccessUnit(#[from] aac::AccessUnitError),
    #[error(transparent)]
    AacConfigurationParse(#[from] aac::ConfigurationError),
    #[error(transparent)]
    OpusConfigurationParse(#[from] opus::ConfigurationError),
}
