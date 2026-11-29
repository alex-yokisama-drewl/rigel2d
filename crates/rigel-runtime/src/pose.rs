//! The posed tree: what one pass produced, and the only thing stage 7 reads.
//!
//! Every quantity here is `f32` — the precision the pass evaluates in, which
//! the crate documentation explains and `VAL-18` already enforces on the stored
//! form.
//!
//! **A pose is evaluated, never stored.** Nothing here is written back into the
//! puppet: `PHYS-2` and `CLAMP-4` both assert that, from opposite ends — a
//! simulated displacement that reached the authored transform would make a
//! moment of a simulation permanent the first time the puppet was saved, and a
//! clamp that reached the file would make a puppet churn with the last
//! performance it was in.

use crate::handle::{NodeHandle, ParameterHandle};

/// One node's transform, in the componentwise form the pass composes in.
///
/// **Not a matrix.** `docs/evaluation.md` composes transforms by summing
/// translation, rotation angle and scale **each on its own**, and builds the
/// matrix once, afterwards, from the accumulated components. Matrix
/// multiplication is order-dependent, so two bindings rotating one node would
/// give a different result depending on which applied first, and the rigger's
/// adjust-look-adjust loop would sit on top of something they cannot predict.
/// `docs/decisions.md` carries why, and names it as the one most likely to be
/// "fixed" by somebody who knows graphics.
///
/// This type exists so that what the pass produces is the summed components
/// rather than a matrix somebody has to decompose to check.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PosedTransform {
    pub translation: [f32; 2],
    /// Radians, summed as an angle.
    pub rotation: f32,
    pub scale: [f32; 2],
}

/// What one evaluation pass produced.
///
/// Borrowed from the [`crate::Runtime`] that produced it and valid until the
/// next [`crate::Runtime::advance`]. Handles are that runtime's.
pub struct Pose {
    /// Private, so that the only route to a `Pose` is
    /// [`crate::Runtime::advance`] or [`crate::Runtime::pose`] — a pose
    /// assembled by a caller would be a frame nothing evaluated.
    ///
    /// `allow(dead_code)` because every body in this crate is
    /// `unimplemented!()` and so nothing reads it yet. The attribute goes with
    /// the first body that does.
    #[allow(dead_code)]
    pub(crate) frame: u64,
}

impl Pose {
    /// How many frames have been advanced since the puppet was installed.
    ///
    /// Counted in **frames** rather than in seconds, because that is the unit
    /// the physics claim is made in: a physics node responds exactly one frame
    /// after its input, at any output rate (`PHYS-3`,
    /// `docs/concerns/performance.md`). The first [`crate::Runtime::advance`]
    /// after an install produces frame 1; frame 0 is the installed rest state,
    /// which is what every physics node reads when there is no previous frame.
    pub fn frame(&self) -> u64 {
        unimplemented!()
    }

    /// A parameter's value after stage 2 — base driver, every playing track
    /// added, then **one** clamp.
    ///
    /// One coordinate per axis, so one or two (`docs/format.md`, the arity
    /// rule). A non-finite sum rests the parameter at its neutral keypoint
    /// exactly, never at a range edge (`CLAMP-3`).
    pub fn parameter(&self, _parameter: ParameterHandle) -> &[f32] {
        unimplemented!()
    }

    /// A node's **own** composed transform: stage 4's sum of the bindings on
    /// it, in ascending binding identifier, with a physics node's own
    /// simulated displacement joining after them.
    ///
    /// Separate from [`Pose::transform`] because `PHYS-2` asks what the physics
    /// node's own transform became — *differs from its authored transform by
    /// the bob's offset* — which the accumulated form cannot answer without
    /// the caller undoing its ancestors.
    pub fn composed_transform(&self, _node: NodeHandle) -> PosedTransform {
        unimplemented!()
    }

    /// A node's final transform, stage 5: its own composed transform
    /// accumulated with every ancestor's, root down.
    pub fn transform(&self, _node: NodeHandle) -> PosedTransform {
        unimplemented!()
    }

    /// A node's accumulated per-vertex deformation, stage 4: every deformation
    /// binding on it summed in ascending binding identifier.
    ///
    /// Offsets from the [rest pose](../../../docs/vocabulary.md), one per
    /// vertex of that node's own mesh, in the mesh's own space. Empty for a
    /// node with no mesh.
    ///
    /// **This is what `DET-4` asserts against its hand-derived expectation.**
    /// The sum is exposed rather than only the geometry it feeds, because the
    /// criterion is about the composition order and a vertex position would
    /// carry the node's transform as well — which is not what was derived by
    /// hand.
    pub fn deformation(&self, _node: NodeHandle) -> &[[f32; 2]] {
        unimplemented!()
    }

    /// A node's evaluated geometry: its rest vertices with stage 4's
    /// deformation, stage 5's transform and stage 6's group deformation
    /// applied, in puppet space.
    ///
    /// What `DET-1` digests, and what
    /// [I2](../../../docs/invariants.md) means by a non-finite state never
    /// reaching geometry (`CLAMP-3`, `UNF-1`, the physics bounds).
    pub fn vertices(&self, _node: NodeHandle) -> &[[f32; 2]] {
        unimplemented!()
    }
}
