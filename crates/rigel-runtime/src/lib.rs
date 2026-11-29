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
//! **It is a contract**, and the tasks of `docs/wip/s4-evaluation-pass.md`
//! implement it one at a time rather than inventing one. What is behind it
//! today is the resolution, the posed tree's storage and **stages 1 to 5**:
//! every stored identifier resolved to a handle at install, the buffers one
//! frame writes into, the frame loop's own bookkeeping, one value per
//! parameter — the base driver, every playing track added, then one clamp —
//! each node's own composed transform and accumulated deformation, summed from
//! the bindings on it in ascending binding identifier, and that transform
//! accumulated down the tree into the geometry [`Pose::vertices`] returns.
//!
//! **Stage 6 is not built**, and neither is physics. A mesh group and a chain
//! deformer are both producers of per-vertex offsets and **nothing states how
//! either produces them** — a chain deformer carries joints with no per-vertex
//! weights and no influence rule — so the deformation model is a design
//! decision rather than an implementation one, and it is task 6b of
//! `docs/wip/s4-evaluation-pass.md`. It is deliberately **not stubbed as a
//! no-op**: a chain deformer at rest contributes zero offset, so a no-op would
//! make every fixture's geometry correct at rest and leave `CHAIN-3` as the
//! only thing betraying that the model does not exist. Where a type is shaped
//! the way it is because a criterion demands it, the doc comment says which
//! criterion.
//!
//! # The pass
//!
//! `docs/evaluation.md` fixes the stages and their order. One pass per frame,
//! each stage reading only what the stages above it produced, and the one
//! backward read is backward in *time*: a physics node reads the previous
//! frame's accumulated transform of its own node.
//!
//! | | Stage | Produces |
//! |---|---|---|
//! | 1 | Input | A value for every channel a source is sending |
//! | 2 | Driving | One value per parameter: base driver, tracks added, then one clamp |
//! | 3 | Binding evaluation | Each binding's interpolated contribution |
//! | 4 | Composition | One accumulated transform and one accumulated deformation per node |
//! | 5 | Tree transform | Each node's final transform, accumulated from its ancestors |
//! | 6 | Group deformation | Mesh groups and chain deformers applied beneath them |
//! | 7 | Render | The frame — **S5's, and nothing here produces it** |
//!
//! [`Runtime::advance`] runs stages 1 to 5 and yields a [`Pose`]. It will run
//! stage 6 when there is a deformation model for it to run.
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
//! **No document states the figure**, which is reported as a gap in
//! `docs/wip/s4-evaluation-pass.md`.

pub mod clamp;
mod composing;
pub mod counters;
mod driving;
pub mod handle;
pub mod input;
pub mod pose;
mod resolve;
pub mod runtime;
mod tree;

pub use clamp::{ClampPrediction, ClampReport, ClampState, predicted_clamps};
pub use counters::Counters;
pub use handle::{AnimationHandle, ChannelHandle, NodeHandle, ParameterHandle};
pub use input::{InputRefused, SceneEvent, Timestep};
pub use pose::{Pose, PosedTransform};
pub use runtime::{Embedding, Runtime};
