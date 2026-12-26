use bytes::{BufMut, BytesMut};

#[derive(Debug)]
pub struct Header {
    pub marker: bool,
    pub payload_type: u8,
    pub sequence_number: u16,
    pub timestamp: u32,
}

impl Header {
    pub const LENGTH_BYTES: usize = 12;

    /// Returns the serialized the header.
    ///
    /// # Panics
    ///
    /// Panics if `self.payload_type` is larger than `0b0111_1111`.
    pub fn serialize(&self, output: &mut BytesMut) {
        let marker_mask: u8 = if self.marker { 0b1000_0000 } else { 0 };

        assert!(self.payload_type <= 0b0111_1111);

        output.put_u8(0b1000_0000);
        output.put_u8(marker_mask | self.payload_type);
        output.put_u16(self.sequence_number);
        output.put_u32(self.timestamp);
        output.put_u32(crate::SSRC);
    }
}
