use std::fmt;
use std::fmt::Debug;
use std::ops::Deref;
use std::sync::Arc;

use bytes::Bytes;
use dashmap::mapref::one::Ref;
use dashmap::mapref::one::RefMut;
use dashmap::DashMap;
use db::{get_server, start_stream, Database};
use indoc::writedoc;
use parking_lot::RwLock;
use publish_handle::PublishHandle;

mod db;
pub mod publish_handle;
pub mod track_description;
pub mod viewer_count;

pub use db::Error as DatabaseError;
pub use db::QueryWrapper;

use raibu_shared::codecs::AudioConfiguration;
use raibu_shared::codecs::VideoConfiguration;
pub use start_stream::Error as PublishError;

use crate::protocols::NodeContext;
use crate::streams::track_description::AudioTrackDescription;
use crate::streams::track_description::VideoTrackDescription;
use crate::streams::viewer_count::ViewerCount;

#[derive(Debug)]
struct Stream(Option<ReadyStream>);

#[derive(Debug)]
pub struct ReadyStream {
    pub video: Arc<RwLock<VideoTrackDescription>>,
    pub audio: Arc<RwLock<AudioTrackDescription>>,

    // TODO: FFMpeg doesn't accept GZip.
    pub master_hls_playlist: Bytes,

    pub viewer_count: ViewerCount,
}

#[derive(Clone)]
pub struct Streams {
    map: &'static DashMap<Arc<str>, Stream>,
    api_key: &'static str,
    db: Database,
}

impl Streams {
    pub async fn new(database_url: &str, api_key: String) -> Result<Self, DatabaseError> {
        Ok(Self {
            map: &*Box::leak(Box::new(dashmap::DashMap::new())),
            api_key: &*Box::leak(Box::new(api_key)),
            db: Database::new(database_url).await?,
        })
    }

    pub async fn get_server(&self) -> Result<QueryWrapper<get_server::Args<'_>>, DatabaseError> {
        self.db
            .clone()
            .query(get_server::Args {
                api_key: self.api_key,
            })
            .await
    }

    pub async fn publish_stream(
        &self,
        private_stream_key: String,
        node_context: NodeContext,
    ) -> Result<Result<PublishHandle, PublishError>, DatabaseError> {
        PublishHandle::new(private_stream_key, node_context).await
    }

    pub fn get_stream<'a>(&'a self, public_stream_key: &'_ str) -> Option<StreamRef<'a>> {
        StreamRef::new(self.map.get(public_stream_key)?)
    }

    fn get_stream_mut<'a>(
        &'a self,
        public_stream_key: &'_ str,
    ) -> Option<RefMut<'a, Arc<str>, Stream>> {
        self.map.get_mut(public_stream_key)
    }
}

impl Debug for Streams {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Streams").finish()
    }
}

impl ReadyStream {
    pub fn as_sdp(&self) -> impl fmt::Display + '_ {
        SdpDescription(self)
    }

    pub fn as_hls_master_playlist(&self) -> impl fmt::Display + '_ {
        HlsMasterPlaylistDescription(self)
    }
}

#[clippy::has_significant_drop]
pub struct StreamRef<'a>(Ref<'a, Arc<str>, Stream>);

impl<'a> StreamRef<'a> {
    fn new(stream: Ref<'a, Arc<str>, Stream>) -> Option<Self> {
        if stream.0.is_some() {
            Some(Self(stream))
        } else {
            None
        }
    }

    pub fn get_public_key(&self) -> &Arc<str> {
        self.0.key()
    }
}

impl Deref for StreamRef<'_> {
    type Target = ReadyStream;

    fn deref(&self) -> &Self::Target {
        self.0 .0.as_ref().unwrap()
    }
}

struct SdpDescription<'a>(&'a ReadyStream);
impl fmt::Display for SdpDescription<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writedoc!(
            f,
            "
            v=0
            o=- 0 0 IN IP4 127.0.0.1
            s=
            c=IN IP4 0.0.0.0
            t=0 0
            a=recvonly
            a=type:broadcast
            a=control:*
            "
        )?;

        {
            let video = self.0.video.read();
            match &*video {
                VideoTrackDescription::Av1(description) => description
                    .sequence
                    .get_configuration()
                    .fmt_as_sdp_track(f)?,
                VideoTrackDescription::Avc(description) => description
                    .sequence
                    .get_configuration()
                    .fmt_as_sdp_track(f)?,
            }
        }

        writeln!(f)?;

        {
            let audio = self.0.audio.read();
            match &*audio {
                AudioTrackDescription::Aac(description) => description
                    .sequence
                    .get_configuration()
                    .fmt_as_sdp_track(f)?,
                AudioTrackDescription::Opus(description) => description
                    .sequence
                    .get_configuration()
                    .fmt_as_sdp_track(f)?,
            }
        }

        Ok(())
    }
}

struct HlsMasterPlaylistDescription<'a>(&'a ReadyStream);
impl fmt::Display for HlsMasterPlaylistDescription<'_> {
    #[allow(clippy::significant_drop_tightening)]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let video = self.0.video.read();
        let audio = self.0.audio.read();

        let video_format_identifier = video.as_format_identifier();
        let audio_format_identifier = audio.as_format_identifier();

        // TODO: Bandwidth

        // Note: we don't provide the resolution here in the stream-inf tag
        // because we do not provide the guarantee that the stream parameters
        // won't change. We have no control over the stream parameters.

        writedoc! {
            f,
            "
            #EXTM3U
            #EXT-X-VERSION:6
            #EXT-X-INDEPENDENT-SEGMENTS
            #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"audio-group\",NAME=\"Default\",DEFAULT=YES,AUTOSELECT=YES,FORCED=YES,URI=\"audio.m3u8\"
            #EXT-X-STREAM-INF:BANDWIDTH=2500000,CODECS=\"{video_format_identifier},{audio_format_identifier}\",AUDIO=\"audio-group\"
            video.m3u8"
        }.unwrap();

        Ok(())
    }
}
