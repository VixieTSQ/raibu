use std::array::IntoIter;
use std::cmp::max;
use std::cmp::min;
use std::iter::Chain;

use bytes::Buf;
use bytes::BufMut;
use bytes::Bytes;
use bytes::BytesMut;
use raibu_shared::arc_iterator::ArcIterator;
use raibu_shared::codecs::avc;
use raibu_shared::codecs::avc::Nalu;
use raibu_shared::codecs::Sample as _;
use raibu_shared::time::Timestamp;

use crate::codecs::RtpEncodableCodec;
use crate::codecs::RtpPacket;
use crate::header::Header;
use crate::rtcp::PacketReport;

use super::SequenceNumber;
use super::TimestampOffset;

#[derive(Debug)]
pub struct Serializer {
    sequence_number: SequenceNumber,
    timestamp_offset: TimestampOffset,
    parameter_set_nalus: [Nalu; 2],
}

impl super::RtpEncoder for Serializer {
    type Configuration = avc::Configuration;

    fn new(configuration: &avc::Configuration) -> Self {
        Self {
            sequence_number: SequenceNumber::new(),
            timestamp_offset: TimestampOffset::new(),
            parameter_set_nalus: [
                configuration.get_sps().clone(),
                configuration.get_pps().clone(),
            ],
        }
    }

    fn serialize_sample(
        &mut self,
        access_unit: avc::AccessUnit,
    ) -> impl Iterator<Item = RtpPacket> {
        let rtp_timestamp = self.timestamp_offset.by(access_unit
            .presentation_time()
            .to_clock_rate(avc::CLOCK_RATE_HERTZ));
        let presentation_timestamp = access_unit.presentation_time();

        let nalus = if access_unit.is_idr() {
            NaluIter::WithHeaders(
                self.parameter_set_nalus
                    .clone()
                    .into_iter()
                    .chain(ArcIterator::new(access_unit.into_nalus())),
            )
        } else {
            NaluIter::JustSample(ArcIterator::new(access_unit.into_nalus()))
        };

        Packets {
            rtp_timestamp,
            presentation_timestamp,

            serializer: self,
            nalus,
            fragmenting: None,
        }
    }

    fn set_configuration(&mut self, configuration: &Self::Configuration) {
        self.parameter_set_nalus = [
            configuration.get_sps().clone(),
            configuration.get_pps().clone(),
        ];
    }
}

// TODO: This implementation is pretty sad, and we might actually be able to pre-allocate
// all the rtp packets in one big allocation if we tried.
struct Packets<'a> {
    serializer: &'a mut Serializer,
    presentation_timestamp: Timestamp,
    rtp_timestamp: u32,
    nalus: NaluIter,
    fragmenting: Option<FragmentingState>,
}

impl Iterator for Packets<'_> {
    type Item = RtpPacket;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(left) = self.fragmenting.take() {
            Some(self.serialize_fragment(left, false))
        } else {
            let nalu = self.nalus.next()?;

            if nalu.remaining() > crate::MTU - Header::LENGTH_BYTES - 3 {
                Some(self.serialize_fragment(FragmentingState::new(nalu), true))
            } else {
                Some(self.serialize_one_or_more(nalu))
            }
        }
    }
}

impl Packets<'_> {
    const MAX_FRAGMENT_UNIT_LENGTH_BYTES: usize = crate::MTU - Header::LENGTH_BYTES - 2;

    const FU_A_NAL_UNIT_TYPE: u8 = 28;
    const STAP_A_NAL_UNIT_TYPE: u8 = 24;

    fn serialize_one_or_more(&mut self, first: Nalu) -> RtpPacket {
        let (capacity, number_of_nalus, nri) = {
            let mut number_of_nalus = 0;
            let mut capacity = Header::LENGTH_BYTES + 1 + (2 + first.remaining());

            let mut max_nri = first.nri() >> 5;

            for nalu in self.nalus.clone() {
                let nalu_length_bytes_with_overhead = 2 + nalu.remaining();

                if capacity + nalu_length_bytes_with_overhead > crate::MTU {
                    if number_of_nalus == 0 {
                        return self.serialize_single(first);
                    }

                    break;
                }

                capacity += nalu_length_bytes_with_overhead;
                number_of_nalus += 1;

                max_nri = max(nalu.nri() >> 5, max_nri);
            }

            (capacity, number_of_nalus, max_nri)
        };
        let is_last = self.nalus.len() == number_of_nalus;

        let mut output = BytesMut::with_capacity(capacity);

        Header {
            marker: is_last,
            payload_type: 96,
            sequence_number: self.serializer.sequence_number.take(),
            timestamp: self.rtp_timestamp,
        }
        .serialize(&mut output);

        output.put_u8((nri << 5) | Self::STAP_A_NAL_UNIT_TYPE);

        {
            let Ok(first_length_bytes) = first.remaining().try_into() else {
                unreachable!();
            };

            output.put_u16(first_length_bytes);
            output.put(first.into_inner());
        }

        for _ in 0..number_of_nalus {
            let nalu = self.nalus.next().unwrap();

            let Ok(nalu_length_bytes) = nalu.remaining().try_into() else {
                unreachable!();
            };

            output.put_u16(nalu_length_bytes);
            output.put(nalu.into_inner());
        }

        debug_assert_eq!(output.len(), capacity);
        debug_assert!(output.len() <= crate::MTU);

        RtpPacket {
            packet: output.freeze(),
            report: PacketReport {
                payload_length_bytes: capacity - Header::LENGTH_BYTES,
                timestamp: self.presentation_timestamp,
                rtp_timestamp: self.rtp_timestamp,
            },
        }
    }

    fn serialize_single(&mut self, nalu: Nalu) -> RtpPacket {
        let capacity = Header::LENGTH_BYTES + nalu.remaining();
        let mut output = BytesMut::with_capacity(capacity);

        Header {
            marker: self.nalus.len() == 0,
            payload_type: 96,
            sequence_number: self.serializer.sequence_number.take(),
            timestamp: self.rtp_timestamp,
        }
        .serialize(&mut output);

        output.put(nalu.into_inner());

        debug_assert_eq!(output.len(), capacity);
        debug_assert!(
            output.len() <= crate::MTU,
            "{} larger than {}",
            output.len(),
            crate::MTU
        );

        RtpPacket {
            packet: output.freeze(),
            report: PacketReport {
                payload_length_bytes: capacity - Header::LENGTH_BYTES,
                timestamp: self.presentation_timestamp,
                rtp_timestamp: self.rtp_timestamp,
            },
        }
    }

    fn serialize_fragment(&mut self, mut state: FragmentingState, is_start: bool) -> RtpPacket {
        let fragment_size = min(Self::MAX_FRAGMENT_UNIT_LENGTH_BYTES, state.left.remaining());
        let capacity = fragment_size + Header::LENGTH_BYTES + 2;
        let mut output = BytesMut::with_capacity(capacity);

        let is_last = state.left.remaining() == fragment_size;

        Header {
            marker: is_last,
            payload_type: 96,
            sequence_number: self.serializer.sequence_number.take(),
            timestamp: self.rtp_timestamp,
        }
        .serialize(&mut output);

        output.put_u8(state.nri | Self::FU_A_NAL_UNIT_TYPE);

        {
            let is_start_mask = u8::from(is_start) << 7;
            let is_last_mask = u8::from(is_last) << 6;

            output.put_u8(state.nalu_type | is_start_mask | is_last_mask);
        }

        output.put(state.left.split_to(fragment_size));

        if !is_last {
            self.fragmenting = Some(state);
        }

        debug_assert_eq!(output.len(), capacity);
        debug_assert!(output.len() <= crate::MTU);

        RtpPacket {
            packet: output.freeze(),
            report: PacketReport {
                payload_length_bytes: capacity - Header::LENGTH_BYTES,
                timestamp: self.presentation_timestamp,
                rtp_timestamp: self.rtp_timestamp,
            },
        }
    }
}

struct FragmentingState {
    left: Bytes,
    nri: u8,
    nalu_type: u8,
}

impl FragmentingState {
    fn new(nalu: Nalu) -> Self {
        let nri = nalu.nri();
        let nalu_type = nalu.kind();

        let mut left = nalu.into_inner();
        left.advance(1);

        Self {
            left,
            nri,
            nalu_type,
        }
    }
}

#[derive(Clone)]
enum NaluIter {
    WithHeaders(Chain<IntoIter<Nalu, 2>, ArcIterator<Nalu>>),
    JustSample(ArcIterator<Nalu>),
}

impl Iterator for NaluIter {
    type Item = Nalu;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::WithHeaders(chain) => chain.next(),
            Self::JustSample(arc_iterator) => arc_iterator.next(),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            Self::WithHeaders(chain) => chain.size_hint(),
            Self::JustSample(arc_iterator) => arc_iterator.size_hint(),
        }
    }
}

impl ExactSizeIterator for NaluIter {}

impl RtpEncodableCodec for avc::Configuration {
    type Encoder = Serializer;
}
