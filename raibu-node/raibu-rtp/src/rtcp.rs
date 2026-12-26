use std::{
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Instant,
};

use bytes::{BufMut, Bytes, BytesMut};
use futures::Stream;
use raibu_shared::time::Timestamp;
use tokio::time::{interval, Interval};

#[derive(Debug, Clone)]
struct SenderRtcpPacket<'a> {
    is_bye: bool,
    total_rtp_packet_count: u32,
    total_rtp_payload_byte_count: u32,
    domain: &'a str,
    ntp_timestamp: u64,
    rtp_timestamp: u32,
}

impl SenderRtcpPacket<'_> {
    const SR_PACKET_TYPE: u8 = 200;
    const SDES_PACKET_TYPE: u8 = 202;
    const BYE_PACKET_TYPE: u8 = 203;

    const CNAME_ITEM_TYPE: u8 = 1;

    /// Serializes `self` as an RTCP packet into `output`
    ///
    /// # Panics
    ///
    /// This will panic if `self.domain` is longer than [`u8::MAX`] bytes.
    pub fn serialize(self, output: &mut BytesMut) {
        let domain_length: u8 = self
            .domain
            .len()
            .try_into()
            .expect("node domain to be smaller than u8::MAX + 1 bytes long");
        let number_of_padding_bytes = {
            let number_of_bytes_til_u32_boundary =
                (u16::from(domain_length) + 2).next_multiple_of(4) - u16::from(domain_length);

            if number_of_bytes_til_u32_boundary == 0 {
                4
            } else {
                number_of_bytes_til_u32_boundary
            }
        };

        let total_packet_length_bytes = usize::from(
            (4 + (6 * 4))
                + (4 + (4 + 2 + u16::from(domain_length) + number_of_padding_bytes))
                + if self.is_bye { 4 + 4 } else { 0 },
        );
        let original_length = output.len();
        output.reserve(total_packet_length_bytes);

        {
            output.put_u8(0b1000_0000); // Version 2, no padding, zero RR.
            output.put_u8(Self::SR_PACKET_TYPE);
            output.put_u16(6);
            output.put_u32(crate::SSRC);
            output.put_u64(self.ntp_timestamp); // TODO: I can set this to 0, should I?
            output.put_u32(self.rtp_timestamp);
            output.put_u32(self.total_rtp_packet_count);
            output.put_u32(self.total_rtp_payload_byte_count);
        }

        {
            output.put_u8(0b1000_0001); // Version 2, no padding, one source.
            output.put_u8(Self::SDES_PACKET_TYPE);
            output.put_u16((4 + 2 + u16::from(domain_length) + number_of_padding_bytes) / 4);
            output.put_u32(crate::SSRC);
            output.put_u8(Self::CNAME_ITEM_TYPE);
            output.put_u8(domain_length);
            output.put(self.domain.as_bytes());

            output.put_bytes(0, usize::from(number_of_padding_bytes));
        }

        if self.is_bye {
            output.put_u8(0b1000_0001); // Version 2, no padding, one source.
            output.put_u8(Self::BYE_PACKET_TYPE);
            output.put_u16(1);
            output.put_u32(crate::SSRC);
        }

        debug_assert_eq!((output.len() - original_length), total_packet_length_bytes);
        debug_assert!((output.len() - original_length) <= crate::MTU);
    }
}

#[derive(Debug)]
pub struct Manager {
    total_rtp_packet_count: u32,
    total_rtp_payload_byte_count: u32,
    domain: Arc<str>,
    timing_state: Option<TimingState>,
}

#[derive(Debug)]
struct TimingState {
    interval: Interval,
    last_rtp_timestamp: u32,
    last_timestamp: Timestamp,
    last_instant: Instant,
}

impl Manager {
    #[must_use]
    pub const fn new(domain: Arc<str>) -> Self {
        Self {
            domain,
            total_rtp_packet_count: 0,
            total_rtp_payload_byte_count: 0,
            timing_state: None,
        }
    }

    #[allow(clippy::needless_pass_by_value)]
    pub fn process_report(&mut self, report: PacketReport) {
        self.total_rtp_packet_count = self.total_rtp_packet_count.wrapping_add(1);

        // TODO: What's the assumption here? about the cast
        self.total_rtp_payload_byte_count = self
            .total_rtp_payload_byte_count
            .wrapping_add(report.payload_length_bytes as u32);

        match &mut self.timing_state {
            Some(state) => {
                state.last_rtp_timestamp = report.rtp_timestamp;
                state.last_timestamp = report.timestamp;
                state.last_instant = Instant::now();
            }
            None => {
                self.timing_state = Some(TimingState {
                    interval: interval(tokio::time::Duration::from_secs(5)),
                    last_rtp_timestamp: report.rtp_timestamp,
                    last_timestamp: report.timestamp,
                    last_instant: Instant::now(),
                });
            }
        }
    }

    #[must_use]
    pub fn bye(self) -> Option<Bytes> {
        let timing_state = self.timing_state.as_ref()?;

        Some(self.get_packet(timing_state, true))
    }

    fn get_packet(&self, timing_state: &TimingState, is_bye: bool) -> Bytes {
        let packet = SenderRtcpPacket {
            is_bye,
            total_rtp_packet_count: self.total_rtp_packet_count,
            total_rtp_payload_byte_count: self.total_rtp_payload_byte_count,
            domain: &self.domain,
            ntp_timestamp: Self::to_ntp_timestamp((timing_state.last_timestamp).0),
            rtp_timestamp: timing_state.last_rtp_timestamp,
        };

        let mut buffer = BytesMut::new();
        packet.serialize(&mut buffer);

        buffer.freeze()
    }

    #[allow(clippy::cast_possible_truncation)]
    fn to_ntp_timestamp(milliseconds: u32) -> u64 {
        let seconds = u64::from(milliseconds / 1000) << u32::BITS;
        let fraction =
            u64::from((((u128::from(milliseconds) * 1000) * (2 ^ 32)) / (0xA ^ 6)) as u32);

        seconds | fraction
    }
}

impl Stream for Manager {
    type Item = Bytes;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let Some(timing_state) = &mut self.timing_state else {
            return Poll::Pending;
        };

        if timing_state.interval.poll_tick(cx).is_ready() {
            Poll::Ready(Some(
                self.get_packet(self.timing_state.as_ref().unwrap(), false),
            ))
        } else {
            Poll::Pending
        }
    }
}

#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketReport {
    pub(crate) payload_length_bytes: usize,
    pub(crate) timestamp: Timestamp,
    pub(crate) rtp_timestamp: u32,
}
