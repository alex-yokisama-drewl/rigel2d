//! What the evaluation pass counts.
//!
//! `docs/runtime.md`: counters are the requirement, because there is no
//! reference machine for routine testing and wall-clock figures are targets
//! nothing checks day to day.
//!
//! **Two of these are budget quantities and the rest are not**, which is why
//! this struct reads as two things at once. [`Counters::vertices_deformed`]
//! and [`Counters::binding_evaluations`] are rows of
//! `docs/requirements/platform.md`'s *How this is verified*, counted here
//! because the evaluation pass is the only honest source for either — the
//! command stream carries placed geometry and says nothing about how many
//! points a deformer moved to place it. The counted set as a whole is
//! [`crate::counted`], and the ceilings are S6's (`docs/wip/plan.md`).
//!
//! The rest is not a performance measurement. Identifiers resolve to
//! handles once, at load and at source connection, and influence is derived
//! once, at install, from rest geometry — so for both of those **a non-zero
//! count across a frame is a defect rather than a regression**. The first is
//! the enforcement of [I3](../../../docs/invariants.md) in the frame loop and
//! the second of `docs/evaluation.md`'s *Install derivation*, and both are
//! this feature's to deliver.
//!
//! Points outside a cage's extent are the exception, and are here because the
//! model deliberately tells nobody about them (`INF-7`).
//!
//! The two joint counters are a third thing again: they rise **every frame**,
//! and what is asserted is what they rise *by*. A per-frame quantity whose
//! value is fixed by the puppet rather than by what is beneath it is the one
//! shape in which *the cost does not grow with the art* is a counter rather
//! than a promise.

/// What the runtime has counted since it was installed.
///
/// A snapshot, taken by [`crate::Runtime::counters`]. This struct is
/// non-exhaustive in spirit rather than in attribute: a field added here later
/// is not a breaking change nobody wants.
///
/// **The two the table names are now here.** *Vertices deformed* and *binding
/// evaluations* are per-frame quantities of
/// `docs/requirements/platform.md`'s *How this is verified*, and the
/// evaluation pass is where they can honestly come from — the command stream
/// carries placed geometry and says nothing about how many points a deformer
/// moved to place it. Draw calls, state changes, offscreen passes and
/// estimated shaded pixels are read from the stream and live in
/// [`crate::render::FrameCounters`]; heap allocations are the **test
/// binary's** global allocator's and are deliberately in no struct here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Counters {
    /// How many times a name has been resolved to a handle.
    ///
    /// Rises when a source connects ([`crate::Runtime::connect_channel`]) and
    /// at install. **Zero across a frame** is the assertion
    /// (`docs/concerns/performance.md`, *The frame loop*): nothing in the pass
    /// resolves by name, so a difference across [`crate::Runtime::advance`] is
    /// an I3 violation.
    pub name_resolutions: u64,
    /// How many points' **influence** has been derived — one per point per
    /// enclosing deformer, which is the point-passes
    /// `docs/evaluation.md` charges an install by.
    ///
    /// Here for the same reason name resolutions are: influence is derived
    /// from rest geometry at install, so **zero across a frame** is the
    /// assertion and a difference across [`crate::Runtime::advance`] is a
    /// defect rather than a regression (`NEST-4`, `WORK-1`,
    /// `docs/vocabulary.md`, *Influence*).
    pub influence_derivations: u64,
    /// How many **node origins'** influence has been derived — one per node
    /// per enclosing deformer, which is node-passes and not point-passes.
    ///
    /// *Everything beneath a deformer passes through its map: mesh vertices,
    /// and each descendant node's own origin*
    /// (`docs/requirements/deformation.md`), so this is the same derivation
    /// over a different set of points, and it carries the same assertion:
    /// **zero across a frame** (`NEST-4`).
    ///
    /// Apart from [`Self::influence_derivations`] because the two grow with
    /// different things — one with the art beneath a deformer, the other with
    /// the **tree** beneath it — and a single number would hide which of them
    /// moved. `rigel_format`'s install-work charge prices both (it charges a
    /// node's origin as one more of its points), so neither counter is the
    /// charge: that figure multiplies a pass under a chain by the chain's
    /// joints, and these count passes.
    ///
    /// It was separate before the charge priced an origin at all, for a reason
    /// that no longer holds — *the charge walks only the nodes that own
    /// points*. That under-charge was task 5b's subject and is closed.
    pub origin_derivations: u64,
    /// How many points of **art** beneath a cage sit **outside its extent**,
    /// and so take bilinear coordinates outside the unit range.
    ///
    /// Extrapolating there is the specified behaviour rather than a defect
    /// (`docs/evaluation.md`, *A cage*) and the model deliberately flags it to
    /// nobody, so a counter is the only route by which a bug report could
    /// show it happened (`INF-7`).
    ///
    /// **A node's own origin does not move it.** `INF-7` is about art that
    /// overhangs a cage; a node whose origin sits outside one is an ordinary
    /// arrangement of the tree, and a number counting both would grow with
    /// the tree rather than with the overhang.
    pub points_outside_a_cage: u64,
    /// How many times a chain deformer's joints have been walked: its posed
    /// frames found by applying each joint's composed angle and length
    /// scale from the first joint on.
    ///
    /// **Once per chain per frame, never per point** (`WORK-3`). The obvious
    /// implementation recomputes the prefix for each point and makes the
    /// cost the product of joints and points, which is pleasant on a test
    /// strand and useless on real hair — so the assertion is that this rises
    /// by the chain count across a frame, whatever is beneath them.
    pub joint_walks: u64,
    /// How many joint contributions have been blended into a point: **two
    /// per point per chain enclosing it**, whatever the chain's length
    /// (`CHN-3`).
    ///
    /// A build that blends over a window of joints, or over all of them,
    /// looks right on a short chain and makes a long strand mushy. The count
    /// is what tells the two apart, because the geometry of a three-joint
    /// chain does not.
    pub joint_contributions: u64,
    /// How many **vertices** a deformer has displaced: one per vertex per
    /// enclosing deformer that contributed to it.
    ///
    /// **`docs/runtime.md`'s definition table owns what this counts**, and
    /// this comment defers to it rather than restating a second test. It is
    /// one of the per-frame quantities
    /// `docs/requirements/platform.md`'s *How this is verified* names, and
    /// unlike the counters above it a non-zero figure is the ordinary case:
    /// what is asserted is the **difference** across
    /// [`crate::Runtime::advance`], and `CNT-3` asserts that difference moves
    /// with the vertices beneath deformers and not with the texture count.
    ///
    /// Apart from [`Self::influence_derivations`], which counts the same
    /// point-passes **at install**: one says what deriving cost once, this
    /// says what a frame pays for it. A single number would make the per-frame
    /// figure unreadable, since install would have already banked a whole
    /// pass's worth.
    ///
    /// **Install's own pass is in it**, because stage 6 runs over the rest
    /// state so that the installed pose is the one the first `advance`
    /// reproduces. So this starts at one frame's worth, exactly as
    /// [`Self::joint_walks`] starts at the chain count.
    pub vertices_deformed: u64,
    /// How many bindings have been evaluated against their parameter's
    /// current value.
    ///
    /// **`docs/runtime.md`'s definition table owns what this counts.** One
    /// per binding whose contribution stage 3 computed, so a stale binding, a
    /// binding reading no parameter and a binding over a parameter with no
    /// grid to interpolate over are each **not** evaluated and not counted —
    /// the pass computes nothing for them.
    ///
    /// A per-frame quantity like [`Self::vertices_deformed`], read as a
    /// difference across [`crate::Runtime::advance`]. `CNT-3` asserts it moves
    /// with the bindings read and **not** with tree depth: one binding costs
    /// one evaluation wherever in the tree its node sits, and a build that
    /// re-evaluated a binding per ancestor would show it here and nowhere
    /// else.
    ///
    /// **Install does not evaluate bindings**, so this starts at zero: stages
    /// 3 and 4 run in [`crate::Runtime::advance`] alone.
    pub binding_evaluations: u64,
}
