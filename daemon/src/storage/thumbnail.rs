// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::Cursor;

use png::{BitDepth, ColorType, Decoder, Encoder, Limits, Transformations};

use super::{Error, Result};

pub(super) const SIZE: usize = 128;
// Caps decoding memory, so a small file that unpacks to a huge picture is refused.
const MAX_DECODED_BYTES: usize = 256 * 1024 * 1024;

pub(super) fn make(png_data: &[u8]) -> Result<Vec<u8>> {
    let invalid = || Error::InvalidArgument("the image is not a readable PNG".into());
    let limits = Limits {
        bytes: MAX_DECODED_BYTES,
    };
    let mut decoder = Decoder::new_with_limits(Cursor::new(png_data), limits);
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|_| invalid())?;
    let mut pixels = vec![0; reader.output_buffer_size().ok_or_else(invalid)?];
    let info = reader.next_frame(&mut pixels).map_err(|_| invalid())?;

    let channels = match info.color_type {
        ColorType::Grayscale => 1,
        ColorType::GrayscaleAlpha => 2,
        ColorType::Rgb => 3,
        ColorType::Rgba => 4,
        ColorType::Indexed => return Err(invalid()),
    };
    let source = Source {
        pixels: &pixels,
        width: usize::try_from(info.width).map_err(|_| invalid())?,
        height: usize::try_from(info.height).map_err(|_| invalid())?,
        line_size: info.line_size,
        channels,
    };
    if source.width == 0 || source.height == 0 {
        return Err(invalid());
    }
    encode(&fit_into_square(&source))
}

struct Source<'a> {
    pixels: &'a [u8],
    width: usize,
    height: usize,
    line_size: usize,
    channels: usize,
}

impl Source<'_> {
    fn rgba(&self, x: usize, y: usize) -> [u8; 4] {
        let at = y * self.line_size + x * self.channels;
        match self.pixels[at..at + self.channels] {
            [gray] => [gray, gray, gray, 255],
            [gray, alpha] => [gray, gray, gray, alpha],
            [red, green, blue] => [red, green, blue, 255],
            [red, green, blue, alpha] => [red, green, blue, alpha],
            _ => [0; 4],
        }
    }
}

// Shrinks the picture to fit, keeping its shape (never enlarging it), averaging the
// source pixels behind each thumbnail pixel, and centers it on a transparent square.
fn fit_into_square(source: &Source) -> Vec<u8> {
    let longest = source.width.max(source.height);
    let scaled = |side: usize| (side * SIZE).div_ceil(longest).clamp(1, side.min(SIZE));
    let (width, height) = if longest > SIZE {
        (scaled(source.width), scaled(source.height))
    } else {
        (source.width, source.height)
    };
    let (left, top) = ((SIZE - width) / 2, (SIZE - height) / 2);

    let mut square = vec![0; SIZE * SIZE * 4];
    for ty in 0..height {
        let (y0, y1) = span(ty, height, source.height);
        for tx in 0..width {
            let (x0, x1) = span(tx, width, source.width);
            let mut sum = [0u64; 4];
            for y in y0..y1 {
                for x in x0..x1 {
                    for (total, value) in sum.iter_mut().zip(source.rgba(x, y)) {
                        *total += u64::from(value);
                    }
                }
            }
            let count = u64::try_from((x1 - x0) * (y1 - y0)).unwrap_or(u64::MAX);
            let at = ((top + ty) * SIZE + left + tx) * 4;
            for (out, total) in square[at..at + 4].iter_mut().zip(sum) {
                *out = u8::try_from(total / count).unwrap_or(u8::MAX);
            }
        }
    }
    square
}

fn span(index: usize, scaled: usize, original: usize) -> (usize, usize) {
    let start = index * original / scaled;
    let end = ((index + 1) * original / scaled).max(start + 1);
    (start, end)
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
