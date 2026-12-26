use bytes::{Buf, BufMut, BytesMut};
use raibu_shared::{codecs::four_cc, convert::IntoUsize64Ext};

use crate::sample::{Sample, StreamTimescale};

pub mod codecs;
pub mod movie;
pub mod movie_fragment;

pub trait Box {
    const BOX_TYPE: u32;

    fn serialized_length_bytes(&self) -> usize;

    fn serialize(self, output: &mut BytesMut);
}

pub struct BoxContainer<B>(pub B);

impl<B: Box> BoxContainer<B> {
    const EXTENDED_BOX_TYPE: u32 = four_cc(b"uuid");

    pub fn serialized_length_bytes(&self) -> usize {
        let length_bytes = self.0.serialized_length_bytes() + 8;

        if length_bytes > u32::MAX.into_usize() {
            length_bytes + 4
        } else {
            length_bytes
        }
    }

    pub fn serialize(self, output: &mut BytesMut) {
        let original_length_bytes = output.remaining();
        let length_bytes = self.serialized_length_bytes();

        let small_size = u32::try_from(length_bytes);
        if let Ok(small_size) = small_size {
            output.put_u32(small_size);
        } else {
            output.put_u32(1);
        }

        debug_assert_ne!(B::BOX_TYPE, Self::EXTENDED_BOX_TYPE);
        output.put_u32(B::BOX_TYPE);

        if small_size.is_err() {
            output.put_u64(length_bytes as u64);
        }

        self.0.serialize(output);

        debug_assert_eq!(
            output.remaining() - original_length_bytes,
            length_bytes,
            "On box {}",
            &*String::from_utf8_lossy(&B::BOX_TYPE.to_be_bytes())
        );
    }
}

pub struct FileTypeBox {
    pub major_brand: u32,
    pub minor_brand: u32,
    pub compatible_brands: &'static [u32],
}

impl Box for FileTypeBox {
    const BOX_TYPE: u32 = four_cc(b"ftyp");

    fn serialized_length_bytes(&self) -> usize {
        4 + 4 + (self.compatible_brands.len() * 4)
    }

    fn serialize(self, output: &mut BytesMut) {
        output.put_u32(self.major_brand);
        output.put_u32(self.minor_brand);

        for compatible_brand in self.compatible_brands {
            output.put_u32(*compatible_brand);
        }
    }
}

pub struct MovieDataBox<'a> {
    pub data: &'a mut [Sample<StreamTimescale>],
}

impl Box for MovieDataBox<'_> {
    const BOX_TYPE: u32 = four_cc(b"mdat");

    fn serialized_length_bytes(&self) -> usize {
        self.data
            .iter()
            .fold(0, |total, sample| total + sample.data_length_bytes())
    }

    fn serialize(self, output: &mut BytesMut) {
        for sample in self.data {
            output.put(sample.data());
        }
    }
}
