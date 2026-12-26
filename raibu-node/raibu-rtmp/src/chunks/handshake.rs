//! Implemented as specified by <https://rtmp.veriskope.com/docs/spec/#52handshake>.
//!
//! This only implements the RTMP handshake and not RTMPE.

use std::sync::LazyLock;

use rand::{rngs::SmallRng, RngCore, SeedableRng};

const RTMP_VERSION: u8 = 3;

static S1: LazyLock<[u8; 1536]> = LazyLock::new(|| {
    let mut buffer = [0; 1536];

    {
        let mut rng = SmallRng::from_entropy();
        rng.fill_bytes(&mut buffer[8..]);
    }

    buffer
});

#[derive(Debug)]
pub struct Handshake {
    output: [u8; 1 + 1536 + 1536],
    state: State,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug)]
enum State {
    WaitingForPacket0 { input: [u8; 1] },
    WaitingForPacket1 {},
    WaitingForPacket2 { input: [u8; 1536] },
    Done,
}

impl Handshake {
    pub fn new() -> Self {
        let output = {
            let mut output = [0; 1 + 1536 + 1536];

            output[0] = RTMP_VERSION;
            output[1..1537].copy_from_slice(&*S1);

            output
        };

        Self {
            output,
            state: State::default(),
        }
    }

    pub fn get_input_buffer(&mut self) -> Option<&mut [u8]> {
        match &mut self.state {
            State::WaitingForPacket0 { input } => Some(input),
            State::WaitingForPacket1 {} => Some(&mut self.output[(1 + 1536)..]),
            State::WaitingForPacket2 { input } => Some(input),
            State::Done => None,
        }
    }

    pub const fn on_read(&mut self) -> Option<&[u8]> {
        match &self.state {
            State::WaitingForPacket0 { .. } => {
                self.state = State::WaitingForPacket1 {};

                None
            }
            State::WaitingForPacket1 {} => {
                self.state = State::WaitingForPacket2 { input: [0; 1536] };

                Some(&self.output)
            }
            State::WaitingForPacket2 { .. } => {
                self.state = State::Done;

                None
            }
            State::Done => None,
        }
    }
}

impl Default for State {
    fn default() -> Self {
        Self::WaitingForPacket0 { input: [0; 1] }
    }
}
