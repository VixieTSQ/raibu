use std::ops::Not;

mod boxes;
mod sample;
mod track;

pub use boxes::codecs::MediaInitializationSection;
pub use track::{
    GetPartResult, MediaInitializationSectionEntry, PART_TARGET_DURATION_MILLISECONDS, PartEntry,
    SEGMENT_POP_THRESHOLD_MILLISECONDS, SEGMENT_TARGET_DURATION_MILLISECONDS, SegmentEntry,
    SegmentIter, Track, WriteResult,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackType {
    Video,
    Audio,
}

impl Not for TrackType {
    type Output = Self;

    fn not(self) -> Self::Output {
        match self {
            Self::Video => Self::Audio,
            Self::Audio => Self::Video,
        }
    }
}
