// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::Cursor;

use png::{BitDepth, ColorType, Decoder, Encoder, Limits, Transformations};

use super::{Error, Result};

pub(super) const SIZE: usize = 128;
// Caps decoding memory, so a small file that unpacks to a huge picture can't exhaust it.
const MAX_DECODED_BYTES: usize = 256 * 1024 * 1024;

pub(super) fn make(png_data: &[u8]) -> Result<Vec<u8>> {
    let invalid = || Error::InvalidArgument("the image is not a readable PNG".into());
    let limits = Limits {
        bytes: MAX_DECODED_BYTES,
    };
    let mut decoder = Decoder::new_with_limits(Cursor::new(png_data), limits);
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|_| invalid())?;

    let channels = match reader.output_color_type().0 {
        ColorType::Grayscale => 1,
        ColorType::GrayscaleAlpha => 2,
        ColorType::Rgb => 3,
        ColorType::Rgba => 4,
        ColorType::Indexed => return Err(invalid()),
    };
    let width = usize::try_from(reader.info().width).map_err(|_| invalid())?;
    let height = usize::try_from(reader.info().height).map_err(|_| invalid())?;
    if width == 0 || height == 0 {
        return Err(invalid());
    }
    let mut thumbnail = Thumbnail::new(width, height, channels);

    // Row by row where possible, so even a huge screenshot never sits in memory decoded.
    if reader.info().interlaced {
        let size = reader.output_buffer_size().ok_or_else(invalid)?;
        if size > MAX_DECODED_BYTES {
            return Err(Error::TooLarge {
                size,
                max: u32::try_from(MAX_DECODED_BYTES).unwrap_or(u32::MAX),
            });
        }
        let mut pixels = vec![0; size];
        let info = reader.next_frame(&mut pixels).map_err(|_| invalid())?;
        for (y, row) in pixels.chunks(info.line_size).take(height).enumerate() {
            thumbnail.add_row(y, row);
        }
    } else {
        let mut y = 0;
        while let Some(row) = reader.next_row().map_err(|_| invalid())? {
            thumbnail.add_row(y, row.data());
            y += 1;
        }
    }
    encode(&thumbnail.into_square())
}

// Each thumbnail pixel is the average of the source pixels that fall on it. The picture is
// shrunk to fit, keeping its shape (never enlarged), and centered on a transparent square.
struct Thumbnail {
    source_width: usize,
    source_height: usize,
    channels: usize,
    width: usize,
    height: usize,
    sums: Vec<[u64; 4]>,
    counts: Vec<u64>,
}

impl Thumbnail {
    fn new(source_width: usize, source_height: usize, channels: usize) -> Self {
        let longest = source_width.max(source_height);
        let fit = |side: usize| {
            if longest > SIZE {
                (side * SIZE).div_ceil(longest).clamp(1, SIZE)
            } else {
                side
            }
        };
        let (width, height) = (fit(source_width), fit(source_height));
        Self {
            source_width,
            source_height,
            channels,
            width,
            height,
            sums: vec![[0; 4]; width * height],
            counts: vec![0; width * height],
        }
    }

    fn add_row(&mut self, y: usize, row: &[u8]) {
        let ty = y * self.height / self.source_height;
        for (x, pixel) in row
            .chunks_exact(self.channels)
            .take(self.source_width)
            .enumerate()
        {
            let at = ty * self.width + x * self.width / self.source_width;
            for (sum, value) in self.sums[at].iter_mut().zip(rgba(pixel)) {
                *sum += u64::from(value);
            }
            self.counts[at] += 1;
        }
    }

    fn into_square(self) -> Vec<u8> {
        let (left, top) = ((SIZE - self.width) / 2, (SIZE - self.height) / 2);
        let mut square = vec![0; SIZE * SIZE * 4];
        for ty in 0..self.height {
            for tx in 0..self.width {
                let index = ty * self.width + tx;
                let count = self.counts[index].max(1);
                let at = ((top + ty) * SIZE + left + tx) * 4;
                for (out, sum) in square[at..at + 4].iter_mut().zip(self.sums[index]) {
                    *out = u8::try_from(sum / count).unwrap_or(u8::MAX);
                }
            }
        }
        square
    }
}

fn rgba(pixel: &[u8]) -> [u8; 4] {
    match *pixel {
        [gray] => [gray, gray, gray, 255],
        [gray, alpha] => [gray, gray, gray, alpha],
        [red, green, blue] => [red, green, blue, 255],
        [red, green, blue, alpha] => [red, green, blue, alpha],
        _ => [0; 4],
    }
}

fn encode(rgba: &[u8]) -> Result<Vec<u8>> {
    let side = u32::try_from(SIZE).unwrap_or(u32::MAX);
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, side, side);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    let failed = |e: png::EncodingError| Error::Io(std::io::Error::other(e.to_string()));
    let mut writer = encoder.write_header().map_err(failed)?;
    writer.write_image_data(rgba).map_err(failed)?;
    writer.finish().map_err(failed)?;
    Ok(out)
}
