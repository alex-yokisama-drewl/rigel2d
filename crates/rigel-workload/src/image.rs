//! Texture sizes, and the payloads for them.
//!
//! **The artwork row is reproduced exactly, not approximately.** *Source
//! artwork* is a pixel total, and a near-square tiling of an arbitrary total
//! over an arbitrary number of textures generally leaves a remainder — a few
//! hundred pixels out of twenty-five million, invisible in megapixels and still
//! a dimension the loaded puppet would fail to reproduce. [`texture_sizes`]
//! closes it by factorising the remainder onto the last texture instead of
//! dropping it.
//!
//! **Nothing is cropped.** `docs/format.md` has a texture cropped to its own
//! content and carries the crop rectangle so the authored space can be
//! reconstructed; a generated texture's content *is* its authored rectangle, so
//! the crop is the whole of it. That is also what keeps the two texture rows
//! consistent with each other: *GPU-resident texture bytes* is four times
//! *Source artwork* in both declared pairs, which holds only if what is
//! resident is the authored rectangle rather than something smaller.

use crate::rng::Rng;

/// The largest side `docs/format.md` admits for a texture.
///
/// Repeated here rather than read from `limits.rs`, because this crate depends
/// on no other crate in the workspace. It bounds a **shape this generator
/// chooses**, so it is not the circular derivation
/// `docs/wip/s3-workload-generator.md` rules out: nothing about the workload is
/// taken from the limits table, only a refusal to emit a file the loader would
/// turn away.
const MOST_PER_SIDE: u64 = 16384;

/// Sizes for `count` textures whose areas sum to exactly `pixels`.
///
/// All but the last are the same near-square size; the last absorbs whatever is
/// left, factorised so both its sides are legal. `None` when no such tiling
/// exists — a remainder that is prime and large, for instance, which only a
/// different texture count can fix.
pub fn texture_sizes(count: usize, pixels: u64) -> Option<Vec<[u32; 2]>> {
    if count == 0 || pixels == 0 {
        return None;
    }
    if count == 1 {
        let (width, height) = factor_near_square(pixels)?;
        return Some(vec![[width as u32, height as u32]]);
    }

    let each = pixels / count as u64;
    let side = (each as f64).sqrt().round().max(1.0) as u64;

    // Walk the common height outward from the near-square one. Lowering it
    // leaves more for the last texture, raising it leaves less; the first
    // height whose remainder factorises wins, and the search is bounded so a
    // hopeless declaration is refused rather than looped over.
    for step in 0..512i64 {
        for height in [side as i64 - step, side as i64 + step] {
            if height < 1 {
                continue;
            }
            let height = height as u64;
            if side > MOST_PER_SIDE || height > MOST_PER_SIDE {
                continue;
            }
            let used = side * height * (count as u64 - 1);
            if used >= pixels {
                continue;
            }
            let Some((width, last)) = factor_near_square(pixels - used) else {
                continue;
            };
            let mut sizes = vec![[side as u32, height as u32]; count - 1];
            sizes.push([width as u32, last as u32]);
            return Some(sizes);
        }
    }
    None
}

/// `value` as `a * b` with both factors at or below [`MOST_PER_SIDE`] and `a`
/// as close to the square root as its divisors allow.
fn factor_near_square(value: u64) -> Option<(u64, u64)> {
    if value == 0 {
        return None;
    }
    let root = (value as f64).sqrt() as u64;
    for a in (1..=root.max(1)).rev() {
        if value.is_multiple_of(a) && value / a <= MOST_PER_SIDE && a <= MOST_PER_SIDE {
            return Some((a, value / a));
        }
    }
    None
}

/// RGBA8 pixels for a `width × height` texture.
///
/// A deterministic function of the dimensions and a per-texture seed, so a
/// rebuild reproduces the same bytes. Nothing here reads a file or a clock.
///
/// Fully opaque, because this is the authored rectangle and nothing is cropped
/// away from it.
///
/// **How compressible the artwork is matters, and is not a declared
/// dimension.** An obvious synthetic pattern — a gradient, a checker — deflates
/// a hundred to one, which would make a twenty-five-megapixel workload a
/// one-megabyte file and every *Puppet load* figure measured against it
/// meaningless. Real artwork is somewhere between that and noise.
///
/// **What this writes is noise, at the top of that range and not in the middle
/// of it.** Each of the three colour channels is a smooth base plus a **full
/// eight-bit** uniform draw, which leaves the colour channels effectively
/// random; only the alpha channel is constant. The archives this produces come
/// to within a quarter of a per cent of their declared resident bytes, which is
/// what near-maximum entropy looks like and not what a conservative middle
/// would.
///
/// So the choice is **pessimistic about bytes**: the archive, the disk read and
/// the inflate are at or above what any real artwork of these dimensions would
/// cost, and a *Puppet load* budget measured here cannot be flattered by a
/// synthetic pattern. It says **nothing** about decode cost. Nothing has
/// measured whether noise is dearer or cheaper to decode than real artwork at
/// the same dimensions, and the usual PNG row filters behave differently on the
/// two, so a decode figure taken against this workload is not known to be
/// pessimistic in the same way.
///
/// `image::payload_is_near_incompressible` in `src/tests.rs` is what holds this
/// — nothing in the dimension table would catch a pattern that deflated.
fn pattern(width: u32, height: u32, seed: u64) -> Vec<u8> {
    let mut rng = Rng::new(seed);
    let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
    let tint = [
        (rng.next_u64() & 0x3f) as u8,
        (rng.next_u64() & 0x3f) as u8,
        (rng.next_u64() & 0x3f) as u8,
    ];
    let mut at = 0usize;
    for y in 0..height {
        for x in 0..width {
            // One draw per pixel rather than four: the sequence is the cost
            // that scales with megapixels, and a 64-bit word carries noise
            // enough for a pixel.
            let noise = rng.next_u64();
            pixels[at] = tint[0]
                .wrapping_add((x * 3) as u8)
                .wrapping_add(noise as u8);
            pixels[at + 1] = tint[1]
                .wrapping_add((y * 5) as u8)
                .wrapping_add((noise >> 8) as u8);
            pixels[at + 2] = tint[2]
                .wrapping_add((x ^ y) as u8)
                .wrapping_add((noise >> 16) as u8);
            pixels[at + 3] = 255;
            at += 4;
        }
    }
    pixels
}

/// A PNG payload for one texture.
///
/// The compression level is pinned rather than left to the encoder's default,
/// for the reason every zip default is pinned: a default that moves with a
/// dependency moves the bytes. `Fast` is chosen because the payload above is
/// near-incompressible by construction, so a slower level buys nothing and
/// costs minutes over a three-hundred-megapixel workload.
pub fn payload(width: u32, height: u32, seed: u64) -> Vec<u8> {
    let pixels = pattern(width, height, seed);
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().expect("PNG header");
        writer.write_image_data(&pixels).expect("PNG image data");
        writer.finish().expect("PNG finish");
    }
    out
}
