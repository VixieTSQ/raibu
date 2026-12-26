mod part;
mod segment;

use std::{
    collections::{VecDeque, vec_deque::Iter},
    fmt, mem,
    ops::Deref,
    sync::Arc,
};

use bytes::Bytes;

use part::{CutError as PartCutError, Part, PartBuilder, WriteError as PartWriteError};
use raibu_shared::{
    arc_iterator::BytesList,
    codecs::{Configuration, Sample as _, TimingParameters},
    convert::IntoUsize64Ext,
    time::Timestamp,
};
use segment::{
    CutError as SegmentCutError, Segment, SegmentBuilder, WriteError as SegmentWriteError,
};
use tokio::sync::futures::OwnedNotified;
use tracing::debug;

use crate::{
    boxes::codecs::{MediaInitializationSection, serialize_media_initialization_section},
    sample::{MillisecondTimescale, Sample},
};

// TODO: Automatically insert gaps when necessary

#[derive(Debug)]
pub struct Track<C: Configuration + MediaInitializationSection> {
    current_media_initialization_section: MediaInitializationSectionEntry<dyn TimingParameters>,
    fragment_sequence_number: u32,
    next_part: Option<PartBuilder<dyn TimingParameters>>,
    next_sample: Option<C::Sample>,
    timeline_offset_milliseconds: Option<u32>,

    start_segment_sequence_number: u64,
    start_discontinuity_sequence_number: u64,
    segments: VecDeque<Segment<dyn TimingParameters>>,
}

pub const PART_TARGET_DURATION_MILLISECONDS: u32 = part::PART_TARGET_DURATION_MILLISECONDS;
pub const SEGMENT_TARGET_DURATION_MILLISECONDS: u32 = segment::SEGMENT_TARGET_DURATION_MILLISECONDS;
pub const SEGMENT_POP_THRESHOLD_MILLISECONDS: u32 = SEGMENT_TARGET_DURATION_MILLISECONDS * 12;

impl<C: Configuration + MediaInitializationSection + 'static> Track<C> {
    pub fn new(media_initialization_section: C) -> Self {
        let map_entry = MediaInitializationSectionEntry::<dyn TimingParameters>::new(
            media_initialization_section,
        );

        let segments = {
            let mut segments = VecDeque::with_capacity(10);

            segments.push_back(Segment::new_gap(
                Timestamp(0),
                2000,
                true,
                map_entry.clone(),
            ));
            segments.push_back(Segment::new_gap(
                Timestamp(2000),
                2000,
                false,
                map_entry.clone(),
            ));
            segments.push_back(Segment::new_gap(
                Timestamp(4000),
                2000,
                false,
                map_entry.clone(),
            ));

            segments.push_back(Segment::new(true, map_entry.clone()));

            segments
        };

        Self {
            current_media_initialization_section: map_entry,
            fragment_sequence_number: 0,
            next_part: None,
            next_sample: None,
            timeline_offset_milliseconds: None,

            start_segment_sequence_number: 0,
            start_discontinuity_sequence_number: 0,
            segments,
        }
    }

    pub fn get_segment(&self, sequence_number: u64) -> Option<&BytesList> {
        let offset = sequence_number.wrapping_sub(self.start_segment_sequence_number);
        let segment = self.segments.get(offset.into_usize())?;

        segment.get_whole()
    }

    pub fn get_part(&self, sequence_number: u64, part: u64) -> Option<GetPartResult> {
        let part = part.into_usize();

        let offset = sequence_number
            .wrapping_sub(self.start_segment_sequence_number)
            .into_usize();

        let segment = self.segments.get(offset)?;

        match segment.get_parts().get(part) {
            Some(part) => Some(if let Some(data) = part.get_data() {
                GetPartResult::Existing(data.clone())
            } else {
                GetPartResult::ExistingGap
            }),
            None if segment.is_incomplete() && part == segment.get_parts().len() => {
                Some(GetPartResult::OnCut(self.next_part.as_ref()?.get_on_cut()))
            }
            None => None,
        }
    }

    pub fn get_map(&self, map_index: u32) -> Option<Bytes> {
        self.segments
            .iter()
            .rfind(|segment| segment.get_map().index == map_index)
            .map(|segment| segment.get_map().serialized.clone())
    }

    pub fn get_last_media_sequence_number(&self) -> u64 {
        if !self.get_incomplete_segment().get_parts().is_empty() {
            self.start_segment_sequence_number
                .wrapping_add((self.segments.len() as u64) - 1)
        } else {
            self.start_segment_sequence_number
                .wrapping_add(self.segments.len().saturating_sub(2) as u64)
        }
    }

    pub fn get_last_part_index(&self) -> u64 {
        self.get_incomplete_segment()
            .get_parts()
            .len()
            .checked_sub(1)
            .unwrap_or_else(|| {
                self.segments
                    .iter()
                    .nth_back(1)
                    .map_or(0, |back| back.get_parts().len() - 1)
            }) as u64
    }

    pub fn get_start_discontinuity_sequence_number(&self) -> u64 {
        self.start_discontinuity_sequence_number
    }

    pub fn segments(&self) -> SegmentIter<'_> {
        SegmentIter::new(self.start_segment_sequence_number, &self.segments)
    }

    pub fn set_media_initialization(&mut self, media_initialization: C) {
        self.current_media_initialization_section = self
            .current_media_initialization_section
            .next(media_initialization);

        self.cut_segment(true);
        *(self
            .segments
            .back_mut()
            .expect("there to be an incomplete segment in queue")) =
            Segment::new(true, self.current_media_initialization_section.clone());
    }

    pub fn write(&mut self, new_sample: C::Sample) -> WriteResult {
        let new_sample_decoding_timestamp = new_sample.decoding_time();
        let Some(sample) = self.next_sample.replace(new_sample) else {
            return WriteResult::NeedMoreSamples;
        };
        let sample_decoding_timestamp = sample.decoding_time();

        if sample_decoding_timestamp > new_sample_decoding_timestamp {
            debug!(
                "Got sample with timestamp {new_sample_decoding_timestamp} after sample with timestamp {sample_decoding_timestamp}, dropping both"
            );

            self.next_sample = None;

            self.cut_segment(true);

            return WriteResult::Updated;
        }

        let sample_duration_milliseconds =
            new_sample_decoding_timestamp - sample_decoding_timestamp;
        let sample = {
            let composition_time_offset = sample.composition_time_offset();
            let is_sync = sample.is_sync();

            Sample::new(
                sample.into_mp4_payload(),
                sample_duration_milliseconds,
                composition_time_offset,
                is_sync,
            )
        };

        let sample_decoding_timestamp =
            if let Some(timeline_offset_milliseconds) = self.timeline_offset_milliseconds {
                sample_decoding_timestamp - timeline_offset_milliseconds
            } else {
                let offset = sample_decoding_timestamp - 6000;
                self.timeline_offset_milliseconds = Some(offset.0);

                Timestamp(sample_decoding_timestamp - offset)
            };

        self.write_inner(sample, sample_decoding_timestamp)
    }

    fn write_inner(
        &mut self,
        sample: Sample<MillisecondTimescale>,
        start_decoding_timestamp: Timestamp,
    ) -> WriteResult {
        let duration_milliseconds_to_write = self
            .next_part
            .as_ref()
            .map_or(0, part::PartBuilder::get_duration_milliseconds)
            + sample.duration_milliseconds();

        if (self.get_incomplete_segment().get_duration_milliseconds()
            + duration_milliseconds_to_write
            >= segment::CUT_ON_IDR_SEGMENT_DURATION_THRESHOLD_MILLISECONDS
            && sample.is_sync())
            || (duration_milliseconds_to_write
                > self
                    .get_segment_builder()
                    .get_duration_milliseconds_available())
        {
            self.cut_segment(!sample.is_sync());

            if sample.is_sync() {
                self.make_new_part_with(sample, start_decoding_timestamp);
            }

            WriteResult::Updated
        } else {
            if !sample.is_sync() && self.get_incomplete_segment().get_parts().is_empty() {
                match &self.next_part {
                    Some(next_part) if next_part.is_empty() => {
                        debug!("Dropping samples until we find one that is_sync()");

                        return WriteResult::NeedMoreSamples;
                    }
                    None => {
                        debug!("Dropping samples until we find one that is_sync()");

                        return WriteResult::NeedMoreSamples;
                    }
                    Some(_) => {}
                }
            }

            match &mut self.next_part {
                Some(next_part) => match next_part.write(sample) {
                    Ok(()) => WriteResult::NeedMoreSamples,
                    Err(PartWriteError::NotEnoughDurationLeft { sample }) => {
                        let may_cut_as_non_last = next_part.may_cut_as_non_last();

                        self.cut_part();

                        if may_cut_as_non_last {
                            self.make_new_part_with(sample, start_decoding_timestamp);
                        } else {
                            self.cut_segment(!sample.is_sync());

                            if sample.is_sync() {
                                self.make_new_part_with(sample, start_decoding_timestamp);
                            }
                        }

                        WriteResult::Updated
                    }
                    Err(PartWriteError::SampleTooLong) => {
                        debug!("Got sample larger than any partial segment can hold");

                        self.cut_segment(true);

                        WriteResult::Updated
                    }
                },
                None => {
                    self.make_new_part_with(sample, start_decoding_timestamp);

                    WriteResult::Updated
                }
            }
        }
    }

    fn make_new_part_with(
        &mut self,
        sample: Sample<MillisecondTimescale>,
        start_decoding_timestamp: Timestamp,
    ) {
        debug_assert!(
            sample.is_sync()
                || !self
                    .segments
                    .back()
                    .expect("there to be an incomplete segment in queue")
                    .get_parts()
                    .is_empty()
        );

        let mut new_part = PartBuilder::new(
            (*self.current_media_initialization_section).clone(),
            start_decoding_timestamp,
        );

        match new_part.write(sample) {
            Ok(()) => {
                self.next_part = Some(new_part);
            }
            Err(PartWriteError::NotEnoughDurationLeft { .. }) => unreachable!(),
            Err(PartWriteError::SampleTooLong) => {
                debug!("Got sample larger than any partial segment can hold");

                self.cut_segment(true);
            }
        }
    }

    fn cut_part(&mut self) {
        if let Some(next_part) = mem::take(&mut self.next_part) {
            let fragment_sequence_number = self.fragment_sequence_number + 1;

            match next_part.cut(fragment_sequence_number) {
                Ok(part) => match self.get_segment_builder().write(part) {
                    Ok(()) => {
                        self.fragment_sequence_number = fragment_sequence_number;

                        self.update_playlist();
                    }
                    Err(
                        SegmentWriteError::NotEnoughDurationLeft { .. }
                        | SegmentWriteError::DiscontinuousTimestamp { .. },
                    ) => unreachable!(),
                },
                Err(PartCutError::Empty) => {}
            }
        }
    }

    fn cut_segment(&mut self, discontinuous: bool) {
        self.cut_part();

        match self.get_segment_builder().cut() {
            Ok(()) => {
                if self.segments.len() >= 16 {
                    debug!(
                        "Cannot buffer more than 16 segments at a time, dropping the oldest segment but this may cause issues with playback"
                    );

                    self.start_segment_sequence_number =
                        self.start_segment_sequence_number.wrapping_add(1);
                    if self.segments.front().unwrap().is_discontinuous() {
                        self.start_discontinuity_sequence_number =
                            self.start_discontinuity_sequence_number.wrapping_add(1);
                    }

                    self.segments.pop_front();
                }

                self.segments.push_back(Segment::new(
                    discontinuous,
                    self.segments.back().unwrap().get_map().clone(),
                ));

                self.update_playlist();
            }
            Err(SegmentCutError::Empty) => {}
        }
    }

    fn get_incomplete_segment(&self) -> &Segment<dyn TimingParameters> {
        self.segments
            .back()
            .expect("there to be an incomplete segment in queue")
    }

    fn get_segment_builder(&mut self) -> SegmentBuilder<'_, dyn TimingParameters> {
        self.segments
            .back_mut()
            .expect("there to be an incomplete segment in queue")
            .get_builder()
            .expect("latest segment to always be incomplete")
    }

    pub fn get_end_decoding_timestamp(&self) -> Option<Timestamp> {
        self.segments
            .back()
            .expect("there to be an incomplete segment in queue")
            .get_end_decoding_timestamp()
            .or_else(|| {
                self.segments
                    .iter()
                    .nth_back(1)?
                    .get_end_decoding_timestamp()
            })
    }

    fn update_playlist(&mut self) {
        let Some(end_decoding_time) = self.get_end_decoding_timestamp() else {
            return;
        };

        while let Some(segment) = self.segments.front() {
            let Some(segment_end_decoding_timestamp) = segment.get_end_decoding_timestamp() else {
                break;
            };

            let duration_from_back = end_decoding_time - segment_end_decoding_timestamp;
            if duration_from_back > SEGMENT_POP_THRESHOLD_MILLISECONDS {
                debug_assert!(!segment.is_incomplete());

                self.start_segment_sequence_number =
                    self.start_segment_sequence_number.wrapping_add(1);
                if segment.is_discontinuous() {
                    self.start_discontinuity_sequence_number =
                        self.start_discontinuity_sequence_number.wrapping_add(1);
                }

                self.segments.pop_front();
            } else {
                break;
            }
        }
    }
}

pub struct MediaInitializationSectionEntry<C: ?Sized> {
    index: u32,
    serialized: Bytes,
    inner: Arc<C>,
}

impl<C: ?Sized> MediaInitializationSectionEntry<C> {
    fn new_inner(
        media_initialization_section: impl MediaInitializationSection + 'static,
        index: u32,
    ) -> MediaInitializationSectionEntry<dyn TimingParameters> {
        MediaInitializationSectionEntry {
            index,
            serialized: serialize_media_initialization_section(&media_initialization_section),
            inner: Arc::new(media_initialization_section) as _,
        }
    }

    pub fn new(
        media_initialization_section: impl MediaInitializationSection + 'static,
    ) -> MediaInitializationSectionEntry<dyn TimingParameters> {
        Self::new_inner(media_initialization_section, 0)
    }

    pub fn next(
        &self,
        media_initialization_section: impl MediaInitializationSection + 'static,
    ) -> MediaInitializationSectionEntry<dyn TimingParameters> {
        Self::new_inner(media_initialization_section, self.index.wrapping_add(1))
    }
}

impl<C: ?Sized> MediaInitializationSectionEntry<C> {
    pub fn get_index(&self) -> u32 {
        self.index
    }

    pub fn get_serialized(&self) -> &Bytes {
        &self.serialized
    }
}

impl<C: ?Sized> Deref for MediaInitializationSectionEntry<C> {
    type Target = Arc<C>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<C: ?Sized> PartialEq for MediaInitializationSectionEntry<C> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index && Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl<C: ?Sized> Eq for MediaInitializationSectionEntry<C> {}

impl<C: ?Sized> Clone for MediaInitializationSectionEntry<C> {
    fn clone(&self) -> Self {
        Self {
            index: self.index,
            serialized: self.serialized.clone(),
            inner: self.inner.clone(),
        }
    }
}

pub struct SegmentIter<'a> {
    next_media_segment_number: u64,
    segments: Iter<'a, Segment<dyn TimingParameters>>,
    last_media_initialization_section:
        Option<MediaInitializationSectionEntry<dyn TimingParameters>>,
}

impl<'a> SegmentIter<'a> {
    fn new(
        start_media_segment_number: u64,
        segments: &'a VecDeque<Segment<dyn TimingParameters>>,
    ) -> Self {
        Self {
            next_media_segment_number: start_media_segment_number,
            segments: segments.iter(),
            last_media_initialization_section: None,
        }
    }

    pub fn reset_initialization_section(&mut self) {
        self.last_media_initialization_section = None;
    }
}

impl<'a> Iterator for SegmentIter<'a> {
    type Item = SegmentEntry<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let segment = self.segments.next()?;

        let initialization_section =
            if Some(segment.get_map()) == self.last_media_initialization_section.as_ref() {
                None
            } else {
                let map = segment.get_map();

                let initialization_section = MediaInitializationSectionEntry {
                    index: map.get_index(),
                    serialized: map.get_serialized().clone(),
                    inner: (**map).clone(),
                };

                self.last_media_initialization_section = Some(map.clone());

                Some(initialization_section)
            };

        let media_sequence_number = self.next_media_segment_number;
        self.next_media_segment_number = self.next_media_segment_number.wrapping_add(1);

        Some(SegmentEntry {
            media_sequence_number,

            is_discontinuous: segment.is_discontinuous(),
            is_incomplete: segment.is_incomplete(),
            is_gap: segment.is_gap(),

            duration_milliseconds: segment.get_duration_milliseconds(),

            initialization_section,

            parts: segment.get_parts(),
        })
    }
}

pub struct SegmentEntry<'a> {
    pub media_sequence_number: u64,

    pub is_discontinuous: bool,
    pub is_incomplete: bool,
    pub is_gap: bool,

    pub duration_milliseconds: u32,

    pub initialization_section: Option<MediaInitializationSectionEntry<dyn TimingParameters>>,

    parts: &'a VecDeque<Part>,
}

impl SegmentEntry<'_> {
    pub fn get_start_decoding_timestamp(&self) -> Option<Timestamp> {
        self.parts.front().map(|part| part.get_decoding_time())
    }

    pub fn get_end_decoding_timestamp(&self) -> Option<Timestamp> {
        self.parts
            .back()
            .map(|part| part.get_end_decoding_timestamp())
    }

    pub fn get_parts(&self) -> impl Iterator<Item = PartEntry> {
        self.parts
            .iter()
            .enumerate()
            .map(|(part_index, part)| PartEntry {
                part_index,
                is_gap: part.is_gap(),
                duration_milliseconds: part.get_duration_milliseconds(),
                end_decoding_timestamp: part.get_end_decoding_timestamp(),
            })
    }
}

pub struct PartEntry {
    pub part_index: usize,

    pub is_gap: bool,

    pub duration_milliseconds: u32,
    pub end_decoding_timestamp: Timestamp,
}

pub enum WriteResult {
    NeedMoreSamples,
    Updated,
}

pub enum GetPartResult {
    OnCut(OwnedNotified),
    Existing(Bytes),
    ExistingGap,
}

impl<C: ?Sized> fmt::Debug for MediaInitializationSectionEntry<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MediaInitializationSectionEntry")
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}
