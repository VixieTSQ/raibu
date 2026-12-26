use std::{cmp::min, io, num::NonZeroU8};

pub struct BitStream<R> {
    inner: R,
    current_byte: u8,
    index_into_current_byte: Option<NonZeroU8>,
}

impl<R> BitStream<R> {
    pub const fn new(data: R) -> Self {
        Self {
            inner: data,
            current_byte: 0,
            index_into_current_byte: None,
        }
    }
}

impl<R: io::Read> BitStream<R> {
    // TODO: I'm well aware this is a silly/naive way of doing this, and I'm likely
    // leaving performance on the table, but this really isn't that hot of a path,
    // so it's alright.
    pub fn read_n_bits(&mut self, n: usize) -> io::Result<u64> {
        assert!(n <= 64, "{n} > 64");

        let mut value = 0_u64;
        let mut bits_read = 0_usize;

        while n != bits_read {
            let index_into_current_byte =
                if let Some(index_into_current_byte) = self.index_into_current_byte {
                    index_into_current_byte.get()
                } else {
                    let mut byte = [0];
                    self.inner.read_exact(&mut byte)?;
                    self.current_byte = byte[0];

                    0
                };

            debug_assert!(index_into_current_byte < 8);

            let take = min(n - bits_read, (8 - index_into_current_byte).into());

            value |= (u64::from(
                self.current_byte >> (8 - (take + usize::from(index_into_current_byte))),
            ) & ((1 << take) - 1))
                << (n - (bits_read + take));
            bits_read += take;

            let new_index = index_into_current_byte + u8::try_from(take).unwrap();
            if new_index == 8 {
                self.index_into_current_byte = None;
                self.current_byte = 0;
            } else {
                self.index_into_current_byte = Some(
                    NonZeroU8::new(index_into_current_byte + u8::try_from(take).unwrap()).unwrap(),
                );
            }
        }

        Ok(value)
    }

    pub fn read_uvlc(&mut self) -> io::Result<u64> {
        let mut leading_zeros = 0;

        loop {
            let is_done = self.read_n_bits(1)? != 0;
            if is_done {
                break;
            }

            leading_zeros += 1;
        }

        if leading_zeros >= 32 {
            return Ok((1 << 32) - 1);
        }

        let value = self.read_n_bits(leading_zeros)?;

        Ok(value + (1 << leading_zeros) - 1)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use crate::bit_stream::BitStream;

    #[test]
    fn uvlc() {
        let tests: [(&[u8], u64); 9] = [
            (&[0b1000_0000], 0),
            (&[0b0100_0000], 1),
            (&[0b0110_0000], 2),
            (&[0b0010_0000], 3),
            (&[0b0010_1000], 4),
            (&[0b0011_0000], 5),
            (&[0b0011_1000], 6),
            (&[0b0001_0010], 8),
            (&[0b0000_1000, 0b1000_0000], 16),
        ];

        for (test, answer) in tests {
            assert_eq!(
                BitStream::new(Cursor::new(test)).read_uvlc().unwrap(),
                answer
            );
        }
    }
}
