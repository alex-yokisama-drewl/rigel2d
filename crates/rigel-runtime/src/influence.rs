//! **Influence**: what each point beneath a deformer takes from it, derived
//! once at install from **rest** geometry.
//!
//! `docs/vocabulary.md` gives the term and its two halves — bilinear
//! coordinates in a cage's cell, or a blend of the two joints bracketing a
//! position along a chain — and the negative half that matters most here:
//! influence is **never stored and never painted**. Nothing this module
//! produces is written back into the [`rigel_format::Puppet`] it was derived
//! from (`INF-1`, `CANON-1`), and a save of an installed puppet is a save of
//! what was loaded.
//!
//! # Why it is derived once rather than per frame
//!
//! `docs/evaluation.md`, *Install derivation*: a cage's cell and bilinear
//! coordinates, and a chain's position along its polyline, are fixed
//! properties of the **rest** geometry. Re-deriving them from an already
//! deformed position would put a division — and for a chain a search — in the
//! frame loop, with a cost that grows with nesting. It is also the more
//! predictable of the two for a rigger, because a deformer's effect then
//! cannot change according to what deformers inside it happened to do.
//!
//! # What *beneath* means
//!
//! Strictly beneath: a cage's own grid points are not beneath itself, and the
//! influence derived for them is the **enclosing** deformers' alone. That is
//! the reading `rigel_format`'s install-work charge already takes
//! (`crate::rigel_format::install_work`, `a_point_is_charged_once_per_enclosing_deformer`),
//! and the two must agree or the charge bounds work the pass does not do.
//!
//! A point is located in the deformer's **own node space**, so the transforms
//! of every node between the two are applied to it first. That relative
//! transform is a product of the nodes' own rest matrices, taken from the
//! point's node upward — never the inverse of the deformer's accumulated
//! matrix, which would be a divisor with a degenerate case for every
//! collapsed scale in the tree.
//!
//! # Degenerate rest geometry reaches a fallback, never a divisor
//!
//! Install cannot fail ([I4](../../../docs/invariants.md)) and takes a puppet a
//! caller may have built rather than loaded, so every figure the derivation
//! divides by is tested before it is used and at the precision the pass
//! evaluates in — the same test `rigel_format`'s validator applies, so that a
//! file it accepts never reaches a fallback here.
//!
//! | Degenerate | What happens |
//! |---|---|
//! | A cage with fewer than two rows or columns, or an extent that is not strictly positive | That cage derives nothing, and contributes nothing to anything beneath it |
//! | A chain with fewer than two joints, or none of whose links is a normal positive length | The same: there is no polyline to measure a position along |
//! | One link of a chain below that floor, a joint position that is not finite among them | That link is left out of the search, and the links either side of it are not |
//! | A relative rest transform that overflows | The points of that node take nothing from that deformer, nor from any deformer further out |
//! | A rest point that is not finite — including one whose bilinear coordinate in a cage is finite in `f64` and saturates once narrowed to `f32` | That point takes nothing, and its neighbours are unaffected |
//!
//! Every guard here is taken **at the precision the influence is stored and
//! evaluated in**, which for a coordinate means after the narrowing and not
//! before it ([`CageRest::at`]): a value guarded wide and stored narrow is
//! a guard that passes on a number the frame loop never sees.
//!
//! # What reads it
//!
//! [`crate::deforming`], which is stage 6: a cage's contribution is
//! reconstructed from [`CageInfluence`] and a chain's blended from
//! [`ChainInfluence`].
//!
//! **The single arc-length number is not one of them.** A position is held
//! as a link and a fraction of it, which is the form the quantity is used
//! in; [`ChainRest::arc`] converts and nothing calls it, so it carries an
//! `allow` of its own rather than the module-wide one it had while nothing
//! here was read at all.

use rigel_format::{Cage, NodeBody, Puppet};

use crate::handle::NodeHandle;
use crate::pose::AccumulatedTransform;
use crate::resolve::ResolvedNode;
use crate::tree::compose;

/// One deformer, with the influence of every point beneath it.
pub(crate) struct ResolvedDeformer {
    /// The node this is the body of.
    pub(crate) node: NodeHandle,
    /// The nodes owning points beneath this deformer, in the stored order the
    /// derivation walked, each with where its run of [`Self::influences`]
    /// starts. A node's run is as long as [`ResolvedNode::vertices`], so the
    /// start is the whole of the layout.
    ///
    /// A node whose points this deformer derived nothing for is **absent**
    /// rather than present with an empty run: that is the fallback for a
    /// relative rest transform that overflowed, and absence is what
    /// *contributes nothing* means to the stage that walks this.
    pub(crate) beneath: Vec<Beneath>,
    /// Every descendant node's **own origin**, as one more point of
    /// [`Self::influences`] each.
    ///
    /// *Everything beneath a deformer passes through its map: mesh vertices,
    /// and each descendant node's own origin*
    /// (`docs/requirements/deformation.md`, *A deformer moves points, not
    /// only vertices*). An origin is a point in the deformer's own space like
    /// any other, so it takes the same influence a vertex takes and is
    /// derived by the same code; what is separate is only **which buffer the
    /// contribution lands in**, since a node's origin is its accumulated
    /// transform's translation column and not an entry of its geometry.
    ///
    /// A node owning no points — a composite, a physics node, a chain
    /// deformer — is here and not in [`Self::beneath`], which is why the two
    /// lists are not one.
    pub(crate) origins: Vec<OriginBeneath>,
    pub(crate) influences: Influences,
}

/// One node's **own origin** beneath a deformer.
pub(crate) struct OriginBeneath {
    pub(crate) node: NodeHandle,
    /// Where this origin's influence sits in the deformer's influences — one
    /// entry, not a run.
    pub(crate) at: usize,
    /// The origin's **rest** position in the deformer's own node space, which
    /// is the position the derivation located it at.
    ///
    /// Kept rather than recomputed because there is no transform to recompute
    /// it from: [`Beneath::rest`] exists for a node's *mesh*, and a node with
    /// no mesh has no entry there. One pair of coordinates per node-pass,
    /// against a run per point-pass.
    ///
    /// A cage reads none of this, for the reason [`Beneath::rest`] gives.
    pub(crate) rest: [f32; 2],
}

/// One node's points beneath a deformer.
pub(crate) struct Beneath {
    pub(crate) node: NodeHandle,
    /// Where this node's points start in the deformer's influences.
    pub(crate) at: usize,
    /// The **rest** transform from this node's own space into the
    /// deformer's, which is the matrix the derivation located these points
    /// with.
    ///
    /// Kept so that stage 6 can put a point back where the derivation found
    /// it: a chain's contribution is a rigid frame applied to the point's
    /// rest position in the chain's own space, and that position is **one
    /// transform per node** rather than one position per point. Storing the
    /// positions instead would be an entry per point-pass, which is the
    /// quantity task 2b is already weighing against the player's memory
    /// budget; recomputing is four multiplies and four adds.
    ///
    /// A cage needs none of this: its contribution is the reconstruction of
    /// its own grid offsets, which does not read the point at all.
    pub(crate) rest: AccumulatedTransform,
}

/// What the points beneath a deformer take from it, by the deformer's kind.
///
/// **Two kinds and no third**, as `docs/vocabulary.md` declares: a kind added
/// later arrives at this enum needing an answer, rather than inheriting one.
pub(crate) enum Influences {
    /// A cage: each point's cell and its bilinear coordinates within it.
    ///
    /// `None` where the point itself was not finite, which only a puppet
    /// nothing validated carries.
    Cage {
        /// The cage's grid positions along axis zero, which is what turns a
        /// cell into the row-major index a deformation binding on the cage
        /// stores values against ([`CageInfluence::corner`]).
        ///
        /// Carried here so that stage 6 reads the grid's shape off the
        /// derivation rather than out of the [`Puppet`] once per frame.
        columns: u64,
        points: Vec<Option<CageInfluence>>,
    },
    /// A chain: each point's position along the rest polyline.
    Chain {
        /// Which chain this is, as a position in
        /// [`crate::resolve::Resolved::chains`] — which is where its rest
        /// polyline and its run of the per-joint buffers live.
        chain: usize,
        points: Vec<Option<ChainInfluence>>,
    },
}

/// What one point beneath a **cage** takes from it.
///
/// Both members are in **axis order**, which is the reading
/// `docs/format.md`'s row-major grid already takes and the one
/// `rigel_format`'s validator applies: axis zero is spanned by the
/// **columns** and axis one by the **rows**. [`CageInfluence::corner`] is how
/// the two become a point index, so that nothing downstream has to remember
/// which way round they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CageInfluence {
    /// The cell, as the lower-numbered of its two grid positions on each axis
    /// — so its four corners are this position and its neighbours one further
    /// along each axis.
    ///
    /// **Clamped into the grid**, so the four corners always exist. A point
    /// beyond the cage uses the nearest edge cell, which with coordinates
    /// outside the unit range is linear extrapolation: continuous across the
    /// boundary, no special case, and it does not tear
    /// (`docs/evaluation.md`, *A cage*).
    pub(crate) cell: [u32; 2],
    /// The point's bilinear coordinates within that cell, in axis order.
    ///
    /// **Not clamped**, which is the other half of the sentence above: zero
    /// at the cell's lower corner and one at its upper, and outside that
    /// range for a point outside the grid.
    pub(crate) coordinates: [f32; 2],
}

impl CageInfluence {
    /// The row-major index of the cell's lower corner, which is what a
    /// deformation binding on a cage stores its values against
    /// (`docs/format.md`, *A cage*).
    ///
    /// The cell's other three corners are this plus one, plus `columns`, and
    /// plus `columns + 1`.
    pub(crate) fn corner(&self, columns: u64) -> u64 {
        u64::from(self.cell[1]) * columns + u64::from(self.cell[0])
    }
}

/// What one point beneath a **chain deformer** takes from it: its position
/// along the rest polyline, in arc length.
///
/// # Why a link and a fraction rather than one number
///
/// They are the same quantity — [`ChainRest::arc`] turns these into the arc
/// length `docs/evaluation.md` names — and this is the form the quantity is
/// *used* in. A point's contribution comes from the two joints bracketing it
/// and no others, which is the link; and **a driven length re-maps arc-length
/// positions proportionally within the link it scales**, which is the
/// fraction, unchanged by the scaling. Storing the single number instead would
/// put the search that recovers the link back into the frame loop, which is
/// the whole of what deriving at install avoids.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ChainInfluence {
    /// The link the point's position falls in, as the position in the chain's
    /// `joints` of the joint it **leaves** — so the two joints bracketing the
    /// point are this one and the next.
    pub(crate) link: u32,
    /// How far along that link, zero at the joint it leaves and one at the
    /// joint it reaches.
    ///
    /// **Clamped**, which is where *past either end the blend is clamped to
    /// the nearer end joint* comes from (`docs/evaluation.md`, *A chain
    /// deformer*): art before the first joint reads as zero of the first link
    /// and art past the last as one of the last, so a strand's root stays
    /// pinned and its tip swings rigidly (`CHN-5`). The opposite of a cage's
    /// coordinates, which are deliberately **not** clamped — a cage
    /// extrapolates past its edge and a chain does not, and the two documents
    /// say so in the same breath.
    pub(crate) within: f32,
}

/// Every deformer's influence, and what deriving it counted.
pub(crate) struct Derivation {
    pub(crate) deformers: Vec<ResolvedDeformer>,
    /// Positions in [`Self::deformers`], in the order stage 6 evaluates them:
    /// **reverse preorder**, which is what makes the per-point sum
    /// outermost-last.
    ///
    /// An ancestor always precedes its descendants in preorder, so reversing
    /// it puts every deformer before every deformer enclosing it. Stage 6 adds
    /// each contribution into the point's geometry as it goes, so the sum a
    /// point takes is innermost first and outermost last — the order
    /// `docs/evaluation.md`'s *A deformer contributes a displacement taken
    /// from rest coordinates* fixes, and summation is not associative
    /// (`NEST-3`).
    ///
    /// Two sibling deformers never enclose one point, so the order between
    /// them decides nothing; it is the tree's own regardless, because the
    /// preorder it reverses is.
    pub(crate) order: Vec<usize>,
    /// One per point per **enclosing** deformer — the point-passes
    /// `docs/evaluation.md` charges install by.
    ///
    /// Counted here so that *no influence derivation happens in the frame
    /// loop* is a counter rather than a promise (`NEST-4`, `WORK-1`).
    pub(crate) derivations: u64,
    /// One per **node origin** per enclosing deformer — node-passes, which
    /// are not point-passes and are counted apart from them.
    ///
    /// Two different things are being asserted and one number cannot carry
    /// both: [`Self::derivations`] grows with the art beneath a deformer and
    /// this one with the **tree** beneath it, and a single number would hide
    /// which of them moved.
    ///
    /// `rigel_format::install_work` prices both, charging a node's origin as
    /// one more of its points — so neither counter is that charge, which also
    /// multiplies a pass under a chain by the chain's joints. It did not price
    /// an origin when this counter was split out, and *the charge walks only
    /// the nodes that own points* was the reason given; that under-charge is
    /// closed and the split stands on the reason above.
    ///
    /// What both counters share is the assertion that matters in a frame:
    /// each is fixed at install and **zero across a frame** (`NEST-4`).
    pub(crate) origin_derivations: u64,
    /// Points of **art** whose bilinear coordinates fell outside the unit
    /// range, which is a point outside its cage's extent.
    ///
    /// The model deliberately flags this to nobody — extrapolation is the
    /// specified behaviour, not a defect — so a counter is the only route by
    /// which a bug report could show it happened (`INF-7`).
    ///
    /// **Node origins are not in it** ([`Pass`]): the criterion is about art
    /// that overhangs a cage, and a node whose *origin* sits outside one is
    /// an ordinary arrangement of the tree that says nothing about the
    /// drawing.
    pub(crate) outside: u64,
}

/// Derives every point's influence under every deformer enclosing it.
///
/// Walked over nodes in **stored** order and, within a node, up its ancestor
/// chain: the order decides nothing, because each point's influence is its
/// own and no point reads another's.
pub(crate) fn derive(
    puppet: &Puppet,
    nodes: &[ResolvedNode],
    chain_of: &[Option<usize>],
    preorder: &[NodeHandle],
    rest_vertices: &[[f32; 2]],
    node_spans: &[usize],
    own: &[AccumulatedTransform],
) -> Derivation {
    // Which deformer each node is, as a position in the list below. A node of
    // any other kind bends nothing and has none.
    let mut which: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut deformers: Vec<ResolvedDeformer> = Vec::new();
    let mut rests: Vec<Rest> = Vec::new();
    for (at, node) in puppet.nodes.iter().enumerate() {
        // A deformer whose own rest geometry is degenerate derives nothing at
        // all: there is nothing to locate a point against, and every figure
        // the derivation would divide by is one the fallback exists for.
        let rest = match &node.body {
            NodeBody::Cage(cage) => CageRest::of(cage).map(Rest::Cage),
            NodeBody::ChainDeformer(chain) => chain_of[at]
                .zip(ChainRest::of(chain))
                .map(|(which, rest)| Rest::Chain(which, rest)),
            NodeBody::Part(_) | NodeBody::Composite(_) | NodeBody::Physics(_) => None,
        };
        let Some(rest) = rest else {
            continue;
        };
        which[at] = Some(deformers.len());
        deformers.push(ResolvedDeformer {
            node: NodeHandle(at),
            beneath: Vec::new(),
            origins: Vec::new(),
            influences: match &rest {
                Rest::Cage(rest) => Influences::Cage {
                    columns: rest.resolution[0],
                    points: Vec::new(),
                },
                Rest::Chain(which, _) => Influences::Chain {
                    chain: *which,
                    points: Vec::new(),
                },
            },
        });
        rests.push(rest);
    }

    // Reverse preorder, taken over the deformers alone: stage 6's order.
    let order = preorder
        .iter()
        .rev()
        .filter_map(|node| which[node.0])
        .collect();

    let mut derived = Derivation {
        deformers,
        order,
        derivations: 0,
        origin_derivations: 0,
        outside: 0,
    };
    // **Every** node, not only the ones that own points: a node's own origin
    // passes through the map of every deformer above it, and a composite, a
    // physics node and a chain deformer own no points at all
    // (`docs/requirements/deformation.md`, *A deformer moves points, not only
    // vertices*). Skipping them was the gap `DEF-7` names.
    for at in 0..nodes.len() {
        let points = &rest_vertices[node_spans[at]..node_spans[at + 1]];
        // The point's node space, carried up one ancestor at a time. At each
        // deformer it is already the transform from that deformer's own space
        // down to this node, which is what a point has to be expressed in to
        // be located in a grid.
        let mut relative = own[at];
        let mut cursor = at;
        // Bounded by the node count, which is what makes it terminate on a
        // cycle: the walk cannot visit more nodes than the tree has without
        // having revisited one. A cycle is `rigel_format`'s validator's to
        // name, and [`crate::resolve::preorder`] is cycle-tolerant for the
        // same reason.
        for _ in 0..nodes.len() {
            if !relative.finite() {
                break;
            }
            let Some(parent) = nodes[cursor].parent else {
                break;
            };
            if parent.0 == cursor {
                break;
            }
            if let Some(found) = which[parent.0] {
                take(
                    &mut derived,
                    found,
                    &rests[found],
                    NodeHandle(at),
                    points,
                    &relative,
                );
            }
            relative = compose(&own[parent.0], &relative);
            cursor = parent.0;
        }
    }
    derived
}

/// A deformer's own rest geometry, in the form locating a point against it
/// needs. Built once per deformer, so the per-point work is the search and
/// nothing else.
enum Rest {
    Cage(CageRest),
    /// The chain's position in [`crate::resolve::Resolved::chains`], and its
    /// rest polyline in the form the search over it needs.
    Chain(usize, ChainRest),
}

/// One node's points **and its own origin**, located in one enclosing
/// deformer.
///
/// The origin goes in first and the mesh follows, so each is a contiguous run
/// of the deformer's influences and the index recorded for either is the one
/// the push gave it.
fn take(
    derived: &mut Derivation,
    found: usize,
    rest: &Rest,
    node: NodeHandle,
    points: &[[f32; 2]],
    relative: &AccumulatedTransform,
) {
    // The node's own origin, which in its own space is the origin and in the
    // deformer's is this transform's translation column.
    let origin = place(relative, [0.0, 0.0]);
    let deformer = &mut derived.deformers[found];
    deformer.origins.push(OriginBeneath {
        node,
        at: length(&deformer.influences),
        rest: origin.unwrap_or([0.0, 0.0]),
    });
    derived.origin_derivations += 1;
    locate(derived, found, rest, origin, Pass::Origin);
    let deformer = &mut derived.deformers[found];
    // A node owning no points is in the origin list and not in this one:
    // absence is what *contributes nothing* means to the stage that walks it,
    // and an empty run would be a push per node per deformer for a loop that
    // never runs.
    if points.is_empty() {
        return;
    }
    deformer.beneath.push(Beneath {
        node,
        rest: *relative,
        at: length(&deformer.influences),
    });
    for point in points {
        derived.derivations += 1;
        locate(derived, found, rest, place(relative, *point), Pass::Art);
    }
}

/// Which of the two passes a located point belongs to — the art a node owns,
/// or that node's **own origin**.
///
/// The arithmetic is the same for both, which is why one function does it.
/// What differs is `points_outside_a_cage`: `INF-7` is about **art** that
/// overhangs a cage and extrapolates, and a number that also counted node
/// origins would grow with the tree rather than with the overhang, so a
/// reader could not tell the one from the other. `joint_contributions` is
/// kept off node origins for the same reason
/// ([`crate::deforming::chain_origins`]).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    /// A point of a node's own rest mesh, or a cage's own grid point.
    Art,
    /// A node's own origin.
    Origin,
}

/// How many influences one deformer has derived so far, which is where the
/// next run starts.
fn length(influences: &Influences) -> usize {
    match influences {
        Influences::Cage { points, .. } => points.len(),
        Influences::Chain { points, .. } => points.len(),
    }
}

/// One point, already in the deformer's own node space, located against its
/// rest geometry and pushed onto its influences.
///
/// The one place a point becomes an influence, so a mesh vertex, a cage's own
/// grid point and a node's origin all take the same arithmetic and the same
/// degenerate table — which is the whole of what *everything beneath a
/// deformer passes through its map* means.
fn locate(
    derived: &mut Derivation,
    found: usize,
    rest: &Rest,
    placed: Option<[f32; 2]>,
    pass: Pass,
) {
    let deformer = &mut derived.deformers[found];
    match (rest, &mut deformer.influences) {
        (Rest::Cage(rest), Influences::Cage { points, .. }) => {
            let influence = placed.and_then(|placed| rest.at(placed));
            if let Some(influence) = influence
                && pass == Pass::Art
                && outside(&influence)
            {
                derived.outside += 1;
            }
            points.push(influence);
        }
        (Rest::Chain(_, rest), Influences::Chain { points, .. }) => {
            points.push(placed.and_then(|placed| rest.at(placed)));
        }
        // Unreachable: the two lists are built in one pass and a deformer's
        // influences are the arm its rest geometry chose. A mismatch would be
        // this function's own defect rather than anything a file could cause,
        // and install may not panic on one.
        _ => {}
    }
}

/// A point of a node's own rest mesh, in the deformer's own node space.
///
/// `None` where it overflowed, which is the fallback for a point that is not
/// finite: it takes nothing from this deformer, and its neighbours are
/// unaffected.
fn place(relative: &AccumulatedTransform, point: [f32; 2]) -> Option<[f32; 2]> {
    let linear = relative.linear_at(point);
    let placed = [
        relative.translation[0] + linear[0],
        relative.translation[1] + linear[1],
    ];
    (placed[0].is_finite() && placed[1].is_finite()).then_some(placed)
}

/// Whether a point's coordinates put it outside its cage's extent.
fn outside(influence: &CageInfluence) -> bool {
    influence
        .coordinates
        .iter()
        .any(|found| !(0.0..=1.0).contains(found))
}

/// A cage's rest grid, as the three numbers locating a point in it needs.
///
/// Built once per cage, so that the per-point work is a subtraction, a
/// division and a floor — the constant-time cell lookup the install-work
/// charge prices a cage's pass at.
struct CageRest {
    /// Grid positions on each axis, in **axis order**: the columns span axis
    /// zero and the rows span axis one.
    resolution: [u64; 2],
    /// The first grid position's coordinate on each axis. The grid is centred
    /// on the node's origin (`docs/format.md`, *A cage*), so it is half the
    /// extent, negative.
    first: [f64; 2],
    /// One cell's size on each axis, which is what the derivation divides by
    /// and therefore what is tested before anything is derived.
    cell: [f64; 2],
}

impl CageRest {
    /// A cage's rest grid, or `None` for one that has no cell to locate a
    /// point in.
    ///
    /// `cage-resolution-at-least-two` and `cage-extent-positive` refuse both
    /// cases at load, so only a puppet nothing validated reaches the `None`.
    /// The test on the cell is the validator's own, **at the precision the
    /// pass evaluates in**: a cell that is not a normal positive number there
    /// has a reciprocal that overflows, and a rule written as an equality
    /// against zero would let a cage of `1e-300` through in a different
    /// spelling.
    fn of(cage: &Cage) -> Option<CageRest> {
        let resolution = [cage.columns, cage.rows];
        let mut first = [0.0; 2];
        let mut cell = [0.0; 2];
        for axis in 0..2 {
            if resolution[axis] < 2 {
                return None;
            }
            let span = cage.extent[axis];
            if !span.is_finite() {
                return None;
            }
            let size = span / (resolution[axis] - 1) as f64;
            if !(size as f32).is_normal() || size <= 0.0 {
                return None;
            }
            first[axis] = -span * 0.5;
            cell[axis] = size;
        }
        Some(CageRest {
            resolution,
            first,
            cell,
        })
    }

    /// Where one point sits in this grid: its cell, and its bilinear
    /// coordinates within that cell.
    ///
    /// **The cell is clamped and the coordinates are not**
    /// (`docs/evaluation.md`, *A cage*), which is what makes the later
    /// reconstruction linear extrapolation outside the grid rather than a
    /// special case.
    fn at(&self, point: [f32; 2]) -> Option<CageInfluence> {
        let mut cell = [0; 2];
        let mut coordinates = [0.0; 2];
        for axis in 0..2 {
            // In f64, because the stored extent is: narrowing happens where a
            // stored number becomes an evaluated one, which for a coordinate
            // within a cell is here and not before the division.
            let found = (f64::from(point[axis]) - self.first[axis]) / self.cell[axis];
            if !found.is_finite() {
                return None;
            }
            // Cells on this axis are `0 ..= resolution - 2`, one fewer than
            // the grid positions, and the clamp is what makes the four
            // corners exist for every point in the plane.
            let last = self.resolution[axis] - 2;
            // Finite by the guard above, so the comparisons below are total
            // and the clamp has no fourth case.
            let floored = found.floor();
            let index = if floored <= 0.0 {
                0
            } else if floored >= last as f64 {
                last
            } else {
                // In range by the two branches above, so the conversion is
                // exact rather than saturating.
                floored as u64
            };
            // A cage wide enough to overflow this cannot be held in memory,
            // and install may not panic on one that claims to be: the point
            // takes nothing rather than a truncated cell.
            cell[axis] = u32::try_from(index).ok()?;
            // **Guarded after the narrowing, not before it.** `found` is
            // finite in `f64` and still saturates to an infinity in `f32`,
            // which is what a tiny cell and a distant point produce from a
            // file nothing is wrong with: `1e10 / 1e-30` is `1e40`. An
            // infinite coordinate makes infinite bilinear weights, and a
            // weight of infinity against an **undeformed** cage's zero offset
            // is a `NaN` — so a cage nobody deformed would drop the point
            // onto its node's origin, which is the one thing `DEF-6` says a
            // plain container never does.
            let within = (found - index as f64) as f32;
            if !within.is_finite() {
                return None;
            }
            coordinates[axis] = within;
        }
        Some(CageInfluence { cell, coordinates })
    }
}

/// A chain's rest polyline, as the arc-length search over it needs it.
///
/// Built once per chain, so that the per-point work is one projection per
/// link — which is what the install-work charge prices a pass under a chain
/// at: *a point beneath a chain does not cost one operation; its arc-length
/// position is found by searching the polyline, so the cost is its chain's
/// joint count* (`docs/evaluation.md`, *Install derivation*).
struct ChainRest {
    /// Every link of the polyline, in joint order.
    ///
    /// **Not one per joint**: the last joint leaves no link, and a link whose
    /// rest length is not a normal positive number is left out rather than
    /// divided by.
    links: Vec<Link>,
}

/// One link of a chain's rest polyline.
struct Link {
    /// The joint this link leaves, as a position in the chain's `joints`.
    from: u32,
    /// That joint's rest position, in the chain's own node space.
    at: [f32; 2],
    /// Where this link starts, in rest arc length along the whole polyline.
    ///
    /// Read by [`ChainRest::arc`] alone, which is the conversion between the
    /// two spellings of a position along the chain.
    ///
    /// A link left out of [`ChainRest::links`] adds nothing to what follows
    /// it: its length is zero, subnormal or not a number, and the first of
    /// those is the only reading that makes the arc length of the rest of the
    /// chain mean anything.
    start: f32,
    /// Its rest length — a **normal positive number** at the precision the
    /// pass evaluates in, which is the test `rigel_format`'s validator
    /// applies under `chain-link-above-floor` and for the same reason: below
    /// it the reciprocal this divides by overflows.
    length: f32,
    /// Its direction, as a unit vector.
    direction: [f32; 2],
}

impl ChainRest {
    /// A chain's rest polyline, or `None` for one with no link to measure a
    /// position along.
    ///
    /// `chain-at-least-two-joints` and `chain-link-above-floor` refuse both
    /// cases at load, so only a puppet nothing validated reaches the `None`.
    fn of(chain: &rigel_format::ChainDeformer) -> Option<ChainRest> {
        let mut links = Vec::new();
        let mut start = 0.0;
        for (at, pair) in chain.joints.windows(2).enumerate() {
            let from = [pair[0].position[0] as f32, pair[0].position[1] as f32];
            let to = [pair[1].position[0] as f32, pair[1].position[1] as f32];
            let span = [to[0] - from[0], to[1] - from[1]];
            let length = span[0].hypot(span[1]);
            // A link that is not a normal positive number here is one whose
            // reciprocal overflows, which covers a joint position that is not
            // finite as well as two joints too close together to tell apart —
            // a rule written as an equality against zero would let `1e-300`
            // through in a different spelling.
            if !length.is_normal() {
                continue;
            }
            // Bounded by `joints-per-chain`, and the conversion is the same
            // one a cell index takes: a chain long enough to overflow it
            // cannot be held in memory, and install may not panic on one that
            // claims to be.
            let Ok(from_at) = u32::try_from(at) else {
                continue;
            };
            links.push(Link {
                from: from_at,
                at: from,
                start,
                length,
                direction: [span[0] / length, span[1] / length],
            });
            start += length;
        }
        (!links.is_empty()).then_some(ChainRest { links })
    }

    /// Where one point sits along this polyline: the link its position falls
    /// in, and how far along that link.
    ///
    /// **A search**, which is why the install charge multiplies a point-pass
    /// by the chain's joint count. The point is projected onto every link and
    /// takes the nearest; ties go to the earlier link, so the result is the
    /// data's rather than a traversal's.
    ///
    /// **Influence varies along the chain and not across it** (`CHN-6`): the
    /// perpendicular distance chooses the link and then leaves, so two points
    /// on one cross-section take the same position whatever their distance
    /// from the centre line.
    fn at(&self, point: [f32; 2]) -> Option<ChainInfluence> {
        let mut nearest: Option<(ChainInfluence, f32)> = None;
        for link in &self.links {
            let Some((influence, distance)) = link.projection(point) else {
                continue;
            };
            // Strictly nearer, so a tie keeps the earlier link and a distance
            // that is not a number never wins.
            if nearest.is_none_or(|(_, found)| distance < found) {
                nearest = Some((influence, distance));
            }
        }
        nearest.map(|(influence, _)| influence)
    }

    /// A position's arc length along the rest polyline — the quantity
    /// `docs/evaluation.md`'s *Install derivation* names, recovered from the
    /// form it is held in.
    ///
    /// **Nothing calls it**, and that is the point of the form: stage 6 wants
    /// the link and the fraction, so the single number is never recovered in
    /// a frame. It stays because it is what makes the two spellings
    /// demonstrably the same quantity, and because an editor re-deriving one
    /// point against a moved joint will want it.
    // `allow` rather than `expect`, because the unit tests below do call it:
    // the expectation would be unfulfilled in a test build and fulfilled in
    // every other, which is a lint that fails one of the two.
    #[allow(
        dead_code,
        reason = "the conversion the stored form's equivalence rests on; \
                  stage 6 reads the link and the fraction instead"
    )]
    fn arc(&self, influence: &ChainInfluence) -> Option<f32> {
        let link = self.links.iter().find(|link| link.from == influence.link)?;
        Some(link.start + influence.within * link.length)
    }
}

impl Link {
    /// This point projected onto this link: how far along it, clamped to the
    /// link, and how far the point then is from it.
    ///
    /// The distance is squared, because nothing compares it to anything but
    /// another of the same and a square root buys only its own rounding.
    fn projection(&self, point: [f32; 2]) -> Option<(ChainInfluence, f32)> {
        // Measured from the joint this link leaves, which is where its
        // direction and its length were taken from.
        let offset = [point[0] - self.at[0], point[1] - self.at[1]];
        let along = offset[0] * self.direction[0] + offset[1] * self.direction[1];
        // **Clamped to the link**, which is where a point past either end of
        // the whole chain gets an end joint rather than an extrapolation.
        let within = (along / self.length).clamp(0.0, 1.0);
        if !within.is_finite() {
            return None;
        }
        let reach = within * self.length;
        let nearest = [
            self.at[0] + self.direction[0] * reach,
            self.at[1] + self.direction[1] * reach,
        ];
        let span = [point[0] - nearest[0], point[1] - nearest[1]];
        let distance = span[0] * span[0] + span[1] * span[1];
        distance.is_finite().then_some((
            ChainInfluence {
                link: self.from,
                within,
            },
            distance,
        ))
    }
}

#[cfg(test)]
mod tests {
    use rigel_format::{
        CompositionMode, Extensions, Id, Mesh, Node, Part, Preserved, Puppet, TextureFlip,
        Transform,
    };

    use super::*;
    use crate::resolve::Resolved;

    /// A cage of a stated resolution over a stated extent, at the origin.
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

    /// A chain whose joints sit at the stated rest positions, at the origin.
    fn chain(id: u64, parent: u64, joints: Vec<[f64; 2]>) -> Node {
        node(
            id,
            parent,
            NodeBody::ChainDeformer(rigel_format::ChainDeformer {
                joints: joints
                    .into_iter()
                    .enumerate()
                    .map(|(at, position)| rigel_format::Joint {
                        id: Id(500 + at as u64),
                        position,
                    })
                    .collect(),
            }),
        )
    }

    /// A part whose mesh is exactly the vertices given, at the origin.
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
                texture: Id(900),
                texture_flip: TextureFlip::default(),
                opacity: rigel_format::DEFAULT_OPACITY,
                blend_mode: rigel_format::BlendMode::Normal,
                masks: Vec::new(),
                provenance: None,
            }),
        )
    }

    fn node(id: u64, parent: u64, body: NodeBody) -> Node {
        Node {
            id: Id(id),
            parent: Id(parent),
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

    /// A puppet that is nothing but a tree. Every fixture here is about where
    /// a point sits, so it carries no parameter, no binding and no texture.
    fn puppet(nodes: Vec<Node>) -> Puppet {
        Puppet {
            id: Id(1),
            name: String::from("influence"),
            high_water_mark: 1_000,
            root: nodes[0].id,
            gravity: 1.0,
            composition_mode: CompositionMode::Sum,
            declared_version: None,
            nodes,
            parameters: Vec::new(),
            bindings: Vec::new(),
            animations: Vec::new(),
            channel_mappings: Vec::new(),
            textures: Vec::new(),
            extensions: Extensions::default(),
            preserved: Preserved::default(),
        }
    }

    /// Where one node's points start in what one deformer derived, by node
    /// identifier — which is what every assertion below reads.
    fn run(derived: &Derivation, deformer: u64, node: u64) -> (&Influences, usize) {
        let found = derived
            .deformers
            .iter()
            .find(|deformer_| deformer_.node.0 == index(deformer))
            .unwrap_or_else(|| panic!("node {deformer} is a deformer that derived something"));
        let run = found
            .beneath
            .iter()
            .find(|run| run.node.0 == index(node))
            .unwrap_or_else(|| panic!("node {node} has points beneath node {deformer}"));
        (&found.influences, run.at)
    }

    /// One node's points beneath a cage.
    fn beneath(
        derived: &Derivation,
        deformer: u64,
        node: u64,
        points: usize,
    ) -> Vec<Option<CageInfluence>> {
        let (influences, at) = run(derived, deformer, node);
        let Influences::Cage {
            points: derived, ..
        } = influences
        else {
            panic!("node {deformer} is a cage");
        };
        derived[at..at + points].to_vec()
    }

    /// One node's points beneath a chain.
    fn along(
        derived: &Derivation,
        deformer: u64,
        node: u64,
        points: usize,
    ) -> Vec<Option<ChainInfluence>> {
        let (influences, at) = run(derived, deformer, node);
        let Influences::Chain {
            points: derived, ..
        } = influences
        else {
            panic!("node {deformer} is a chain deformer");
        };
        derived[at..at + points].to_vec()
    }

    /// One point's position along a chain, as a link and a fraction of it.
    fn at(link: u32, within: f32) -> Option<ChainInfluence> {
        Some(ChainInfluence { link, within })
    }

    /// Nodes are pushed in identifier order in every fixture here, and the
    /// first identifier is one, so a handle is its identifier less one.
    fn index(id: u64) -> usize {
        id as usize - 1
    }

    /// What install derived, read back off the resolution that holds it.
    fn derivation(puppet: &Puppet) -> Derivation {
        Resolved::of(puppet).0.influence
    }

    /// Two cells on each axis over a two-by-two extent centred on the origin,
    /// so a cell is one unit and a grid position is a whole number.
    fn unit_cage(vertices: Vec<[f64; 2]>) -> Puppet {
        puppet(vec![cage(1, 0, 3, 3, [2.0, 2.0]), part(2, 1, vertices)])
    }

    /// A point at the centre of a one-cell cage takes the cell's centre, and
    /// a point on a grid position takes that position exactly.
    #[test]
    fn a_points_cell_and_coordinates_come_off_the_rest_grid() {
        let found = derivation(&unit_cage(vec![
            [0.0, 0.0],
            [-1.0, -1.0],
            [-0.5, -0.25],
            [0.5, 0.5],
        ]));
        let influences = beneath(&found, 1, 2, 4);
        assert_eq!(
            influences[0],
            Some(CageInfluence {
                cell: [1, 1],
                coordinates: [0.0, 0.0]
            }),
            "the grid's centre is a grid position, not the inside of a cell"
        );
        assert_eq!(
            influences[1],
            Some(CageInfluence {
                cell: [0, 0],
                coordinates: [0.0, 0.0]
            }),
            "the first grid position"
        );
        assert_eq!(
            influences[2],
            Some(CageInfluence {
                cell: [0, 0],
                coordinates: [0.5, 0.75]
            })
        );
        assert_eq!(
            influences[3],
            Some(CageInfluence {
                cell: [1, 1],
                coordinates: [0.5, 0.5]
            })
        );
    }

    /// The far edge of the grid lands in the **last** cell at coordinate one,
    /// never in a cell past the end whose far corners do not exist.
    #[test]
    fn the_far_edge_lands_in_the_last_cell_rather_than_past_it() {
        let found = derivation(&unit_cage(vec![[1.0, 1.0]]));
        assert_eq!(
            beneath(&found, 1, 2, 1)[0],
            Some(CageInfluence {
                cell: [1, 1],
                coordinates: [1.0, 1.0]
            })
        );
    }

    /// **Outside the grid the cell is clamped and the coordinates are not.**
    /// The clause the later reconstruction's linear extrapolation rests on:
    /// a point one whole cell beyond an edge reads as coordinate two, and one
    /// before the first edge as minus one.
    #[test]
    fn outside_the_grid_the_cell_is_clamped_and_the_coordinates_are_not() {
        let found = derivation(&unit_cage(vec![[2.0, 2.0], [-2.0, -2.0], [5.5, -1.0]]));
        let influences = beneath(&found, 1, 2, 3);
        assert_eq!(
            influences[0],
            Some(CageInfluence {
                cell: [1, 1],
                coordinates: [2.0, 2.0]
            }),
            "a point one cell past the far edge extrapolates from the last cell"
        );
        assert_eq!(
            influences[1],
            Some(CageInfluence {
                cell: [0, 0],
                coordinates: [-1.0, -1.0]
            }),
            "a point one cell before the first edge extrapolates from the first"
        );
        assert_eq!(
            influences[2],
            Some(CageInfluence {
                cell: [1, 0],
                coordinates: [5.5, 0.0]
            }),
            "each axis is clamped on its own"
        );
    }

    /// Far outside is still extrapolation and never a saturated cell: the
    /// coordinates grow without bound while the cell stays the edge one.
    #[test]
    fn a_point_far_outside_keeps_growing_coordinates() {
        let found = derivation(&unit_cage(vec![[1.0e6, 0.0]]));
        let influence = beneath(&found, 1, 2, 1)[0].expect("a finite point is located");
        assert_eq!(influence.cell, [1, 1]);
        assert!(influence.coordinates[0] > 999_000.0);
    }

    /// Far enough outside, the coordinate leaves `f32` — and a coordinate
    /// that saturated to infinity is not a coordinate.
    ///
    /// The division is in `f64` and `1e10 / 1e-30` is finite there, so the
    /// guard before the narrowing passes and the one after it is what
    /// refuses: the row is *a rest point that is not finite takes nothing,
    /// and its neighbours are unaffected*, and infinite bilinear coordinates
    /// make infinite weights whose product with a zero grid offset is a
    /// `NaN` — an **undeformed** cage dropping its art onto the node's
    /// origin.
    ///
    /// Nothing here is degenerate by any rule: `cage-extent-positive` wants
    /// a finite positive extent and `1e-30` is an ordinary `f32`, so this is
    /// a file a load accepts.
    #[test]
    fn a_coordinate_that_saturates_when_narrowed_takes_nothing() {
        let subject = puppet(vec![
            cage(1, 0, 2, 2, [1.0e-30, 1.0e-30]),
            part(2, 1, vec![[1.0e10, 0.0], [0.0, 0.0]]),
        ]);
        let found = derivation(&subject);
        let influences = beneath(&found, 1, 2, 2);
        assert_eq!(
            influences[0], None,
            "a bilinear coordinate that is not finite once narrowed was kept"
        );
        assert!(
            influences[1].is_some(),
            "the neighbouring point took nothing, so the fallback is not per point"
        );
    }

    /// A point outside the extent is counted, and one inside is not — the
    /// only route by which a bug report could show the extrapolation happened
    /// (`INF-7`).
    #[test]
    fn points_outside_the_extent_are_counted_and_points_inside_are_not() {
        assert_eq!(derivation(&unit_cage(vec![[0.5, 0.5]])).outside, 0);
        assert_eq!(derivation(&unit_cage(vec![[0.5, 9.0]])).outside, 1);
        assert_eq!(
            derivation(&unit_cage(vec![[0.5, 9.0], [-9.0, 0.0], [0.0, 0.0]])).outside,
            2
        );
    }

    /// The counter is about **art** that overhangs a cage, so a node whose
    /// own origin sits outside one does not move it (`INF-7`).
    ///
    /// The part sits well outside the grid and carries one vertex that lands
    /// back at the grid's centre, so the two passes disagree and a build
    /// counting either one alone is distinguishable from a build counting
    /// both.
    #[test]
    fn a_node_origin_outside_the_extent_is_not_a_point_outside_it() {
        let mut subject = unit_cage(vec![[-9.0, 0.0]]);
        subject.nodes[1].transform.translation = [9.0, 0.0];
        assert_eq!(
            derivation(&subject).outside,
            0,
            "the node's own origin was counted as a point of the art outside the extent"
        );
    }

    /// Influence is derived in the **deformer's** own node space, so every
    /// transform between the two reaches the point first.
    ///
    /// The vertex is at the part's origin and the part sits a quarter of the
    /// grid along each axis, so what is asserted is the translation; the
    /// scale is there to fail a build that applied the transform to the grid
    /// instead of to the point.
    #[test]
    fn a_point_is_located_through_the_transforms_between_it_and_the_cage() {
        let mut subject = unit_cage(vec![[0.0, 0.0]]);
        subject.nodes[1].transform.translation = [0.5, -0.25];
        subject.nodes[1].transform.scale = [2.0, 2.0];
        assert_eq!(
            beneath(&derivation(&subject), 1, 2, 1)[0],
            Some(CageInfluence {
                cell: [1, 0],
                coordinates: [0.5, 0.75]
            }),
            "the part's own translation is where its vertex sits in the cage"
        );
    }

    /// A cage's own grid points are **not beneath itself** — they are beneath
    /// whatever encloses it, which is the reading the install-work charge
    /// takes.
    #[test]
    fn a_cage_derives_nothing_for_its_own_points_and_something_for_an_inner_cages() {
        let subject = puppet(vec![
            cage(1, 0, 3, 3, [2.0, 2.0]),
            cage(2, 1, 2, 2, [1.0, 1.0]),
        ]);
        let found = derivation(&subject);
        assert_eq!(
            found.derivations, 4,
            "the inner cage's four points, each under the outer cage once"
        );
        let influences = beneath(&found, 1, 2, 4);
        assert_eq!(
            influences[0],
            Some(CageInfluence {
                cell: [0, 0],
                coordinates: [0.5, 0.5]
            })
        );
        assert!(
            !found
                .deformers
                .iter()
                .any(|deformer| deformer.node.0 == index(2) && !deformer.beneath.is_empty()),
            "the inner cage encloses nothing"
        );
    }

    /// Nesting multiplies: a point beneath two cages is derived under each,
    /// and each derivation is from the point's **rest** position.
    #[test]
    fn a_point_beneath_two_cages_is_derived_under_each() {
        let subject = puppet(vec![
            cage(1, 0, 3, 3, [2.0, 2.0]),
            cage(2, 1, 3, 3, [4.0, 4.0]),
            part(3, 2, vec![[0.5, 0.0], [0.25, 0.0]]),
        ]);
        let found = derivation(&subject);
        assert_eq!(
            found.derivations,
            2 * 2 + 9,
            "two vertices under two cages, and the inner cage's nine points \
             under the outer one"
        );
        assert_eq!(
            beneath(&found, 1, 3, 2)[0],
            Some(CageInfluence {
                cell: [1, 1],
                coordinates: [0.5, 0.0]
            }),
            "the outer cage, whose cell is one unit"
        );
        assert_eq!(
            beneath(&found, 2, 3, 2)[0],
            Some(CageInfluence {
                cell: [1, 1],
                coordinates: [0.25, 0.0]
            }),
            "the inner cage, whose cell is two units"
        );
    }

    /// A composite between a part and its cage is walked through: what
    /// decides is the deformers on the path, never how many nodes are on it.
    #[test]
    fn a_node_that_bends_nothing_is_walked_through() {
        let subject = puppet(vec![
            cage(1, 0, 3, 3, [2.0, 2.0]),
            node(
                2,
                1,
                NodeBody::Composite(rigel_format::Composite::default()),
            ),
            part(3, 2, vec![[0.5, 0.5]]),
        ]);
        let found = derivation(&subject);
        assert_eq!(found.derivations, 1);
        assert_eq!(
            beneath(&found, 1, 3, 1)[0],
            Some(CageInfluence {
                cell: [1, 1],
                coordinates: [0.5, 0.5]
            })
        );
    }

    /// **A degenerate cage derives nothing rather than dividing by zero.**
    /// Each of these is refused at load, so only a puppet nothing validated
    /// reaches the fallback — and install cannot fail
    /// ([I4](../../../docs/invariants.md)).
    #[test]
    fn a_degenerate_cage_derives_nothing() {
        let degenerate = [(1, 3, [2.0, 2.0]), (3, 1, [2.0, 2.0]), (0, 0, [2.0, 2.0])];
        for (rows, columns, extent) in degenerate {
            let subject = puppet(vec![
                cage(1, 0, rows, columns, extent),
                part(2, 1, vec![[0.0, 0.0]]),
            ]);
            let found = derivation(&subject);
            assert_eq!(
                found.derivations, 0,
                "a cage of {rows} by {columns} has no cell to locate a point in"
            );
            assert!(found.deformers.is_empty());
        }
    }

    /// An extent that is zero, negative, not finite, or small enough that one
    /// cell is not a normal number at the precision the pass evaluates in.
    #[test]
    fn a_cage_whose_cell_is_not_a_normal_positive_number_derives_nothing() {
        let degenerate = [
            [0.0, 2.0],
            [2.0, 0.0],
            [-2.0, 2.0],
            [f64::INFINITY, 2.0],
            [f64::NAN, 2.0],
            [1.0e-40, 2.0],
        ];
        for extent in degenerate {
            let subject = puppet(vec![cage(1, 0, 3, 3, extent), part(2, 1, vec![[0.0, 0.0]])]);
            let found = derivation(&subject);
            assert_eq!(
                found.derivations, 0,
                "an extent of {extent:?} gives a cell the derivation divides by"
            );
        }
    }

    /// **A point that is not finite takes nothing, and its neighbours are
    /// unaffected.** The fallback is per point, not per node.
    #[test]
    fn a_non_finite_point_takes_nothing_and_its_neighbours_are_unaffected() {
        let found = derivation(&unit_cage(vec![
            [0.5, 0.5],
            [f64::NAN, 0.0],
            [f64::INFINITY, 0.0],
            [0.25, 0.25],
        ]));
        let influences = beneath(&found, 1, 2, 4);
        assert!(influences[0].is_some());
        assert_eq!(influences[1], None);
        assert_eq!(influences[2], None);
        assert_eq!(
            influences[3],
            Some(CageInfluence {
                cell: [1, 1],
                coordinates: [0.25, 0.25]
            })
        );
        assert_eq!(
            found.derivations, 4,
            "a point that reached a fallback was still a point-pass"
        );
    }

    /// A node whose transform overflows on the way up takes nothing from the
    /// deformer above it, rather than reaching one with a point that is not a
    /// number.
    ///
    /// Its points are **absent** from what the cage derived rather than
    /// present and empty, which is the fallback the module header states: the
    /// walk never starts, so no point-pass is counted either.
    #[test]
    fn a_relative_transform_that_overflows_takes_nothing() {
        let mut subject = unit_cage(vec![[1.0, 1.0]]);
        subject.nodes[1].transform.scale = [f64::MAX, f64::MAX];
        let found = derivation(&subject);
        assert_eq!(found.derivations, 0);
        assert!(
            found.deformers[0].beneath.is_empty(),
            "the part is absent from what the cage above it derived"
        );
    }

    /// A parent chain that is a cycle terminates rather than hanging — the
    /// validator names it, and install runs on whatever it was given.
    #[test]
    fn a_cycle_in_the_parent_chain_terminates() {
        let mut subject = puppet(vec![
            cage(1, 2, 3, 3, [2.0, 2.0]),
            cage(2, 1, 3, 3, [2.0, 2.0]),
            part(3, 1, vec![[0.0, 0.0]]),
        ]);
        subject.nodes[0].parent = Id(2);
        let found = derivation(&subject);
        assert!(found.derivations < 1_000);
    }

    /// The cell's corners are its row-major grid indices, which is what a
    /// deformation binding on a cage stores values against.
    #[test]
    fn a_cells_corner_is_its_row_major_index() {
        let influence = CageInfluence {
            cell: [2, 3],
            coordinates: [0.0, 0.0],
        };
        assert_eq!(influence.corner(5), 17);
    }

    // ------------------------------------------------------- chain deformer

    /// Three joints at four units' spacing along `+y`, which is puppet-down,
    /// over a part whose vertices the test states. Every expectation below is
    /// worked out by hand on it.
    fn straight_chain(vertices: Vec<[f64; 2]>) -> Puppet {
        puppet(vec![
            chain(1, 0, vec![[0.0, 0.0], [0.0, 4.0], [0.0, 8.0]]),
            part(2, 1, vertices),
        ])
    }

    /// A point's position along the rest polyline is the link it falls in and
    /// how far along that link — the arc length, in the form a driven length
    /// re-maps proportionally.
    #[test]
    fn a_points_position_along_the_rest_polyline_is_a_link_and_a_fraction() {
        let found = derivation(&straight_chain(vec![
            [0.0, 0.0],
            [0.0, 1.0],
            [0.0, 4.0],
            [0.0, 6.0],
            [0.0, 8.0],
        ]));
        let influences = along(&found, 1, 2, 5);
        assert_eq!(influences[0], at(0, 0.0), "the first joint");
        assert_eq!(influences[1], at(0, 0.25));
        assert_eq!(
            influences[2],
            at(0, 1.0),
            "a point on a joint takes the earlier of the two links it bounds"
        );
        assert_eq!(influences[3], at(1, 0.5));
        assert_eq!(influences[4], at(1, 1.0), "the last joint");
    }

    /// **Influence varies along the chain and not across it** (`CHN-6`): the
    /// perpendicular distance chooses a link and then leaves.
    #[test]
    fn perpendicular_distance_does_not_enter_the_position() {
        let found = derivation(&straight_chain(vec![[0.0, 2.0], [7.0, 2.0], [-7.0, 2.0]]));
        let influences = along(&found, 1, 2, 3);
        assert_eq!(influences[0], at(0, 0.5));
        assert_eq!(
            influences[1], influences[0],
            "a point to one side of the centre line takes the same position"
        );
        assert_eq!(influences[2], influences[0]);
    }

    /// **Past either end the position is clamped to the nearer end joint**
    /// (`CHN-5`), which is the opposite of a cage's unclamped coordinates:
    /// art before the root stays pinned and art past the tip swings rigidly,
    /// rather than being stretched by an extrapolated blend.
    #[test]
    fn past_either_end_the_position_is_clamped_to_the_nearer_end_joint() {
        let found = derivation(&straight_chain(vec![
            [0.0, -1.0],
            [0.0, -1000.0],
            [0.0, 9.0],
            [0.0, 1000.0],
            [3.0, -4.0],
        ]));
        let influences = along(&found, 1, 2, 5);
        assert_eq!(influences[0], at(0, 0.0), "one unit before the first joint");
        assert_eq!(influences[1], at(0, 0.0), "far before it, and no further");
        assert_eq!(influences[2], at(1, 1.0), "one unit past the last joint");
        assert_eq!(influences[3], at(1, 1.0), "far past it, and no further");
        assert_eq!(
            influences[4],
            at(0, 0.0),
            "off to one side and before the root is still the root"
        );
    }

    /// Arc length is what the position means, and it is recovered rather than
    /// stored twice.
    #[test]
    fn a_position_reads_back_as_an_arc_length_along_the_whole_polyline() {
        let subject = straight_chain(vec![[0.0, 1.0], [0.0, 6.0], [0.0, 99.0]]);
        let NodeBody::ChainDeformer(body) = &subject.nodes[0].body else {
            unreachable!("the fixture's first node is the chain");
        };
        let rest = ChainRest::of(body).expect("the polyline has links");
        let influences = along(&derivation(&subject), 1, 2, 3);
        let arcs: Vec<Option<f32>> = influences
            .iter()
            .map(|influence| influence.and_then(|influence| rest.arc(&influence)))
            .collect();
        assert_eq!(arcs, vec![Some(1.0), Some(6.0), Some(8.0)]);
    }

    /// A bent chain: each point takes the link it is nearest to, and the
    /// position within that link is measured along the link rather than along
    /// either axis.
    #[test]
    fn a_bent_chain_gives_each_point_the_link_it_is_nearest() {
        let subject = puppet(vec![
            chain(1, 0, vec![[0.0, 0.0], [0.0, 4.0], [4.0, 4.0]]),
            part(2, 1, vec![[0.0, 3.0], [2.0, 4.0], [3.5, 5.0]]),
        ]);
        let influences = along(&derivation(&subject), 1, 2, 3);
        assert_eq!(influences[0], at(0, 0.75));
        assert_eq!(influences[1], at(1, 0.5));
        assert_eq!(influences[2], at(1, 0.875));
    }

    /// A point is located in the **chain's** own node space, so every
    /// transform between it and the chain reaches it first.
    #[test]
    fn a_point_is_located_through_the_transforms_between_it_and_the_chain() {
        let mut subject = straight_chain(vec![[0.0, 0.0]]);
        subject.nodes[1].transform.translation = [0.0, 2.0];
        assert_eq!(along(&derivation(&subject), 1, 2, 1)[0], at(0, 0.5));
    }

    /// The search is one projection per link, which is what the install-work
    /// charge prices a pass under a chain at — and a point-pass is still one
    /// derivation however many links it searched.
    #[test]
    fn a_point_beneath_a_chain_is_one_derivation_whatever_the_joint_count() {
        let found = derivation(&straight_chain(vec![[0.0, 1.0], [0.0, 2.0]]));
        assert_eq!(found.derivations, 2);
        assert_eq!(
            found.outside, 0,
            "the out-of-extent counter is a cage's and a chain adds nothing to it"
        );
    }

    /// A chain owns no points of its own, so one inside another takes nothing
    /// from it — there is nothing to take.
    #[test]
    fn a_chain_inside_a_chain_derives_for_the_art_and_not_for_the_joints() {
        let subject = puppet(vec![
            chain(1, 0, vec![[0.0, 0.0], [0.0, 4.0], [0.0, 8.0]]),
            chain(2, 1, vec![[0.0, 0.0], [0.0, 2.0]]),
            part(3, 2, vec![[0.0, 1.0]]),
        ]);
        let found = derivation(&subject);
        assert_eq!(
            found.derivations, 2,
            "one vertex under two chains, and no joint is a point"
        );
        assert_eq!(along(&found, 1, 3, 1)[0], at(0, 0.25));
        assert_eq!(along(&found, 2, 3, 1)[0], at(0, 0.5));
    }

    /// **A degenerate chain derives nothing rather than dividing by a length
    /// of zero.** Each is refused at load, so only a puppet nothing validated
    /// reaches the fallback — and install cannot fail
    /// ([I4](../../../docs/invariants.md)).
    #[test]
    fn a_degenerate_chain_derives_nothing() {
        let degenerate = vec![
            vec![],
            vec![[0.0, 0.0]],
            vec![[0.0, 0.0], [0.0, 0.0]],
            // Finite, positive and not coincident, and its reciprocal
            // overflows all the same: the case the link floor exists for.
            vec![[0.0, 0.0], [0.0, 1.0e-300]],
            vec![[0.0, 0.0], [0.0, f64::NAN]],
            vec![[0.0, 0.0], [f64::INFINITY, 0.0]],
        ];
        for joints in degenerate {
            let subject = puppet(vec![
                chain(1, 0, joints.clone()),
                part(2, 1, vec![[0.0, 1.0]]),
            ]);
            let found = derivation(&subject);
            assert_eq!(
                found.derivations, 0,
                "joints at {joints:?} bound no link to measure a position along"
            );
            assert!(found.deformers.is_empty());
        }
    }

    /// **One link below the floor is left out of the search, and the links
    /// either side of it are not.** The fallback is per link, not per chain.
    #[test]
    fn a_single_degenerate_link_leaves_the_rest_of_the_polyline_searchable() {
        let subject = puppet(vec![
            chain(1, 0, vec![[0.0, 0.0], [0.0, 4.0], [0.0, 4.0], [0.0, 8.0]]),
            part(2, 1, vec![[0.0, 2.0], [0.0, 6.0]]),
        ]);
        let influences = along(&derivation(&subject), 1, 2, 2);
        assert_eq!(influences[0], at(0, 0.5));
        assert_eq!(
            influences[1],
            at(2, 0.5),
            "the link leaving the third joint, the coincident pair skipped"
        );
    }

    /// A point that is not finite takes nothing, and its neighbours are
    /// unaffected.
    #[test]
    fn a_non_finite_point_beneath_a_chain_takes_nothing() {
        let found = derivation(&straight_chain(vec![
            [0.0, 2.0],
            [f64::NAN, 2.0],
            [0.0, f64::INFINITY],
            [0.0, 6.0],
        ]));
        let influences = along(&found, 1, 2, 4);
        assert_eq!(influences[0], at(0, 0.5));
        assert_eq!(influences[1], None);
        assert_eq!(influences[2], None);
        assert_eq!(influences[3], at(1, 0.5));
    }

    /// A point equidistant from two links takes the **earlier** one, so the
    /// result is the data's rather than a traversal order's.
    #[test]
    fn a_tie_between_two_links_goes_to_the_earlier() {
        let subject = puppet(vec![
            chain(1, 0, vec![[-2.0, 0.0], [0.0, 0.0], [2.0, 0.0]]),
            part(2, 1, vec![[0.0, 5.0]]),
        ]);
        assert_eq!(along(&derivation(&subject), 1, 2, 1)[0], at(0, 1.0));
    }

    /// A cage and a chain over one part each derive their own, in their own
    /// form — the two kinds and no third.
    #[test]
    fn a_point_beneath_both_kinds_takes_one_influence_of_each() {
        let subject = puppet(vec![
            cage(1, 0, 3, 3, [2.0, 2.0]),
            chain(2, 1, vec![[0.0, 0.0], [0.0, 4.0]]),
            part(3, 2, vec![[0.0, 1.0]]),
        ]);
        let found = derivation(&subject);
        assert_eq!(found.derivations, 2, "one vertex, two enclosing deformers");
        assert_eq!(along(&found, 2, 3, 1)[0], at(0, 0.25));
        assert_eq!(
            beneath(&found, 1, 3, 1)[0],
            Some(CageInfluence {
                cell: [1, 1],
                coordinates: [0.0, 1.0]
            })
        );
    }

    /// A node that owns no points, so a deformer above it has nothing but its
    /// origin to derive.
    fn composite(id: u64, parent: u64, at: [f64; 2]) -> Node {
        let mut node = node(
            id,
            parent,
            NodeBody::Composite(rigel_format::Composite::default()),
        );
        node.transform.translation = at;
        node
    }

    /// One node's **own origin** beneath a cage.
    fn origin(derived: &Derivation, deformer: u64, node: u64) -> Option<CageInfluence> {
        let found = derived
            .deformers
            .iter()
            .find(|deformer_| deformer_.node.0 == index(deformer))
            .unwrap_or_else(|| panic!("node {deformer} is a deformer that derived something"));
        let at = found
            .origins
            .iter()
            .find(|origin| origin.node.0 == index(node))
            .unwrap_or_else(|| panic!("node {node}'s origin is beneath node {deformer}"))
            .at;
        let Influences::Cage { points, .. } = &found.influences else {
            panic!("node {deformer} is a cage");
        };
        points[at]
    }

    /// **Every** node beneath a deformer has its own origin derived, a node
    /// owning no points included — *everything beneath a deformer passes
    /// through its map: mesh vertices, and each descendant node's own origin*
    /// (`docs/requirements/deformation.md`).
    ///
    /// The composite owns nothing and is not in `beneath` at all; without an
    /// origin of its own it would take nothing from the cage above it, which
    /// is `DEF-7`'s wrong build.
    #[test]
    fn every_node_beneath_a_deformer_has_its_own_origin_derived() {
        let subject = puppet(vec![
            cage(1, 0, 3, 3, [2.0, 2.0]),
            composite(2, 1, [0.5, 0.0]),
            part(3, 2, vec![[0.0, 0.0]]),
        ]);
        let found = derivation(&subject);
        assert_eq!(
            found.origin_derivations, 2,
            "two nodes beneath the cage, so two node-passes"
        );
        assert_eq!(
            found.derivations, 1,
            "one vertex beneath one deformer, and an origin is not a point-pass"
        );
        assert_eq!(
            origin(&found, 1, 2),
            Some(CageInfluence {
                cell: [1, 1],
                coordinates: [0.5, 0.0],
            }),
            "the composite's own origin, which no point of the puppet shares"
        );
        assert!(
            found.deformers[0]
                .beneath
                .iter()
                .all(|run| run.node.0 != index(2)),
            "the composite owns no points, so it is in the origin list alone"
        );
    }

    /// A node's origin takes the **same** influence a vertex sitting there
    /// takes: it is a point in the deformer's space like any other, derived
    /// by the same code against the same rest geometry.
    ///
    /// The part's one vertex is at its own origin, so the two are one point
    /// and any difference between them is the derivation disagreeing with
    /// itself.
    #[test]
    fn a_node_origin_takes_the_same_influence_as_a_vertex_at_that_place() {
        // The part sits half a cell further along axis one than the
        // composite, so its origin is its own place in the grid and not an
        // ancestor's.
        let mut under = part(3, 2, vec![[0.0, 0.0]]);
        under.transform.translation = [0.0, 0.5];
        let subject = puppet(vec![
            cage(1, 0, 3, 3, [2.0, 2.0]),
            composite(2, 1, [0.5, 0.0]),
            under,
        ]);
        let found = derivation(&subject);
        assert_eq!(
            origin(&found, 1, 3),
            beneath(&found, 1, 3, 1)[0],
            "the part's origin and the vertex standing on it were located \
             differently"
        );
        assert_eq!(
            origin(&found, 1, 3),
            Some(CageInfluence {
                cell: [1, 1],
                coordinates: [0.5, 0.5],
            }),
            "and the hand-derived place both of them sit in"
        );
    }
}

/// The store's side of `rigel_format`'s derived-influence limit.
///
/// `LimitKind::DerivedInfluenceBytes` is charged at **load**, from stored
/// counts, because install cannot fail (`I4`) — so the loader has to know what
/// an entry here costs without being able to see this module.
/// `rigel-format` depends on nothing in this crate and must not, so the figure
/// lives there and the contract is asserted from here: an entry that outgrows
/// it makes a limit stated in bytes measure a store that no longer exists, and
/// under-charging is the hole the limit exists to close
/// (`docs/evaluation.md`, *Install derivation*).
///
/// A failure here is not a reason to change the assertion. It is a reason to
/// raise `DERIVED_INFLUENCE_ENTRY_BYTES` and re-derive the figure beside it,
/// which is the memory argument that figure was set by.
#[cfg(test)]
mod charged_bytes {
    use super::*;
    use rigel_format::{DERIVED_INFLUENCE_ENTRY_BYTES, DERIVED_INFLUENCE_NODE_PASS_BYTES};

    /// One point-pass is one entry, of whichever kind the deformer above it
    /// is, and the charge is the **wider** of the two.
    #[test]
    fn a_point_pass_entry_is_within_its_charge() {
        let charged = DERIVED_INFLUENCE_ENTRY_BYTES as usize;
        let cage = std::mem::size_of::<Option<CageInfluence>>();
        let chain = std::mem::size_of::<Option<ChainInfluence>>();
        assert!(
            cage <= charged,
            "a cage's entry is {cage} bytes against a charge of {charged}"
        );
        assert!(
            chain <= charged,
            "a chain's entry is {chain} bytes against a charge of {charged}"
        );
    }

    /// One node-pass holds a record locating that node's run of entries and a
    /// record locating its own origin's, beyond the origin entry itself.
    #[test]
    fn the_node_pass_bookkeeping_is_within_its_charge() {
        let charged = DERIVED_INFLUENCE_NODE_PASS_BYTES as usize;
        let held = std::mem::size_of::<Beneath>() + std::mem::size_of::<OriginBeneath>();
        assert!(
            held <= charged,
            "a node-pass keeps {held} bytes of bookkeeping against a charge of \
             {charged}"
        );
    }
}
