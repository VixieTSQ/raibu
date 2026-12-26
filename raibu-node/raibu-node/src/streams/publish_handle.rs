use std::{io::Write as _, sync::Arc};

use bytes::{BufMut as _, Bytes, BytesMut};
use parking_lot::RwLock;
use raibu_rtmp::message::{
    data::{Data, VideoCodecId},
    AudioPacket, VideoPacket,
};
use raibu_shared::codecs::{self, Packet};
use thiserror::Error;

use flate2::{write::GzEncoder, Compression};

use crate::{
    protocols::NodeContext,
    streams::{
        publish_handle::heartbeater::Heartbeater,
        track_description::{
            sequence::Sequence, AudioTrackDescription, TrackDescription, VideoTrackDescription,
        },
        DatabaseError, ReadyStream, Stream,
    },
};

pub use super::start_stream::Error as PublishError;
pub use heartbeater::{Capabilities, StreamEvent};

mod heartbeater;

/// An exclusive handle to the write end of a stream.
#[derive(Debug)]
pub struct PublishHandle {
    video: Option<Arc<RwLock<VideoTrackDescription>>>,
    audio: Option<Arc<RwLock<AudioTrackDescription>>>,

    public_stream_key: Arc<str>,
    node_context: NodeContext,
    heartbeater: Heartbeater,
}

impl PublishHandle {
    pub(super) async fn new(
        private_stream_key: String,
        node_context: NodeContext,
    ) -> Result<Result<Self, PublishError>, DatabaseError> {
        let result =
            match Heartbeater::new(node_context.streams.clone(), private_stream_key).await? {
                Ok(result) => result,
                Err(error) => return Ok(Err(error)),
            };

        let this = Self {
            video: None,
            audio: None,

            public_stream_key: result.public_stream_key,
            node_context: node_context.clone(),
            heartbeater: result.heartbeater,
        };

        match this
            .node_context
            .streams
            .map
            .entry(this.public_stream_key.clone())
        {
            dashmap::Entry::Occupied(_) => {
                panic!("Published to stream {} but local list of publishing streams already has an instance of that stream.", this.public_stream_key);
            }
            dashmap::Entry::Vacant(vacant) => vacant.insert(Stream(None)),
        };

        Ok(Ok(this))
    }

    pub const fn get_capabilities(&self) -> &Capabilities {
        self.heartbeater.get_capabilities()
    }

    /// Listen for events associated with this stream.
    ///
    /// Importantly, this must be `select!`ed over with the rest of your main loop,
    /// because this also handles regularly heartbeating the stream to keep it alive.
    ///
    /// ## Cancel safety
    ///
    /// This function is cancel safe. The handle will not be left in an invalid state
    /// or have missed a heartbeat if this future is cancelled in a `select!`.
    pub async fn on_update(&mut self) -> Result<StreamEvent, DatabaseError> {
        self.heartbeater.on_update().await
    }

    pub fn on_video(&mut self, packet: VideoPacket) -> Result<(), Error> {
        let mut video_lock = self.video.as_deref().map(RwLock::write);
        let video = video_lock.as_deref_mut();

        match packet {
            VideoPacket::Avc(Packet::Configuration(configuration)) => {
                if let Some(VideoTrackDescription::Avc(description)) = video {
                    if configuration != *description.sequence.get_configuration() {
                        description.set_sequence(Sequence::new(configuration));
                    }
                    drop(video_lock);
                } else {
                    drop(video_lock);
                    self.video = Some(Arc::new(RwLock::new(VideoTrackDescription::Avc(
                        TrackDescription::new(Sequence::new(configuration)),
                    ))));
                }

                self.update_if_ready();
            }
            VideoPacket::Avc(Packet::Sample(sample)) => match video {
                Some(VideoTrackDescription::Avc(description)) => {
                    description.write(sample);
                }
                Some(_) => return Err(Error::DifferentCodec),
                None => {
                    drop(video_lock);

                    let mut description =
                        TrackDescription::new(Sequence::new(codecs::avc::Configuration::default()));
                    description.write(sample);

                    self.video = Some(Arc::new(RwLock::new(VideoTrackDescription::Avc(
                        description,
                    ))));

                    self.update_if_ready();
                }
            },

            VideoPacket::Av1(Packet::Configuration(configuration)) => {
                if let Some(VideoTrackDescription::Av1(description)) = video {
                    if configuration != *description.sequence.get_configuration() {
                        description.set_sequence(Sequence::new(configuration));
                    }
                    drop(video_lock);
                } else {
                    drop(video_lock);
                    self.video = Some(Arc::new(RwLock::new(VideoTrackDescription::Av1(
                        TrackDescription::new(Sequence::new(configuration)),
                    ))));
                }

                self.update_if_ready();
            }
            VideoPacket::Av1(Packet::Sample(sample)) => match video {
                Some(VideoTrackDescription::Av1(description)) => {
                    description.write(sample);
                }
                _ => return Err(Error::DifferentCodec),
            },
        }

        Ok(())
    }

    #[allow(clippy::match_same_arms)]
    pub fn on_audio(&mut self, packet: AudioPacket) -> Result<(), Error> {
        let mut audio_lock = self.audio.as_deref().map(RwLock::write);
        let audio = audio_lock.as_deref_mut();

        match packet {
            AudioPacket::Aac(Packet::Configuration(configuration)) => {
                if let Some(AudioTrackDescription::Aac(description)) = audio {
                    if configuration != *description.sequence.get_configuration() {
                        description.set_sequence(Sequence::new(configuration));
                    }
                    drop(audio_lock);
                } else {
                    drop(audio_lock);
                    self.audio = Some(Arc::new(RwLock::new(AudioTrackDescription::Aac(
                        TrackDescription::new(Sequence::new(configuration)),
                    ))));
                }

                self.update_if_ready();
            }
            AudioPacket::Aac(Packet::Sample(sample)) => match audio {
                Some(AudioTrackDescription::Aac(description)) => {
                    description.write(sample);
                }
                _ => return Err(Error::DifferentCodec),
            },

            AudioPacket::Opus(Packet::Configuration(configuration)) => {
                if let Some(AudioTrackDescription::Opus(description)) = audio {
                    if configuration != *description.sequence.get_configuration() {
                        description.set_sequence(Sequence::new(configuration));
                    }
                    drop(audio_lock);
                } else {
                    drop(audio_lock);
                    self.audio = Some(Arc::new(RwLock::new(AudioTrackDescription::Opus(
                        TrackDescription::new(Sequence::new(configuration)),
                    ))));
                }

                self.update_if_ready();
            }
            AudioPacket::Opus(Packet::Sample(sample)) => match audio {
                Some(AudioTrackDescription::Opus(description)) => {
                    description.write(sample);
                }
                _ => return Err(Error::DifferentCodec),
            },
        }

        Ok(())
    }

    pub fn on_data(&mut self, data: &Data) {
        if matches!(data.video_codec_id, Some(VideoCodecId::H264)) && self.video.is_none() {
            self.video = Some(Arc::new(RwLock::new(VideoTrackDescription::Avc(
                TrackDescription::new(Sequence::new(codecs::avc::Configuration::default())),
            ))));

            self.update_if_ready();
        }
    }

    fn update_if_ready(&self) {
        let Some(video) = self.video.clone() else {
            return;
        };
        let Some(audio) = self.audio.clone() else {
            return;
        };

        let Some(mut stream) = self
            .node_context
            .streams
            .get_stream_mut(&self.public_stream_key)
        else {
            unreachable!(
                "streams only get removed from the map when the publish handle is dropped"
            );
        };

        if let Some(ready_stream) = &mut stream.0 {
            ready_stream.video = video;
            ready_stream.audio = audio;

            ready_stream.master_hls_playlist = Self::generate_hls_master_playlist(&*ready_stream);
        } else {
            let mut ready_stream = ReadyStream {
                video,
                audio,

                master_hls_playlist: Bytes::new(),

                viewer_count: self.heartbeater.get_viewer_count_handle(),
            };
            ready_stream.master_hls_playlist = Self::generate_hls_master_playlist(&ready_stream);
            stream.0 = Some(ready_stream);

            self.heartbeater.set_ready();
        }
    }

    fn generate_hls_master_playlist(stream: &ReadyStream) -> Bytes {
        let mut playlist = GzEncoder::new(BytesMut::new().writer(), Compression::default());
        write!(&mut playlist, "{}", stream.as_hls_master_playlist()).unwrap();
        playlist.finish().unwrap().into_inner().freeze()
    }
}

impl Drop for PublishHandle {
    fn drop(&mut self) {
        self.node_context
            .streams
            .map
            .remove(&self.public_stream_key);
    }
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("Tried to send media packet down a track with incorrect codec")]
    DifferentCodec,
}
