use std::cmp::min;

use bytes::Buf;
use bytes::BufMut;
use bytes::Bytes;
use bytes::BytesMut;

use raibu_shared::codecs::aac;
use raibu_shared::codecs::TimingParameters;
use raibu_shared::time::Timestamp;

use crate::codecs::RtpEncodableCodec;
use crate::codecs::RtpEncoder;
use crate::codecs::RtpPacket;
use crate::header::Header;
use crate::rtcp::PacketReport;

use super::SequenceNumber;
use super::TimestampOffset;

#[derive(Debug)]
pub struct Serializer {
    sequence_number: SequenceNumber,
    timestamp_offset: TimestampOffset,
    clock_rate_hertz: u32,
}

impl RtpEncoder for Serializer {
    type Configuration = aac::Configuration;

    fn new(configuration: &aac::Configuration) -> Self {
        Self {
            sequence_number: SequenceNumber::new(),
            timestamp_offset: TimestampOffset::new(),
            clock_rate_hertz: configuration.get_clock_rate_hertz(),
        }
    }

    fn serialize_sample(
        &mut self,
        access_unit: aac::AccessUnit,
    ) -> impl Iterator<Item = RtpPacket> {
        let number_of_packets = access_unit
            .remaining()
            .div_ceil(crate::MTU - Header::LENGTH_BYTES - 4);

        Packets {
            rtp_timestamp: self.timestamp_offset.by(access_unit
                .decoding_time()
                .to_clock_rate(self.clock_rate_hertz)),
            serializer: self,
            decoding_time: access_unit.decoding_time(),
            len_in_significant_bits: access_unit.len_in_significant_bits(),
            output_buffer: BytesMut::with_capacity(
                (number_of_packets * (4 + Header::LENGTH_BYTES)) + access_unit.remaining(),
            ),
            access_unit: access_unit.into_inner(),
        }
    }

    fn set_configuration(&mut self, _: &Self::Configuration) {}
}

struct Packets<'a> {
    serializer: &'a mut Serializer,
    decoding_time: Timestamp,
    rtp_timestamp: u32,
    access_unit: Bytes,
    output_buffer: BytesMut,
    len_in_significant_bits: u16,
}

impl Iterator for Packets<'_> {
    type Item = RtpPacket;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.access_unit.has_remaining() {
            return None;
        }

        let fragment_length_bytes = min(
            crate::MTU - Header::LENGTH_BYTES - 4,
            self.access_unit.remaining(),
        );
        let fragment = self.access_unit.split_to(fragment_length_bytes);

        let output = {
            let old_capacity = self.output_buffer.capacity();

            Header {
                marker: !self.access_unit.has_remaining(),
                payload_type: 97,
                sequence_number: self.serializer.sequence_number.take(),
                timestamp: self.rtp_timestamp,
            }
            .serialize(&mut self.output_buffer);

            self.output_buffer.put_u16(16); // Headers length.
            self.output_buffer.put_u16(self.len_in_significant_bits); // AU header.

            self.output_buffer.put(fragment);

            let output = self.output_buffer.split().freeze();

            debug_assert_eq!(
                self.output_buffer.capacity(),
                old_capacity - (fragment_length_bytes + 4 + crate::header::Header::LENGTH_BYTES)
            );

            output
        };

        Some(RtpPacket {
            packet: output,
            report: PacketReport {
                payload_length_bytes: fragment_length_bytes + 4,
                rtp_timestamp: self.rtp_timestamp,
                timestamp: self.decoding_time,
            },
        })
    }
}

impl RtpEncodableCodec for aac::Configuration {
    type Encoder = Serializer;
}
