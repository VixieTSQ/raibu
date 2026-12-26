use super::{Box, BoxContainer};
use bytes::{Buf, BufMut, Bytes, BytesMut};
use raibu_shared::codecs::{self, four_cc};

pub trait SampleEntry {
    const BOX_TYPE: u32;

    fn serialized_length_bytes(&self) -> usize;

    fn serialize(self, output: &mut BytesMut);

    fn maximum_bitrate(&self) -> u32;
    fn average_bitrate(&self) -> u32;

    fn is_audio_sample_entry_v1(&self) -> bool {
        false
    }
}

pub struct SampleEntryContainer<S> {
    pub(super) data_reference_index: u16,
    pub(super) inner: S,
}

impl<S: SampleEntry> Box for SampleEntryContainer<S> {
    const BOX_TYPE: u32 = S::BOX_TYPE;

    fn serialized_length_bytes(&self) -> usize {
        6 + 2
            + self.inner.serialized_length_bytes()
            + BoxContainer(BitRateBox {
                decoding_buffer_size_bytes: 0,
                maximum_bitrate: self.inner.maximum_bitrate(),
                average_bitrate: self.inner.average_bitrate(),
            })
            .serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_bytes(0, 6);
        output.put_u16(self.data_reference_index);

        let bitrate = BoxContainer(BitRateBox {
            decoding_buffer_size_bytes: 0,
            maximum_bitrate: self.inner.maximum_bitrate(),
            average_bitrate: self.inner.average_bitrate(),
        });

        self.inner.serialize(output);

        bitrate.serialize(output);
    }
}

struct BitRateBox {
    decoding_buffer_size_bytes: u32,
    maximum_bitrate: u32,
    average_bitrate: u32,
}

impl Box for BitRateBox {
    const BOX_TYPE: u32 = four_cc(b"btrt");

    fn serialized_length_bytes(&self) -> usize {
        4 + 4 + 4
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u32(self.decoding_buffer_size_bytes);

        output.put_u32(self.maximum_bitrate);
        output.put_u32(self.average_bitrate);
    }
}

pub trait VisualSampleEntry {
    const BOX_TYPE: u32;

    fn serialized_length_bytes(&self) -> usize;

    fn serialize(self, output: &mut BytesMut);
}

pub struct VisualSampleEntryContainer<V> {
    pub width: u16,
    pub height: u16,
    pub horiz_resolution: u32,
    pub vert_resolution: u32,
    pub frame_count: u16,
    pub compressor_name: &'static str,
    pub depth: u16,
    pub inner: V,
}

impl<V> VisualSampleEntryContainer<V> {
    pub const DEFAULT_HORIZ_RESOLUTION: u32 = 0x0048_0000;
    pub const DEFAULT_VERT_RESOLUTION: u32 = 0x0048_0000;

    pub const DEFAULT_FRAME_COUNT: u16 = 1;

    pub const DEFAULT_DEPTH: u16 = 0x0018;
}

impl<V: VisualSampleEntry> SampleEntry for VisualSampleEntryContainer<V> {
    const BOX_TYPE: u32 = V::BOX_TYPE;

    fn serialized_length_bytes(&self) -> usize {
        2 + 2 + (4 * 3) + 2 + 2 + 4 + 4 + 4 + 2 + 32 + 2 + 2 + self.inner.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u16(0);
        output.put_u16(0);
        output.put_bytes(0, 4 * 3);

        output.put_u16(self.width);
        output.put_u16(self.height);

        output.put_u32(self.horiz_resolution);
        output.put_u32(self.vert_resolution);

        output.put_u32(0);

        output.put_u16(self.frame_count);

        let compressor_name_length_bytes: u8 = self
            .compressor_name
            .len()
            .try_into()
            .ok()
            .filter(|&len| len <= 31)
            .expect("compressor name to be less than 32 bytes long");
        output.put_u8(compressor_name_length_bytes);
        output.put(self.compressor_name.as_bytes());
        output.put_bytes(0, usize::from(31 - compressor_name_length_bytes));

        output.put_u16(self.depth);

        output.put_i16(-1);

        self.inner.serialize(output);
    }

    fn average_bitrate(&self) -> u32 {
        1_000_000
    }

    fn maximum_bitrate(&self) -> u32 {
        1_000_000
    }
}

pub trait AudioSampleEntry {
    const BOX_TYPE: u32;

    fn serialized_length_bytes(&self) -> usize;

    fn serialize(self, output: &mut BytesMut);
}

pub struct AudioSampleEntryContainer<A> {
    pub channel_count: u16,
    pub sample_size: u16,
    pub sample_rate: u32,
    pub inner: A,
}

impl<A> AudioSampleEntryContainer<A> {
    // pub const DEFAULT_CHANNEL_COUNT: u16 = 2;
    pub const DEFAULT_SAMPLE_SIZE: u16 = 16;
}

impl<A: AudioSampleEntry> SampleEntry for AudioSampleEntryContainer<A> {
    const BOX_TYPE: u32 = A::BOX_TYPE;

    fn serialized_length_bytes(&self) -> usize {
        8 + 2
            + 2
            + 2
            + 2
            + 4
            + if self.is_audio_sample_entry_v1() {
                BoxContainer(SampleRateBox {
                    sampling_rate: self.sample_rate,
                })
                .serialized_length_bytes()
            } else {
                0
            }
            + self.inner.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        let fixed_point_sample_rate = self.sample_rate.checked_mul(0x10000);

        if fixed_point_sample_rate.is_some() {
            output.put_u64(0);
        } else {
            output.put_u16(1);
            output.put_bytes(0, 6);
        }

        output.put_u16(self.channel_count);
        output.put_u16(self.sample_size);

        output.put_u16(0);
        output.put_u16(0);

        if let Some(fixed_point_sample_rate) = fixed_point_sample_rate {
            output.put_u32(fixed_point_sample_rate);
        } else {
            output.put_u32(self.sample_rate.wrapping_mul(0x10000));

            BoxContainer(SampleRateBox {
                sampling_rate: self.sample_rate,
            })
            .serialize(output);
        }

        self.inner.serialize(output);
    }

    fn is_audio_sample_entry_v1(&self) -> bool {
        self.sample_rate.checked_mul(0x10000).is_none()
    }

    fn average_bitrate(&self) -> u32 {
        128_825
    }

    fn maximum_bitrate(&self) -> u32 {
        128_825
    }
}

pub struct SampleRateBox {
    pub sampling_rate: u32,
}

impl Box for SampleRateBox {
    const BOX_TYPE: u32 = four_cc(b"srat");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + 4
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0); // ???
        output.put_uint(0, 3);

        output.put_u32(self.sampling_rate);
    }
}

pub struct Mp4AudioSampleEntry {
    pub elementary_stream_descriptor: BoxContainer<ElementaryStreamDescriptorBox>,
}

impl AudioSampleEntry for Mp4AudioSampleEntry {
    const BOX_TYPE: u32 = four_cc(b"mp4a");

    fn serialized_length_bytes(&self) -> usize {
        self.elementary_stream_descriptor.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        self.elementary_stream_descriptor.serialize(output);
    }
}

pub struct ElementaryStreamDescriptorBox {
    pub elementary_stream_descriptor: DescriptorContainer<ElementaryStreamDescriptor>,
}

impl Box for ElementaryStreamDescriptorBox {
    const BOX_TYPE: u32 = four_cc(b"esds");

    fn serialized_length_bytes(&self) -> usize {
        1 + 3 + self.elementary_stream_descriptor.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);
        output.put_uint(0, 3);

        self.elementary_stream_descriptor.serialize(output);
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ObjectType {
    Aac,
}

impl From<ObjectType> for u8 {
    fn from(val: ObjectType) -> Self {
        match val {
            ObjectType::Aac => 0x40,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum StreamType {
    Audio,
}

impl From<ObjectType> for StreamType {
    fn from(value: ObjectType) -> Self {
        match value {
            ObjectType::Aac => Self::Audio,
        }
    }
}

impl From<StreamType> for u8 {
    fn from(val: StreamType) -> Self {
        match val {
            StreamType::Audio => 0x05,
        }
    }
}

impl StreamType {
    pub const fn get_average_bitrate(self) -> u32 {
        match self {
            Self::Audio => 128_825,
        }
    }

    pub const fn get_maximum_bitrate(self) -> u32 {
        match self {
            Self::Audio => 128_825,
        }
    }
}

pub trait Descriptor {
    const TAG: u8;

    fn serialized_length_bytes(&self) -> usize;

    fn serialize(self, output: &mut BytesMut);
}

pub struct DescriptorContainer<D> {
    pub inner: D,
}

impl<D> DescriptorContainer<D> {
    const fn class_size_length_bytes(length_bytes: u64) -> u8 {
        match length_bytes {
            0..=0x7f => 1,
            0x80..=0x3fff => 2,
            0x4000..=0x001f_ffff => 3,
            0x0020_0000..=0x0FFF_FFFF => 4,
            0x1000_0000..=0x0007_FFFF_FFFF => 5,
            0x0008_0000_0000..=0x03FF_FFFF_FFFF => 6,
            0x0400_0000_0000..=0x0001_FFFF_FFFF_FFFF => 7,
            0x0002_0000_0000_0000..=0x00FF_FFFF_FFFF_FFFF => 8,
            0x0100_0000_0000_0000..=0x7FFF_FFFF_FFFF_FFFF => 9,
            0x8000_0000_0000_0000..=0xFFFF_FFFF_FFFF_FFFF => 10,
        }
    }

    fn to_class_size(length_bytes: u64) -> (u128, u8) {
        let varint_length_bytes = Self::class_size_length_bytes(length_bytes);

        let mut class_size_repr: u128 = 0;
        for i in 0..varint_length_bytes {
            let mut byte = u8::try_from(length_bytes >> ((varint_length_bytes - i - 1) * 7))
                .unwrap()
                & 0b0111_1111;

            if i < varint_length_bytes - 1 {
                byte |= 0b1000_0000;
            }

            class_size_repr |= u128::from(byte) << (i * 8);
        }

        (class_size_repr, varint_length_bytes)
    }
}

impl<D: Descriptor> DescriptorContainer<D> {
    pub fn serialized_length_bytes(&self) -> usize {
        let inner_length_bytes = self.inner.serialized_length_bytes();

        1 + usize::from(Self::class_size_length_bytes(inner_length_bytes as u64))
            + inner_length_bytes
    }

    pub fn serialize(self, output: &mut BytesMut) {
        output.put_u8(D::TAG);

        {
            let inner_length_bytes = self.inner.serialized_length_bytes();
            let (class_size, varint_number_of_bytes) =
                Self::to_class_size(inner_length_bytes as u64);

            output.put_slice(&class_size.to_be_bytes()[usize::from(16 - varint_number_of_bytes)..]);
        }

        self.inner.serialize(output);
    }
}

pub struct ElementaryStreamDescriptor {
    pub stream_id: u16,
    pub stream_priority: u8,
    pub decoder_config_descriptor: DescriptorContainer<DecoderConfigDescriptor>,
    pub sync_layer_config_descriptor: DescriptorContainer<SyncLayerConfigDescriptor>,
}

impl Descriptor for ElementaryStreamDescriptor {
    const TAG: u8 = 0x03;

    fn serialized_length_bytes(&self) -> usize {
        2 + 1
            + self.decoder_config_descriptor.serialized_length_bytes()
            + self.sync_layer_config_descriptor.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u16(self.stream_id);

        assert!(self.stream_priority <= 0b11111);
        output.put_u8(self.stream_priority);

        self.decoder_config_descriptor.serialize(output);
        self.sync_layer_config_descriptor.serialize(output);
    }
}

pub struct DecoderConfigDescriptor {
    pub object_type: ObjectType,
    pub decoder_specific_info_descriptor: DescriptorContainer<DecoderSpecificInfoDescriptor>,
}

impl Descriptor for DecoderConfigDescriptor {
    const TAG: u8 = 0x04;

    fn serialized_length_bytes(&self) -> usize {
        1 + 1
            + 3
            + 4
            + 4
            + self
                .decoder_specific_info_descriptor
                .serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        let stream_type = StreamType::from(self.object_type);
        output.put_u8(self.object_type.into());

        let stream_type_bits: u8 = stream_type.into();
        output.put_u8((stream_type_bits << 2) | 1);

        output.put_uint(0, 3);

        output.put_u32(stream_type.get_average_bitrate());
        output.put_u32(stream_type.get_maximum_bitrate());

        self.decoder_specific_info_descriptor.serialize(output);
    }
}

pub struct DecoderSpecificInfoDescriptor {
    pub info: Bytes,
}

impl Descriptor for DecoderSpecificInfoDescriptor {
    const TAG: u8 = 0x05;

    fn serialized_length_bytes(&self) -> usize {
        self.info.remaining()
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put(self.info);
    }
}

pub struct SyncLayerConfigDescriptor {}

impl Descriptor for SyncLayerConfigDescriptor {
    const TAG: u8 = 0x06;

    fn serialized_length_bytes(&self) -> usize {
        1
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(2);
    }
}

pub struct AvcSampleEntry {
    pub avc_configuration_box: BoxContainer<AvcConfigurationBox>,
}

impl VisualSampleEntry for AvcSampleEntry {
    const BOX_TYPE: u32 = four_cc(b"avc1");

    fn serialized_length_bytes(&self) -> usize {
        self.avc_configuration_box.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        self.avc_configuration_box.serialize(output);
    }
}

pub struct AvcConfigurationBox {
    pub avc_decoder_configuration_record: Bytes,
}

impl Box for AvcConfigurationBox {
    const BOX_TYPE: u32 = four_cc(b"avcC");

    fn serialized_length_bytes(&self) -> usize {
        self.avc_decoder_configuration_record.remaining()
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put(self.avc_decoder_configuration_record);
    }
}

pub struct OpusSampleEntry {
    pub opus_specific_box: BoxContainer<OpusSpecificBox>,
}

impl AudioSampleEntry for OpusSampleEntry {
    const BOX_TYPE: u32 = four_cc(b"Opus");

    fn serialized_length_bytes(&self) -> usize {
        self.opus_specific_box.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        self.opus_specific_box.serialize(output);
    }
}

pub struct OpusSpecificBox {
    pub configuration: codecs::opus::Configuration,
}

impl Box for OpusSpecificBox {
    const BOX_TYPE: u32 = four_cc(b"dOps");

    fn serialized_length_bytes(&self) -> usize {
        1 + self.configuration.as_id_header().remaining() - 9
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u8(0);

        output.put(self.configuration.into_id_header().split_off(9));
    }
}

pub struct Av1SampleEntry {
    pub config: BoxContainer<AV1CodecConfigurationBox>,
}

impl VisualSampleEntry for Av1SampleEntry {
    const BOX_TYPE: u32 = four_cc(b"av01");

    fn serialized_length_bytes(&self) -> usize {
        self.config.serialized_length_bytes()
    }

    fn serialize(self, output: &mut BytesMut) {
        self.config.serialize(output);
    }
}

pub struct AV1CodecConfigurationBox {
    pub config: codecs::av1::Configuration,
}

impl Box for AV1CodecConfigurationBox {
    const BOX_TYPE: u32 = four_cc(b"av1C");

    fn serialized_length_bytes(&self) -> usize {
        self.config.as_configuration_record().remaining()
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put(self.config.into_inner());
    }
}
