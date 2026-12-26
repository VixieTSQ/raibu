use crate::sample::{Sample, StreamTimescale};

use super::{Box, BoxContainer};
use bytes::{BufMut, BytesMut};
use raibu_shared::codecs::four_cc;

pub struct MovieFragmentBox<'a> {
    pub header: BoxContainer<MovieFragmentHeaderBox>,
    pub track_fragment: BoxContainer<TrackFragmentBox<'a>>,
}

impl Box for MovieFragmentBox<'_> {
    const BOX_TYPE: u32 = four_cc(b"moof");

    fn serialized_length_bytes(&self) -> usize {
        self.header.serialized_length_bytes() + self.track_fragment.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        self.header.serialize(output);
        self.track_fragment.serialize(output);
    }
}

pub struct MovieFragmentHeaderBox {
    pub sequence_number: u32,
}

impl Box for MovieFragmentHeaderBox {
    const BOX_TYPE: u32 = four_cc(b"mfhd");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        output.put_u32(self.sequence_number);
    }
}

pub struct TrackFragmentBox<'a> {
    pub header: BoxContainer<TrackFragmentHeaderBox>,
    pub base_media_decode_time: BoxContainer<TrackFragmentBaseMediaDecodeTimeBox>,
    pub track_run: BoxContainer<TrackFragmentRunBox<'a>>,
}

impl Box for TrackFragmentBox<'_> {
    const BOX_TYPE: u32 = four_cc(b"traf");

    fn serialized_length_bytes(&self) -> usize {
        self.header.serialized_length_bytes()
            + self.base_media_decode_time.serialized_length_bytes()
            + self.track_run.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        self.header.serialize(output);
        self.base_media_decode_time.serialize(output);
        self.track_run.serialize(output);
    }
}

pub struct TrackFragmentHeaderBox {
    pub track_id: u32,
}

impl Box for TrackFragmentHeaderBox {
    const BOX_TYPE: u32 = four_cc(b"tfhd");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0x0002_0000, 3);

        output.put_u32(self.track_id);
    }
}

pub struct TrackFragmentBaseMediaDecodeTimeBox {
    pub base_media_decode_time: u32,
}

impl Box for TrackFragmentBaseMediaDecodeTimeBox {
    const BOX_TYPE: u32 = four_cc(b"tfdt");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        output.put_u32(self.base_media_decode_time);
    }
}

pub struct TrackFragmentRunBox<'a> {
    pub data_offset: i32,
    pub samples: &'a [Sample<StreamTimescale>],
}

impl TrackFragmentRunBox<'_> {
    const IS_DATA_OFFSET_PRESENT_FLAG_MASK: u32 = 0x0001;
    const IS_SAMPLE_DURATION_PRESENT_FLAG_MASK: u32 = 0x0100;
    const IS_SAMPLE_SIZE_PRESENT_FLAG_MASK: u32 = 0x0200;
    const IS_SAMPLE_FLAGS_PRESENT_FLAG_MASK: u32 = 0x0400;
    const IS_SAMPLE_COMPOSITION_TIME_OFFSET_PRESENT_FLAG_MASK: u32 = 0x0800;
}

impl Box for TrackFragmentRunBox<'_> {
    const BOX_TYPE: u32 = four_cc(b"trun");

    fn serialized_length_bytes(&self) -> usize {
        let is_any_sample_has_composition_offset = self
            .samples
            .iter()
            .any(|sample| sample.composite_time_offset() != 0);

        1 + 3
            + 4
            + 4
            + (self.samples.len()
                * (4 + 4
                    + 4
                    + if is_any_sample_has_composition_offset {
                        4
                    } else {
                        0
                    }))
    }

    fn serialize(self, output: &mut BytesMut) {
        let is_any_sample_has_composition_offset = self
            .samples
            .iter()
            .any(|sample| sample.composite_time_offset() != 0);

        let flags = {
            let mut flags = Self::IS_DATA_OFFSET_PRESENT_FLAG_MASK
                | Self::IS_SAMPLE_DURATION_PRESENT_FLAG_MASK
                | Self::IS_SAMPLE_SIZE_PRESENT_FLAG_MASK
                | Self::IS_SAMPLE_FLAGS_PRESENT_FLAG_MASK;

            if is_any_sample_has_composition_offset {
                flags |= Self::IS_SAMPLE_COMPOSITION_TIME_OFFSET_PRESENT_FLAG_MASK;
            }

            flags
        };

        output.put_u8(0);
        output.put_uint(u64::from(flags), 3);

        output.put_u32(
            self.samples
                .len()
                .try_into()
                .expect("less than u32::MAX samples"),
        );

        output.put_i32(self.data_offset);

        for sample in self.samples {
            output.put_u32(sample.duration());
            output.put_u32(
                sample
                    .data_length_bytes()
                    .try_into()
                    .expect("sample data length to be less than u32::MAX bytes long"),
            );
            output.put_u32(sample_to_flags(sample));

            if is_any_sample_has_composition_offset {
                output.put_u32(sample.composite_time_offset());
            }
        }
    }
}

const fn sample_to_flags(track_sample: &Sample<StreamTimescale>) -> u32 {
    const IS_NON_SYNC_FLAGS: u32 = 1 << 16;
    const IS_SYNC_FLAGS: u32 = 0;

    if track_sample.is_sync() {
        IS_SYNC_FLAGS
    } else {
        IS_NON_SYNC_FLAGS
    }
}
