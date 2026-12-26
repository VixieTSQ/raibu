use std::{cmp::min, collections::VecDeque, fmt};

use raibu_shared::{arc_iterator::BytesList, convert::IntoUsize64Ext, time::Timestamp};
use thiserror::Error;

use super::{
    MediaInitializationSectionEntry,
    part::{self, Part},
};

#[derive(Debug)]
pub struct Segment<C: ?Sized> {
    is_discontinuous: bool,
    duration_milliseconds: u32,

    parts: VecDeque<Part>,
    data: SegmentData,

    map: MediaInitializationSectionEntry<C>,
}

enum SegmentData {
    Incomplete,
    Complete(BytesList),
    Gap,
}

pub const SEGMENT_TARGET_DURATION_MILLISECONDS: u32 = 2000;

// TODO: This is a bit low, and yet it seems sometimes with higher
// keyframe intervals than every second it can still miss the window.
// Is that just how the math works out or is there a bug?
// I set it lower and that REALLY broke stuff. Weird.
pub const CUT_ON_IDR_SEGMENT_DURATION_THRESHOLD_MILLISECONDS: u32 = 1400;

impl<C: ?Sized> Segment<C> {
    pub const fn new(is_discontinuous: bool, map: MediaInitializationSectionEntry<C>) -> Self {
        Self {
            is_discontinuous,
            duration_milliseconds: 0,
            parts: VecDeque::new(),
            data: SegmentData::Incomplete,
            map,
        }
    }

    pub fn new_gap(
        mut start_timestamp: Timestamp,
        duration_milliseconds: u32,
        is_discontinuous: bool,
        map: MediaInitializationSectionEntry<C>,
    ) -> Self {
        let mut parts = VecDeque::with_capacity(
            duration_milliseconds
                .div_ceil(part::PART_TARGET_DURATION_MILLISECONDS)
                .into_usize(),
        );

        let mut duration_left = duration_milliseconds;
        while duration_left != 0 {
            let part_duration = min(duration_left, part::PART_TARGET_DURATION_MILLISECONDS);
            duration_left -= part_duration;

            parts.push_back(Part::new_gap(start_timestamp, part_duration));

            start_timestamp = start_timestamp + part_duration;
        }

        Self {
            is_discontinuous,
            duration_milliseconds,
            parts,
            data: SegmentData::Gap,
            map,
        }
    }

    pub const fn get_whole(&self) -> Option<&BytesList> {
        if let SegmentData::Complete(whole) = &self.data {
            Some(whole)
        } else {
            None
        }
    }

    pub const fn get_builder(&mut self) -> Option<SegmentBuilder<'_, C>> {
        if self.is_incomplete() {
            Some(SegmentBuilder { segment: self })
        } else {
            None
        }
    }

    pub const fn is_incomplete(&self) -> bool {
        matches!(self.data, SegmentData::Incomplete)
    }

    pub const fn get_parts(&self) -> &VecDeque<Part> {
        &self.parts
    }

    pub const fn get_duration_milliseconds(&self) -> u32 {
        self.duration_milliseconds
    }

    pub fn get_end_decoding_timestamp(&self) -> Option<Timestamp> {
        self.parts
            .back()
            .map(|part| part.get_end_decoding_timestamp())
    }

    pub const fn is_discontinuous(&self) -> bool {
        self.is_discontinuous
    }

    pub const fn is_gap(&self) -> bool {
        matches!(self.data, SegmentData::Gap)
    }

    pub const fn get_map(&self) -> &MediaInitializationSectionEntry<C> {
        &self.map
    }
}

pub struct SegmentBuilder<'s, C: ?Sized> {
    segment: &'s mut Segment<C>,
}

impl<C: ?Sized> SegmentBuilder<'_, C> {
    pub fn write(&mut self, part: Part) -> Result<(), WriteError> {
        if part.get_duration_milliseconds() > self.get_duration_milliseconds_available() {
            return Err(WriteError::NotEnoughDurationLeft { part });
        }

        if matches!(
            self.segment.parts.back(),
            Some(latest_part) if latest_part.get_decoding_time() > part.get_decoding_time()
        ) {
            return Err(WriteError::DiscontinuousTimestamp { part });
        }

        self.segment.duration_milliseconds += part.get_duration_milliseconds();
        self.segment.parts.push_back(part);

        Ok(())
    }

    pub fn cut(self) -> Result<(), CutError> {
        if self.segment.parts.is_empty() {
            return Err(CutError::Empty);
        }

        self.segment.data = SegmentData::Complete(BytesList::new(
            self.segment
                .parts
                .iter()
                .map(|part| part.get_data().unwrap().clone())
                .collect(),
        ));

        Ok(())
    }

    pub const fn get_duration_milliseconds_available(&self) -> u32 {
        SEGMENT_TARGET_DURATION_MILLISECONDS - self.segment.duration_milliseconds
    }
}

impl fmt::Debug for SegmentData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Incomplete => write!(f, "Incomplete"),
            Self::Complete(_) => f.debug_tuple("Complete").finish_non_exhaustive(),
            Self::Gap => write!(f, "Gap"),
        }
    }
}

#[derive(Debug, Error)]
pub enum WriteError {
    #[error(
        "Writing this part to the segment would make the segment longer than the TARGET_DURATION"
    )]
    NotEnoughDurationLeft { part: Part },

    #[error("This part starts at a timestamp before the last part in this segment")]
    DiscontinuousTimestamp { part: Part },
}

#[derive(Debug, Error)]
pub enum CutError {
    #[error("Cannot create an empty segment")]
    Empty,
}
