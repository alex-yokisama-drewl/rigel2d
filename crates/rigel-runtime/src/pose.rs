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

use rigel_format::Transform;

use crate::handle::{NodeHandle, ParameterHandle};
use crate::resolve::Resolved;

/// One node's transform, in the componentwise form the pass composes in.
///
/// **Not a matrix.** `docs/evaluation.md` composes transforms componentwise —
/// translation, rotation angle and scale **each accumulated on its own**,
/// translation and rotation summing and **scale multiplying** — and builds the
/// matrix once, afterwards, from the accumulated components. Matrix
/// multiplication is order-dependent, so two bindings rotating one node would
/// give a different result depending on which applied first, and the rigger's
/// adjust-look-adjust loop would sit on top of something they cannot predict.
/// `docs/decisions.md` carries why, and names it as the one most likely to be
/// "fixed" by somebody who knows graphics.
///
/// This type exists so that what the pass produces is the accumulated
/// components rather than a matrix somebody has to decompose to check.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PosedTransform {
    pub translation: [f32; 2],
    /// Radians, accumulated as an angle rather than as a matrix.
    pub rotation: f32,
    pub scale: [f32; 2],
}

impl PosedTransform {
    /// A stored transform, narrowed to the precision the pass evaluates in.
    ///
    /// The one conversion from the stored `f64` form, and it happens where a
    /// node's authored transform becomes the thing stage 4 composes onto.
    pub(crate) fn of(stored: &Transform) -> PosedTransform {
        PosedTransform {
            translation: [stored.translation[0] as f32, stored.translation[1] as f32],
            rotation: stored.rotation as f32,
            scale: [stored.scale[0] as f32, stored.scale[1] as f32],
        }
    }
}

/// What one evaluation pass produced.
///
/// Borrowed from the [`crate::Runtime`] that produced it and valid until the
/// next [`crate::Runtime::advance`]. Handles are that runtime's.
///
/// # Every buffer here is sized once, at install
///
/// A pose is the storage the pass writes into, and it is allocated when the
/// puppet is installed rather than when a frame needs it. A frame **resets**
/// it — to the rest state the install derived — and the stages then write over
/// that, so no frame grows a collection and no frame allocates
/// (`docs/concerns/performance.md`, *The frame loop*). The per-node and
/// per-parameter runs are flat, with a span per entity, because a vector of
/// vectors is one allocation per node and the thing most likely to be grown
/// inside a frame by accident.
///
/// Private fields throughout, so the only route to a `Pose` is
/// [`crate::Runtime::advance`] or [`crate::Runtime::pose`] — a pose assembled
/// by a caller would be a frame nothing evaluated.
pub struct Pose {
    frame: u64,
    /// Stage 2's output: one run of coordinates per parameter, in handle
    /// order.
    parameters: Vec<f32>,
    /// Where each parameter's run starts, with the total at the end, so a span
    /// is a pair of neighbours.
    parameter_spans: Vec<usize>,
    /// Stage 4's output: each node's own composed transform.
    composed: Vec<PosedTransform>,
    /// Stage 5's output: each node's transform accumulated from its ancestors.
    ///
    /// Allocated here and swapped out whole at the start of a frame, which is
    /// what gives physics its previous-frame read **without copying** anything
    /// (`docs/concerns/performance.md`, *Physics timing*). **Stage 5 is task 6
    /// of `docs/wip/s4-evaluation-pass.md`** and nothing writes it yet, which
    /// is why [`Pose::transform`] is still unimplemented: the buffer is the
    /// structure, and the stage is what fills it.
    accumulated: Vec<PosedTransform>,
    /// Stage 4's other output: per-vertex offsets from the rest pose, one run
    /// per node.
    deformation: Vec<[f32; 2]>,
    /// Stage 6's output: each node's evaluated geometry, one run per node, the
    /// same spans as the deformation. **Stage 6 is task 6** and nothing writes
    /// it yet — see [`Pose::transform`]. Allocated now regardless, because a
    /// geometry buffer created by the stage that first needs it is created
    /// inside the frame loop.
    #[allow(dead_code)]
    vertices: Vec<[f32; 2]>,
    /// Where each node's run of vertices starts, with the total at the end.
    node_spans: Vec<usize>,
}

impl Pose {
    /// The pose an install produces: every buffer sized, holding the rest
    /// state.
    ///
    /// Frame 0, which is what every physics node reads when there is no
    /// previous frame (`docs/evaluation.md`, *Physics reads backwards, once*).
    pub(crate) fn at_rest(resolved: &Resolved) -> Pose {
        let parameter_spans = resolved.parameter_spans.clone();
        let node_spans = crate::resolve::spans(resolved.nodes.iter().map(|node| node.vertices));
        let vertices = *node_spans.last().expect("spans end with the total");
        let mut pose = Pose {
            frame: 0,
            parameters: vec![0.0; *parameter_spans.last().expect("a total")],
            parameter_spans,
            composed: vec![REST; resolved.nodes.len()],
            accumulated: vec![REST; resolved.nodes.len()],
            deformation: vec![[0.0, 0.0]; vertices],
            vertices: vec![[0.0, 0.0]; vertices],
            node_spans,
        };
        pose.reset(resolved);
        pose
    }

    /// Starts a frame: the rest state back in every buffer, and the frame
    /// counted.
    ///
    /// Each stage then writes its own contribution over this, which is why
    /// the reset is a copy out of the install-time rest values rather than a
    /// recomputation — nothing here reads the puppet, and nothing allocates.
    pub(crate) fn begin_frame(&mut self, resolved: &Resolved) {
        self.reset(resolved);
        self.frame += 1;
    }

    /// Exchanges this frame's accumulated transforms with the buffer holding
    /// the previous frame's.
    ///
    /// **Swapped rather than copied** (`docs/concerns/performance.md`,
    /// *Physics timing*), which is what makes a previous-frame read constant
    /// time per node and costs nothing per frame however deep the chain.
    pub(crate) fn swap_accumulated(&mut self, previous: &mut Vec<PosedTransform>) {
        std::mem::swap(&mut self.accumulated, previous);
    }

    /// The rest state, in every buffer the stages write.
    fn reset(&mut self, resolved: &Resolved) {
        self.parameters.copy_from_slice(&resolved.rest_parameters);
        self.composed.copy_from_slice(&resolved.rest_transforms);
        // Until stage 5 exists, a node's accumulated transform is its own.
        self.accumulated.copy_from_slice(&resolved.rest_transforms);
        self.deformation.fill([0.0, 0.0]);
    }

    /// How many frames have been advanced since the puppet was installed.
    ///
    /// Counted in **frames** rather than in seconds, because that is the unit
    /// the physics claim is made in: a physics node responds exactly one frame
    /// after its input, at any output rate (`PHYS-3`,
    /// `docs/concerns/performance.md`). The first [`crate::Runtime::advance`]
    /// after an install produces frame 1; frame 0 is the installed rest state,
    /// which is what every physics node reads when there is no previous frame.
    pub fn frame(&self) -> u64 {
        self.frame
    }

    /// A parameter's value after stage 2 — base driver, every playing track
    /// added, then **one** clamp.
    ///
    /// One coordinate per axis, so one or two (`docs/format.md`, the arity
    /// rule). A non-finite sum rests the parameter at its neutral keypoint
    /// exactly, never at a range edge (`CLAMP-3`).
    pub fn parameter(&self, parameter: ParameterHandle) -> &[f32] {
        &self.parameters[self.parameter_spans[parameter.0]..self.parameter_spans[parameter.0 + 1]]
    }

    /// The same run, for the stage that writes it.
    ///
    /// Stages 1 and 2 accumulate in place: the reset leaves each parameter at
    /// its neutral keypoint, stage 1 writes the base driver over it and
    /// stage 2 adds each playing track's contribution and then clamps. There
    /// is no second buffer, because a second buffer is a copy per frame of
    /// something nothing else reads.
    pub(crate) fn parameter_mut(&mut self, parameter: ParameterHandle) -> &mut [f32] {
        &mut self.parameters
            [self.parameter_spans[parameter.0]..self.parameter_spans[parameter.0 + 1]]
    }

    /// A node's **own** composed transform: stage 4's sum of the bindings on
    /// it, in ascending binding identifier, with a physics node's own
    /// simulated displacement joining after them.
    ///
    /// Separate from [`Pose::transform`] because `PHYS-2` asks what the physics
    /// node's own transform became — *differs from its authored transform by
    /// the bob's offset* — which the accumulated form cannot answer without
    /// the caller undoing its ancestors.
    pub fn composed_transform(&self, node: NodeHandle) -> PosedTransform {
        self.composed[node.0]
    }

    /// The same transform, for the stage that writes it.
    ///
    /// Stage 4 composes **in place**, onto the authored transform the frame's
    /// reset put here: translation and rotation sum onto it and scale
    /// multiplies into it (`docs/evaluation.md`, section 4). There is no
    /// second buffer, for the reason [`Pose::parameter_mut`] gives.
    pub(crate) fn composed_mut(&mut self, node: NodeHandle) -> &mut PosedTransform {
        &mut self.composed[node.0]
    }

    /// The same run of offsets, for the stage that writes it.
    ///
    /// Zero after the frame's reset, which is the [rest
    /// pose](../../../docs/vocabulary.md) offsets are offsets *from*.
    pub(crate) fn deformation_mut(&mut self, node: NodeHandle) -> &mut [[f32; 2]] {
        &mut self.deformation[self.node_spans[node.0]..self.node_spans[node.0 + 1]]
    }

    /// A node's final transform, stage 5: its own composed transform
    /// accumulated with every ancestor's, root down.
    ///
    /// **Unimplemented: stage 5 is task 6** of
    /// `docs/wip/s4-evaluation-pass.md`. The buffer behind this is allocated
    /// and swapped, because that is the posed tree's structure and the
    /// previous-frame store physics reads; what is missing is the stage that
    /// accumulates down the tree. Returning the node's own transform here
    /// instead would be a wrong answer rather than a missing one, and every
    /// criterion that reads a transform would go green over it.
    pub fn transform(&self, _node: NodeHandle) -> PosedTransform {
        unimplemented!("stage 5 is task 6 of docs/wip/s4-evaluation-pass.md")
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
    pub fn deformation(&self, node: NodeHandle) -> &[[f32; 2]] {
        &self.deformation[self.node_spans[node.0]..self.node_spans[node.0 + 1]]
    }

    /// A node's evaluated geometry: its rest vertices with stage 4's
    /// deformation, stage 5's transform and stage 6's group deformation
    /// applied, in puppet space.
    ///
    /// What `DET-1` digests, and what
    /// [I2](../../../docs/invariants.md) means by a non-finite state never
    /// reaching geometry (`CLAMP-3`, `UNF-1`, the physics bounds).
    ///
    /// **Unimplemented: stage 6 is task 6** — see [`Pose::transform`], for the
    /// same reason.
    pub fn vertices(&self, _node: NodeHandle) -> &[[f32; 2]] {
        unimplemented!("stage 6 is task 6 of docs/wip/s4-evaluation-pass.md")
    }
}

/// A node with nothing applied to it: the identity every buffer is sized with
/// before the install writes the authored transforms over it.
///
/// A contribution that changes nothing is `0` for translation and rotation and
/// `1` for scale, because **translation and rotation sum and scale multiplies**
/// (`docs/evaluation.md`, section 4).
const REST: PosedTransform = PosedTransform {
    translation: [0.0, 0.0],
    rotation: 0.0,
    scale: [1.0, 1.0],
};
