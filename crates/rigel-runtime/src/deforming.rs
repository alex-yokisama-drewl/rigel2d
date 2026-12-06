//! Stage 6: deformer evaluation — what a cage and a chain deformer do to
//! everything beneath them.
//!
//! `docs/evaluation.md`, *A deformer contributes a displacement taken from
//! rest coordinates*: **every deformer computes its contribution from a
//! point's rest coordinates, and the contributions sum, outermost-last.** A
//! point beneath nested deformers is not carried through each in turn, which
//! is what makes the per-point mapping derivable once ([`crate::influence`])
//! and what keeps an outer deformer's effect independent of what an inner one
//! did.
//!
//! # Where a contribution is computed, and how it reaches the frame
//!
//! In the **deformer's own node space**, which is the space its influence was
//! derived in. A contribution is a displacement there, so it reaches puppet
//! space through the **linear part** of the deformer's own accumulated
//! transform — a displacement is a direction and takes no translation.
//!
//! That is exact rather than an approximation of one. A point beneath a
//! deformer `D` is placed at `Accum(node) * p`, and `Accum(node)` is
//! `Accum(D) * relative`, so moving the point by `δ` in `D`'s space moves it
//! by `Accum(D).linear * δ` in puppet space, whatever sits between the two.
//!
//! # What it displaces: vertices **and node origins**
//!
//! `docs/requirements/deformation.md`, *A deformer moves points, not only
//! vertices*: **everything beneath a deformer passes through its map — mesh
//! vertices, and each descendant node's own origin.** An origin is a point in
//! the deformer's space like any other, so it takes the same influence,
//! derived by the same code at install ([`crate::influence::OriginBeneath`]);
//! what differs is only where the contribution lands, which is the node's
//! accumulated translation rather than its geometry.
//!
//! **Each origin takes the map once, at its own rest position.** The
//! accumulation that produced those translations is stage 5's and has already
//! run, so displacing one here cannot cascade into its descendants — a child
//! takes the map at its own origin and not again at every ancestor's. That is
//! the same rule the points take: a contribution is computed from rest
//! coordinates and nothing is carried through a deformer twice. A node's
//! **linear** part is untouched, which is what makes its rotation happen
//! about the displaced origin (`DEF-7`).
//!
//! It follows that a node's geometry is not its matrix applied to its rest
//! mesh: each vertex took the map at the vertex's rest position and the origin
//! took it at the origin's. [`Pose::transform`] carries the consequence for a
//! consumer.
//!
//! # The order of the sum
//!
//! [`crate::influence::Derivation::order`] — reverse preorder, so every
//! deformer is evaluated before the ones enclosing it. Each contribution is
//! added into the point's geometry where it is computed, so the sum a point
//! takes is innermost first and **outermost last**. Summation is not
//! associative and three enclosing deformers differ in their last bits by
//! grouping, which is why the direction is stated rather than left to an
//! iteration (`NEST-3`).
//!
//! # A cage's contribution is the bilinear reconstruction of its **offsets**
//!
//! `docs/evaluation.md`, *A cage*, states it as the difference between the
//! reconstruction from the cell's four **deformed** corners and the point's
//! rest position. The two are the same quantity: bilinear weights sum to one
//! at every coordinate, inside the cell or outside it, so the reconstruction
//! of `rest + offset` is the reconstruction of the rest grid — which is the
//! point's own rest position, the grid being regular — plus the reconstruction
//! of the offsets.
//!
//! Reconstructing the offsets is the form that is exact in floating point.
//! Taking the difference of two reconstructed positions leaves a rounding
//! residue wherever the two cancel, and `DEF-6` asks for **exactly** zero from
//! a cage nobody deformed, at every parameter value and including the points
//! outside its extent. Zero offsets reconstruct to exactly zero; two nearly
//! equal positions do not subtract to it.
//!
//! **Outside the grid needs no special case.** The cell was clamped at install
//! and the coordinates were not, so a bilinear reconstruction with coordinates
//! outside the unit range *is* linear extrapolation from the nearest edge
//! cell: continuous across the boundary, and it does not tear (`CAGE-4`).
//!
//! # A chain's joints are walked once per chain per frame
//!
//! `docs/evaluation.md`, *A chain deformer*: each joint's posed frame is
//! found by walking the chain from its first joint, applying each joint's
//! composed angle and length scale — and **that walk happens once per chain
//! per frame, never per point**. Recomputing the prefix for each point is
//! the obvious implementation and makes the cost the product of joints and
//! points. The walk is a loop of its own, before any point is touched, and
//! `Counters::joint_walks` is what says so to a test (`WORK-3`).
//!
//! **An angle is a bend relative to the previous link**, so the walk carries
//! a cumulative angle and a straight chain is all zeros whichever way it
//! points (`CHN-10`). A product of rotations is a rotation, so nothing in
//! the walk can produce the shear that makes stage 5's accumulated form a
//! matrix: a joint frame is an angle and a displacement, and a length scale
//! is applied to a point within its own link rather than accumulated.
//!
//! # Nothing degenerate and nothing non-finite reaches geometry
//!
//! `docs/evaluation.md`, *Nothing non-finite reaches geometry*, and
//! `docs/requirements/deformation.md`'s rows for this stage.
//! [I2](../../../docs/invariants.md) is a cliff: every coordinate this module
//! writes is finite for every file, on every path. Each fallback below is
//! finite by construction, and each prefers a pose a person can recognise as
//! wrong over one that cannot be drawn.
//!
//! | Where | What happens | Where it is |
//! |---|---|---|
//! | A deformer's own transform is not invertible | That deformer is **inert**: exactly zero to every point and every origin beneath it (`DEG-2`) | [`deforming`], on [`AccumulatedTransform::invertible`] |
//! | A composed length scale reaches zero or overflows | Clamped into `[1/64, 64]` after composition | Stage 4, [`crate::composing`] |
//! | A composed angle leaves `f32` | That joint bends nothing: the identity | [`walk`] |
//! | A chain's running displacement leaves `f32` | The **whole chain** poses at rest and contributes exactly zero — the same row, taken on the quantity the walk accumulates rather than on one joint's drive | [`walk`] |
//! | A cage's grid offset is not finite | It contributes nothing, and does not take the rest of its cell with it | [`reconstruct`] |
//! | A point's deformed position overflows | It falls back to the node's **origin**, as a vertex already does | [`fallback`] |
//! | A descendant origin's displacement overflows | **That deformer's contribution is dropped** and the origin keeps what the deformers inside it already moved it by — the pose *as the pass has it*, the same reading the vertex row takes | [`Pose::displace_origin`] |
//!
//! The first four rows of the document's own table are stage 5's and are in
//! [`crate::tree`]: a node's composed transform, its composition with its
//! parent, a vertex, and a deformation offset. This module completes the set
//! rather than restating it, and `DEG-3` asserts all of them in one table.
//!
//! **Resting rather than refusing**, throughout: a load that has already
//! succeeded cannot be undone mid-frame, and [I4](../../../docs/invariants.md)
//! binds the load rather than the pose. Nothing here returns an error and
//! nothing here panics.
//!
//! # Nothing here allocates, resolves a name, or searches
//!
//! The influence each point takes was derived at install, the order is a list
//! built there, every chain's posed frames are written into a buffer sized
//! there, and the geometry written is the pose's own. There is no division in
//! this module and no search: that is the whole of what deriving at install
//! bought (`docs/concerns/performance.md`, *The frame loop*).

use crate::counters::Counters;
use crate::influence::{Beneath, CageInfluence, ChainInfluence, Influences, ResolvedDeformer};
use crate::pose::{AccumulatedTransform, Pose};
use crate::resolve::{Resolved, ResolvedChain};
use crate::tree::finite_offset;

/// One joint's posed frame: where the walk left it, relative to where it
/// rests.
///
/// **Relative, which is what makes a chain nobody drove contribute exactly
/// zero.** An absolute position would be the rest position recovered by
/// accumulating differences, and `p + (q - p)` is not `q` in `f32`; a
/// displacement that starts at zero and takes `rot(0) * span - span` stays
/// at zero, exactly. `CHN-10` asks for the posed geometry of an undriven
/// oblique chain to equal its rest geometry **exactly**.
///
/// The rotation is held as its sine and cosine rather than as a matrix
/// because what the blend needs is `rotation - identity`, and `cos - 1` is
/// exactly zero at zero while a matrix minus the identity is a subtraction
/// at every point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct JointFrame {
    /// How far this joint has moved from its rest position, in the chain's
    /// own node space.
    displacement: [f32; 2],
    /// The joint's cumulative bend: every angle from the first joint to this
    /// one, summed. A bend is **relative to the previous link**, so the sum
    /// is what an absolute direction would have been and a straight chain is
    /// all zeros whichever way it points.
    sin: f32,
    cos: f32,
    /// What the composed length scale on the link **leaving** this joint
    /// adds to that link's rest length, as a multiple of it — so zero is a
    /// link nobody stretched, and the last joint of a chain carries zero
    /// because it leaves no link.
    ///
    /// Copied out of the composed drive by the walk so that the per-point
    /// blend reads one buffer instead of two.
    stretch: f32,
}

/// A joint that moves nothing: no displacement, no bend, no stretch.
///
/// **Not the derived default**, which would give `cos` a zero and so a
/// quarter turn's worth of `cos - 1` at every point. It is what a buffer is
/// seeded with and what [`walk`] leaves a whole chain at when its own
/// arithmetic leaves `f32`, and in both readings the contribution it makes
/// is exactly zero.
const IDENTITY: JointFrame = JointFrame {
    displacement: [0.0, 0.0],
    sin: 0.0,
    cos: 1.0,
    stretch: 0.0,
};

impl Default for JointFrame {
    fn default() -> JointFrame {
        IDENTITY
    }
}

/// Stage 6: every chain posed once, then every deformer applied to what is
/// beneath it, outermost-last.
pub(crate) fn deforming(
    resolved: &Resolved,
    pose: &mut Pose,
    frames: &mut [JointFrame],
    counters: &mut Counters,
) {
    // **Once per chain per frame, never per point** (`WORK-3`). The walk is
    // a loop over chains and the blend below only reads what it wrote, so
    // the shape of the code is the claim — and `joint_walks` is the
    // assertion.
    for chain in &resolved.chains {
        walk(chain, pose, frames);
        counters.joint_walks += 1;
    }

    for found in &resolved.influence.order {
        let deformer = &resolved.influence.deformers[*found];
        // The deformer's own accumulated transform, which carries a
        // displacement in its node space out into puppet space. Finite on
        // every path, because stage 5 guarantees it.
        let through = pose.transform(deformer.node);
        // **A deformer whose own transform is not invertible is inert**
        // (`DEG-2`, `docs/requirements/deformation.md`): it contributes
        // exactly zero to every point and every origin beneath it, and what
        // sits beneath draws at rest with respect to *this* deformer while
        // every other deformer enclosing it still acts — those are separate
        // entries of this list and this `continue` does not reach them.
        //
        // Zero rather than the projection the singular matrix would give. A
        // collapsed axis maps every displacement onto a line, which is not a
        // deformation of anything: it is the undefined map the requirement
        // names, and a rigger reading it would see art sliding along an
        // invisible rail. The file is not refused — a puppet with one bad
        // transform would then be unopenable, which is the criterion's other
        // wrong build.
        if !through.invertible() {
            continue;
        }
        match &deformer.influences {
            Influences::Cage { columns, points } => {
                cage(pose, deformer, *columns, points, &through, counters);
                cage_origins(pose, deformer, *columns, points, &through);
            }
            Influences::Chain { chain, points } => {
                let Some(chain) = resolved.chains.get(*chain) else {
                    continue;
                };
                let posing = Posing {
                    chain,
                    points,
                    frames,
                    through,
                };
                self::chain(pose, resolved, deformer, &posing, counters);
                chain_origins(pose, deformer, &posing);
            }
        }
    }
}

/// One chain's joints, posed: the walk from its first joint, applying each
/// joint's composed angle and length scale.
///
/// `docs/evaluation.md`, *A chain deformer*. The first joint does not move —
/// a chain hangs from where it was authored — and each link leaves its joint
/// in the rest direction turned by the bends so far and stretched by the
/// scale on that link.
///
/// # When the running displacement leaves `f32`
///
/// **The whole chain poses at rest**, which is the stated row *a deformer
/// whose composed output is non-finite contributes the identity and its
/// content draws undeformed* applied to the quantity this loop accumulates.
/// The alternative the first build took — resetting the running displacement
/// to zero and carrying on — leaves every joint past the overflow placed as
/// though every link before it were at rest, which is a pose no row states
/// and nobody would choose: the art before the overflow has already been
/// flung some `1e36` away, because that is what it takes to overflow a sum of
/// at most a few hundred terms, so what it preserves is unreadable and what
/// it adds is a tear at an arbitrary joint. Resting the chain is finite, is
/// exactly zero rather than nearly it, and is a pose a rigger recognises.
fn walk(chain: &ResolvedChain, pose: &Pose, frames: &mut [JointFrame]) {
    let mut angle = 0.0f32;
    let mut displacement = [0.0f32, 0.0];
    for (at, rest) in chain.rests.iter().enumerate() {
        let drive = pose.joint(chain.at + at);
        // The bend at this joint joins the cumulative one **before** the link
        // leaving it is placed, which is what makes an angle a bend at the
        // joint rather than a bend at the one after it.
        angle += drive.angle;
        let (sin, cos) = if angle.is_finite() {
            angle.sin_cos()
        } else {
            // **A deformer whose composed output is non-finite contributes
            // the identity and its content draws undeformed** (`DEG-3`,
            // `docs/evaluation.md`). An angle sums and is not clamped — a
            // bend of any size is a pose a person can read — so this is where
            // a sum that left `f32` stops.
            (0.0, 1.0)
        };
        // **Finite, strictly positive and inside `[1/64, 64]`**: stage 4
        // clamps the composed scale after composing it
        // ([`crate::composing`]), which is where the rule belongs because the
        // quantity that collapses a link is the product of every binding on
        // the joint. Nothing is re-tested here.
        let scale = drive.length;
        let leaves = chain.rests.len() > at + 1;
        if let Some(frame) = frames.get_mut(chain.at + at) {
            *frame = JointFrame {
                displacement,
                sin,
                cos,
                stretch: if leaves { scale - 1.0 } else { 0.0 },
            };
        }
        let Some(next) = chain.rests.get(at + 1) else {
            break;
        };
        // The link leaving this joint, as its rest span — never as a length
        // and a direction multiplied back together, so that an undriven
        // chain's displacement cancels to exactly zero.
        let span = [next[0] - rest[0], next[1] - rest[1]];
        let turned = [
            (cos * span[0] - sin * span[1]) * scale,
            (sin * span[0] + cos * span[1]) * scale,
        ];
        displacement = [
            displacement[0] + (turned[0] - span[0]),
            displacement[1] + (turned[1] - span[1]),
        ];
        if !displacement[0].is_finite() || !displacement[1].is_finite() {
            rest_chain(chain, frames);
            return;
        }
    }
}

/// Every joint of one chain back at [`IDENTITY`], so the chain contributes
/// exactly zero to everything beneath it.
///
/// A second pass over the chain's own joints and nothing else, taken only on
/// the overflow path — the frame loop's ordinary cost is the one walk
/// `Counters::joint_walks` counts, which this does not move: it is the same
/// walk, abandoned.
fn rest_chain(chain: &ResolvedChain, frames: &mut [JointFrame]) {
    for at in 0..chain.rests.len() {
        if let Some(frame) = frames.get_mut(chain.at + at) {
            *frame = IDENTITY;
        }
    }
}

/// What posing the points beneath one chain needs, gathered once per chain
/// rather than per node and per point.
struct Posing<'a> {
    chain: &'a ResolvedChain,
    points: &'a [Option<ChainInfluence>],
    frames: &'a [JointFrame],
    /// The chain's own accumulated transform, which carries a displacement
    /// in its node space out into puppet space.
    through: AccumulatedTransform,
}

/// One chain, over everything beneath it.
fn chain(
    pose: &mut Pose,
    resolved: &Resolved,
    deformer: &ResolvedDeformer,
    posing: &Posing,
    counters: &mut Counters,
) {
    for run in &deformer.beneath {
        let rest_points = &resolved.rest_vertices
            [resolved.node_spans[run.node.0]..resolved.node_spans[run.node.0 + 1]];
        // The rest transform from this node's own space into the chain's,
        // which is the matrix the derivation located these points with.
        let rest = run.rest;
        let origin = pose.transform(run.node).translation;
        let vertices = pose.vertices_mut(run.node);
        for (at, vertex) in vertices.iter_mut().enumerate() {
            let Some(Some(influence)) = posing.points.get(run.at + at) else {
                continue;
            };
            let Some(point) = rest_points.get(at).map(|point| place(&rest, *point)) else {
                continue;
            };
            let Some(blended) = blend(posing, influence, point) else {
                continue;
            };
            counters.joint_contributions += 2;
            // One **vertex deformed**: this chain contributed to this vertex.
            // Counted here rather than at the top of the loop, because a point
            // the chain derived nothing for takes nothing from it and is work
            // the pass did not do.
            counters.vertices_deformed += 1;
            let moved = posing.through.linear_at(blended);
            let placed = [vertex[0] + moved[0], vertex[1] + moved[1]];
            // **A vertex that overflows falls back to the node's origin**
            // ([`fallback`], `docs/evaluation.md`).
            *vertex = fallback(placed, origin);
        }
    }
}

/// One point's displacement in the chain's own node space: its two bracketing
/// joints' contributions, blended by the **cubic** smoothstep `3t² - 2t³` of
/// the within-link parameter.
///
/// **Two joints and no others**, whatever the chain's length (`CHN-3`), and
/// smooth across a joint because smoothstep's derivative vanishes at both
/// ends of a link. Past either end of the chain the blend is already clamped:
/// the within-link parameter was clamped where it was derived, so art before
/// the first joint reads as zero of the first link and art past the last as
/// one of the last (`CHN-5`).
///
/// `None` where the link the point was derived into is not a link of this
/// chain, which needs a puppet whose chains were laid out against a different
/// tree.
fn blend(posing: &Posing, influence: &ChainInfluence, point: [f32; 2]) -> Option<[f32; 2]> {
    let link = influence.link as usize;
    let from = *posing.chain.rests.get(link)?;
    let to = *posing.chain.rests.get(link + 1)?;
    let first = posing.frames.get(posing.chain.at + link)?;
    let second = posing.frames.get(posing.chain.at + link + 1)?;
    // The link's own rest direction, which is what a driven length stretches
    // along. Both bracketing joints use this link's scale and no other, so
    // scaling one link leaves the points of every other alone except through
    // the walk (`CHN-8`).
    let direction = posing
        .chain
        .directions
        .get(link)
        .copied()
        .unwrap_or([0.0, 0.0]);
    let near = contribution(first, point, from, direction, first.stretch);
    let far = contribution(second, point, to, direction, first.stretch);
    let weight = smoothstep(influence.within);
    Some([
        (1.0 - weight) * near[0] + weight * far[0],
        (1.0 - weight) * near[1] + weight * far[1],
    ])
}

/// The **cubic** smoothstep `3t² - 2t³`, which is what the two bracketing
/// joints are blended by.
///
/// Named in the specification rather than left as *a smooth blend*, because
/// the family has quintic members with the same vanishing end derivatives:
/// they agree at both ends of every link and differ everywhere between, so a
/// criterion sampling only joint positions cannot tell them apart
/// (`CHN-4`). `3t² - 2t³` is `t²(3 - 2t)`.
///
/// Its first derivative vanishes at both ends of a link, which is what makes
/// the blend smooth across a joint rather than creased.
fn smoothstep(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// One of a node's rest points, in the deformer's own node space — the
/// position the derivation located it at, recomputed rather than stored.
fn place(rest: &AccumulatedTransform, point: [f32; 2]) -> [f32; 2] {
    let linear = rest.linear_at(point);
    [
        rest.translation[0] + linear[0],
        rest.translation[1] + linear[1],
    ]
}

/// What one joint's posed frame does to one point, as a displacement in the
/// chain's own node space.
///
/// The joint's own displacement, plus what its bend does to the point's
/// offset from it, plus what the link's length scale does to the along-link
/// part of that offset.
///
/// **Exactly zero for an undriven joint**, which is what a chain nobody
/// touched has to contribute: the displacement starts at zero, `cos - 1` is
/// zero at a zero bend, and the stretch is zero at a scale of one.
fn contribution(
    frame: &JointFrame,
    point: [f32; 2],
    joint: [f32; 2],
    direction: [f32; 2],
    stretch: f32,
) -> [f32; 2] {
    let offset = [point[0] - joint[0], point[1] - joint[1]];
    // The along-link part of the offset, scaled by what the drive adds to
    // the link's length. `direction` is a unit vector derived at install, so
    // this is a dot product and no division.
    let along = (offset[0] * direction[0] + offset[1] * direction[1]) * stretch;
    let added = [along * direction[0], along * direction[1]];
    [
        frame.displacement[0]
            + ((frame.cos - 1.0) * offset[0] - frame.sin * offset[1])
            + (frame.cos * added[0] - frame.sin * added[1]),
        frame.displacement[1]
            + (frame.sin * offset[0] + (frame.cos - 1.0) * offset[1])
            + (frame.sin * added[0] + frame.cos * added[1]),
    ]
}

/// One chain, over the **origins** of every node beneath it.
///
/// The same blend the points beneath take, at the origin's own rest position
/// in the chain's node space, landing in the node's accumulated translation
/// rather than in its geometry ([`Pose::displace_origin`]).
///
/// **The joint-contribution counter does not move here.** `CHN-3` is a claim
/// about how many joints reach one *point of the art* — two, whatever the
/// chain's length — and `NEST-5` reads it as *two for each chain rather than
/// four pooled across both*. A number that also counted node origins would
/// grow with the tree rather than with the blend, and neither criterion would
/// be legible on it.
fn chain_origins(pose: &mut Pose, deformer: &ResolvedDeformer, posing: &Posing) {
    for origin in &deformer.origins {
        let Some(Some(influence)) = posing.points.get(origin.at) else {
            continue;
        };
        let Some(blended) = blend(posing, influence, origin.rest) else {
            continue;
        };
        pose.displace_origin(origin.node, posing.through.linear_at(blended));
    }
}

/// One cage, over the **origins** of every node beneath it.
///
/// The cage half of the same pass: the bilinear reconstruction of the cage's
/// own grid offsets at the coordinates the origin was derived with. A cage
/// reads no position here, which is why this takes no rest point.
fn cage_origins(
    pose: &mut Pose,
    deformer: &ResolvedDeformer,
    columns: u64,
    points: &[Option<CageInfluence>],
    through: &AccumulatedTransform,
) {
    let Ok(columns) = usize::try_from(columns) else {
        return;
    };
    for origin in &deformer.origins {
        let Some(Some(influence)) = points.get(origin.at) else {
            continue;
        };
        // The borrow of the cage's grid ends with the offset it produced, so
        // the displacement below is a write to a different node's entry of a
        // buffer this does not hold.
        let Some(offset) = reconstruct(pose.deformation(deformer.node), columns, influence) else {
            continue;
        };
        pose.displace_origin(origin.node, through.linear_at(offset));
    }
}

/// One cage, over everything beneath it.
fn cage(
    pose: &mut Pose,
    deformer: &ResolvedDeformer,
    columns: u64,
    points: &[Option<CageInfluence>],
    through: &AccumulatedTransform,
    counters: &mut Counters,
) {
    // A grid wide enough to overflow a `usize` cannot be held in memory, and
    // the pass may not panic on a puppet claiming to be one: that cage moves
    // nothing.
    let Ok(columns) = usize::try_from(columns) else {
        return;
    };
    for run in &deformer.beneath {
        displace(pose, deformer, run, columns, points, through, counters);
    }
}

/// One node's points, displaced by one cage.
fn displace(
    pose: &mut Pose,
    deformer: &ResolvedDeformer,
    run: &Beneath,
    columns: usize,
    points: &[Option<CageInfluence>],
    through: &AccumulatedTransform,
    counters: &mut Counters,
) {
    let origin = pose.transform(run.node).translation;
    // The cage's own grid points move by the deformation bindings on it,
    // exactly as a part's vertices do — so what this reads is stage 4's
    // accumulated offsets on the cage's own node.
    let (grid, vertices) = pose.grid_and_geometry(deformer.node, run.node);
    for (at, vertex) in vertices.iter_mut().enumerate() {
        // A point this cage derived nothing for takes nothing from it. Short
        // of a run only for a puppet nothing validated, where the pass
        // contributes nothing rather than panicking.
        let Some(Some(influence)) = points.get(run.at + at) else {
            continue;
        };
        let Some(offset) = reconstruct(grid, columns, influence) else {
            continue;
        };
        // One **vertex deformed**, on the same reading the chain half takes:
        // after the two guards, so the count is of displacements made rather
        // than of points walked past.
        counters.vertices_deformed += 1;
        let moved = through.linear_at(offset);
        let placed = [vertex[0] + moved[0], vertex[1] + moved[1]];
        // **A vertex that overflows falls back to the node's origin**
        // ([`fallback`], `docs/evaluation.md`).
        *vertex = fallback(placed, origin);
    }
}

/// A vertex this stage placed, or the node's **origin** where it overflowed.
///
/// `docs/evaluation.md`, *Nothing non-finite reaches geometry*: **a vertex
/// overflows, it falls back to the node's origin** — the same row the geometry
/// stage already takes ([`crate::tree`]), and the same answer here, because a
/// vertex is a vertex whichever stage wrote it last. `DEG-3` states it as
/// *falls back as a vertex already does*, which is why this is not the
/// *contributes nothing* rule the row above it carries: that row is about a
/// deformer's **offset**, and this one is about a **position**.
///
/// **Finite by construction.** The origin is the node's accumulated
/// translation, which stage 5 guarantees finite and which stage 6 only ever
/// replaces with another finite value ([`Pose::displace_origin`]). It is the
/// origin as this pass has it, so a node an inner deformer already displaced
/// falls back to where that deformer put it rather than to where stage 5 did —
/// the nearer of the two to the pose the frame is building, and finite either
/// way.
///
/// A whole mesh at one point is a pose a person reads as wrong at a glance,
/// which is the choice the table states: a drawing that is visibly broken
/// beats one that cannot be drawn.
fn fallback(placed: [f32; 2], origin: [f32; 2]) -> [f32; 2] {
    if placed[0].is_finite() && placed[1].is_finite() {
        placed
    } else {
        origin
    }
}

/// One point's displacement in the cage's own node space: the bilinear
/// reconstruction of its cell's four grid offsets, at the coordinates derived
/// at install.
///
/// `None` where the cell's four corners are not all in the grid, which needs a
/// deformation buffer shorter than the cage's own point count — a puppet
/// nothing validated, where the point takes nothing rather than an offset read
/// off a neighbour.
fn reconstruct(grid: &[[f32; 2]], columns: usize, influence: &CageInfluence) -> Option<[f32; 2]> {
    let corner = usize::try_from(influence.corner(columns as u64)).ok()?;
    // The cell's other three corners: one further along axis zero, one row
    // further along axis one, and both. The trap this names is that a cage's
    // axes are `[columns, rows]` and its stored resolution names them the
    // other way round, which is why the index comes off `corner` rather than
    // being rebuilt here.
    let offsets = [
        *grid.get(corner)?,
        *grid.get(corner + 1)?,
        *grid.get(corner + columns)?,
        *grid.get(corner + columns + 1)?,
    ];
    let [u, v] = influence.coordinates;
    let weights = [(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v];
    let mut reconstructed = [0.0f32; 2];
    for (offset, weight) in offsets.iter().zip(weights) {
        // A non-finite offset contributes nothing, which is what
        // `docs/evaluation.md` section 4 means by a contribution that changes
        // nothing — and what keeps one overflowing grid point from taking the
        // whole cell with it.
        reconstructed[0] += weight * finite_offset(offset[0]);
        reconstructed[1] += weight * finite_offset(offset[1]);
    }
    Some(reconstructed)
}

#[cfg(test)]
mod tests {
    use rigel_format::{
        Axis, AxisPolarity, Binding, BindingKind, BindingValues, Cage, CompositionMode, Extensions,
        Id, JointDrive, Keypoint, Mesh, Node, NodeBody, Parameter, Part, Preserved, Puppet,
        TextureFlip, Transform,
    };

    use rigel_workload::rng::Rng;

    use super::*;
    use crate::handle::NodeHandle;
    use crate::{composing, tree};

    /// The one parameter every fixture here drives, with two keypoints: the
    /// neutral one at zero, where every binding stores nothing, and one at
    /// one, where it stores the case's whole deformation. Driving it to one
    /// therefore reads the stored values exactly, so a hand-derived
    /// expectation is arithmetic on them and not on an interpolation.
    const PARAMETER: u64 = 20;

    fn node(id: u64, parent: u64, body: NodeBody) -> Node {
        Node {
            id: Id(id),
            parent: if parent == 0 { Id::NONE } else { Id(parent) },
            name: String::new(),
            transform: Transform {
                translation: [0.0, 0.0],
                rotation: 0.0,
                scale: [1.0, 1.0],
            },
            body,
            extensions: Extensions::default(),
        }
    }

    fn cage(id: u64, parent: u64, rows: u64, columns: u64, extent: [f64; 2]) -> Node {
        node(
            id,
            parent,
            NodeBody::Cage(Cage {
                rows,
                columns,
                extent,
            }),
        )
    }

    fn part(id: u64, parent: u64, vertices: Vec<[f64; 2]>) -> Node {
        let uvs = vec![[0.0, 0.0]; vertices.len()];
        node(
            id,
            parent,
            NodeBody::Part(Part {
                mesh: Mesh {
                    vertices,
                    uvs,
                    triangles: Vec::new(),
                },
                texture: Id(TEXTURE),
                texture_flip: TextureFlip::default(),
                opacity: rigel_format::DEFAULT_OPACITY,
                blend_mode: rigel_format::BlendMode::Normal,
                masks: Vec::new(),
                provenance: None,
            }),
        )
    }

    /// A `deformation` binding on a cage: no offset at the neutral keypoint
    /// and the stated offsets at the far one.
    fn deformation(id: u64, target: u64, grid: [u64; 2], offsets: Vec<[f64; 2]>) -> Binding {
        let rest = vec![[0.0, 0.0]; offsets.len()];
        Binding {
            id: Id(id),
            kind: BindingKind::Deformation,
            parameter: Id(PARAMETER),
            target: Id(target),
            values: BindingValues::Deformation(vec![rest, offsets]),
            stale: false,
            grid: Some(grid),
        }
    }

    /// The texture every part here references.
    ///
    /// Carried so that a fixture built in this module is a **file**: the
    /// validator refuses a part naming a texture the puppet does not hold, and
    /// `DEG-2` and `DEG-4` both say what they say about a file that validates.
    /// The payload is empty, which a texture record may be — nothing in stage
    /// 6 reads a pixel.
    const TEXTURE: u64 = 900;

    fn puppet(nodes: Vec<Node>, bindings: Vec<Binding>) -> Puppet {
        let root = nodes[0].id;
        Puppet {
            // Distinct from every node identifier below, because an identifier
            // is unique across the whole puppet and the puppet is an entity
            // like any other.
            id: Id(999),
            name: String::from("deforming"),
            high_water_mark: 1_000,
            root,
            gravity: 1.0,
            composition_mode: CompositionMode::Sum,
            declared_version: None,
            nodes,
            parameters: vec![Parameter {
                id: Id(PARAMETER),
                name: String::from("bend"),
                axes: vec![Axis {
                    range: [0.0, 1.0],
                    polarity: AxisPolarity::Unipolar,
                }],
                keypoints: vec![
                    Keypoint {
                        id: Id(200),
                        position: vec![0.0],
                        neutral: true,
                    },
                    Keypoint {
                        id: Id(201),
                        position: vec![1.0],
                        neutral: false,
                    },
                ],
                order: None,
                mappable: false,
            }],
            bindings,
            animations: Vec::new(),
            channel_mappings: Vec::new(),
            textures: vec![rigel_format::TextureRecord {
                id: Id(TEXTURE),
                name: String::from("art"),
                authored_size: [4, 4],
                crop: [0, 0, 4, 4],
                payload: Vec::new(),
            }],
            extensions: Extensions::default(),
            preserved: Preserved::default(),
        }
    }

    /// One whole pass over a puppet with the parameter held at a stated
    /// value: stages 3 and 4, then 5, then the geometry, then stage 6.
    ///
    /// The counters come back with it because what stage 6 costs is asserted
    /// on them rather than on the geometry — a build that blends the wrong
    /// joints, or walks a chain per point, produces the same numbers on a
    /// short chain.
    fn evaluate(puppet: &Puppet, held: f32) -> (Resolved, Pose, Counters) {
        let resolved = Resolved::of(puppet).0;
        let mut pose = Pose::at_rest(&resolved);
        let parameter = resolved
            .parameter(Id(PARAMETER))
            .expect("the parameter resolves");
        pose.parameter_mut(parameter)[0] = held;
        let mut counters = Counters::default();
        composing::composing(puppet, &resolved, &mut pose, &mut counters);
        tree::tree_transform(&resolved, &mut pose);
        tree::geometry(&resolved, &mut pose);
        let mut frames = vec![JointFrame::default(); resolved.joints];
        deforming(&resolved, &mut pose, &mut frames, &mut counters);
        (resolved, pose, counters)
    }

    fn handle(resolved: &Resolved, id: u64) -> NodeHandle {
        resolved.node(Id(id)).expect("the node resolves")
    }

    fn geometry(resolved: &Resolved, pose: &Pose, id: u64) -> Vec<[f32; 2]> {
        pose.vertices(handle(resolved, id)).to_vec()
    }

    const CAGE: u64 = 1;
    const PART: u64 = 2;

    /// One cell, two units on each axis and centred on the origin, so a grid
    /// position is at `±1` and a bilinear coordinate is the point's own
    /// position taken from the first one and halved.
    ///
    /// The deformed grid moves **one corner** — the one at `[1, 1]`, which is
    /// the last in row-major order — so each point's displacement is that
    /// corner's bilinear weight times `[4, 8]` and nothing else. The weights
    /// at the vertices below are round fractions, derived by hand.
    fn one_cell(vertices: Vec<[f64; 2]>) -> Puppet {
        puppet(
            vec![cage(CAGE, 0, 2, 2, [2.0, 2.0]), part(PART, CAGE, vertices)],
            vec![deformation(
                300,
                CAGE,
                [2, 2],
                vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [4.0, 8.0]],
            )],
        )
    }

    /// **`CAGE-2`, hand-derived.** Each vertex is displaced by the moved
    /// corner's bilinear weight times its displacement, and by nothing else.
    ///
    /// The weights, from the coordinates the derivation gives — `u` and `v`
    /// are the position taken from `-1` and halved, and the corner's weight
    /// is `u * v`:
    ///
    /// | Vertex | `u`, `v` | Weight |
    /// |---|---|---|
    /// | `[-1, -1]` | 0, 0 | 0 |
    /// | `[0, 0]` | ½, ½ | ¼ |
    /// | `[0, 1]` | ½, 1 | ½ |
    /// | `[-0.5, 0]` | ¼, ½ | ⅛ |
    /// | `[1, 1]` | 1, 1 | 1 |
    ///
    /// A nearest-corner, inverse-distance or mean reconstruction agrees with
    /// bilinear at the corners and at the centre; `[0, 1]` and `[-0.5, 0]`
    /// are where they part.
    #[test]
    fn each_vertex_takes_the_hand_derived_bilinear_weight_of_the_moved_corner() {
        let subject = one_cell(vec![
            [-1.0, -1.0],
            [0.0, 0.0],
            [0.0, 1.0],
            [-0.5, 0.0],
            [1.0, 1.0],
        ]);
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        assert_eq!(
            geometry(&resolved, &pose, PART),
            [
                [-1.0, -1.0],
                [0.25 * 4.0, 0.25 * 8.0],
                [0.0 + 0.5 * 4.0, 1.0 + 0.5 * 8.0],
                [-0.5 + 0.125 * 4.0, 0.0 + 0.125 * 8.0],
                [1.0 + 4.0, 1.0 + 8.0],
            ],
            "a vertex beneath the cage is not its rest position plus the moved \
             corner's bilinear weight times that corner's displacement"
        );
    }

    /// **`CNT-7`, hand-derived: *vertices deformed*.** One per vertex per
    /// enclosing deformer that contributed to it.
    ///
    /// The fixture is one cage over one part of five vertices, so the figure
    /// is **five** — derived from `docs/runtime.md`'s definition and from the
    /// fixture, not recorded from a run. It does **not** move with the number
    /// of grid points the cage carries, and it counts no node origin: the
    /// part's own origin passes through the cage's map too, and that is
    /// [`Counters::origin_derivations`]' subject rather than this one.
    #[test]
    fn vertices_deformed_is_one_per_vertex_per_enclosing_deformer() {
        let subject = one_cell(vec![
            [-1.0, -1.0],
            [0.0, 0.0],
            [0.0, 1.0],
            [-0.5, 0.0],
            [1.0, 1.0],
        ]);
        let (_, _, counters) = evaluate(&subject, 1.0);
        assert_eq!(
            counters.vertices_deformed, 5,
            "one cage over a part of five vertices displaces five vertices"
        );
    }

    /// **`CNT-3`: *vertices deformed* moves with the vertices beneath
    /// deformers and not with what encloses nothing.**
    ///
    /// A deformer whose own transform is not invertible is inert (`DEG-2`) and
    /// contributes exactly zero to everything beneath it — so it displaces
    /// nothing, and a counter wired to the **tree** rather than to the work
    /// would report five all the same.
    #[test]
    fn an_inert_deformer_deforms_no_vertices() {
        let mut subject = one_cell(vec![
            [-1.0, -1.0],
            [0.0, 0.0],
            [0.0, 1.0],
            [-0.5, 0.0],
            [1.0, 1.0],
        ]);
        // A collapsed axis on the cage's own transform, which is what makes it
        // inert. The file is still one a validator accepts.
        subject.nodes[0].transform.scale = [0.0, 1.0];
        let (_, _, counters) = evaluate(&subject, 1.0);
        assert_eq!(
            counters.vertices_deformed, 0,
            "an inert deformer displaces nothing, and the counter follows the work"
        );
    }

    /// **`DEF-6`.** A cage nobody deformed contributes **exactly** zero to
    /// every point beneath it, at every parameter value and **including the
    /// points outside its extent**, where the identity map extrapolates to
    /// the identity.
    ///
    /// Exactly, not nearly: the reconstruction is of the grid's offsets, so
    /// zero offsets reconstruct to zero. Taking the difference of a
    /// reconstructed position and the rest position instead would leave a
    /// rounding residue here, and a cage used only to group art would move it.
    #[test]
    fn a_cage_nobody_deformed_contributes_exactly_zero_inside_and_outside() {
        let vertices = vec![
            [0.3, -0.7],
            [1.0, 1.0],
            [9.0, -11.0],
            [-1.0e6, 7.5],
            [0.1, 0.2],
        ];
        let subject = puppet(
            vec![
                cage(CAGE, 0, 3, 4, [2.0, 3.0]),
                part(PART, CAGE, vertices.clone()),
            ],
            Vec::new(),
        );
        let rest: Vec<[f32; 2]> = vertices
            .iter()
            .map(|[x, y]| [*x as f32, *y as f32])
            .collect();
        for held in [0.0, 0.5, 1.0] {
            let (resolved, pose, _) = evaluate(&subject, held);
            assert_eq!(
                geometry(&resolved, &pose, PART),
                rest,
                "an undeformed cage moved what is beneath it at {held}"
            );
        }
    }

    /// **`DEF-6` at the far end of what a file may store.** A tiny cell and
    /// a distant vertex put the bilinear coordinate past `f32`'s range, and
    /// a coordinate that saturated to infinity is not a coordinate: the
    /// weights it makes are infinite, `∞ × 0` is `NaN`, and the vertex falls
    /// onto the node's origin — **an undeformed cage moving its art**, which
    /// `DEF-6` says is exactly zero.
    ///
    /// Nothing here is degenerate by any rule. `cage-extent-positive` wants
    /// a finite positive extent and `1e-30` is an ordinary `f32`, so the
    /// file validates and the coordinate `1e10 / 1e-30` is finite in the
    /// `f64` the division happens in. The row that catches it is *a rest
    /// point that is not finite takes nothing, and its neighbours are
    /// unaffected*, applied to the **narrowed** coordinate rather than to
    /// the wide one.
    #[test]
    fn a_coordinate_that_saturates_when_narrowed_leaves_the_art_where_it_was() {
        const FAR: f64 = 1.0e10;
        let subject = puppet(
            vec![
                cage(CAGE, 0, 2, 2, [1.0e-30, 1.0e-30]),
                part(PART, CAGE, vec![[FAR, 0.0], [0.0, 0.0]]),
            ],
            Vec::new(),
        );
        assert!(
            rigel_format::validate(&subject).is_ok(),
            "the fixture is not a file a load would accept, so it provokes this \
             from somewhere a file cannot reach"
        );
        for held in [0.0, 1.0] {
            let (resolved, pose, _) = evaluate(&subject, held);
            assert_eq!(
                geometry(&resolved, &pose, PART),
                vec![[FAR as f32, 0.0], [0.0, 0.0]],
                "an undeformed cage moved what is beneath it at {held}"
            );
        }
    }

    /// **`CAGE-4`.** Outside the cage the cell index is clamped and the
    /// coordinates are not, so the map is **linear extrapolation** from the
    /// nearest edge cell.
    ///
    /// Along the ray `v = 1` the offset is linear in `u` — zero at the corner
    /// at `u = 0` and `[4, 8]` at the one at `u = 1` — so the three samples
    /// at `u = 1`, `1.5` and `2` are an arithmetic progression. That fails
    /// both wrong builds at once: clamping the coordinates pins all three to
    /// `[4, 8]`, and a reconstruction that is not continuous at the boundary
    /// breaks the progression at its first step.
    #[test]
    fn outside_the_cage_the_reconstruction_is_linear_extrapolation() {
        let subject = one_cell(vec![[1.0, 1.0], [2.0, 1.0], [3.0, 1.0]]);
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        let placed = geometry(&resolved, &pose, PART);
        assert_eq!(
            placed,
            [
                [1.0 + 4.0, 1.0 + 8.0],
                [2.0 + 6.0, 1.0 + 12.0],
                [3.0 + 8.0, 1.0 + 16.0]
            ],
            "a point beyond the extent is not the edge cell's linear extrapolation"
        );
        // Not pinned: the whole failure the row names is a build that clamps
        // the coordinates too, which puts all three at the boundary's own
        // displacement and tears the art exactly there.
        assert!(
            placed[2][1] - placed[1][1] > 0.0 && placed[1][1] - placed[0][1] > 0.0,
            "the points outside the extent are pinned to it: {placed:?}"
        );
    }

    /// **`CAGE-3`.** A point on a cell boundary reconstructs identically from
    /// either of the two cells that meet there, so cell attribution cannot
    /// tear the art along a grid line.
    ///
    /// Asserted on the reconstruction itself, with a grid whose offsets are
    /// **not affine across the grid** — the two cells on each axis carry
    /// unrelated offsets, so a build reading a boundary point from one cell's
    /// interior weights gives two different answers.
    #[test]
    fn a_point_on_a_cell_boundary_reconstructs_the_same_from_either_cell() {
        // Three by three, so there are two cells on each axis and an interior
        // grid line between them. Row-major, so index `row * 3 + column`.
        let grid = [
            [0.0, 0.0],
            [1.0, -2.0],
            [7.0, 3.0],
            [-4.0, 5.0],
            [2.0, 2.0],
            [-1.0, 0.5],
            [6.0, -6.0],
            [0.25, 8.0],
            [3.0, -3.0],
        ];
        for within in [0.0, 0.25, 0.5, 1.0] {
            let left = reconstruct(
                &grid,
                3,
                &CageInfluence {
                    cell: [0, 0],
                    coordinates: [1.0, within],
                },
            )
            .expect("the cell is in the grid");
            let right = reconstruct(
                &grid,
                3,
                &CageInfluence {
                    cell: [1, 0],
                    coordinates: [0.0, within],
                },
            )
            .expect("the cell is in the grid");
            assert_eq!(
                left, right,
                "a point on the interior grid line at {within} reconstructs differently \
                 from the two cells meeting there"
            );
        }
    }

    /// A cage's contribution is a displacement **in its own node space**, so
    /// the cage's own accumulated transform carries it into the frame — its
    /// linear part alone, a displacement taking no translation.
    ///
    /// The cage is turned a quarter and scaled, so a build adding the
    /// contribution in puppet space lands the vertex somewhere else entirely
    /// rather than slightly wrong.
    #[test]
    fn a_contribution_is_carried_into_the_frame_by_the_cages_own_transform() {
        let mut subject = one_cell(vec![[0.0, 0.0]]);
        subject.nodes[0].transform.rotation = std::f64::consts::FRAC_PI_2;
        subject.nodes[0].transform.scale = [2.0, 2.0];
        subject.nodes[0].transform.translation = [10.0, -10.0];
        let (resolved, pose, _) = evaluate(&subject, 1.0);

        // The contribution in the cage's own space is a quarter of `[4, 8]`.
        // A quarter turn takes `[x, y]` to `[-y, x]` and the scale doubles
        // it, so the displacement is `[-2 * 2, 2 * 1]`... derived by hand
        // from the cage's own transform rather than from this module.
        let placed = geometry(&resolved, &pose, PART)[0];
        let expected = [10.0 - 2.0 * 2.0, -10.0 + 2.0 * 1.0];
        assert!(
            (placed[0] - expected[0]).abs() < 1e-5 && (placed[1] - expected[1]).abs() < 1e-5,
            "the contribution is at {placed:?} and not the hand-derived {expected:?}"
        );
    }

    /// **The cage half of `NEST-1` and `NEST-3`.** Two nested cages each
    /// contribute at the point's **rest** coordinates and the contributions
    /// sum; the inner one's displacement does not relocate the point for the
    /// outer one.
    ///
    /// The inner cage moves the point by a quarter of `[4, 8]`, which is far
    /// enough across the outer cage that a build carrying the point through
    /// the inner deformer and re-deriving its cell would read a different
    /// weight from the outer one. The outer cage's weight here is the one at
    /// the point's rest position, derived by hand.
    #[test]
    fn nested_cages_each_contribute_at_the_points_rest_coordinates_and_sum() {
        const OUTER: u64 = 1;
        const INNER: u64 = 2;
        const UNDER: u64 = 3;
        // The outer cage is eight units across — grid positions at `±4` — so
        // the point at the origin sits at `u = v = ½` of its one cell; the
        // inner is two units across and the point sits at `u = v = ½` of
        // that too.
        let subject = puppet(
            vec![
                cage(OUTER, 0, 2, 2, [8.0, 8.0]),
                cage(INNER, OUTER, 2, 2, [2.0, 2.0]),
                part(UNDER, INNER, vec![[0.0, 0.0]]),
            ],
            vec![
                deformation(
                    300,
                    OUTER,
                    [2, 2],
                    vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [16.0, 0.0]],
                ),
                deformation(
                    301,
                    INNER,
                    [2, 2],
                    vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [4.0, 8.0]],
                ),
            ],
        );
        let (resolved, pose, _) = evaluate(&subject, 1.0);

        // The inner cage's quarter of `[4, 8]` plus the outer cage's quarter
        // of `[16, 0]`, both at the point's own rest position.
        assert_eq!(
            geometry(&resolved, &pose, UNDER),
            [[1.0 + 4.0, 2.0 + 0.0]],
            "a point beneath two cages did not take the sum of two rest-derived \
             contributions"
        );

        // And the outer cage reaches the inner cage's **own grid points**,
        // which are geometry like any other: the inner cage's top-right
        // corner sits at `[1, 1]`, which is `u = v = 5/8` of the outer cell,
        // so it takes `25/64` of `[16, 0]` — plus the offset the binding on
        // the inner cage put on it.
        let grid = geometry(&resolved, &pose, INNER);
        let expected = [1.0 + 4.0 + 16.0 * 0.625 * 0.625, 1.0 + 8.0];
        assert!(
            (grid[3][0] - expected[0]).abs() < 1e-5 && (grid[3][1] - expected[1]).abs() < 1e-5,
            "the inner cage's own grid point is at {:?} and not {expected:?}",
            grid[3]
        );
    }

    /// **The order of the sum is fixed by the data** (`NEST-3`): a point
    /// beneath nested deformers sums **outermost-last**, and the fixture's
    /// contributions differ by grouping.
    ///
    /// The three contributions are chosen so that `f32` addition is not
    /// associative over them, which is `DET-4`'s own shape. The point's rest
    /// position is `1`, the innermost cage adds `1e8`, the middle one takes
    /// it away and the outermost adds `1`:
    ///
    /// - innermost first — `1 + 1e8` rounds back to `1e8`, less `1e8` is
    ///   `0`, plus the outermost's `1` is **`1`**;
    /// - root-down — `1 + 1` is `2`, less `1e8` rounds to `-1e8`, plus `1e8`
    ///   is `0`.
    #[test]
    fn nested_contributions_sum_outermost_last() {
        const OUTER: u64 = 1;
        const MIDDLE: u64 = 2;
        const INNER: u64 = 3;
        const UNDER: u64 = 4;
        // One corner carries the whole value and the point sits on it, so
        // each cage's contribution is that corner's offset exactly and the
        // sum is of three stored numbers.
        let corner = |value: f64| vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [value, 0.0]];
        let subject = puppet(
            vec![
                cage(OUTER, 0, 2, 2, [2.0, 2.0]),
                cage(MIDDLE, OUTER, 2, 2, [2.0, 2.0]),
                cage(INNER, MIDDLE, 2, 2, [2.0, 2.0]),
                part(UNDER, INNER, vec![[1.0, 1.0]]),
            ],
            vec![
                deformation(300, OUTER, [2, 2], corner(1.0)),
                deformation(301, MIDDLE, [2, 2], corner(-1.0e8)),
                deformation(302, INNER, [2, 2], corner(1.0e8)),
            ],
        );
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        assert_eq!(
            geometry(&resolved, &pose, UNDER)[0][0],
            1.0,
            "the nested sum was not taken outermost-last"
        );
    }

    /// A cage with no cell to locate a point in derives nothing, so it
    /// contributes nothing — and the points beneath it are still placed.
    #[test]
    fn a_cage_with_no_cell_contributes_nothing() {
        let subject = puppet(
            vec![
                cage(CAGE, 0, 1, 1, [2.0, 2.0]),
                part(PART, CAGE, vec![[0.5, 0.5]]),
            ],
            vec![deformation(300, CAGE, [1, 1], vec![[4.0, 8.0]])],
        );
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        assert_eq!(geometry(&resolved, &pose, PART), [[0.5, 0.5]]);
    }

    /// A grid offset that overflows contributes nothing, and does not take
    /// the rest of its cell with it: the point still lands somewhere finite.
    ///
    /// [I2](../../../docs/invariants.md) is the cliff — a `NaN` reaching the
    /// render surface is what it forbids on every path.
    #[test]
    fn a_non_finite_grid_offset_contributes_nothing() {
        let subject = one_cell(vec![[0.0, 0.0]]);
        let resolved = Resolved::of(&subject).0;
        let mut pose = Pose::at_rest(&resolved);
        pose.deformation_mut(handle(&resolved, CAGE))[3] = [f32::NAN, f32::INFINITY];
        pose.deformation_mut(handle(&resolved, CAGE))[1] = [8.0, 0.0];
        tree::tree_transform(&resolved, &mut pose);
        tree::geometry(&resolved, &mut pose);
        let mut frames = vec![JointFrame::default(); resolved.joints];
        deforming(&resolved, &mut pose, &mut frames, &mut Counters::default());
        assert_eq!(
            geometry(&resolved, &pose, PART),
            [[0.25 * 8.0, 0.0]],
            "a non-finite grid offset reached geometry, or took its cell with it"
        );
    }

    /// **`CAGE-9`.** A part meshed as a four-vertex quad **bends**, which is
    /// the whole case a cage exists for: an audience that cuts art into
    /// simple repeated shapes.
    ///
    /// The four corners take four different displacements, and the quad is
    /// no longer a parallelogram afterwards — `v00 + v11` no longer equals
    /// `v10 + v01`. One affine map preserves that relation whatever else it
    /// does, so a model able to apply only one map to a part fails here
    /// however it is written. The bilinear map's cross term is what breaks
    /// it, and the cross term is `o00 - o10 - o01 + o11` of the cell's own
    /// offsets.
    ///
    /// Structural rather than a value: `CAGE-2` above already pins the
    /// reconstruction to a hand-derived number, and what this row is about
    /// is the shape of the result.
    #[test]
    fn a_four_vertex_quad_bends_rather_than_shears() {
        // One cell, four units across, so the quad sits inside it at
        // `u` of ¼ and ¾ and `v` of ¼ and ⅞ — deliberately not symmetric
        // about the cell's centre, or the four weights pair off and the
        // parallelogram survives a map that is not affine.
        let subject = puppet(
            vec![
                cage(CAGE, 0, 2, 2, [4.0, 4.0]),
                part(
                    PART,
                    CAGE,
                    vec![[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.5], [1.0, 1.5]],
                ),
            ],
            vec![deformation(
                300,
                CAGE,
                [2, 2],
                vec![[0.0, 0.0], [1.0, -1.0], [-2.0, 0.0], [4.0, 8.0]],
            )],
        );
        let rest = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.5], [1.0, 1.5]];
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        let corners = geometry(&resolved, &pose, PART);

        let moved: Vec<[f32; 2]> = corners
            .iter()
            .zip(rest)
            .map(|(placed, rest): (&[f32; 2], [f32; 2])| [placed[0] - rest[0], placed[1] - rest[1]])
            .collect();
        for (at, displacement) in moved.iter().enumerate() {
            for other in &moved[at + 1..] {
                assert_ne!(
                    displacement, other,
                    "two of the quad's corners took the same displacement: {moved:?}"
                );
            }
        }
        let diagonal = [
            corners[0][0] + corners[3][0] - corners[1][0] - corners[2][0],
            corners[0][1] + corners[3][1] - corners[1][1] - corners[2][1],
        ];
        assert!(
            diagonal[0].abs() + diagonal[1].abs() > 1e-3,
            "the quad stayed a parallelogram, so it sheared rather than bent: {corners:?}"
        );
    }

    /// **The evaluated half of `CAGE-8`.** A cage holds its own grid and does
    /// not expose what is beneath it, so **reordering its children leaves
    /// the evaluated geometry identical**.
    ///
    /// The wrong build indexes offsets by position in a concatenation
    /// derived from the tree, which re-permutes every offset onto a
    /// different vertex the moment two children swap — and nothing in the
    /// file changes.
    #[test]
    fn reordering_a_cages_children_leaves_the_evaluated_geometry_identical() {
        const FIRST: u64 = 2;
        const SECOND: u64 = 3;
        let built = |reversed: bool| {
            let mut children = vec![
                part(FIRST, CAGE, vec![[0.0, 0.0], [0.5, -0.25]]),
                part(SECOND, CAGE, vec![[-0.5, 0.75], [1.0, 1.0]]),
            ];
            if reversed {
                children.reverse();
            }
            let mut nodes = vec![cage(CAGE, 0, 2, 2, [2.0, 2.0])];
            nodes.extend(children);
            puppet(
                nodes,
                vec![deformation(
                    300,
                    CAGE,
                    [2, 2],
                    vec![[1.0, 0.0], [0.0, 2.0], [-3.0, 0.0], [4.0, 8.0]],
                )],
            )
        };
        let (stored, stored_pose, _) = evaluate(&built(false), 1.0);
        let (reversed, reversed_pose, _) = evaluate(&built(true), 1.0);
        for id in [FIRST, SECOND] {
            assert_eq!(
                geometry(&stored, &stored_pose, id),
                geometry(&reversed, &reversed_pose, id),
                "reordering the cage's children moved the points of node {id}"
            );
        }
    }

    // ------------------------------------------------- a chain deformer

    const CHAIN: u64 = 1;
    const FIRST_JOINT: u64 = 500;

    /// A chain deformer whose joints sit at the stated rest positions, in
    /// the stored order — which is the polyline and is never sorted.
    fn chain_node(id: u64, parent: u64, joints: &[[f64; 2]]) -> Node {
        node(
            id,
            parent,
            NodeBody::ChainDeformer(rigel_format::ChainDeformer {
                joints: joints
                    .iter()
                    .enumerate()
                    .map(|(at, position)| rigel_format::Joint {
                        id: Id(FIRST_JOINT + at as u64),
                        position: *position,
                    })
                    .collect(),
            }),
        )
    }

    /// A `joint` binding: nothing at the neutral keypoint and the stated
    /// bend and length scale at the far one.
    fn joint_binding(id: u64, joint: u64, angle: f64, length: Option<f64>) -> Binding {
        Binding {
            id: Id(id),
            kind: BindingKind::Joint,
            parameter: Id(PARAMETER),
            target: Id(joint),
            values: BindingValues::Joint(vec![
                JointDrive {
                    angle: 0.0,
                    length: length.map(|_| 1.0),
                },
                JointDrive { angle, length },
            ]),
            stale: false,
            grid: None,
        }
    }

    /// A straight chain of three joints ten units apart along the x axis,
    /// over a part whose vertices are placed by the case. The fixture every
    /// chain expectation below is worked out by hand on.
    fn straight(vertices: Vec<[f64; 2]>, bindings: Vec<Binding>) -> Puppet {
        puppet(
            vec![
                chain_node(CHAIN, 0, &[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]),
                part(PART, CHAIN, vertices),
            ],
            bindings,
        )
    }

    const QUARTER_TURN: f64 = std::f64::consts::FRAC_PI_2;

    fn close(was: [f32; 2], wanted: [f32; 2]) -> bool {
        (was[0] - wanted[0]).abs() < 1e-4 && (was[1] - wanted[1]).abs() < 1e-4
    }

    /// **`CHN-10`.** An angle is a bend **at a joint**, not a direction in
    /// the puppet: an oblique chain with every angle at zero poses to its
    /// rest geometry **exactly**, and the bend a driven joint produces is
    /// that angle between the two links meeting at it whatever direction the
    /// chain points.
    ///
    /// Exactly, not nearly — which is why a joint's posed frame is held as a
    /// displacement from its rest position rather than as a position. The
    /// absolute form recovers a rest position by accumulating differences,
    /// and `p + (q - p)` is not `q` in `f32`.
    #[test]
    fn an_oblique_chain_at_zero_poses_to_its_rest_geometry_exactly() {
        // Three-four-five links, so the chain runs in no axis direction.
        let oblique = |bindings: Vec<Binding>| {
            puppet(
                vec![
                    chain_node(CHAIN, 0, &[[0.0, 0.0], [3.0, 4.0], [6.0, 8.0]]),
                    part(PART, CHAIN, vec![[0.0, 0.0], [1.5, 2.0], [6.0, 8.0]]),
                ],
                bindings,
            )
        };
        let (resolved, pose, _) = evaluate(&oblique(Vec::new()), 1.0);
        assert_eq!(
            geometry(&resolved, &pose, PART),
            [[0.0, 0.0], [1.5, 2.0], [6.0, 8.0]],
            "an undriven oblique chain bent its own art"
        );

        // The chain node's **own** transform moves the art and composes no
        // angle: a rotation of the node is not a bend at a joint.
        let mut turned = oblique(Vec::new());
        turned.nodes[0].transform.rotation = QUARTER_TURN;
        let (resolved, pose, _) = evaluate(&turned, 1.0);
        let placed = geometry(&resolved, &pose, PART);
        assert!(
            close(placed[2], [-8.0, 6.0]),
            "the chain node's own rotation did not move the art: {placed:?}"
        );
        for at in 0..3 {
            assert_eq!(
                pose.joint(at).angle,
                0.0,
                "turning the chain node composed an angle at joint {at}"
            );
        }

        // A quarter turn at the middle joint bends the second link by a
        // quarter turn **relative to the first**. The vertex sitting on the
        // last joint therefore lands at that joint's rest position plus the
        // turned link: `[3, 4] + rot(¼)[3, 4]`, which is `[3, 4] + [-4, 3]`.
        let driven = oblique(vec![joint_binding(
            300,
            FIRST_JOINT + 1,
            QUARTER_TURN,
            None,
        )]);
        let (resolved, pose, _) = evaluate(&driven, 1.0);
        let placed = geometry(&resolved, &pose, PART);
        assert!(
            close(placed[2], [-1.0, 7.0]),
            "the bend is not a quarter turn between the two links: {placed:?}"
        );
        assert_eq!(
            placed[0],
            [0.0, 0.0],
            "the joint before the driven one moved"
        );
    }

    /// **`CHN-2`, hand-derived.** A point's displacement is the smoothstep
    /// blend of its two bracketing joints' posed frames at its rest
    /// arc-length fraction.
    ///
    /// The **last** joint is driven a quarter turn and the middle one is
    /// not, so the two joints bracketing the second link have different
    /// posed frames and the blend is visible. The first joint's frame is the
    /// identity and the last joint's rotates about `[20, 0]`, so a point at
    /// fraction `t` of that link takes `w(t)` of
    /// `rot(¼)(p - [20, 0]) - (p - [20, 0])`, which for a point on the axis
    /// at `x` is `w(t) * [20 - x, x - 20]`.
    ///
    /// | `t` | `x` | `w = 3t² - 2t³` | Displacement |
    /// |---|---|---|---|
    /// | ¼ | 12.5 | 0.15625 | `0.15625 * [7.5, -7.5]` |
    /// | ½ | 15 | 0.5 | `0.5 * [5, -5]` |
    /// | ¾ | 17.5 | 0.84375 | `0.84375 * [2.5, -2.5]` |
    ///
    /// The quintic smoothstep gives 0.103516, 0.5 and 0.896484 at the same
    /// three — it agrees at the midpoint and nowhere else, which is why the
    /// quarter and the three-quarter samples are here.
    #[test]
    fn a_points_displacement_is_the_hand_derived_smoothstep_blend() {
        let subject = straight(
            vec![[12.5, 0.0], [15.0, 0.0], [17.5, 0.0]],
            vec![joint_binding(300, FIRST_JOINT + 2, QUARTER_TURN, None)],
        );
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        let placed = geometry(&resolved, &pose, PART);
        let expected = [
            [12.5 + 0.15625 * 7.5, -0.15625 * 7.5],
            [15.0 + 0.5 * 5.0, -0.5 * 5.0],
            [17.5 + 0.84375 * 2.5, -0.84375 * 2.5],
        ];
        for (at, (was, wanted)) in placed.iter().zip(expected).enumerate() {
            assert!(
                close(*was, wanted),
                "vertex {at} is at {was:?} and not the hand-derived {wanted:?}"
            );
        }
    }

    /// **`CHN-4`.** The blend is the **cubic** smoothstep, asserted on the
    /// weight itself.
    ///
    /// Zero at one end of a link and one at the other; the hand-computed
    /// `3t² - 2t³` at the quarter, third and midpoint, which is where the
    /// cubic and the quintic part company; and a first difference that
    /// vanishes at a joint and does not vanish at the midpoint — so a linear
    /// blend, which creases visibly at every joint of a bent strand, fails.
    #[test]
    fn the_blend_is_the_cubic_smoothstep() {
        assert_eq!(smoothstep(0.0), 0.0);
        assert_eq!(smoothstep(1.0), 1.0);
        assert_eq!(smoothstep(0.5), 0.5);
        assert!((smoothstep(0.25) - 0.156_25).abs() < 1e-6);
        assert!((smoothstep(1.0 / 3.0) - 7.0 / 27.0).abs() < 1e-6);
        // The quintic member of the family, which agrees at both ends and at
        // the midpoint of every link.
        let quintic = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        assert!(
            (smoothstep(0.25) - quintic(0.25)).abs() > 0.05,
            "the cubic and the quintic were not told apart at a quarter"
        );

        let step = 1.0e-3;
        let at_joint = smoothstep(step) - smoothstep(0.0);
        let at_middle = smoothstep(0.5 + step) - smoothstep(0.5);
        assert!(
            at_joint < at_middle * 0.01,
            "the first difference does not vanish at a joint: {at_joint} against {at_middle}"
        );
        assert!(
            at_middle > step,
            "the first difference vanishes at the link's midpoint too, so the \
             assertion above cannot fail"
        );
    }

    /// **`CHN-5`.** Past either end the blend is clamped to the nearer end
    /// joint: a strand's root stays pinned and its tip swings **rigidly**.
    ///
    /// Rigidly means pairwise distances preserved. Not bit-for-bit — the
    /// rotation goes through a sine and a cosine — so the assertion is that
    /// they are preserved to a tolerance far below any visible stretch.
    #[test]
    fn past_either_end_the_blend_is_clamped_to_the_nearer_end_joint() {
        let overhang = vec![
            [-5.0, 0.0],
            [-5.0, 3.0],
            [25.0, 0.0],
            [25.0, 3.0],
            [30.0, 0.0],
        ];
        // An interior joint: everything before the first joint is unmoved.
        let subject = straight(
            overhang.clone(),
            vec![joint_binding(300, FIRST_JOINT + 1, QUARTER_TURN, None)],
        );
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        let placed = geometry(&resolved, &pose, PART);
        assert_eq!(
            &placed[..2],
            [[-5.0, 0.0], [-5.0, 3.0]],
            "art before the first joint moved when an interior joint was driven"
        );

        // The last joint: everything past it is moved by that joint's posed
        // frame, rigidly.
        let subject = straight(
            overhang,
            vec![joint_binding(300, FIRST_JOINT + 2, QUARTER_TURN, None)],
        );
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        let placed = geometry(&resolved, &pose, PART);
        let rest = [[25.0f32, 0.0], [25.0, 3.0], [30.0, 0.0]];
        for (at, first) in rest.iter().enumerate() {
            for (other, second) in rest.iter().enumerate().skip(at + 1) {
                let before = (first[0] - second[0]).hypot(first[1] - second[1]);
                let moved = (placed[at + 2][0] - placed[other + 2][0])
                    .hypot(placed[at + 2][1] - placed[other + 2][1]);
                assert!(
                    (before - moved).abs() < 1e-4,
                    "the tip stretched: {before} became {moved}"
                );
            }
        }
        // And it did move: a rigid map that is the identity asserts nothing.
        assert!(
            close(placed[4], [20.0, 10.0]),
            "the tip did not swing by the last joint's quarter turn: {placed:?}"
        );
    }

    /// **`CHN-6`.** Influence varies along the chain and **not across it**:
    /// perpendicular distance from the centre line does not enter the blend.
    ///
    /// Three points of one cross-section, evenly spaced across the strip.
    /// All three take the same blend weight, so the map they take is affine
    /// and the middle one lands exactly between its neighbours — a build
    /// letting perpendicular distance in makes the edges of a strip lag its
    /// middle, and the strand reads as rubber rather than as hair.
    ///
    /// **The width clause of `CHN-6` holds where the two bracketing joints
    /// share a posed frame, and not in general.** Blending two frames that
    /// differ linearly is what `deformation.md` specifies and it shortens:
    /// the blended linear part of two rotations an angle `d` apart is a
    /// rotation scaled by `cos(d/2)`, and that document names the shortening
    /// as the cost it accepts, small because adjacent joints differ by small
    /// angles. So the width here is asserted under a rotation of the chain's
    /// **first** joint, which turns every frame alike and is rigid.
    #[test]
    fn influence_varies_along_the_chain_and_not_across_it() {
        let strip = vec![[15.0, -4.0], [15.0, 0.0], [15.0, 4.0]];
        let bent = straight(
            strip.clone(),
            vec![joint_binding(300, FIRST_JOINT + 2, QUARTER_TURN, None)],
        );
        let (resolved, pose, _) = evaluate(&bent, 1.0);
        let placed = geometry(&resolved, &pose, PART);
        let middle = [
            (placed[0][0] + placed[2][0]) * 0.5,
            (placed[0][1] + placed[2][1]) * 0.5,
        ];
        assert!(
            close(placed[1], middle),
            "the cross-section bent, so the blend read the perpendicular distance: \
             {placed:?} has a middle at {middle:?}"
        );

        // A quarter turn at the **first** joint turns the whole chain about
        // it: both joints bracketing the strip take the same posed frame, so
        // the blend is that one frame and the map is rigid.
        let turned = straight(
            strip,
            vec![joint_binding(300, FIRST_JOINT, QUARTER_TURN, None)],
        );
        let (resolved, pose, _) = evaluate(&turned, 1.0);
        let placed = geometry(&resolved, &pose, PART);
        let width = (placed[0][0] - placed[2][0]).hypot(placed[0][1] - placed[2][1]);
        assert!(
            (width - 8.0).abs() < 1e-3,
            "the strip's width went from 8 to {width} under a rigid turn"
        );
        assert!(
            close(placed[1], [0.0, 15.0]),
            "the strip did not turn with the chain: {placed:?}"
        );
    }

    /// **`CHN-8`.** A driven length re-maps arc-length positions
    /// **proportionally within the link it scales**, so the art stretches
    /// with the link rather than sliding off its end.
    ///
    /// Link zero is scaled by two, so it runs from `[0, 0]` to `[20, 0]`
    /// posed. A point at half of it lands at half of the **scaled** link,
    /// which is `[10, 0]`; the point on the joint that ends it lands on that
    /// joint's new place, `[20, 0]`. A point in link one is displaced by the
    /// whole of the extra length and by nothing else — that is the walk
    /// carrying it, not a second stretch.
    #[test]
    fn a_driven_length_re_maps_positions_within_the_link_it_scales() {
        let subject = straight(
            vec![[5.0, 0.0], [10.0, 0.0], [15.0, 0.0], [2.5, 0.0]],
            vec![joint_binding(300, FIRST_JOINT, 0.0, Some(2.0))],
        );
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        assert_eq!(
            geometry(&resolved, &pose, PART),
            [[10.0, 0.0], [20.0, 0.0], [25.0, 0.0], [5.0, 0.0]],
            "a scaled link did not re-map its own positions proportionally"
        );
    }

    /// **`CHN-3`.** Two joints contribute and no others, whatever the
    /// chain's length — asserted by the counter, because a short chain's
    /// geometry cannot tell a bounded blend from a pooled one.
    ///
    /// And the behavioural half: a point inside a link whose two joints have
    /// identical posed frames lands in the same place although a joint
    /// elsewhere on the chain differs.
    #[test]
    fn two_joints_contribute_and_no_others() {
        let long = |joints: usize| {
            let positions: Vec<[f64; 2]> = (0..joints).map(|at| [at as f64 * 10.0, 0.0]).collect();
            puppet(
                vec![
                    chain_node(CHAIN, 0, &positions),
                    part(PART, CHAIN, vec![[5.0, 1.0], [15.0, -1.0], [25.0, 0.0]]),
                ],
                vec![joint_binding(300, FIRST_JOINT + 1, 0.3, None)],
            )
        };
        for joints in [4, 9] {
            let (_, _, counters) = evaluate(&long(joints), 1.0);
            assert_eq!(
                counters.joint_contributions, 6,
                "a chain of {joints} joints blended more than two per point"
            );
        }

        // The link between joints one and two has the same posed frame at
        // both ends in either case — every angle before it is zero and the
        // one driven joint is beyond it — so its points land identically.
        let pair = |angle: f64| {
            puppet(
                vec![
                    chain_node(
                        CHAIN,
                        0,
                        &[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0], [30.0, 0.0]],
                    ),
                    part(PART, CHAIN, vec![[12.0, 2.0], [18.0, -2.0], [25.0, 0.0]]),
                ],
                vec![joint_binding(300, FIRST_JOINT + 3, angle, None)],
            )
        };
        let (one, one_pose, _) = evaluate(&pair(0.4), 1.0);
        let (two, two_pose, _) = evaluate(&pair(-1.1), 1.0);
        let first = geometry(&one, &one_pose, PART);
        let second = geometry(&two, &two_pose, PART);
        assert_eq!(
            &first[..2],
            &second[..2],
            "the points of a link whose two joints share posed frames moved with a \
             joint that contributes nothing to them"
        );
        assert_ne!(
            first[2], second[2],
            "the point past the driven joint did not move, so the case asserts nothing"
        );
    }

    /// **The chain half of `NEST-1` and `NEST-5`.** Two nested chains sum,
    /// and neither blends the other's joints: the per-point contribution
    /// count is **two for each chain** rather than four pooled across both.
    #[test]
    fn nested_chains_sum_and_neither_blends_the_others_joints() {
        const OUTER: u64 = 1;
        const INNER: u64 = 2;
        const UNDER: u64 = 3;
        let subject = puppet(
            vec![
                chain_node(OUTER, 0, &[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]),
                node(
                    INNER,
                    OUTER,
                    NodeBody::ChainDeformer(rigel_format::ChainDeformer {
                        joints: vec![
                            rigel_format::Joint {
                                id: Id(600),
                                position: [10.0, 0.0],
                            },
                            rigel_format::Joint {
                                id: Id(601),
                                position: [20.0, 0.0],
                            },
                        ],
                    }),
                ),
                part(UNDER, INNER, vec![[15.0, 0.0]]),
            ],
            vec![
                joint_binding(300, FIRST_JOINT + 2, QUARTER_TURN, None),
                joint_binding(301, 601, QUARTER_TURN, None),
            ],
        );
        let (resolved, pose, counters) = evaluate(&subject, 1.0);
        assert_eq!(
            counters.joint_contributions, 4,
            "a point beneath two chains did not take two contributions from each"
        );

        // Each chain's contribution at the point's **rest** position. The
        // outer chain's last joint turns a quarter about `[20, 0]`, and so
        // does the inner one's; the point is at half of each one's last
        // link, so each contributes `w(½) = ½` of `rot(¼)[-5, 0] - [-5, 0]`,
        // which is `½ * [5, -5]`.
        let placed = geometry(&resolved, &pose, UNDER);
        assert!(
            close(placed[0], [15.0 + 2.5 + 2.5, -2.5 - 2.5]),
            "the two chains' contributions did not sum: {placed:?}"
        );
    }

    /// **`WORK-3`.** The joint walk runs **once per chain per frame**, never
    /// once per point.
    ///
    /// The counter rises by the chain count across a frame and does not move
    /// with what is beneath them — the obvious implementation recomputes the
    /// prefix for each point and makes the cost the product of joints and
    /// points.
    #[test]
    fn the_joint_walk_runs_once_per_chain_per_frame() {
        let built = |points: usize| {
            let vertices: Vec<[f64; 2]> = (0..points).map(|at| [at as f64, 1.0]).collect();
            puppet(
                vec![
                    chain_node(CHAIN, 0, &[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]),
                    part(PART, CHAIN, vertices),
                    chain_node(3, CHAIN, &[[0.0, 5.0], [10.0, 5.0]]),
                ],
                vec![joint_binding(300, FIRST_JOINT + 1, 0.2, None)],
            )
        };
        let frame = crate::Timestep::seconds(1.0 / 60.0).expect("a frame is an interval");
        for points in [1, 64] {
            let mut runtime = crate::Runtime::install(built(points));
            // The install poses the rest state, which walks each chain once.
            assert_eq!(runtime.counters().joint_walks, 2);
            for advanced in 1..=4 {
                runtime.advance(frame);
                assert_eq!(
                    runtime.counters().joint_walks,
                    2 * (advanced + 1),
                    "the walk count moved with the {points} points beneath"
                );
            }
        }
    }

    /// A chain nobody drove contributes **exactly** zero to every point
    /// beneath it, including the art hanging past either end.
    #[test]
    fn a_chain_nobody_drove_contributes_exactly_zero() {
        let vertices = vec![
            [-7.0, 2.0],
            [5.0, -1.0],
            [10.0, 0.0],
            [16.5, 3.25],
            [40.0, -9.0],
        ];
        let subject = straight(vertices.clone(), Vec::new());
        let rest: Vec<[f32; 2]> = vertices
            .iter()
            .map(|[x, y]| [*x as f32, *y as f32])
            .collect();
        for held in [0.0, 0.5, 1.0] {
            let (resolved, pose, _) = evaluate(&subject, held);
            assert_eq!(
                geometry(&resolved, &pose, PART),
                rest,
                "an undriven chain moved what is beneath it at {held}"
            );
        }
    }

    /// A chain with no link to measure a position along derives nothing, so
    /// it contributes nothing — and the points beneath it are still placed.
    #[test]
    fn a_chain_with_no_link_contributes_nothing() {
        let subject = puppet(
            vec![
                chain_node(CHAIN, 0, &[[1.0, 1.0]]),
                part(PART, CHAIN, vec![[4.0, 5.0]]),
            ],
            vec![joint_binding(300, FIRST_JOINT, QUARTER_TURN, None)],
        );
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        assert_eq!(geometry(&resolved, &pose, PART), [[4.0, 5.0]]);
    }

    /// A composed angle that overflowed bends nothing, rather than reaching
    /// geometry as a `NaN` ([I2](../../../docs/invariants.md)).
    #[test]
    fn a_non_finite_composed_angle_bends_nothing() {
        let subject = straight(
            vec![[15.0, 0.0]],
            vec![joint_binding(300, FIRST_JOINT + 2, f64::MAX, None)],
        );
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        let placed = geometry(&resolved, &pose, PART);
        assert!(
            placed[0][0].is_finite() && placed[0][1].is_finite(),
            "a non-finite composed angle reached geometry: {placed:?}"
        );
    }

    // ------------------------------- a deformer moves node origins too

    /// A node whose origin is offset from the deformer's centre and whose own
    /// transform rotates, carrying one vertex **at its own origin** so that
    /// the art and the origin are the same point of the map.
    fn rotated_child(id: u64, parent: u64, at: [f64; 2]) -> Node {
        let mut child = part(id, parent, vec![[0.0, 0.0]]);
        child.transform.translation = at;
        child.transform.rotation = QUARTER_TURN;
        child
    }

    /// A node that owns no points, so its origin is the only thing a deformer
    /// above it has to move.
    fn composite(id: u64, parent: u64, at: [f64; 2]) -> Node {
        let mut node = node(
            id,
            parent,
            NodeBody::Composite(rigel_format::Composite::default()),
        );
        node.transform.translation = at;
        node
    }

    /// **`DEF-7`, over both deformer kinds.** A deformer moves **points**,
    /// and a descendant node's own origin is one: its evaluated origin is
    /// displaced by the map at that origin's **rest** position, and the
    /// node's rotation then happens about the displaced origin.
    ///
    /// The two hand-derived displacements:
    ///
    /// | Kind | The origin's rest position | The map there |
    /// |---|---|---|
    /// | Cage | `[0.5, 0.5]`, which is `u = v = ¾` of the one cell | `¾ · ¾` of the moved corner's `[4, 8]`, so `[2.25, 4.5]` |
    /// | Chain | `[15, 0]`, half of the last link | `w(½) = ½` of `rot(¼)[-5, 0] - [-5, 0]`, so `[2.5, -2.5]` |
    ///
    /// Three assertions on each, and the first is the one the **wrong build**
    /// fails: it passes vertices through the map and leaves node origins
    /// behind, so the vertex at the child's own origin lands on the displaced
    /// position while [`Pose::transform`] still reports the rest one — a
    /// rotation nested under a bent cage staying put while the art around it
    /// moves.
    #[test]
    fn a_deformer_displaces_a_descendant_nodes_own_origin() {
        const CHILD: u64 = 2;
        let cases: [(&str, Puppet, [f32; 2], [f32; 2]); 2] = [
            (
                "cage",
                puppet(
                    vec![
                        cage(CAGE, 0, 2, 2, [2.0, 2.0]),
                        rotated_child(CHILD, CAGE, [0.5, 0.5]),
                    ],
                    vec![deformation(
                        300,
                        CAGE,
                        [2, 2],
                        vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [4.0, 8.0]],
                    )],
                ),
                [0.5, 0.5],
                [2.25, 4.5],
            ),
            (
                "chain deformer",
                puppet(
                    vec![
                        chain_node(CHAIN, 0, &[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]),
                        rotated_child(CHILD, CHAIN, [15.0, 0.0]),
                    ],
                    vec![joint_binding(300, FIRST_JOINT + 2, QUARTER_TURN, None)],
                ),
                [15.0, 0.0],
                [2.5, -2.5],
            ),
        ];
        for (kind, subject, rest, by) in cases {
            let (resolved, pose, _) = evaluate(&subject, 1.0);
            let transform = pose.transform(handle(&resolved, CHILD));
            let origin = [rest[0] + by[0], rest[1] + by[1]];
            assert!(
                close(transform.translation, origin),
                "the child's evaluated origin beneath a {kind} is \
                 {:?} and not the hand-derived {origin:?}",
                transform.translation
            );
            // The child's own vertex sits at its own origin, so it is the
            // same point of the map and has to land in the same place.
            assert!(
                close(geometry(&resolved, &pose, CHILD)[0], origin),
                "the art at the child's origin and the origin itself parted \
                 beneath a {kind}"
            );
            // And the rotation happens **about** it: the child's own x axis
            // is a quarter turn from the displaced origin, which is the
            // linear part being untouched.
            let placed = place(&transform, [1.0, 0.0]);
            assert!(
                close(placed, [origin[0], origin[1] + 1.0]),
                "the child's rotation beneath a {kind} is about {placed:?} \
                 rather than about the displaced origin"
            );
        }
    }

    /// An origin takes the map **once**, at its own rest position, and does
    /// not inherit its parent's displacement on top.
    ///
    /// The composite's origin is at `[0.5, 0.5]` of the cage and takes
    /// `¾ · ¾` of the moved corner; the part's own origin sits back at the
    /// cage's centre and takes `½ · ½` of it, which is `[1, 2]`. A build that
    /// displaced origins **before** stage 5 accumulated them would carry the
    /// composite's `[2.25, 4.5]` down as well and land the part at
    /// `[3.25, 6.5]` — a point carried through one deformer twice, which is
    /// what *taken from rest coordinates* refuses.
    #[test]
    fn a_displaced_origin_does_not_cascade_onto_its_children() {
        const MIDDLE: u64 = 2;
        const UNDER: u64 = 3;
        let subject = puppet(
            vec![
                cage(CAGE, 0, 2, 2, [2.0, 2.0]),
                composite(MIDDLE, CAGE, [0.5, 0.5]),
                composite(UNDER, MIDDLE, [-0.5, -0.5]),
            ],
            vec![deformation(
                300,
                CAGE,
                [2, 2],
                vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [4.0, 8.0]],
            )],
        );
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        assert!(
            close(
                pose.transform(handle(&resolved, MIDDLE)).translation,
                [0.5 + 2.25, 0.5 + 4.5]
            ),
            "the composite's own origin was not displaced"
        );
        let under = pose.transform(handle(&resolved, UNDER)).translation;
        assert!(
            close(under, [1.0, 2.0]),
            "the origin beneath it is at {under:?}, which is not the map at \
             its own rest position"
        );
    }

    // -------------------------------------------------------- nesting

    /// **`NEST-1` and `NEST-2` across the two kinds.** A cage over a chain:
    /// each contributes at the point's **rest** coordinates and the
    /// contributions sum, and the outer cage does not follow the art the
    /// inner chain moved across it.
    ///
    /// Hand-derived. The point rests at `[15, 0]`:
    ///
    /// - the chain's last joint turns a quarter about `[20, 0]` and the point
    ///   is at half of that link, so it takes `½` of `rot(¼)[-5, 0] - [-5, 0]`
    ///   — `[2.5, -2.5]`;
    /// - the cage is forty units across, so the point sits at `u = ⅞`,
    ///   `v = ½` of its one cell and takes `⅞ · ½` of the moved corner's
    ///   `[16, 0]` — `[7, 0]`.
    ///
    /// **The relocating build is measurably different and that is the
    /// point:** the chain moves the point to `[17.5, -2.5]`, where the cage's
    /// weight is `0.9375 · 0.4375` and its contribution `[6.5625, 0]`. The
    /// row exists so that a later build "fixing" this fails rather than
    /// silently changing every rig authored against it.
    #[test]
    fn a_cage_over_a_chain_sums_two_rest_derived_contributions() {
        const OUTER: u64 = 1;
        const INNER: u64 = 2;
        const UNDER: u64 = 3;
        let subject = puppet(
            vec![
                cage(OUTER, 0, 2, 2, [40.0, 40.0]),
                chain_node(INNER, OUTER, &[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]),
                part(UNDER, INNER, vec![[15.0, 0.0]]),
            ],
            vec![
                deformation(
                    300,
                    OUTER,
                    [2, 2],
                    vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [16.0, 0.0]],
                ),
                joint_binding(301, FIRST_JOINT + 2, QUARTER_TURN, None),
            ],
        );
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        let placed = geometry(&resolved, &pose, UNDER)[0];
        assert!(
            close(placed, [15.0 + 2.5 + 7.0, -2.5]),
            "a point beneath a cage over a chain is at {placed:?} and not the \
             sum of the two rest-derived contributions"
        );
        // **`NEST-2` as a refusal.** The relocating build is a defensible
        // model and is not this one, so the row asserts that its answer is
        // *not* produced rather than only that ours is: the cage's weight at
        // the moved position is `0.9375 * 0.4375` and its contribution
        // `[6.5625, 0]`, which is nearly half a unit from the answer above.
        assert!(
            !close(placed, [15.0 + 2.5 + 6.5625, -2.5]),
            "the outer cage followed the art the inner chain moved across it"
        );
    }

    /// **`NEST-4`.** No influence is derived in the frame loop, under nesting,
    /// across posing and scrubbing — neither for a point nor for a node
    /// origin.
    ///
    /// Both counters are fixed at install and a difference across
    /// [`crate::Runtime::advance`] is a defect rather than a regression: the
    /// relocating build of `NEST-1` is caught here as a counter rather than as
    /// a value, whatever geometry it happens to produce.
    #[test]
    fn nesting_derives_no_influence_in_the_frame_loop() {
        const OUTER: u64 = 1;
        const MIDDLE: u64 = 2;
        const INNER: u64 = 3;
        const UNDER: u64 = 4;
        let subject = puppet(
            vec![
                cage(OUTER, 0, 2, 2, [40.0, 40.0]),
                cage(MIDDLE, OUTER, 2, 2, [20.0, 20.0]),
                chain_node(INNER, MIDDLE, &[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]),
                part(UNDER, INNER, vec![[15.0, 0.0], [5.0, 1.0]]),
            ],
            vec![
                deformation(
                    300,
                    OUTER,
                    [2, 2],
                    vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [16.0, 0.0]],
                ),
                deformation(
                    301,
                    MIDDLE,
                    [2, 2],
                    vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [4.0, 8.0]],
                ),
                joint_binding(302, FIRST_JOINT + 2, QUARTER_TURN, None),
            ],
        );
        let mut runtime = crate::Runtime::install(subject);
        let installed = runtime.counters();
        assert!(
            installed.influence_derivations > 0 && installed.origin_derivations > 0,
            "the fixture derived nothing, so the assertion below is vacuous"
        );
        let parameter = runtime.parameter(Id(PARAMETER)).expect("the parameter");
        for held in [0.0, 0.25, 0.5, 1.0] {
            runtime
                .drive_parameter(parameter, &[held])
                .expect("the parameter takes one coordinate");
            runtime.advance(crate::Timestep::seconds(1.0 / 60.0).expect("a timestep"));
            let now = runtime.counters();
            assert_eq!(
                (now.influence_derivations, now.origin_derivations),
                (
                    installed.influence_derivations,
                    installed.origin_derivations
                ),
                "a frame at {held} derived influence"
            );
        }
    }

    /// **`NEST-3` again, with the stored order against it.** The sum is
    /// outermost-last through the **ancestor chain**, which is not the order
    /// the entries happen to sit in a file.
    ///
    /// The arithmetic is the one above — the point rests at `1`, the
    /// innermost cage adds `1e8`, the middle takes it away and the outermost
    /// adds `1`, so only one grouping gives `1`. What differs is that the
    /// nodes are stored `MIDDLE, UNDER, OUTER, INNER`, an order that is
    /// neither the tree's preorder nor its reverse: taking the deformers in
    /// stored order gives `0` and taking them in reversed stored order gives
    /// `0` as well.
    ///
    /// **Wrong build:** sums in whatever order the stored array produces,
    /// which agrees with the specified one in every canonical file and
    /// diverges the moment a writer that is not ours lays the entries out
    /// differently.
    #[test]
    fn the_nested_sum_is_outermost_last_whatever_the_stored_order() {
        const OUTER: u64 = 1;
        const MIDDLE: u64 = 2;
        const INNER: u64 = 3;
        const UNDER: u64 = 4;
        let corner = |value: f64| vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [value, 0.0]];
        let mut subject = puppet(
            vec![
                cage(MIDDLE, OUTER, 2, 2, [2.0, 2.0]),
                part(UNDER, INNER, vec![[1.0, 1.0]]),
                cage(OUTER, 0, 2, 2, [2.0, 2.0]),
                cage(INNER, MIDDLE, 2, 2, [2.0, 2.0]),
            ],
            vec![
                deformation(300, OUTER, [2, 2], corner(1.0)),
                deformation(301, MIDDLE, [2, 2], corner(-1.0e8)),
                deformation(302, INNER, [2, 2], corner(1.0e8)),
            ],
        );
        // The helper takes the first entry as the root, and here it is not.
        subject.root = Id(OUTER);
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        assert_eq!(
            geometry(&resolved, &pose, UNDER)[0][0],
            1.0,
            "the sum followed the stored order rather than the ancestor chain"
        );
    }

    // ------------- nothing degenerate and nothing non-finite reaches geometry

    /// A composite a fallback fixture hangs its subtree from, so that the
    /// root is never the thing under test. A chain deformer may not be a root
    /// and a part may not contain anything, so a composite is the one kind
    /// that is always a legal root over anything.
    const ROOT: u64 = 10;

    /// Past half of `f32`'s range, so that **two** of them sum to infinity
    /// while each on its own is an ordinary finite stored number a load
    /// accepts.
    const HALF_PAST: f64 = 3.0e38;

    /// A puppet with one thing changed, for a table whose rows differ from a
    /// helper's answer by a field.
    fn tweaked(mut subject: Puppet, with: impl FnOnce(&mut Puppet)) -> Puppet {
        with(&mut subject);
        subject
    }

    /// A `transform` binding: the identity at the neutral keypoint and the
    /// stated transform at the far one.
    ///
    /// The identity is `0` for translation and rotation and `1` for scale,
    /// which is the contribution that changes nothing (`docs/evaluation.md`,
    /// section 4).
    fn transform_binding(id: u64, target: u64, at: Transform) -> Binding {
        Binding {
            id: Id(id),
            kind: BindingKind::Transform,
            parameter: Id(PARAMETER),
            target: Id(target),
            values: BindingValues::Transform(vec![
                Transform {
                    translation: [0.0, 0.0],
                    rotation: 0.0,
                    scale: [1.0, 1.0],
                },
                at,
            ]),
            stale: false,
            grid: None,
        }
    }

    /// A translation and nothing else, as a `transform` binding's far
    /// keypoint.
    fn shift(by: [f64; 2]) -> Transform {
        Transform {
            translation: by,
            rotation: 0.0,
            scale: [1.0, 1.0],
        }
    }

    /// A `deformation` binding on a **part**, which stores no grid: a part's
    /// points are its mesh's vertices and their count is the whole of the
    /// layout (`docs/format.md`). The grid handed to the shared helper is
    /// discarded with it.
    fn part_deformation(id: u64, target: u64, offsets: Vec<[f64; 2]>) -> Binding {
        let mut binding = deformation(id, target, [1, 1], offsets);
        binding.grid = None;
        binding
    }

    /// Every number a consumer feeding the render surface would read, tested
    /// for finiteness: each node's accumulated matrix and each node's
    /// geometry.
    ///
    /// [I2](../../../docs/invariants.md) is a cliff and binds **every**
    /// failure path, so this is asserted over the whole pose rather than over
    /// the one node a row is about — a fallback that rescues its own node and
    /// leaves the neighbour a `NaN` has not fired.
    fn everything_finite(resolved: &Resolved, pose: &Pose, context: &str) {
        for at in 0..resolved.nodes.len() {
            let node = NodeHandle(at);
            let transform = pose.transform(node);
            assert!(
                transform.finite(),
                "{context}: node {at}'s accumulated transform reached the pose as \
                 {transform:?}"
            );
            for (vertex, placed) in pose.vertices(node).iter().enumerate() {
                assert!(
                    placed[0].is_finite() && placed[1].is_finite(),
                    "{context}: node {at} vertex {vertex} reached geometry as {placed:?}"
                );
            }
        }
    }

    /// A healthy cage over a cage whose own transform carries the stated
    /// scale, over one point at the origin. `rigged:cage-singular`'s shape,
    /// built in code.
    ///
    /// **Nested inside a healthy deformer on purpose.** *The content beneath
    /// draws at rest with respect to **that** deformer while any other
    /// enclosing deformer still acts on it* is the half of `DEG-2` a lone
    /// singular cage cannot test.
    fn singular_cage(scale: [f64; 2]) -> Puppet {
        const OUTER: u64 = 11;
        const SINGULAR: u64 = 12;
        let mut inner = cage(SINGULAR, OUTER, 2, 2, [2.0, 2.0]);
        inner.transform.scale = scale;
        puppet(
            vec![
                cage(OUTER, 0, 2, 2, [8.0, 8.0]),
                inner,
                part(PART, SINGULAR, vec![[0.0, 0.0]]),
            ],
            vec![
                deformation(
                    300,
                    OUTER,
                    [2, 2],
                    vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [16.0, 0.0]],
                ),
                deformation(
                    301,
                    SINGULAR,
                    [2, 2],
                    vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [4.0, 8.0]],
                ),
            ],
        )
    }

    /// A chain whose own transform carries the stated scale, with its last
    /// joint driven a quarter turn and art at the midpoint of the second
    /// link.
    fn singular_chain(scale: [f64; 2]) -> Puppet {
        tweaked(
            puppet(
                vec![
                    composite(ROOT, 0, [0.0, 0.0]),
                    chain_node(CHAIN, ROOT, &[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]),
                    part(PART, CHAIN, vec![[15.0, 0.0]]),
                ],
                vec![joint_binding(300, FIRST_JOINT + 2, QUARTER_TURN, None)],
            ),
            |subject| subject.nodes[1].transform.scale = scale,
        )
    }

    /// **`DEG-2`, the cage half.** A deformer whose own transform is not
    /// invertible is **inert**: it contributes exactly zero to every point
    /// beneath it, while a healthy deformer enclosing it still acts.
    ///
    /// Hand-derived. The outer cage is eight units across, so its one cell
    /// has grid positions at `±4` and the point at the origin sits at
    /// `u = v = ½`; the moved corner's weight is `u * v = ¼`, so the outer
    /// cage contributes a quarter of `[16, 0]`. The inner cage is two units
    /// across and the same point sits at `u = v = ½` of it, so a build that
    /// inverted anyway would add a quarter of `[4, 8]` carried through the
    /// singular matrix — `[0, 2]`, which is the number this must **not**
    /// produce.
    #[test]
    fn a_cage_whose_own_transform_is_not_invertible_is_inert() {
        let subject = singular_cage([0.0, 1.0]);
        // **The file is not refused.** A puppet with one bad transform would
        // otherwise be unopenable, which is the criterion's other wrong
        // build.
        assert!(
            rigel_format::validate(&subject).is_ok(),
            "a zero scale on a node's own transform was refused at validation: {:?}",
            rigel_format::validate(&subject)
        );

        let (resolved, pose, _) = evaluate(&subject, 1.0);
        everything_finite(&resolved, &pose, "a singular cage");
        assert_eq!(
            geometry(&resolved, &pose, PART),
            [[4.0, 0.0]],
            "the singular cage was not inert, or it took the outer cage with it"
        );
        // A node's **origin** takes the same answer: the outer cage displaces
        // it and the singular one does not.
        assert_eq!(
            pose.transform(handle(&resolved, PART)).translation,
            [4.0, 0.0],
            "the singular cage moved a node origin"
        );

        // The same fixture with an invertible transform, so that the zero
        // above is the deformer being inert rather than the fixture having
        // nothing to contribute.
        let (resolved, pose, _) = evaluate(&singular_cage([1.0, 1.0]), 1.0);
        assert_eq!(
            geometry(&resolved, &pose, PART),
            [[5.0, 2.0]],
            "the inner cage contributes nothing even when it is invertible, so the \
             assertion above is vacuous"
        );
    }

    /// **`DEG-2`, the chain half.** The requirement says *a cage or chain
    /// node*, and a chain reaches the frame through the same linear part.
    ///
    /// Hand-derived: the last joint is turned a quarter and the point sits at
    /// the midpoint of the second link, so an acting chain displaces it by
    /// `w(½) * [20 - 15, 15 - 20]`, which is `[2.5, -2.5]`. Through a
    /// transform whose second axis is collapsed that is `[2.5, 0]`, so the
    /// build that inverts anyway lands the point at `[17.5, 0]`.
    #[test]
    fn a_chain_whose_own_transform_is_not_invertible_is_inert() {
        let subject = singular_chain([1.0, 0.0]);
        assert!(
            rigel_format::validate(&subject).is_ok(),
            "a zero scale on a chain deformer's own transform was refused: {:?}",
            rigel_format::validate(&subject)
        );
        let (resolved, pose, _) = evaluate(&subject, 1.0);
        everything_finite(&resolved, &pose, "a singular chain");
        assert_eq!(
            geometry(&resolved, &pose, PART),
            [[15.0, 0.0]],
            "the singular chain was not inert"
        );

        let (resolved, pose, _) = evaluate(&singular_chain([1.0, 1.0]), 1.0);
        let placed = geometry(&resolved, &pose, PART);
        assert!(
            close(placed[0], [17.5, -2.5]),
            "the chain contributes nothing even when it is invertible, so the \
             assertion above is vacuous: {placed:?}"
        );
    }

    /// What one row of the fallback table asserts about the pose it provoked.
    enum Fell {
        /// A node's whole geometry, hand-derived.
        Vertices(u64, Vec<[f32; 2]>),
        /// A node's **origin**, which is its accumulated transform's
        /// translation column.
        Origin(u64, [f32; 2]),
    }

    /// One row of the fallback table: the rule, a file that provokes it with
    /// every stored value finite, and what the pass must then have produced.
    struct Fallback {
        /// The rule as `docs/evaluation.md` and `DEG-3` word it.
        row: &'static str,
        subject: Puppet,
        fell: Fell,
    }

    /// Every fallback the documents state for stages 5 and 6, each with a
    /// file that provokes it.
    ///
    /// **Provoked, never injected.** Every stored value in every fixture here
    /// is finite and would survive a load; what leaves `f32` is the sum, the
    /// product or the extrapolation the pass performs on them. A test that
    /// wrote a `NaN` into a pose would assert the guard rather than the
    /// fallback, and would say nothing about whether a *file* can reach it.
    fn fallback_table() -> Vec<Fallback> {
        vec![
            Fallback {
                row: "a node's composed transform is non-finite: that node rests at its \
                      authored transform",
                // Two transform bindings on one node, each finite and each
                // past half of `f32`'s range, so stage 4's **sum** is what
                // leaves it.
                subject: tweaked(
                    puppet(
                        vec![
                            composite(ROOT, 0, [5.0, 0.0]),
                            part(PART, ROOT, vec![[0.0, 0.0]]),
                        ],
                        vec![
                            transform_binding(300, ROOT, shift([HALF_PAST, 0.0])),
                            transform_binding(301, ROOT, shift([HALF_PAST, 0.0])),
                        ],
                    ),
                    |subject| subject.nodes[1].transform.translation = [2.0, 0.0],
                ),
                // The authored `[5, 0]`, with the child's own `[2, 0]` on it.
                fell: Fell::Vertices(PART, vec![[7.0, 0.0]]),
            },
            Fallback {
                row: "composing down the tree overflows anyway: that node collapses onto \
                      its parent",
                // Each node's own transform is finite and the product is not.
                subject: tweaked(
                    puppet(
                        vec![
                            composite(ROOT, 0, [HALF_PAST, 0.0]),
                            part(PART, ROOT, vec![[0.0, 0.0]]),
                        ],
                        Vec::new(),
                    ),
                    |subject| subject.nodes[1].transform.translation = [HALF_PAST, 0.0],
                ),
                fell: Fell::Vertices(PART, vec![[HALF_PAST as f32, 0.0]]),
            },
            Fallback {
                row: "a vertex overflows: it falls back to the node's origin",
                // A finite vertex and a finite scale whose product is not.
                subject: tweaked(
                    puppet(
                        vec![
                            composite(ROOT, 0, [0.0, 0.0]),
                            part(PART, ROOT, vec![[1.0e30, 0.0]]),
                        ],
                        Vec::new(),
                    ),
                    |subject| {
                        subject.nodes[1].transform.translation = [1.0, 2.0];
                        subject.nodes[1].transform.scale = [1.0e30, 1.0];
                    },
                ),
                fell: Fell::Vertices(PART, vec![[1.0, 2.0]]),
            },
            Fallback {
                row: "a deformation offset is non-finite: it contributes nothing",
                // Two deformation bindings on one part, summed at stage 4.
                subject: puppet(
                    vec![
                        composite(ROOT, 0, [0.0, 0.0]),
                        part(PART, ROOT, vec![[4.0, 5.0]]),
                    ],
                    vec![
                        part_deformation(300, PART, vec![[HALF_PAST, 0.0]]),
                        part_deformation(301, PART, vec![[HALF_PAST, 0.0]]),
                    ],
                ),
                fell: Fell::Vertices(PART, vec![[4.0, 5.0]]),
            },
            Fallback {
                row: "a deformer whose composed output is non-finite contributes the \
                      identity, and its content draws undeformed",
                // Two joint bindings on the last joint, whose **angles sum**
                // past `f32`. The art sits at the midpoint of the second
                // link, where a chain that bent at all would move it.
                subject: puppet(
                    vec![
                        composite(ROOT, 0, [0.0, 0.0]),
                        chain_node(CHAIN, ROOT, &[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]]),
                        part(PART, CHAIN, vec![[15.0, 0.0]]),
                    ],
                    vec![
                        joint_binding(300, FIRST_JOINT + 2, HALF_PAST, None),
                        joint_binding(301, FIRST_JOINT + 2, HALF_PAST, None),
                    ],
                ),
                fell: Fell::Vertices(PART, vec![[15.0, 0.0]]),
            },
            Fallback {
                row: "a point whose deformed position overflows falls back as a vertex \
                      already does",
                // A finite grid offset and a point far outside the cage, so
                // the **extrapolation** is what overflows: the moved corner's
                // bilinear weight out there is some hundreds of thousands.
                subject: tweaked(one_cell(vec![[1.0e6, 1.0]]), |subject| {
                    subject.nodes[1].transform.translation = [7.0, -3.0];
                    let BindingValues::Deformation(values) = &mut subject.bindings[0].values else {
                        unreachable!("the helper stores a deformation binding")
                    };
                    values[1][3] = [HALF_PAST, 0.0];
                }),
                // The part's own origin, which is where a vertex already
                // falls back to.
                fell: Fell::Vertices(PART, vec![[7.0, -3.0]]),
            },
            Fallback {
                row: "a descendant origin passed through an overflowing deformer rests at \
                      its authored origin",
                subject: puppet(
                    vec![
                        cage(CAGE, 0, 2, 2, [2.0, 2.0]),
                        composite(ROOT, CAGE, [1.0e6, 1.0]),
                        part(PART, ROOT, vec![[0.0, 0.0]]),
                    ],
                    vec![deformation(
                        300,
                        CAGE,
                        [2, 2],
                        vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [HALF_PAST, 0.0]],
                    )],
                ),
                fell: Fell::Origin(ROOT, [1.0e6, 1.0]),
            },
        ]
    }

    /// **`DEG-3`.** Each stated fallback fires, and each is finite by
    /// construction. Table-driven, one row per rule.
    ///
    /// The four rows of `docs/evaluation.md`'s own table and the three
    /// `DEG-3` adds for this stage, in one place — because the criterion is
    /// that the **set** is covered, and a set asserted across seven scattered
    /// tests is one a reader cannot check against the document.
    ///
    /// Each row is read off the **geometry**, never off a flag, which is what
    /// `DEG-3` asks for and the only form in which *finite by construction*
    /// is observable.
    #[test]
    fn each_stated_fallback_fires_and_each_is_finite() {
        for case in &fallback_table() {
            assert!(
                rigel_format::validate(&case.subject).is_ok(),
                "the fixture for \"{}\" is not a file a load would accept, so it \
                 provokes the fallback from somewhere a file cannot reach",
                case.row
            );
            let (resolved, pose, _) = evaluate(&case.subject, 1.0);
            everything_finite(&resolved, &pose, case.row);
            match &case.fell {
                Fell::Vertices(node, expected) => assert_eq!(
                    &geometry(&resolved, &pose, *node),
                    expected,
                    "the fallback did not fire: {}",
                    case.row
                ),
                Fell::Origin(node, expected) => assert_eq!(
                    &pose.transform(handle(&resolved, *node)).translation,
                    expected,
                    "the fallback did not fire: {}",
                    case.row
                ),
            }
        }
    }

    /// **Which origin an overflowing deformer leaves a node at**, where the
    /// readings part.
    ///
    /// The row's three wordings agree under one deformer, which is all
    /// [`fallback_table`] carries, and part under two where only the outer
    /// overflows: the node keeps what the **inner** deformer moved its
    /// origin by, rather than rewinding to the origin stage 5 left. One
    /// deformer's overflow does not take another's finite contribution with
    /// it — the rule every other row of the table takes — and it is the
    /// reading the overflowing-vertex row was settled against.
    ///
    /// The inner cage moves every one of its corners by the same offset, so
    /// its reconstruction is that offset exactly whatever the coordinates,
    /// and the expectation is arithmetic rather than an approximation.
    #[test]
    fn an_overflowing_deformer_leaves_an_origin_where_the_inner_one_put_it() {
        const OUTER: u64 = 11;
        const INNER: u64 = 12;
        const MIDDLE: u64 = 13;
        const AT: [f64; 2] = [3.0, 3.0];
        const BY: [f64; 2] = [3.0, 0.0];

        let subject = puppet(
            vec![
                cage(OUTER, 0, 2, 2, [2.0, 2.0]),
                cage(INNER, OUTER, 2, 2, [8.0, 8.0]),
                composite(MIDDLE, INNER, AT),
                part(PART, MIDDLE, vec![[0.0, 0.0]]),
            ],
            vec![
                // Far outside the outer cage, so the extrapolated weight on
                // the moved corner is what overflows.
                deformation(
                    300,
                    OUTER,
                    [2, 2],
                    vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [HALF_PAST, 0.0]],
                ),
                deformation(301, INNER, [2, 2], vec![BY, BY, BY, BY]),
            ],
        );
        assert!(
            rigel_format::validate(&subject).is_ok(),
            "the fixture is not a file a load would accept"
        );

        let (resolved, pose, _) = evaluate(&subject, 1.0);
        everything_finite(&resolved, &pose, "an overflowing outer deformer");
        assert_eq!(
            pose.transform(handle(&resolved, MIDDLE)).translation,
            [AT[0] as f32 + BY[0] as f32, AT[1] as f32 + BY[1] as f32],
            "the overflowing outer cage took the inner cage's contribution with it"
        );
    }

    /// **A chain whose running displacement leaves `f32` poses at rest, all
    /// of it.**
    ///
    /// Every stored value is a number a load accepts — joints `1e37` apart
    /// are finite in both precisions and the link is far above
    /// `chain-link-above-floor` — and what leaves `f32` is the **product** of
    /// a link's rest span with the composed length scale the clamp holds at
    /// `64`.
    ///
    /// The contribution is then exactly zero, so the art is bit-identical to
    /// its rest position. The build this fails is the one that resets the
    /// running displacement and carries on: it keeps each joint's stretch, so
    /// the vertex moves — and because the within-link parameter out here
    /// underflows to zero while the far joint's offset overflows, what it
    /// actually produces is a `NaN` blend and the vertex on the part's
    /// origin.
    #[test]
    fn a_chains_displacement_leaving_f32_rests_the_whole_chain() {
        const SPAN: f64 = 1.0e37;
        const AT: f64 = 5.0;

        let subject = puppet(
            vec![
                composite(ROOT, 0, [0.0, 0.0]),
                chain_node(CHAIN, ROOT, &[[0.0, 0.0], [SPAN, 0.0], [2.0 * SPAN, 0.0]]),
                part(PART, CHAIN, vec![[AT, 0.0]]),
            ],
            // Three of them, so the **product** is what the clamp holds at
            // the ceiling: one stored scale of 64 would be a different test.
            (0..3)
                .map(|at| joint_binding(300 + at, FIRST_JOINT, 0.0, Some(8.0)))
                .collect(),
        );
        assert!(
            rigel_format::validate(&subject).is_ok(),
            "the fixture is not a file a load would accept, so it provokes this \
             from somewhere a file cannot reach"
        );

        let (resolved, pose, _) = evaluate(&subject, 1.0);
        everything_finite(&resolved, &pose, "a chain whose displacement overflows");
        assert_eq!(
            geometry(&resolved, &pose, PART),
            vec![[AT as f32, 0.0]],
            "a chain whose own walk overflowed did not contribute the identity"
        );
    }

    /// The bounds stage 4 clamps a joint's **composed** length scale into.
    ///
    /// Repeated here rather than read off [`crate::composing`], so that
    /// moving the figure there fails this test rather than silently taking it
    /// with it: the number is provisional and a test agreeing with whatever
    /// it happens to be asserts nothing.
    const COMPOSED_LENGTH: [f32; 2] = [1.0 / 64.0, 64.0];

    /// **The composed length-scale clamp.** Scales multiply, so many bindings
    /// on one joint can reach zero or overflow; the clamp at stage 2 guards a
    /// *parameter* and not this
    /// (`docs/requirements/deformation.md`, where the bounds are `[open]`).
    ///
    /// Asserted in both directions off the **composed** value, with six
    /// bindings whose stored scales are each valid — `chain-link-above-floor`
    /// and *finite and strictly positive* both hold of every one of them — and
    /// whose product is not. A build clamping each contribution instead of the
    /// product passes a single-binding fixture and fails here.
    #[test]
    fn the_composed_length_scale_is_clamped_after_composition() {
        let driven = |scale: f64| {
            let bindings = (0..6)
                .map(|at| joint_binding(300 + at, FIRST_JOINT, 0.0, Some(scale)))
                .collect();
            puppet(
                vec![
                    composite(ROOT, 0, [0.0, 0.0]),
                    chain_node(CHAIN, ROOT, &[[0.0, 0.0], [10.0, 0.0]]),
                    part(PART, CHAIN, vec![[5.0, 0.0]]),
                ],
                bindings,
            )
        };

        // `8^6` is `2^18`, far past the ceiling; `(1/8)^6` is `2^-18`, far
        // below the floor. Each stored scale is an ordinary number.
        for (scale, wanted) in [(8.0, COMPOSED_LENGTH[1]), (0.125, COMPOSED_LENGTH[0])] {
            let subject = driven(scale);
            assert!(
                rigel_format::validate(&subject).is_ok(),
                "a stored scale of {scale} is not a value a file may carry, so this \
                 tests the validator rather than the clamp"
            );
            let (resolved, pose, _) = evaluate(&subject, 1.0);
            assert_eq!(
                pose.joint(0).length,
                wanted,
                "a composed length scale of {scale}^6 was not clamped to {wanted}"
            );
            everything_finite(&resolved, &pose, "a composed length scale at the bound");
        }

        // And an ordinary product is left alone, so the clamp is a guard
        // rather than a flattening.
        let (_, pose, _) = evaluate(&driven(1.5), 1.0);
        let length = pose.joint(0).length;
        assert!(
            (length - 1.5f32.powi(6)).abs() < 1e-3,
            "an in-range product was clamped: {length}"
        );
    }

    // ------------------------------------------- finite for every finite file

    /// How many files `DEG-4` sweeps. Large enough that a guard missing on
    /// one of the two deformer kinds, or on one of the three sums, shows;
    /// small enough that the unit suite stays a thing anyone runs.
    const SWEPT: u32 = 256;

    /// A value at an extreme of what a file may store: a sign, and a
    /// magnitude drawn across a whole decade range rather than near one.
    ///
    /// **The exponent is what is drawn, not the value.** Drawing uniformly
    /// from a range reaches the top decade and nothing below it, and the
    /// interesting inputs here are at both ends — a composed scale collapses
    /// from below and overflows from above.
    fn swept(rng: &mut Rng, low: i32, high: i32) -> f64 {
        let sign = if rng.next_u64() & 1 == 0 { -1.0 } else { 1.0 };
        sign * magnitude(rng, low, high)
    }

    /// The same, strictly positive: an extent, a length scale, a step along a
    /// polyline.
    fn magnitude(rng: &mut Rng, low: i32, high: i32) -> f64 {
        let exponent = low + rng.between(0, (high - low) as u64) as i32;
        rng.real(0.1, 1.0) * 10f64.powi(exponent)
    }

    /// A node's own scale, which is **sometimes exactly zero** — one draw in
    /// eight — so that the sweep reaches the inert path (`DEG-2`) as well as
    /// the overflowing one.
    fn swept_scale(rng: &mut Rng) -> f64 {
        if rng.below(8) == 0 {
            0.0
        } else {
            swept(rng, -20, 20)
        }
    }

    /// A node's own transform, at the extremes of what a file may carry.
    ///
    /// Every component stays inside `1e37`, which is finite in **both**
    /// precisions: a value finite as a double and infinite once narrowed is a
    /// file the validator already refuses (`VAL-18`), and sweeping one would
    /// be sweeping outside *every finite file*.
    fn swept_transform(rng: &mut Rng) -> Transform {
        Transform {
            translation: [swept(rng, 0, 37), swept(rng, 0, 37)],
            rotation: swept(rng, 0, 37),
            scale: [swept_scale(rng), swept_scale(rng)],
        }
    }

    /// One file at the extremes: a cage over a chain over a cage over a
    /// composite over a part, every transform swept, art far outside every
    /// cage's extent, and several `joint` bindings on each drivable joint so
    /// that the **product** of their length scales is what the clamp has to
    /// hold.
    ///
    /// The shape is fixed and the values are drawn, which is the division a
    /// property test wants here: what varies is the arithmetic, and a tree
    /// that varied too would mostly produce shapes no criterion is about.
    fn swept_file(rng: &mut Rng) -> Puppet {
        const OUTER: u64 = 1;
        const CHAIN_IN: u64 = 2;
        const INNER: u64 = 3;
        const MIDDLE: u64 = 4;
        const UNDER: u64 = 5;

        let outer_grid = [rng.between(2, 3), rng.between(2, 3)];
        let inner_grid = [rng.between(2, 3), rng.between(2, 3)];

        // Three joints. **One decade for the whole polyline**, and every step
        // a sizeable fraction of it: a link is measured as the difference of
        // two narrowed positions, so a step of `1e-4` between joints at `1e6`
        // is a link of zero in the evaluation precision and
        // `chain-link-above-floor` refuses the file. Sweeping the step and
        // the position independently produces such a file about once in
        // thirty and tests the validator rather than this stage. A step that
        // doubles back is legal and is `chain-folded`'s case.
        let span = magnitude(rng, -3, 6);
        let mut joints = vec![[0.0, 0.0]];
        let mut at = [0.0f64, 0.0];
        for _ in 0..2 {
            let step = |rng: &mut Rng| {
                let sign = if rng.next_u64() & 1 == 0 { -1.0 } else { 1.0 };
                sign * rng.real(0.3, 1.0) * span
            };
            at = [at[0] + step(rng), at[1] + step(rng)];
            joints.push(at);
        }

        // Far outside every cage's extent, which is where extrapolation is
        // linear and unbounded.
        let vertices: Vec<[f64; 2]> = (0..4)
            .map(|_| [swept(rng, 0, 30), swept(rng, 0, 30)])
            .collect();

        let mut nodes = vec![
            cage(
                OUTER,
                0,
                outer_grid[0],
                outer_grid[1],
                [magnitude(rng, -3, 6), magnitude(rng, -3, 6)],
            ),
            chain_node(CHAIN_IN, OUTER, &joints),
            cage(
                INNER,
                CHAIN_IN,
                inner_grid[0],
                inner_grid[1],
                [magnitude(rng, -3, 6), magnitude(rng, -3, 6)],
            ),
            node(
                MIDDLE,
                INNER,
                NodeBody::Composite(rigel_format::Composite::default()),
            ),
            part(UNDER, MIDDLE, vertices),
        ];
        for entry in &mut nodes {
            entry.transform = swept_transform(rng);
        }

        let offsets = |rng: &mut Rng, grid: [u64; 2]| {
            (0..grid[0] * grid[1])
                .map(|_| [swept(rng, 0, 37), swept(rng, 0, 37)])
                .collect::<Vec<_>>()
        };
        let mut bindings = vec![
            deformation(300, OUTER, outer_grid, offsets(rng, outer_grid)),
            deformation(301, INNER, inner_grid, offsets(rng, inner_grid)),
            transform_binding(302, MIDDLE, shift([swept(rng, 0, 37), swept(rng, 0, 37)])),
            transform_binding(303, MIDDLE, shift([swept(rng, 0, 37), swept(rng, 0, 37)])),
        ];
        // **Three per joint**, because one binding's scale is bounded by what
        // a file may store and a product of three is not. The last joint
        // leaves no link, so it carries an angle and never a length
        // (`JNT-4`).
        let mut id = 310;
        for joint in 0..3u64 {
            for _ in 0..3 {
                bindings.push(joint_binding(
                    id,
                    FIRST_JOINT + joint,
                    swept(rng, 0, 37),
                    (joint < 2).then(|| magnitude(rng, -3, 3)),
                ));
                id += 1;
            }
        }
        puppet(nodes, bindings)
    }

    /// **`DEG-4`.** Deformer evaluation is finite for **every finite file**,
    /// not only for the values a fixture happens to carry.
    ///
    /// Swept across extreme finite angles, composed length-scale products
    /// that overflow and collapse, extrapolation far beyond a cage's extent,
    /// and deformers nested three deep — and asserted over every point, every
    /// descendant origin and every composed scale.
    ///
    /// **Every file in the sweep validates**, which is what makes the claim
    /// *for every finite file* rather than *for every value this test
    /// thought of*: a sweep that reached shapes a load refuses would be
    /// proving a guard nothing needs, and one that never reached a load's
    /// edge would be proving nothing at all.
    ///
    /// The sequence is `rigel-workload`'s committed SplitMix64 at its default
    /// seed, so a failure here is reproducible from the case number alone and
    /// does not change under a `cargo update`.
    #[test]
    fn deformer_evaluation_is_finite_for_every_finite_file() {
        let mut rng = Rng::new(rigel_workload::DEFAULT_SEED);
        // What the sweep reached, so that passing is a claim about extremes
        // rather than about files that happened to be tame.
        let mut clamped = 0u32;
        let mut inert = 0u32;
        for case in 0..SWEPT {
            let subject = swept_file(&mut rng);
            assert!(
                rigel_format::validate(&subject).is_ok(),
                "case {case} is not a file: {:?}",
                rigel_format::validate(&subject)
            );
            for held in [0.0, 0.5, 1.0] {
                let (resolved, pose, _) = evaluate(&subject, held);
                everything_finite(&resolved, &pose, &format!("case {case} at {held}"));
                for joint in 0..resolved.joints {
                    let length = pose.joint(joint).length;
                    assert!(
                        length.is_finite()
                            && (COMPOSED_LENGTH[0]..=COMPOSED_LENGTH[1]).contains(&length),
                        "case {case} at {held}: joint {joint}'s composed length scale is \
                         {length}, outside {COMPOSED_LENGTH:?}"
                    );
                    if length == COMPOSED_LENGTH[0] || length == COMPOSED_LENGTH[1] {
                        clamped += 1;
                    }
                }
                for at in 0..resolved.nodes.len() {
                    if !pose.transform(NodeHandle(at)).invertible() {
                        inert += 1;
                    }
                }
            }
        }
        assert!(
            clamped > 0,
            "no composed length scale in {SWEPT} files reached a bound, so the clamp \
             was never exercised"
        );
        assert!(
            inert > 0,
            "no deformer in {SWEPT} files had a transform that is not invertible, so \
             the inert path was never exercised"
        );
    }

    // ------------------------------------------------ what reaches the stream

    /// How many points a node owns: what its own run of the geometry buffer
    /// must be exactly as long as.
    fn points_owned(node: &Node) -> usize {
        match &node.body {
            NodeBody::Part(part) => part.mesh.vertices.len(),
            NodeBody::Cage(cage) => cage.points() as usize,
            NodeBody::ChainDeformer(_) | NodeBody::Composite(_) | NodeBody::Physics(_) => 0,
        }
    }

    /// **`DEG-6`.** Nothing but rendered puppet content reaches the render
    /// surface in any degenerate or fallback state —
    /// [I2](../../../docs/invariants.md), asserted **structurally** and never
    /// off a screenshot (`.claude/rules/testing.md`).
    ///
    /// # What this asserts, and what it cannot yet
    ///
    /// **The render surface itself is S5's and does not exist.** What exists
    /// is the surface that feeds it: a consumer places geometry from
    /// [`Pose::vertices`] and [`Pose::transform`] over [`crate::Runtime::nodes`]
    /// and reads nothing else. So the structure asserted here is *that*
    /// structure, in each state above:
    ///
    /// - **nothing is added** — the posed tree is the puppet's own nodes, one
    ///   for one, so a degenerate deformer cannot put a placeholder, a marker
    ///   or an error node where the stream shows it;
    /// - **nothing is substituted** — each node's run of geometry is as long
    ///   as the points that node owns, so no state swaps a mesh for stand-in
    ///   art;
    /// - **nothing is unfinite** — every coordinate a consumer would read is a
    ///   finite number, which is the cliff the invariant names.
    ///
    /// The diagnostics a degenerate file produces reach a *different*
    /// accessor — [`crate::Runtime::counters`] and
    /// [`crate::Runtime::clamp_reports`] — which no render path reads. When
    /// S5 builds the surface, the assertion it owes is the one this stands
    /// in for: that its structure contains the render target and nothing
    /// else.
    #[test]
    fn nothing_but_rendered_puppet_content_reaches_the_render_surface() {
        let mut states: Vec<(String, Puppet)> = fallback_table()
            .into_iter()
            .map(|case| (case.row.to_owned(), case.subject))
            .collect();
        states.push((
            String::from("a cage whose own transform is not invertible"),
            singular_cage([0.0, 1.0]),
        ));
        states.push((
            String::from("a chain whose own transform is not invertible"),
            singular_chain([1.0, 0.0]),
        ));

        for (state, subject) in states {
            let mut runtime = crate::Runtime::install(subject);
            // Driven to where the degenerate values are stored, then advanced,
            // so that what is read is a frame rather than the installed rest
            // pose.
            let parameter = runtime
                .parameter(Id(PARAMETER))
                .expect("the parameter resolves");
            runtime
                .drive_parameter(parameter, &[1.0])
                .expect("the parameter takes one coordinate");
            runtime.advance(crate::Timestep::seconds(1.0 / 60.0).expect("a timestep"));

            let puppet = runtime.puppet();
            let pose = runtime.pose();
            assert_eq!(
                runtime.nodes().len(),
                puppet.nodes.len(),
                "{state}: the posed tree is not the puppet's own nodes"
            );
            for node in &puppet.nodes {
                let handle = runtime
                    .node(node.id)
                    .unwrap_or_else(|| panic!("{state}: node {} left the posed tree", node.id.0));
                let placed = pose.vertices(handle);
                assert_eq!(
                    placed.len(),
                    points_owned(node),
                    "{state}: node {}'s geometry is not its own points",
                    node.id.0
                );
                let transform = pose.transform(handle);
                assert!(
                    transform.finite(),
                    "{state}: node {}'s transform would reach the stream as {transform:?}",
                    node.id.0
                );
                for (at, vertex) in placed.iter().enumerate() {
                    assert!(
                        vertex[0].is_finite() && vertex[1].is_finite(),
                        "{state}: node {} vertex {at} would reach the stream as {vertex:?}",
                        node.id.0
                    );
                }
            }
        }
    }
}
