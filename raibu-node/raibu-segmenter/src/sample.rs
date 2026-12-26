use std::marker::PhantomData;

use bytes::{Buf, Bytes};
use raibu_shared::time::Timestamp;

#[derive(Debug)]
pub struct StreamTimescale;
#[derive(Debug)]
pub struct MillisecondTimescale;

#[derive(Debug)]
pub struct Sample<Timescale> {
    data: Bytes,
    duration: u32,
    composition_time_offset: u32,
    is_sync: bool,
    timescale: PhantomData<Timescale>,
}

impl Sample<MillisecondTimescale> {
    pub const fn new(
        data: Bytes,
        duration_milliseconds: u32,
        composition_time_offset_milliseconds: u32,
        is_sync: bool,
    ) -> Self {
        Self {
            data,
            duration: duration_milliseconds,
            composition_time_offset: composition_time_offset_milliseconds,
            is_sync,
            timescale: PhantomData,
        }
    }

    pub const fn duration_milliseconds(&self) -> u32 {
        self.duration
    }

    pub fn into_stream_timescale(self, stream_clock_rate_hertz: u32) -> Sample<StreamTimescale> {
        Sample {
            data: self.data,
            duration: Timestamp(self.duration).to_clock_rate(stream_clock_rate_hertz),
            composition_time_offset: Timestamp(self.composition_time_offset)
                .to_clock_rate(stream_clock_rate_hertz),
            is_sync: self.is_sync,
            timescale: PhantomData,
        }
    }
}

impl Sample<StreamTimescale> {
    pub const fn duration(&self) -> u32 {
        self.duration
    }

    pub const fn composite_time_offset(&self) -> u32 {
        self.composition_time_offset
    }
}

impl<Timescale> Sample<Timescale> {
    pub const fn is_sync(&self) -> bool {
        self.is_sync
    }

    pub fn data_length_bytes(&self) -> usize {
        self.data.remaining()
    }

    pub const fn data(&mut self) -> &mut Bytes {
        &mut self.data
    }
}
