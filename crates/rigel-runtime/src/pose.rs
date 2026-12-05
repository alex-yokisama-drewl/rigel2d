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

use rigel_format::{BlendMode, Transform};

use crate::handle::{NodeHandle, ParameterHandle};
use crate::resolve::Resolved;

/// One node's **own** transform, in the componentwise form stage 4 composes
/// in.
///
/// **Not a matrix, and it must not become one.** `docs/evaluation.md` section
/// 4 composes the bindings on one node componentwise — translation, rotation
/// angle and scale **each accumulated on its own**, translation and rotation
/// summing and **scale multiplying**. Matrix multiplication is
/// order-dependent, so two bindings rotating one node would give a different
/// result depending on which applied first, and the rigger's
/// adjust-look-adjust loop would sit on top of something they cannot predict.
/// `docs/decisions.md` carries why, and names it as the one most likely to be
/// "fixed" by somebody who knows graphics.
///
/// **Where the matrix is built is stage 5**, one node at a time, out of these
/// accumulated components: see [`AccumulatedTransform`], which is what that
/// stage composes down the tree and what [`Pose::transform`] returns. The two
/// stages take opposite answers to what looks like one question, and
/// `docs/evaluation.md` gives the reason for each — the bindings on one node
/// have no order a rigger can see, and a parent and a child do.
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

/// One joint's **composed** drive: stage 4's sum of the `joint` bindings on
/// it.
///
/// **A joint is not a node** (`docs/vocabulary.md`), so this is a buffer of
/// its own rather than an entry in the per-node one. The two quantities
/// compose the way `docs/evaluation.md` section 4 composes everything else:
/// **angles sum and length scales multiply**, so the contribution that
/// changes nothing is `0` for the angle and `1` for the scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PosedJoint {
    /// The bend at this joint, in radians, **relative to the previous link**
    /// — so a straight chain is all zeros whichever way it points
    /// (`CHN-10`).
    pub(crate) angle: f32,
    /// A scale on the rest length of the link **leaving** this joint. The
    /// last joint of a chain has no link leaving it, so its own is composed
    /// and scales nothing.
    pub(crate) length: f32,
}

/// One node's **accumulated** transform: stage 5's output, an affine matrix.
///
/// `docs/evaluation.md` section 5–6 accumulates transforms from the root down
/// **by composing matrices**, and this is the form that holds the result. A
/// [`PosedTransform`] cannot: the product of an unevenly scaled ancestor with
/// a rotated descendant is a **shear**, and a translate-rotate-scale triple
/// has no slot for one. The triple agreed with the product wherever an
/// ancestor's scale is uniform or its descendants are unrotated, and
/// approximated it otherwise — which is exactly the case matrix composition
/// was chosen for.
///
/// # The layout, and what reads it
///
/// The linear part is held **by column**, as two images of the basis vectors,
/// and the translation is the third column kept beside it. A point is placed
/// by `linear[0] * x + linear[1] * y + translation`, which is one multiply-add
/// per component and no decomposition — nothing in the frame loop ever needs
/// an angle or a scale back out of this, and under a shear there is none to
/// give.
///
/// The translation column is a node's **origin in puppet space**, so
/// `.translation` still answers directly what physics asks of its
/// [anchor](../../../docs/vocabulary.md) and what a vertex falls back to.
///
/// Every component is a plain `f32` and the whole value is `Copy`, so
/// `DET-1`'s digest hashes it the same way it hashed the triple: component by
/// component, over the bits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccumulatedTransform {
    /// The linear part, **by column**: `linear[0]` is where the x basis vector
    /// lands and `linear[1]` where the y one does.
    ///
    /// A shear is representable here and is the whole reason this is two
    /// columns rather than an angle and a scale.
    pub linear: [[f32; 2]; 2],
    /// The translation column: the node's origin, in puppet space.
    pub translation: [f32; 2],
}

impl AccumulatedTransform {
    /// A node's own composed transform, as the matrix stage 5 composes.
    ///
    /// Scale, then rotate, then translate — the order a translate-rotate-scale
    /// transform is read in, and what makes this matrix the one the authored
    /// and composed forms have always meant.
    ///
    /// **Finite whenever its argument is:** each column component is a scale
    /// multiplied by a sine or a cosine, so its magnitude never exceeds that
    /// scale's. That is what lets stage 5's first fallback — resting a node at
    /// its authored transform — be finite by construction.
    pub(crate) fn of(composed: &PosedTransform) -> AccumulatedTransform {
        let (sin, cos) = composed.rotation.sin_cos();
        AccumulatedTransform {
            linear: [
                [composed.scale[0] * cos, composed.scale[0] * sin],
                [composed.scale[1] * -sin, composed.scale[1] * cos],
            ],
            translation: composed.translation,
        }
    }

    /// This matrix applied to a point, without the translation: the linear
    /// part alone.
    pub(crate) fn linear_at(&self, point: [f32; 2]) -> [f32; 2] {
        [
            self.linear[0][0] * point[0] + self.linear[1][0] * point[1],
            self.linear[0][1] * point[0] + self.linear[1][1] * point[1],
        ]
    }

    /// This matrix's linear part, as a determinant: the factor it multiplies
    /// an area by, and the one number that says whether it can be undone.
    ///
    /// Signed, because a mirrored node's is negative and a mirror is an
    /// ordinary thing for a rig to carry.
    pub(crate) fn determinant(&self) -> f32 {
        self.linear[0][0] * self.linear[1][1] - self.linear[1][0] * self.linear[0][1]
    }
    /// Whether the linear part is invertible **at the precision the pass
    /// evaluates in**.
    ///
    /// A determinant that is not a **normal** number is the test, which is the
    /// shape every other divisor guard in this crate already takes
    /// (`docs/concerns/security.md`, *Every divisor reachable from a stored
    /// value is guarded by a floor at the evaluation precision, never by sign
    /// or by equality*): zero, subnormal, infinite and `NaN` all fail it, so a
    /// scale of `1e-300` cannot evade a rule written against zero.
    ///
    /// What reads it is [`crate::deforming`]: *a cage or chain node whose own
    /// transform is not invertible is **inert***
    /// (`docs/requirements/deformation.md`, `DEG-2`).
    pub(crate) fn invertible(&self) -> bool {
        self.determinant().is_normal()
    }

    /// Whether every component of the matrix is a finite number.
    pub(crate) fn finite(&self) -> bool {
        self.linear[0][0].is_finite()
            && self.linear[0][1].is_finite()
            && self.linear[1][0].is_finite()
            && self.linear[1][1].is_finite()
            && self.translation[0].is_finite()
            && self.translation[1].is_finite()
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
    /// Stage 5's output: each node's transform accumulated from its
    /// ancestors, as an affine matrix.
    ///
    /// Written whole every frame, in the tree's preorder.
    ///
    /// **Physics does not read this buffer.** What a physics node reads a
    /// frame late is its own *anchor* — its origin after its ancestors'
    /// transforms, with its own displacement left out — which is a separate,
    /// per-physics-node store in [`crate::physics`]. The two differ exactly on
    /// a physics node, and reading this one there is the self-reference that
    /// module documents.
    accumulated: Vec<AccumulatedTransform>,
    /// Stage 4's other output: per-vertex offsets from the rest pose, one run
    /// per node.
    deformation: Vec<[f32; 2]>,
    /// Each node's evaluated geometry, one run per node, the same spans as the
    /// deformation.
    ///
    /// Written whole every frame, from the rest vertices, stage 4's
    /// deformation and stage 5's transform; stage 6 then adds each enclosing
    /// deformer's displacement into it, outermost-last. See
    /// [`Pose::vertices`].
    vertices: Vec<[f32; 2]>,
    /// Where each node's run of vertices starts, with the total at the end.
    node_spans: Vec<usize>,
    /// Stage 6's other output: what each enclosing deformer added to each
    /// node's **own origin** this frame, summed.
    ///
    /// The same quantity [`Pose::displace_origin`] put into the accumulated
    /// transform's translation, kept beside it because one consumer needs it
    /// on its own: a physics node's [anchor](../../../docs/vocabulary.md) is
    /// rebuilt from its ancestors and its own *undisplaced* composed
    /// transform, so the accumulated translation is the one place this
    /// contribution is already mixed with the node's own simulation
    /// ([`crate::physics::anchor_origins`]).
    ///
    /// **What was applied, not what was offered**: a displacement that
    /// overflowed contributed nothing there and contributes nothing here.
    origin_displacement: Vec<[f32; 2]>,
    /// Stage 4's third output: each joint's composed drive, flat, one run
    /// per chain in the layout [`crate::resolve::ResolvedChain::at`] fixes.
    ///
    /// Reset to the contribution that changes nothing at the start of every
    /// frame, for the reason the deformation buffer is: a frame's reset is a
    /// fill and no frame allocates.
    joints: Vec<PosedJoint>,
    /// Stage 4's fourth output: each node's composed opacity.
    ///
    /// Reset to the node's **stored** opacity rather than to `1`, because the
    /// stored value is one of the factors of the product rather than a
    /// starting point the bindings replace (`docs/evaluation.md` stage 4,
    /// *Opacity multiplies*). A kind that carries no opacity rests at `1`,
    /// which is what *a node that carries none is fully opaque* means
    /// (`docs/vocabulary.md`).
    opacity: Vec<f32>,
    /// Each node's blend mode, which **nothing evaluates**: no binding kind
    /// drives one and no stage writes this buffer.
    ///
    /// It is here because stage 7 reads the pose and the mode is what selects
    /// its render state (`DRAW-13`). It is never reset, for the same reason —
    /// a frame cannot have changed it.
    ///
    /// **This buffer never holds [`BlendMode::Unfamiliar`].** A token this
    /// build has never heard of resolves to [`BlendMode::Normal`] at install:
    /// the node is drawn as though the field were absent, which is what inert
    /// means for this field, and the token itself is kept in the puppet and
    /// written back verbatim by `rigel-format` (`DRAW-14`, `UNF-2`).
    blend_modes: Vec<BlendMode>,
}

impl Pose {
    /// The pose an install produces: every buffer sized, holding the rest
    /// state.
    ///
    /// Frame 0, which is what every physics node reads when there is no
    /// previous frame (`docs/evaluation.md`, *Physics reads backwards, once*).
    ///
    /// The accumulated transforms and the geometry are the one part of it an
    /// install **evaluates** rather than copies: [`crate::Runtime::install_for`]
    /// runs stage 5 over this once, so a caller that renders before the first
    /// [`crate::Runtime::advance`] draws the puppet at rest rather than every
    /// vertex at the origin.
    pub(crate) fn at_rest(resolved: &Resolved) -> Pose {
        let parameter_spans = resolved.parameter_spans.clone();
        let node_spans = resolved.node_spans.clone();
        let vertices = *node_spans.last().expect("spans end with the total");
        let mut pose = Pose {
            frame: 0,
            parameters: vec![0.0; *parameter_spans.last().expect("a total")],
            parameter_spans,
            composed: vec![REST; resolved.nodes.len()],
            accumulated: vec![REST_ACCUMULATED; resolved.nodes.len()],
            deformation: vec![[0.0, 0.0]; vertices],
            vertices: vec![[0.0, 0.0]; vertices],
            origin_displacement: vec![[0.0, 0.0]; resolved.nodes.len()],
            node_spans,
            joints: vec![UNDRIVEN; resolved.joints],
            opacity: vec![OPAQUE; resolved.nodes.len()],
            // Cloned once, at install. Nothing evaluates a blend mode, so the
            // alternative — reaching back into the resolved puppet from the
            // accessor — would buy nothing and would make a pose depend on
            // something it does not hold.
            blend_modes: resolved.blend_modes.clone(),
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

    /// The rest state, in every buffer the stages write.
    fn reset(&mut self, resolved: &Resolved) {
        self.parameters.copy_from_slice(&resolved.rest_parameters);
        self.composed.copy_from_slice(&resolved.rest_transforms);
        // Stage 5 writes every node's accumulated transform from its own
        // composed one, so this copy is read only where that stage reaches a
        // node before its parent — which needs a cycle, and a cycle is a file
        // `reference-resolves` refuses and install cannot. The copy is what
        // makes that case the authored transform rather than whatever two
        // frames ago left behind.
        //
        // The matrices are built at install rather than here: a frame's reset
        // is a copy, and turning five components into six would put a sine and
        // a cosine per node inside the frame loop for a value every node then
        // overwrites.
        self.accumulated.copy_from_slice(&resolved.rest_accumulated);
        self.deformation.fill([0.0, 0.0]);
        self.origin_displacement.fill([0.0, 0.0]);
        self.joints.fill(UNDRIVEN);
        // **The stored opacity, not `1`**: it is a factor of the product and
        // not a starting point the bindings replace. A copy out of the
        // install-time values, like every other line of this reset.
        self.opacity.copy_from_slice(&resolved.rest_opacity);
        // The geometry buffer is not reset: stage 5's geometry writes every
        // node's whole run every frame, so a reset would be a copy nothing
        // reads.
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
    /// **This value is not guarded, and [`Pose::transform`] is.** Stage 5
    /// substitutes the node's rest transform for a non-finite composition,
    /// and the geometry stage drops a non-finite offset — both at the point
    /// where the fallback is knowable, which is why neither guard can move
    /// to this accessor: the rest transform lives in the resolved puppet and
    /// not in the pose.
    ///
    /// So a consumer that feeds the render surface reads [`Pose::transform`]
    /// and [`Pose::vertices`], never this. Reading this one and placing
    /// geometry with it would walk around
    /// [I2](../../../docs/invariants.md), which binds **every** failure path.
    /// `docs/concerns/security.md` carries the entry that checks it once
    /// there is a consumer to check.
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

    /// One joint's composed drive, for the stage that sums into it.
    ///
    /// Stage 4 composes **in place**, onto the drive that changes nothing
    /// the frame's reset put here, for the reason
    /// [`Pose::parameter_mut`] gives.
    pub(crate) fn joint_mut(&mut self, at: usize) -> Option<&mut PosedJoint> {
        self.joints.get_mut(at)
    }

    /// Every joint's composed drive, for the clamp stage 4 takes after
    /// composing them.
    ///
    /// **Scales multiply**, so many bindings on one joint can reach zero or
    /// overflow, and the clamp at stage 2 guards a *parameter* rather than
    /// this (`docs/requirements/deformation.md`, *A parameter drives one
    /// joint's angle, and optionally its length*). The bounds and the clamp
    /// itself are [`crate::composing`]'s, which is the stage that composed
    /// the values.
    pub(crate) fn joints_mut(&mut self) -> &mut [PosedJoint] {
        &mut self.joints
    }

    /// One joint's composed drive, for the walk that poses the chain.
    ///
    /// The drive that changes nothing for a joint no buffer covers, which
    /// needs a puppet whose chains were laid out against a different tree
    /// and is unreachable from an install.
    pub(crate) fn joint(&self, at: usize) -> PosedJoint {
        self.joints.get(at).copied().unwrap_or(UNDRIVEN)
    }

    /// A node's final transform, stage 5: its own composed transform
    /// accumulated with every ancestor's, root down, as an affine matrix.
    ///
    /// **Accumulated by composing matrices** (`docs/evaluation.md`, section
    /// 5–6), which is the opposite answer to stage 4's and for a stated
    /// reason: a parent and a child have an order the tree states, so a
    /// child's local translation is rotated and scaled by its parent before it
    /// means anything. [`AccumulatedTransform`] says why the result cannot be
    /// a translate-rotate-scale triple.
    ///
    /// **Stage 6 is in its translation column.** A node beneath a deformer
    /// has its own origin displaced by the map at that origin's rest
    /// position, summed over the deformers enclosing it
    /// ([`Pose::displace_origin`], `DEF-7`) — so this is the node's origin
    /// *after* the deformers above it, which is what a physics node's anchor
    /// and a nested rotation's pivot both need. The linear part is stage 5's
    /// and carries no deformer contribution: a deformer displaces points, and
    /// what it would do to a direction is a derivative this model does not
    /// take.
    ///
    /// It follows that **this matrix does not reproduce
    /// [`Pose::vertices`]**, and a consumer placing geometry reads that
    /// buffer rather than applying this to a rest vertex. Each is the posed
    /// position of its own point: a vertex takes the map at the vertex's rest
    /// position and the origin takes it at the origin's, and the two agree
    /// only where the map is constant between them.
    ///
    /// A caller that wants a node's **own** transform — what a binding and a
    /// physics displacement left on it, without its ancestors — wants
    /// [`Pose::composed_transform`], which is still the triple. Nothing
    /// decomposes this one.
    ///
    /// Always finite, on every path — a non-finite state never reaches
    /// geometry ([I2](../../../docs/invariants.md)), and this is what the
    /// geometry is built from.
    pub fn transform(&self, node: NodeHandle) -> AccumulatedTransform {
        self.accumulated[node.0]
    }

    /// The accumulated transforms, for the stage that writes them and for the
    /// install that seeds the previous-frame store from the rest pose.
    pub(crate) fn accumulated(&self) -> &[AccumulatedTransform] {
        &self.accumulated
    }

    /// One node's accumulated transform, for stage 5 to write.
    pub(crate) fn set_transform(&mut self, node: NodeHandle, transform: AccumulatedTransform) {
        self.accumulated[node.0] = transform;
    }

    /// One node's **own origin**, displaced by an enclosing deformer: stage
    /// 6's other output.
    ///
    /// *Everything beneath a deformer passes through its map: mesh vertices,
    /// and each descendant node's own origin*
    /// (`docs/requirements/deformation.md`), so a node's origin takes a
    /// contribution exactly as a vertex does — at **its own** rest position,
    /// summed over the deformers enclosing it, outermost-last.
    ///
    /// **The translation column alone, and no cascade.** The linear part is
    /// untouched, which is what makes the node's rotation happen about the
    /// displaced origin (`DEF-7`); and a child's accumulated transform was
    /// composed at stage 5 from its parent's **undisplaced** one, so a child
    /// takes the map once, at its own origin, rather than once for itself and
    /// again for every ancestor. Displacing before the accumulation would be
    /// the second reading, and it is a point carried through a deformer
    /// several times — which is what *taken from rest coordinates* refuses.
    ///
    /// A displacement that overflows contributes nothing, for the reason the
    /// geometry it parallels drops one: a non-finite origin is a node whose
    /// whole subtree would reach the render surface as `NaN`
    /// ([I2](../../../docs/invariants.md)).
    ///
    /// **That deformer's contribution alone is dropped**, and the origin
    /// keeps the pose as the pass has it — including whatever a deformer
    /// *inside* this one already moved it by. The three readings this row
    /// could take agree under one deformer and part under two, so the one
    /// taken is said here and in `docs/evaluation.md` rather than inferred:
    /// rewinding to the origin stage 5 left would discard an inner
    /// deformer's finite, correct contribution because an outer one
    /// overflowed, which is the opposite of the rule every other row takes —
    /// *it contributes nothing, and does not take its neighbours with it* —
    /// and it is the reading the overflowing-vertex row was settled against
    /// for the same reason. It would also cost a subtraction to recover,
    /// since nothing keeps the undisplaced translation.
    pub(crate) fn displace_origin(&mut self, node: NodeHandle, by: [f32; 2]) {
        let at = &mut self.accumulated[node.0];
        let placed = [at.translation[0] + by[0], at.translation[1] + by[1]];
        if placed[0].is_finite() && placed[1].is_finite() {
            at.translation = placed;
            // Kept on its own as well, for the one consumer that needs this
            // node's share of its own origin without its ancestors' and
            // without its own simulation: see
            // [`Pose::origin_displacement`].
            let held = &mut self.origin_displacement[node.0];
            *held = [held[0] + by[0], held[1] + by[1]];
        }
    }

    /// What the deformers above this node added to its **own origin** this
    /// frame.
    ///
    /// Zero for a node no deformer encloses, and zero for every node at rest
    /// — a deformer nobody deformed contributes exactly zero (`DEF-6`), so
    /// this is exactly zero rather than nearly it.
    ///
    /// Read by [`crate::physics::anchor_origins`], which is the one place a
    /// node's origin displacement is wanted apart from the accumulated
    /// transform that already carries it: an anchor is built from the node's
    /// *undisplaced* composed transform, so it cannot take the translation
    /// column, which carries the node's own simulated displacement too.
    pub(crate) fn origin_displacement(&self, node: NodeHandle) -> [f32; 2] {
        self.origin_displacement[node.0]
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
    /// **Not guarded**, for the reason [`Pose::composed_transform`] gives: a
    /// non-finite offset is dropped where it is applied, by the geometry
    /// stage, so what is stored here is what stage 4 summed. A consumer
    /// placing geometry reads [`Pose::vertices`].
    pub fn deformation(&self, node: NodeHandle) -> &[[f32; 2]] {
        &self.deformation[self.node_spans[node.0]..self.node_spans[node.0 + 1]]
    }

    /// A node's evaluated geometry: its rest vertices with stage 4's
    /// deformation and stage 5's transform applied, in puppet space.
    ///
    /// What `DET-1` digests, and what
    /// [I2](../../../docs/invariants.md) means by a non-finite state never
    /// reaching geometry (`CLAMP-3`, `UNF-1`, the physics bounds). Every
    /// coordinate here is finite for every file, on every path.
    ///
    /// **Stage 6 is in it**: each deformer enclosing a point contributes a
    /// displacement taken from that point's rest coordinates, and the
    /// contributions sum outermost-last ([`crate::deforming`]).
    ///
    /// Empty for a node with no mesh.
    pub fn vertices(&self, node: NodeHandle) -> &[[f32; 2]] {
        &self.vertices[self.node_spans[node.0]..self.node_spans[node.0 + 1]]
    }

    /// One node's deformation and its geometry at once, for the stage that
    /// reads the first to write the second.
    ///
    /// Returned as a pair because they are two buffers and a borrow of each
    /// is what the geometry loop needs; reaching them through
    /// [`Pose::deformation`] and a mutable slice separately is what the
    /// borrow checker refuses.
    pub(crate) fn geometry_mut(&mut self, node: NodeHandle) -> (&[[f32; 2]], &mut [[f32; 2]]) {
        let span = self.node_spans[node.0]..self.node_spans[node.0 + 1];
        (&self.deformation[span.clone()], &mut self.vertices[span])
    }

    /// One node's geometry, for the stage that displaces it.
    ///
    /// Stage 6 adds each enclosing deformer's contribution into what the
    /// geometry stage left here, which is why it is a mutable slice rather
    /// than a second buffer: a second buffer would be a copy per frame of
    /// what nothing else reads.
    pub(crate) fn vertices_mut(&mut self, node: NodeHandle) -> &mut [[f32; 2]] {
        &mut self.vertices[self.node_spans[node.0]..self.node_spans[node.0 + 1]]
    }

    /// A node's composed opacity: its **stored** value multiplied by every
    /// `opacity` binding's contribution, each factor clamped to `[0, 1]` as it
    /// entered the product.
    ///
    /// Always inside `[0, 1]`, for every file and on every path — the clamp is
    /// on the factors, so the product cannot leave the range and nothing
    /// clamps it afterwards (`docs/evaluation.md` stage 4, `OPA-8`).
    ///
    /// `1` for a kind that carries no opacity — a cage, a chain deformer, a
    /// physics node — which is *a node that carries none is fully opaque*
    /// rather than a missing answer. A file that put an opacity on one of
    /// those is refused at load (`OPA-4`), so nothing is being ignored here.
    ///
    /// **Guarded, unlike [`Pose::composed_transform`]**: the fallback for a
    /// non-finite factor is knowable where the factor is — it is `1` — so it
    /// is applied there and what is stored here is already safe for stage 7
    /// to draw with.
    pub fn opacity(&self, node: NodeHandle) -> f32 {
        self.opacity[node.0]
    }

    /// One contribution multiplied into a node's opacity, for the stage that
    /// composes them.
    ///
    /// The factor goes through [`crate::opacity_factor`], which is the one
    /// place the clamp and the non-finite fallback are written. Stage 4
    /// composes **in place**, onto the stored opacity the frame's reset put
    /// here, for the reason [`Pose::parameter_mut`] gives.
    pub(crate) fn multiply_opacity(&mut self, node: NodeHandle, factor: f32) {
        self.opacity[node.0] *= crate::opacity_factor(factor);
    }

    /// A node's blend mode: the arithmetic by which it combines with what is
    /// already drawn beneath it.
    ///
    /// **Stored rather than evaluated.** No binding kind drives one, so this
    /// is what the file carries, and it is on the pose because stage 7 reads
    /// the pose. `normal` for a kind that carries none, and `normal` for a
    /// token this build has never heard of — which is the field being inert
    /// rather than a guess, and is exactly what `DRAW-14` compares against a
    /// sibling carrying no `blend_mode` at all.
    pub fn blend_mode(&self, node: NodeHandle) -> &BlendMode {
        &self.blend_modes[node.0]
    }

    /// A **cage's** own grid offsets and one node's geometry at once, for
    /// stage 6.
    ///
    /// The two are different nodes and different buffers — a cage's own grid
    /// points move by the deformation bindings on it, and what it displaces
    /// is the geometry of everything beneath — so one borrow of each is what
    /// the loop needs and reaching them through two accessors is what the
    /// borrow checker refuses. [`Pose::geometry_mut`] is the same shape for
    /// one node.
    pub(crate) fn grid_and_geometry(
        &mut self,
        cage: NodeHandle,
        node: NodeHandle,
    ) -> (&[[f32; 2]], &mut [[f32; 2]]) {
        let grid = self.node_spans[cage.0]..self.node_spans[cage.0 + 1];
        let span = self.node_spans[node.0]..self.node_spans[node.0 + 1];
        (&self.deformation[grid], &mut self.vertices[span])
    }

    /// This pose, narrowed to what a consumer placing geometry may read.
    ///
    /// The one route to a [`PosedTree`], and the reason the render stage
    /// cannot reach [`Pose::composed_transform`] or [`Pose::deformation`] at
    /// all rather than merely declining to: see [`PosedTree`] for which
    /// quantities are guarded and which are not
    /// (`docs/concerns/security.md`, [I2](../../../docs/invariants.md)).
    pub fn posed_tree(&self) -> PosedTree<'_> {
        PosedTree { pose: self }
    }
}

/// The part of a [`Pose`] a consumer that places geometry may read.
///
/// **A narrowing, and the narrowing is the point.** A node's composed transform
/// and its raw deformation offsets are **not** guarded — the substitutions
/// happen where the fallback is knowable, in the tree and geometry stages — so
/// only the accumulated transform and the evaluated vertices are safe to place
/// geometry with (`docs/concerns/security.md`, *No consumer outside the
/// evaluation pass reads a pose value from before its guard*). A consumer
/// reading an unguarded value and placing geometry with it would walk around
/// [I2](../../../docs/invariants.md), which binds **every** failure path.
///
/// Until this type existed that rule was carried by a doc comment on
/// [`Pose::composed_transform`] and nothing else. The render stage is the first
/// consumer that could break it, so the rule is structural here instead: the
/// stage is handed one of these and never a [`Pose`], and the unguarded
/// accessors are not reachable through it. `DRAW-8`'s script half reads as a
/// check that the stage names this type and not [`Pose`].
///
/// **Opacity and blend mode are on it too**, and both are safe: a non-finite
/// opacity factor has a knowable fallback and is guarded where it is composed
/// (`OPA-8`), and nothing evaluates a blend mode at all. Stage 7 needs both and
/// must not reach back into the puppet for them (`docs/evaluation.md`,
/// *7. Render*).
///
/// Borrowed from the pose it narrows, and so from the [`crate::Runtime`] that
/// produced it: valid until the next [`crate::Runtime::advance`].
#[derive(Clone, Copy)]
pub struct PosedTree<'pose> {
    // Read by every accessor below once they are implemented; today each is an
    // `unimplemented!()` and nothing touches it. The allow goes with the last
    // of them (task 4 of `docs/wip/s5-render-stage.md`).
    #[allow(dead_code)]
    pose: &'pose Pose,
}

impl<'pose> PosedTree<'pose> {
    /// Which frame this pose is, as [`Pose::frame`] reports it.
    pub fn frame(&self) -> u64 {
        unimplemented!()
    }

    /// A node's final transform, as [`Pose::transform`] gives it: stage 5's
    /// affine matrix, finite on every path.
    pub fn transform(&self, _node: NodeHandle) -> AccumulatedTransform {
        unimplemented!()
    }

    /// A node's evaluated geometry in puppet space, as [`Pose::vertices`] gives
    /// it. Empty for a node with no mesh.
    ///
    /// **Evaluated, not rest.** What a mask restricts by is this
    /// (`DRAW-6`), and the two agree at the neutral keypoint and nowhere else.
    pub fn vertices(&self, _node: NodeHandle) -> &'pose [[f32; 2]] {
        unimplemented!()
    }

    /// A node's composed opacity, as [`Pose::opacity`] gives it. Always inside
    /// `[0, 1]`, and `1` for a kind that carries none.
    pub fn opacity(&self, _node: NodeHandle) -> f32 {
        unimplemented!()
    }

    /// A node's blend mode, as [`Pose::blend_mode`] gives it. Never
    /// [`rigel_format::BlendMode::Unfamiliar`] — a token this build has never
    /// heard of resolved to `normal` at install (`DRAW-14`).
    pub fn blend_mode(&self, _node: NodeHandle) -> &'pose BlendMode {
        unimplemented!()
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

/// Fully opaque, which is what the opacity buffer is **sized** with.
///
/// Only a size: the frame's reset copies `Resolved::rest_opacity` over every
/// entry before any stage reads one. It is also the value a node carrying no
/// opacity rests at, which is why the two are the same number for two
/// different reasons.
const OPAQUE: f32 = 1.0;

/// A joint nothing drives: the contribution that changes nothing, which is
/// `0` for an angle that sums and `1` for a length scale that multiplies.
const UNDRIVEN: PosedJoint = PosedJoint {
    angle: 0.0,
    length: 1.0,
};

/// The identity, which is what the accumulated buffer is **sized** with.
///
/// Only a size: the frame's reset copies `Resolved::rest_accumulated` over
/// every entry before any stage reads one, so this value never reaches a pose.
/// It is written out rather than taken from [`AccumulatedTransform::of`]
/// because a `const` cannot call `sin_cos`.
const REST_ACCUMULATED: AccumulatedTransform = AccumulatedTransform {
    linear: [[1.0, 0.0], [0.0, 1.0]],
    translation: [0.0, 0.0],
};

/// The materialised geometry's side of `rigel_format`'s cage-grid aggregate.
///
/// `LimitKind::TotalCageGridPointCount` is a count, not a byte figure — but the
/// figure was set by what a point costs **resident**, and that cost lives here.
/// `rigel-format` depends on nothing in this crate and must not, so
/// `CAGE_GRID_POINT_RESIDENT_BYTES` lives there and the contract is asserted
/// from this side, as `DERIVED_INFLUENCE_ENTRY_BYTES`'s is in
/// [`crate::influence`].
///
/// A failure here is not a reason to change the assertion. It is a reason to
/// raise that constant and re-derive the limit beside it against
/// `docs/requirements/platform.md`'s 700 MB player budget, which is the memory
/// argument the limit was set by.
#[cfg(test)]
mod resident_bytes {
    use rigel_format::CAGE_GRID_POINT_RESIDENT_BYTES;

    /// The buffers a point is held in once installed, each named so that a
    /// fourth is a line added here rather than a figure quietly going stale.
    ///
    /// `Resolved::rest_vertices` is the one the install materialises a cage's
    /// grid into; `Pose::deformation` and `Pose::vertices` are the two the pose
    /// keeps beside it, laid out by the same `node_spans`.
    const BUFFERS_PER_POINT: usize = 3;

    #[test]
    fn a_point_costs_what_the_limit_was_set_against() {
        let held = BUFFERS_PER_POINT * std::mem::size_of::<[f32; 2]>();
        assert!(
            held as u64 <= CAGE_GRID_POINT_RESIDENT_BYTES,
            "a point is held in {held} bytes against a charge of \
             {CAGE_GRID_POINT_RESIDENT_BYTES}"
        );
    }
}
