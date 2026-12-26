use std::collections::HashMap;

use bytes::BytesMut;
use thiserror::Error;

use crate::{amf, Amf};

use super::status_code::StatusCode;

/// Represents all possible command message that can be sent from client
/// to server.
#[derive(Debug)]
pub enum ClientCommandMessage {
    /// The client sends the connect command to the server to request
    /// connection to a server application instance.
    Connect {
        transaction_id: f64,
        /// The server application name the client is connected to.
        server_name: Option<amf::String>,

        /// Flash Player version of the client.
        flash_version: Option<amf::String>,

        /// The URL of the server application. It has the following format:
        /// protocol://servername:port/appName/appInstance
        server_url: Option<amf::String>,

        object_encoding: Option<Amf>,

        /// True if proxy is being used.
        fpad: Option<bool>,

        /// Indicates what audio codecs are supported by the client.
        audio_codecs: Option<AudioCodecs>,

        /// Indicates what video codecs are supported by the client.
        video_codecs: Option<VideoCodecs>,

        video_functions: Option<VideoFunction>,

        four_cc_list: Option<Vec<amf::String>>,

        video_four_cc_capabilities_map: Option<FourCcCapabilitiesMap>,
        audio_four_cc_capabilities_map: Option<FourCcCapabilitiesMap>,

        caps_ex: Option<CapsEx>,
    },

    /// The call method of the `NetConnection` object runs remote procedure
    /// calls (RPC) at the receiving end. The called RPC name is passed
    /// as a parameter to the call command.
    Call {
        /// The name of the remote procedure that is called.
        precedure_name: amf::String,

        transaction_id: f64,
        command_info: Option<HashMap<amf::String, amf::Value>>,
        optional_arguments: amf::Value,
    },

    /// The response to a `Call` command.
    CallResponse {
        result: Result<HashMap<amf::String, amf::Value>, HashMap<amf::String, amf::Value>>,
        transaction_id: f64,
        command_info: Option<HashMap<amf::String, amf::Value>>,
    },

    /// The client sends this command to the server to create a logical
    /// channel for message communication The publishing of audio, video,
    /// and metadata is carried out over stream channel created using the
    /// createStream command.
    CreateStream {
        command_info: Option<HashMap<amf::String, amf::Value>>,
        transaction_id: f64,
    },

    /// The client sends this command to the server to play a stream.
    /// A playlist can also be created using this command multiple
    /// times.
    ///
    /// If you want to create a dynamic playlist that switches among
    /// different live or recorded streams, call play more than once
    /// and pass false for reset each time. Conversely, if you want
    /// to play the specified stream immediately, clearing any other
    /// streams that are queued for play, pass true for reset.
    Play {
        stream_name: amf::String,
        start: StreamStartOffset,
        duration: StreamDuration,

        /// An optional Boolean value or number that specifies whether
        /// to flush any previous playlist.
        reset: bool,
    },

    /// Unlike the play command, play2 can switch to a different bit rate
    /// stream without changing the timeline of the content played.
    Play2(Play2Params),

    /// `NetStream` sends the deleteStream command when the `NetStream`
    /// object is getting destroyed.
    DeleteStream {
        /// The stream ID of the stream to be deleted.
        stream_id: f64,
    },
    CloseStream,

    /// `NetStream` sends the receiveAudio message to inform the server
    /// whether to send or not to send the audio to the client.
    ReceiveAudio(bool),

    /// `NetStream` sends the receiveVideo message to inform the server
    /// whether to send the video to the client or not.
    ReceiveVideo(bool),

    /// The client sends the publish command to publish a named stream
    /// to the server. Using this name, any client can play this
    /// stream and receive the published audio, video, and data messages.
    Publish {
        stream_name: amf::String,
        publish_type: PublishType,
    },

    /// The client sends the seek command to seek the offset (in
    /// milliseconds) within a media file or playlist.
    Seek {
        /// The number of milliseconds to seek into the playlist.
        milliseconds: f64,
    },

    /// The client sends the pause command to tell the server to pause
    /// or start playing.
    Pause {
        is_paused: bool,

        /// Number of milliseconds at which the the stream is paused or
        /// play resumed. This is the current stream time at the Client
        /// when stream was paused. When the playback is resumed, the
        /// server will only send messages with timestamps greater than
        /// this value.
        resume_time_milliseconds: u32,
    },
}

#[derive(Debug, Clone)]
pub enum ServerCommandMessage {
    ConnectResponse {
        transaction_id: f64,

        four_cc_list: Vec<amf::String>,

        video_four_cc_capabilities_map: FourCcCapabilitiesMap,
        audio_four_cc_capabilities_map: FourCcCapabilitiesMap,

        caps_ex: CapsEx,

        info: InfoObject,
    },

    /// The call method of the `NetConnection` object runs remote procedure
    /// calls (RPC) at the receiving end. The called RPC name is passed
    /// as a parameter to the call command.
    Call {
        /// The name of the remote procedure that is called.
        precedure_name: amf::String,

        transaction_id: f64,
        command_info: Option<HashMap<amf::String, amf::Value>>,
        optional_arguments: HashMap<amf::String, amf::Value>,
    },

    /// The response to a `Call` command.
    CallResponse {
        result: Result<HashMap<amf::String, amf::Value>, InfoObject>,
        transaction_id: f64,
        command_info: Option<HashMap<amf::String, amf::Value>>,
    },

    CreateStreamResponse {
        result: Result<f64, InfoObject>,
        transaction_id: f64,
    },

    OnStatusResponse(InfoObject),
}

#[derive(Debug, Clone)]
pub struct InfoObject {
    pub status_code: StatusCode,
    pub status_description: amf::String,
}

#[derive(Debug)]
pub enum StreamStartOffset {
    /// Means the subscriber first tries to play the live stream
    /// specified in the Stream Name field. If a live stream of that
    /// name is not found, it plays the recorded stream of the same name.
    /// If there is no recorded stream with that name, the subscriber waits
    /// for a new live stream with that name and plays it when available.
    LiveOrRecorded,

    /// Only the live stream specified in the Stream Name field is played.
    LiveOnly,

    /// A recorded stream specified in the Stream Name field is played
    /// beginning from the time specified in the Start field. If no
    /// recorded stream is found, the next item in the playlist is played.
    RecordedOnly { start_offset_seconds: u64 },
}

#[derive(Debug)]
pub struct Play2Params {
    pub stream_name: amf::String,
    pub start: StreamStartOffset,
    pub duration: StreamDuration,

    /// The name of the old stream or the stream to transition from.
    pub old_stream_name: Option<amf::String>,

    pub transition: Play2Transition,

    /// The absolute stream time at which the server switches between
    /// streams of different bitrates. There are two switching modes:
    /// fast switch and standard switch.
    ///
    /// ## Fast Switch
    ///
    /// In fast switch mode, server switches to the new stream
    /// without waiting to play the data in the buffer. Any data
    /// buffered from the old stream past the offset is flushed.
    ///
    /// When `switch_offset` is -1, the switch occurs at the first available
    /// keyframe after `x + 3`, where `x` is the current play time in
    /// seconds. Or if `switch_offset` is larger than the current play time,
    /// the switch occurs at the first available keyframe after `switch_offset`.
    ///
    /// ## Standard Switch
    ///
    /// If `switch_offset` is greater than the current play time and the
    /// buffer length in seconds combined, use the standard switch mode.
    ///
    /// In standard switch mode, the stream is switched when the end of
    /// the buffer is reached.
    pub switch_offset: f64,
}

#[derive(Debug)]
pub enum StreamDuration {
    /// Means a live stream is played until it is no longer available or
    /// a recorded stream is played until it ends.
    ToEnd,

    /// Play a live stream for the time period specified in the Duration
    /// field. After that it becomes available or plays a recorded stream
    /// for the time specified in the Duration field. (If a stream ends
    /// before the time specified in the Duration field, playback ends
    /// when the stream ends.). If 0, play a single frame.
    ToSeconds(u64),
}

#[derive(Debug)]
pub enum PublishType {
    /// The stream is published without recording.
    Live,

    /// The stream is both published and recorded.
    Recorded,

    /// The stream is both published and appended to a previously
    /// recorded stream of the same name. If there is no previously
    /// recorded stream, a new empty record is created just like
    /// [`PublishType::Recorded`].
    Append,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug)]
pub struct VideoFunction {
    pub frame_accurate_seeks: bool,
    pub hdr: bool,
    pub packet_type_metadata: bool,
    pub large_scale_tile: bool,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug)]
pub struct AudioCodecs {
    pub none: bool,
    pub adpcm: bool,
    pub mp3: bool,
    // intel: bool, // Not used.
    // unused: bool, // Not used.
    /// `NellyMoser` at 8kHz.
    pub nelly_moser_8khz: bool,

    /// `NellyMoser` at 5KHz, 11KHz, 22KHz, or 44KHz.
    pub nelly_moser: bool,

    pub g711a: bool, // Flash Media Server only.
    pub g711u: bool, // Flash Media Server only.

    /// `NellyMoser` at 16KHz.
    pub nelly_moser_16khz: bool,

    pub aac: bool,
    pub speex: bool,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug)]
pub struct VideoCodecs {
    // unused: bool, // Obsolete value.
    // jpeg: bool, // Obsolete value.
    pub sorenson_flash_video: bool,
    pub homebrew: bool,
    pub vp6: bool, // Flash 8+.
    pub vp6_alpha: bool,
    pub homebrew_v: bool, // Flash 8+.
    pub h264: bool,
}

#[derive(Debug)]
pub enum Play2Transition {
    /// Adds the stream to a playlist and begins playback
    /// with the first stream.
    Append,

    /// Builds a playlist without starting to play it from
    /// the first stream.
    AppendAndWait,

    /// Clears any previous play calls and plays the specified
    /// stream immediately.
    Reset,

    /// Requests data from the new connection starting from the
    /// point at which the previous connection ended.
    Resume,

    /// Stops playing the streams in a playlist.
    Stop,

    /// Replaces a content stream with a different content stream
    /// and maintains the rest of the playlist.
    Swap,

    /// Switches from playing one stream to another stream,
    /// typically with streams of the same content.
    Switch,
}

#[derive(Debug, Clone)]
pub struct FourCcCapabilitiesMap {
    pub glob: Option<FourCcCapabilities>,
    pub four_ccs: HashMap<u32, FourCcCapabilities>,
}

#[derive(Debug, Default, Clone)]
pub struct FourCcCapabilities {
    pub can_decode: bool,
    pub can_encode: bool,
    pub can_forward: bool,
}

#[derive(Debug, Clone, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct CapsEx {
    pub reconnect: bool,
    pub multitrack: bool,
    pub mod_ex: bool,
    pub timestamp_nano_offset: bool,
}

impl ClientCommandMessage {
    pub(crate) fn deserialize(data: &[amf::Value]) -> Result<Self, RtmpCommandMessageError> {
        let command_name = data
            .first()
            .ok_or(RtmpCommandMessageError::NotEnoughValues)?
            .assume_string()?;

        Ok(match &**command_name {
            "connect" => Self::deserialize_connect(data)?,
            "createStream" => Self::CreateStream {
                command_info: data
                    .get(2)
                    .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                    .assume_object()
                    .ok()
                    .cloned(),
                transaction_id: data
                    .get(1)
                    .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                    .assume_number()?,
            },
            "play" => Self::deserialize_play(data)?,
            "play2" => {
                let params = data
                    .get(3)
                    .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                    .assume_object()?;

                Self::Play2(Play2Params {
                    stream_name: params
                        .get(&"streamName".into())
                        .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                        .assume_string()?
                        .clone(),
                    start: StreamStartOffset::deserialize(
                        params
                            .get(&"start".into())
                            .unwrap_or(&amf::Value::Number(-2.0))
                            .assume_number()?,
                    ),
                    duration: StreamDuration::deserialize(
                        params
                            .get(&"duration".into())
                            .unwrap_or(&amf::Value::Number(-1.0))
                            .assume_number()?,
                    ),
                    old_stream_name: params
                        .get(&"oldStreamName".into())
                        .map(|v| v.assume_string())
                        .transpose()?
                        .cloned(),
                    transition: Play2Transition::deserialize(
                        params
                            .get(&"transition".into())
                            .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                            .assume_string()?,
                    )?,
                    switch_offset: params
                        .get(&"offset".into())
                        .unwrap_or(&amf::Value::Number(-1.0))
                        .assume_number()?,
                })
            }
            "deleteStream" => Self::DeleteStream {
                stream_id: data
                    .get(3)
                    .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                    .assume_number()?,
            },
            "receiveAudio" => Self::ReceiveAudio(
                data.get(3)
                    .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                    .assume_bool()?,
            ),
            "receiveVideo" => Self::ReceiveVideo(
                data.get(3)
                    .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                    .assume_bool()?,
            ),
            "publish" => Self::Publish {
                stream_name: data
                    .get(3)
                    .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                    .assume_string()?
                    .clone(),

                publish_type: PublishType::deserialize(
                    data.get(4)
                        .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                        .assume_string()?,
                )?,
            },
            "seek" => Self::Seek {
                milliseconds: data
                    .get(3)
                    .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                    .assume_number()?,
            },
            "pause" => Self::Pause {
                is_paused: data
                    .get(3)
                    .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                    .assume_bool()?,

                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                resume_time_milliseconds: data
                    .get(4)
                    .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                    .assume_number()? as u32,
            },
            "_result" | "_error" => {
                let command_info = data
                    .get(2)
                    .ok_or(RtmpCommandMessageError::NotEnoughValues)?;
                let command_info = if let Ok(info) = command_info.assume_object() {
                    Some(info.clone())
                } else {
                    command_info.assume_null()?;
                    None
                };

                Self::CallResponse {
                    result: if &**command_name == "_result" {
                        Ok(data
                            .get(3)
                            .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                            .assume_object()?
                            .clone())
                    } else if &**command_name == "_error" {
                        Err(data
                            .get(3)
                            .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                            .assume_object()?
                            .clone())
                    } else {
                        unreachable!()
                    },
                    transaction_id: data
                        .get(1)
                        .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                        .assume_number()?,
                    command_info,
                }
            }
            _ => {
                let command_info = data
                    .get(2)
                    .ok_or(RtmpCommandMessageError::NotEnoughValues)?;
                let command_info = if let Ok(info) = command_info.assume_object() {
                    Some(info.clone())
                } else {
                    command_info.assume_null()?;
                    None
                };

                Self::Call {
                    precedure_name: command_name.clone(),
                    transaction_id: data
                        .get(1)
                        .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                        .assume_number()?,
                    command_info,
                    optional_arguments: data
                        .get(3)
                        .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                        .clone(),
                }
            }
        })
    }

    fn deserialize_play(data: &[amf::Value]) -> Result<Self, RtmpCommandMessageError> {
        let stream_name = data
            .get(3)
            .ok_or(RtmpCommandMessageError::NotEnoughValues)?
            .assume_string()?
            .clone();

        let mut data: Vec<_> = data[4..].iter().rev().collect();

        let mut start = None;
        let mut duration = None;
        let mut reset = None;
        while let Some(value) = data.pop() {
            match value {
                amf::Value::Boolean(reset_value) => {
                    if reset.is_none() {
                        reset = Some(*reset_value);
                    }
                }
                amf::Value::Number(number) => {
                    if start.is_none() {
                        start = Some(*number);
                    } else if duration.is_none() {
                        duration = Some(*number);
                        continue;
                    } else if reset.is_none() {
                        reset = Some((number - 0.0).abs() > f64::EPSILON);
                        continue;
                    }
                }
                _ => Err(crate::amf::Error::WrongValueType)?,
            }

            if start.is_some() && duration.is_some() && reset.is_some() {
                break;
            }
        }

        Ok(Self::Play {
            stream_name,
            start: StreamStartOffset::deserialize(start.unwrap_or(-2.0)),
            duration: StreamDuration::deserialize(duration.unwrap_or(-1.0)),
            reset: reset.unwrap_or(false),
        })
    }

    fn deserialize_connect(data: &[amf::Value]) -> Result<Self, RtmpCommandMessageError> {
        {
            let transaction_id = data
                .get(1)
                .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                .assume_number()?;

            let params = data
                .get(2)
                .ok_or(RtmpCommandMessageError::NotEnoughValues)?
                .assume_object()?;

            Ok(Self::Connect {
                transaction_id,
                server_name: params
                    .get(&"app".into())
                    .map(|v| v.assume_string())
                    .transpose()?
                    .cloned(),
                flash_version: params
                    .get(&"flashVer".into())
                    .map(|v| v.assume_string())
                    .transpose()?
                    .cloned(),
                server_url: params
                    .get(&"tcUrl".into())
                    .map(|v| v.assume_string())
                    .transpose()?
                    .cloned(),
                fpad: params
                    .get(&"fpad".into())
                    .map(amf::Value::assume_bool)
                    .transpose()?,
                object_encoding: params
                    .get(&"objectEncoding".into())
                    .map(amf::Value::assume_number)
                    .transpose()?
                    .map(|v| {
                        if v == 0.0 {
                            Ok(Amf::Amf0)
                        } else if (v - 3.0).abs() < f64::EPSILON {
                            Ok(Amf::Amf3)
                        } else {
                            Err(RtmpCommandMessageError::InvalidObjectEncoding)
                        }
                    })
                    .transpose()?,
                audio_codecs: params
                    .get(&"audioCodecs".into())
                    .map(amf::Value::assume_number)
                    .transpose()?
                    .map(AudioCodecs::deserialize),
                video_codecs: params
                    .get(&"videoCodecs".into())
                    .map(amf::Value::assume_number)
                    .transpose()?
                    .map(VideoCodecs::deserialize),
                video_functions: params
                    .get(&"videoFunction".into())
                    .map(amf::Value::assume_number)
                    .transpose()?
                    .map(VideoFunction::deserialize),
                four_cc_list: params
                    .get(&"fourCcList".into())
                    .map(amf::Value::assume_object)
                    .transpose()?
                    .map(|obj| {
                        obj.values()
                            .map(|codec| {
                                Ok::<_, RtmpCommandMessageError>(codec.assume_string()?.clone())
                            })
                            .collect()
                    })
                    .transpose()?,
                video_four_cc_capabilities_map: params
                    .get(&"videoFourCcInfoMap".into())
                    .map(amf::Value::assume_object)
                    .transpose()?
                    .map(FourCcCapabilitiesMap::deserialize)
                    .transpose()?,
                audio_four_cc_capabilities_map: params
                    .get(&"audioFourCcInfoMap".into())
                    .map(amf::Value::assume_object)
                    .transpose()?
                    .map(FourCcCapabilitiesMap::deserialize)
                    .transpose()?,
                caps_ex: params
                    .get(&"capsEx".into())
                    .map(amf::Value::assume_number)
                    .transpose()?
                    .map(CapsEx::from),
            })
        }
    }
}

impl ServerCommandMessage {
    /// Serializes the `ServerCommandMessage` into `output`.
    ///
    /// # Panics
    ///
    /// Panics if self contains a [`amf::Value::Dictionary`] or [`amf::Value::Vector`].
    /// Panics if self contains a string longer than [`u32::MAX`].
    pub(crate) fn serialize(self, output: &mut BytesMut) {
        match self {
            Self::ConnectResponse {
                transaction_id,
                info,
                four_cc_list,
                video_four_cc_capabilities_map,
                audio_four_cc_capabilities_map,
                caps_ex,
            } => {
                amf::Value::String(
                    match info.status_code.level() {
                        super::status_code::Level::Status => "_result",
                        super::status_code::Level::Error => "_error",
                    }
                    .into(),
                )
                .serialize_as_amf0(output);
                amf::Value::Number(transaction_id).serialize_as_amf0(output);
                amf::Value::Object(HashMap::from([
                    // NOTE: I have no clue what the significance of these values are.
                    // I just saw other implementations use these.
                    ("fmsVer".into(), amf::Value::String("FMS/3,0,1,1233".into())),
                    ("capabilities".into(), amf::Value::Number(31.0)),
                    (
                        "fourCcList".into(),
                        amf::Value::Object(
                            four_cc_list
                                .into_iter()
                                .enumerate()
                                .map(|(index, four_cc)| {
                                    (index.to_string().into(), amf::Value::String(four_cc))
                                })
                                .collect::<HashMap<_, _>>(),
                        ),
                    ),
                    (
                        "videoFourCcInfoMap".into(),
                        amf::Value::Object(video_four_cc_capabilities_map.serialize()),
                    ),
                    (
                        "audioFourCcInfoMap".into(),
                        amf::Value::Object(audio_four_cc_capabilities_map.serialize()),
                    ),
                    ("capsEx".into(), amf::Value::Number(caps_ex.into())),
                ]))
                .serialize_as_amf0(output);
                amf::Value::Object(HashMap::from([
                    (
                        "level".into(),
                        amf::Value::String(info.status_code.level().serialize()),
                    ),
                    ("code".into(), amf::Value::String(info.status_code.code())),
                    (
                        "description".into(),
                        amf::Value::String(info.status_description),
                    ),
                ]))
                // This is okay because of the function's panic safety contract.
                .serialize_as_amf0(output);
            }
            Self::Call {
                precedure_name,
                transaction_id,
                command_info,
                optional_arguments,
            } => {
                // This is okay because of the function's panic safety contract.
                amf::Value::String(precedure_name).serialize_as_amf0(output);
                amf::Value::Number(transaction_id).serialize_as_amf0(output);
                command_info
                    .map_or_else(|| amf::Value::Null, amf::Value::Object)
                    // This is okay because of the function's panic safety contract.
                    .serialize_as_amf0(output);
                // This is okay because of the function's panic safety contract.
                amf::Value::Object(optional_arguments).serialize_as_amf0(output);
            }
            Self::CallResponse {
                result,
                transaction_id,
                command_info,
            } => {
                let response = match result {
                    Ok(object) => {
                        amf::Value::String("_result".into()).serialize_as_amf0(output);
                        object
                    }
                    Err(info) => {
                        amf::Value::String("_error".into()).serialize_as_amf0(output);
                        HashMap::from([
                            (
                                "level".into(),
                                amf::Value::String(info.status_code.level().serialize()),
                            ),
                            ("code".into(), amf::Value::String(info.status_code.code())),
                            (
                                "description".into(),
                                amf::Value::String(info.status_description),
                            ),
                        ])
                    }
                };

                amf::Value::Number(transaction_id).serialize_as_amf0(output);
                // This is okay because of the function's panic safety contract.
                command_info
                    .map_or_else(|| amf::Value::Null, amf::Value::Object)
                    .serialize_as_amf0(output);
                // This is okay because of the function's panic safety contract.
                amf::Value::Object(response).serialize_as_amf0(output);
            }
            Self::CreateStreamResponse {
                transaction_id,
                result,
            } => {
                match result {
                    Ok(_) => amf::Value::String("_result".into()).serialize_as_amf0(output),
                    Err(_) => amf::Value::String("_error".into()).serialize_as_amf0(output),
                }
                amf::Value::Number(transaction_id).serialize_as_amf0(output);
                amf::Value::Null.serialize_as_amf0(output);
                match result {
                    Ok(id) => amf::Value::Number(id).serialize_as_amf0(output),
                    Err(info) => amf::Value::Object(HashMap::from([
                        (
                            "level".into(),
                            amf::Value::String(info.status_code.level().serialize()),
                        ),
                        ("code".into(), amf::Value::String(info.status_code.code())),
                        (
                            "description".into(),
                            amf::Value::String(info.status_description),
                        ),
                    ]))
                    // This is okay because of the function's panic safety contract.
                    .serialize_as_amf0(output),
                }
            }
            Self::OnStatusResponse(info) => {
                amf::Value::String("onStatus".into()).serialize_as_amf0(output);
                amf::Value::Number(0.0).serialize_as_amf0(output);
                amf::Value::Null.serialize_as_amf0(output);
                amf::Value::Object(HashMap::from([
                    (
                        "level".into(),
                        amf::Value::String(info.status_code.level().serialize()),
                    ),
                    ("code".into(), amf::Value::String(info.status_code.code())),
                    (
                        "description".into(),
                        amf::Value::String(info.status_description),
                    ),
                ]))
                // This is okay because of the function's panic safety contract.
                .serialize_as_amf0(output);
            }
        }
    }
}

impl AudioCodecs {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    const fn deserialize(flags: f64) -> Self {
        let flags = flags as u32;

        Self {
            none: flags & 0x01 != 0,
            adpcm: flags & 0x02 != 0,
            mp3: flags & 0x04 != 0,
            nelly_moser_8khz: flags & 0x20 != 0,
            nelly_moser: flags & 0x40 != 0,
            g711a: flags & 0x80 != 0,
            g711u: flags & 0x100 != 0,
            nelly_moser_16khz: flags & 0x200 != 0,
            aac: flags & 0x400 != 0,
            speex: flags & 0x800 != 0,
        }
    }
}

impl VideoCodecs {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    const fn deserialize(flags: f64) -> Self {
        let flags = flags as u32;

        Self {
            sorenson_flash_video: flags & 0x04 != 0,
            homebrew: flags & 0x08 != 0,
            vp6: flags & 0x10 != 0,
            vp6_alpha: flags & 0x20 != 0,
            homebrew_v: flags & 0x40 != 0,
            h264: flags & 0x80 != 0,
        }
    }
}

impl VideoFunction {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    const fn deserialize(flags: f64) -> Self {
        let flags = flags as u32;

        Self {
            frame_accurate_seeks: flags & 0x01 != 0,
            hdr: flags & 0x02 != 0,
            packet_type_metadata: flags & 0x04 != 0,
            large_scale_tile: flags & 0x08 != 0,
        }
    }
}

impl StreamStartOffset {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn deserialize(offset: f64) -> Self {
        if (offset - -2.0).abs() < f64::EPSILON {
            Self::LiveOrRecorded
        } else if (offset - -1.0).abs() < f64::EPSILON {
            Self::LiveOnly
        } else if offset.is_sign_positive() || offset == -0.0 {
            Self::RecordedOnly {
                start_offset_seconds: offset as u64,
            }
        } else {
            Self::LiveOrRecorded
        }
    }
}

impl StreamDuration {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn deserialize(duration: f64) -> Self {
        if duration.is_sign_negative() && duration != -0.0 {
            Self::ToEnd
        } else {
            Self::ToSeconds(duration as u64)
        }
    }
}

impl Play2Transition {
    fn deserialize(name: &str) -> Result<Self, RtmpCommandMessageError> {
        match name {
            "append" => Ok(Self::Append),
            "appendAndWait" => Ok(Self::AppendAndWait),
            "reset" => Ok(Self::Reset),
            "resume" => Ok(Self::Resume),
            "stop" => Ok(Self::Stop),
            "swap" => Ok(Self::Swap),
            "switch" => Ok(Self::Switch),
            _ => Err(RtmpCommandMessageError::InvalidPlay2Transition),
        }
    }
}

impl PublishType {
    fn deserialize(value: &amf::String) -> Result<Self, RtmpCommandMessageError> {
        match &**value {
            "live" => Ok(Self::Live),
            "record" => Ok(Self::Recorded),
            "append" => Ok(Self::Append),
            _ => Err(RtmpCommandMessageError::InvalidPublishType),
        }
    }
}

impl From<FourCcCapabilities> for f64 {
    fn from(value: FourCcCapabilities) -> Self {
        let mut capabilities = 0_u8;

        if value.can_decode {
            capabilities |= 0b001;
        }

        if value.can_encode {
            capabilities |= 0b010;
        }

        if value.can_forward {
            capabilities |= 0b100;
        }

        Self::from(capabilities)
    }
}

impl FourCcCapabilitiesMap {
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    fn deserialize(
        value: &HashMap<amf::String, amf::Value>,
    ) -> Result<Self, RtmpCommandMessageError> {
        let mut this = Self {
            glob: None,
            four_ccs: HashMap::with_capacity(value.capacity()),
        };

        for (four_cc, capabilities) in value {
            let capabilities = capabilities.assume_number()? as u64;
            let capabilities = FourCcCapabilities {
                can_decode: (capabilities & 0b001) == 0b001,
                can_encode: (capabilities & 0b010) == 0b010,
                can_forward: (capabilities & 0b100) == 0b100,
            };

            if &**four_cc == "*" {
                this.glob = Some(capabilities);
            } else {
                if !four_cc.is_ascii() {
                    return Err(RtmpCommandMessageError::InvalidFourCcCapabilitiesMap);
                }

                let Ok(four_cc): Result<&[u8; 4], _> = four_cc.as_bytes().try_into() else {
                    return Err(RtmpCommandMessageError::InvalidFourCcCapabilitiesMap);
                };
                let four_cc = u32::from_be_bytes(*four_cc);

                this.four_ccs.insert(four_cc, capabilities);
            }
        }

        Ok(this)
    }

    fn serialize(self) -> HashMap<amf::String, amf::Value> {
        let mut output =
            HashMap::with_capacity(self.four_ccs.capacity() + usize::from(self.glob.is_some()));

        if let Some(capabilities) = self.glob {
            output.insert("*".into(), amf::Value::Number(capabilities.into()));
        }

        for (four_cc, capabilities) in self.four_ccs {
            let four_cc = four_cc.to_be_bytes();
            let four_cc = String::from_utf8_lossy(&four_cc);

            output.insert(
                String::from(four_cc).into(),
                amf::Value::Number(capabilities.into()),
            );
        }

        output
    }
}

impl From<CapsEx> for f64 {
    fn from(value: CapsEx) -> Self {
        let mut capabilities = 0_u8;

        if value.reconnect {
            capabilities |= 0b0001;
        }

        if value.multitrack {
            capabilities |= 0b0010;
        }

        if value.mod_ex {
            capabilities |= 0b0100;
        }

        if value.timestamp_nano_offset {
            capabilities |= 0b1000;
        }

        Self::from(capabilities)
    }
}

impl From<f64> for CapsEx {
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    fn from(value: f64) -> Self {
        let value = value as u64;

        let mut caps_ex = Self::default();

        if (value & 0b0001) == 0b0001 {
            caps_ex.reconnect = true;
        }

        if (value & 0b0010) == 0b0010 {
            caps_ex.multitrack = true;
        }

        if (value & 0b0100) == 0b0100 {
            caps_ex.mod_ex = true;
        }

        if (value & 0b1000) == 0b1000 {
            caps_ex.timestamp_nano_offset = true;
        }

        caps_ex
    }
}

#[derive(Error, Debug)]
pub enum RtmpCommandMessageError {
    #[error("Not enough AMF values to deserialize the message")]
    NotEnoughValues,
    #[error("Got a object encoding version number that is not supported")]
    InvalidObjectEncoding,
    #[error("Got a stream name that was empty")]
    StreamNameEmpty,
    #[error("Got an invalid play2 transition")]
    InvalidPlay2Transition,
    #[error("Got an invalid publish type")]
    InvalidPublishType,
    #[error("Got an invalid FourCcCapabilitiesMap")]
    InvalidFourCcCapabilitiesMap,
    #[error(transparent)]
    Amf(#[from] crate::amf::Error),
}
