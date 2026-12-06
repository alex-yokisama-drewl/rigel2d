//! Evaluation and render, on [`rigel_format`]. See `docs/runtime.md` for what
//! this crate owns and where its boundaries are.
//!
//! # This is a declared surface, being filled in
//!
//! The types, errors and signatures were derived from
//! `docs/requirements/puppet-acceptance.md` and `docs/evaluation.md` by
//! `acceptance-planner`, which **has not seen an implementation** — there was
//! none. The acceptance suite in `tests/acceptance/` is written against this
//! surface, and a criterion with no implementation behind it fails at an
//! `unimplemented!()`, which is what confirms it (`.claude/rules/testing.md`).
//!
//! The surface exists because a test calling an API that does not exist does
//! not fail; it fails to compile, and a compile error asserts nothing. S2 and
//! S2b took the same shape — see `git show 26d05dc`.
//!
//! **Stage 7 is declared and not built.** [`render`] names the command stream,
//! the counters read from it and the backend boundary, derived from
//! `docs/requirements/platform-acceptance.md` the same way and for the same
//! reason: no render API existed at all, so one had to be named before an
//! acceptance test could call it (`docs/wip/s5-render-stage.md`, task 2).
//!
//! **It is a contract**, and the tasks of `docs/wip/s4-evaluation-pass.md`
//! implement it one at a time rather than inventing one. What is behind it
//! today is the resolution, the posed tree's storage, **stages 1 to 6** and
//! **physics**: every stored identifier resolved to a handle at install, the
//! buffers one frame writes into, the frame loop's own bookkeeping, one value
//! per parameter — the base driver, every playing track added, then one clamp
//! — each node's own composed transform and accumulated deformation, summed
//! from the bindings on it in ascending binding identifier with a physics
//! node's own simulated displacement joining after them, and that transform
//! composed down the tree — as an [`AccumulatedTransform`], the affine matrix
//! stage 5 produces — and each enclosing deformer's displacement added into
//! the geometry [`Pose::vertices`] returns.
//!
//! **Stage 6 is built for both deformer kinds**: each contributes a
//! displacement to everything beneath it, taken from a point's rest
//! coordinates, and the contributions sum outermost-last. **Nothing
//! degenerate and nothing non-finite reaches geometry** — a deformer whose own
//! transform is not invertible is inert, a composed length scale is clamped
//! after composition, and every other fallback the documents state fires and
//! is finite by construction ([`deforming`], [`tree`]). Where a type is shaped
//! the way it is because a criterion demands it, the doc comment says which
//! criterion.
//!
//! # The pass
//!
//! `docs/evaluation.md` fixes the stages and their order. One pass per frame,
//! each stage reading only what the stages above it produced, and the one
//! backward read is backward in *time*: a physics node reads its own
//! **anchor** — as the previous frame left it. `docs/evaluation.md`, *Physics
//! reads backwards, once*, owns what the anchor is: the ancestors' accumulated
//! transform as stage 5 produced it, composed with the node's own composed
//! transform including a deformer's displacement of its origin, and excluding
//! its own simulation's.
//!
//! | | Stage | Produces |
//! |---|---|---|
//! | 1 | Input | A value for every channel a source is sending |
//! | 2 | Driving | One value per parameter: base driver, tracks added, then one clamp |
//! | 3 | Binding evaluation | Each binding's interpolated contribution |
//! | 4 | Composition | Each node's own composed transform, and one accumulated deformation per node |
//! | 5 | Tree transform | Each node's final transform, an affine matrix composed from its ancestors' |
//! | 6 | Deformer evaluation | Each deformer's displacement, applied beneath it — see [`crate::deforming`] |
//! | 7 | Render | The frame — [`render`], a **declared surface** whose every body is `unimplemented!()` |
//!
//! [`Runtime::advance`] runs stages 1 to 6 and yields a [`Pose`].
//!
//! Physics sits either side of that list rather than in it: it reads its own
//! anchor as the previous frame left it, before stage 1, because a physics
//! output is a **base driver**; its displacement joins the sum at the end of
//! stage 4; and the anchor the next frame reads is written in two pieces, one
//! either side of stage 6. See [`crate::physics`].
//!
//! # The precision the pass evaluates in
//!
//! **`f32`.** Every evaluated quantity on this surface is `f32`, while the
//! stored form in [`rigel_format`] is `f64`. This is not a new decision: the
//! validator already refuses a value that is finite as a 64-bit literal and
//! infinite once narrowed (`VAL-18`, `rigged:nonfinite-after-narrowing`), and
//! *the precision the runtime evaluates in* is the phrase
//! `docs/requirements/puppet.md` states that rule in. `CLAMP-3` depends on it
//! too: the sum that overflows to infinity in `rigged:float-range` is finite in
//! `f64`.
//!
//! The figure is stated in `docs/evaluation.md`, under *The order* — every
//! stage evaluates in 32-bit floating point.

pub mod clamp;
pub mod composing;
pub mod counted;
pub mod counters;
mod deforming;
mod driving;
pub mod handle;
mod influence;
pub mod input;
mod physics;
pub mod pose;
pub mod render;
mod resolve;
pub mod runtime;
mod tree;

pub use clamp::{ClampPrediction, ClampReport, ClampState, predicted_clamps};
pub use composing::{compose_opacity, opacity_factor};
pub use counted::{Cadence, Condition, Counted, Group, Reading, Readings};
pub use counters::Counters;
pub use handle::TextureHandle;
pub use handle::{AnimationHandle, ChannelHandle, NodeHandle, ParameterHandle};
pub use input::{InputRefused, SceneEvent, Timestep};
pub use pose::{AccumulatedTransform, Pose, PosedTransform, PosedTree};
pub use render::{Framing, PreparedPuppet, RenderStage};
pub use runtime::{Embedding, Runtime};
