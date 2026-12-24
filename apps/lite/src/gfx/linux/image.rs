use std::io::Cursor;

use png::Transformations;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::Result;
use crate::gfx::Pixels;
use crate::gfx::image::cover;

/// Larger pictures are not decoded, a server could claim any size.
const MAX_PIXELS: usize = 40_000_000;
const MAX_SIDE: usize = 16_000;
/// For the picture that has its final width but not yet its final height.
const MAX_BYTES: usize = 128 << 20;
const TOO_LARGE: &str = "The picture is too large";

/// A worker thread that calls [`decode_cover`] holds one of these.
pub struct Decoding(());

impl Decoding {
    #[expect(clippy::unnecessary_wraps, reason = "the same on every system")]
    pub fn start() -> Option<Self> {
        Some(Self(()))
    }
}

/// A decoded picture with 3 or 4 bytes per pixel, red first.
struct Picture {
    width: usize,
    height: usize,
    channels: usize,
    data: Vec<u8>,
}

/// Scales an encoded image so that it covers `width` by `height` and cuts off
/// the rest.
pub fn decode_cover(encoded: &[u8], width: u32, height: u32) -> Result<Pixels> {
    let mut picture = decode(encoded)?;
    if picture.channels == 4 {
        for [r, g, b, a] in picture.data.as_chunks_mut::<4>().0 {
            for channel in [r, g, b] {
                *channel = (u16::from(*channel) * u16::from(*a) / 255) as u8;
            }
        }
    }
    let size = (picture.width as u32, picture.height as u32);
    let cover = cover(size, (width, height));
    let columns = weights(picture.width, cover.width, cover.x, width);
    let rows = weights(picture.height, cover.height, cover.y, height);

    let (width_px, channels) = (width as usize, picture.channels);
    let size = width_px
        .checked_mul(picture.height * channels)
        .filter(|size| *size <= MAX_BYTES)
        .ok_or(TOO_LARGE)?;
    let mut narrow = vec![0; size];
    let lines = picture.data.chunks_exact(picture.width * channels);
    for (source, target) in lines.zip(narrow.chunks_exact_mut(width_px * channels)) {
        for (pixel, (start, weights)) in target.chunks_exact_mut(channels).zip(&columns) {
            for (channel, value) in pixel.iter_mut().enumerate() {
                let source = source[start * channels + channel..]
                    .iter()
                    .step_by(channels);
                *value = mix(source.zip(weights));
            }
        }
    }
    drop(picture);
    let mut data = vec![255; width_px * height as usize * 4].into_boxed_slice();
    for (line, (start, weights)) in data.chunks_exact_mut(width_px * 4).zip(&rows) {
        for (x, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            for channel in 0..channels {
                let first = (start * width_px + x) * channels + channel;
                let source = narrow[first..].iter().step_by(width_px * channels);
                // Red and blue change places.
                let target = [2, 1, 0, 3][channel];
                pixel[target] = mix(source.zip(weights));
            }
        }
    }
    Ok(Pixels {
        width,
        height,
        data,
    })
}

fn mix<'a>(parts: impl Iterator<Item = (&'a u8, &'a u32)>) -> u8 {
    let sum: u32 = parts
        .map(|(value, weight)| u32::from(*value) * weight)
        .sum();
    ((sum + (1 << 15)) >> 16).min(255) as u8
}

/// For every pixel of the result: the first one of the source that counts and
/// how much it and its neighbours count, 65536 in total.
fn weights(source: usize, scaled: u32, skipped: u32, wanted: u32) -> Vec<(usize, Vec<u32>)> {
    let factor = source as f32 / scaled as f32;
    let reach = factor.max(1.0);
    (skipped..skipped + wanted)
        .map(|position| {
            let center = (position as f32 + 0.5) * factor - 0.5;
            let first = (center - reach).ceil().max(0.0) as usize;
            let last = ((center + reach).floor().max(0.0) as usize).min(source - 1);
            let first = first.min(last);
            let parts: Vec<f32> = (first..=last)
                .map(|at| (1.0 - (at as f32 - center).abs() / reach).max(0.0))
                .collect();
            let sum: f32 = parts.iter().sum();
            let parts = if sum > 0.0 {
                parts.iter().map(|p| (p / sum * 65536.0) as u32).collect()
            } else {
                vec![65536; 1]
            };
            (first, parts)
        })
        .collect()
}

fn decode(encoded: &[u8]) -> Result<Picture> {
    let picture = if encoded.starts_with(b"\x89PNG") {
        decode_png(encoded)?
    } else if encoded.starts_with(b"RIFF") {
        decode_webp(encoded)?
    } else {
        decode_jpeg(encoded)?
    };
    let expected = picture.width * picture.height * picture.channels;
    if expected == 0 || picture.data.len() < expected {
        return Err("empty picture".into());
    }
    Ok(picture)
}

fn decode_jpeg(encoded: &[u8]) -> Result<Picture> {
    let options = DecoderOptions::default()
        .set_max_width(MAX_SIDE)
        .set_max_height(MAX_SIDE)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(Cursor::new(encoded), options);
    decoder.decode_headers()?;
    let info = decoder.info().ok_or("no picture")?;
    let (width, height) = (usize::from(info.width), usize::from(info.height));
    allow(width, height)?;
    Ok(Picture {
        width,
        height,
        channels: 3,
        data: decoder.decode()?,
    })
}

fn decode_png(encoded: &[u8]) -> Result<Picture> {
    let mut decoder = png::Decoder::new(Cursor::new(encoded));
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder.read_info()?;
    let (width, height) = reader.info().size();
    allow(width as usize, height as usize)?;
    let mut data = vec![0; reader.output_buffer_size().ok_or(TOO_LARGE)?];
    let info = reader.next_frame(&mut data)?;
    if info.color_type == png::ColorType::GrayscaleAlpha {
        let gray = data.as_chunks::<2>().0;
        data = gray.iter().flat_map(|[v, a]| [*v, *v, *v, *a]).collect();
    }
    Ok(Picture {
        width: width as usize,
        height: height as usize,
        channels: 4,
        data,
    })
}

fn decode_webp(encoded: &[u8]) -> Result<Picture> {
    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(encoded))?;
    let (width, height) = decoder.dimensions();
    allow(width as usize, height as usize)?;
    let mut data = vec![0; decoder.output_buffer_size().ok_or(TOO_LARGE)?];
    decoder.read_image(&mut data)?;
    Ok(Picture {
        width: width as usize,
        height: height as usize,
        channels: if decoder.has_alpha() { 4 } else { 3 },
        data,
    })
}

/// Checks the size from the header, before there is memory for the pixels.
fn allow(width: usize, height: usize) -> Result<()> {
    let sides = width.max(height) <= MAX_SIDE;
    if sides && width * height <= MAX_PIXELS {
        Ok(())
    } else {
        Err(TOO_LARGE.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_and_scales_a_png() {
        let logo = include_bytes!("../../../assets/logo.png");
        for size in [16, 64, 700] {
            let pixels = decode_cover(logo, size, size / 2).unwrap();
            assert_eq!(pixels.data.len(), (size * (size / 2) * 4) as usize);
        }
    }

    #[test]
    fn every_pixel_gets_the_full_weight() {
        for (source, scaled) in [(100, 30), (30, 100), (1, 5), (50, 50)] {
            for (first, weights) in super::weights(source, scaled, 0, scaled) {
                assert!(first + weights.len() <= source);
                let sum: u32 = weights.iter().sum();
                assert!((65500..=65536).contains(&sum), "{sum}");
            }
        }
    }

    /// Only the header of a picture.
    fn claimed_png(width: u32, height: u32) -> Vec<u8> {
        let mut file = Vec::new();
        let mut writer = png::Encoder::new(&mut file, width, height)
            .write_header()
            .unwrap();
        writer.write_chunk(png::chunk::IDAT, &[]).unwrap();
        drop(writer);
        file
    }

    fn claimed_jpeg(width: u16, height: u16) -> Vec<u8> {
        let mut file = vec![0xff, 0xd8, 0xff, 0xc0, 0, 11, 8];
        file.extend(height.to_be_bytes());
        file.extend(width.to_be_bytes());
        file.extend([1, 1, 0x11, 0]);
        // The start of the pixels, where the headers end.
        file.extend([0xff, 0xda, 0, 8, 1, 1, 0, 0, 63, 0]);
        file
    }

    /// Without loss, the size has 14 bits for each side.
    fn claimed_webp(width: u32, height: u32) -> Vec<u8> {
        let mut file = b"RIFF\x12\0\0\0WEBPVP8L\x05\0\0\0\x2f".to_vec();
        file.extend(((width - 1) | ((height - 1) << 14)).to_le_bytes());
        file.push(0);
        file
    }

    #[test]
    fn a_claimed_size_takes_no_memory() {
        for file in [
            claimed_png(1, 2_000_000),
            claimed_png(2_000_000, 1),
            claimed_png(15_000, 15_000),
            claimed_webp(1, 16_384),
            claimed_webp(15_000, 15_000),
            claimed_jpeg(15_000, 15_000),
        ] {
            let error = decode_cover(&file, 400, 600).err().unwrap();
            assert_eq!(error.to_string(), TOO_LARGE);
        }
        // Here the decoder itself refuses.
        assert!(decode_cover(&claimed_jpeg(1, 65_000), 400, 600).is_err());
    }

    #[test]
    fn the_step_in_between_is_limited() {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, 1, 16_000);
        encoder.set_color(png::ColorType::Grayscale);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[0; 16_000]).unwrap();
        drop(writer);
        assert!(decode_cover(&file, 10, 10).is_ok());
        let error = decode_cover(&file, 4000, 10).err().unwrap();
        assert_eq!(error.to_string(), TOO_LARGE);
    }

    #[test]
    fn garbage_is_refused() {
        assert!(decode_cover(b"nothing", 10, 10).is_err());
    }
}
