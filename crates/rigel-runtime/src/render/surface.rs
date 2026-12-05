//! Where the frame goes: the transform and the extent the application supplies,
//! and what the runtime requires of the surface it is handed.
//!
//! **The runtime owns no camera.** Puppet space reaches the surface through a
//! transform the application supplies, together with the extent it is drawing
//! into — settled 2026-12-05, `docs/runtime.md`, *The render surface boundary*.
//! The runtime does not decide where the origin sits, what part of the puppet
//! is visible, or how a pan or a zoom works, because framing is a product
//! decision and the runtime is embedded in two applications that frame
//! differently.
//!
//! Nothing in this module carries a [`Default`], and that is deliberate rather
//! than an omission: a default transform used when the application supplies
//! none is a camera with the question begged, which is what `CONV-9` is written
//! against. [`crate::render::RenderStage::begin_frame`] takes a [`Framing`] by
//! value and there is no other way to start a frame.

/// A target's size in pixels.
///
/// What the application is drawing into, and the space
/// [`crate::render::Bounds`] and *estimated shaded pixels* are measured in
/// (`docs/runtime.md`, *Counters are the requirement*).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Extent {
    pub width: u32,
    pub height: u32,
}

impl Extent {
    /// This extent's area in pixels, as the counter definition needs it.
    ///
    /// `u64` because the product of two `u32`s is not a `u32`, and a load limit
    /// bounds a texture rather than a surface.
    pub fn area(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

/// The affine map from puppet space to a target's pixels, supplied by the
/// application.
///
/// **The same convention as [`crate::AccumulatedTransform`]** — a column-major
/// linear part and a translation, a point placed by
/// `linear[0] * x + linear[1] * y + translation` — and a separate type for a
/// separate thing: that one is accumulated down the tree by the evaluation
/// pass, this one is handed in from outside it and is accumulated from nothing.
/// A renderer that assumed the other multiplication order or a transposed
/// linear part would produce a puppet subtly wrong everywhere rather than
/// obviously wrong anywhere (`docs/evaluation.md`, *5–6*; `CONV-1`).
///
/// It carries whatever flip, pan and zoom the application wants, which is what
/// makes the mapping **data rather than convention** — and so what lets
/// `CONV-8` assert that a known puppet point lands on a known surface point.
/// Without it every structural assertion about a frame passes unchanged if the
/// puppet renders upside down.
///
/// Puppet space has **`+y` downward** (`docs/evaluation.md`, *The axis
/// convention*). The stage introduces no flip of its own on top of that
/// (`CONV-3`); any flip in a frame is in this value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceTransform {
    /// The linear part, **by column**: `linear[0]` is where the x basis vector
    /// lands and `linear[1]` where the y one does.
    pub linear: [[f32; 2]; 2],
    /// The translation column, in target pixels.
    pub translation: [f32; 2],
}

impl SurfaceTransform {
    /// A point of puppet space, placed in target pixels.
    ///
    /// The whole of what the stage does with this value, written once so that a
    /// test deriving `CONV-8`'s expectation by hand and the stage placing a
    /// vertex cannot disagree about the convention.
    pub fn place(&self, point: [f32; 2]) -> [f32; 2] {
        [
            self.linear[0][0] * point[0] + self.linear[1][0] * point[1] + self.translation[0],
            self.linear[0][1] * point[0] + self.linear[1][1] * point[1] + self.translation[1],
        ]
    }
}

/// What the application supplies for one frame: where the puppet goes, and how
/// big the thing it is going into is.
///
/// **No [`Default`], ever** (`CONV-9`). Both fields are the application's
/// answer to a product question, and a runtime that invented either would put
/// one answer inside Studio's viewport and Live's output
/// (`docs/runtime.md`, *The render surface boundary*).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    /// Puppet space to the surface's pixels.
    pub to_surface: SurfaceTransform,
    /// The surface's size in pixels.
    pub extent: Extent,
}

/// The pixel format of the surface the runtime is handed.
///
/// Only the distinction the transparency spike settled is modelled: an sRGB
/// surface applies the transfer function a **second** time, over a frame the
/// runtime already produced in linear light (`docs/stack.md`, *What the
/// transparency spike settled*; `docs/decisions.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SurfaceFormat {
    /// What the spike pinned, on every platform.
    Bgra8Unorm,
    /// The same format with the transfer function applied on write. **Refused**
    /// — this is the thing a newcomer "fixes" to (`CONV-5`).
    Bgra8UnormSrgb,
    /// Any other format the host offered, carried so that a refusal can name
    /// what it was handed rather than only what it wanted.
    Other,
}

/// What the surface says its values mean to the compositor.
///
/// Pinned explicitly rather than left to the host, which is the second half of
/// `docs/stack.md`'s rule: *the surface format and its colour space must be
/// pinned explicitly, on every platform*. The colour space does not encode
/// anything — values still reach the surface unencoded — it tells the
/// compositor how to read them, and a host left to guess is a host that guesses
/// differently on the next machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColourSpace {
    /// What the runtime requires.
    Srgb,
    /// The surface declared none and left it to the host. **Refused**, because
    /// *pinned explicitly* is the rule and a default is not a pin (`CONV-5`).
    Unspecified,
}

/// How the surface's alpha is composited by whatever receives it.
///
/// The runtime's frame is **premultiplied**, which is half of the one
/// convention `docs/runtime.md` fixes. `Opaque` and `Inherit` are what wgpu
/// reported on Windows, where no backend offers an alpha-capable swapchain
/// (`docs/stack.md`) — they are modelled so a refusal can say which it was
/// handed, not because either is accepted on a route that needs transparency.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlphaMode {
    Premultiplied,
    Opaque,
    Inherit,
}

/// The surface configuration the runtime asks for, and what it will accept.
///
/// `CONV-5` asserts both halves: what is asked for, and that an offer which
/// would apply the transfer function a second time is **refused** rather than
/// silently accepted. The refusal is why this is a type and not three
/// constants — a build that merely preferred `Bgra8Unorm` and fell back would
/// pass an assertion over its request and fail the requirement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SurfaceRequirements {
    pub format: SurfaceFormat,
    pub colour_space: ColourSpace,
    pub alpha: AlphaMode,
}

impl SurfaceRequirements {
    /// What the runtime requires, on every platform.
    ///
    /// One value and no `cfg`, which is `CONV-4`'s structural half: a
    /// platform-conditional path here would put the Studio-versus-Live
    /// divergence the shared runtime exists to prevent back inside the frame
    /// loop, and each platform's own tests would pass.
    pub const REQUIRED: SurfaceRequirements = SurfaceRequirements {
        format: SurfaceFormat::Bgra8Unorm,
        colour_space: ColourSpace::Srgb,
        alpha: AlphaMode::Premultiplied,
    };

    /// Whether a surface the host offered may be drawn into.
    ///
    /// Each refusal names the one field that disagreed, because a message
    /// saying only *unsupported surface* leaves a person to guess which of
    /// three pins the host missed.
    pub fn accept(offered: &SurfaceRequirements) -> Result<(), SurfaceRefused> {
        // A `match` per field, each listing what is accepted and refusing the
        // rest by name. Not `!=` against `REQUIRED`, which would say only that
        // something disagreed, and not a wildcard arm, which would silently
        // accept an inhabitant added later.
        match offered.format {
            SurfaceFormat::Bgra8Unorm => {}
            refused @ (SurfaceFormat::Bgra8UnormSrgb | SurfaceFormat::Other) => {
                return Err(SurfaceRefused::Format(refused));
            }
        }
        match offered.colour_space {
            ColourSpace::Srgb => {}
            refused @ ColourSpace::Unspecified => {
                return Err(SurfaceRefused::ColourSpace(refused));
            }
        }
        match offered.alpha {
            AlphaMode::Premultiplied => {}
            refused @ (AlphaMode::Opaque | AlphaMode::Inherit) => {
                return Err(SurfaceRefused::Alpha(refused));
            }
        }
        Ok(())
    }
}

/// Why a surface the host offered cannot be drawn into.
///
/// A refusal and never a fallback: a build that accepted an sRGB surface and
/// compensated would be a second colour convention, which is the thing
/// `docs/runtime.md`'s *The frame has one convention* forbids.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SurfaceRefused {
    /// The offered format applies the transfer function a second time, or is
    /// not one the runtime writes.
    Format(SurfaceFormat),
    /// The offered surface left its colour space to the host.
    ColourSpace(ColourSpace),
    /// The offered surface does not composite premultiplied alpha.
    Alpha(AlphaMode),
}
