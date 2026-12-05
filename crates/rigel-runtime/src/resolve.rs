//! Every stored identifier, resolved to a handle **once, at install**.
//!
//! This is [I3](../../../docs/invariants.md)'s other half. The invariant binds
//! what is written to a file — every stored reference is by stable identifier
//! — and says in the same breath that in memory the opposite is required:
//! *resolving identifiers down to handles or indices once at load is required,
//! because nothing in the frame loop may resolve by name.* What is here is that
//! resolution, and [`crate::Counters::name_resolutions`] is what proves the
//! frame loop does none of its own.
//!
//! # What a handle is an index into
//!
//! A [`NodeHandle`] indexes [`rigel_format::Puppet::nodes`] in its **stored**
//! order, and so do the per-node rows here. Draw order is a separate list,
//! [`Resolved::preorder`], because the stored order and the tree's preorder are
//! the same thing only in a canonical file and this type is built from whatever
//! a caller installed. The same holds for parameters and animations: the handle
//! is the stored position, and the orders anything presents are their own
//! lists.
//!
//! # Tolerant of a puppet nothing validated
//!
//! [`crate::Runtime::install`] cannot fail ([I4](../../../docs/invariants.md),
//! `docs/runtime.md`), and it takes a [`rigel_format::Puppet`] a caller may
//! have built or edited rather than loaded. So a reference that resolves to
//! nothing becomes `None` rather than a panic, and the preorder walk is
//! cycle-tolerant in the way `rigel_format`'s canonical writer already has to
//! be — a tree that is not one must come out as some order rather than as a
//! hang. A file that came through [`rigel_format::load`] cannot reach any of
//! those branches, because `reference-resolves`, `tree-acyclic` and
//! `exactly-one-root` are validation rules.
//!
//! # Why so much of this is not read yet
//!
//! The pass is built one stage per task (`docs/wip/s4-evaluation-pass.md`), and
//! this is the resolution every stage reads **through**. Stages 1 and 2 read
//! the response curves, the ranges, the base drivers and the track order; the
//! masks, the textures, the binding values and the physics outputs are stages
//! 3 to 6's. A row that nothing reads today is a reference that would
//! otherwise be resolved inside the frame loop by the task that needs it,
//! which is the thing the counter exists to catch. The module-wide `allow`
//! goes when the last stage lands.

#![allow(dead_code)]

use rigel_format::{
    BindingKind, BindingValues, BlendMode, EndBehaviour, Id, Interpolation, NodeBody, OutputSource,
    Puppet,
};

use crate::handle::{AnimationHandle, ChannelHandle, NodeHandle, ParameterHandle};
use crate::influence::{self, Derivation};
use crate::pose::{AccumulatedTransform, PosedTransform};

/// One node, with every identifier it carries already resolved.
pub(crate) struct ResolvedNode {
    pub(crate) id: Id,
    /// The containing node, or `None` for a root.
    ///
    /// **Resolved through an entry of an unfamiliar kind**, which is
    /// transparent here rather than opaque: a part beneath a kind this build
    /// cannot read is still beneath whatever deformers stand above that entry
    /// (`UNK-1`, `UNK-5`). The entry itself contributes nothing — no
    /// transform, no displacement, no containment of its own — because
    /// nothing in it may be interpreted ([I1](../../../docs/invariants.md)),
    /// so it is exactly an identity link in the chain.
    /// `rigel_format::install_work` already prices such a file this way.
    pub(crate) parent: Option<NodeHandle>,
    /// How many points this node **owns** — a part's mesh vertices, or a
    /// cage's grid points. Zero for a kind that owns none, which is what makes
    /// a composite's or a physics node's deformation an empty slice rather
    /// than a special case.
    pub(crate) vertices: usize,
    /// The part this one is masked by, resolved from `Part::mask`.
    pub(crate) mask: Option<NodeHandle>,
    /// Which texture a part references, as a position in
    /// [`rigel_format::Puppet::textures`]. A part **references** a texture and
    /// never owns one, so this is a reference like any other and is resolved
    /// like one.
    pub(crate) texture: Option<usize>,
    /// The one parameter a physics node drives, resolved from
    /// `PhysicsNode::output`. `None` for every other kind, and for a physics
    /// node driving nothing (`PHYS-4`).
    pub(crate) drives: Option<ParameterHandle>,
    /// The bindings whose target is this node, **in ascending binding
    /// identifier** — the order `docs/evaluation.md` fixes every sum at stage 4
    /// in, so that the order is the file's and never a collection's iteration.
    pub(crate) bindings: Vec<usize>,
}

/// One physics node, with its constants narrowed and its output resolved.
///
/// Held as a **dense list of its own**, beside the nodes, because the
/// simulation's running state is one entry per physics node and a buffer with
/// a hole per part is a buffer that grows with the artwork rather than with
/// the rig (`docs/concerns/performance.md`, *Physics timing*).
pub(crate) struct ResolvedPhysics {
    /// The node this is the body of, which is the node the simulation
    /// displaces and whose own previous-frame transform it reads. **A physics
    /// node reads no node but its own** (`PHYS-1`).
    pub(crate) node: NodeHandle,
    /// Rest distance from the anchor to the bob, in puppet pixels.
    pub(crate) length: f32,
    /// This node's multiplier on the puppet's gravity.
    pub(crate) gravity: f32,
    /// The restoring spring's resonant frequency, in Hz.
    pub(crate) frequency: f32,
    pub(crate) angle_damping: f32,
    pub(crate) length_damping: f32,
    /// The one parameter this node drives, or `None` — driving nothing is
    /// ordinary and never a defect (`PHYS-4`).
    pub(crate) drives: Option<ParameterHandle>,
    /// Per axis of that parameter, which simulated quantity drives it.
    ///
    /// `one-entry-per-axis` makes this exactly as long as the parameter's axes
    /// for a validated file; install cannot fail, so the pass reads it by
    /// position and an axis with no entry is driven by nothing.
    pub(crate) sources: Vec<OutputSource>,
    /// Per axis, the gain from that quantity onto it, narrowed to the
    /// precision the pass evaluates in.
    pub(crate) scales: Vec<f32>,
}

/// One parameter, with what the pass needs of it.
pub(crate) struct ResolvedParameter {
    pub(crate) id: Id,
    /// One or two. Every value this parameter carries has exactly this many
    /// coordinates (`docs/format.md`, `one-coordinate-per-axis`).
    pub(crate) axes: usize,
    /// Each axis's declared range, narrowed to the precision the pass
    /// evaluates in and **ordered low to high**, so stage 2's clamp needs no
    /// guard against a file that stored them the other way round.
    pub(crate) ranges: Vec<[f32; 2]>,
    /// The channel mapping that feeds this parameter, as a position in
    /// [`Resolved::mappings`].
    ///
    /// `at-most-one-base-driver` makes this at most one for a validated file;
    /// where a caller installed a puppet carrying two, the last one stored
    /// wins and nothing panics, because install cannot fail.
    pub(crate) mapping: Option<usize>,
    /// The keypoint grid stage 3 interpolates over, **derived here**.
    ///
    /// `docs/evaluation.md` section 3: the grid is derived rather than
    /// declared, and deriving it is exactly the kind of work that may not
    /// happen in the frame loop (`docs/concerns/performance.md`).
    pub(crate) grid: Grid,
    /// Whether a physics node drives this parameter, which is the other kind
    /// of base driver the format defines (`docs/evaluation.md`).
    pub(crate) driven_by_physics: bool,
    /// The physics node that drives it, as a position in
    /// [`Resolved::physics`].
    pub(crate) physics: Option<usize>,
}

/// A parameter's keypoints, as the grid stage 3 interpolates over.
///
/// **Derived, never declared** (`docs/evaluation.md`, section 3): each axis's
/// coordinate set is the distinct coordinates the stored keypoints carry on
/// that axis, and the grid is their cross product. Nothing in the file states
/// it and the validator refuses no parameter for the shape of it — *four
/// bilinearly* is satisfiable only because of this, since nothing else made
/// four keypoints exist around a value.
///
/// **A grid position with no stored keypoint is legal**, and
/// [`Grid::keypoints`] holds `None` there. Bilinear always has four corners;
/// the ones nothing is stored at take the **separable extension** of the ones
/// that are, which is [`Fill`] and is derived here for the same reason this is.
///
/// # Why the coordinates stay at the stored precision
///
/// The pass evaluates in `f32` and the stored form is `f64`, and the narrowing
/// happens **where a stored number becomes an evaluated one** — which for a
/// binding is its interpolated contribution, not the grid it was interpolated
/// over. Deriving the coordinate set after narrowing would also merge two
/// stored coordinates that differ only below `f32`, which is a grid the file
/// does not describe.
pub(crate) struct Grid {
    /// Per axis, in axis order: the distinct coordinates the stored keypoints
    /// carry on that axis, **ascending**. Empty for a parameter with no
    /// keypoints, which makes every binding on it contribute nothing.
    pub(crate) coordinates: Vec<Vec<f64>>,
    /// Which stored keypoint sits at each grid position, as a position in
    /// `Parameter::keypoints` — which is the position a binding's values are
    /// indexed by (`docs/format.md`: one entry per keypoint of the parameter).
    ///
    /// Ordered by grid position: axis zero major, so that ascending position
    /// here is ascending keypoint position lexicographically, which is the
    /// order the file already stores its keypoints in.
    pub(crate) keypoints: Vec<Option<u32>>,
}

impl Grid {
    /// How many coordinates the last axis carries, which is the stride
    /// between two grid rows. One for a one-dimensional parameter.
    pub(crate) fn stride(&self) -> usize {
        match self.coordinates.len() {
            0 | 1 => 1,
            _ => self.coordinates[1].len(),
        }
    }

    /// Which coordinate of each axis a grid position names.
    ///
    /// The inverse of the layout [`Grid::keypoints`] is ordered in, and what
    /// [`Fill`] is indexed by: axis zero major, so a position is a row and a
    /// column. The second is always zero on a one-dimensional parameter, which
    /// has one coordinate per position and so no position to fill.
    pub(crate) fn position(&self, cell: usize) -> (usize, usize) {
        let stride = self.stride();
        (cell / stride, cell % stride)
    }
}

/// The separable extension of one binding's stored values, derived at install.
///
/// `docs/evaluation.md` section 3: a **stored** grid position is used exactly
/// as stored and nothing is derived for it, while an **unstored** one takes the
/// value the stored positions imply if the two axes do not interact — the
/// least-squares fit of `f(u, v) = a(u) + b(v)`, per component, over the
/// positions this binding carries a value at.
///
/// What is held is `a` and `b` rather than the filled positions themselves.
/// There are at most `rows + columns` of those and up to `rows * columns`
/// positions, the two are the same size on the grids this is for, and reading
/// one is then an add rather than a search — which is what the frame loop
/// needs (`docs/concerns/performance.md`).
///
/// **The identity is not here.** It survives only where nothing is stored to
/// extend from, which is a binding with no [`Fill`] at all: a corner that finds
/// neither a stored value nor a fill contributes `0` to translation, rotation
/// and a deformation offset and `1` to scale, as it did before the extension
/// existed.
pub(crate) struct Fill {
    /// How many numbers one keypoint's value carries: five for a transform —
    /// two of translation, one rotation, two of scale — and two per vertex for
    /// a deformation.
    components: usize,
    /// `a(u)`: one block of [`Fill::components`] per axis-zero coordinate.
    rows: Vec<f64>,
    /// `b(v)`: one block per axis-one coordinate.
    columns: Vec<f64>,
}

impl Fill {
    /// Where a **joint** binding's two components live in a block: the bend
    /// at the joint, and the scale on the length of the link leaving it.
    const ANGLE: usize = 0;
    const LENGTH: usize = 1;

    /// Where an **opacity** binding's one component lives in a block. One
    /// number per keypoint, so the block is a single value and the constant
    /// exists to say which one rather than to choose between several.
    const OPACITY: usize = 0;

    /// Where a transform binding's five components live in a block.
    const TRANSLATION_X: usize = 0;
    const TRANSLATION_Y: usize = 1;
    const ROTATION: usize = 2;
    const SCALE_X: usize = 3;
    const SCALE_Y: usize = 4;

    /// A transform binding's extended value at an unstored grid position, in
    /// the order [`Fill::TRANSLATION_X`] and its siblings name.
    ///
    /// `None` where this fill does not reach that position, which a position
    /// outside the grid would be and nothing in the pass asks for.
    pub(crate) fn transform(&self, position: (usize, usize)) -> Option<[f64; 5]> {
        Some([
            self.at(position, Self::TRANSLATION_X)?,
            self.at(position, Self::TRANSLATION_Y)?,
            self.at(position, Self::ROTATION)?,
            self.at(position, Self::SCALE_X)?,
            self.at(position, Self::SCALE_Y)?,
        ])
    }

    /// A joint binding's extended angle and length scale at an unstored grid
    /// position.
    ///
    /// `None` where this fill does not reach that position, which nothing in
    /// the pass asks for.
    pub(crate) fn joint(&self, position: (usize, usize)) -> Option<[f64; 2]> {
        Some([
            self.at(position, Self::ANGLE)?,
            self.at(position, Self::LENGTH)?,
        ])
    }

    /// An opacity binding's extended factor at an unstored grid position.
    ///
    /// **This is the value `OPA-8` is about.** A stored factor is bounded at
    /// both ends by the validator; a completed one is not, because the fit is
    /// over the stored values and not inside their range — so this may return
    /// `1.625` from a file in which every stored number is inside `[0, 1]`.
    /// What bounds it is the clamp stage 4 applies as the factor enters the
    /// product, and clamping here instead would make the fit disagree with
    /// itself at a stored position.
    pub(crate) fn opacity(&self, position: (usize, usize)) -> Option<f64> {
        self.at(position, Self::OPACITY)
    }

    /// A deformation binding's extended offset for one vertex at an unstored
    /// grid position.
    ///
    /// `None` where the fit does not cover that vertex, which is reachable
    /// only for a binding whose stored values disagree about how many vertices
    /// they carry — `value-count` refuses that, and an offset the fit does not
    /// cover contributes nothing rather than a number derived from one
    /// keypoint.
    pub(crate) fn offset(&self, position: (usize, usize), vertex: usize) -> Option<[f64; 2]> {
        Some([
            self.at(position, vertex * 2)?,
            self.at(position, vertex * 2 + 1)?,
        ])
    }

    fn at(&self, (row, column): (usize, usize), component: usize) -> Option<f64> {
        if component >= self.components {
            return None;
        }
        let row = self.rows.get(row * self.components + component)?;
        let column = self.columns.get(column * self.components + component)?;
        Some(row + column)
    }
}

/// One binding, with its parameter and its target resolved.
pub(crate) struct ResolvedBinding {
    pub(crate) id: Id,
    pub(crate) kind: BindingKind,
    /// The parameter this binding reads.
    pub(crate) parameter: Option<ParameterHandle>,
    /// The node this binding drives.
    pub(crate) target: Option<NodeHandle>,
    /// The **joint** this binding drives, as a position in the flat
    /// per-joint buffers [`Resolved::chains`] lays out.
    ///
    /// A `joint` binding names one joint by identifier and a joint is not a
    /// node, so its target never resolves to a [`NodeHandle`] and no node's
    /// binding list carries it — [`Resolved::joint_bindings`] is where stage
    /// 4 finds it instead. `None` for every other kind, and for a joint
    /// binding naming a joint no chain carries.
    pub(crate) joint: Option<usize>,
    /// Skipped at stage 3, contributing nothing, while remaining in the file
    /// and in the interface (`docs/evaluation.md`, *What a stale binding
    /// does*).
    pub(crate) stale: bool,
    /// Where this binding sits in [`rigel_format::Puppet::bindings`], so a
    /// stage reaches its stored values without searching for it.
    pub(crate) stored: usize,
    /// What this binding is worth at the grid positions it stores no value
    /// at — the separable extension of the ones it does.
    ///
    /// `None` where there is nothing to extend: a complete grid, a
    /// one-dimensional parameter, a binding storing no values at all, or a
    /// stale one, which contributes nothing however it would have
    /// interpolated. A corner with neither a stored value nor a fill is where
    /// the identity survives.
    pub(crate) fill: Option<Fill>,
}

/// One chain deformer's rest polyline, narrowed once at install.
///
/// **Not influence** — this is the chain's own geometry, read the way a
/// cage's grid is ([`rest_vertices`]). What a point *beneath* it takes from
/// it is [`crate::influence`]'s.
pub(crate) struct ResolvedChain {
    /// The chain deformer node, whose accumulated transform carries a
    /// displacement in this chain's own space out into the frame.
    pub(crate) node: NodeHandle,
    /// Where this chain's joints start in the flat per-joint buffers: the
    /// composed drives [`crate::Pose`] holds and the posed frames the walk
    /// writes. A run is as long as [`Self::rests`].
    pub(crate) at: usize,
    /// Each joint's rest position in the chain's own node space, in the
    /// **stored** order — which is the polyline and is never sorted
    /// (`docs/format.md`, *A chain deformer*; `CHN-1`).
    pub(crate) rests: Vec<[f32; 2]>,
    /// Each link's rest direction, as a unit vector, indexed by **the joint
    /// the link leaves** — so there is one fewer of these than of joints,
    /// the last joint leaving none.
    ///
    /// The one division a chain's rest geometry needs, taken here and never
    /// in the frame loop. `[0, 0]` for a link whose length is not a normal
    /// positive number, which is `chain-link-above-floor`'s case and makes
    /// a driven length on it scale nothing rather than divide by it.
    pub(crate) directions: Vec<[f32; 2]>,
}

/// A stored duration, sanitised once at install.
///
/// See [`ResolvedTrack::blend`] for why the sanitising is here and not in the
/// frame loop. Both of a track's durations go through it, because both are
/// refused by the same validation rule and so can only arrive wrong through an
/// install of a puppet nothing validated.
fn duration_of(stored: f64) -> f64 {
    if stored.is_finite() && stored > 0.0 {
        stored
    } else {
        0.0
    }
}

/// One animation, with each of its tracks' parameters resolved.
pub(crate) struct ResolvedAnimation {
    pub(crate) id: Id,
    pub(crate) tracks: Vec<ResolvedTrack>,
    /// Whether [`crate::Runtime::play`] may start it.
    ///
    /// `false` for an animation whose end behaviour this build has never heard
    /// of: it **never starts**, not even when its trigger fires, because
    /// treating it as loop, hold or release is the guess the rule forbids
    /// (`UNF-1`, `docs/format.md`).
    pub(crate) startable: bool,
    /// What happens at the last keyframe.
    pub(crate) end_behaviour: EndBehaviour,
    /// The time of the last keyframe of any of its tracks — the animation's
    /// own length, which a looping playhead is wrapped by and a holding one
    /// stops at. Zero for an animation whose tracks carry one keyframe or
    /// none, which is the zero-duration loop the security sweep names.
    pub(crate) length: f64,
    /// How long a **released** animation goes on being played after its last
    /// keyframe: the longest of its tracks' blend durations.
    ///
    /// The format defines no blend duration for an animation — only for a
    /// track — so a released animation stops being played when the slowest of
    /// its tracks has finished blending out, by which time every track has
    /// reached nothing (`END-3`, `docs/format.md`, *How an animation ends*).
    /// Zero where no track declares a blend, which is the cut-off this build
    /// had before task 8b and is still what a file declaring no blend asks
    /// for.
    pub(crate) release_tail: f64,
    /// The longest blend-in any of its tracks declares.
    ///
    /// What [`crate::driving::advance_playheads`] stops the entry clock at:
    /// past this, every track of this animation is at full strength and the
    /// clock has nothing left to decide. Zero where no track declares a
    /// blend-in, which stops the clock before it starts.
    pub(crate) longest_blend_in: f64,
}

/// One track: the part of an animation that drives one parameter.
pub(crate) struct ResolvedTrack {
    pub(crate) id: Id,
    pub(crate) parameter: Option<ParameterHandle>,
    /// Where this track sits in its animation's stored `tracks`.
    pub(crate) stored: usize,
    /// Whether this track contributes nothing at every time.
    ///
    /// **The whole track, not the segment**: where a segment's interpolation
    /// mode is one this build has never heard of, a track contributing across
    /// part of its timeline and vanishing across the rest would pop at the
    /// boundary (`UNF-1`, `docs/format.md`). Decided here so that the frame
    /// loop never walks a track's keyframes looking for one.
    pub(crate) inert: bool,
    /// How long this track takes to reach full strength after entering the
    /// sum, in seconds. Sanitised as [`ResolvedTrack::blend`] is.
    ///
    /// Read against [`crate::driving::Playback::since_entry`] and never
    /// against the playhead, so a wrap and a seek leave it alone (`BLEND-5`).
    pub(crate) blend_in: f64,
    /// How long this track takes to blend out, in seconds.
    ///
    /// The stored `blend_out_duration`, **sanitised here rather than in the frame
    /// loop**: negative and non-finite are refused by the validator
    /// (`blend-in-duration-negative`, `blend-out-duration-negative`,
    /// `numbers-finite`, `VAL-26`), so either can
    /// only arrive through an install of a puppet nothing validated — and an
    /// install cannot fail ([I4](../../../docs/invariants.md)). Zero is the
    /// answer that blends over no time and cuts off at the last keyframe,
    /// which is what the file would be asking for.
    pub(crate) blend: f64,
}

/// One channel the installed puppet has a mapping for.
///
/// A channel is **named outward** — it is supplied by a source the puppet has
/// never met — so the name is the contract and I3 does not bind it. What I3
/// binds is that the name is resolved once, here and at
/// [`crate::Runtime::connect_channel`], and that the frame loop carries the
/// handle instead.
pub(crate) struct ResolvedChannel {
    pub(crate) name: String,
    /// The mappings that read this channel. Several may: a channel is one
    /// named value and nothing says one puppet reads it once.
    pub(crate) mappings: Vec<usize>,
}

/// One channel mapping, with its channels and its parameter resolved.
///
/// **Per axis of the parameter it feeds**, as the stored form is: a channel
/// and a curve each, so that stage 1 reaches every axis without a second
/// mapping, which *at most one base driver per parameter* forbids.
pub(crate) struct ResolvedMapping {
    pub(crate) id: Id,
    /// One per axis, in axis order. Shorter than the parameter's axes only
    /// for a puppet nothing validated — `one-entry-per-axis` — and stage 1
    /// leaves an axis this does not reach resting at its neutral coordinate.
    pub(crate) channels: Vec<ChannelHandle>,
    pub(crate) parameter: Option<ParameterHandle>,
    /// Where this mapping sits in [`rigel_format::Puppet::channel_mappings`],
    /// so a report reaches the stored mapping without searching for it.
    pub(crate) stored: usize,
    /// Per axis, that axis's response curve points, **sorted by input**.
    ///
    /// `response-curve-points-ordered` makes a validated file's points
    /// already ascend, so the sort is defensive rather than required: install
    /// cannot fail ([I4](../../../docs/invariants.md)) and takes a puppet a
    /// caller may have built or edited, while stage 1 finds the bracketing
    /// pair by binary search, which answers unordered points wrongly rather
    /// than failing on them.
    pub(crate) curves: Vec<Vec<[f64; 2]>>,
}

/// A puppet's identifiers, resolved.
pub(crate) struct Resolved {
    pub(crate) nodes: Vec<ResolvedNode>,
    /// Depth-first preorder, siblings in their stored order — which is draw
    /// order, the one thing order is allowed to decide (`docs/format.md`).
    /// Root-down accumulation walks this.
    pub(crate) preorder: Vec<NodeHandle>,
    pub(crate) parameters: Vec<ResolvedParameter>,
    pub(crate) bindings: Vec<ResolvedBinding>,
    pub(crate) animations: Vec<ResolvedAnimation>,
    pub(crate) channels: Vec<ResolvedChannel>,
    pub(crate) mappings: Vec<ResolvedMapping>,
    /// Every physics node, in the tree's stored order, with its constants
    /// narrowed and its output resolved. The simulation's state is laid out by
    /// it.
    pub(crate) physics: Vec<ResolvedPhysics>,
    /// The puppet's one gravity — a **multiplier** along puppet-down that
    /// every physics node's own multiplier scales (`docs/format.md`) —
    /// narrowed to the precision the pass evaluates in.
    pub(crate) gravity: f32,
    /// The parameters Live offers as mapping targets, in the rigger's order
    /// (`ORD-1`, `MAP-1`, `MAP-2`). Derived here rather than per call, because
    /// it is derived data and the derivation is never written back (`MAP-3`).
    pub(crate) mapping_targets: Vec<ParameterHandle>,
    /// Each parameter's value at rest: its neutral keypoint.
    ///
    /// Flat, one run of [`ResolvedParameter::axes`] per parameter, in handle
    /// order. A parameter whose base driver has no data rests here, which is
    /// not what a channel value of zero maps to (`docs/evaluation.md`,
    /// `LOST-1`).
    pub(crate) rest_parameters: Vec<f32>,
    /// Where each parameter's run of coordinates starts in a flat per-axis
    /// buffer, with the total at the end. [`crate::Pose`] is laid out by it,
    /// and so are the rest values and the clamp states, so there is one
    /// definition of the layout rather than three that must agree.
    pub(crate) parameter_spans: Vec<usize>,
    /// Every track that drives a parameter, as `(animation, track)` positions
    /// in [`Resolved::animations`], **in the order stage 2 sums them**:
    /// grouped by parameter, and within a parameter by animation identifier
    /// and then by track identifier (`docs/evaluation.md`, *The order of the
    /// sum is fixed by data*; `ADD-4`).
    pub(crate) parameter_tracks: Vec<(u32, u32)>,
    /// Where each parameter's run of [`Resolved::parameter_tracks`] starts.
    pub(crate) parameter_track_spans: Vec<usize>,
    /// Each node's authored local transform, narrowed to the precision the
    /// pass evaluates in. What stage 4 sums its contributions onto.
    ///
    /// A **triple**, and it stays one: it seeds the composed buffer, which is
    /// the form stage 4 composes in, and it is stage 5's fallback for a node
    /// whose own composition went non-finite.
    pub(crate) rest_transforms: Vec<PosedTransform>,
    /// The same transforms as matrices, which is what the **accumulated**
    /// buffer is reset to at the start of each frame.
    ///
    /// Derived here rather than in the reset so that a frame's reset stays a
    /// copy: building six components out of five is a sine and a cosine per
    /// node, and the reset's values are ones stage 5 then writes over
    /// (`docs/concerns/performance.md`, *The frame loop*).
    pub(crate) rest_accumulated: Vec<AccumulatedTransform>,
    /// Each node's **stored** opacity, narrowed to the precision the pass
    /// evaluates in, and clamped as the factor it is.
    ///
    /// What the pose's opacity buffer is reset to at the start of every frame:
    /// the stored value is one of the factors of stage 4's product rather than
    /// a starting point the bindings replace (`docs/evaluation.md`, *Opacity
    /// multiplies*). `1` for a kind that carries none.
    ///
    /// Derived here rather than in the reset for the reason
    /// [`Resolved::rest_accumulated`] is: a frame's reset is a copy.
    pub(crate) rest_opacity: Vec<f32>,
    /// Each node's blend mode, with the unfamiliar inhabitant resolved.
    ///
    /// **A token this build has never heard of becomes
    /// [`BlendMode::Normal`] here, at install**, which is what *inert* means
    /// for this field: the node is drawn as though it carried none
    /// (`docs/format.md`, *An unfamiliar value in a field this build knows*;
    /// `DRAW-14`). Resolving it here rather than at the draw keeps the frame
    /// loop off a `String` comparison and gives stage 7 one answer per node.
    ///
    /// The token itself is not lost: it stays in the puppet and
    /// `rigel-format` writes it back verbatim (`UNF-2`).
    pub(crate) blend_modes: Vec<BlendMode>,
    /// Each node's mesh as authored — the [rest
    /// pose](../../../docs/vocabulary.md) — narrowed to the precision the
    /// pass evaluates in. Flat, one run per node, laid out by
    /// [`Resolved::node_spans`], and empty for a kind that carries no mesh.
    ///
    /// Held here rather than read out of the puppet per frame for the reason
    /// [`Resolved::rest_transforms`] is: the narrowing is install-time work,
    /// and geometry is what offsets are offsets *from*, so it is read once
    /// per vertex per frame.
    pub(crate) rest_vertices: Vec<[f32; 2]>,
    /// Where each node's run of vertices starts, with the total at the end.
    /// [`crate::Pose`]'s deformation and geometry buffers are both laid out
    /// by it, so there is one definition of the layout rather than three that
    /// must agree.
    pub(crate) node_spans: Vec<usize>,
    /// What each point beneath a deformer takes from it, **derived here from
    /// rest geometry and never stored** (`docs/vocabulary.md`, *Influence*;
    /// `INF-1`).
    ///
    /// Derived at install for the reason the keypoint grid above it is: it is
    /// a fixed property of the rest pose, and re-deriving it from an already
    /// deformed position would put a division — and for a chain a search — in
    /// the frame loop (`docs/evaluation.md`, *Install derivation*).
    pub(crate) influence: Derivation,
    /// Every chain deformer, in the tree's **stored** order, with its rest
    /// polyline narrowed and its joints laid out in the flat per-joint
    /// buffers. The walk stage 6 runs once per chain per frame reads this.
    pub(crate) chains: Vec<ResolvedChain>,
    /// How many joints every chain has between them: what the per-joint
    /// buffers are sized by, at install and never in a frame.
    pub(crate) joints: usize,
    /// Every `joint` binding, as positions in [`Resolved::bindings`] and so
    /// **in ascending binding identifier** — the order stage 4 sums them in,
    /// which for the bindings on one joint is the order
    /// `docs/evaluation.md` section 4 fixes.
    ///
    /// A separate list because a joint is not a node: these bindings are on
    /// no node's list, and walking every binding to find them would be a
    /// scan per frame.
    pub(crate) joint_bindings: Vec<usize>,
    nodes_by_id: Vec<(Id, usize)>,
    parameters_by_id: Vec<(Id, usize)>,
    animations_by_id: Vec<(Id, usize)>,
}

impl Resolved {
    /// Resolves a whole puppet, and counts the names it resolved.
    ///
    /// The count is of **names**, not identifiers: an identifier resolved to a
    /// handle is the thing this module does everywhere and counting it would
    /// make the counter a measure of puppet size. What the counter is for is
    /// that nothing resolves a *name* after install
    /// (`docs/concerns/performance.md`, *The frame loop*), and the names a
    /// puppet carries that anything resolves are its channel mappings'.
    pub(crate) fn of(puppet: &Puppet) -> (Resolved, u64) {
        let nodes_by_id = index_by_id(puppet.nodes.iter().map(|node| node.id));
        // Every joint of every chain, by identifier, so a `joint` binding
        // reaches the joint it names without a scan. A joint is not a node
        // and never appears in the tree as an entry of its own
        // (`docs/vocabulary.md`), so this is its own index.
        let (chains, joints) = chains(puppet);
        let joints_by_id = index_by_id(joint_ids(puppet));
        let parameters_by_id = index_by_id(puppet.parameters.iter().map(|p| p.id));
        let animations_by_id = index_by_id(puppet.animations.iter().map(|a| a.id));
        let textures_by_id = index_by_id(puppet.textures.iter().map(|t| t.id));

        let node_of = |id: Id| find(&nodes_by_id, id).map(NodeHandle);
        let parameter_of = |id: Id| find(&parameters_by_id, id).map(ParameterHandle);

        // Entries of a kind this build cannot read, by identifier, so a node
        // naming one as its parent reaches the entry's own parent without a
        // scan. See [`parent_of`] below for why it is walked through rather
        // than treated as a parent that resolves to nothing.
        let opaque = &puppet.preserved.opaque_nodes;
        let opaque_by_id = index_by_id(opaque.iter().map(|entry| entry.id));
        let parent_of = |named: Id| -> Option<NodeHandle> {
            let mut at = named;
            // Bounded by the opaque entries, which is what makes it terminate
            // on a cycle among them: the walk cannot pass through more of
            // them than there are without having revisited one. A cycle is
            // the validator's to name, and the reader runs first — the same
            // bound [`preorder`] and the influence derivation take.
            for _ in 0..=opaque.len() {
                // A typed entry wins where both carry an identifier, because
                // two entities sharing one is `IdentifiersUnique`'s defect
                // and not this walk's to arbitrate.
                if let Some(found) = node_of(at) {
                    return Some(found);
                }
                at = opaque[find(&opaque_by_id, at)?].parent;
            }
            None
        };

        // Bindings, in ascending binding identifier. The stored collection is
        // already in it for a canonical file; sorting is what makes the order
        // the data's rather than the file's.
        let mut order: Vec<usize> = (0..puppet.bindings.len()).collect();
        order.sort_by_key(|at| puppet.bindings[*at].id);
        let mut bindings: Vec<ResolvedBinding> = order
            .iter()
            .map(|at| {
                let binding = &puppet.bindings[*at];
                ResolvedBinding {
                    id: binding.id,
                    kind: binding.kind,
                    parameter: parameter_of(binding.parameter),
                    target: node_of(binding.target),
                    joint: find(&joints_by_id, binding.target),
                    stale: binding.stale,
                    stored: *at,
                    fill: None,
                }
            })
            .collect();

        let mut nodes: Vec<ResolvedNode> = puppet
            .nodes
            .iter()
            .map(|node| {
                let (vertices, mask, texture, drives) = match &node.body {
                    NodeBody::Part(part) => (
                        part.mesh.vertices.len(),
                        // **The first entry only, and the rest is the render
                        // stage's.** A node's masks became an array at format
                        // 3.2 and the runtime still carries one handle;
                        // taking the first keeps every existing single-mask
                        // puppet resolving exactly as it did. What several
                        // masks do — they **union**, and one may be inverted
                        // — is a question about what is drawn rather than
                        // about the pass, and `masked:two` and
                        // `masked:inverted` in
                        // `docs/requirements/platform-acceptance.md` are
                        // where it is asserted. Nothing in this crate reads
                        // this handle for anything but *does it resolve*.
                        part.masks.first().and_then(|mask| node_of(mask.source)),
                        find(&textures_by_id, part.texture),
                        None,
                    ),
                    NodeBody::Cage(cage) => (cage.points() as usize, None, None, None),
                    // A chain deformer owns no points: it is driven through
                    // its joints, never by offsets on points it does not have.
                    NodeBody::ChainDeformer(_) | NodeBody::Composite(_) => (0, None, None, None),
                    NodeBody::Physics(physics) => (0, None, None, parameter_of(physics.output)),
                };
                ResolvedNode {
                    id: node.id,
                    parent: parent_of(node.parent),
                    vertices,
                    mask,
                    texture,
                    drives,
                    bindings: Vec::new(),
                }
            })
            .collect();
        for (at, binding) in bindings.iter().enumerate() {
            if let Some(target) = binding.target {
                nodes[target.0].bindings.push(at);
            }
        }
        // Already in ascending binding identifier, because `bindings` is.
        let joint_bindings: Vec<usize> = bindings
            .iter()
            .enumerate()
            .filter(|(_, binding)| binding.joint.is_some())
            .map(|(at, _)| at)
            .collect();

        let mut parameters: Vec<ResolvedParameter> = puppet
            .parameters
            .iter()
            .map(|parameter| ResolvedParameter {
                id: parameter.id,
                axes: parameter.axes.len(),
                ranges: parameter
                    .axes
                    .iter()
                    .map(|axis| {
                        let [low, high] = axis.range;
                        [low.min(high) as f32, low.max(high) as f32]
                    })
                    .collect(),
                mapping: None,
                grid: grid(parameter),
                driven_by_physics: false,
                physics: None,
            })
            .collect();

        // Every physics node, in the tree's stored order. The dense list is
        // what the simulation's per-node state is laid out by, and the
        // parameter it drives points back at it so that stage 1 reaches the
        // output without searching.
        let mut physics_nodes: Vec<ResolvedPhysics> = Vec::new();
        for (at, node) in puppet.nodes.iter().enumerate() {
            let NodeBody::Physics(body) = &node.body else {
                continue;
            };
            let drives = parameter_of(body.output);
            if let Some(driven) = drives {
                parameters[driven.0].driven_by_physics = true;
                parameters[driven.0].physics = Some(physics_nodes.len());
            }
            physics_nodes.push(ResolvedPhysics {
                node: NodeHandle(at),
                length: body.length as f32,
                gravity: body.gravity as f32,
                frequency: body.frequency as f32,
                angle_damping: body.angle_damping as f32,
                length_damping: body.length_damping as f32,
                drives,
                sources: body.output_source.clone(),
                scales: body.output_scale.iter().map(|gain| *gain as f32).collect(),
            });
        }

        // The separable extension, derived here and never in the frame loop.
        // A plan is built for a parameter the first time a binding on it needs
        // one, and shared by the rest, because it depends on which grid
        // positions carry a keypoint and not on any binding's numbers.
        let mut plans: Vec<Option<Option<FillPlan>>> =
            (0..parameters.len()).map(|_| None).collect();
        for binding in &mut bindings {
            if binding.stale {
                continue;
            }
            let Some(parameter) = binding.parameter else {
                continue;
            };
            let plan = plans[parameter.0].get_or_insert_with(|| {
                FillPlan::of(
                    &parameters[parameter.0].grid,
                    puppet.parameters[parameter.0].keypoints.len(),
                )
            });
            let Some(plan) = plan else {
                continue;
            };
            let values = match &puppet.bindings[binding.stored].values {
                BindingValues::Transform(values) => Values::Transform(values),
                BindingValues::Deformation(values) => Values::Deformation(values),
                BindingValues::Joint(values) => Values::Joint(values),
                BindingValues::Opacity(values) => Values::Opacity(values),
            };
            binding.fill = plan.apply(values);
        }

        let animations: Vec<ResolvedAnimation> = puppet
            .animations
            .iter()
            .map(|animation| ResolvedAnimation {
                id: animation.id,
                tracks: animation
                    .tracks
                    .iter()
                    .enumerate()
                    .map(|(at, track)| ResolvedTrack {
                        id: track.id,
                        parameter: parameter_of(track.parameter),
                        stored: at,
                        inert: track.keyframes.iter().any(|keyframe| {
                            matches!(keyframe.interpolation, Interpolation::Unfamiliar(_))
                        }),
                        blend_in: duration_of(track.blend_in_duration),
                        blend: duration_of(track.blend_out_duration),
                    })
                    .collect(),
                startable: !matches!(animation.end_behaviour, EndBehaviour::Unfamiliar(_)),
                end_behaviour: animation.end_behaviour.clone(),
                length: animation
                    .tracks
                    .iter()
                    .filter_map(|track| track.keyframes.last().map(|keyframe| keyframe.time))
                    .fold(0.0f64, f64::max),
                release_tail: animation
                    .tracks
                    .iter()
                    .map(|track| duration_of(track.blend_out_duration))
                    .fold(0.0f64, f64::max),
                longest_blend_in: animation
                    .tracks
                    .iter()
                    .map(|track| duration_of(track.blend_in_duration))
                    .fold(0.0f64, f64::max),
            })
            .collect();

        let (channels, mappings, name_resolutions) = resolve_channels(puppet, &parameter_of);
        for (at, mapping) in mappings.iter().enumerate() {
            if let Some(parameter) = mapping.parameter {
                parameters[parameter.0].mapping = Some(at);
            }
        }

        let (parameter_tracks, parameter_track_spans) = parameter_tracks(&parameters, &animations);
        // Narrowed once, here, and held in both forms the pass reads: the
        // triple stage 4 composes onto, and the matrix stage 5 accumulates in.
        let rest_transforms: Vec<PosedTransform> = puppet
            .nodes
            .iter()
            .map(|node| PosedTransform::of(&node.transform))
            .collect();
        let rest_accumulated: Vec<AccumulatedTransform> = rest_transforms
            .iter()
            .map(AccumulatedTransform::of)
            .collect();
        // A kind that carries no opacity is fully opaque, and one that carries
        // no blend mode is `normal` — the absent form of each, which the
        // stored form has no second spelling for (`docs/format.md`, *Opacity
        // and blend mode*).
        let rest_opacity: Vec<f32> = puppet
            .nodes
            .iter()
            .map(|node| {
                crate::opacity_factor(
                    node.body.opacity().unwrap_or(rigel_format::DEFAULT_OPACITY) as f32
                )
            })
            .collect();
        let blend_modes: Vec<BlendMode> = puppet
            .nodes
            .iter()
            // **Only two things land on `normal`**: a node that carries no
            // mode, and a token this build has never heard of. Every mode the
            // format defines carries through on its own, so a fourth one —
            // which `requirements/puppet.md` says is additive work rather than
            // a hypothesis — arrives posed as itself rather than silently as
            // `normal`. Listing the known modes here instead would compile,
            // stay green and pose every node of the new kind wrongly with no
            // error on any path.
            .map(|node| match node.body.blend_mode() {
                None | Some(BlendMode::Unfamiliar(_)) => BlendMode::Normal,
                Some(mode) => mode.clone(),
            })
            .collect();

        let rest_vertices = rest_vertices(puppet);
        let node_spans = spans(nodes.iter().map(|node| node.vertices));
        let preorder = preorder(&nodes);
        // Influence, last of the derivations and the one that reads the
        // others: a point is located in a deformer's own node space, so the
        // narrowed rest geometry and the nodes' own rest matrices have to
        // exist before it can be.
        let mut chain_of: Vec<Option<usize>> = vec![None; nodes.len()];
        for (which, chain) in chains.iter().enumerate() {
            chain_of[chain.node.0] = Some(which);
        }
        let influence = influence::derive(
            puppet,
            &nodes,
            &chain_of,
            &preorder,
            &rest_vertices,
            &node_spans,
            &rest_accumulated,
        );

        let resolved = Resolved {
            preorder,
            mapping_targets: mapping_targets(puppet),
            rest_parameters: rest_parameters(puppet),
            parameter_spans: spans(parameters.iter().map(|parameter| parameter.axes)),
            parameter_tracks,
            parameter_track_spans,
            rest_transforms,
            rest_accumulated,
            rest_opacity,
            blend_modes,
            rest_vertices,
            node_spans,
            influence,
            chains,
            joints,
            joint_bindings,
            physics: physics_nodes,
            gravity: puppet.gravity as f32,
            nodes,
            parameters,
            bindings,
            animations,
            channels,
            mappings,
            nodes_by_id,
            parameters_by_id,
            animations_by_id,
        };
        (resolved, name_resolutions)
    }

    pub(crate) fn node(&self, id: Id) -> Option<NodeHandle> {
        find(&self.nodes_by_id, id).map(NodeHandle)
    }

    pub(crate) fn parameter(&self, id: Id) -> Option<ParameterHandle> {
        find(&self.parameters_by_id, id).map(ParameterHandle)
    }

    pub(crate) fn animation(&self, id: Id) -> Option<AnimationHandle> {
        find(&self.animations_by_id, id).map(AnimationHandle)
    }

    /// A channel's handle, by name. The one name resolution the runtime does
    /// after install, and it happens when a source connects.
    pub(crate) fn channel(&self, name: &str) -> Option<ChannelHandle> {
        self.channels
            .binary_search_by(|channel| channel.name.as_str().cmp(name))
            .ok()
            .map(ChannelHandle)
    }

    /// Every parameter, in identifier order.
    pub(crate) fn parameters_by_identifier(&self) -> Vec<ParameterHandle> {
        by_identifier(&self.parameters_by_id)
            .map(ParameterHandle)
            .collect()
    }

    /// Every animation, in identifier order.
    pub(crate) fn animations_by_identifier(&self) -> Vec<AnimationHandle> {
        by_identifier(&self.animations_by_id)
            .map(AnimationHandle)
            .collect()
    }
}

/// The distinct channel names a puppet's mappings carry, and the mappings
/// resolved onto them.
///
/// Sorted by name, so the handle a given puppet issues for a given channel is
/// the same on every install — a handle whose value depended on the order a
/// collection happened to iterate would be one more thing between two runs and
/// bit-exactness.
fn resolve_channels(
    puppet: &Puppet,
    parameter_of: &impl Fn(Id) -> Option<ParameterHandle>,
) -> (Vec<ResolvedChannel>, Vec<ResolvedMapping>, u64) {
    let mut names: Vec<&str> = puppet
        .channel_mappings
        .iter()
        .flat_map(|mapping| mapping.channel.iter().map(String::as_str))
        .collect();
    names.sort_unstable();
    names.dedup();
    let mut channels: Vec<ResolvedChannel> = names
        .iter()
        .map(|name| ResolvedChannel {
            name: (*name).to_owned(),
            mappings: Vec::new(),
        })
        .collect();

    let mut resolutions = 0;
    let mut mappings = Vec::with_capacity(puppet.channel_mappings.len());
    for (at, mapping) in puppet.channel_mappings.iter().enumerate() {
        let mut resolved_channels = Vec::with_capacity(mapping.channel.len());
        for name in &mapping.channel {
            // One name resolution **per axis**, here at install, so that
            // nothing resolves this name again for the life of the puppet. Per
            // axis rather than per mapping because each axis names its own
            // channel and each name is a separate resolution.
            resolutions += 1;
            let channel = names
                .binary_search(&name.as_str())
                .expect("every mapping's channel name is in the deduplicated list");
            // A mapping reading one channel on both axes is one entry here:
            // this list is *which mappings read this channel*, not how often.
            if !channels[channel].mappings.contains(&at) {
                channels[channel].mappings.push(at);
            }
            resolved_channels.push(ChannelHandle(channel));
        }
        let curves = mapping
            .response_curve
            .iter()
            .map(|curve| {
                let mut points = curve.points.clone();
                points.sort_by(|a, b| a[0].total_cmp(&b[0]));
                points
            })
            .collect();
        mappings.push(ResolvedMapping {
            id: mapping.id,
            channels: resolved_channels,
            parameter: parameter_of(mapping.parameter),
            stored: at,
            curves,
        });
    }
    (channels, mappings, resolutions)
}

/// The parameters Live offers as mapping targets, in the rigger's order.
///
/// Three rules meet here. The order is the stored presentation order, ties
/// broken by identifier, a parameter carrying none sorting after those with one
/// (`ORD-1`). `mappable: false` **hides and does not forbid** (`MAP-1`). And a
/// parameter something is in fact mapped to is offered whatever the flag says
/// (`MAP-2`), because the state where a file calls a parameter unmappable while
/// a channel feeds it is the one a streamer cannot get out of without opening
/// Studio.
fn mapping_targets(puppet: &Puppet) -> Vec<ParameterHandle> {
    let mut offered: Vec<usize> = (0..puppet.parameters.len())
        .filter(|at| {
            let parameter = &puppet.parameters[*at];
            parameter.mappable
                || puppet
                    .channel_mappings
                    .iter()
                    .any(|mapping| mapping.parameter == parameter.id)
        })
        .collect();
    offered.sort_by_key(|at| {
        let parameter = &puppet.parameters[*at];
        (parameter.order.is_none(), parameter.order, parameter.id.0)
    });
    offered.into_iter().map(ParameterHandle).collect()
}

/// Every parameter's value at rest, flat, one run per parameter.
///
/// The neutral keypoint is *the keypoint on a parameter's axis that is its
/// authored resting value* (`docs/vocabulary.md`), and
/// `exactly-one-neutral-keypoint` is a validation rule — so the fallback below
/// is unreachable for a puppet that came through a load, and exists because
/// install cannot fail. Zero is the fallback, brought inside the declared
/// range, because a parameter with nothing authored as its rest has no rest
/// anybody stated.
fn rest_parameters(puppet: &Puppet) -> Vec<f32> {
    let mut rest = Vec::with_capacity(puppet.parameters.iter().map(|p| p.axes.len()).sum());
    for parameter in &puppet.parameters {
        let neutral = parameter.keypoints.iter().find(|keypoint| keypoint.neutral);
        for (axis, declared) in parameter.axes.iter().enumerate() {
            let [low, high] = declared.range;
            let value = match neutral.and_then(|keypoint| keypoint.position.get(axis)) {
                Some(position) => *position,
                None => 0.0f64.clamp(low.min(high), high.max(low)),
            };
            rest.push(value as f32);
        }
    }
    rest
}

/// Every node's own points at rest, flat, one run per node.
///
/// A part's are its mesh as authored. A cage's are **derived rather than
/// stored**: regular by construction, evenly spaced across its extent and
/// centred on the node's origin, row-major — `docs/format.md`, *A cage*. A
/// composite and a physics node own none, which is what makes their geometry
/// an empty slice rather than a special case.
///
/// The narrowing to `f32` happens here, which is the rule the rest of the pass
/// follows: a stored number becomes an evaluated one at the boundary, once,
/// rather than per frame.
///
/// **This is not influence.** How a point *beneath* a cage maps into it is
/// derived at install and is S4c's; this is the cage's own geometry, read the
/// way a part's mesh is.
fn rest_vertices(puppet: &Puppet) -> Vec<[f32; 2]> {
    let mut rest = Vec::new();
    for node in &puppet.nodes {
        match &node.body {
            NodeBody::Part(part) => {
                rest.extend(
                    part.mesh
                        .vertices
                        .iter()
                        .map(|[x, y]| [*x as f32, *y as f32]),
                );
            }
            NodeBody::Cage(cage) => rest.extend(cage_rest_points(cage)),
            // A chain deformer's joints are not points it owns — nothing
            // deforms them, and a `deformation` binding on one is a kind
            // mismatch the validator refuses.
            NodeBody::ChainDeformer(_) | NodeBody::Composite(_) | NodeBody::Physics(_) => {}
        }
    }
    rest
}

/// Every chain deformer's rest polyline, and how many joints they carry
/// between them.
///
/// Walked in the puppet's **stored** node order, which is what
/// [`crate::influence`]'s own scan takes, so the two lists agree position for
/// position.
///
/// Tolerant throughout, because install cannot fail
/// ([I4](../../../docs/invariants.md)): a chain below the two-joint floor,
/// which `chain-at-least-two-joints` refuses, carries its joints here and
/// leaves the walk nothing to do.
fn chains(puppet: &Puppet) -> (Vec<ResolvedChain>, usize) {
    let mut chains = Vec::new();
    let mut joints = 0;
    for (at, node) in puppet.nodes.iter().enumerate() {
        let NodeBody::ChainDeformer(chain) = &node.body else {
            continue;
        };
        let rests: Vec<[f32; 2]> = chain
            .joints
            .iter()
            .map(|joint| [joint.position[0] as f32, joint.position[1] as f32])
            .collect();
        let directions = rests
            .windows(2)
            .map(|pair| {
                let span = [pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]];
                let length = span[0].hypot(span[1]);
                // The test `rigel_format`'s validator applies under
                // `chain-link-above-floor`, and for the same reason: below a
                // normal positive number the reciprocal overflows. A rule
                // written as an equality against zero would let a link of
                // `1e-300` through in a different spelling.
                if length.is_normal() {
                    [span[0] / length, span[1] / length]
                } else {
                    [0.0, 0.0]
                }
            })
            .collect();
        joints += rests.len();
        chains.push(ResolvedChain {
            node: NodeHandle(at),
            at: joints - rests.len(),
            rests,
            directions,
        });
    }
    (chains, joints)
}

/// Every joint's identifier, in the order [`chains`] lays the joints out —
/// so a position in this index is a position in the flat per-joint buffers.
fn joint_ids(puppet: &Puppet) -> impl Iterator<Item = Id> {
    puppet
        .nodes
        .iter()
        .filter_map(|node| match &node.body {
            NodeBody::ChainDeformer(chain) => Some(chain.joints.iter().map(|joint| joint.id)),
            _ => None,
        })
        .flatten()
}

/// A cage's rest grid, row-major, centred on the node's origin.
///
/// Tolerant, because install cannot fail ([I4](../../../docs/invariants.md)):
/// a resolution below two, which `cage-resolution-at-least-two` refuses, would
/// divide by zero here, so a single row or column sits on the centre line
/// instead. Only a puppet nothing validated reaches that branch.
fn cage_rest_points(cage: &rigel_format::Cage) -> Vec<[f32; 2]> {
    let [width, height] = cage.extent;
    // Interpolated from the two ends rather than accumulated from a step, so
    // that the last point lands exactly on the extent and reflecting a point
    // across either axis finds another point (`CAGE-1`).
    let at = |span: f64, index: u64, count: u64| {
        if count < 2 {
            0.0
        } else {
            span * (index as f64 / (count - 1) as f64 - 0.5)
        }
    };
    let mut points = Vec::with_capacity(cage.points() as usize);
    for row in 0..cage.rows {
        for column in 0..cage.columns {
            points.push([
                at(width, column, cage.columns) as f32,
                at(height, row, cage.rows) as f32,
            ]);
        }
    }
    points
}

/// A parameter's derived keypoint grid.
///
/// Tolerant throughout, because install cannot fail
/// ([I4](../../../docs/invariants.md)): a keypoint whose position is short of
/// a coordinate — which `one-coordinate-per-axis` refuses, so only a puppet
/// nothing validated carries one — sits at no grid position and is simply not
/// placed, and two keypoints at one position, which `keypoints-ordered`
/// refuses, leave the later one in the cell.
fn grid(parameter: &rigel_format::Parameter) -> Grid {
    let coordinates: Vec<Vec<f64>> = (0..parameter.axes.len())
        .map(|axis| {
            let mut found: Vec<f64> = parameter
                .keypoints
                .iter()
                .filter_map(|keypoint| keypoint.position.get(axis).copied())
                .collect();
            // `total_cmp` rather than `partial_cmp`: a non-finite coordinate
            // is `numbers-finite`'s to refuse, and a sort that panicked on one
            // would be an install that failed.
            found.sort_by(f64::total_cmp);
            found.dedup_by(|a, b| a.total_cmp(b).is_eq());
            found
        })
        .collect();

    let cells = if coordinates.is_empty() {
        0
    } else {
        coordinates.iter().map(Vec::len).product()
    };
    let mut keypoints = vec![None; cells];
    for (at, keypoint) in parameter.keypoints.iter().enumerate() {
        let mut cell = 0usize;
        let mut placed = true;
        for (axis, along) in coordinates.iter().enumerate() {
            match keypoint
                .position
                .get(axis)
                .and_then(|position| along.binary_search_by(|c| c.total_cmp(position)).ok())
            {
                Some(found) => cell = cell * along.len() + found,
                None => {
                    placed = false;
                    break;
                }
            }
        }
        if placed && cell < keypoints.len() {
            keypoints[cell] = Some(at as u32);
        }
    }
    Grid {
        coordinates,
        keypoints,
    }
}

// ------------------------------------------- the separable extension

/// How one parameter's stored values become the [`Fill`] of a binding on it.
///
/// Derived **per parameter**, because the fit depends only on which grid
/// positions carry a keypoint, and applied per binding, because the numbers are
/// the binding's. Everything between the stored values and the fitted terms is
/// linear, so the whole of it collapses into one term vector per keypoint:
/// what a unit of that keypoint's value is worth to `a(u)` and to `b(v)`. A
/// binding is then a weighted sum of those vectors, which is also what keeps
/// the arithmetic in an order the data fixes rather than one a solve decides.
///
/// # What the fit is, exactly
///
/// Minimising `Σ (y − a(u) − b(v))²` over the stored positions gives one
/// equation per coordinate of each axis, which is a graph Laplacian over the
/// bipartite graph whose vertices are the coordinates and whose edges are the
/// stored positions. Two things that system does not fix on its own, and what
/// is done about each:
///
/// - **Its gauge.** Adding a constant to every `a` and subtracting it from
///   every `b` changes no fitted value within one connected component, but it
///   does change a position whose row and column are in *different*
///   components — two stored positions on a diagonal leave both of the other
///   corners straddling the two. The **minimum-norm** solution is taken, which
///   is what a pseudo-inverse would give and the one choice that is symmetric
///   between the two axes. It leaves those corners at the mean of what the two
///   components imply.
/// - **A coordinate no stored position sits on.** Unreachable for a derived
///   grid, whose coordinate set *is* the stored positions' coordinates, and
///   reachable for a puppet nothing validated — a keypoint whose position is
///   short of a coordinate contributes to one axis's set while sitting at no
///   grid position. Those take the fitted value either side of them,
///   interpolated by coordinate and held at the ends, which is the rule this
///   project already takes outside every stored domain.
struct FillPlan {
    rows: usize,
    columns: usize,
    keypoints: usize,
    /// Per keypoint, what one unit of its value is worth to each of the
    /// `rows + columns` terms: `terms[keypoint * (rows + columns) + level]`,
    /// the axis-zero coordinates first. All zero for a keypoint at no grid
    /// position, which contributes to no fit.
    terms: Vec<f64>,
}

/// A binding's stored values, as the fit reads them: a flat run of numbers per
/// keypoint, whatever the binding drives.
#[derive(Clone, Copy)]
enum Values<'a> {
    Transform(&'a [rigel_format::Transform]),
    Deformation(&'a [Vec<[f64; 2]>]),
    Opacity(&'a [f64]),
    Joint(&'a [rigel_format::JointDrive]),
}

impl Values<'_> {
    /// How many numbers one keypoint's value carries.
    ///
    /// The **smallest** vertex count for a deformation whose entries disagree,
    /// which `value-count` refuses and install cannot: a vertex only some
    /// keypoints carry is one the fit has no column for, and extending it from
    /// the one keypoint that has it would be inventing an offset rather than
    /// fitting one.
    fn components(&self) -> usize {
        match self {
            Values::Transform(_) => 5,
            Values::Deformation(values) => 2 * values.iter().map(Vec::len).min().unwrap_or(0),
            Values::Opacity(_) => 1,
            Values::Joint(_) => 2,
        }
    }

    fn len(&self) -> usize {
        match self {
            Values::Transform(values) => values.len(),
            Values::Deformation(values) => values.len(),
            Values::Opacity(values) => values.len(),
            Values::Joint(values) => values.len(),
        }
    }

    fn at(&self, keypoint: usize, component: usize) -> f64 {
        match self {
            Values::Transform(values) => {
                let value = &values[keypoint];
                match component {
                    Fill::TRANSLATION_X => value.translation[0],
                    Fill::TRANSLATION_Y => value.translation[1],
                    Fill::ROTATION => value.rotation,
                    Fill::SCALE_X => value.scale[0],
                    _ => value.scale[1],
                }
            }
            Values::Deformation(values) => values[keypoint][component / 2][component % 2],
            // One component, so the index says which and there is nothing to
            // choose between.
            Values::Opacity(values) => values[keypoint],
            // **A length that is not driven is `1`**, the contribution that
            // changes nothing for a quantity that composes by multiplication
            // (`docs/requirements/deformation.md`). The fit sees the value
            // the pass would have used, so an unstored grid position extends
            // from the same numbers the stored ones contribute.
            Values::Joint(values) => match component {
                Fill::ANGLE => values[keypoint].angle,
                _ => values[keypoint].length.unwrap_or(1.0),
            },
        }
    }
}

impl FillPlan {
    /// The plan for one parameter, or `None` where no binding on it has an
    /// unstored position to fill.
    ///
    /// Nothing is built for a complete grid, which is every parameter in the
    /// corpus and the case worth costing nothing, nor for a one-dimensional
    /// parameter, whose every grid position carries the keypoint its
    /// coordinate came from.
    fn of(grid: &Grid, keypoints: usize) -> Option<FillPlan> {
        if grid.coordinates.len() != 2 {
            return None;
        }
        let rows = grid.coordinates[0].len();
        let columns = grid.coordinates[1].len();
        let levels = rows + columns;
        if rows == 0 || columns == 0 {
            return None;
        }

        let observed: Vec<(usize, usize, usize)> = grid
            .keypoints
            .iter()
            .enumerate()
            .filter_map(|(cell, held)| {
                held.map(|keypoint| (cell / columns, cell % columns, keypoint as usize))
            })
            .collect();
        if observed.is_empty() || observed.len() == grid.keypoints.len() {
            return None;
        }

        // The normal equations: `deg(u) a(u) + Σ b(v) = Σ y` per coordinate,
        // which is symmetric and singular by one dimension per connected
        // component.
        let mut matrix = vec![0.0f64; levels * levels];
        let mut degree = vec![0usize; levels];
        let mut component = Components::new(levels);
        for (row, column, _) in &observed {
            let column = rows + column;
            matrix[row * levels + row] += 1.0;
            matrix[column * levels + column] += 1.0;
            matrix[row * levels + column] += 1.0;
            matrix[column * levels + row] += 1.0;
            degree[*row] += 1;
            degree[column] += 1;
            component.join(*row, column);
        }

        // One equation per component is implied by the rest, so one is
        // replaced by *this coordinate's term is zero* to make the system
        // solvable at all. Which coordinate it is decides the gauge, and the
        // gauge is fixed afterwards.
        let pinned: Vec<usize> = (0..levels).filter(|at| component.leads(*at)).collect();
        for at in &pinned {
            for column in 0..levels {
                matrix[at * levels + column] = 0.0;
            }
            matrix[at * levels + at] = 1.0;
        }
        let factorised = factorise(&mut matrix, levels)?;

        let mut terms = vec![0.0f64; keypoints * levels];
        for (row, column, keypoint) in &observed {
            if *keypoint >= keypoints {
                continue;
            }
            let mut one = vec![0.0f64; levels];
            one[*row] += 1.0;
            one[rows + *column] += 1.0;
            for at in &pinned {
                one[*at] = 0.0;
            }
            substitute(&matrix, &factorised, levels, &mut one);
            balance(&mut one, rows, &component);
            hold_unobserved(&mut one, grid, rows, &degree);
            terms[keypoint * levels..(keypoint + 1) * levels].copy_from_slice(&one);
        }

        Some(FillPlan {
            rows,
            columns,
            keypoints,
            terms,
        })
    }

    /// One binding's fill, or `None` where it stores no value at some keypoint
    /// its parameter declares.
    ///
    /// A binding short of a value is what `value-count` refuses unless the
    /// binding is marked stale, so this is a puppet nothing validated; the
    /// positions it has no value at keep the identity they had before the
    /// extension existed, rather than being fitted from a value set the file
    /// does not describe.
    fn apply(&self, values: Values) -> Option<Fill> {
        let components = values.components();
        if values.len() < self.keypoints || components == 0 {
            return None;
        }
        let levels = self.rows + self.columns;
        let mut fitted = vec![0.0f64; levels * components];
        for keypoint in 0..self.keypoints {
            for level in 0..levels {
                let term = self.terms[keypoint * levels + level];
                if term == 0.0 {
                    continue;
                }
                for component in 0..components {
                    fitted[level * components + component] += term * values.at(keypoint, component);
                }
            }
        }
        let columns = fitted.split_off(self.rows * components);
        Some(Fill {
            components,
            rows: fitted,
            columns,
        })
    }
}

/// Which coordinates the stored positions tie together — a union-find over the
/// two axes' coordinates at once, the axis-zero ones first.
struct Components {
    of: Vec<usize>,
}

impl Components {
    fn new(levels: usize) -> Components {
        Components {
            of: (0..levels).collect(),
        }
    }

    fn find(&self, mut at: usize) -> usize {
        while self.of[at] != at {
            at = self.of[at];
        }
        at
    }

    fn join(&mut self, left: usize, right: usize) {
        let (left, right) = (self.find(left), self.find(right));
        if left != right {
            // Toward the lower index, so that a component's representative is
            // its lowest coordinate and the pinning below is the file's choice
            // rather than a traversal's.
            let (low, high) = (left.min(right), left.max(right));
            self.of[high] = low;
        }
    }

    fn leads(&self, at: usize) -> bool {
        self.find(at) == at
    }
}

/// Takes the minimum-norm solution out of the one the pinning produced.
///
/// Within a component, shifting every `a` up by `s` and every `b` down by it
/// leaves every fitted value alone, so the pinning's choice is arbitrary and
/// the norm picks one: the `s` minimising `Σa² + Σb²`, which is where the two
/// axes carry the fit equally.
fn balance(terms: &mut [f64], rows: usize, component: &Components) {
    let levels = terms.len();
    let mut sum = vec![0.0f64; levels];
    let mut size = vec![0usize; levels];
    for (at, term) in terms.iter().enumerate() {
        let lead = component.find(at);
        sum[lead] += if at < rows { -term } else { *term };
        size[lead] += 1;
    }
    for (at, term) in terms.iter_mut().enumerate() {
        let lead = component.find(at);
        let shift = sum[lead] / size[lead] as f64;
        if at < rows {
            *term += shift;
        } else {
            *term -= shift;
        }
    }
}

/// Gives a coordinate no stored position sits on the fitted terms either side
/// of it, interpolated by coordinate and held at the ends.
///
/// Unreachable for a derived grid — see [`FillPlan`] — and what keeps the fill
/// defined at every position for a puppet nothing validated.
fn hold_unobserved(terms: &mut [f64], grid: &Grid, rows: usize, degree: &[usize]) {
    for (axis, coordinates) in grid.coordinates.iter().enumerate() {
        let base = if axis == 0 { 0 } else { rows };
        let observed = |at: usize| degree[base + at] > 0;
        if (0..coordinates.len()).all(observed) {
            continue;
        }
        let read: Vec<f64> = terms[base..base + coordinates.len()].to_vec();
        for at in 0..coordinates.len() {
            if observed(at) {
                continue;
            }
            let low = (0..at).rev().find(|found| observed(*found));
            let high = (at + 1..coordinates.len()).find(|found| observed(*found));
            terms[base + at] = match (low, high) {
                (Some(low), Some(high)) => {
                    let span = coordinates[high] - coordinates[low];
                    let fraction = if span > 0.0 {
                        (coordinates[at] - coordinates[low]) / span
                    } else {
                        0.0
                    };
                    read[low] + (read[high] - read[low]) * fraction
                }
                (Some(low), None) => read[low],
                (None, Some(high)) => read[high],
                (None, None) => 0.0,
            };
        }
    }
}

/// An in-place LU factorisation with partial pivoting.
///
/// `None` where the matrix is singular to working precision, which the pinned
/// normal equations are not for any grid this is built for and which costs the
/// binding its fill rather than the install a panic.
fn factorise(matrix: &mut [f64], size: usize) -> Option<Vec<usize>> {
    let mut order: Vec<usize> = (0..size).collect();
    for step in 0..size {
        let mut pivot = step;
        for row in step + 1..size {
            if matrix[row * size + step].abs() > matrix[pivot * size + step].abs() {
                pivot = row;
            }
        }
        if matrix[pivot * size + step] == 0.0 {
            return None;
        }
        if pivot != step {
            for column in 0..size {
                matrix.swap(step * size + column, pivot * size + column);
            }
            order.swap(step, pivot);
        }
        let diagonal = matrix[step * size + step];
        for row in step + 1..size {
            let factor = matrix[row * size + step] / diagonal;
            matrix[row * size + step] = factor;
            if factor == 0.0 {
                continue;
            }
            for column in step + 1..size {
                matrix[row * size + column] -= factor * matrix[step * size + column];
            }
        }
    }
    Some(order)
}

/// Solves against a factorisation, in place.
fn substitute(matrix: &[f64], order: &[usize], size: usize, rhs: &mut [f64]) {
    let mut permuted = vec![0.0f64; size];
    for (row, from) in order.iter().enumerate() {
        permuted[row] = rhs[*from];
    }
    for row in 1..size {
        let mut sum = permuted[row];
        for column in 0..row {
            sum -= matrix[row * size + column] * permuted[column];
        }
        permuted[row] = sum;
    }
    for row in (0..size).rev() {
        let mut sum = permuted[row];
        for column in row + 1..size {
            sum -= matrix[row * size + column] * permuted[column];
        }
        permuted[row] = sum / matrix[row * size + row];
    }
    rhs.copy_from_slice(&permuted);
}

/// The tree's depth-first preorder, siblings in their stored order.
///
/// Tolerant of a tree that is not one, for the reason the module comment gives:
/// a node reachable from no root, and a cycle, both have to come out as some
/// order. Anything the walk did not reach is appended in stored order, so that
/// the preorder is a permutation of the nodes however malformed the tree is —
/// a node missing from it would be a node the pass never evaluated.
fn preorder(nodes: &[ResolvedNode]) -> Vec<NodeHandle> {
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let mut roots: Vec<usize> = Vec::new();
    for (at, node) in nodes.iter().enumerate() {
        match node.parent {
            Some(parent) if parent.0 != at => children[parent.0].push(at),
            _ => roots.push(at),
        }
    }

    let mut seen = vec![false; nodes.len()];
    let mut out = Vec::with_capacity(nodes.len());
    let mut stack: Vec<usize> = roots.into_iter().rev().collect();
    while let Some(at) = stack.pop() {
        if std::mem::replace(&mut seen[at], true) {
            continue;
        }
        out.push(NodeHandle(at));
        stack.extend(children[at].iter().rev());
    }
    for (at, reached) in seen.iter().enumerate() {
        if !reached {
            out.push(NodeHandle(at));
        }
    }
    out
}

/// Every track driving each parameter, in the order stage 2 sums them.
///
/// Grouped by parameter, and within a parameter by **animation identifier and
/// then track identifier** — the order `docs/evaluation.md` fixes, derived
/// once here so that a frame neither sorts nor searches for it. A track whose
/// parameter resolves to nothing drives nothing and is not in the list.
fn parameter_tracks(
    parameters: &[ResolvedParameter],
    animations: &[ResolvedAnimation],
) -> (Vec<(u32, u32)>, Vec<usize>) {
    let mut per_parameter: Vec<Vec<(Id, Id, u32, u32)>> = Vec::with_capacity(parameters.len());
    per_parameter.resize_with(parameters.len(), Vec::new);
    for (at, animation) in animations.iter().enumerate() {
        for (track_at, track) in animation.tracks.iter().enumerate() {
            if let Some(parameter) = track.parameter {
                per_parameter[parameter.0].push((
                    animation.id,
                    track.id,
                    at as u32,
                    track_at as u32,
                ));
            }
        }
    }

    let mut flat = Vec::new();
    let mut spans = vec![0];
    for mut tracks in per_parameter {
        tracks.sort_by_key(|(animation, track, _, _)| (*animation, *track));
        flat.extend(tracks.iter().map(|(_, _, at, track_at)| (*at, *track_at)));
        spans.push(flat.len());
    }
    (flat, spans)
}

/// Where each entity's run starts in a flat buffer, with the total at the end.
///
/// One more entry than there are entities, so that a span is a pair of
/// neighbours and the last entity needs no special case.
pub(crate) fn spans(lengths: impl Iterator<Item = usize>) -> Vec<usize> {
    let mut at = 0;
    let mut spans = vec![0];
    for length in lengths {
        at += length;
        spans.push(at);
    }
    spans
}

/// An identifier-to-position table, sorted so a lookup is a binary search.
fn index_by_id(ids: impl Iterator<Item = Id>) -> Vec<(Id, usize)> {
    let mut table: Vec<(Id, usize)> = ids.enumerate().map(|(at, id)| (id, at)).collect();
    table.sort_unstable();
    table
}

/// Where an identifier sits, or `None` when the puppet carries no such entity.
fn find(table: &[(Id, usize)], id: Id) -> Option<usize> {
    table
        .binary_search_by_key(&id, |(stored, _)| *stored)
        .ok()
        .map(|found| table[found].1)
}

/// The positions in a table, in identifier order.
fn by_identifier(table: &[(Id, usize)]) -> impl Iterator<Item = usize> + '_ {
    table.iter().map(|(_, at)| *at)
}

#[cfg(test)]
mod tests {
    use rigel_format::{
        Animation, Axis, AxisPolarity, Binding, BindingValues, ChannelMapping, CompositionMode,
        EndBehaviour, Extensions, Keyframe, Keypoint, Mesh, Node, Parameter, Part, PhysicsNode,
        Preserved, ResponseCurve, TextureFlip, Track, Transform,
    };

    use super::*;

    fn transform(x: f64) -> Transform {
        Transform {
            translation: [x, 0.0],
            rotation: 0.0,
            scale: [1.0, 1.0],
        }
    }

    fn mesh(vertices: usize) -> Mesh {
        Mesh {
            vertices: vec![[0.0, 0.0]; vertices],
            uvs: vec![[0.0, 0.0]; vertices],
            triangles: Vec::new(),
        }
    }

    /// A cage's rest grid is **regular, row-major and centred on the node's
    /// origin** — derived from three numbers rather than stored, which is what
    /// makes a grid that is not regular unreachable (`CAGE-1`).
    #[test]
    fn a_cages_rest_grid_is_regular_and_centred() {
        let cage = rigel_format::Cage {
            rows: 3,
            columns: 2,
            extent: [4.0, 10.0],
        };
        assert_eq!(
            cage_rest_points(&cage),
            vec![
                [-2.0, -5.0],
                [2.0, -5.0],
                [-2.0, 0.0],
                [2.0, 0.0],
                [-2.0, 5.0],
                [2.0, 5.0],
            ],
            "row-major, evenly spaced across the extent, centred on the origin"
        );
    }

    /// The centring clause stated as the property it exists for: reflecting
    /// any rest point across either axis of the node's own space finds another
    /// rest point, which is what makes a mirrored cage map points onto points.
    #[test]
    fn reflecting_a_rest_point_across_either_axis_finds_another() {
        let points = cage_rest_points(&rigel_format::Cage {
            rows: 4,
            columns: 5,
            extent: [20.0, 6.0],
        });
        for [x, y] in &points {
            for mirrored in [[-x, *y], [*x, -y], [-x, -y]] {
                assert!(
                    points.contains(&mirrored),
                    "{mirrored:?} is the reflection of {:?} and is not a rest point",
                    [x, y]
                );
            }
        }
    }

    fn part(mask: Id, vertices: usize) -> NodeBody {
        NodeBody::Part(Part {
            mesh: mesh(vertices),
            texture: Id(40),
            texture_flip: TextureFlip::default(),
            opacity: rigel_format::DEFAULT_OPACITY,
            blend_mode: rigel_format::BlendMode::Normal,
            masks: if mask == Id::NONE {
                Vec::new()
            } else {
                vec![rigel_format::Mask {
                    source: mask,
                    invert: false,
                }]
            },
            provenance: None,
        })
    }

    fn node(id: u64, parent: u64, body: NodeBody) -> Node {
        Node {
            id: Id(id),
            parent: Id(parent),
            name: format!("node-{id}"),
            transform: transform(id as f64),
            body,
            extensions: Extensions::default(),
        }
    }

    fn parameter(id: u64, order: Option<i64>, mappable: bool, neutral: f64) -> Parameter {
        Parameter {
            id: Id(id),
            name: format!("parameter-{id}"),
            axes: vec![Axis {
                range: [-1.0, 1.0],
                polarity: AxisPolarity::Bilateral,
            }],
            keypoints: vec![
                Keypoint {
                    id: Id(id * 10),
                    position: vec![-1.0],
                    neutral: false,
                },
                Keypoint {
                    id: Id(id * 10 + 1),
                    position: vec![neutral],
                    neutral: true,
                },
            ],
            order,
            mappable,
        }
    }

    /// A mapping onto a **one-dimensional** parameter: one channel and one
    /// curve, which is one per axis.
    fn mapping(id: u64, channel: &str, parameter: u64) -> ChannelMapping {
        ChannelMapping {
            id: Id(id),
            channel: vec![channel.to_owned()],
            parameter: Id(parameter),
            source: "tracker".to_owned(),
            response_curve: vec![ResponseCurve {
                points: vec![[0.0, 0.0], [1.0, 1.0]],
            }],
        }
    }

    fn binding(id: u64, parameter: u64, target: u64, stale: bool) -> Binding {
        Binding {
            id: Id(id),
            kind: BindingKind::Transform,
            parameter: Id(parameter),
            target: Id(target),
            values: BindingValues::Transform(vec![transform(0.0), transform(1.0)]),
            stale,
            grid: None,
        }
    }

    /// A puppet with one of everything this module resolves, and **stored out
    /// of canonical order on purpose**: the nodes are not in preorder and the
    /// bindings are not in identifier order, so an implementation that trusted
    /// the collection's order would be visible here rather than only on a file
    /// somebody hand-edited.
    fn subject() -> Puppet {
        Puppet {
            id: Id(1),
            name: "subject".to_owned(),
            high_water_mark: 1_000,
            root: Id(10),
            gravity: 1.0,
            composition_mode: CompositionMode::Sum,
            declared_version: None,
            nodes: vec![
                node(11, 10, part(Id(13), 3)),
                node(
                    10,
                    Id::NONE.0,
                    NodeBody::Composite(rigel_format::Composite::default()),
                ),
                node(
                    12,
                    10,
                    NodeBody::Physics(PhysicsNode {
                        length: 1.0,
                        gravity: 1.0,
                        frequency: 1.0,
                        angle_damping: 0.5,
                        length_damping: 0.5,
                        output: Id(21),
                        output_source: Vec::new(),
                        output_scale: Vec::new(),
                    }),
                ),
                node(13, 10, part(Id::NONE, 2)),
            ],
            parameters: vec![
                parameter(20, Some(2), true, 0.25),
                parameter(21, None, false, -0.5),
                parameter(22, Some(1), false, 0.0),
                parameter(23, Some(0), false, 0.0),
            ],
            bindings: vec![
                binding(51, 20, 13, true),
                binding(50, 20, 11, false),
                binding(52, 20, 999, false),
            ],
            animations: vec![Animation {
                id: Id(60),
                name: "idle".to_owned(),
                tracks: vec![Track {
                    id: Id(61),
                    parameter: Id(22),
                    blend_in_duration: 0.0,
                    blend_out_duration: 0.0,
                    keyframes: vec![Keyframe {
                        time: 0.0,
                        value: vec![0.0],
                        interpolation: rigel_format::Interpolation::Linear,
                        control_points: None,
                    }],
                }],
                end_behaviour: EndBehaviour::Hold,
                triggers: Vec::new(),
            }],
            channel_mappings: vec![
                mapping(30, "head_x", 22),
                mapping(31, "head_x", 21),
                mapping(32, "a_blink", 20),
            ],
            textures: Vec::new(),
            extensions: Extensions::default(),
            preserved: Preserved::default(),
        }
    }

    /// The handle a stored identifier resolved to, for an assertion that wants
    /// to name the entity rather than its position.
    fn at(resolved: &Resolved, id: u64) -> NodeHandle {
        resolved.node(Id(id)).expect("the node resolves")
    }

    /// A node's **stored** opacity is what the pose rests at, and a kind that
    /// carries none rests fully opaque.
    ///
    /// The install-time half of `docs/evaluation.md` stage 4: the stored value
    /// is a factor of the product rather than a starting point the bindings
    /// replace, so it has to be in the buffer before stage 4 multiplies into
    /// it.
    #[test]
    fn a_stored_opacity_is_what_the_pose_rests_at() {
        let mut puppet = subject();
        let NodeBody::Part(part) = &mut puppet.nodes[0].body else {
            panic!("node 11 is a part")
        };
        part.opacity = 0.25;

        let resolved = Resolved::of(&puppet).0;
        assert_eq!(resolved.rest_opacity[at(&resolved, 11).0], 0.25);
        assert_eq!(
            resolved.rest_opacity[at(&resolved, 12).0],
            1.0,
            "a physics node carries no opacity and is fully opaque"
        );
    }

    /// **A blend mode this build has never heard of resolves to `normal` at
    /// install**, which is what *inert* means for this field: the node is
    /// drawn as though it carried none (`DRAW-14`,
    /// `docs/format.md`, *An unfamiliar value in a field this build knows*).
    ///
    /// Resolved here rather than at the draw, so that the frame loop never
    /// compares a token and stage 7 has one answer per node. The token itself
    /// stays in the puppet, which is what writes it back verbatim.
    #[test]
    fn an_unfamiliar_blend_mode_resolves_to_normal() {
        let mut puppet = subject();
        let NodeBody::Part(part) = &mut puppet.nodes[0].body else {
            panic!("node 11 is a part")
        };
        part.blend_mode = BlendMode::Unfamiliar(String::from("overlay"));

        let resolved = Resolved::of(&puppet).0;
        assert_eq!(
            resolved.blend_modes[at(&resolved, 11).0],
            BlendMode::Normal,
            "the node is drawn as though the field were absent"
        );

        // And a mode it does know is carried through, so the arm above is not
        // simply answering `normal` to everything.
        let NodeBody::Part(part) = &mut puppet.nodes[0].body else {
            panic!("node 11 is a part")
        };
        part.blend_mode = BlendMode::Screen;
        let resolved = Resolved::of(&puppet).0;
        assert_eq!(resolved.blend_modes[at(&resolved, 11).0], BlendMode::Screen);
    }

    #[test]
    fn the_preorder_is_the_trees_and_not_the_stored_order() {
        let resolved = Resolved::of(&subject()).0;
        assert_eq!(
            resolved
                .preorder
                .iter()
                .map(|node| resolved.nodes[node.0].id)
                .collect::<Vec<_>>(),
            vec![Id(10), Id(11), Id(12), Id(13)],
            "the walk followed the stored order rather than the tree"
        );
    }

    #[test]
    fn every_node_appears_in_the_preorder_exactly_once() {
        let mut puppet = subject();
        // A node whose parent is nobody, which no validated file carries and
        // which install cannot refuse.
        puppet.nodes.push(node(
            14,
            777,
            NodeBody::Composite(rigel_format::Composite::default()),
        ));
        let resolved = Resolved::of(&puppet).0;
        let mut seen: Vec<usize> = resolved.preorder.iter().map(|node| node.0).collect();
        seen.sort_unstable();
        assert_eq!(
            seen,
            (0..resolved.nodes.len()).collect::<Vec<_>>(),
            "a node the pass would never evaluate is missing from the preorder"
        );
    }

    #[test]
    fn a_cycle_comes_out_as_an_order_rather_than_a_hang() {
        let mut puppet = subject();
        puppet.nodes[1].parent = Id(13);
        let resolved = Resolved::of(&puppet).0;
        assert_eq!(resolved.preorder.len(), resolved.nodes.len());
    }

    /// One entry of a kind this build cannot read, hanging from `parent`.
    ///
    /// `source` and `typed_siblings_before` are the writer's and nothing here
    /// reads either, which is the point: the only members that reach the
    /// runtime are the identifier and the parent.
    fn opaque(id: u64, parent: u64) -> rigel_format::OpaqueNode {
        rigel_format::OpaqueNode {
            id: Id(id),
            parent: Id(parent),
            kind: format!("kind-{id}"),
            typed_siblings_before: 0,
            source: Vec::new(),
        }
    }

    /// `UNK-1` — an entry of an unfamiliar kind is an **identity link**, not a
    /// wall: the node beneath it resolves to whatever the entry hangs from.
    ///
    /// A build resolving the parent against the nodes it can read makes the
    /// subtree a second root, so every deformer above the entry stops acting
    /// on it — *the recognised cage enclosing it still acts on it* is the
    /// clause that fails.
    #[test]
    fn a_parent_of_an_unfamiliar_kind_resolves_to_what_that_entry_hangs_from() {
        let mut puppet = subject();
        puppet.preserved.opaque_nodes.push(opaque(90, 10));
        puppet.nodes[0].parent = Id(90);
        let resolved = Resolved::of(&puppet).0;
        assert_eq!(
            resolved.nodes[at(&resolved, 11).0].parent,
            Some(at(&resolved, 10)),
            "the entry took the subtree out of the tree rather than passing it \
             through"
        );
    }

    /// The same through **several** unfamiliar entries, which a later version
    /// nesting two of its own kinds produces.
    #[test]
    fn a_chain_of_unfamiliar_entries_resolves_through_all_of_them() {
        let mut puppet = subject();
        puppet.preserved.opaque_nodes.push(opaque(91, 90));
        puppet.preserved.opaque_nodes.push(opaque(90, 10));
        puppet.nodes[0].parent = Id(91);
        let resolved = Resolved::of(&puppet).0;
        assert_eq!(
            resolved.nodes[at(&resolved, 11).0].parent,
            Some(at(&resolved, 10))
        );
    }

    /// A cycle among unfamiliar entries terminates rather than hanging. The
    /// validator names it; the reader runs first, so install meets it.
    #[test]
    fn a_cycle_among_unfamiliar_entries_resolves_to_no_parent() {
        let mut puppet = subject();
        puppet.preserved.opaque_nodes.push(opaque(90, 91));
        puppet.preserved.opaque_nodes.push(opaque(91, 90));
        puppet.nodes[0].parent = Id(90);
        let resolved = Resolved::of(&puppet).0;
        assert_eq!(resolved.nodes[at(&resolved, 11).0].parent, None);
    }

    /// An entry of an unfamiliar kind is a parent and never a **target**: a
    /// binding naming one drives nothing, and a mask naming one masks with
    /// nothing. Passing those through would be a guess about what the kind is
    /// for, which is what `UNK-4` refuses.
    #[test]
    fn an_unfamiliar_entry_is_walked_through_as_a_parent_and_never_as_a_target() {
        let mut puppet = subject();
        puppet.preserved.opaque_nodes.push(opaque(90, 10));
        puppet.bindings[1].target = Id(90);
        let resolved = Resolved::of(&puppet).0;
        let binding = resolved
            .bindings
            .iter()
            .find(|binding| binding.id == Id(50))
            .expect("the binding is there");
        assert_eq!(binding.target, None, "a binding resolved onto the entry");
    }

    #[test]
    fn every_reference_a_node_carries_is_resolved() {
        let resolved = Resolved::of(&subject()).0;
        let part = &resolved.nodes[at(&resolved, 11).0];
        assert_eq!(part.parent, Some(at(&resolved, 10)));
        assert_eq!(part.mask, Some(at(&resolved, 13)), "a mask is a reference");
        assert_eq!(part.vertices, 3);
        let physics = &resolved.nodes[at(&resolved, 12).0];
        assert_eq!(
            physics.drives,
            resolved.parameter(Id(21)),
            "the one parameter a physics node drives is a reference"
        );
        assert_eq!(resolved.nodes[at(&resolved, 10).0].parent, None);
    }

    #[test]
    fn a_reference_to_nothing_resolves_to_none_rather_than_panicking() {
        let resolved = Resolved::of(&subject()).0;
        let dangling = resolved
            .bindings
            .iter()
            .find(|binding| binding.id == Id(52))
            .expect("the binding is there");
        assert_eq!(dangling.target, None);
        assert!(
            resolved
                .nodes
                .iter()
                .all(|node| !node.bindings.contains(&2)),
            "a binding targeting nothing was attached to a node anyway"
        );
        assert_eq!(resolved.node(Id(999)), None);
    }

    #[test]
    fn bindings_are_in_ascending_binding_identifier() {
        let resolved = Resolved::of(&subject()).0;
        assert_eq!(
            resolved
                .bindings
                .iter()
                .map(|binding| binding.id)
                .collect::<Vec<_>>(),
            vec![Id(50), Id(51), Id(52)],
            "the stored order reached the pass"
        );
        let stale = &resolved.bindings[1];
        assert!(stale.stale, "a stale binding keeps its mark");
        assert_eq!(stale.target, Some(at(&resolved, 13)));
        assert_eq!(resolved.nodes[at(&resolved, 11).0].bindings, vec![0]);
    }

    #[test]
    fn a_tracks_parameter_is_resolved() {
        let resolved = Resolved::of(&subject()).0;
        let track = &resolved.animations[0].tracks[0];
        assert_eq!(track.parameter, resolved.parameter(Id(22)));
        assert_eq!(resolved.animation(Id(60)), Some(AnimationHandle(0)));
    }

    #[test]
    fn the_mapping_list_is_in_presentation_order_and_hiding_is_not_forbidding() {
        let resolved = Resolved::of(&subject()).0;
        assert_eq!(
            resolved
                .mapping_targets
                .iter()
                .map(|parameter| resolved.parameters[parameter.0].id)
                .collect::<Vec<_>>(),
            // 22 before 20 by stored order; 21 last because it carries none;
            // 23 absent because it is neither mappable nor mapped.
            vec![Id(22), Id(20), Id(21)],
        );
    }

    #[test]
    fn a_channel_name_is_resolved_once_per_mapping_and_the_distinct_names_are_the_channels() {
        let (resolved, resolutions) = Resolved::of(&subject());
        assert_eq!(
            resolutions, 3,
            "one name resolution per mapping, at install and never again"
        );
        assert_eq!(
            resolved
                .channels
                .iter()
                .map(|channel| channel.name.as_str())
                .collect::<Vec<_>>(),
            vec!["a_blink", "head_x"],
            "two mappings reading one channel are one channel"
        );
        let head = resolved.channel("head_x").expect("the channel resolves");
        assert_eq!(resolved.channels[head.0].mappings, vec![0, 1]);
        assert_eq!(resolved.channel("nothing_sends_this"), None);
        assert_eq!(resolved.mappings[0].channels, vec![head]);
        assert_eq!(resolved.mappings[0].parameter, resolved.parameter(Id(22)));
    }

    #[test]
    fn a_parameter_rests_at_its_neutral_keypoint() {
        let resolved = Resolved::of(&subject()).0;
        assert_eq!(resolved.rest_parameters, vec![0.25, -0.5, 0.0, 0.0]);
    }

    #[test]
    fn a_parameter_with_no_neutral_keypoint_rests_inside_its_declared_range() {
        let mut puppet = subject();
        puppet.parameters[0].keypoints.clear();
        puppet.parameters[1].axes[0].range = [2.0, 4.0];
        puppet.parameters[1].keypoints.clear();
        let resolved = Resolved::of(&puppet).0;
        assert_eq!(
            &resolved.rest_parameters[..2],
            &[0.0, 2.0],
            "a parameter with nothing authored as its rest left its own range"
        );
    }

    #[test]
    fn parameters_and_animations_come_back_in_identifier_order() {
        let mut puppet = subject();
        puppet.parameters.reverse();
        let resolved = Resolved::of(&puppet).0;
        assert_eq!(
            resolved
                .parameters_by_identifier()
                .iter()
                .map(|parameter| resolved.parameters[parameter.0].id)
                .collect::<Vec<_>>(),
            vec![Id(20), Id(21), Id(22), Id(23)],
        );
        assert_eq!(
            resolved.animations_by_identifier(),
            vec![AnimationHandle(0)]
        );
    }
}
