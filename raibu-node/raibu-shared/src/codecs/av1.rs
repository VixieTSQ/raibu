mod configuration;
mod temporal_unit;

use std::{fmt, ops::Deref};

use bytes::{Buf, BufMut, Bytes, BytesMut};
pub use configuration::{Configuration, Error as ConfigurationError};
pub use temporal_unit::{Error as TemportalUnitError, TemporalUnit};
use thiserror::Error;

use crate::convert::IntoUsize64Ext;

pub const CLOCK_RATE_HERTZ: u32 = 90000;

#[derive(Clone, PartialEq, Eq)]
pub struct Obu {
    data: Bytes,
}

impl Obu {
    pub fn into_inner(self) -> Bytes {
        self.data
    }
}

impl Deref for Obu {
    type Target = Bytes;

    fn deref(&self) -> &Self::Target {
        &self.data
    }
}

impl fmt::Debug for Obu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Obu").finish()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Leb128(pub u64);

impl Leb128 {
    #[must_use]
    pub fn length_bytes(self) -> u8 {
        match self.0 {
            0..=0x7f => 1,
            0x80..=0x3fff => 2,
            0x4000..=0x001f_ffff => 3,
            0x0020_0000..=0x0FFF_FFFF => 4,
            0x1000_0000..=0x0007_FFFF_FFFF => 5,
            0x0008_0000_0000..=0x03FF_FFFF_FFFF => 6,
            0x0400_0000_0000..=0x0001_FFFF_FFFF_FFFF => 7,
            0x0002_0000_0000_0000..=0x00FF_FFFF_FFFF_FFFF => 8,
            0x0100_0000_0000_0000.. => unreachable!(),
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    pub fn write(mut self, output: &mut BytesMut) {
        let original_length = output.remaining();

        let length = self.length_bytes();
        output.reserve(length.into());

        for index in 1..=length {
            let mut current_byte = (self.0 as u8) & 0b0111_1111;
            self.0 >>= 7;

            if index != length {
                current_byte |= 0b1000_0000;
            }

            output.put_u8(current_byte);
        }

        debug_assert_eq!(output.remaining() - original_length, length.into());
    }

    /// Reads a `Leb128` encoded value from `Input`, consuming the amount of bytes
    /// used by the encoding.
    ///
    /// # Errors
    ///
    /// This will return an error if the `Leb128` encoded value contains
    /// syntax errors.
    pub fn read(input: &mut Bytes) -> Result<Self, Leb128DecodeError> {
        let mut value = 0;

        for index in 0..8 {
            if !input.has_remaining() {
                return Err(Leb128DecodeError);
            }

            let byte = input.get_u8();
            value |= u64::from(byte & 0x7f) << (index * 7);

            if byte & 0x80 == 0 {
                break;
            }
        }

        Ok(Self(value))
    }
}

impl TryFrom<u64> for Leb128 {
    type Error = Leb128EncodeError;

    fn try_from(value: u64) -> Result<Self, Self::Error> {
        if value > 0x7FFF_FFFF_FFFF_FFFF {
            return Err(Leb128EncodeError);
        }

        Ok(Self(value))
    }
}

#[derive(Debug, Error)]
#[error("Cannot encode a value as a Leb128 larger than what is representable in 56 bits")]
pub struct Leb128EncodeError;

#[derive(Debug, Error)]
#[error("Buffer was smaller than expected for the encoded value")]
pub struct Leb128DecodeError;

struct ObuIter<'a>(&'a mut Bytes);

impl<'a> ObuIter<'a> {
    pub const fn new(data: &'a mut Bytes) -> Self {
        Self(data)
    }
}

impl Iterator for ObuIter<'_> {
    type Item = Result<ObuIterResult, ObuIterError>;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.0.has_remaining() {
            return None;
        }

        let mut data = self.0.clone();

        let header_byte = data.get_u8();

        let obu_type = ObuType::from((header_byte & 0b0111_1000) >> 3);
        let is_extended_header = (header_byte & 0b0000_0100) != 0;

        let has_size_field = (header_byte & 0b0000_0010) != 0;
        if !has_size_field {
            return Some(Err(ObuIterError::NoSizeField));
        }

        if is_extended_header {
            if !data.has_remaining() {
                return Some(Err(ObuIterError::TooSmall));
            }

            data.advance(1);
        }

        let Ok(Leb128(obu_size_bytes)) = Leb128::read(&mut data) else {
            return Some(Err(ObuIterError::TooSmall));
        };
        let obu_size_bytes = obu_size_bytes.into_usize();

        if data.remaining() < obu_size_bytes {
            return Some(Err(ObuIterError::TooSmall));
        }

        let obu = self
            .0
            .split_to(obu_size_bytes + (self.0.remaining() - data.remaining()));

        if matches!(obu_type, ObuType::TemporalDelimiter | ObuType::TileList) {
            return self.next();
        }

        Some(Ok(ObuIterResult {
            obu_type,
            whole_obu: Obu { data: obu },
            payload: data,
        }))
    }
}

#[derive(Debug)]
enum ObuType {
    SequenceHeader,
    TemporalDelimiter,
    FrameHeader,
    TileGroup,
    Metadata,
    Frame,
    RedundantFrameHeader,
    TileList,
    Padding,
    Other,
}

impl From<u8> for ObuType {
    fn from(value: u8) -> Self {
        match value {
            1 => Self::SequenceHeader,
            2 => Self::TemporalDelimiter,
            3 => Self::FrameHeader,
            4 => Self::TileGroup,
            5 => Self::Metadata,
            6 => Self::Frame,
            7 => Self::RedundantFrameHeader,
            8 => Self::TileList,
            15 => Self::Padding,
            _ => Self::Other,
        }
    }
}

struct ObuIterResult {
    pub obu_type: ObuType,
    pub whole_obu: Obu,
    pub payload: Bytes,
}

#[derive(Debug, Error)]
pub enum ObuIterError {
    #[error("AV1 bitstream was too small to parse")]
    TooSmall,
    #[error("Bitstream contained an OBU without a size field")]
    NoSizeField,
}

#[cfg(test)]
mod tests {
    use bytes::BytesMut;

    use crate::codecs::av1::Leb128;

    #[test]
    fn uvlc() {
        let tests: [(&[u8], u64); 5] = [
            (&[0x87, 0xad, 0x4b], 1_234_567),
            (&[0x7f], 127),
            (&[0xfe, 0xbf, 0xc9, 0xb6, 0x2], 651_321_342),
            (&[0xff, 0xff, 0xff, 0xff, 0xf], ((1 << 32) - 1)),
            (&[0x87, 0x0b], 1415),
        ];

        for (answer, test) in tests {
            let mut buffer = BytesMut::new();
            Leb128(test).write(&mut buffer);

            assert_eq!(&*buffer, answer);
        }
    }
}
