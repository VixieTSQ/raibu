use std::iter::once_with;

use bytes::Buf;
use bytes::BufMut;
use bytes::BytesMut;

use raibu_shared::codecs::opus;
use raibu_shared::codecs::opus::EXTERIOR_CLOCK_RATE_HERTZ;
use raibu_shared::codecs::Sample;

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
}

impl RtpEncoder for Serializer {
    type Configuration = opus::Configuration;

    fn new(configuration: &opus::Configuration) -> Self {
        // TODO: Should we ever support multistream opus, we'd need
        // to change this implementation.

        debug_assert_eq!(configuration.get_number_of_streams(), 1);

        Self {
            sequence_number: SequenceNumber::new(),
            timestamp_offset: TimestampOffset::new(),
        }
    }

    fn serialize_sample(&mut self, packets: opus::OpusPackets) -> impl Iterator<Item = RtpPacket> {
        once_with(|| {
            let decoding_time = packets.decoding_time();
            let timestamp = self
                .timestamp_offset
                .by(decoding_time.to_clock_rate(EXTERIOR_CLOCK_RATE_HERTZ));
            let data = packets.into_inner();
            let payload_length = data.remaining();

            let output_length = Header::LENGTH_BYTES + payload_length;
            let mut output = BytesMut::with_capacity(output_length);

            Header {
                marker: false,
                payload_type: 98,
                sequence_number: self.sequence_number.take(),
                timestamp,
            }
            .serialize(&mut output);

            output.put(data);

            debug_assert_eq!(output.remaining(), output_length);

            RtpPacket {
                packet: output.freeze(),
                report: PacketReport {
                    payload_length_bytes: payload_length,
                    timestamp: decoding_time,
                    rtp_timestamp: timestamp,
                },
            }
        })
    }

    fn set_configuration(&mut self, _: &Self::Configuration) {}
}

impl RtpEncodableCodec for opus::Configuration {
    type Encoder = Serializer;
}
