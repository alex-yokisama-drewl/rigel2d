//! Compiled render state: what a draw is drawn **with**, and what the warm-up
//! pass prepares before the first frame is presented.
//!
//! [I5](../../../../docs/invariants.md) binds this module and nothing else in
//! the render stage: every state a loaded puppet can reach exists before the
//! first presented frame, enumerated from the puppet's own data at load rather
//! than discovered when a frame first needs it (`docs/runtime.md`, *Counters
//! are the requirement*; `WARM-2`).
//!
//! # What is state here and what is not
//!
//! **A blend mode is compiled render state and an opacity is not.** An opacity
//! is a value handed to a shader already compiled, so it creates nothing and
//! carries no I5 obligation; a blend mode is the arithmetic the pipeline
//! encodes (`docs/vocabulary.md`;
//! `docs/requirements/puppet.md`, *A part carries an opacity and a blend
//! mode*). That line is drawn **structurally** here: [`RenderState`] has no
//! opacity field, so `WARM-6`'s *an opacity creates no render state, anywhere
//! in its range* is a property of the type rather than of a loop somebody
//! remembered to write.

use rigel_format::BlendMode;

/// Which attachment-and-load-op configuration a draw goes into.
///
/// wgpu creates render passes and framebuffers **lazily, on first use**, which
/// lands inside the frame loop on the first frame that reaches a given
/// configuration — cheap metadata objects rather than a shader compile, and
/// still a non-zero resource-creation counter and still I5 violated as stated
/// (`docs/runtime.md`, *What the stack settled*). So the configuration is part
/// of what is enumerated and prepared, not only the pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetKind {
    /// The surface the frame is presented on.
    Surface,
    /// A buffer a composite renders its children into, composited back into the
    /// enclosing target afterwards.
    Offscreen,
}

/// One render configuration a loaded puppet can reach.
///
/// The members of the **prepared set**
/// ([`crate::render::PreparedPuppet::prepared`]), one per distinct
/// configuration the puppet uses — never per draw, and never the product of
/// every combination the *format* admits, which is the mistake `WARM-3` is the
/// only criterion that sees.
///
/// *Can reach* is read from the puppet at install and never from what a frame
/// holds. With nothing culled and a composite flattened at install, every
/// configuration a puppet can reach **is** reached on its first presented
/// frame — so a lazily preparing build hitches on frame one where `WARM-1`
/// sees it, and what `WARM-2` still carries alone is that the set exists
/// *before* that frame rather than on it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RenderState {
    /// The arithmetic by which the draw combines with what is beneath it.
    ///
    /// Never [`BlendMode::Unfamiliar`]: a token this build has never heard of
    /// resolved to [`BlendMode::Normal`] at install, so an unfamiliar mode adds
    /// **nothing** to the prepared set and the part is still drawn
    /// (`DRAW-14`, `WARM-3`).
    pub blend: BlendMode,
    /// Whether the draw is restricted by a mask.
    ///
    /// A `bool` and not a count: what the state must encode is whether the
    /// pipeline samples a restriction at all. How many masks a node carries,
    /// and whether any is inverted, is per-draw data on the stream
    /// ([`crate::render::MaskEntry`]) and must not multiply the prepared set by
    /// the rig's mask count.
    pub masked: bool,
    /// Which attachment configuration the draw goes into.
    pub target: TargetKind,
}

/// One member of a [`PreparedPuppet`](crate::render::PreparedPuppet)'s prepared
/// set, as a draw names it.
///
/// Carried on a draw so that *resolving what a part draws with* is a lookup and
/// never a search (`LOOP-2`): the state a part uses is fixed by the puppet, so
/// it is decided at install and the frame loop carries this.
///
/// Opaque, and valid only for the `PreparedPuppet` that issued it. Two puppets'
/// handles are not interchangeable, for the reason
/// [`crate::NodeHandle`]'s are not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RenderStateHandle(pub(crate) usize);
