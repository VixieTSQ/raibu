use bytes::{Buf, BufMut, Bytes, BytesMut};
use raibu_shared::{
    codecs::{av1, avc, four_cc, Packet, Sample},
    convert::IntoUsize64Ext,
    time::Timestamp,
};
use thiserror::Error;
use tracing::debug;

use crate::amf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VideoPacket {
    Avc(Packet<avc::Configuration>),
    Av1(Packet<av1::Configuration>),
}

impl VideoPacket {
    pub fn decoding_time(&self) -> Timestamp {
        match self {
            Self::Avc(packet) => packet.decoding_time(),
            Self::Av1(packet) => packet.decoding_time(),
        }
    }
}

/// Serializes the `packet` into a FLV video payload.
///
/// # Panics
///
/// Panics if any of the `packet`'s inner `nalus` has a length
/// bigger than [`u32::MAX`] bytes.
pub fn serialize_legacy_video(packet: Packet<avc::Configuration>, output: &mut BytesMut) {
    output.reserve(5);

    match &packet {
        Packet::Sample(access_unit) if !access_unit.is_sync() => {
            output.put_u8(0b0010_0111);
        }
        Packet::Configuration(_) | Packet::Sample(_) => {
            output.put_u8(0b0001_0111);
        }
    }

    match packet {
        Packet::Configuration(_) => output.put_u8(0),
        Packet::Sample(_) => output.put_u8(1),
    }

    let composition_time_offset = match &packet {
        Packet::Configuration(_) => 0_u32.to_be_bytes(),

        // TODO: Underflow?
        Packet::Sample(access_unit) => access_unit.composition_time_offset().to_be_bytes(),
    };
    output.put_slice(&composition_time_offset[1..]);

    match packet {
        Packet::Configuration(configuration) => {
            // TODO: I HATE THIS
            output.put(configuration.as_decoder_configuration_record().clone());
        }
        Packet::Sample(access_unit) => {
            // TODO: I HATE THIS
            output.put(access_unit.into_avcc());
        }
    }
}

pub fn serialize_video(packet: VideoPacket, output: &mut BytesMut) {
    match packet {
        VideoPacket::Avc(Packet::Configuration(configuration)) => {
            output.put_u8((1 << 7) | (1 << 4));
            output.put_u32(FourCC::AVC_FOUR_CC);

            output.copy_from_slice(configuration.as_decoder_configuration_record());
        }
        VideoPacket::Avc(Packet::Sample(access_unit)) => {
            let is_sync = if access_unit.is_sync() { 1 } else { 2 };

            let composition_time_offset = access_unit.composition_time_offset();

            if composition_time_offset == 0 {
                output.put_u8((1 << 7) | (is_sync << 4) | 3);
                output.put_u32(FourCC::AVC_FOUR_CC);
            } else {
                output.put_u8((1 << 7) | (is_sync << 4) | 1);
                output.put_u32(FourCC::AVC_FOUR_CC);

                // TODO: This is actually signed integer
                output.put_uint(composition_time_offset.into(), 3);
            }

            output.put(access_unit.into_avcc());
        }
        VideoPacket::Av1(Packet::Configuration(configuration)) => {
            output.put_u8((1 << 7) | (1 << 4));
            output.put_u32(FourCC::AV1_FOUR_CC);

            output.put(configuration.into_inner());
        }
        VideoPacket::Av1(Packet::Sample(temporal_unit)) => {
            let is_sync = if temporal_unit.is_sync() { 1 } else { 2 };

            output.put_u8((1 << 7) | (is_sync << 4) | 1);
            output.put_u32(FourCC::AV1_FOUR_CC);

            output.put(temporal_unit.into_inner());
        }
    }
}

pub fn deserialize_video(
    data: &mut Bytes,
    timestamp: Timestamp,
) -> Result<Option<VideoPacket>, Error> {
    if data.is_empty() {
        return Err(Error::NotEnoughBytes);
    }

    let first_byte = data.get_u8();

    let frame_type = VideoFrameType::try_from(first_byte >> 4)?;

    if frame_type.is_ex_video_header {
        let video_packet_type = VideoPacketType::try_from(first_byte & 0b1111)?;

        deserialize_ex_header(frame_type, video_packet_type, data, timestamp)
    } else {
        let video_codec_id = VideoCodecId::try_from(first_byte & 0b1111)?;
        if !matches!(video_codec_id, VideoCodecId::Avc) {
            return Err(Error::UnsupportedCodec);
        }

        if matches!(frame_type.kind, VideoFrameKind::Command) {
            Err(Error::VideoCommandIsUnsupported)
        } else {
            deserialize_legacy_avc(data, timestamp)
        }
    }
}

fn deserialize_legacy_avc(
    data: &mut Bytes,
    timestamp: Timestamp,
) -> Result<Option<VideoPacket>, Error> {
    if data.len() < 4 {
        return Err(Error::NotEnoughBytes);
    }

    let packet_type = AvcPacketType::try_from(data.get_u8())?;

    // TODO: This is actually signed
    let Ok(composition_time): Result<u32, _> = data.get_uint(3).try_into() else {
        unreachable!()
    };

    let packet = match packet_type {
        AvcPacketType::SequenceHeader => Some(Packet::Configuration(
            avc::Configuration::deserialize_from_decoder_configuration_record(
                data.clone(),
                timestamp,
            )?,
        )),
        AvcPacketType::Nalus => Some(Packet::Sample(avc::AccessUnit::deserialize_from_avcc(
            data,
            timestamp,
            composition_time,
        )?)),
        AvcPacketType::EndOfSequence => None,
    };

    Ok(packet.map(VideoPacket::Avc))
}

fn deserialize_ex_header(
    frame_type: VideoFrameType,
    mut video_packet_type: VideoPacketType,
    data: &mut Bytes,
    timestamp: Timestamp,
) -> Result<Option<VideoPacket>, Error> {
    loop {
        if matches!(frame_type.kind, VideoFrameKind::Command)
            && !matches!(video_packet_type, VideoPacketType::Metadata)
        {
            return Err(Error::VideoCommandIsUnsupported);
        }

        match video_packet_type {
            VideoPacketType::SequenceStart
            | VideoPacketType::CodedFrames
            | VideoPacketType::SequenceEnd
            | VideoPacketType::CodedFramesX
            | VideoPacketType::Metadata
            | VideoPacketType::Mpeg2TsSequenceStart => {
                let four_cc = FourCC::try_from(data.get_u32())?;

                break deserialize_ex_body(four_cc, video_packet_type, data, timestamp);
            }

            VideoPacketType::Multitrack => return Err(Error::MultitrackIsUnsupported),
            VideoPacketType::ModEx => {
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
                video_packet_type = VideoPacketType::try_from(byte & 0b0000_1111)?;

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
    four_cc: FourCC,
    video_packet_type: VideoPacketType,
    data: &mut Bytes,
    timestamp: Timestamp,
) -> Result<Option<VideoPacket>, Error> {
    let result = match video_packet_type {
        VideoPacketType::SequenceStart => match four_cc {
            FourCC::Avc => {
                let config = avc::Configuration::deserialize_from_decoder_configuration_record(
                    data.clone(),
                    timestamp,
                )?;
                data.clear();

                Some(VideoPacket::Avc(Packet::Configuration(config)))
            }
            FourCC::Av1 => {
                let config = av1::Configuration::deserialize_from_configuration_record(
                    timestamp,
                    data.clone(),
                )?;
                data.clear();

                Some(VideoPacket::Av1(Packet::Configuration(config)))
            }
        },
        VideoPacketType::CodedFrames => {
            match four_cc {
                FourCC::Avc => {
                    // TODO: This is actually signed
                    let Ok(composition_time): Result<u32, _> = data.get_uint(3).try_into() else {
                        unreachable!()
                    };

                    Some(VideoPacket::Avc(Packet::Sample(
                        avc::AccessUnit::deserialize_from_avcc(data, timestamp, composition_time)?,
                    )))
                }
                FourCC::Av1 => Some(VideoPacket::Av1(Packet::Sample(
                    av1::TemporalUnit::deserialize_from_bit_stream(timestamp, data)?,
                ))),
            }
        }
        VideoPacketType::SequenceEnd => None,
        VideoPacketType::CodedFramesX => match four_cc {
            FourCC::Avc => Some(VideoPacket::Avc(Packet::Sample(
                avc::AccessUnit::deserialize_from_avcc(data, timestamp, 0)?,
            ))),
            FourCC::Av1 => None,
        },
        VideoPacketType::Metadata => {
            // TODO: We should support this and actually pass
            // this info through.

            // TODO: Can't assume this is amf0. Apparently the object encoding is
            // signalled in the `connect` request.
            let metadata = crate::amf::amf0::Deserializer::deserialize(data)?;

            debug!("Got video metadata: {metadata:?}");

            None
        }
        VideoPacketType::Mpeg2TsSequenceStart => {
            return Err(Error::Mpeg2TsIsUnsupported);
        }
        VideoPacketType::ModEx | VideoPacketType::Multitrack => {
            return Err(Error::ExtraUnexpectedData);
        }
    };

    if data.has_remaining() {
        return Err(Error::ExtraUnexpectedData);
    }

    Ok(result)
}

#[derive(Clone, Copy)]
struct VideoFrameType {
    is_ex_video_header: bool,
    kind: VideoFrameKind,
}

#[derive(Clone, Copy)]
enum VideoFrameKind {
    KeyFrame,
    InterFrame,
    DisposableInterFrame,
    GeneratedKeyFrame,
    Command,
}

impl TryFrom<u8> for VideoFrameType {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        if (value & 0b1111_0000) != 0 {
            return Err(Error::UnknownVideoFrameType(value));
        }

        let is_ex_video_header = (value & 0b1000) == 0b1000;

        let kind = match value & 0b111 {
            1 => VideoFrameKind::KeyFrame,
            2 => VideoFrameKind::InterFrame,
            3 => VideoFrameKind::DisposableInterFrame,
            4 => VideoFrameKind::GeneratedKeyFrame,
            5 => VideoFrameKind::Command,
            _ => return Err(Error::UnknownVideoFrameType(value)),
        };

        Ok(Self {
            is_ex_video_header,
            kind,
        })
    }
}

#[derive(Clone, Copy)]
enum VideoCodecId {
    SorensonH263,
    Screen,
    On2VP6,
    On2VP6A,
    ScreenV2,
    Avc,
}

impl TryFrom<u8> for VideoCodecId {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            2 => Ok(Self::SorensonH263),
            3 => Ok(Self::Screen),
            4 => Ok(Self::On2VP6),
            5 => Ok(Self::On2VP6A),
            6 => Ok(Self::ScreenV2),
            7 => Ok(Self::Avc),
            other => Err(Error::UnknownAvcPacketType(other)),
        }
    }
}

#[derive(Clone, Copy)]
enum AvcPacketType {
    SequenceHeader,
    Nalus,
    EndOfSequence,
}

impl TryFrom<u8> for AvcPacketType {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::SequenceHeader),
            1 => Ok(Self::Nalus),
            2 => Ok(Self::EndOfSequence),
            other => Err(Error::UnknownAvcPacketType(other)),
        }
    }
}

#[derive(Clone, Copy)]
enum VideoPacketType {
    SequenceStart,
    CodedFrames,
    SequenceEnd,
    CodedFramesX,
    Metadata,
    Mpeg2TsSequenceStart,
    Multitrack,
    ModEx,
}

impl TryFrom<u8> for VideoPacketType {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::SequenceStart),
            1 => Ok(Self::CodedFrames),
            2 => Ok(Self::SequenceEnd),
            3 => Ok(Self::CodedFramesX),
            4 => Ok(Self::Metadata),
            5 => Ok(Self::Mpeg2TsSequenceStart),
            6 => Ok(Self::Multitrack),
            7 => Ok(Self::ModEx),

            other => Err(Error::UnknownVideoPacketType(other)),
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
    Avc,
    Av1,
}

impl FourCC {
    const AVC_FOUR_CC: u32 = four_cc(b"avc1");
    const AV1_FOUR_CC: u32 = four_cc(b"av01");
}

impl TryFrom<u32> for FourCC {
    type Error = Error;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            Self::AVC_FOUR_CC => Ok(Self::Avc),
            Self::AV1_FOUR_CC => Ok(Self::Av1),
            _ => Err(Error::UnsupportedCodec),
        }
    }
}

#[derive(Error, Debug)]
pub enum Error {
    #[error("There were not enough bytes to finish this message")]
    NotEnoughBytes,
    #[error("Encountered unknown video frame type while parsing video message")]
    UnknownVideoFrameType(u8),
    #[error("Encountered unknown video packet type while parsing video message")]
    UnknownVideoPacketType(u8),
    #[error("Encountered unknown AVC packet type while parsing video message")]
    UnknownAvcPacketType(u8),
    #[error("Encountered unknown ModEx type {0} while parsing video message")]
    UnknownModExType(u8),
    #[error("Encountered unsupported codec while parsing video message")]
    UnsupportedCodec,
    #[error("Encountered unsupported codec while parsing video message")]
    VideoCommandIsUnsupported,
    #[error("Encountered multitrack video packet while parsing video message")]
    MultitrackIsUnsupported,
    #[error("Encountered MPEG2-TS sequence header video packet while parsing video message")]
    Mpeg2TsIsUnsupported,
    #[error(
        "Encountered a mod ex packet with data too short to parse while parsing video message"
    )]
    ModExDataTooShort,
    #[error("Encountered nanosecond offset >= 1ms while parsing video message")]
    NanosecondOffsetOverflow,
    #[error("Encountered unparsed data while parsing video message")]
    ExtraUnexpectedData,
    #[error(transparent)]
    AvcConfigurationParse(#[from] avc::ConfigurationError),
    #[error(transparent)]
    AvccParse(#[from] avc::AvccParseError),
    #[error(transparent)]
    Av1ConfigurationParse(#[from] av1::ConfigurationError),
    #[error(transparent)]
    Av1Parse(#[from] av1::TemportalUnitError),
    #[error(transparent)]
    Amf(#[from] amf::Error),
}
