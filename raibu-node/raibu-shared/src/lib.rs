#![warn(clippy::pedantic, clippy::nursery, clippy::enum_glob_use)]
#![allow(clippy::too_many_lines)]

#[cfg(not(target_pointer_width = "64"))]
compile_error!("Target must be 64bit");

pub mod arc_iterator;
mod bit_stream;
pub mod codecs;
pub mod convert;
pub mod time;
