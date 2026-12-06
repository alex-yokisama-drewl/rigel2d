//! Stages 3 and 4: binding evaluation, and composition.
//!
//! `docs/evaluation.md` fixes both. **Stage 3** evaluates one binding against
//! its parameter's current value: the keypoints bracketing that value,
//! interpolated linearly — two on a one-dimensional axis, four bilinearly on a
//! two-dimensional one, with a grid position carrying no stored keypoint
//! taking the **separable extension** of the ones that do. **Stage 4** sums
//! the bindings on one node into that node's own composed transform and its
//! accumulated deformation, in **ascending binding identifier**.
//!
//! # An unstored grid position is not a hole
//!
//! `docs/evaluation.md` section 3: a stored position is used exactly as
//! stored, and an unstored one takes the value the stored ones imply **if the
//! two axes do not interact** — the least-squares fit of `f(u, v) = a(u) +
//! b(v)`, derived at install in [`crate::resolve::Fill`]. Reading it here is a
//! pair of loads and an add. The identity survives only where there is nothing
//! to extend from: a binding storing no values at all, whose every corner then
//! contributes `0` to translation, rotation and a deformation offset and `1`
//! to scale.
//!
//! # The two stages are one loop
//!
//! Stage 3 produces *for each binding, its interpolated contribution* and
//! stage 4 sums them. Holding every binding's contribution first would need a
//! buffer per binding — for a deformation binding, one offset per vertex —
//! allocated at install and written once per frame for nothing, since the only
//! reader is the sum immediately after it. Evaluating each binding where it is
//! added produces the same numbers in the same order, and the order is still
//! the data's: [`ResolvedNode::bindings`] is already in ascending binding
//! identifier.
//!
//! # Transforms are not composed by multiplying matrices here
//!
//! Translation and rotation **sum** and scale **multiplies**, each component
//! on its own, and the matrix is built once afterwards from the accumulated
//! components (`docs/evaluation.md`, section 4; `docs/decisions.md` carries
//! why). Matrix multiplication is order-dependent, so two bindings rotating
//! one node would give a different result depending on which applied first.
//! Stage 5 is where matrices compose, because a parent and a child have an
//! order the tree states and two bindings on one node do not.
//!
//! # Nothing here allocates, resolves a name, or searches by identifier
//!
//! The grid every binding interpolates over is derived at install
//! ([`crate::resolve::Grid`]), the bindings on each node are listed there in
//! the order the sum is taken in, and the buffers written are the pose's. The
//! four corners of a bilinear interpolation live in a fixed-size array on the
//! stack.
//!
//! # Where the precision changes
//!
//! A binding's contribution is interpolated at the **stored** precision and
//! narrowed to `f32` as it is added, which is the rule task 4 settled for a
//! track's keyframes and a response curve: a stored number becomes an
//! evaluated one at the boundary, and every sum after it is `f32`. The sum
//! across bindings is therefore `f32`, which is what `DET-4`'s committed
//! expectation depends on — `1e8 - 1e8 + 1.0` is `1.0` in that order and `0.0`
//! regrouped, and at a wider precision the fixture asserts nothing.

use rigel_format::{BindingValues, JointDrive, Puppet, Transform};

use crate::counters::Counters;
use crate::handle::NodeHandle;
use crate::pose::{Pose, PosedJoint, PosedTransform};
use crate::resolve::{Fill, Grid, Resolved, ResolvedNode};

/// Stages 3 and 4, over every node.
///
/// The nodes are walked in their stored order, which decides nothing: each
/// node's sum is over its own bindings and no node reads another's. What the
/// *result* depends on is the order within a node, and that is
/// [`ResolvedNode::bindings`]'s — ascending binding identifier.
pub(crate) fn composing(
    puppet: &Puppet,
    resolved: &Resolved,
    pose: &mut Pose,
    counters: &mut Counters,
) {
    for (at, node) in resolved.nodes.iter().enumerate() {
        if node.bindings.is_empty() {
            continue;
        }
        compose_node(puppet, resolved, pose, NodeHandle(at), node, counters);
    }
    compose_joints(puppet, resolved, pose, counters);
}

/// The bounds a joint's **composed** length scale is clamped into, after
/// every `joint` binding on it has multiplied into it.
///
/// **`[1/64, 64]`, and provisional.**
/// `docs/requirements/deformation.md` leaves the figure `[open]` and says what
/// settles it is *a figure chosen against a real rig*; there is no real rig on
/// disk, and what the requirement actually demands of any figure is that it
/// leave headroom above zero, so a product of many bindings cannot collapse a
/// link. Powers of two, so the clamp is exact in binary and the number is
/// visibly a placeholder rather than a measurement.
///
/// **This is a guard against collapse, not an answer to the open question.**
/// Nothing may read it as settled.
const COMPOSED_LENGTH: [f32; 2] = [1.0 / 64.0, 64.0];

/// One factor of a node's opacity, **as it enters the product**.
///
/// `docs/evaluation.md` stage 4: each factor is clamped to `[0, 1]` here and
/// the product therefore cannot leave it, so **nothing clamps the result**.
/// Clamping the factors rather than the result is deliberate and the two are
/// different pictures from one file: a *completed* grid position is the
/// separable extension of the stored ones and is not bounded by them, so a
/// lawful file reaches a factor of `1.625` — and if that multiplied, it would
/// cancel a `0.5` the rigger did author. The artefact would eat the intent
/// (`OPA-8`).
///
/// **A non-finite factor is `1`**, which is the contribution that changes
/// nothing and, of the two ends, the one that keeps art on screen: resolving
/// to `0` makes a part vanish on stream and come back, which reads as a
/// rendering fault and is unreproducible (`OPA-9`). Note that this is not
/// `clamp`'s answer — `clamp` would send a negative infinity to `0` — so the
/// test comes first.
///
/// **This is the one place the rule is written.** The pass multiplies through
/// it in place and [`compose_opacity`] folds it, so the two cannot disagree.
pub fn opacity_factor(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// A node's opacity: its **stored** value and every contribution its bindings
/// made, composed.
///
/// `docs/evaluation.md` stage 4: **opacity multiplies, and the node's stored
/// opacity is one of the factors**. A contribution that changes nothing is
/// therefore `1`, as it is for scale and for a joint's length scale, and for
/// the same reason — with a sum, *no change* would be `0`, an author fading a
/// part out would have to keyframe `-1`, and two bindings each halving a part
/// would cancel to nothing instead of quartering it.
///
/// **The pass does not call this**, because it has no slice to call it with:
/// it multiplies each contribution into the pose as it evaluates it, through
/// [`opacity_factor`], which is this function's own arithmetic read one factor
/// at a time. What calls this is `OPA-9`, the one criterion no file can reach
/// — the completion is finite arithmetic over values the validator has already
/// bounded, so a non-finite factor is a guard at a stage boundary rather than
/// a case a fixture can exhibit, and the criterion injects one here.
pub fn compose_opacity(stored: f32, factors: &[f32]) -> f32 {
    let mut composed = opacity_factor(stored);
    for factor in factors {
        composed *= opacity_factor(*factor);
    }
    composed
}

/// One joint's composed length scale, brought inside [`COMPOSED_LENGTH`].
///
/// A product that is not a number clamps to nothing — it becomes `1`, the
/// contribution that changes nothing — because a `NaN` compares with neither
/// bound and clamping one would carry it into the walk. The route in is a
/// zero times an infinity, which needs two bindings whose stored scales are
/// each valid and whose product is not.
///
/// Finite and strictly positive by construction afterwards, whatever arrived,
/// which is what makes the chain walk's own guard unnecessary.
fn clamp_length(length: f32) -> f32 {
    if length.is_nan() {
        1.0
    } else {
        length.clamp(COMPOSED_LENGTH[0], COMPOSED_LENGTH[1])
    }
}

/// Every `joint` binding, summed into the joint it names.
///
/// **A joint is not a node**, so these are on no node's binding list and
/// have a list of their own ([`Resolved::joint_bindings`]) — already in
/// ascending binding identifier, which for the bindings on one joint is the
/// order section 4 fixes.
///
/// **Angles sum and length scales multiply**, matching the rule for a
/// transform binding's rotation and scale and for the reason section 4 gives
/// about scale: a scale that accumulated by addition would have `0` for *no
/// change*, and a composed `-1` would reverse the link.
fn compose_joints(puppet: &Puppet, resolved: &Resolved, pose: &mut Pose, counters: &mut Counters) {
    for binding_at in &resolved.joint_bindings {
        let binding = &resolved.bindings[*binding_at];
        if binding.stale {
            continue;
        }
        let (Some(parameter), Some(joint)) = (binding.parameter, binding.joint) else {
            continue;
        };
        let BindingValues::Joint(values) = &puppet.bindings[binding.stored].values else {
            // The kind says a joint and the values say something else, which
            // the decoder cannot produce: it reads the values under the kind.
            continue;
        };
        let grid = &resolved.parameters[parameter.0].grid;
        let corners = corners(grid, pose.parameter(parameter));
        if corners.used == 0 {
            continue;
        }
        // **One binding evaluated**: stage 3 is about to interpolate this
        // binding against its parameter's current value. Counted after every
        // guard above, each of which is a binding the pass computes nothing
        // for.
        counters.binding_evaluations += 1;
        let contribution = joint_at(values, grid, &corners, binding.fill.as_ref());
        if let Some(composed) = pose.joint_mut(joint) {
            composed.angle += contribution.angle;
            composed.length *= contribution.length;
        }
    }

    // **The composed scale is clamped after composition**
    // (`docs/requirements/deformation.md`). After, not per binding: the
    // quantity that can collapse a link is the *product*, and clamping each
    // contribution would leave sixty-four of them free to multiply to `2^384`
    // while changing what a single ordinary one means.
    //
    // Over every joint rather than over the ones a binding touched, because
    // the pass that reads this walks every joint of every chain and the loop
    // is a fill over a buffer sized at install — there is nothing to collect
    // and nothing to allocate.
    //
    // **The angle is not clamped and must not be.** An angle sums, a bend of
    // any size is a pose a person can recognise, and a sine is bounded
    // whatever its argument; it is the scale that multiplies, and only a
    // scale can reach zero.
    for joint in pose.joints_mut() {
        joint.length = clamp_length(joint.length);
    }
}

/// Every binding targeting one node, summed into that node.
fn compose_node(
    puppet: &Puppet,
    resolved: &Resolved,
    pose: &mut Pose,
    handle: NodeHandle,
    node: &ResolvedNode,
    counters: &mut Counters,
) {
    for binding_at in &node.bindings {
        let binding = &resolved.bindings[*binding_at];
        // **A stale binding contributes nothing** and remains in the file and
        // in the interface — the puppet renders as though it were absent,
        // rather than refusing to load or producing distorted geometry
        // (`docs/evaluation.md`, *What a stale binding does*).
        if binding.stale {
            continue;
        }
        let Some(parameter) = binding.parameter else {
            // A binding reading nothing. Unreachable for a file that came
            // through a load — `reference-resolves` — and nothing rather than
            // a panic because install cannot fail.
            continue;
        };
        let grid = &resolved.parameters[parameter.0].grid;
        let corners = corners(grid, pose.parameter(parameter));
        if corners.used == 0 {
            continue;
        }

        // **One binding evaluated**, whatever it drives and however many
        // vertices a deformation binding's contribution then covers: the
        // quantity counts bindings read, which is what `CNT-3` asserts it
        // moves with. A `joint` binding is on no node's list and is counted in
        // [`compose_joints`].
        counters.binding_evaluations += 1;
        match &puppet.bindings[binding.stored].values {
            // The stored values decide which of the two a binding drives.
            // `Binding::kind` says the same thing and the decoder reads the
            // values under it, so the two agree for anything that came
            // through a load.
            BindingValues::Transform(values) => {
                let contribution = transform_at(values, grid, &corners, binding.fill.as_ref());
                let composed = pose.composed_mut(handle);
                composed.translation[0] += contribution.translation[0];
                composed.translation[1] += contribution.translation[1];
                composed.rotation += contribution.rotation;
                composed.scale[0] *= contribution.scale[0];
                composed.scale[1] *= contribution.scale[1];
            }
            BindingValues::Deformation(values) => {
                let offsets = pose.deformation_mut(handle);
                for (vertex, offset) in offsets.iter_mut().enumerate() {
                    let [x, y] =
                        deformation_at(values, grid, &corners, binding.fill.as_ref(), vertex);
                    offset[0] += x;
                    offset[1] += y;
                }
            }
            // **Opacity multiplies**, onto the node's stored value the
            // frame's reset put in the buffer — which is one of the factors
            // rather than a starting point this replaces. Each factor is
            // clamped as it enters the product, inside
            // [`Pose::multiply_opacity`], so the product cannot leave
            // `[0, 1]` and nothing clamps it afterwards.
            BindingValues::Opacity(values) => {
                let contribution = opacity_at(values, grid, &corners, binding.fill.as_ref());
                pose.multiply_opacity(handle, contribution);
            }
            // **A `joint` binding drives a joint, and a joint is not a node.**
            // Its target never resolves to a node handle, so no node's
            // binding list carries it and this arm is unreachable from a
            // loaded puppet. [`compose_joints`] is where one is summed, off
            // a list of its own.
            BindingValues::Joint(_) => {}
        }
    }
}

/// The grid positions an interpolation reads, and what each is worth.
///
/// Two on a one-dimensional parameter and four on a two-dimensional one —
/// `docs/evaluation.md` section 3 — held in a fixed-size array because this
/// runs inside the frame loop.
struct Corners {
    /// `(grid position, weight)`, in **ascending grid position**, which is
    /// ascending keypoint position and so an order the file fixes rather than
    /// one an iteration decides. The weights sum to one.
    cells: [(usize, f64); 4],
    used: usize,
}

/// Where a parameter's current value sits on the grid.
///
/// `used` is zero for a parameter with no keypoints on some axis, which has no
/// grid to interpolate over and whose bindings therefore contribute nothing.
fn corners(grid: &Grid, value: &[f32]) -> Corners {
    let mut cells = [(0usize, 0.0f64); 4];
    if grid.coordinates.is_empty() || grid.coordinates.iter().any(Vec::is_empty) {
        return Corners { cells, used: 0 };
    }

    let at = |axis: usize| bracket(&grid.coordinates[axis], f64::from(coordinate(value, axis)));
    let (low, high, fraction) = at(0);
    if grid.coordinates.len() == 1 {
        cells[0] = (low, 1.0 - fraction);
        cells[1] = (high, fraction);
        return Corners { cells, used: 2 };
    }

    let stride = grid.stride();
    let (low_1, high_1, fraction_1) = at(1);
    cells[0] = (low * stride + low_1, (1.0 - fraction) * (1.0 - fraction_1));
    cells[1] = (low * stride + high_1, (1.0 - fraction) * fraction_1);
    cells[2] = (high * stride + low_1, fraction * (1.0 - fraction_1));
    cells[3] = (high * stride + high_1, fraction * fraction_1);
    Corners { cells, used: 4 }
}

/// One coordinate of a parameter's current value, or zero where its run is
/// short of one.
///
/// Short is unreachable for a parameter that resolved — the run is one
/// coordinate per declared axis and the grid has one axis per declared axis —
/// and zero rather than a panic because install cannot fail.
fn coordinate(value: &[f32], axis: usize) -> f32 {
    value.get(axis).copied().unwrap_or(0.0)
}

/// The two coordinates bracketing a value on one axis, and how far between
/// them it lies.
///
/// **Outside the stored coordinates the first and last are held**, which is
/// the rule a track's keyframes and a response curve already follow: the
/// bracketing pair is then one coordinate twice, at a fraction of zero. Found
/// by binary search, never by a scan.
fn bracket(coordinates: &[f64], value: f64) -> (usize, usize, f64) {
    let last = coordinates.len() - 1;
    // A value that is not a number compares with nothing, so it is placed on
    // the first coordinate here rather than left to fall out of the comparison
    // chain below into a binary search that finds no bracket. Stage 2 rests a
    // non-finite sum at its neutral coordinate (`CLAMP-3`), so this is
    // unreachable from the pass; a panic inside the frame loop is the wrong
    // thing to leave reachable from anywhere.
    if value.is_nan() || value <= coordinates[0] {
        return (0, 0, 0.0);
    }
    if value >= coordinates[last] {
        return (last, last, 0.0);
    }
    let at = coordinates.partition_point(|coordinate| *coordinate <= value) - 1;
    let span = coordinates[at + 1] - coordinates[at];
    if span <= 0.0 {
        // Two keypoints at one coordinate, which `keypoints-ordered` refuses
        // and a derived grid cannot produce — the coordinate set is
        // deduplicated. Holding the earlier value invents no slope.
        return (at, at, 0.0);
    }
    (at, at + 1, (value - coordinates[at]) / span)
}

/// A transform binding's contribution at a point on the grid.
///
/// A grid position with no stored keypoint takes the **separable extension**
/// of the stored ones, in every component **including scale**: interpolation
/// within a binding is a weighted sum in every component, so the extension is
/// one too. A multiplicative reading of the scale half is arguable and nothing
/// in the corpus tells them apart, because the corpus is **built so that it
/// cannot**: writing the three stored scales of a cell `s00` at the origin
/// position, `s10` and `s01`, the two readings agree exactly when
/// `(s10 - s00)(s01 - s00) = 0` — the scale constant along one of the two
/// edges leaving the origin position. `docs/evaluation.md` section 3 owns the
/// derivation. `rigged:sparse-grid-transform` holds its scale at `1` along one
/// edge and carries a real delta along the other, so it stays neutral between
/// the readings while still having a scale to get wrong.
///
/// Where there is **no fill**, which is a binding storing no values at all,
/// the corner contributes the identity: `0` for translation and rotation and
/// `1` for scale (`docs/evaluation.md`, sections 3 and 4). A literal zero in
/// the scale slot would multiply the node's scale by `1 - w` and collapse it.
fn transform_at(
    values: &[Transform],
    grid: &Grid,
    corners: &Corners,
    fill: Option<&Fill>,
) -> PosedTransform {
    let mut translation = [0.0f64; 2];
    let mut rotation = 0.0f64;
    let mut scale = [0.0f64; 2];
    for (cell, weight) in &corners.cells[..corners.used] {
        match stored(grid, *cell).and_then(|keypoint| values.get(keypoint)) {
            Some(value) => {
                translation[0] += weight * value.translation[0];
                translation[1] += weight * value.translation[1];
                rotation += weight * value.rotation;
                scale[0] += weight * value.scale[0];
                scale[1] += weight * value.scale[1];
            }
            None => match fill.and_then(|fill| fill.transform(grid.position(*cell))) {
                Some(value) => {
                    translation[0] += weight * value[0];
                    translation[1] += weight * value[1];
                    rotation += weight * value[2];
                    scale[0] += weight * value[3];
                    scale[1] += weight * value[4];
                }
                None => {
                    scale[0] += weight;
                    scale[1] += weight;
                }
            },
        }
    }
    PosedTransform {
        translation: [translation[0] as f32, translation[1] as f32],
        rotation: rotation as f32,
        scale: [scale[0] as f32, scale[1] as f32],
    }
}

/// A joint binding's contribution at a point on the grid: a bend and a scale
/// on the length of the link leaving the joint.
///
/// A grid position with no stored keypoint takes the separable extension, as
/// a transform binding's does. Where there is **none** the corner contributes
/// the identity — `0` for the angle and `1` for the length — for the reason
/// [`transform_at`] gives about its scale slot: a literal zero there would
/// multiply the composed scale by `1 - w` and collapse the link.
///
/// **A length that is not driven is `1`.** There is no stored flag for
/// whether a length is drivable — *drivable* means a binding drives it —
/// so an absent length is the state that changes nothing rather than a hole
/// (`JNT-3`, `docs/requirements/deformation.md`).
fn joint_at(
    values: &[JointDrive],
    grid: &Grid,
    corners: &Corners,
    fill: Option<&Fill>,
) -> PosedJoint {
    let mut angle = 0.0f64;
    let mut length = 0.0f64;
    for (cell, weight) in &corners.cells[..corners.used] {
        match stored(grid, *cell).and_then(|keypoint| values.get(keypoint)) {
            Some(value) => {
                angle += weight * value.angle;
                length += weight * value.length.unwrap_or(1.0);
            }
            None => match fill.and_then(|fill| fill.joint(grid.position(*cell))) {
                Some(value) => {
                    angle += weight * value[0];
                    length += weight * value[1];
                }
                None => length += weight,
            },
        }
    }
    PosedJoint {
        angle: angle as f32,
        length: length as f32,
    }
}

/// An opacity binding's contribution at a point on the grid.
///
/// A grid position with no stored keypoint takes the **separable extension**
/// of the stored ones, as every other kind's does — and this is the one kind
/// where that matters to a criterion, because the extension is not bounded by
/// the values it was fitted to: corners of `1`, `1` and `0` complete to `2`
/// from a file nothing refuses (`OPA-8`). **Nothing is clamped here.** The
/// clamp belongs where the factor enters the product, and clamping the fit
/// would make it disagree with itself at a stored position.
///
/// Where there is **no fill** — a binding storing no values at all — the
/// corner contributes `1`, the identity for a quantity that multiplies, for
/// the reason [`transform_at`] gives about its scale slot. The weights sum to
/// one, so adding the weight is adding one.
fn opacity_at(values: &[f64], grid: &Grid, corners: &Corners, fill: Option<&Fill>) -> f32 {
    let mut opacity = 0.0f64;
    for (cell, weight) in &corners.cells[..corners.used] {
        match stored(grid, *cell).and_then(|keypoint| values.get(keypoint)) {
            Some(value) => opacity += weight * value,
            None => match fill.and_then(|fill| fill.opacity(grid.position(*cell))) {
                Some(value) => opacity += weight * value,
                None => opacity += weight,
            },
        }
    }
    opacity as f32
}

/// A deformation binding's offset for one vertex, at a point on the grid.
///
/// A grid position with no stored keypoint takes the separable extension, as a
/// transform binding's does. Where there is none the corner contributes zero,
/// which for an offset from the [rest pose](../../../docs/vocabulary.md) is
/// the identity.
fn deformation_at(
    values: &[Vec<[f64; 2]>],
    grid: &Grid,
    corners: &Corners,
    fill: Option<&Fill>,
    vertex: usize,
) -> [f32; 2] {
    let mut offset = [0.0f64; 2];
    for (cell, weight) in &corners.cells[..corners.used] {
        let found = stored(grid, *cell)
            .and_then(|keypoint| values.get(keypoint))
            .and_then(|per_vertex| per_vertex.get(vertex).copied())
            .or_else(|| fill.and_then(|fill| fill.offset(grid.position(*cell), vertex)));
        if let Some(value) = found {
            offset[0] += weight * value[0];
            offset[1] += weight * value[1];
        }
    }
    [offset[0] as f32, offset[1] as f32]
}

/// Which stored keypoint a grid position holds, as the position a binding's
/// values are indexed by.
fn stored(grid: &Grid, cell: usize) -> Option<usize> {
    grid.keypoints
        .get(cell)
        .copied()
        .flatten()
        .map(|keypoint| keypoint as usize)
}

#[cfg(test)]
mod tests {
    use rigel_format::{
        Axis, AxisPolarity, Binding, BindingKind, BindingValues, CompositionMode, Extensions, Id,
        Keypoint, Mesh, Node, NodeBody, Parameter, Part, Preserved, TextureFlip, Transform,
    };

    use super::*;
    use crate::handle::ParameterHandle;

    const NODE: u64 = 10;
    const ONE_AXIS: u64 = 20;
    const TWO_AXIS: u64 = 21;

    fn transform(tx: f64, rotation: f64, scale: f64) -> Transform {
        Transform {
            translation: [tx, 0.0],
            rotation,
            scale: [scale, scale],
        }
    }

    fn keypoint(id: u64, position: Vec<f64>, neutral: bool) -> Keypoint {
        Keypoint {
            id: Id(id),
            position,
            neutral,
        }
    }

    /// One part with two vertices, one one-dimensional parameter with three
    /// keypoints, and one two-dimensional parameter whose grid is **sparse**:
    /// five of its six positions carry a keypoint and the sixth carries none,
    /// which `docs/evaluation.md` says is legal and contributes nothing.
    fn subject() -> Puppet {
        Puppet {
            id: Id(1),
            name: "subject".to_owned(),
            high_water_mark: 1_000,
            root: Id(NODE),
            gravity: 1.0,
            composition_mode: CompositionMode::Sum,
            declared_version: None,
            nodes: vec![Node {
                id: Id(NODE),
                parent: Id::NONE,
                name: "part".to_owned(),
                transform: transform(100.0, 0.0, 1.0),
                body: NodeBody::Part(Part {
                    mesh: Mesh {
                        vertices: vec![[0.0, 0.0], [1.0, 0.0]],
                        uvs: vec![[0.0, 0.0], [1.0, 0.0]],
                        triangles: Vec::new(),
                    },
                    texture: Id::NONE,
                    texture_flip: TextureFlip::default(),
                    opacity: rigel_format::DEFAULT_OPACITY,
                    blend_mode: rigel_format::BlendMode::Normal,
                    masks: Vec::new(),
                    provenance: None,
                }),
                extensions: Extensions::default(),
            }],
            parameters: vec![
                Parameter {
                    id: Id(ONE_AXIS),
                    name: "one".to_owned(),
                    axes: vec![Axis {
                        range: [-1.0, 1.0],
                        polarity: AxisPolarity::Bilateral,
                    }],
                    keypoints: vec![
                        keypoint(200, vec![-1.0], false),
                        keypoint(201, vec![0.0], true),
                        keypoint(202, vec![1.0], false),
                    ],
                    order: None,
                    mappable: false,
                },
                Parameter {
                    id: Id(TWO_AXIS),
                    name: "two".to_owned(),
                    axes: vec![
                        Axis {
                            range: [-1.0, 1.0],
                            polarity: AxisPolarity::Bilateral,
                        },
                        Axis {
                            range: [0.0, 1.0],
                            polarity: AxisPolarity::Unipolar,
                        },
                    ],
                    keypoints: vec![
                        keypoint(210, vec![-1.0, 0.0], false),
                        keypoint(211, vec![-1.0, 1.0], false),
                        keypoint(212, vec![0.0, 0.0], true),
                        keypoint(213, vec![0.0, 1.0], false),
                        keypoint(214, vec![1.0, 0.0], false),
                        // `[1.0, 1.0]` is a grid position with no stored
                        // keypoint, deliberately.
                    ],
                    order: None,
                    mappable: false,
                },
            ],
            bindings: Vec::new(),
            animations: Vec::new(),
            channel_mappings: Vec::new(),
            textures: Vec::new(),
            extensions: Extensions::default(),
            preserved: Preserved::default(),
        }
    }

    /// [`subject`] with its two-dimensional parameter rebuilt over the stated
    /// keypoint positions, which is how a case names the grid it wants: the
    /// grid is derived from the keypoints, so the positions **are** the grid.
    ///
    /// The first position is the neutral keypoint, and the axis ranges span
    /// `0..1`, so a case can drive the parameter to a corner.
    fn cornered(positions: &[[f64; 2]]) -> Puppet {
        let mut puppet = subject();
        puppet.parameters[1].axes[0].range = [0.0, 1.0];
        puppet.parameters[1].axes[0].polarity = AxisPolarity::Unipolar;
        puppet.parameters[1].keypoints = positions
            .iter()
            .enumerate()
            .map(|(at, position)| keypoint(210 + at as u64, position.to_vec(), at == 0))
            .collect();
        puppet
    }

    fn transform_binding(id: u64, parameter: u64, values: Vec<Transform>, stale: bool) -> Binding {
        Binding {
            id: Id(id),
            kind: BindingKind::Transform,
            parameter: Id(parameter),
            target: Id(NODE),
            values: BindingValues::Transform(values),
            stale,
            grid: None,
        }
    }

    fn deformation_binding(id: u64, parameter: u64, values: Vec<Vec<[f64; 2]>>) -> Binding {
        Binding {
            id: Id(id),
            kind: BindingKind::Deformation,
            parameter: Id(parameter),
            target: Id(NODE),
            values: BindingValues::Deformation(values),
            stale: false,
            grid: None,
        }
    }

    /// Runs stages 3 and 4 over a puppet with the parameters held at stated
    /// values, and returns the pose.
    fn evaluate(puppet: &Puppet, held: &[(u64, Vec<f32>)]) -> Pose {
        counted(puppet, held).0
    }

    /// The same, with what the pass counted.
    ///
    /// Apart from [`evaluate`] because almost nothing here is about the
    /// counters, and a pair returned to every caller would be noise in the
    /// tests that are about the arithmetic.
    fn counted(puppet: &Puppet, held: &[(u64, Vec<f32>)]) -> (Pose, Counters) {
        let resolved = Resolved::of(puppet).0;
        let mut pose = Pose::at_rest(&resolved);
        for (parameter, value) in held {
            let handle = resolved
                .parameter(Id(*parameter))
                .expect("the parameter resolves");
            pose.parameter_mut(handle).copy_from_slice(value);
        }
        let mut counters = Counters::default();
        composing(puppet, &resolved, &mut pose, &mut counters);
        (pose, counters)
    }

    fn node_of(puppet: &Puppet) -> NodeHandle {
        Resolved::of(puppet)
            .0
            .node(Id(NODE))
            .expect("the node resolves")
    }

    /// What the **pose** carries for a node that no opacity binding touches:
    /// its stored opacity, and its blend mode.
    ///
    /// The accessors stage 7 reads, asserted here because nothing in this
    /// crate reads them yet — `DRAW-13` and `DRAW-14` are the render stage's
    /// and are written against a frame this crate does not produce. Without
    /// this, *the mode reaches the posed tree* would be a claim with nothing
    /// behind it until S5.
    ///
    /// **Over a part and over a composite**, which is the whole of what
    /// carries either field. A composite's own opacity is the one a build is
    /// most likely to drop: it owns no geometry, so nothing else about it
    /// reaches a buffer, and a range assertion over the corpus passes on a
    /// build that posed every composite at `1`.
    #[test]
    fn the_pose_carries_a_nodes_stored_opacity_and_its_blend_mode() {
        for carried in [
            NodeBody::Part(Part {
                mesh: Mesh {
                    vertices: vec![[0.0, 0.0], [1.0, 0.0]],
                    uvs: vec![[0.0, 0.0], [1.0, 0.0]],
                    triangles: Vec::new(),
                },
                texture: Id::NONE,
                texture_flip: TextureFlip::default(),
                opacity: 0.25,
                blend_mode: rigel_format::BlendMode::Multiply,
                masks: Vec::new(),
                provenance: None,
            }),
            NodeBody::Composite(rigel_format::Composite {
                opacity: 0.25,
                blend_mode: rigel_format::BlendMode::Multiply,
                masks: Vec::new(),
            }),
        ] {
            let kind = carried.kind();
            let mut puppet = subject();
            puppet.nodes[0].body = carried;

            let node = node_of(&puppet);
            let pose = evaluate(&puppet, &[]);
            assert_eq!(
                pose.opacity(node),
                0.25,
                "a {kind:?} no binding touches poses at its stored opacity"
            );
            assert_eq!(
                pose.blend_mode(node),
                &rigel_format::BlendMode::Multiply,
                "the mode a {kind:?} declares reaches the pose"
            );
        }
    }

    /// [`opacity_factor`] is the one place the clamp and the non-finite
    /// fallback are written, so its own behaviour is worth pinning apart from
    /// the pass that calls it.
    ///
    /// **A non-finite factor is `1` and not `0`**, which `clamp` alone would
    /// get wrong in one direction: `clamp(-inf, 0.0, 1.0)` is `0`, and `0`
    /// hides the art.
    #[test]
    fn a_factor_is_clamped_and_a_non_finite_one_changes_nothing() {
        assert_eq!(opacity_factor(0.25), 0.25, "a factor in range is itself");
        assert_eq!(opacity_factor(1.625), 1.0, "an overshoot clamps to one");
        assert_eq!(opacity_factor(-0.625), 0.0, "an undershoot clamps to zero");
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(
                opacity_factor(value),
                1.0,
                "{value} contributes nothing rather than hiding the node"
            );
        }
    }

    /// The product is over the stored value **and** every factor, and each
    /// factor is clamped as it enters it — so two completed factors of `-0.625`
    /// give zero rather than multiplying back to a positive.
    #[test]
    fn opacity_multiplies_over_the_stored_value_with_each_factor_clamped() {
        assert_eq!(compose_opacity(0.5, &[]), 0.5, "the stored value alone");
        assert_eq!(compose_opacity(0.5, &[0.5, 0.5]), 0.125);
        assert_eq!(
            compose_opacity(0.5, &[1.0, 1.0]),
            0.5,
            "a contribution that changes nothing is one"
        );
        assert_eq!(
            compose_opacity(0.5, &[1.625]),
            0.5,
            "the factor is clamped before it multiplies, not the product after"
        );
        assert_eq!(
            compose_opacity(0.5, &[-0.625, -0.625]),
            0.0,
            "two negatives clamp to zero each rather than multiplying to a positive"
        );
    }

    #[test]
    fn two_keypoints_interpolate_linearly_along_one_axis() {
        let mut puppet = subject();
        puppet.bindings.push(transform_binding(
            300,
            ONE_AXIS,
            vec![
                transform(-4.0, -1.0, 1.0),
                transform(0.0, 0.0, 1.0),
                transform(4.0, 1.0, 3.0),
            ],
            false,
        ));
        let node = node_of(&puppet);

        let pose = evaluate(&puppet, &[(ONE_AXIS, vec![0.5])]);
        let composed = pose.composed_transform(node);
        assert_eq!(
            composed.translation,
            [102.0, 0.0],
            "halfway between two keypoints is the mean of their two stored values, \
             summed onto the authored transform"
        );
        assert_eq!(composed.rotation, 0.5);
        assert_eq!(composed.scale, [2.0, 2.0], "scale multiplies into the node");

        // Outside the stored coordinates the end value is held.
        let pose = evaluate(&puppet, &[(ONE_AXIS, vec![9.0])]);
        assert_eq!(pose.composed_transform(node).translation, [104.0, 0.0]);
    }

    #[test]
    fn four_keypoints_interpolate_bilinearly_over_a_two_dimensional_parameter() {
        let mut puppet = subject();
        puppet.bindings.push(deformation_binding(
            300,
            TWO_AXIS,
            vec![
                vec![[0.0, 0.0], [0.0, 0.0]],  // (-1, 0)
                vec![[0.0, 4.0], [0.0, 0.0]],  // (-1, 1)
                vec![[0.0, 0.0], [0.0, 0.0]],  // (0, 0)
                vec![[0.0, 8.0], [0.0, 0.0]],  // (0, 1)
                vec![[16.0, 0.0], [0.0, 0.0]], // (1, 0)
            ],
        ));
        let node = node_of(&puppet);

        // Dead centre of the cell spanning x in [-1, 0] and y in [0, 1]: a
        // quarter of each of the four corners, which is `(0 + 4 + 0 + 8) / 4`.
        let pose = evaluate(&puppet, &[(TWO_AXIS, vec![-0.5, 0.5])]);
        assert_eq!(pose.deformation(node)[0], [0.0, 3.0]);

        // On a grid line, where the bilinear weights collapse to two corners.
        let pose = evaluate(&puppet, &[(TWO_AXIS, vec![-1.0, 0.5])]);
        assert_eq!(pose.deformation(node)[0], [0.0, 2.0]);
    }

    /// `docs/evaluation.md` section 3: a grid position with no stored keypoint
    /// takes the **separable extension** of the stored ones — the value they
    /// imply if the two axes do not interact.
    ///
    /// The subject's sixth position, `[1, 1]`, carries no keypoint, and its
    /// row neighbour `[1, 0]` carries an offset of 16 while everything else
    /// carries nothing. The extension of that is 16: moving along the first
    /// axis does what it does whatever the second axis is at. **Three builds
    /// differ here and the figures are chosen so that no two agree** — the
    /// identity rule this task replaced gives 0 at the position and 4 at the
    /// centre of the cell, dropping the position and renormalising over the
    /// three that are there gives 5.33, and the extension gives 16 and 8.
    #[test]
    fn an_unstored_grid_position_is_the_separable_extension_of_the_stored_ones() {
        let mut puppet = subject();
        puppet.bindings.push(deformation_binding(
            300,
            TWO_AXIS,
            vec![
                vec![[0.0, 0.0], [0.0, 0.0]],
                vec![[0.0, 0.0], [0.0, 0.0]],
                vec![[0.0, 0.0], [0.0, 0.0]],
                vec![[0.0, 0.0], [0.0, 0.0]],
                vec![[16.0, 0.0], [0.0, 0.0]],
            ],
        ));
        let node = node_of(&puppet);

        // Standing exactly on the unstored position.
        let pose = evaluate(&puppet, &[(TWO_AXIS, vec![1.0, 1.0])]);
        assert_eq!(pose.deformation(node)[0], [16.0, 0.0]);

        // And at the centre of the cell spanning x in [0, 1] and y in [0, 1],
        // where two of the four corners are worth 16 and two are worth
        // nothing.
        let pose = evaluate(&puppet, &[(TWO_AXIS, vec![0.5, 0.5])]);
        assert_eq!(pose.deformation(node)[0], [8.0, 0.0]);
    }

    /// The first of the two cases that pin the rule: **a missing fourth
    /// corner, three stored, gives `f(1, 0) + f(0, 1) − f(0, 0)`**.
    ///
    /// This is the case two-dimensional parameters exist for, and the one the
    /// identity rule was visibly wrong on: a `pupil_position` grid whose
    /// fourth corner nobody authored gave `offsetX = u(1 − v)`, so the pupil
    /// returned to dead centre as the eye looked diagonally. Here the stored
    /// corners put the pupil 5 to the side and 7 up, and the corner nobody
    /// authored has to be both at once.
    #[test]
    fn a_missing_fourth_corner_is_the_sum_of_its_two_neighbours_less_the_origin() {
        let mut puppet = cornered(&[[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]]);
        puppet.bindings.push(deformation_binding(
            300,
            TWO_AXIS,
            vec![
                vec![[1.0, 2.0], [0.0, 0.0]], // (0, 0)
                vec![[1.0, 9.0], [0.0, 0.0]], // (0, 1), seven up
                vec![[6.0, 2.0], [0.0, 0.0]], // (1, 0), five across
            ],
        ));
        let node = node_of(&puppet);

        let pose = evaluate(&puppet, &[(TWO_AXIS, vec![1.0, 1.0])]);
        assert_eq!(
            pose.deformation(node)[0],
            [6.0, 9.0],
            "the unauthored corner is not f(1,0) + f(0,1) - f(0,0)"
        );

        // Along the far edge of the grid the offset no longer collapses: at
        // the top of the diagonal the pupil is still fully across.
        let pose = evaluate(&puppet, &[(TWO_AXIS, vec![1.0, 0.5])]);
        assert_eq!(pose.deformation(node)[0], [6.0, 5.5]);
    }

    /// The second: **four corners stored reproduces the bilinear surface
    /// through those corners** — set the corners, get a rectangle.
    ///
    /// The content of this case is that a **stored** position is used exactly
    /// as stored and nothing is derived for it. The four corners here carry an
    /// interaction — `c(0,0) + c(1,1) - c(0,1) - c(1,0)` is 1 rather than zero
    /// — which no separable surface can reproduce, so a build that fitted
    /// every position rather than only the unstored ones would move all four
    /// corners by a quarter and the rigger's authored values would not come
    /// back.
    #[test]
    fn four_stored_corners_are_used_as_stored_and_interpolate_bilinearly() {
        let mut puppet = cornered(&[[0.0, 0.0], [0.0, 1.0], [1.0, 0.0], [1.0, 1.0]]);
        puppet.bindings.push(deformation_binding(
            300,
            TWO_AXIS,
            vec![
                vec![[0.0, 0.0], [0.0, 0.0]], // (0, 0)
                vec![[0.0, 0.0], [0.0, 0.0]], // (0, 1)
                vec![[0.0, 0.0], [0.0, 0.0]], // (1, 0)
                vec![[1.0, 0.0], [0.0, 0.0]], // (1, 1)
            ],
        ));
        let node = node_of(&puppet);

        for (at, want) in [
            ([0.0, 0.0], 0.0),
            ([0.0, 1.0], 0.0),
            ([1.0, 0.0], 0.0),
            ([1.0, 1.0], 1.0),
            // The edges and the centre, which no keypoint sits at: the
            // bilinear surface through those four corners.
            ([0.5, 0.0], 0.0),
            ([0.5, 1.0], 0.5),
            ([0.0, 0.5], 0.0),
            ([1.0, 0.5], 0.5),
            ([0.5, 0.5], 0.25),
        ] {
            let pose = evaluate(&puppet, &[(TWO_AXIS, at.to_vec())]);
            assert_eq!(
                pose.deformation(node)[0],
                [want, 0.0],
                "at {at:?} the surface through four stored corners is not the bilinear one"
            );
        }
    }

    /// **Scale is extended additively**, like every other component, because
    /// interpolation within a binding is a weighted sum in every component
    /// including scale.
    ///
    /// Recorded rather than settled: the multiplicative reading is arguable
    /// and nothing in the corpus tells the two apart, because no fixture
    /// carries a scale delta other than `1.0` and an additive fit over values
    /// that are all `1.0` is `1.0` everywhere — which the test below is.
    #[test]
    fn scale_is_extended_additively() {
        let mut puppet = cornered(&[[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]]);
        puppet.bindings.push(transform_binding(
            300,
            TWO_AXIS,
            vec![
                transform(0.0, 0.0, 1.0), // (0, 0)
                transform(0.0, 0.0, 3.0), // (0, 1)
                transform(0.0, 0.0, 2.0), // (1, 0)
            ],
            false,
        ));
        let node = node_of(&puppet);

        let pose = evaluate(&puppet, &[(TWO_AXIS, vec![1.0, 1.0])]);
        assert_eq!(
            pose.composed_transform(node).scale,
            [4.0, 4.0],
            "the unstored corner is not 2 + 3 - 1; a multiplicative extension would be 6"
        );

        // And the case the whole corpus is: every stored scale is the delta
        // that changes nothing, and the extension of values that are all
        // `1.0` has to be exactly `1.0` rather than nearly it. A fit that
        // arrived at `0.9999999` would shrink every node it touched, by an
        // amount nobody would look for in an interpolation.
        let mut puppet = cornered(&[[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]]);
        puppet.bindings.push(transform_binding(
            300,
            TWO_AXIS,
            vec![
                transform(0.0, 0.0, 1.0),
                transform(0.0, 0.0, 1.0),
                transform(0.0, 0.0, 1.0),
            ],
            false,
        ));
        let node = node_of(&puppet);
        let pose = evaluate(&puppet, &[(TWO_AXIS, vec![1.0, 1.0])]);
        assert_eq!(pose.composed_transform(node).scale, [1.0, 1.0]);
    }

    /// A transform binding whose corners are **all** unstored has nothing to
    /// extend from, and that is the one place the identity survives: `0` for
    /// translation and rotation and `1` for scale (`docs/evaluation.md`
    /// sections 3 and 4). Zero scale would collapse the node.
    #[test]
    fn with_nothing_stored_to_extend_from_a_corner_is_the_identity() {
        let mut puppet = subject();
        puppet
            .bindings
            .push(transform_binding(300, TWO_AXIS, Vec::new(), false));
        let node = node_of(&puppet);
        let pose = evaluate(&puppet, &[(TWO_AXIS, vec![1.0, 1.0])]);
        let composed = pose.composed_transform(node);
        assert_eq!(
            composed.scale,
            [1.0, 1.0],
            "a binding with no values at all collapsed the node"
        );
        assert_eq!(composed.translation, [100.0, 0.0], "the authored transform");
        assert_eq!(composed.rotation, 0.0);
    }

    /// Two stored positions on a diagonal leave the other two corners with a
    /// row fitted from one of them and a column fitted from the other, and
    /// nothing ties the two fits together. The minimum-norm solution is what
    /// settles it, and it puts both corners at the mean — the answer that is
    /// symmetric between the two axes, which is the only property there is to
    /// choose by.
    #[test]
    fn two_positions_on_a_diagonal_leave_the_other_corners_at_the_mean() {
        let mut puppet = cornered(&[[0.0, 0.0], [1.0, 1.0]]);
        puppet.bindings.push(deformation_binding(
            300,
            TWO_AXIS,
            vec![
                vec![[2.0, 0.0], [0.0, 0.0]], // (0, 0)
                vec![[6.0, 0.0], [0.0, 0.0]], // (1, 1)
            ],
        ));
        let node = node_of(&puppet);

        for at in [[0.0, 1.0], [1.0, 0.0]] {
            let pose = evaluate(&puppet, &[(TWO_AXIS, at.to_vec())]);
            assert_eq!(pose.deformation(node)[0], [4.0, 0.0], "at {at:?}");
        }
    }

    /// `docs/evaluation.md`, *What a stale binding does*: nothing. The puppet
    /// renders as though the binding were absent.
    #[test]
    fn a_stale_binding_contributes_nothing() {
        let mut puppet = subject();
        puppet.bindings.push(transform_binding(
            300,
            ONE_AXIS,
            vec![
                transform(-4.0, 0.0, 1.0),
                transform(0.0, 0.0, 1.0),
                transform(4.0, 0.0, 2.0),
            ],
            true,
        ));
        let node = node_of(&puppet);
        let pose = evaluate(&puppet, &[(ONE_AXIS, vec![1.0])]);
        let composed = pose.composed_transform(node);
        assert_eq!(composed.translation, [100.0, 0.0], "the authored transform");
        assert_eq!(composed.scale, [1.0, 1.0]);
    }

    /// **`CNT-7`, hand-derived: *binding evaluations*.** One per binding
    /// whose contribution stage 3 computed.
    ///
    /// Derived from `docs/runtime.md`'s definition and from the fixture:
    /// `subject` carries no binding at all, so adding two gives **two**,
    /// whatever either of them drives and however many vertices a deformation
    /// binding then covers. **It is not the binding count** — the stale one
    /// below is in the file and is never evaluated.
    #[test]
    fn binding_evaluations_is_one_per_binding_the_pass_evaluated() {
        let mut puppet = subject();
        puppet.bindings.push(transform_binding(
            300,
            ONE_AXIS,
            vec![
                transform(-4.0, 0.0, 1.0),
                transform(0.0, 0.0, 1.0),
                transform(4.0, 0.0, 2.0),
            ],
            false,
        ));
        puppet.bindings.push(deformation_binding(
            301,
            ONE_AXIS,
            vec![
                vec![[0.0, 0.0], [0.0, 0.0]],
                vec![[0.0, 0.0], [0.0, 0.0]],
                vec![[4.0, 0.0], [0.0, 0.0]],
            ],
        ));
        let (_, counters) = counted(&puppet, &[(ONE_AXIS, vec![1.0])]);
        assert_eq!(
            counters.binding_evaluations, 2,
            "two bindings read is two evaluations, and a deformation binding's \
             two vertices are one evaluation rather than two"
        );
    }

    /// **`CNT-3`: *binding evaluations* follows what the pass read, not what
    /// the file holds.**
    ///
    /// A stale binding contributes nothing — the puppet renders as though it
    /// were absent — so the pass computes nothing for it and it costs no
    /// evaluation. A counter taken from `puppet.bindings.len()` would report
    /// one.
    #[test]
    fn a_stale_binding_costs_no_evaluation() {
        let mut puppet = subject();
        puppet.bindings.push(transform_binding(
            300,
            ONE_AXIS,
            vec![
                transform(-4.0, 0.0, 1.0),
                transform(0.0, 0.0, 1.0),
                transform(4.0, 0.0, 2.0),
            ],
            true,
        ));
        let (_, counters) = counted(&puppet, &[(ONE_AXIS, vec![1.0])]);
        assert_eq!(
            counters.binding_evaluations, 0,
            "the one binding in the file is stale, and a stale binding is not evaluated"
        );
    }

    /// `docs/evaluation.md` section 4: the bindings on one node are summed in
    /// **ascending binding identifier**, and summation is commutative but not
    /// associative — so an order fixed by anything else gives a different
    /// answer in the last bits.
    ///
    /// The three contributions are a large value, its negation and a small
    /// one, and the bindings are **stored** in the order that regroups them:
    /// a build taking the collection's order gets `0.0` where the specified
    /// order gives `1.0`.
    #[test]
    fn the_bindings_on_one_node_sum_in_ascending_binding_identifier() {
        const LARGE: f64 = 1.0e8;
        let offsets = |x: f64| vec![vec![[0.0, 0.0], [0.0, 0.0]], vec![[x, 0.0], [0.0, 0.0]]];
        let mut puppet = subject();
        puppet.parameters[0].keypoints = vec![
            keypoint(201, vec![0.0], true),
            keypoint(202, vec![1.0], false),
        ];
        // Stored smallest-identifier-last, so the stored order and the
        // specified order are different orders.
        puppet
            .bindings
            .push(deformation_binding(302, ONE_AXIS, offsets(1.0)));
        puppet
            .bindings
            .push(deformation_binding(301, ONE_AXIS, offsets(-LARGE)));
        puppet
            .bindings
            .push(deformation_binding(300, ONE_AXIS, offsets(LARGE)));
        let node = node_of(&puppet);

        let pose = evaluate(&puppet, &[(ONE_AXIS, vec![1.0])]);
        assert_eq!(
            pose.deformation(node)[0],
            [1.0, 0.0],
            "the sum was taken in an order the specification does not fix"
        );
    }

    /// The precision the sum is taken at is what makes the test above mean
    /// something: `1e8 + 1.0` rounds back to `1e8` in `f32` and does not in
    /// `f64`.
    #[test]
    fn the_sum_across_bindings_is_taken_in_the_evaluated_precision() {
        const LARGE: f64 = 1.0e8;
        let offsets = |x: f64| vec![vec![[0.0, 0.0], [0.0, 0.0]], vec![[x, 0.0], [0.0, 0.0]]];
        let mut puppet = subject();
        puppet.parameters[0].keypoints = vec![
            keypoint(201, vec![0.0], true),
            keypoint(202, vec![1.0], false),
        ];
        puppet
            .bindings
            .push(deformation_binding(300, ONE_AXIS, offsets(LARGE)));
        puppet
            .bindings
            .push(deformation_binding(301, ONE_AXIS, offsets(1.0)));
        let node = node_of(&puppet);

        let pose = evaluate(&puppet, &[(ONE_AXIS, vec![1.0])]);
        assert_eq!(
            pose.deformation(node)[0],
            [LARGE as f32, 0.0],
            "the sum was taken at a wider precision than the pass evaluates in"
        );
    }

    /// A binding whose parameter resolves to nothing, which
    /// `reference-resolves` refuses and an install cannot.
    #[test]
    fn a_binding_reading_nothing_contributes_nothing() {
        let mut puppet = subject();
        puppet.bindings.push(transform_binding(
            300,
            999,
            vec![transform(4.0, 0.0, 2.0)],
            false,
        ));
        let node = node_of(&puppet);
        let pose = evaluate(&puppet, &[]);
        assert_eq!(pose.composed_transform(node).translation, [100.0, 0.0]);
    }

    /// A binding storing fewer values than its parameter has keypoints, which
    /// `VAL-5` refuses unless the binding is marked stale. The positions with
    /// no value behave as positions with no keypoint: they contribute nothing.
    #[test]
    fn a_value_short_of_a_keypoint_contributes_nothing_rather_than_panicking() {
        let mut puppet = subject();
        puppet.bindings.push(transform_binding(
            300,
            ONE_AXIS,
            vec![transform(-4.0, 0.0, 1.0)],
            false,
        ));
        let node = node_of(&puppet);
        let pose = evaluate(&puppet, &[(ONE_AXIS, vec![1.0])]);
        let composed = pose.composed_transform(node);
        assert_eq!(composed.translation, [100.0, 0.0]);
        assert_eq!(composed.scale, [1.0, 1.0]);
    }

    /// A parameter carrying no keypoints has no grid, so nothing bound to it
    /// interpolates over anything.
    #[test]
    fn a_parameter_with_no_keypoints_drives_nothing() {
        let mut puppet = subject();
        puppet.parameters[0].keypoints.clear();
        puppet.bindings.push(transform_binding(
            300,
            ONE_AXIS,
            vec![transform(4.0, 0.0, 2.0)],
            false,
        ));
        let node = node_of(&puppet);
        let pose = evaluate(&puppet, &[(ONE_AXIS, vec![0.0])]);
        assert_eq!(pose.composed_transform(node).translation, [100.0, 0.0]);
        assert_eq!(pose.composed_transform(node).scale, [1.0, 1.0]);
    }

    /// The grid is the cross product of the distinct coordinates the stored
    /// keypoints carry, and a keypoint lands in the cell its position names.
    #[test]
    fn the_grid_is_derived_from_the_stored_keypoints() {
        let resolved = Resolved::of(&subject()).0;
        let two = resolved
            .parameter(Id(TWO_AXIS))
            .expect("the parameter resolves");
        let grid = &resolved.parameters[two.0].grid;
        assert_eq!(grid.coordinates, vec![vec![-1.0, 0.0, 1.0], vec![0.0, 1.0]]);
        assert_eq!(grid.stride(), 2);
        assert_eq!(
            grid.keypoints,
            vec![Some(0), Some(1), Some(2), Some(3), Some(4), None],
            "the derived grid is the cross product, with the unstored position empty"
        );

        let one = resolved
            .parameter(Id(ONE_AXIS))
            .expect("the parameter resolves");
        let grid = &resolved.parameters[one.0].grid;
        assert_eq!(grid.coordinates, vec![vec![-1.0, 0.0, 1.0]]);
        assert_eq!(grid.stride(), 1);
        assert_eq!(grid.keypoints, vec![Some(0), Some(1), Some(2)]);
    }

    /// A node with no mesh has no offsets to write, which is a slice of
    /// nothing rather than a case to special-case.
    #[test]
    fn a_deformation_on_a_node_with_no_mesh_writes_nothing() {
        let mut puppet = subject();
        puppet.nodes[0].body = NodeBody::Composite(rigel_format::Composite::default());
        puppet.bindings.push(deformation_binding(
            300,
            ONE_AXIS,
            vec![vec![[1.0, 1.0]], vec![[1.0, 1.0]], vec![[1.0, 1.0]]],
        ));
        let node = node_of(&puppet);
        let pose = evaluate(&puppet, &[(ONE_AXIS, vec![1.0])]);
        assert!(pose.deformation(node).is_empty());
    }

    /// Stage 3 reads the parameter value stage 2 produced, so the two compose:
    /// a parameter held at a coordinate between two keypoints interpolates
    /// there, whatever put it there.
    #[test]
    fn the_stage_reads_the_value_stage_two_produced() {
        let mut puppet = subject();
        puppet.bindings.push(transform_binding(
            300,
            ONE_AXIS,
            vec![
                transform(-4.0, 0.0, 1.0),
                transform(0.0, 0.0, 1.0),
                transform(4.0, 0.0, 1.0),
            ],
            false,
        ));
        let resolved = Resolved::of(&puppet).0;
        let handle: ParameterHandle = resolved
            .parameter(Id(ONE_AXIS))
            .expect("the parameter resolves");
        let node = resolved.node(Id(NODE)).expect("the node resolves");
        let mut pose = Pose::at_rest(&resolved);
        assert_eq!(pose.parameter(handle), [0.0], "the neutral keypoint");
        pose.parameter_mut(handle)[0] = -0.25;
        composing(&puppet, &resolved, &mut pose, &mut Counters::default());
        assert_eq!(pose.composed_transform(node).translation, [99.0, 0.0]);
    }
}
