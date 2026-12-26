use std::collections::HashMap;

use bytes::BytesMut;
use raibu_shared::codecs::four_cc;

use crate::amf;

/// The client or the server sends this message to send Metadata or any user data to the peer.
/// Metadata includes details about the data(audio, video etc.) like creation time, duration, theme and so on.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Data {
    pub video_width: Option<f64>,
    pub video_height: Option<f64>,
    pub video_codec_id: Option<VideoCodecId>,
    pub video_frame_rate: Option<f64>,
    pub video_bitrate_kbps: Option<f64>,
    pub audio_codec_id: Option<AudioCodecId>,
    pub audio_bitrate_kbps: Option<f64>,
    pub audio_sample_rate: Option<f64>,
    pub audio_channels: Option<f64>,
    pub audio_is_stereo: Option<bool>,
    pub encoder: Option<amf::String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VideoCodecId {
    Sorenson,
    Homebrew,
    Vp6,
    Vp6WithAlpha,
    Homebrew2,
    H264,
    Av1,
    Unknown(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum AudioCodecId {
    LinearPcmPlatformEndian,
    Adpcm,
    Mp3,
    LinearPcmLittleEndian,
    NellyMoser16khzMono,
    NellyMoser8khzMono,
    NellyMoser,
    Aac,
    Opus,
    Speex,
    Mp38Khz,
    DeviceSpecificSound,
    Unknown(f64),
}

impl Data {
    #[allow(clippy::cognitive_complexity)]
    pub(crate) fn deserialize(mut data: Vec<amf::Value>) -> Option<Self> {
        if data.len() < 3 {
            return None;
        }

        match data[0].assume_string() {
            Ok(id) if *id == "@setDataFrame".into() => (),
            _ => return None,
        }
        match data[1].assume_string() {
            Ok(id) if *id == "onMetaData".into() => (),
            _ => return None,
        }

        let amf::Value::Object(mut properties) = data.swap_remove(2) else {
            return None;
        };
        let mut data = Self::default();
        for (key, value) in properties.drain() {
            let key = &*key;
            if key == "width"
                && let amf::Value::Number(x) = value
            {
                data.video_width = Some(x);
            }
            if key == "height"
                && let amf::Value::Number(x) = value
            {
                data.video_height = Some(x);
            }
            if key == "videocodecid"
                && let amf::Value::Number(x) = value
            {
                data.video_codec_id = Some(VideoCodecId::deserialize(x));
            }

            if key == "videodatarate"
                && let amf::Value::Number(x) = value
            {
                data.video_bitrate_kbps = Some(x);
            }
            if key == "framerate"
                && let amf::Value::Number(x) = value
            {
                data.video_frame_rate = Some(x);
            }
            if key == "audiocodecid"
                && let amf::Value::Number(x) = value
            {
                data.audio_codec_id = Some(AudioCodecId::deserialize(x));
            }
            if key == "audiodatarate"
                && let amf::Value::Number(x) = value
            {
                data.audio_bitrate_kbps = Some(x);
            }
            if key == "audiosamplerate"
                && let amf::Value::Number(x) = value
            {
                data.audio_sample_rate = Some(x);
            }
            if key == "audiochannels"
                && let amf::Value::Number(x) = value
            {
                data.audio_channels = Some(x);
            }
            if key == "stereo"
                && let amf::Value::Boolean(x) = value
            {
                data.audio_is_stereo = Some(x);
            }
            if key == "encoder"
                && let amf::Value::String(x) = value
            {
                data.encoder = Some(x);
            }
        }

        Some(data)
    }

    pub fn apply_values(&mut self, other: Self) {
        if let Some(x) = other.video_width {
            self.video_width = Some(x);
        }
        if let Some(x) = other.video_height {
            self.video_height = Some(x);
        }
        if let Some(x) = other.video_codec_id {
            self.video_codec_id = Some(x);
        }
        if let Some(x) = other.video_frame_rate {
            self.video_frame_rate = Some(x);
        }
        if let Some(x) = other.video_bitrate_kbps {
            self.video_bitrate_kbps = Some(x);
        }
        if let Some(x) = other.audio_codec_id {
            self.audio_codec_id = Some(x);
        }
        if let Some(x) = other.audio_bitrate_kbps {
            self.audio_bitrate_kbps = Some(x);
        }
        if let Some(x) = other.audio_sample_rate {
            self.audio_sample_rate = Some(x);
        }
        if let Some(x) = other.audio_channels {
            self.audio_channels = Some(x);
        }
        if let Some(x) = other.audio_is_stereo {
            self.audio_is_stereo = Some(x);
        }
        if let Some(x) = other.encoder {
            self.encoder = Some(x);
        }
    }

    pub fn serialize(self, output: &mut BytesMut) {
        // What the fuck.
        // amf::Value::String("@setDataFrame".into()).serialize_as_amf0(output);
        amf::Value::String("onMetaData".into()).serialize_as_amf0(output);

        let mut properties = HashMap::new();

        if let Some(x) = self.video_width {
            properties.insert("width".into(), amf::Value::Number(x));
        }
        if let Some(x) = self.video_height {
            properties.insert("height".into(), amf::Value::Number(x));
        }
        if let Some(x) = self.video_codec_id {
            properties.insert("videocodecid".into(), amf::Value::Number(x.serialize()));
        }
        if let Some(x) = self.video_frame_rate {
            properties.insert("framerate".into(), amf::Value::Number(x));
        }
        if let Some(x) = self.video_bitrate_kbps {
            properties.insert("videodatarate".into(), amf::Value::Number(x));
        }
        if let Some(x) = self.audio_codec_id {
            properties.insert("audiocodecid".into(), amf::Value::Number(x.serialize()));
        }
        if let Some(x) = self.audio_bitrate_kbps {
            properties.insert("audiodatarate".into(), amf::Value::Number(x));
        }
        if let Some(x) = self.audio_sample_rate {
            properties.insert("audiosamplerate".into(), amf::Value::Number(x));
        }
        if let Some(x) = self.audio_channels {
            properties.insert("audiochannels".into(), amf::Value::Number(x));
        }
        if let Some(x) = self.audio_is_stereo {
            properties.insert("stereo".into(), amf::Value::Boolean(x));
        }
        if let Some(x) = self.encoder {
            properties.insert("encoder".into(), amf::Value::String(x));
        }

        amf::Value::Object(properties).serialize_as_amf0(output);
    }
}

impl VideoCodecId {
    const AV01_ASCII: f64 = 1_635_135_537.0;

    fn deserialize(value: f64) -> Self {
        if (value - 2.0).abs() < f64::EPSILON {
            Self::Sorenson
        } else if (value - 3.0).abs() < f64::EPSILON {
            Self::Homebrew
        } else if (value - 4.0).abs() < f64::EPSILON {
            Self::Vp6
        } else if (value - 5.0).abs() < f64::EPSILON {
            Self::Vp6WithAlpha
        } else if (value - 6.0).abs() < f64::EPSILON {
            Self::Homebrew2
        } else if (value - 7.0).abs() < f64::EPSILON {
            Self::H264
        } else if (value - Self::AV01_ASCII).abs() < f64::EPSILON {
            Self::Av1
        } else {
            Self::Unknown(value)
        }
    }

    const fn serialize(&self) -> f64 {
        match self {
            Self::Sorenson => 2.0,
            Self::Homebrew => 3.0,
            Self::Vp6 => 4.0,
            Self::Vp6WithAlpha => 5.0,
            Self::Homebrew2 => 6.0,
            Self::H264 => 7.0,
            Self::Av1 => Self::AV01_ASCII,
            Self::Unknown(id) => *id,
        }
    }
}

impl AudioCodecId {
    const MP4A_ASCII: u32 = four_cc(b"mp4a");
    const OPUS_ASCII: u32 = four_cc(b"Opus");

    fn deserialize(value: f64) -> Self {
        if value == 0.0 {
            Self::LinearPcmPlatformEndian
        } else if (value - 1.0).abs() < f64::EPSILON {
            Self::Adpcm
        } else if (value - 2.0).abs() < f64::EPSILON {
            Self::Mp3
        } else if (value - 3.0).abs() < f64::EPSILON {
            Self::LinearPcmLittleEndian
        } else if (value - 4.0).abs() < f64::EPSILON {
            Self::NellyMoser16khzMono
        } else if (value - 5.0).abs() < f64::EPSILON {
            Self::NellyMoser8khzMono
        } else if (value - 6.0).abs() < f64::EPSILON {
            Self::NellyMoser
        } else if (value - 10.0).abs() < f64::EPSILON
            || (value - f64::from(Self::MP4A_ASCII)).abs() < f64::EPSILON
        {
            Self::Aac
        } else if (value - f64::from(Self::OPUS_ASCII)).abs() < f64::EPSILON {
            Self::Opus
        } else if (value - 11.0).abs() < f64::EPSILON {
            Self::Speex
        } else if (value - 14.0).abs() < f64::EPSILON {
            Self::Mp38Khz
        } else if (value - 15.0).abs() < f64::EPSILON {
            Self::DeviceSpecificSound
        } else {
            Self::Unknown(value)
        }
    }

    fn serialize(&self) -> f64 {
        match self {
            Self::LinearPcmPlatformEndian => 0.0,
            Self::Adpcm => 1.0,
            Self::Mp3 => 2.0,
            Self::LinearPcmLittleEndian => 3.0,
            Self::NellyMoser16khzMono => 4.0,
            Self::NellyMoser8khzMono => 5.0,
            Self::NellyMoser => 6.0,
            Self::Aac => 10.0,
            Self::Opus => f64::from(Self::OPUS_ASCII),
            Self::Speex => 11.0,
            Self::Mp38Khz => 14.0,
            Self::DeviceSpecificSound => 15.0,
            Self::Unknown(id) => *id,
        }
    }
}
