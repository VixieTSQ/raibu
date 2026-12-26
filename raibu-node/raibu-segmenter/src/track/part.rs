use std::{fmt, sync::Arc};

use bytes::{Buf, Bytes, BytesMut};
use raibu_shared::{codecs::TimingParameters, time::Timestamp};
use thiserror::Error;
use tokio::sync::{Notify, futures::OwnedNotified};

use crate::{
    boxes::{
        Box, BoxContainer, MovieDataBox,
        movie_fragment::{
            MovieFragmentBox, MovieFragmentHeaderBox, TrackFragmentBaseMediaDecodeTimeBox,
            TrackFragmentBox, TrackFragmentHeaderBox, TrackFragmentRunBox,
        },
    },
    sample::{MillisecondTimescale, Sample, StreamTimescale},
};

#[derive(Debug)]
pub struct PartBuilder<C: ?Sized> {
    configuration: Arc<C>,
    start_decoding_timestamp: Timestamp,
    duration_milliseconds: u32,

    // TODO: Can we reuse or be lazy about some of these
    // allocations?
    samples: Vec<Sample<StreamTimescale>>,
    on_cut: Arc<Notify>,
}

pub const MINIMUM_PART_DURATION_MILLISECONDS: u32 = 256;
pub const PART_TARGET_DURATION_MILLISECONDS: u32 = 300;

impl<C: ?Sized + TimingParameters> PartBuilder<C> {
    pub fn new(configuration: Arc<C>, start_decoding_timestamp: Timestamp) -> Self {
        Self {
            configuration,
            start_decoding_timestamp,
            duration_milliseconds: 0,
            samples: Vec::new(),
            on_cut: Arc::new(Notify::new()),
        }
    }

    pub fn write(&mut self, sample: Sample<MillisecondTimescale>) -> Result<(), WriteError> {
        if sample.duration_milliseconds() > PART_TARGET_DURATION_MILLISECONDS {
            Err(WriteError::SampleTooLong)
        } else if sample.duration_milliseconds() + self.duration_milliseconds
            > PART_TARGET_DURATION_MILLISECONDS
        {
            Err(WriteError::NotEnoughDurationLeft { sample })
        } else {
            self.duration_milliseconds += sample.duration_milliseconds();
            self.samples
                .push(sample.into_stream_timescale(self.configuration.get_clock_rate_hertz()));

            Ok(())
        }
    }

    pub fn cut(mut self, fragment_sequence_number: u32) -> Result<Part, CutError> {
        if self.samples.is_empty() {
            return Err(CutError::Empty);
        }

        let movie_data_length_bytes = BoxContainer(MovieDataBox {
            data: &mut self.samples,
        })
        .serialized_length_bytes();
        let movie_data_box_overhead_length_bytes = movie_data_length_bytes
            - MovieDataBox {
                data: &mut self.samples,
            }
            .serialized_length_bytes();

        let mut movie_fragment = BoxContainer(MovieFragmentBox {
            header: BoxContainer(MovieFragmentHeaderBox {
                sequence_number: fragment_sequence_number,
            }),
            track_fragment: BoxContainer(TrackFragmentBox {
                header: BoxContainer(TrackFragmentHeaderBox { track_id: 1 }),
                base_media_decode_time: BoxContainer(TrackFragmentBaseMediaDecodeTimeBox {
                    base_media_decode_time: self
                        .start_decoding_timestamp
                        .to_clock_rate(self.configuration.get_clock_rate_hertz()),
                }),
                track_run: BoxContainer(TrackFragmentRunBox {
                    data_offset: 0,
                    samples: &self.samples,
                }),
            }),
        });
        let movie_fragment_length_bytes = movie_fragment.serialized_length_bytes();

        // TODO: Limit the amount of samples in a part
        let data_offset = movie_fragment_length_bytes + movie_data_box_overhead_length_bytes;
        movie_fragment.0.track_fragment.0.track_run.0.data_offset = data_offset
            .try_into()
            .expect("the amount of bytes in the movie fragment box to fit into an i32");

        let capacity = movie_data_length_bytes + movie_fragment_length_bytes;
        let mut serialized_part = BytesMut::with_capacity(capacity);

        movie_fragment.serialize(&mut serialized_part);

        BoxContainer(MovieDataBox {
            data: &mut self.samples,
        })
        .serialize(&mut serialized_part);

        debug_assert_eq!(serialized_part.remaining(), capacity);

        self.on_cut.notify_waiters();

        Ok(Part {
            start_decoding_timestamp: self.start_decoding_timestamp,
            duration_milliseconds: self.duration_milliseconds,
            data: Some(serialized_part.freeze()),
        })
    }

    pub fn get_on_cut(&self) -> OwnedNotified {
        Arc::clone(&self.on_cut).notified_owned()
    }

    pub const fn may_cut_as_non_last(&self) -> bool {
        self.duration_milliseconds >= MINIMUM_PART_DURATION_MILLISECONDS
    }

    pub const fn get_duration_milliseconds(&self) -> u32 {
        self.duration_milliseconds
    }

    pub const fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

pub struct Part {
    start_decoding_timestamp: Timestamp,
    duration_milliseconds: u32,
    data: Option<Bytes>,
}

impl Part {
    pub fn new_gap(start_decoding_timestamp: Timestamp, duration_milliseconds: u32) -> Self {
        if PART_TARGET_DURATION_MILLISECONDS >= duration_milliseconds {
            Self {
                start_decoding_timestamp,
                duration_milliseconds,
                data: None,
            }
        } else {
            panic!("Tried to create gap part with invalid duration {duration_milliseconds}ms");
        }
    }

    pub fn get_decoding_time(&self) -> Timestamp {
        self.start_decoding_timestamp
    }

    pub const fn get_duration_milliseconds(&self) -> u32 {
        self.duration_milliseconds
    }

    pub fn get_end_decoding_timestamp(&self) -> Timestamp {
        self.get_decoding_time() + self.duration_milliseconds
    }

    pub fn get_data(&self) -> Option<&Bytes> {
        self.data.as_ref()
    }

    pub fn is_gap(&self) -> bool {
        self.get_data().is_none()
    }
}

impl fmt::Debug for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Part")
            .field("start_decoding_timestamp", &self.start_decoding_timestamp)
            .field("duration_milliseconds", &self.duration_milliseconds)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Error)]
pub enum WriteError {
    #[error(
        "Writing this sample to the part would make the part longer than the PART_TARGET_DURATION"
    )]
    NotEnoughDurationLeft {
        sample: Sample<MillisecondTimescale>,
    },

    #[error(
        "This sample is longer than PART_TARGET_DURATION all on it's own and therefore could never possibly be written to any part"
    )]
    SampleTooLong,
}

#[derive(Debug, Error)]
pub enum CutError {
    #[error("Cannot create an empty part")]
    Empty,
}
