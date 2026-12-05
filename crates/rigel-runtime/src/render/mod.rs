//! Stage 7: the posed tree becomes an explicit command stream.
//!
//! `docs/evaluation.md`, *7. Render*, is what this module implements. Draw
//! order is the tree's order; a composite renders its children to an offscreen
//! buffer so that blending and masking apply to the group; a mask restricts
//! where a node draws; and an opacity and a blend mode reach the draw from the
//! node that carries them.
//!
//! # This is a declared surface, not an implementation
//!
//! Every body in this module and its children is `unimplemented!()`. The types
//! and signatures were derived from
//! `docs/requirements/platform-acceptance.md` — the `DRAW-`, `CNT-`, `WARM-`,
//! `LOOP-`, `SURF-` and `CONV-` criteria, written design-blind before any of
//! this existed — and the acceptance suite is written against this surface by
//! an agent that has not seen an implementation. `docs/wip/plan.md`, *The
//! tests, and why they are not written yet*, says why the order is that way
//! round: a test author inventing a crate's public API is doing the design and
//! the implementation both, and destroys the independence the tests exist for.
//! `crates/rigel-runtime/tests/acceptance/main.rs` records the same shape for
//! S4.
//!
//! **It is a contract**, and the later tasks of `docs/wip/s5-render-stage.md`
//! fill it in rather than inventing one.
//!
//! # The three things this module is shaped by
//!
//! **A frame is countable with no device.** The stream is plain data, so
//! reading it is the whole of counting and hosted CI, which has no real GPU,
//! asserts the things that cause the timing problems
//! ([`counters`], `docs/runtime.md`, *Counters are the requirement*).
//!
//! **A draw is a function of the puppet, not of the pose.** Nothing is culled
//! and a composite is flattened at install or never, so which commands a frame
//! carries is fixed before any parameter moves (`DRAW-15`, `DRAW-16`). The
//! frame supplies placed geometry, composed opacity and bounds, and nothing
//! else.
//!
//! **The runtime owns no camera.** Puppet space reaches the surface through a
//! [`Framing`] the application supplies, and there is no default anywhere in
//! this module (`CONV-9`, [`surface`]).
//!
//! # What it may read, and what it may not
//!
//! A node's composed transform and its raw deformation offsets are **not**
//! guarded; only the accumulated transform and the evaluated vertices are safe
//! to place geometry with (`docs/concerns/security.md`). This stage is the
//! first consumer that could break that, so it is handed a
//! [`PosedTree`] and never a [`crate::Pose`] — the
//! unguarded values are unreachable from here rather than merely unused, which
//! is `DRAW-8`'s script half.

pub mod backend;
pub mod counters;
#[cfg(test)]
mod shapes;
pub mod state;
pub mod stream;
pub mod surface;

use rigel_format::Id;

use crate::handle::{NodeHandle, TextureHandle};
use crate::pose::PosedTree;
use crate::runtime::Runtime;

pub use backend::{Backend, BackendRefused};
pub use counters::{DeviceCounters, FrameCounters, StageCounters};
pub use state::{RenderState, RenderStateHandle, TargetKind};
pub use stream::{
    Bounds, Command, Compose, Draw, Frame, MaskEntry, Pass, PuppetHandle, Restriction, Span, Target,
};
pub use surface::{
    AlphaMode, ColourSpace, Extent, Framing, SurfaceFormat, SurfaceRefused, SurfaceRequirements,
    SurfaceTransform,
};

/// What one installed puppet's load derived for the render stage.
///
/// **Everything here is enumerated from the puppet's own data, at load.** The
/// draw plan — which nodes draw, in what order, into which target, with which
/// texture and which render state — and the prepared set are both functions of
/// the puppet alone, which is what lets a frame be a function of the puppet
/// too. A build that discovered either as frames reached it would satisfy every
/// frame-by-frame assertion and fail `WARM-2`, which is written for exactly
/// that gap.
///
/// Owned rather than borrowing its [`Runtime`], so that building one does not
/// hold the runtime still while it advances. Building it is **load-path work**
/// and never runs on the frame thread of a puppet already being displayed
/// (`WARM-4`).
///
/// # What install decides here
///
/// - **Which composites are flattened.** One that can reach no mask, no blend
///   mode but `normal` and no opacity but fully opaque has nothing for an
///   offscreen pass to do. *Can reach* is read from the puppet, never from what
///   a frame holds — a composite's opacity is drivable, so a per-frame test
///   would make the offscreen-pass counter pose-dependent, which is culling
///   arriving by a second route and past every criterion written against the
///   first (`DRAW-16`).
/// - **Which parts are mask parts.** A part serving as a mask is not itself
///   drawn, so it is in the walk and in no draw (`DRAW-9`).
/// - **Every mask reference, resolved.** By identifier, once, so that what
///   remains per frame is a lookup (`DRAW-7`, `LOOP-3`).
/// - **Every blend mode, resolved.** A token this build has never heard of
///   became `normal` at install, which keeps a string comparison out of the
///   frame loop and adds nothing to the prepared set (`DRAW-14`, `WARM-3`).
#[derive(Debug)]
// Every field is read once the accessors below are implemented; the allow goes
// with the last of them (task 4 of `docs/wip/s5-render-stage.md`).
#[allow(dead_code)]
pub struct PreparedPuppet {
    /// The render configurations this puppet can reach, each once.
    prepared: Vec<RenderState>,
    /// The distinct textures its drawn parts reference, each once.
    textures: Vec<TextureHandle>,
}

impl PreparedPuppet {
    /// Read an installed puppet and derive everything the render stage needs.
    ///
    /// Takes the [`Runtime`] rather than the [`rigel_format::Puppet`] because
    /// the plan is
    /// built on handles: every reference a frame carries was resolved once,
    /// here, and nothing in the frame loop resolves anything
    /// ([I3](../../../docs/invariants.md), `CNT-4`).
    pub fn of(_runtime: &Runtime) -> PreparedPuppet {
        unimplemented!()
    }

    /// Every render configuration this puppet can reach, each once.
    ///
    /// **Bounded by the puppet and not by the format** (`WARM-3`): the modes,
    /// masks and composite configurations this puppet *uses*, never the product
    /// of every combination the format admits — which would satisfy `WARM-1`
    /// completely, blow the puppet-load budget, and be invisible to every other
    /// criterion in that section.
    pub fn prepared(&self) -> &[RenderState] {
        unimplemented!()
    }

    /// One prepared configuration, as a [`Draw`] or a [`Compose`] names it.
    pub fn render_state(&self, _state: RenderStateHandle) -> &RenderState {
        unimplemented!()
    }

    /// The distinct textures this puppet's drawn parts reference.
    ///
    /// Each once, however many parts reference it, which is what makes *parts
    /// sharing one texture leave resident bytes and upload count unchanged*
    /// assertable. A texture nothing draws is **not** here, and so is neither
    /// decoded nor uploaded (`docs/concerns/performance.md`, *Memory and
    /// loading*).
    pub fn textures(&self) -> &[TextureHandle] {
        unimplemented!()
    }

    /// The identifier of the texture a handle resolves to, so that a backend
    /// can find its payload in the puppet it was loaded from.
    ///
    /// The one place this crate goes back from a handle to an identifier on
    /// the render path, and it is load-path work: a backend asks once, while
    /// uploading, never per frame ([I3](../../../docs/invariants.md)).
    pub fn texture_id(&self, _texture: TextureHandle) -> Id {
        unimplemented!()
    }

    /// Which nodes this puppet draws, in draw order.
    ///
    /// The tree's preorder with the kinds that draw nothing contributing
    /// nothing of their own, **and mask parts removed** — the walk and the
    /// drawn sequence are different sequences, and `DRAW-1` fails against a
    /// correct build if the walk is taken whole.
    pub fn draw_order(&self) -> &[NodeHandle] {
        unimplemented!()
    }
}

/// Records frames. One per render surface, and not one per puppet.
///
/// **A frame may hold several puppets**, which is why this is not part of
/// [`PreparedPuppet`]: loading an additional puppet is additive and displaces
/// nothing, and `SURF-4` asserts that inside a single frame — the new puppet's
/// draws are *additional* rather than substituted, a claim two separate frames
/// cannot carry.
///
/// # Recording a frame
///
/// ```text
/// stage.begin_frame(framing);          // the framing the application supplies
/// stage.record(&prepared, pose.posed_tree());   // once per puppet on screen
/// backend.submit(&stage.frame())?;
/// backend.present()?;
/// ```
///
/// [`RenderStage::begin_frame`] with no [`RenderStage::record`] after it is a
/// frame carrying no commands, which is a frame and not an absence: a frame is
/// produced even when there is nothing to draw, because an early return on that
/// path stops the stream rather than showing an empty one (`LOOP-5`,
/// `SURF-5`).
///
/// A failed load never reaches this type at all — there is no partially built
/// [`PreparedPuppet`] to record, so the frame is the previous frame's commands
/// recorded again ([I4](../../../docs/invariants.md), `SURF-3`).
///
/// # The frame loop allocates nothing
///
/// The buffers a frame is written into are sized by
/// [`RenderStage::reserve_for`] on the load path and written over each frame,
/// which is the shape [`Pose`](crate::Pose) already takes. `CNT-5` counts
/// allocations from the **first** presented frame, so a buffer grown on frame
/// one is a failure and not a warm-up.
// Every field is read once the methods below are implemented; see
// `PreparedPuppet` for when the allow goes.
#[allow(dead_code)]
pub struct RenderStage {
    /// The frame being recorded, in order.
    commands: Vec<Command>,
    /// Placed geometry, which a [`Draw`]'s and a [`MaskEntry`]'s spans index.
    geometry: Vec<[f32; 2]>,
    /// Resolved masks, which a [`Draw`]'s and a [`Compose`]'s spans index.
    masks: Vec<MaskEntry>,
    /// What the application supplied for the frame being recorded.
    ///
    /// `Option` because a stage that has recorded no frame has no framing, and
    /// **not** so that one can be defaulted: there is no value here the runtime
    /// chose (`CONV-9`).
    framing: Option<Framing>,
    /// How many frames have been begun.
    frames: u64,
    counters: StageCounters,
}

impl RenderStage {
    /// A stage with no frame recorded and nothing reserved.
    pub fn new() -> RenderStage {
        unimplemented!()
    }

    /// Size the frame buffers so that recording this puppet allocates nothing.
    ///
    /// **Load-path work**, called beside [`Backend::prepare`] and never on the
    /// frame thread of a puppet already being displayed (`WARM-4`). It is a
    /// separate call rather than part of [`RenderStage::record`] because the
    /// first record of a puppet would otherwise grow a buffer *inside* the
    /// measured window, and `CNT-5` measures from the first presented frame.
    ///
    /// Reserving for a puppet twice is not an error and reserves nothing
    /// further; capacity is never given back, so a replace that reserves for
    /// the new puppet before releasing the old one allocates once at most.
    pub fn reserve_for(&mut self, _prepared: &PreparedPuppet) {
        unimplemented!()
    }

    /// Begin a frame: the stream is emptied and the framing fixed.
    ///
    /// The [`Framing`] is required and is the application's
    /// (`docs/runtime.md`, *The render surface boundary*). There is no
    /// overload that omits it and no remembered value from last frame — a
    /// default transform used when the application supplies none is a camera
    /// with the question begged (`CONV-9`).
    pub fn begin_frame(&mut self, _framing: Framing) {
        unimplemented!()
    }

    /// Record one installed puppet's commands into the frame being recorded.
    ///
    /// Reads the [`PosedTree`] for the pose-dependent half — placed geometry
    /// and composed opacity — and the [`PreparedPuppet`] for everything else.
    /// The returned handle is what the frame's commands name this puppet by.
    ///
    /// Call it once per puppet on screen, in the order they are to be drawn.
    /// `rigel-runtime` neither keeps that order nor decides it: which puppets
    /// are on screen and where each sits is the scene's, which is Live's
    /// (`docs/scene.md`), and Studio's viewport is its own.
    ///
    /// **Nothing else can be recorded.** The two arguments are the whole of
    /// what reaches a frame, and both originate in a loaded puppet — which is
    /// how [I2](../../../docs/invariants.md) is structural here rather than
    /// observed in the states somebody thought of (`SURF-2`).
    pub fn record(&mut self, _prepared: &PreparedPuppet, _posed: PosedTree<'_>) -> PuppetHandle {
        unimplemented!()
    }

    /// The frame recorded so far.
    ///
    /// Borrowed from this stage and valid until the next
    /// [`RenderStage::begin_frame`].
    pub fn frame(&self) -> Frame<'_> {
        unimplemented!()
    }

    /// What recording has cost beyond what the stream shows.
    pub fn counters(&self) -> StageCounters {
        unimplemented!()
    }
}

impl Default for RenderStage {
    fn default() -> RenderStage {
        unimplemented!()
    }
}
