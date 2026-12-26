use std::fmt;
use std::sync::Arc;
use std::sync::OnceLock;

use bytes::BufMut;
use bytes::Bytes;
use bytes::BytesMut;
use flate2::Compression;
use flate2::write::GzEncoder;
use raibu_rtp::codecs::RtpEncodableCodec;
use raibu_rtp::codecs::RtpEncoder;
use raibu_rtp::codecs::RtpPacket;
use raibu_segmenter::GetPartResult;
use raibu_segmenter::MediaInitializationSection;
use raibu_segmenter::TrackType;
use raibu_segmenter::WriteResult;
use raibu_shared::arc_iterator::BytesList;
use raibu_shared::codecs;

use raibu_shared::codecs::Configuration as _;
use tokio::sync::Notify;
use tokio::sync::futures::OwnedNotified;

use crate::protocols::NodeContext;
use hls::RenditionReport;
use sequence::Sequence;

mod blocking;
mod hls;
pub mod sequence;

pub use blocking::{OnPartReady, OnPartReadyResult, OnPlaylistUpdate, OnPlaylistUpdateResult};

#[derive(Debug)]
pub struct TrackDescription<C: MediaInitializationSection + RtpEncodableCodec> {
    pub sequence: Sequence<C>,
    rtp_encoder: C::Encoder,

    segmenter: raibu_segmenter::Track<C>,
    on_playlist_update: Arc<Notify>,
    hls_playlist: OnceLock<Bytes>,
}

#[derive(Debug)]
pub enum VideoTrackDescription {
    Av1(TrackDescription<codecs::av1::Configuration>),
    Avc(TrackDescription<codecs::avc::Configuration>),
}

#[derive(Debug)]
pub enum AudioTrackDescription {
    Aac(TrackDescription<codecs::aac::Configuration>),
    Opus(TrackDescription<codecs::opus::Configuration>),
}

impl<C: MediaInitializationSection + RtpEncodableCodec + 'static> TrackDescription<C> {
    const ADVANCE_PART_LIMIT: u64 = 10;

    pub fn new(sequence: Sequence<C>) -> Self {
        Self {
            segmenter: raibu_segmenter::Track::new(sequence.get_configuration().clone()),
            on_playlist_update: Arc::new(Notify::new()),
            hls_playlist: OnceLock::new(),

            rtp_encoder: <<C as RtpEncodableCodec>::Encoder as RtpEncoder>::new(
                sequence.get_configuration(),
            ),
            sequence,
        }
    }

    pub(super) fn write(&mut self, sample: C::Sample) {
        let rtp_packets: Arc<[RtpPacket]> =
            self.rtp_encoder.serialize_sample(sample.clone()).collect();
        self.sequence.write(sequence::SequenceSample {
            sample: sample.clone(),
            rtp_packets,
        });

        let result = self.segmenter.write(sample);
        if matches!(result, WriteResult::Updated) {
            self.hls_playlist.take();
            self.on_playlist_update.notify_waiters();
        }
    }

    pub(super) fn set_sequence(&mut self, sequence: Sequence<C>) {
        self.segmenter
            .set_media_initialization(sequence.get_configuration().clone());
        self.hls_playlist.take();
        self.on_playlist_update.notify_waiters();

        self.rtp_encoder
            .set_configuration(sequence.get_configuration());
        self.sequence = sequence;
    }

    pub fn get_hls_playlist(&self, rendition_report: &RenditionReport) -> Bytes {
        self.hls_playlist
            .get_or_init(|| {
                #[cfg(debug_assertions)]
                {
                    use tracing::debug;

                    let mut playlist = Vec::new();

                    self.generate_hls_playlist(&mut playlist, rendition_report);

                    debug!(
                        "Generated playlist: \n{}",
                        String::from_utf8(playlist).expect("generated playlist to be valid UTF-8")
                    );
                }

                let mut playlist = GzEncoder::new(BytesMut::new().writer(), Compression::default());
                self.generate_hls_playlist(&mut playlist, rendition_report);
                playlist.finish().unwrap().into_inner().freeze()
            })
            .clone()
    }

    pub fn get_on_hls_playlist_update(
        &self,
        till_sequence_number: u64,
        till_part: Option<u64>,
        rendition_report: &RenditionReport,
    ) -> OnPlaylistUpdateStatus {
        let current_segment_sequence_number = self.segmenter.get_last_media_sequence_number();

        if till_sequence_number > current_segment_sequence_number.wrapping_add(2) {
            return OnPlaylistUpdateStatus::OutOfBounds;
        }

        // TODO: ??? Really??? Why is this desirable??? no way this is what the
        // spec actually meant
        // The trouble with hls.js and our ll-hls probably stems from whatever
        // the hell this is
        if let Some(till_part) = till_part
            && (self.segmenter.get_last_part_index() + Self::ADVANCE_PART_LIMIT) < till_part
        {
            return OnPlaylistUpdateStatus::OutOfBounds;
        }

        if till_sequence_number <= current_segment_sequence_number {
            if let Some(till_part) = till_part {
                match self.segmenter.get_part(till_sequence_number, till_part) {
                    Some(GetPartResult::ExistingGap) => return OnPlaylistUpdateStatus::ExistingGap,
                    Some(GetPartResult::Existing(_)) => {
                        return OnPlaylistUpdateStatus::Existing(
                            self.get_hls_playlist(rendition_report),
                        );
                    }
                    Some(GetPartResult::OnCut(_)) => {}
                    None => {
                        if matches!(
                            self.segmenter
                                .get_part(till_sequence_number.wrapping_add(1), 0),
                            Some(GetPartResult::Existing(_))
                        ) {
                            return OnPlaylistUpdateStatus::Existing(
                                self.get_hls_playlist(rendition_report),
                            );
                        }
                    }
                }

                return OnPlaylistUpdateStatus::Wait(
                    Arc::clone(&self.on_playlist_update).notified_owned(),
                );
            }

            OnPlaylistUpdateStatus::Existing(self.get_hls_playlist(rendition_report))
        } else {
            OnPlaylistUpdateStatus::Wait(Arc::clone(&self.on_playlist_update).notified_owned())
        }
    }
}

impl VideoTrackDescription {
    pub fn play(&self) -> sequence::VideoSequencePlayer {
        match self {
            Self::Av1(description) => description.sequence.play().into(),
            Self::Avc(description) => description.sequence.play().into(),
        }
    }

    pub fn as_format_identifier(&self) -> impl fmt::Display + '_ {
        VideoSequenceFormatIdentifier(self)
    }
}

impl AudioTrackDescription {
    pub fn play(&self) -> sequence::AudioSequencePlayer {
        match self {
            Self::Aac(description) => description.sequence.play().into(),
            Self::Opus(description) => description.sequence.play().into(),
        }
    }

    pub fn as_format_identifier(&self) -> impl fmt::Display + '_ {
        AudioSequenceFormatIdentifier(self)
    }
}

struct VideoSequenceFormatIdentifier<'a>(&'a VideoTrackDescription);

impl fmt::Display for VideoSequenceFormatIdentifier<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            VideoTrackDescription::Av1(description) => description
                .sequence
                .get_configuration()
                .get_format_identifier()
                .fmt(f),
            VideoTrackDescription::Avc(description) => description
                .sequence
                .get_configuration()
                .get_format_identifier()
                .fmt(f),
        }
    }
}

struct AudioSequenceFormatIdentifier<'a>(&'a AudioTrackDescription);

impl fmt::Display for AudioSequenceFormatIdentifier<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            AudioTrackDescription::Aac(description) => description
                .sequence
                .get_configuration()
                .get_format_identifier()
                .fmt(f),
            AudioTrackDescription::Opus(description) => description
                .sequence
                .get_configuration()
                .get_format_identifier()
                .fmt(f),
        }
    }
}

macro_rules! description_passthrough {
    (fn $fn_name:ident<$($lifetime_arg:lifetime),*>(&$self_lifetime:lifetime self, $track:ident, $track_type:ident $( ,$arg:ident: $typ_name:ty )*) -> $return_type:ty { $handler:expr }) => {
        impl VideoTrackDescription {
            pub fn $fn_name<$($lifetime_arg,)*>(&self, $($arg: $typ_name,)*) -> $return_type {
                let $track_type = TrackType::Video;

                match self {
                    Self::Av1($track) => {
                        $handler
                    }
                    Self::Avc($track) => {
                        $handler
                    }
                }
            }
        }

        impl AudioTrackDescription {
            pub fn $fn_name<$($lifetime_arg,)*>(&self, $($arg: $typ_name,)*) -> $return_type {
                let $track_type = TrackType::Audio;

                match self {
                    Self::Aac($track) => {
                        $handler
                    }
                    Self::Opus($track) => {
                        $handler
                    }
                }
            }
        }
    };
    (fn $fn_name:ident(&self, $track:ident, $track_type:ident $( ,$arg:ident: $typ_name:ty )*) -> $return_type:ty { $handler:expr }) => {
        description_passthrough!(
            fn $fn_name<>(&'_ self, $track, $track_type $( ,$arg: $typ_name)*) -> $return_type { $handler }
        );
    };
}

description_passthrough!(
    fn take_rendition_report(&self, track, track_type) -> RenditionReport {
        RenditionReport {
            track_type,
            last_media_sequence_number: track.segmenter.get_last_media_sequence_number(),
            last_part: track.segmenter.get_last_part_index(),
        }
    }
);

description_passthrough!(
    fn get_hls_playlist(&self, track, _track_type, rendition_report: RenditionReport) -> Bytes {
        track.get_hls_playlist(&rendition_report)
    }
);

description_passthrough!(
    fn get_on_hls_playlist_update(
        &self,
        track,
        _track_type,
        till_sequence_number: u64,
        till_part: Option<u64>,
        rendition_report: &RenditionReport
    ) -> OnPlaylistUpdateStatus {
        track.get_on_hls_playlist_update(till_sequence_number, till_part, rendition_report)
    }
);

description_passthrough!(
    fn on_hls_track_playlist_update<'a>(
        &'_ self,
        track,
        track_type,
        ctx: &'a NodeContext,
        stream_name: &'_ Arc<str>,
        rendition_report: &'_ RenditionReport,
        till_segment_index: u64,
        till_part_index: Option<u64>
    ) -> OnPlaylistUpdate<'a> {{
        let result =
            track.get_on_hls_playlist_update(till_segment_index, till_part_index, rendition_report);

        match result {
            OnPlaylistUpdateStatus::Existing(playlist) => {
                OnPlaylistUpdate::new_existing(playlist)
            }
            OnPlaylistUpdateStatus::Wait(notified) => OnPlaylistUpdate::new_waiting(
                notified,
                stream_name.clone(),
                &ctx.streams,
                track_type,
                till_segment_index,
                till_part_index,
            ),
            OnPlaylistUpdateStatus::OutOfBounds => OnPlaylistUpdate::new_out_of_bounds(),
            OnPlaylistUpdateStatus::ExistingGap => OnPlaylistUpdate::new_not_found(),
        }
    }}
);

description_passthrough!(
    fn get_part(
        &self,
        track,
        _track_type,
        segment_index: u64,
        part_index: u64
    ) -> Option<GetPartResult> {
        track.segmenter.get_part(segment_index, part_index)
    }
);

description_passthrough!(
    fn on_part_ready<'a>(
        &'a self,
        track,
        track_type,
        ctx: &'a NodeContext,
        stream_name: Arc<str>,
        segment_index: u64,
        part_index: u64
    ) -> OnPartReady<'a> {
        match track.segmenter.get_part(segment_index, part_index) {
            Some(GetPartResult::OnCut(notified)) => OnPartReady::new_waiting(
                notified,
                stream_name,
                &ctx.streams,
                track_type,
                segment_index,
                part_index,
            ),
            Some(GetPartResult::Existing(part)) => OnPartReady::new_existing(part),
            None | Some(GetPartResult::ExistingGap) => OnPartReady::new_not_found(),
        }
    }
);

description_passthrough!(
    fn get_segment(&self, track, _track_type, sequence_number: u64) -> Option<BytesList> {
        track.segmenter.get_segment(sequence_number).cloned()
    }
);

description_passthrough!(
    fn get_initialization_segment(&self, track, _track_type, map_index: u32) -> Option<Bytes> {
        track.segmenter.get_map(map_index)
    }
);

pub enum OnPlaylistUpdateStatus {
    Existing(Bytes),
    ExistingGap,
    Wait(OwnedNotified),
    OutOfBounds,
}
