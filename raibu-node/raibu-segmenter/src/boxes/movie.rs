use super::{Box, BoxContainer};
use bytes::{BufMut, BytesMut};
use raibu_shared::codecs::four_cc;
use sample_entry::{SampleEntry, SampleEntryContainer};

pub mod sample_entry;

pub struct MovieBox<S> {
    pub header: BoxContainer<MovieHeaderBox>,
    pub track: BoxContainer<TrackBox<S>>,
    pub extends: BoxContainer<MovieExtendsBox>,
}

impl<S: SampleEntry> Box for MovieBox<S> {
    const BOX_TYPE: u32 = four_cc(b"moov");

    fn serialized_length_bytes(&self) -> usize {
        self.header.serialized_length_bytes()
            + self.track.serialized_length_bytes()
            + self.extends.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        self.header.serialize(output);
        self.track.serialize(output);
        self.extends.serialize(output);
    }
}

pub struct MovieHeaderBox {
    pub creation_time: u32,
    pub modification_time: u32,
    pub clock_rate_hertz: u32,
    pub duration: u32,
    pub rate: i32,
    pub volume: i16,
    pub matrix: &'static [i32; 9],
    pub next_track_id: u32,
}

impl MovieHeaderBox {
    pub const DEFAULT_RATE: i32 = 0x0001_0000;
    pub const DEFAULT_VOLUME: i16 = 0x0100;

    pub const DEFAULT_MATRIX: [i32; 9] = [0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];
}

impl Box for MovieHeaderBox {
    const BOX_TYPE: u32 = four_cc(b"mvhd");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4 + 4 + 4 + 4 + 4 + 2 + 2 + (4 * 2) + (4 * 9) + (4 * 6) + 4
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        output.put_u32(self.creation_time);
        output.put_u32(self.modification_time);
        output.put_u32(self.clock_rate_hertz);
        output.put_u32(self.duration);

        output.put_i32(self.rate);
        output.put_i16(self.volume);

        output.put_u16(0);
        output.put_u32(0);
        output.put_u32(0);

        for num in self.matrix {
            output.put_i32(*num);
        }

        for num in [0_u32, 0_u32, 0_u32, 0_u32, 0_u32, 0_u32] {
            output.put_u32(num);
        }

        output.put_u32(self.next_track_id);
    }
}

pub struct TrackBox<S> {
    pub header: BoxContainer<TrackHeaderBox>,
    pub media: BoxContainer<MediaBox<S>>,
}

impl<S: SampleEntry> Box for TrackBox<S> {
    const BOX_TYPE: u32 = four_cc(b"trak");

    fn serialized_length_bytes(&self) -> usize {
        self.header.serialized_length_bytes() + self.media.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        self.header.serialize(output);
        self.media.serialize(output);
    }
}

pub struct TrackHeaderBox {
    pub flags: TrackHeaderFlags,
    pub creation_time: u32,
    pub modification_time: u32,
    pub track_id: u32,
    pub duration: u32,
    pub layer: i16,
    pub alternate_group: i16,
    pub volume: i16,
    pub matrix: &'static [i32; 9],
    pub width: u16,
    pub height: u16,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Copy)]
pub struct TrackHeaderFlags {
    pub enabled: bool,
    pub in_movie: bool,
    pub in_preview: bool,
    pub size_is_aspect_ratio: bool,
}

impl TrackHeaderBox {
    pub const DEFAULT_LAYER: i16 = 0;
    pub const DEFAULT_ALTERNATE_GROUP: i16 = 0;

    pub const DEFAULT_VOLUME_AUDIO_TRACK: i16 = 0x0100;
    pub const DEFAULT_VOLUME_VIDEO_TRACK: i16 = 0;

    pub const DEFAULT_MATRIX: [i32; 9] = [0x0001_0000, 0, 0, 0, 0x0001_0000, 0, 0, 0, 0x4000_0000];
}

impl Box for TrackHeaderBox {
    const BOX_TYPE: u32 = four_cc(b"tkhd");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4 + 4 + 4 + 4 + 4 + (4 * 2) + 2 + 2 + 2 + 2 + (4 * 9) + 4 + 4
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(u64::from(self.flags.to_bit_flags()), 3);

        output.put_u32(self.creation_time);
        output.put_u32(self.modification_time);
        output.put_u32(self.track_id);
        output.put_u32(0);
        output.put_u32(self.duration);

        output.put_u32(0);
        output.put_u32(0);

        output.put_i16(self.layer);
        output.put_i16(self.alternate_group);
        output.put_i16(self.volume);

        output.put_u16(0);

        for num in self.matrix {
            output.put_i32(*num);
        }

        output.put_u16(self.width);
        output.put_u16(0);
        output.put_u16(self.height);
        output.put_u16(0);
    }
}

impl TrackHeaderFlags {
    const ENABLE_FLAG_MASK: u32 = 0x1;
    const IN_MOVIE_FLAG_MASK: u32 = 0x2;
    const IN_PREVIEW_FLAG_MASK: u32 = 0x4;
    const SIZE_IS_ASPECT_RATIO_FLAG_MASK: u32 = 0x8;

    const fn to_bit_flags(self) -> u32 {
        let mut flags = 0;

        if self.enabled {
            flags |= Self::ENABLE_FLAG_MASK;
        }
        if self.in_movie {
            flags |= Self::IN_MOVIE_FLAG_MASK;
        }
        if self.in_preview {
            flags |= Self::IN_PREVIEW_FLAG_MASK;
        }
        if self.size_is_aspect_ratio {
            flags |= Self::SIZE_IS_ASPECT_RATIO_FLAG_MASK;
        }

        flags
    }
}

pub struct MediaBox<S> {
    pub header: BoxContainer<MediaHeaderBox>,
    pub handler: BoxContainer<HandlerBox>,
    pub information: BoxContainer<MediaInformationBox<S>>,
}

impl<S: SampleEntry> Box for MediaBox<S> {
    const BOX_TYPE: u32 = four_cc(b"mdia");

    fn serialized_length_bytes(&self) -> usize {
        self.header.serialized_length_bytes()
            + self.handler.serialized_length_bytes()
            + self.information.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        self.header.serialize(output);
        self.handler.serialize(output);
        self.information.serialize(output);
    }
}

pub struct MediaHeaderBox {
    pub creation_time: u32,
    pub modification_time: u32,
    pub clock_rate_hertz: u32,
    pub duration: u32,
    pub language: u16,
}

impl Box for MediaHeaderBox {
    const BOX_TYPE: u32 = four_cc(b"mdhd");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4 + 4 + 4 + 4 + 2 + 2
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        output.put_u32(self.creation_time);
        output.put_u32(self.modification_time);
        output.put_u32(self.clock_rate_hertz);
        output.put_u32(self.duration);

        output.put_u16(self.language);

        output.put_u16(0);
    }
}

pub struct HandlerBox {
    pub handler_type: u32,
    pub name: &'static str,
}

impl Box for HandlerBox {
    const BOX_TYPE: u32 = four_cc(b"hdlr");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4 + 4 + (4 * 3) + (self.name.len() + 1)
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        output.put_u32(0);

        output.put_u32(self.handler_type);

        output.put_u32(0);
        output.put_u32(0);
        output.put_u32(0);

        output.put(self.name.as_bytes());
        output.put_u8(0);
    }
}

pub struct MediaInformationBox<S> {
    pub header: MediaInformationHeaderBox,
    pub sample_table: BoxContainer<SampleTableBox<S>>,
    pub data_information: BoxContainer<DataInformationBox>,
}

impl<S: SampleEntry> Box for MediaInformationBox<S> {
    const BOX_TYPE: u32 = four_cc(b"minf");

    fn serialized_length_bytes(&self) -> usize {
        let header_length_bytes = match &self.header {
            MediaInformationHeaderBox::Video(video) => video.serialized_length_bytes(),
            MediaInformationHeaderBox::Audio(audio) => audio.serialized_length_bytes(),
        };

        header_length_bytes
            + self.sample_table.serialized_length_bytes()
            + self.data_information.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        match self.header {
            MediaInformationHeaderBox::Video(video) => video.serialize(output),
            MediaInformationHeaderBox::Audio(audio) => audio.serialize(output),
        }

        self.sample_table.serialize(output);
        self.data_information.serialize(output);
    }
}

pub enum MediaInformationHeaderBox {
    Video(BoxContainer<VideoMediaHeaderBox>),
    Audio(BoxContainer<SoundMediaHeaderBox>),
}

pub struct VideoMediaHeaderBox {
    pub graphics_mode: u16,
    pub op_color: [u16; 3],
}

impl VideoMediaHeaderBox {
    pub const DEFAULT_GRAPHICS_MODE: u16 = 0;
    pub const DEFAULT_OP_COLOR: [u16; 3] = [0, 0, 0];
}

impl Box for VideoMediaHeaderBox {
    const BOX_TYPE: u32 = four_cc(b"vmhd");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 2 + (2 * 3)
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(1, 3);

        output.put_u16(self.graphics_mode);

        for num in self.op_color {
            output.put_u16(num);
        }
    }
}

pub struct SoundMediaHeaderBox {
    pub balance: i16,
}

impl SoundMediaHeaderBox {
    pub const DEFAULT_BALANCE: i16 = 0;
}

impl Box for SoundMediaHeaderBox {
    const BOX_TYPE: u32 = four_cc(b"smhd");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 2 + 2
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        output.put_i16(self.balance);
        output.put_u16(0);
    }
}

pub struct SampleTableBox<S> {
    pub description: BoxContainer<SampleDescriptionBox<S>>,
    pub time_to_sample: BoxContainer<TimeToSampleBox>,
    pub sample_size: BoxContainer<SampleSizeBox>,
    pub sample_to_chunk: BoxContainer<SampleToChunkBox>,
    pub chunk_offset: BoxContainer<ChunkOffsetBox>,
}

impl<S: SampleEntry> Box for SampleTableBox<S> {
    const BOX_TYPE: u32 = four_cc(b"stbl");

    fn serialized_length_bytes(&self) -> usize {
        self.description.serialized_length_bytes()
            + self.time_to_sample.serialized_length_bytes()
            + self.sample_size.serialized_length_bytes()
            + self.sample_to_chunk.serialized_length_bytes()
            + self.chunk_offset.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        self.description.serialize(output);

        self.time_to_sample.serialize(output);
        self.sample_size.serialize(output);
        self.sample_to_chunk.serialize(output);
        self.chunk_offset.serialize(output);
    }
}

pub struct SampleDescriptionBox<S> {
    pub sample_entry: BoxContainer<SampleEntryContainer<S>>,
}

impl<S> SampleDescriptionBox<S> {
    pub const fn new(sample_entry: S) -> Self {
        Self {
            sample_entry: BoxContainer(SampleEntryContainer {
                data_reference_index: 1,
                inner: sample_entry,
            }),
        }
    }
}

impl<S: SampleEntry> Box for SampleDescriptionBox<S> {
    const BOX_TYPE: u32 = four_cc(b"stsd");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4 + self.sample_entry.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(u8::from(
            self.sample_entry.0.inner.is_audio_sample_entry_v1(),
        ));
        output.put_uint(0, 3);

        output.put_u32(1);

        self.sample_entry.serialize(output);
    }
}

pub struct TimeToSampleBox {}

impl Box for TimeToSampleBox {
    const BOX_TYPE: u32 = four_cc(b"stts");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        output.put_u32(0);
    }
}

pub struct SampleSizeBox {}

impl Box for SampleSizeBox {
    const BOX_TYPE: u32 = four_cc(b"stsz");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4 + 4
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        output.put_u32(0);
        output.put_u32(0);
    }
}

pub struct SampleToChunkBox {}

impl Box for SampleToChunkBox {
    const BOX_TYPE: u32 = four_cc(b"stsc");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        output.put_u32(0);
    }
}

pub struct ChunkOffsetBox {}

impl Box for ChunkOffsetBox {
    const BOX_TYPE: u32 = four_cc(b"stco");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        output.put_u32(0);
    }
}

pub struct DataInformationBox {
    pub reference: BoxContainer<DataReferenceBox>,
}

impl Box for DataInformationBox {
    const BOX_TYPE: u32 = four_cc(b"dinf");

    fn serialized_length_bytes(&self) -> usize {
        self.reference.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        self.reference.serialize(output);
    }
}

pub struct DataReferenceBox {
    pub url: BoxContainer<DataEntryUrlBox>,
}

impl Box for DataReferenceBox {
    const BOX_TYPE: u32 = four_cc(b"dref");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4 + self.url.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        output.put_u32(1);

        self.url.serialize(output);
    }
}

pub struct DataEntryUrlBox {}

impl Box for DataEntryUrlBox {
    const BOX_TYPE: u32 = four_cc(b"url ");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(1, 3);
    }
}

pub struct MovieExtendsBox {
    pub track: BoxContainer<TrackExtendsBox>,
}

impl Box for MovieExtendsBox {
    const BOX_TYPE: u32 = four_cc(b"mvex");

    fn serialized_length_bytes(&self) -> usize {
        self.track.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        self.track.serialize(output);
    }
}

pub struct TrackExtendsBox {
    pub track_id: u32,
}

impl Box for TrackExtendsBox {
    const BOX_TYPE: u32 = four_cc(b"trex");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4 + 4 + 4 + 4 + 4
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        output.put_u32(self.track_id);

        output.put_u32(1);
        output.put_u32(0);
        output.put_u32(0);
        output.put_u32(0);
    }
}
