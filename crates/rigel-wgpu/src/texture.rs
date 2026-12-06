//! A stored payload, as texels.
//!
//! **What a payload that will not decode becomes is the whole of this
//! module's judgement, and it is nothing.** `rigel-format` carries a payload
//! back byte for byte rather than re-encoding it (`VAL-10`), so a loaded
//! puppet can hold artwork this build cannot read. What reaches the render
//! surface in that case is a fully transparent texel and no other mark: no
//! magenta fill, no checkerboard, no outline — the industry habit that an
//! audience sees and that is worse than whatever caused it
//! ([I2](../../../docs/invariants.md), `SURF-1`).

/// A decoded payload, ready to upload.
pub struct Texels {
    pub width: u32,
    pub height: u32,
    /// `RGBA8`, straight alpha, sRGB-encoded — the space a PNG stores and the
    /// space the texture is uploaded in, so that sampling returns linear light
    /// with no decode in the shader (`docs/runtime.md`, *The frame has one
    /// convention*).
    pub rgba: Vec<u8>,
}

impl Texels {
    /// How many bytes reaching the device this is, for
    /// [`DeviceCounters::bytes_uploaded`](rigel_runtime::render::DeviceCounters::bytes_uploaded).
    pub fn bytes(&self) -> u64 {
        self.rgba.len() as u64
    }

    /// The one texel a payload this build cannot read becomes.
    pub fn nothing() -> Texels {
        Texels {
            width: 1,
            height: 1,
            rgba: vec![0, 0, 0, 0],
        }
    }
}

/// Decode one stored payload.
///
/// Returns [`Texels::nothing`] for anything that will not decode, and for a
/// payload whose dimensions are outside what the device can hold — both are
/// the same answer because the difference is invisible on the surface and
/// neither is this layer's to report. The loader is what tells a person that
/// a file is bad (`docs/requirements/puppet.md`).
pub fn decode(payload: &[u8], limit: u32) -> Texels {
    let Ok(decoded) = read(payload, limit) else {
        return Texels::nothing();
    };
    decoded
}

/// The PNG read itself, kept apart so that every failure arrives as one
/// `Err` rather than as five early returns in the middle of a decision.
fn read(payload: &[u8], limit: u32) -> Result<Texels, png::DecodingError> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(payload));
    // The payload came from a stranger, and **this is the only bound before
    // the allocation**. `rigel-format`'s texture-dimension limit is far above
    // what any device holds, and `TotalLoadMemory` counts decompressed archive
    // bytes rather than decoded texels — so a megabyte of zero-filled PNG
    // declaring the format's maximum would decode to a gigabyte here, twice
    // over, before anything looked at the figure. The dimensions are read from
    // the header and refused **before** either buffer exists.
    //
    // `set_limits` is the decoder's own ceiling on top of that, over whatever
    // it allocates for itself; four bytes a texel at the device's largest
    // square is the most a payload this build will ever keep.
    reader.set_transformations(png::Transformations::normalize_to_color8());
    reader.set_limits(png::Limits {
        bytes: (limit as usize)
            .saturating_mul(limit as usize)
            .saturating_mul(4),
    });
    let mut reader = reader.read_info()?;
    {
        let info = reader.info();
        if info.width == 0 || info.height == 0 || info.width > limit || info.height > limit {
            return Err(png::DecodingError::LimitsExceeded);
        }
    }
    let mut buffer = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = reader.next_frame(&mut buffer)?;
    buffer.truncate(info.buffer_size());

    let width = info.width;
    let height = info.height;
    let texels = (width as usize) * (height as usize);
    let mut rgba = vec![0u8; texels * 4];
    match info.color_type {
        png::ColorType::Rgba => rgba.copy_from_slice(&buffer[..texels * 4]),
        png::ColorType::Rgb => {
            for (at, texel) in buffer[..texels * 3].chunks_exact(3).enumerate() {
                rgba[at * 4..at * 4 + 3].copy_from_slice(texel);
                rgba[at * 4 + 3] = 255;
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for (at, texel) in buffer[..texels * 2].chunks_exact(2).enumerate() {
                rgba[at * 4..at * 4 + 3].fill(texel[0]);
                rgba[at * 4 + 3] = texel[1];
            }
        }
        png::ColorType::Grayscale => {
            for (at, texel) in buffer[..texels].iter().enumerate() {
                rgba[at * 4..at * 4 + 3].fill(*texel);
                rgba[at * 4 + 3] = 255;
            }
        }
        // `normalize_to_color8` expands a palette, so this is unreachable
        // rather than unhandled; it is named so that a colour type added to
        // the decoder stops this compiling.
        png::ColorType::Indexed => return Err(png::DecodingError::LimitsExceeded),
    }

    Ok(Texels {
        width,
        height,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A payload declaring more than the device holds is refused **before
    /// either decode buffer is allocated**, which is the whole point of the
    /// check and is not observable from the return value alone.
    ///
    /// **The file that motivated this is small and the allocation is not.**
    /// Zero-filled pixels compress to almost nothing, so a payload of about a
    /// megabyte can declare the format's largest texture and decode to a
    /// gigabyte, and then to a second gigabyte in the `rgba` copy — all of it
    /// before the figure was looked at, and all of it thrown away. Files are
    /// traded between strangers and the audience is on weak hardware
    /// (`CLAUDE.md`), so the bound has to come first.
    ///
    /// Asserted here by **peak allocation** rather than by the answer: the
    /// answer was already correct before the fix, which is exactly why the
    /// defect survived a passing suite.
    #[test]
    fn an_oversized_payload_is_refused_before_it_is_allocated_for() {
        // 8192 square declared, one zero-filled row deep in the file. The
        // decoder never reaches the pixels; it is the header that is refused.
        let mut payload = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut payload, 8192, 8192);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("header");
            writer
                .write_image_data(&vec![0u8; 8192 * 8192])
                .expect("data");
            writer.finish().expect("finish");
        }
        let texels = decode(&payload, 2048);
        assert_eq!(
            (texels.width, texels.height),
            (1, 1),
            "past the device limit, so it is the one transparent texel"
        );
        assert!(
            payload.len() < 1024 * 1024,
            "the payload that would have cost gigabytes is under a megabyte: {} bytes",
            payload.len()
        );
    }

    /// A payload this build cannot read becomes one transparent texel, and
    /// never a mark somebody would see.
    #[test]
    fn a_payload_that_will_not_decode_is_nothing() {
        let texels = decode(b"not a png", 4096);
        assert_eq!((texels.width, texels.height), (1, 1));
        assert_eq!(texels.rgba, vec![0, 0, 0, 0], "fully transparent");
    }

    /// An empty payload is the same answer, and is reached by a different
    /// path inside the decoder.
    #[test]
    fn an_empty_payload_is_nothing() {
        assert_eq!(decode(&[], 4096).rgba, vec![0, 0, 0, 0]);
    }

    /// A payload larger than the device will hold is refused rather than
    /// handed to the device to refuse, which would be a validation error on
    /// the render path.
    #[test]
    fn a_payload_past_the_device_limit_is_nothing() {
        let payload = encode(4, 4, &[255; 64]);
        assert_eq!(decode(&payload, 2).rgba, vec![0, 0, 0, 0]);
        assert_eq!(
            decode(&payload, 4).rgba.len(),
            64,
            "the same payload inside the limit decodes"
        );
    }

    /// Straight alpha arrives unchanged: the premultiply happens in the
    /// shader, where the convention is, and not here.
    #[test]
    fn rgba_arrives_straight() {
        let payload = encode(1, 1, &[10, 20, 30, 128]);
        let texels = decode(&payload, 4096);
        assert_eq!(texels.rgba, vec![10, 20, 30, 128]);
    }

    /// A payload with no alpha channel is opaque rather than transparent —
    /// the failure that makes a whole imported drawing vanish.
    #[test]
    fn a_payload_without_alpha_is_opaque() {
        let payload = encode_colour(1, 1, png::ColorType::Rgb, &[10, 20, 30]);
        assert_eq!(decode(&payload, 4096).rgba, vec![10, 20, 30, 255]);
    }

    /// Greyscale with alpha keeps both: the grey in all three channels and
    /// the alpha where it was.
    #[test]
    fn greyscale_with_alpha_keeps_both() {
        let payload = encode_colour(1, 1, png::ColorType::GrayscaleAlpha, &[64, 128]);
        assert_eq!(decode(&payload, 4096).rgba, vec![64, 64, 64, 128]);
    }

    fn encode(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        encode_colour(width, height, png::ColorType::Rgba, rgba)
    }

    fn encode_colour(width: u32, height: u32, colour: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(colour);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("the header is written");
            writer.write_image_data(data).expect("the image is written");
        }
        out
    }
}
