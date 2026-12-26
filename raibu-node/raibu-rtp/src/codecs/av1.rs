use std::sync::Arc;

use bytes::Buf;
use bytes::BufMut;
use bytes::Bytes;
use bytes::BytesMut;
use raibu_shared::arc_iterator::ArcIterator;
use raibu_shared::codecs::av1;
use raibu_shared::codecs::av1::Leb128;
use raibu_shared::codecs::av1::Obu;
use raibu_shared::codecs::Sample as _;
use raibu_shared::time::Timestamp;

use crate::codecs::RtpEncodableCodec;
use crate::codecs::RtpPacket;
use crate::header::Header;
use crate::rtcp::PacketReport;

use super::SequenceNumber;
use super::TimestampOffset;

// TODO: FFmpeg will occasionally spit out "Unexpected fragment continuation in AV1 RTP packet" errors
// even when the last packet was fragmented. Looking at the code, i THINK it's just an ffmpeg bug,
// don't know.

#[derive(Debug)]
pub struct Serializer {
    sequence_number: SequenceNumber,
    timestamp_offset: TimestampOffset,
    config_obus: Arc<[Obu]>,
}

impl super::RtpEncoder for Serializer {
    type Configuration = av1::Configuration;

    fn new(configuration: &av1::Configuration) -> Self {
        Self {
            sequence_number: SequenceNumber::new(),
            timestamp_offset: TimestampOffset::new(),
            config_obus: configuration.as_config_obus().clone(),
        }
    }

    fn serialize_sample(
        &mut self,
        temporal_unit: av1::TemporalUnit,
    ) -> impl Iterator<Item = RtpPacket> {
        let rtp_timestamp = self.timestamp_offset.by(temporal_unit
            .presentation_time()
            .to_clock_rate(av1::CLOCK_RATE_HERTZ));
        let presentation_timestamp = temporal_unit.presentation_time();
        let is_sequence_start = temporal_unit.is_sync();

        let obus = if is_sequence_start {
            // TODO: allocs and clone bad and sad
            ArcIterator::new(
                self.config_obus
                    .iter()
                    .cloned()
                    .chain(temporal_unit.into_obus().iter().cloned())
                    .collect(),
            )
        } else {
            ArcIterator::new(temporal_unit.into_obus())
        };

        let total_packets_length = {
            let mut obus = obus.clone();

            let mut accumulator = LengthAccumulator::default();
            let mut fragmenting = None;

            while obus.len() != 0 || fragmenting.is_some() {
                fragmenting = packetize_obu_elements(
                    fragmenting
                        .take()
                        .into_iter()
                        .chain((&mut obus).map(Obu::into_inner)),
                    &mut accumulator,
                );

                accumulator.total_length_bytes += Header::LENGTH_BYTES + 1;
            }

            accumulator.total_length_bytes
        };

        Packets {
            rtp_timestamp,
            presentation_timestamp,

            serializer: self,
            buffer: BytesMut::with_capacity(total_packets_length),
            is_sequence_start,
            obus,
            fragmenting: None,
        }
    }

    fn set_configuration(&mut self, configuration: &Self::Configuration) {
        self.config_obus = configuration.as_config_obus().clone();
    }
}

// TODO: If we were willing to do some minor re-encoding of the obus, we could remove the
// internal length field and save some bytes on the wire.
struct Packets<'a> {
    serializer: &'a mut Serializer,
    presentation_timestamp: Timestamp,
    rtp_timestamp: u32,
    is_sequence_start: bool,
    buffer: BytesMut,
    obus: ArcIterator<Obu>,
    fragmenting: Option<Bytes>,
}

impl Iterator for Packets<'_> {
    type Item = RtpPacket;

    fn next(&mut self) -> Option<Self::Item> {
        if self.fragmenting.is_none() && self.obus.len() == 0 {
            debug_assert_eq!(self.buffer.capacity(), 0);

            return None;
        }

        Header {
            marker: false,
            payload_type: 99,
            sequence_number: self.serializer.sequence_number.take(),
            timestamp: self.rtp_timestamp,
        }
        .serialize(&mut self.buffer);

        self.buffer.put_u8(0xFF); // Aggregation header.

        let is_first_fragmented = self.fragmenting.is_some();

        self.fragmenting = packetize_obu_elements(
            self.fragmenting
                .take()
                .into_iter()
                .chain((&mut self.obus).map(Obu::into_inner)),
            &mut self.buffer,
        );

        debug_assert_eq!(self.buffer[Header::LENGTH_BYTES], 0xFF);
        self.buffer[Header::LENGTH_BYTES] = AggregationHeader {
            is_continuation: is_first_fragmented,
            will_be_continued: self.fragmenting.is_some(),
            is_first_in_sequence: self.is_sequence_start,
        }
        .into();
        self.is_sequence_start = false;

        if self.fragmenting.is_none() && self.obus.len() == 0 {
            // TODO: Icky.
            self.buffer[1] |= 0b1000_0000;
        }

        let packet = self.buffer.split().freeze();

        debug_assert!(
            packet.remaining() <= crate::MTU,
            "packet.remaining() ({}) > crate::MTU",
            packet.remaining()
        );

        Some(RtpPacket {
            report: PacketReport {
                payload_length_bytes: packet.remaining() - Header::LENGTH_BYTES,
                timestamp: self.presentation_timestamp,
                rtp_timestamp: self.rtp_timestamp,
            },
            packet,
        })
    }
}

struct AggregationHeader {
    is_continuation: bool,
    will_be_continued: bool,
    is_first_in_sequence: bool,
}

impl From<AggregationHeader> for u8 {
    fn from(value: AggregationHeader) -> Self {
        let is_continuation_flag = Self::from(value.is_continuation) << 7;
        let will_be_continued_flag = Self::from(value.will_be_continued) << 6;
        let is_first_in_sequence_flag = Self::from(value.is_first_in_sequence) << 3;

        is_continuation_flag | will_be_continued_flag | is_first_in_sequence_flag
    }
}

impl RtpEncodableCodec for av1::Configuration {
    type Encoder = Serializer;
}

trait WriteObuElement {
    fn write_obu_element(&mut self, element: Bytes);
    fn write_leb128(&mut self, value: Leb128);
}

#[derive(Default)]
struct LengthAccumulator {
    total_length_bytes: usize,
}

impl WriteObuElement for LengthAccumulator {
    fn write_obu_element(&mut self, element: Bytes) {
        self.total_length_bytes += element.remaining();
    }

    fn write_leb128(&mut self, value: Leb128) {
        self.total_length_bytes += usize::from(value.length_bytes());
    }
}

impl WriteObuElement for BytesMut {
    fn write_obu_element(&mut self, element: Bytes) {
        self.put(element);
    }

    fn write_leb128(&mut self, value: Leb128) {
        value.write(self);
    }
}

// TODO: There are a lot of ways we can improve this, to squeeze more element
// data into these packets.
//
// For one, using the `W` field in the aggregation header, we could omit the
// length prefix on the last element if there's less than 4 in the packet. And
// we could optimize the amount of space we reserve for the length prefix on
// the last element, to perfectly balance the element size with it's length
// field's size.
//
// Both of these would require a second level of lookahead though, which I'm
// not willing to do right now.
fn packetize_obu_elements(
    elements: impl Iterator<Item = Bytes>,
    buffer: &mut impl WriteObuElement,
) -> Option<Bytes> {
    let mut remaining_length_bytes = crate::MTU - Header::LENGTH_BYTES - 1 - 8;

    for mut element in elements {
        if element.remaining() > remaining_length_bytes {
            let continued = element.split_off(remaining_length_bytes);

            buffer.write_leb128(Leb128(element.remaining() as u64));
            buffer.write_obu_element(element);

            return Some(continued);
        }

        let length_field = Leb128(element.remaining() as u64);
        remaining_length_bytes = remaining_length_bytes
            .saturating_sub(usize::from(length_field.length_bytes()) + element.remaining());

        buffer.write_leb128(length_field);
        buffer.write_obu_element(element);

        if remaining_length_bytes == 0 {
            break;
        }
    }

    None
}
