//! Texture payloads.
//!
//! `docs/format.md`: one archive entry per distinct texture, PNG, **cropped to
//! its own content**. So what is encoded here is the crop rectangle's pixels,
//! never the authored image — the authored dimensions and the crop live in the
//! texture record in `puppet.json`.
//!
//! The patterns are deterministic functions of their arguments, so a rebuild
//! reproduces the same bytes. Nothing here reads a file, a clock or a random
//! source.
//!
//! # Two kinds of payload, for two kinds of reader
//!
//! [`payload`] is the **machine's**: a checkerboard whose red and green ramp
//! with position and a seed, which makes a texel's provenance readable from
//! its value and nothing else. Every fixture but `legible` uses it, and a
//! great many hand-derived expectations are written against it, so neither it
//! nor [`pattern`] may change.
//!
//! [`block_payload`] and [`disc_payload`] are the **person's**, and exist
//! because the first kind defeated S5's human gate: told apart by eye, two
//! parts carrying the same pattern at a different offset are the same picture
//! twice. One flat colour and one plain shape per part is what a person can
//! name out loud, which is the whole of what `legible` is for
//! (`docs/wip/s5-render-stage.md`, task 11).

/// RGBA8 pixels for a `width` × `height` test pattern.
///
/// Fully opaque: this is the *cropped* content, and the padding a texture
/// record declares is outside it by construction.
fn pattern(width: u32, height: u32, seed: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let checker = ((x / 4 + y / 4) % 2) as u8;
            pixels.push((x * 7 + seed * 31) as u8);
            pixels.push((y * 11 + seed * 17) as u8);
            pixels.push(checker * 255);
            pixels.push(255);
        }
    }
    pixels
}

/// RGBA8 as a PNG, eight bits a channel and no interlacing.
///
/// The one encoder, so that a payload added later cannot differ from the
/// corpus's in anything but its pixels.
fn encode(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("PNG header");
        writer.write_image_data(pixels).expect("PNG image data");
        writer.finish().expect("PNG finish");
    }
    out
}

/// A PNG payload for a texture, cropped to its content.
pub fn payload(width: u32, height: u32, seed: u32) -> Vec<u8> {
    encode(width, height, &pattern(width, height, seed))
}

/// How many sub-positions a side of a pixel is tested at when a shape's edge
/// falls inside it.
///
/// Eight, so a texel on the edge of a disc carries one of sixty-five coverages
/// rather than one of two. The viewer scales a fixture's artwork up by about
/// half again, and a hard-edged circle at that magnification reads as a
/// staircase — which is a thing a person asked to judge a shape would report
/// as wrong.
const SUBSAMPLES: i64 = 8;

/// RGBA8 pixels for a rectangle of one flat colour, fully opaque.
fn block(width: u32, height: u32, colour: [u8; 3]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..(width * height) {
        pixels.extend_from_slice(&[colour[0], colour[1], colour[2], 255]);
    }
    pixels
}

/// RGBA8 pixels for the ellipse inscribed in the rectangle, one flat colour,
/// **transparent outside it**.
///
/// Straight alpha, which is what the draw shader premultiplies
/// (`crates/rigel-wgpu/src/draw.wgsl`); the colour is the same in every texel
/// and only the alpha varies, so an edge texel is the shape's own colour at a
/// partial coverage rather than a blend with something.
///
/// **Integer arithmetic throughout.** Coverage is counted over sub-positions
/// on a fixed lattice and compared by the ellipse's equation multiplied out,
/// so the payload is a function of the two sides and the colour on every
/// machine — which `scripts/fixtures-check.sh` requires of every byte here.
fn disc(width: u32, height: u32, colour: [u8; 3]) -> Vec<u8> {
    // Everything below is in units of a pixel divided by `2 * SUBSAMPLES`, so
    // that a sub-position's centre and the ellipse's own centre are both whole
    // numbers. The radii are the half-sides in those units.
    let radius_x = SUBSAMPLES * i64::from(width);
    let radius_y = SUBSAMPLES * i64::from(height);
    let total = SUBSAMPLES * SUBSAMPLES;

    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..i64::from(height) {
        for x in 0..i64::from(width) {
            let mut covered = 0i64;
            for row in 0..SUBSAMPLES {
                let dy = 2 * SUBSAMPLES * y + 2 * row + 1 - radius_y;
                for column in 0..SUBSAMPLES {
                    let dx = 2 * SUBSAMPLES * x + 2 * column + 1 - radius_x;
                    // (dx/rx)² + (dy/ry)² ≤ 1, multiplied through by (rx·ry)².
                    if dx * dx * radius_y * radius_y + dy * dy * radius_x * radius_x
                        <= radius_x * radius_x * radius_y * radius_y
                    {
                        covered += 1;
                    }
                }
            }
            let alpha = (covered * 255 + total / 2) / total;
            pixels.extend_from_slice(&[colour[0], colour[1], colour[2], alpha as u8]);
        }
    }
    pixels
}

/// A PNG payload for a rectangle of one flat colour.
pub fn block_payload(width: u32, height: u32, colour: [u8; 3]) -> Vec<u8> {
    encode(width, height, &block(width, height, colour))
}

/// A PNG payload for the ellipse inscribed in a rectangle, transparent outside
/// it.
pub fn disc_payload(width: u32, height: u32, colour: [u8; 3]) -> Vec<u8> {
    encode(width, height, &disc(width, height, colour))
}

/// Bytes that are present where a payload belongs and do not decode as an
/// image. The PNG signature is intact and the rest is not, so a loader that
/// sniffs the entry still has to fail on the contents — which is what
/// `rigged:texture-payload-corrupt` is for.
pub fn corrupt_payload() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    bytes.extend_from_slice(b"this is not a PNG beyond the signature");
    bytes
}
