//! Telling when a window shows its commit rows, by its pixels, with the same rule for every app
//! (ADR 0001, decision 6).

use std::collections::HashMap;

/// A part of a window, in fractions of its width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Rows count as shown once this share of the region differs from its background.
/// A screen of text rows covers about a tenth of it; an empty list, none.
pub const ROWS_SHOWN_SHARE: f64 = 0.03;

/// How far a channel may stray from the background color and still count as background, out of 255.
const BACKGROUND_TOLERANCE: u8 = 24;

/// A 32-bit BMP file of a capture: rows of `width` pixels, top row first, blue in the low byte.
pub fn bmp(pixels: &[u32], width: usize) -> Vec<u8> {
    const HEADERS: u32 = 14 + 40;
    let height = pixels.len() / width.max(1);
    let image = (width * height * 4) as u32;
    let mut file = Vec::with_capacity((HEADERS + image) as usize);
    file.extend_from_slice(b"BM");
    file.extend_from_slice(&(HEADERS + image).to_le_bytes());
    file.extend_from_slice(&0u32.to_le_bytes());
    file.extend_from_slice(&HEADERS.to_le_bytes());
    file.extend_from_slice(&40u32.to_le_bytes());
    file.extend_from_slice(&(width as i32).to_le_bytes());
    // A negative height stores the top row first.
    file.extend_from_slice(&(-(height as i32)).to_le_bytes());
    file.extend_from_slice(&1u16.to_le_bytes());
    file.extend_from_slice(&32u16.to_le_bytes());
    file.extend_from_slice(&[0; 24]);
    for pixel in &pixels[..width * height] {
        file.extend_from_slice(&pixel.to_le_bytes());
    }
    file
}

/// The share of `region` that differs from its most common color.
/// `pixels` are rows of `width` 32-bit pixels, in any channel order.
pub fn drawn_share(pixels: &[u32], width: usize, region: Region) -> f64 {
    let height = pixels.len() / width.max(1);
    let x = (region.left * width as f64) as usize..(region.right * width as f64) as usize;
    let y = (region.top * height as f64) as usize..(region.bottom * height as f64) as usize;
    let inside: Vec<u32> = y
        .flat_map(|row| {
            pixels[row * width..(row + 1) * width][x.clone()]
                .iter()
                .copied()
        })
        .map(|pixel| pixel & 0x00ff_ffff)
        .collect();
    if inside.is_empty() {
        return 0.;
    }
    let mut counts: HashMap<u32, usize> = HashMap::new();
    for &pixel in &inside {
        *counts.entry(pixel).or_default() += 1;
    }
    let background = counts
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map_or(0, |(pixel, _)| pixel);
    let drawn = inside
        .iter()
        .filter(|&&pixel| !close(pixel, background))
        .count();
    drawn as f64 / inside.len() as f64
}

fn close(a: u32, b: u32) -> bool {
    (0..3).all(|channel| {
        let (a, b) = ((a >> (channel * 8)) as u8, (b >> (channel * 8)) as u8);
        a.abs_diff(b) <= BACKGROUND_TOLERANCE
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHOLE: Region = Region {
        left: 0.,
        top: 0.,
        right: 1.,
        bottom: 1.,
    };

    #[test]
    fn a_bmp_holds_its_headers_then_the_pixels_top_row_first() {
        let file = bmp(&[1, 2, 3, 4, 5, 6], 3);
        assert_eq!(&file[..2], b"BM");
        assert_eq!(file.len(), 54 + 6 * 4);
        assert_eq!(u32::from_le_bytes(file[2..6].try_into().unwrap()), 54 + 24);
        assert_eq!(i32::from_le_bytes(file[18..22].try_into().unwrap()), 3);
        assert_eq!(i32::from_le_bytes(file[22..26].try_into().unwrap()), -2);
        assert_eq!(&file[54..58], &1u32.to_le_bytes());
        assert_eq!(&file[74..78], &6u32.to_le_bytes());
    }

    #[test]
    fn an_empty_list_has_nothing_drawn() {
        let pixels = vec![0x001c1e23; 100 * 50];
        assert_eq!(drawn_share(&pixels, 100, WHOLE), 0.);
    }

    #[test]
    fn text_on_the_background_counts_and_noise_does_not() {
        let mut pixels = vec![0x001c1e23; 100 * 50];
        // One pixel in ten is text, and every other pixel is off by a shade, as anti-aliasing and gradients are.
        for (index, pixel) in pixels.iter_mut().enumerate() {
            if index % 10 == 0 {
                *pixel = 0x00d5d8de;
            } else if index % 2 == 1 {
                *pixel = 0x001e2025;
            }
        }
        let share = drawn_share(&pixels, 100, WHOLE);
        assert!((share - 0.1).abs() < 0.001, "{share}");
        assert!(share >= ROWS_SHOWN_SHARE);
    }

    #[test]
    fn only_the_region_is_looked_at() {
        let mut pixels = vec![0x00ffffff; 100 * 50];
        for row in 0..50 {
            pixels[row * 100..row * 100 + 50].fill(0);
        }
        let left = Region {
            right: 0.5,
            ..WHOLE
        };
        assert_eq!(drawn_share(&pixels, 100, left), 0.);
        assert_eq!(drawn_share(&pixels, 100, WHOLE), 0.5);
    }
}
