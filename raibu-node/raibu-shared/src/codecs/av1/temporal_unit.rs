use std::{fmt, io, sync::Arc};

use bytes::{Buf, Bytes};
use thiserror::Error;

use crate::{
    bit_stream::BitStream,
    codecs::av1::{Obu, ObuIter, ObuIterError, ObuType},
    time::Timestamp,
};

#[derive(Clone, PartialEq, Eq)]
pub struct TemporalUnit {
    decoding_timestamp: Timestamp,
    bit_stream: Bytes,
    obus: Arc<[Obu]>,
    is_sync: bool,
}

impl TemporalUnit {
    /// Takes a bit stream of a sequence of OBUs and deserializes it into a [`TemporalUnit`].
    ///
    /// # Errors
    ///
    /// May return an error if the bitstream contains syntax errors.
    pub fn deserialize_from_bit_stream(
        decoding_timestamp: Timestamp,
        data: &mut Bytes,
    ) -> Result<Self, Error> {
        let bit_stream = data.clone();

        let mut contains_sequence_header = false;
        let mut contains_keyframe = false;

        // TODO: Empty temporal units?
        let mut obus = Vec::new();
        for result in ObuIter::new(data) {
            let result = result?;

            obus.push(result.whole_obu);

            match result.obu_type {
                ObuType::SequenceHeader => contains_sequence_header = true,
                ObuType::FrameHeader | ObuType::Frame if !contains_keyframe => {
                    contains_keyframe =
                        Self::is_key_frame(BitStream::new(result.payload.reader()))?;
                }
                _ => {}
            }
        }

        Ok(Self {
            decoding_timestamp,
            bit_stream,
            obus: obus.into(),
            is_sync: contains_sequence_header && contains_keyframe,
        })
    }

    pub fn into_obus(self) -> Arc<[Obu]> {
        self.obus
    }

    pub fn into_inner(self) -> Bytes {
        self.bit_stream
    }

    fn is_key_frame(mut data: BitStream<bytes::buf::Reader<Bytes>>) -> Result<bool, Error> {
        // TODO: The syntax is different here if the sequence header indicates
        // that the sequence is a still picture (`reduced_still_picture_header`).
        // But this would require holding state about the sequence at the layer
        // of abstraction where we deserialize the samples, which is not
        // something I'm willing to do right now. So let's just assume we aren't
        // being sent a still picture as a live stream.

        // TODO: ^ This may not actually be true. We would have needed to already
        // get a sequence header in this temporal unit at this point for this to
        // possibly be a random access point. Soooooooooo...

        let show_existing_frame = data.read_n_bits(1)? != 0;
        if show_existing_frame {
            return Ok(false);
        }

        let frame_type = data.read_n_bits(2)?;
        if frame_type != 0 {
            // Frame is not a keyframe.

            return Ok(false);
        }

        let show_frame = data.read_n_bits(1)? != 0;

        Ok(show_frame)
    }
}

impl super::super::Sample for TemporalUnit {
    fn decoding_time(&self) -> crate::time::Timestamp {
        self.decoding_timestamp
    }

    fn into_mp4_payload(self) -> Bytes {
        self.into_inner()
    }

    fn is_sync(&self) -> bool {
        self.is_sync
    }
}

impl fmt::Debug for TemporalUnit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TemporalUnit")
            .field("decoding_timestamp", &self.decoding_timestamp)
            .field("obus", &self.obus)
            .field("is_sync", &self.is_sync)
            .finish_non_exhaustive()
    }
}

impl From<ObuIterError> for Error {
    fn from(value: ObuIterError) -> Self {
        match value {
            ObuIterError::TooSmall => Self::TooSmall,
            ObuIterError::NoSizeField => Self::NoSizeField,
        }
    }
}

impl From<io::Error> for Error {
    fn from(_: io::Error) -> Self {
        Self::TooSmall
    }
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("AV1 bitstream was too small to parse")]
    TooSmall,
    #[error("Temporal unit contained an OBU without a size field")]
    NoSizeField,
}
