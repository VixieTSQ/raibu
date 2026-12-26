use std::io::{self, BufRead, Read};

use bytes::{Buf, Bytes};
use thiserror::Error;

use crate::bit_stream::BitStream;

pub fn deserialize_resolution(mut sps_nalu: Bytes) -> Result<(u16, u16), Error> {
    if sps_nalu.remaining() < 1 {
        return Err(Error::TooSmall);
    }

    sps_nalu.advance(1);

    let mut data = BitStream::new(RemoveEmulationPreventionBytes::new(sps_nalu.reader()));

    let profile_idc = data.read_n_bits(8)?;

    data.read_n_bits(8)?;
    data.read_n_bits(8)?;
    data.read_uvlc()?;

    let cropping_horizontal_unit;
    let chroma_format_idc;
    let is_separate_color_plane;
    if profile_idc == 100
        || profile_idc == 110
        || profile_idc == 122
        || profile_idc == 244
        || profile_idc == 44
        || profile_idc == 83
        || profile_idc == 86
        || profile_idc == 118
        || profile_idc == 128
        || profile_idc == 138
        || profile_idc == 139
        || profile_idc == 134
    {
        chroma_format_idc = data.read_uvlc()?;

        is_separate_color_plane = if chroma_format_idc == 3 {
            data.read_n_bits(1)? != 0
        } else {
            false
        };
        cropping_horizontal_unit = if is_separate_color_plane {
            0
        } else {
            match chroma_format_idc {
                1 | 2 => 2,
                3 => 1,
                _ => 0,
            }
        };

        data.read_uvlc()?;
        data.read_uvlc()?;
        data.read_n_bits(1)?;

        let is_seq_scaling_matrix_present = data.read_n_bits(1)? != 0;
        if is_seq_scaling_matrix_present {
            let possible_amount = if chroma_format_idc == 3 { 12 } else { 8 };

            for scaling_list_index in 0..possible_amount {
                let is_scaling_list_present = data.read_n_bits(1)? != 0;
                if is_scaling_list_present {
                    if scaling_list_index < 6 {
                        consume_scaling_list(&mut data, 16)?;
                    } else {
                        consume_scaling_list(&mut data, 64)?;
                    }
                }
            }
        }
    } else {
        chroma_format_idc = 1;
        cropping_horizontal_unit = 0;
        is_separate_color_plane = false;
    }

    data.read_uvlc()?;
    let pic_order_cnt_type = data.read_uvlc()?;
    if pic_order_cnt_type == 0 {
        data.read_uvlc()?;
    } else if pic_order_cnt_type == 1 {
        data.read_n_bits(1)?;
        data.read_uvlc()?;
        data.read_uvlc()?;

        let num_ref_frames_in_pic_order_cnt_cycle = data.read_uvlc()?;
        for _ in 0..num_ref_frames_in_pic_order_cnt_cycle {
            data.read_uvlc()?;
        }
    }

    data.read_uvlc()?;
    data.read_n_bits(1)?;

    let pic_width_in_mbs = data.read_uvlc()? + 1;
    let pic_height_in_map_units = data.read_uvlc()? + 1;

    let is_frame_mbs_only = data.read_n_bits(1)? != 0;
    if is_frame_mbs_only {
        data.read_n_bits(1)?;
    }

    let cropping_vertical_unit = if is_separate_color_plane || chroma_format_idc == 0 {
        1
    } else {
        match chroma_format_idc {
            1 => 2,
            3 | 2 => 1,
            _ => 0,
        }
    } * if is_frame_mbs_only { 1 } else { 2 };

    data.read_n_bits(1)?;

    let frame_height = (if is_frame_mbs_only { 1 } else { 2 } * pic_height_in_map_units) * 16;
    let frame_width = pic_width_in_mbs * 16;

    let is_frame_cropping = data.read_n_bits(1)? != 0;
    Ok(if is_frame_cropping {
        let frame_crop_left_offset = data.read_uvlc()?;
        let frame_crop_right_offset = data.read_uvlc()?;
        let frame_crop_top_offset = data.read_uvlc()?;
        let frame_crop_bottom_offset = data.read_uvlc()?;

        let width_pixels = frame_width
            - (cropping_horizontal_unit * (frame_crop_left_offset + frame_crop_right_offset));
        let height_pixels = frame_height
            - (cropping_vertical_unit * (frame_crop_top_offset + frame_crop_bottom_offset));

        (
            width_pixels
                .try_into()
                .map_err(|_| Error::ResolutionTooLarge)?,
            height_pixels
                .try_into()
                .map_err(|_| Error::ResolutionTooLarge)?,
        )
    } else {
        (
            frame_width
                .try_into()
                .map_err(|_| Error::ResolutionTooLarge)?,
            frame_height
                .try_into()
                .map_err(|_| Error::ResolutionTooLarge)?,
        )
    })
}

fn consume_scaling_list(data: &mut BitStream<impl Read>, size: u8) -> io::Result<()> {
    let mut next_scale = 8;
    let mut last_scale = 8;

    for _ in 0..size {
        if next_scale != 0 {
            let delta_scale = data.read_uvlc()?;
            let delta_scale = if delta_scale % 2 == 0 {
                -1_i128
            } else {
                1_i128
            } * i128::from(delta_scale.div_ceil(2));

            next_scale = (last_scale + delta_scale + 256) % 256;
        }

        if next_scale != 0 {
            last_scale = next_scale;
        }
    }

    Ok(())
}

struct RemoveEmulationPreventionBytes<R> {
    inner: R,
    emulation_prevention_bytes: EmulationPreventionBytes,
}

#[derive(Default, Clone, Copy)]
enum EmulationPreventionBytes {
    #[default]
    None,
    First,
    Second,
}

impl<R: Read> RemoveEmulationPreventionBytes<R> {
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            emulation_prevention_bytes: EmulationPreventionBytes::default(),
        }
    }
}

impl<R: BufRead> Read for RemoveEmulationPreventionBytes<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // TODO: Definitely not as good as we can go for performance, but meh.

        let mut total_amount_of_bytes_written = 0;
        for output_byte in buf {
            loop {
                let mut byte = [0];
                let amount_of_bytes_read = self.inner.read(&mut byte)?;
                if amount_of_bytes_read == 0 {
                    return Ok(total_amount_of_bytes_written);
                }
                let byte = byte[0];

                match (self.emulation_prevention_bytes, byte) {
                    (EmulationPreventionBytes::None, 0) => {
                        self.emulation_prevention_bytes = EmulationPreventionBytes::First;
                    }
                    (EmulationPreventionBytes::First, 0) => {
                        self.emulation_prevention_bytes = EmulationPreventionBytes::Second;
                    }
                    (EmulationPreventionBytes::Second, 3) => {
                        self.emulation_prevention_bytes = EmulationPreventionBytes::None;

                        continue;
                    }
                    _ => self.emulation_prevention_bytes = EmulationPreventionBytes::None,
                }

                *output_byte = byte;
                total_amount_of_bytes_written += 1;

                break;
            }
        }

        Ok(total_amount_of_bytes_written)
    }
}

impl From<io::Error> for Error {
    fn from(_: io::Error) -> Self {
        Self::TooSmall
    }
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("AVC bitstream was too small to parse")]
    TooSmall,
    #[error("AVC bitstream contained an SPS with a specified resolution larger than supported")]
    ResolutionTooLarge,
}
