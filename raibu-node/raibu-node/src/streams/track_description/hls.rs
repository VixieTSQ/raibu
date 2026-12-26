use std::io;

use chrono::{TimeDelta, Utc};
use indoc::writedoc;
use raibu_rtp::codecs::RtpEncodableCodec;
use raibu_segmenter::{MediaInitializationSection, SegmentEntry, TrackType};
use raibu_shared::time::Timestamp;

use super::TrackDescription;

impl<C: MediaInitializationSection + RtpEncodableCodec + 'static> TrackDescription<C> {
    const SEGMENT_HIDDEN_THRESHOLD_MILLISECONDS: u32 =
        raibu_segmenter::SEGMENT_POP_THRESHOLD_MILLISECONDS / 2;

    /// Generates the media M3U playlist for this track.
    ///
    /// # Panics
    ///
    /// This function will panic if `output` returns an error. `output` should
    /// be infallible.
    pub fn generate_hls_playlist(
        &self,
        mut output: impl io::Write,
        rendition_report: &RenditionReport,
    ) {
        let end_decoding_time = self.segmenter.get_end_decoding_timestamp();

        {
            let mut media_sequence = self.segmenter.get_last_media_sequence_number();
            let mut discontinuity_sequence =
                self.segmenter.get_start_discontinuity_sequence_number();

            for segment in self.segmenter.segments() {
                let Some(end_decoding_time) = end_decoding_time else {
                    break;
                };

                let Some(segment_end_decoding_timestamp) = segment.get_end_decoding_timestamp()
                else {
                    break;
                };

                media_sequence = segment.media_sequence_number;

                let duration_from_back = end_decoding_time - segment_end_decoding_timestamp;
                if duration_from_back <= Self::SEGMENT_HIDDEN_THRESHOLD_MILLISECONDS {
                    break;
                }

                if segment.is_discontinuous {
                    discontinuity_sequence = discontinuity_sequence.wrapping_add(1);
                }
            }

            writedoc! {
                output,
                "#EXTM3U
                #EXT-X-VERSION:6
                #EXT-X-TARGETDURATION:{}
                #EXT-X-MEDIA-SEQUENCE:{}
                #EXT-X-DISCONTINUITY-SEQUENCE:{}
                #EXT-X-PART-INF:PART-TARGET={:.3}
                #EXT-X-SERVER-CONTROL:PART-HOLD-BACK={:.3}
                #EXT-X-RENDITION-REPORT:URI=\"{}\",LAST-MSN={},LAST-PART={}
                ",
                f64::from(raibu_segmenter::SEGMENT_TARGET_DURATION_MILLISECONDS) / 1000.0,
                media_sequence,
                discontinuity_sequence,
                (f64::from(raibu_segmenter::PART_TARGET_DURATION_MILLISECONDS) / 1000.0),
                (f64::from(raibu_segmenter::PART_TARGET_DURATION_MILLISECONDS) / 1000.0) * 3.0,
                rendition_report.get_uri(), rendition_report.last_media_sequence_number, rendition_report.last_part
            }
            .unwrap();
        }

        let mut segments = self.segmenter.segments();
        while let Some(segment) = segments.next() {
            if let (Some(end_decoding_time), Some(segment_end_decoding_time)) =
                (end_decoding_time, segment.get_end_decoding_timestamp())
            {
                let duration_from_back = end_decoding_time - segment_end_decoding_time;

                if duration_from_back > Self::SEGMENT_HIDDEN_THRESHOLD_MILLISECONDS {
                    segments.reset_initialization_section();

                    continue;
                }
            }

            Self::write_segment(&mut output, &segment, end_decoding_time);
        }

        // TODO: End-list. This would be really difficult to be honest, given how
        // tightly we tie a stream's lifetime to the lifetime of it's publisher.
    }

    fn write_segment(
        mut output: impl io::Write,
        segment: &SegmentEntry<'_>,
        end_decoding_time: Option<Timestamp>,
    ) {
        let current_track_type = match C::TRACK_TYPE {
            TrackType::Video => "video",
            TrackType::Audio => "audio",
        };

        if !segment.is_incomplete {
            writeln!(
                output,
                "#EXTINF:{:.3},",
                f64::from(segment.duration_milliseconds) / 1000.0
            )
            .unwrap();
        }

        if segment.is_gap {
            writeln!(output, "#EXT-X-GAP").unwrap();
        }

        if let Some(decoding_timestamp) = segment.get_start_decoding_timestamp() {
            writeln!(
                output,
                "#EXT-X-PROGRAM-DATE-TIME:{}",
                chrono::DateTime::<Utc>::MIN_UTC
                    .checked_add_signed(TimeDelta::milliseconds(i64::from(decoding_timestamp.0)))
                    .unwrap()
                    .to_rfc3339()
            )
            .unwrap();
        }

        if segment.is_discontinuous {
            writeln!(output, "#EXT-X-DISCONTINUITY").unwrap();
        }

        if segment.get_parts().next().is_some()
            && let Some(map) = &segment.initialization_section
        {
            let map_index = map.get_index();

            writeln!(
                output,
                "#EXT-X-MAP:URI=\"{current_track_type}/{map_index}.map.mp4\""
            )
            .unwrap();
        }

        let mut number_of_parts = 0_usize;
        for part in segment.get_parts() {
            number_of_parts = part.part_index + 1;

            if let Some(end_decoding_time) = end_decoding_time {
                let duration_from_back = end_decoding_time - part.end_decoding_timestamp;

                if duration_from_back > Self::SEGMENT_HIDDEN_THRESHOLD_MILLISECONDS {
                    continue;
                }
            }

            let is_gap = if part.is_gap { ",GAP=YES" } else { "" };

            writeln!(
                output,
                "#EXT-X-PART:URI=\"{current_track_type}/{}.{}.m4s\",DURATION={:.3}{is_gap}",
                segment.media_sequence_number,
                part.part_index,
                f64::from(part.duration_milliseconds) / 1000.0
            )
            .unwrap();
        }

        if segment.is_incomplete {
            if number_of_parts == 0
                && segment.initialization_section.is_some()
                && let Some(map) = &segment.initialization_section
            {
                let map_index = map.get_index();

                writeln!(
                    output,
                    "#EXT-X-PRELOAD-HINT:TYPE=MAP,URI=\"{current_track_type}/{map_index}.map.mp4\""
                )
                .unwrap();
            }

            write!(
                output,
                "#EXT-X-PRELOAD-HINT:TYPE=PART,URI=\"{current_track_type}/{}.{}.m4s\"",
                segment.media_sequence_number, number_of_parts
            )
            .unwrap();
        } else {
            writeln!(
                output,
                "{current_track_type}/{}.m4s",
                segment.media_sequence_number
            )
            .unwrap();
        }
    }
}

pub struct RenditionReport {
    pub track_type: TrackType,
    pub last_media_sequence_number: u64,
    pub last_part: u64,
}

impl RenditionReport {
    pub const fn get_uri(&self) -> &'static str {
        match self.track_type {
            TrackType::Video => "video.m3u8",
            TrackType::Audio => "audio.m3u8",
        }
    }
}
