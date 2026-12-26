#![warn(clippy::pedantic, clippy::nursery, clippy::enum_glob_use)]
#![allow(clippy::too_many_lines)]

#[cfg(not(target_pointer_width = "64"))]
compile_error!("Target must be 64bit");

pub mod codecs;
mod header;
pub mod rtcp;

/// Ethernet MTU - IP overhead - TCP overhead - RTSP Interleaving overhead.
const MTU: usize = 1500 - 20 - 20 - 4;

const SSRC: u32 = 0;
