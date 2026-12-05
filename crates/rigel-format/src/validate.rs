//! The validator: one validator, gating load and save, runnable standalone.
//!
//! `VAL-13` is the whole of this module's shape — the verdict the loader reaches
//! and the verdict the standalone command reaches must be the same verdict on
//! every file, because two validators that drift are two definitions of a valid
//! puppet.
//!
//! Every rejection names **the rule broken** and **at least one offending
//! identifier**, in bounded output (`VAL-12`). That is what makes a corpus of
//! one-defect fixtures worth having: a rejection that names no rule cannot be
//! attributed to the defect the fixture carries.
//!
//! # What is checked here, and what is checked by the reader
//!
//! [`validate`] sees a [`Puppet`] and nothing else, so the rules it can reach
//! are the ones a puppet holds: identity, the tree, references, ranges, counts,
//! finiteness. Three families are the reader's instead, because they are facts
//! about the **source text** that a puppet cannot carry — unmarked data, an
//! unfamiliar enumerated value, and a member that is simply absent. They are
//! raised in `crate::decode` and are listed in the table there.
//!
//! The consequence that is easiest to get wrong: **[`validate`] admits an
//! unfamiliar enumerated value unconditionally.** Whether one is legal depends
//! on the file's **declared version** (`docs/format.md`, *An unfamiliar value in
//! a field this build knows*), and a [`Puppet`] carries no version —
//! deliberately, because a save decides whether it is upgrading by reading the
//! file it replaces. Gating it here would load a later-minor file under `VER-1`
//! and then refuse to save it, which is the compatibility rule inverted.
//!
//! # The schema beside this module
//!
//! `docs/format.md` requires the validator to be runnable against the
//! specification without our code: `schema/puppet.schema.json` is what a JSON
//! Schema can express of these rules, and `schema/README.md` says where the
//! boundary falls and which rules stay here. A unit test below holds the
//! schema's member lists against `crate::decode`'s, so the two cannot drift.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::containment::{StoredKind, may_be_root, may_contain_stored};
use crate::load::Rejection;
use crate::puppet::{BindingKind, BindingValues, Id, Node, NodeBody, Parameter, Puppet, Transform};

/// A rule a puppet must satisfy, named so a rejection can be attributed.
///
/// Every rule `docs/format.md`'s *Validation* list states, plus the ones the
/// criteria add. A rule is a stable name: a fixture carries exactly one defect,
/// and the acceptance suite asserts the rejection names *that* rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rule {
    /// Identifiers are unique within a puppet, within and across kinds (`ID-5`).
    IdentifiersUnique,
    /// No identifier is above the high-water mark the puppet records.
    IdentifierWithinHighWaterMark,
    /// No entity carries the reserved identifier zero.
    IdentifierZeroReserved,
    /// The tree is acyclic. Binds the **tree**; a physics node driving a
    /// parameter a binding on its own ancestor reads is not a cycle (`PHYS-9`).
    TreeAcyclic,
    /// Exactly one node has no parent, and the puppet names it (`VAL-2`).
    ExactlyOneRoot,
    /// The root is a kind that contains ([`crate::may_be_root`]).
    RootIsAKindThatContains,
    /// Every node's children are of a kind its parent's kind may contain, read
    /// from [`crate::may_contain`] (`VAL-16`, `VAL-22`, `VAL-23`).
    Containment,
    /// Every stored reference resolves, or is the reserved zero (`VAL-3`).
    ReferenceResolves,
    /// A parameter's keypoints are ordered along its axes (`VAL-4`).
    KeypointsOrdered,
    /// Every keypoint is within the range its parameter declares (`VAL-4`).
    KeypointWithinDeclaredRange,
    /// Every parameter has exactly one neutral keypoint — none and more than one
    /// are both invalid (`VAL-15`).
    ExactlyOneNeutralKeypoint,
    /// A keypoint's `position`, a keyframe's `value` and a control point's
    /// `value` each carry **exactly one coordinate per axis** of the parameter
    /// they belong to (`VAL-30`).
    ///
    /// Settled 2026-11-29, closing the arity question `docs/format.md`
    /// *Validation* had marked `[open]` since the format was written, and
    /// extended to control points in the same round. Refused in **both**
    /// directions: with the rule in force every coordinate has an axis to
    /// range-check against, where before a surplus one was checked against
    /// nothing and an absent one against nothing at all.
    ///
    /// **One rule over three sites**, because a control point's `value` is a
    /// value in the same parameter space as a keyframe's and the reason
    /// reaches it unchanged. It is checked on every control point a keyframe
    /// carries, whatever mode that keyframe declares — the same ungated
    /// treatment [`Rule::BezierControlValueFinite`] has, and for the same
    /// reason: a mode-gated check is what let a bad control point through
    /// once already, and a rigger changing a segment to Bézier must not be
    /// able to turn a valid file into one whose solve indexes past an array.
    OneCoordinatePerAxis,
    /// A **base driver** carries one entry per axis of the parameter it drives
    /// in each of its per-axis lists, and anything else is refused, in both
    /// directions.
    ///
    /// Both base drivers the format defines are covered, because
    /// `docs/format.md` gives both the same shape: a channel mapping's
    /// `channel` and `response_curve` (`VAL-31`), and a physics node's
    /// `output_source` and `output_scale`. The physics half joined at task 7
    /// of `docs/wip/s4-evaluation-pass.md`, which is where something first
    /// read those two lists; until then the document said they were per axis
    /// and nothing counted them.
    ///
    /// **A sibling of [`Rule::OneCoordinatePerAxis`] and deliberately not the
    /// same rule.** That one is about a *coordinate*: a number in the
    /// parameter's own space, which is why one rule reaches a keypoint's
    /// position, a keyframe's value and a control point's value alike. A
    /// channel name is not a coordinate and neither is a curve, so the reason
    /// that rule gives for covering three sites does not reach these two, and
    /// a rejection naming `one-coordinate-per-axis` for a missing channel
    /// would be naming the wrong thing. The same holds of an output source,
    /// which names a simulated quantity.
    ///
    /// Named for *entry* rather than for the mapping, which is what let the
    /// physics half join it without a rename.
    OneEntryPerAxis,
    /// A response curve's points ascend **strictly by input** (`VAL-32`).
    ///
    /// The rule a parameter's keypoints already take along an axis: two points
    /// at one input have no defined value between them, and a curve whose
    /// points descend is not a function of its input at all. Stage 1 finds the
    /// bracketing pair by binary search, which a scan would silently answer
    /// wrongly rather than fail on.
    ResponseCurvePointsOrdered,
    /// A response curve carries **at least two points** (`VAL-32`).
    ///
    /// Fewer is not a function over a domain: one point is a constant wearing
    /// a curve's shape, and none produces nothing at all.
    ResponseCurveAtLeastTwoPoints,
    /// Each of a parameter's axes **declares** a polarity. An absence is not the
    /// value *unknown* (`VAL-17`, `VAL-21`).
    AxisPolarityDeclared,
    /// An enumerated value is one the format defines, or is under `x` — in a
    /// file whose declared version this build knows (`VAL-7`, `VAL-20`).
    EnumeratedValueKnown,
    /// A key the core format does not define, outside `x`, is invalid — in a
    /// file whose declared version this build knows (`VAL-8`, `EXT-2`, `EXT-8`).
    UnmarkedData,
    /// Extension data declares the version it expects (`EXT-3`).
    ExtensionDeclaresVersion,
    /// Extension data declares a human-readable name (`EXT-3`).
    ExtensionDeclaresName,
    /// A parameter carries at most one base driver — a channel mapping, a
    /// physics output, or none (`docs/format.md`).
    AtMostOneBaseDriver,
    /// A binding's value count matches its target's mesh, or the binding is
    /// marked stale. **Both** disagreements are invalid: a mark without a
    /// mismatch is as malformed as a mismatch without a mark (`VAL-5`,
    /// `VAL-9`).
    BindingValueCountAgreesWithStaleMark,
    /// Every number this build interprets is finite, judged at the precision the
    /// runtime evaluates in, in a file of **any** declared version (`VAL-6`,
    /// `VAL-18`, `EXT-9`).
    NumbersFinite,
    /// A track's keyframes are ordered in time (`VAL-26`).
    KeyframesOrdered,
    /// A keyframe's value is within the declared range of the parameter its
    /// track drives (`VAL-26`).
    KeyframeWithinDeclaredRange,
    /// Each of a track's blend durations is within its bounds (`VAL-26`):
    /// at or above zero, and at or below [`BLEND_DURATION_CEILING`].
    ///
    /// **One rule over two fields**, with the violation naming which. The
    /// criterion asks for a fixture per field rather than a rule per field,
    /// because what it has to catch is a build validating whichever field it
    /// validated before the rename and leaving the other unchecked — which two
    /// fixtures catch and one does not, whatever the rule is called.
    BlendDurationWithinBounds,
    /// An animation carries at most one track for any one parameter (`VAL-27`).
    AtMostOneTrackPerParameter,
    /// An animation **declares** what happens at its last keyframe.
    ///
    /// `docs/format.md` states no default for `end_behaviour`, so the
    /// absent-when-default rule does not reach it and a reader meeting it
    /// absent has nothing to fall back on. Raised by the reader, like every
    /// rule about a member that is simply absent.
    EndBehaviourDeclared,
    /// An interpolation mode sits on the keyframe that **opens** its segment,
    /// so a track's last keyframe carries none.
    ///
    /// A mode there names a segment that does not exist
    /// (`docs/format.md`, *How a segment interpolates*).
    InterpolationOpensASegment,
    /// One animation names one scene event **once**.
    ///
    /// The second says nothing the first did not, and this format refuses
    /// meaningless duplication wherever a reader would have to decide what it
    /// meant (`docs/format.md`, *A trigger*).
    TriggerEventsUnique,
    /// A segment declaring Bézier carries the control points the cubic passes
    /// through. Declaring the mode without them leaves no curve to solve.
    BezierSegmentCarriesControlPoints,
    /// A Bézier segment's control times lie inside its own segment.
    ///
    /// The interval is **closed**: a control point coincident with a keyframe
    /// is the only way to express the degenerate curve, and `docs/format.md`
    /// settles neither endpoint. Outside the segment the curve stops being a
    /// function of time, which is what this refuses.
    BezierControlTimeInsideSegment,
    /// Every Bézier control value is finite.
    ///
    /// Named apart from [`Rule::NumbersFinite`] because a control point is not
    /// a number the evaluator reads off the puppet — it is checked where the
    /// rest of the segment is checked, so one defect names one rule.
    BezierControlValueFinite,
    /// A physics node's simulation constants are within their declared ranges
    /// (`VAL-25`, [`declared_range`]).
    PhysicsConstantWithinRange,
    /// A cage's `rows` and `columns` are each **at least 2** — one cell
    /// (`DEG-1`, `docs/format.md`).
    ///
    /// Below either, the cell size the install derivation divides by is zero.
    /// One rule over both axes, with the field naming which one fell short:
    /// they are the same quantity on two axes, the way the five physics
    /// constants are one rule with five fields.
    CageResolutionAtLeastTwo,
    /// A cage's `extent` is **strictly positive** on both axes (`DEG-1`).
    ///
    /// Its *finite* half is [`Rule::NumbersFinite`]'s, which the finiteness
    /// walk reaches without a rule of its own — and the two must stay apart,
    /// because a non-finite extent and a zero one are different defects and a
    /// rejection names one (`docs/concerns/security.md`).
    CageExtentPositive,
    /// A `deformation` binding carries a `grid` **exactly when** its target is
    /// a cage.
    ///
    /// A conditional member present where its condition does not hold is a
    /// defect (`docs/concerns/security.md`), and so is one absent where it
    /// does: without the grid a cage binding's staleness has nothing to be
    /// judged against, and `docs/format.md` makes a mesh's equivalent
    /// meaningless rather than optional — a vertex count has no factorisation
    /// that means anything.
    CageBindingDeclaresItsGrid,
    /// A cage binding's value count agrees with **its own** stored `grid`.
    ///
    /// **Malformed, and deliberately not staleness.** A binding whose grid
    /// disagrees with its *cage* is a rig whose subject moved and is a state
    /// ([`Rule::BindingValueCountAgreesWithStaleMark`]); one whose values
    /// disagree with the grid it itself declares is a file contradicting
    /// itself (`docs/format.md`, *Stale bindings are a state*; `CAGE-6`).
    CageBindingValuesMatchItsOwnGrid,
    /// A chain deformer carries **at least 2 joints** — one link (`DEG-1`,
    /// `docs/format.md`).
    ///
    /// One joint bounds no link, so there is no polyline to parameterise by arc
    /// length and nothing for a point beneath to sit between.
    ChainAtLeastTwoJoints,
    /// Two **adjacent** joints lie far enough apart that the link between them
    /// has a length the arc-length parameterisation can divide by (`DEG-1`).
    ///
    /// **The floor, and why it is not equality.** The link length must be a
    /// *normal positive* number at the precision evaluation uses, which is what
    /// keeps its reciprocal finite. Exact coincidence is the limiting case and
    /// not the rule: a link of `1e-300` is finite, positive and non-coincident,
    /// and its reciprocal overflows — so a rule written as equality is evadable
    /// by a stranger's writer in a different spelling.
    ///
    /// **Not a rig-sanity threshold.** A link too short to have been *meant* is
    /// Studio's warning, not the validator's, the split `docs/format.md`
    /// already makes for the physics frontier.
    ///
    /// **Adjacent only.** A chain doubling back so that two *non-adjacent*
    /// joints coincide is valid: arc length stays monotone along the polyline
    /// and no divisor is zero.
    ChainLinkAboveFloor,
    /// A binding's `target` resolves to something **its kind admits**: a
    /// `transform` binding to a node, a `deformation` binding to a part or a
    /// cage, a `joint` binding to a joint (`docs/format.md`, *Validation*).
    ///
    /// Refused as a dangling reference is, because a binding pointing at the
    /// wrong sort of thing has no reading — a `deformation` binding on a
    /// composite has no points to carry offsets for, and a `joint` binding on
    /// a node has no link to bend.
    ///
    /// **Its own rule rather than [`Rule::ReferenceResolves`]'s.** The two
    /// failures send a rigger to different places: one says *the thing you
    /// named is gone*, the other says *the thing you named is still there and
    /// is not that sort of thing*.
    BindingTargetKindAdmits,
    /// A `joint` binding's stored `length` is a **finite, strictly positive**
    /// scale on the rest length (`DEG-1`, `JNT-4`, `docs/format.md`).
    ///
    /// Its *finite* half is [`Rule::NumbersFinite`]'s, exactly as a cage
    /// extent's is, so that one fixture carries one defect: a negative scale
    /// reverses a link and a zero one collapses it, and neither is a number
    /// this format refuses everywhere it appears.
    JointLengthPositive,
    /// No `joint` binding drives a `length` on a chain's **last joint**
    /// (`JNT-9`, `docs/format.md`, *Validation*).
    ///
    /// That joint has no link leaving it, so the value scales nothing. A
    /// third-party writer will produce one, and accepting it silently makes
    /// the file mean less than it appears to — the rigger's length never takes
    /// effect with nothing saying why. The *angle* on a last joint is ordinary
    /// and is untouched by this rule.
    JointLengthNotOnALastJoint,
    /// Neither an `opacity` nor a `blend_mode` on a kind that **draws nothing
    /// of its own** — a cage, a chain deformer, a physics node, or a kind this
    /// build has never heard of (`OPA-4`, `docs/format.md`, *Validation*).
    ///
    /// **A rule of its own rather than [`Rule::UnmarkedData`]'s**, so that a
    /// rejection names the field and the kind instead of reporting an
    /// unexpected member — and so a defect fixture has a rule to be refused
    /// *for*. Raised by the reader, which is where a member that is simply
    /// present or absent is seen.
    FieldOnAKindThatDrawsNothing,
    /// A node's stored `opacity` is **finite, at or above zero and at or below
    /// one** (`VAL-34`).
    ///
    /// Its *finite* half is [`Rule::NumbersFinite`]'s, as a cage extent's is,
    /// so that one fixture carries one defect.
    ///
    /// **A rule about a stored rest value**, and deliberately distinct from
    /// whatever the runtime does with a value a *binding* composes to: the file
    /// states a value nobody can mean, which is not a pose that got away.
    /// Refused rather than clamped — a build that clamps on load makes the file
    /// and the loaded puppet disagree.
    OpacityWithinRange,
    /// Every value an **`opacity` binding** stores is at or above zero and at
    /// or below one.
    ///
    /// **A rule of its own, beside [`Rule::OpacityWithinRange`]**, because the
    /// two are different sites with different readings: that one is the node's
    /// stored rest value, this one is a factor the composition multiplies, and
    /// a rejection that named the node's rule for a binding's value would send
    /// a rigger to the wrong place. The committed schema already bounds both,
    /// and a file this reader accepted while the schema refused it would make
    /// the schema — the artifact a third-party writer is told to run — a liar.
    ///
    /// **A stored factor, not a composed one.** Composition clamps each factor
    /// as it enters the product, because a *completed* grid position is not
    /// bounded by the stored ones and an overshoot there is an artefact of the
    /// separable extension rather than an authored intent (`OPA-8`,
    /// `docs/evaluation.md` stage 4). What this refuses is a value the file
    /// states, which is the same argument [`Rule::OpacityWithinRange`] makes:
    /// a stored value nobody can mean is not a pose that got away.
    ///
    /// Its *finite* half is [`Rule::NumbersFinite`]'s, as both of its
    /// neighbours' are.
    OpacityBindingValueWithinRange,
    /// Every mask's `source` resolves to a node that is a **part**, and never
    /// to the node carrying it (`VAL-36`).
    ///
    /// **What may be masked is wider than what may mask**: a composite may be
    /// masked and may not mask, because a composite's geometry is its
    /// children's and there is nothing to restrict by. A node masking itself is
    /// circular and has no reading. An absent `source` is the same rule read at
    /// the reader, because a mask that names nothing resolves to nothing.
    MaskSourceIsAPart,
    /// No two of a node's masks name the same `source` (`VAL-37`).
    ///
    /// A union with itself is the first entry, so a duplicate is at best
    /// redundant — and two entries differing only in `invert` state a
    /// contradiction the file has no way to resolve. Judged on `source` and not
    /// on the whole entry: a build deduplicating on the entry accepts the
    /// contradicting pair and then picks a winner by read order.
    MaskSourcesDistinct,
    /// A node carries `mask` or `masks`, never both.
    ///
    /// The reader accepts either — `mask` is how a 3.1 file spells a single
    /// entry — and a file carrying both is a half-finished migration or a
    /// confused writer. Union, prefer-one and refuse are all defensible and are
    /// different files; refusing is the only one that cannot silently pick the
    /// wrong reading of someone's rig (`docs/format.md`, *Validation*). Raised
    /// by the reader, which is the only place that sees the spelling.
    NeverBothMaskAndMasks,
}

impl Rule {
    /// The rule's name, as a person and a test can both read it.
    ///
    /// Added by task 5 because every rejection the reader produces has to name
    /// its rule ([`Rejection::rule_name`], `VAL-12`), and the reader reaches
    /// three rules of its own before the validator runs at all.
    pub fn as_str(self) -> &'static str {
        match self {
            Rule::IdentifiersUnique => "identifiers-unique",
            Rule::IdentifierWithinHighWaterMark => "identifier-within-high-water-mark",
            Rule::IdentifierZeroReserved => "identifier-zero-reserved",
            Rule::TreeAcyclic => "tree-acyclic",
            Rule::ExactlyOneRoot => "exactly-one-root",
            Rule::RootIsAKindThatContains => "root-is-a-kind-that-contains",
            Rule::Containment => "containment",
            Rule::ReferenceResolves => "reference-resolves",
            Rule::KeypointsOrdered => "keypoints-ordered",
            Rule::KeypointWithinDeclaredRange => "keypoint-within-declared-range",
            Rule::ExactlyOneNeutralKeypoint => "exactly-one-neutral-keypoint",
            Rule::OneCoordinatePerAxis => "one-coordinate-per-axis",
            Rule::OneEntryPerAxis => "one-entry-per-axis",
            Rule::ResponseCurvePointsOrdered => "response-curve-points-ordered",
            Rule::ResponseCurveAtLeastTwoPoints => "response-curve-at-least-two-points",
            Rule::AxisPolarityDeclared => "axis-polarity-declared",
            Rule::EnumeratedValueKnown => "enumerated-value-known",
            Rule::UnmarkedData => "unmarked-data",
            Rule::ExtensionDeclaresVersion => "extension-declares-version",
            Rule::ExtensionDeclaresName => "extension-declares-name",
            Rule::AtMostOneBaseDriver => "at-most-one-base-driver",
            Rule::BindingValueCountAgreesWithStaleMark => {
                "binding-value-count-agrees-with-stale-mark"
            }
            Rule::NumbersFinite => "numbers-finite",
            Rule::KeyframesOrdered => "keyframes-ordered",
            Rule::KeyframeWithinDeclaredRange => "keyframe-within-declared-range",
            Rule::BlendDurationWithinBounds => "blend-duration-within-bounds",
            Rule::AtMostOneTrackPerParameter => "at-most-one-track-per-parameter",
            Rule::EndBehaviourDeclared => "end-behaviour-declared",
            Rule::InterpolationOpensASegment => "interpolation-opens-a-segment",
            Rule::TriggerEventsUnique => "trigger-events-unique",
            Rule::BezierSegmentCarriesControlPoints => "bezier-segment-carries-control-points",
            Rule::BezierControlTimeInsideSegment => "bezier-control-time-inside-segment",
            Rule::BezierControlValueFinite => "bezier-control-value-finite",
            Rule::PhysicsConstantWithinRange => "physics-constant-within-range",
            Rule::CageResolutionAtLeastTwo => "cage-resolution-at-least-two",
            Rule::CageExtentPositive => "cage-extent-positive",
            Rule::CageBindingDeclaresItsGrid => "cage-binding-declares-its-grid",
            Rule::CageBindingValuesMatchItsOwnGrid => "cage-binding-values-match-its-own-grid",
            Rule::ChainAtLeastTwoJoints => "chain-at-least-two-joints",
            Rule::ChainLinkAboveFloor => "chain-link-above-floor",
            Rule::BindingTargetKindAdmits => "binding-target-kind-admits",
            Rule::JointLengthPositive => "joint-length-positive",
            Rule::JointLengthNotOnALastJoint => "joint-length-not-on-a-last-joint",
            Rule::FieldOnAKindThatDrawsNothing => "field-on-a-kind-that-draws-nothing",
            Rule::OpacityWithinRange => "opacity-within-range",
            Rule::OpacityBindingValueWithinRange => "opacity-binding-value-within-range",
            Rule::MaskSourceIsAPart => "mask-source-is-a-part",
            Rule::MaskSourcesDistinct => "mask-sources-distinct",
            Rule::NeverBothMaskAndMasks => "never-both-mask-and-masks",
        }
    }
}

/// One broken rule, with enough to act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    /// Which rule. Never absent — a rejection that names no rule cannot be
    /// acted on and cannot be attributed (`VAL-12`).
    pub rule: Rule,
    /// At least one identifier of an entity the rule was broken by, and every
    /// identifier the rule names: `VAL-26` names the animation **and** the
    /// track, `VAL-25` the node.
    pub offenders: Vec<Id>,
    /// The field or constant the rule names, where it names one — `"length"`
    /// for `VAL-25`, the key for [`Rule::UnmarkedData`].
    pub field: Option<String>,
    /// Bounded, and for a person to read. Never the whole file.
    pub detail: String,
}

/// A simulation constant on a physics node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhysicsConstant {
    Length,
    Gravity,
    Frequency,
    AngleDamping,
    LengthDamping,
}

impl PhysicsConstant {
    /// Every constant the format defines for a physics node. `VAL-25` is driven
    /// over this, so a constant added later arrives needing a stated range.
    pub const ALL: &'static [PhysicsConstant] = &[
        PhysicsConstant::Length,
        PhysicsConstant::Gravity,
        PhysicsConstant::Frequency,
        PhysicsConstant::AngleDamping,
        PhysicsConstant::LengthDamping,
    ];

    /// The constant's name, which is the key `docs/format.md`'s physics table
    /// gives it and the field a rejection names (`VAL-25`).
    ///
    /// Added by task 6: the criterion asks the rejection to name the
    /// **constant**, and an identifier list alone cannot say which of the five
    /// a node was out of range on.
    pub fn as_str(self) -> &'static str {
        match self {
            PhysicsConstant::Length => "length",
            PhysicsConstant::Gravity => "gravity",
            PhysicsConstant::Frequency => "frequency",
            PhysicsConstant::AngleDamping => "angle_damping",
            PhysicsConstant::LengthDamping => "length_damping",
        }
    }
}

/// The range a physics constant is validated against, before anything is
/// allocated for it.
///
/// `docs/format.md` declares a lower bound for every constant and an upper
/// bound for none, so [`ValidRange::max`] is `None` throughout. The lower
/// bound is what `VAL-25`'s fixtures carry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValidRange {
    pub min: f64,
    /// `false` for `length` and `frequency`, which must be **above** zero;
    /// `true` for `gravity` and the dampings, which may be zero.
    pub min_inclusive: bool,
    /// `None` for every constant, which is an upper bound nobody has stated
    /// and not an upper bound of infinity.
    ///
    /// **Settled**, rather than pending: the integrator-stability sweep
    /// `docs/format.md` was waiting on found that the frontier is a property
    /// of the runtime's fixed step and not of the file, so a figure here
    /// would make a rig's validity depend on a runtime constant and refuse on
    /// one build what loaded on another. The runtime bounds the simulation
    /// itself instead.
    pub max: Option<f64>,
}

/// One constant's stated range.
#[derive(Clone, Copy, Debug)]
pub struct RangeDeclaration {
    /// The constant this row declares.
    pub constant: PhysicsConstant,
    /// What the validator enforces for it.
    pub range: ValidRange,
}

/// The one place a physics constant's range is declared (`VAL-25`).
///
/// `docs/format.md`, *What the simulation drives*: `length` and `frequency`
/// above zero, `gravity` and both dampings at or above zero, every value finite.
/// **No constant carries an upper bound** and every [`ValidRange::max`] is
/// `None`, which [`ValidRange::max`] says why of. Finiteness
/// is [`Rule::NumbersFinite`]'s and is enforced for every number in the file
/// rather than only for these five.
pub const RANGES: &[RangeDeclaration] = &[
    RangeDeclaration {
        constant: PhysicsConstant::Length,
        range: ValidRange {
            min: 0.0,
            min_inclusive: false,
            max: None,
        },
    },
    RangeDeclaration {
        constant: PhysicsConstant::Gravity,
        range: ValidRange {
            min: 0.0,
            min_inclusive: true,
            max: None,
        },
    },
    RangeDeclaration {
        constant: PhysicsConstant::Frequency,
        range: ValidRange {
            min: 0.0,
            min_inclusive: false,
            max: None,
        },
    },
    RangeDeclaration {
        constant: PhysicsConstant::AngleDamping,
        range: ValidRange {
            min: 0.0,
            min_inclusive: true,
            max: None,
        },
    },
    RangeDeclaration {
        constant: PhysicsConstant::LengthDamping,
        range: ValidRange {
            min: 0.0,
            min_inclusive: true,
            max: None,
        },
    },
];

/// The declared range for one constant.
///
/// `None` means no range has been stated, which fails the check: validating only
/// finiteness is what `VAL-6` already does, and a finite file does not imply a
/// finite simulation (`VAL-25`).
pub fn declared_range(constant: PhysicsConstant) -> Option<ValidRange> {
    RANGES
        .iter()
        .find(|row| row.constant == constant)
        .map(|row| row.range)
}

/// The most violations one verdict carries.
///
/// `VAL-12` asks for bounded output, and a list that grows with the puppet is a
/// denial-of-service route through the error path. The same figure
/// `crate::decode` caps its own list at, for the same reason.
const MAX_VIOLATIONS: usize = 64;

/// The verdict on a puppet already in memory.
///
/// The gate on **save** as much as on load: a save refuses to write a puppet this
/// rejects (`VAL-13`).
pub fn validate(puppet: &Puppet) -> Result<(), Vec<Violation>> {
    let mut checks = Checks::new(puppet);
    // Order matters only for which violations survive the cap: the structural
    // rules a one-defect fixture is built around go in before the sweep over
    // every number in the file, which is the one check that can produce many.
    checks.identifiers();
    checks.tree();
    checks.references();
    checks.masks();
    checks.opacities();
    checks.parameters();
    checks.bindings();
    checks.animations();
    checks.channel_mappings();
    checks.base_drivers();
    checks.cages();
    checks.chains();
    checks.physics();
    checks.numbers();

    if checks.found.is_empty() {
        Ok(())
    } else {
        Err(checks.found)
    }
}

/// The verdict on a file, reached without loading it into a [`Puppet`] first.
///
/// What the standalone `rigel-validate` command wraps, and what `VAL-13` asserts
/// agrees with [`crate::load`] on every fixture in the catalogue. It therefore
/// reaches container, version and limit refusals as well as rule violations,
/// which is why it returns a [`Rejection`] rather than a list of [`Violation`]s.
///
/// It shares `read_file` and `verdict` with [`crate::load`], so
/// the standalone verdict and the loader's are **one** verdict rather than two
/// implementations that drift — which is the whole of `VAL-13`.
pub fn validate_file(path: &Path) -> Result<(), Rejection> {
    verdict(&crate::load::read_file(path)?)
}

/// The verdict on a file already read, as a [`Rejection`].
///
/// The one place the reader's own violations and the validator's are combined,
/// shared by [`crate::load`] and [`validate_file`]. The reader's come first
/// because they are about the source text: a file carrying a key the format does
/// not define is refused for that, not for whatever the half-read puppet looks
/// like afterwards.
pub(crate) fn verdict(opened: &crate::load::Opened) -> Result<(), Rejection> {
    if !opened.violations.is_empty() {
        return Err(Rejection::Invalid(opened.violations.clone()));
    }
    validate(&opened.puppet).map_err(Rejection::Invalid)
}

/// Whether a number this build interprets is finite **at the precision the
/// runtime evaluates in**.
///
/// `VAL-18`: judged at the precision evaluation uses rather than the precision
/// the file was parsed at, so that two tools reading one file cannot disagree
/// about whether it is valid. A value finite as a double and infinite as a
/// single is the case the rule exists for.
/// Whether an opacity is one the file may state: finite, and within `[0, 1]`.
///
/// **A non-finite value answers `true`**, deliberately: that is
/// [`Rule::NumbersFinite`]'s defect and the range rules are written to measure
/// only a finite value, so one defect names one rule. The same shape a cage
/// extent's positivity check has.
fn in_range(opacity: f64) -> bool {
    !finite(opacity) || (0.0..=1.0).contains(&opacity)
}

fn finite(value: f64) -> bool {
    value.is_finite() && (value as f32).is_finite()
}

/// The longest blend a track may declare, in seconds, at either end.
///
/// **Arbitrary, and chosen by the owner on 2026-12-03 as arbitrary.** No
/// measurement stands behind it and none would: what it bounds is not work or
/// memory but a **behaviour**. One second was the figure first picked and
/// `1.25` is what it became, because `rigged:blending` needs a blend-in longer
/// than twice its loop for `BLEND-5` to span the two wraps that row asserts
/// its premise on — so a ceiling at `1.0` would have been a figure nobody
/// chose for a reason, paid for by re-deriving a fixture built blind. An
/// arbitrary number that collides with real cost should move; that is what
/// makes it arbitrary.
///
/// Without a ceiling the largest **storable** duration is about `3.4e38`
/// seconds, because [`Rule::NumbersFinite`] checks finiteness at the
/// **single** precision evaluation uses and stops there. That is some `10^31`
/// years of release tail, and it pins a released animation at near-full weight
/// for longer than any stream lasts.
///
/// **`1e300` is the figure this rule was first argued for, and it was never
/// storable**: finite as a double, infinite as a single, so `numbers-finite`
/// has always refused it. The argument survives the correction — `3.4e38`
/// seconds is no more authored than `1e300` — but the worked example was
/// wrong, and a false example in a specification is worse than none. Nothing divides badly and nothing allocates — which
/// is why this is a value-range rule beside *at or above zero* and not a row
/// in `limits.rs`, whose figures bound work before it runs.
///
/// **Low on purpose.** Raising a bound is backward compatible, since every
/// file that was valid stays valid; lowering one is a break. So the cheap
/// mistake is a figure that is too small and the expensive one is a figure
/// that is too large, and this is the direction that keeps the mistake cheap
/// while no puppet exists outside this repository's fixtures.
///
/// **What it does not settle** is whether refusing the file is the right
/// answer at all. A duration of three seconds is unusual rather than
/// dangerous, and `docs/format.md` already splits that question elsewhere —
/// the link floor is the validator's because it protects a divisor, while *a
/// link too short to have been meant* is Studio's warning. The same split
/// probably belongs here, and it needs a Studio that does not exist, so the
/// question is on the open-questions agenda and this rule stands meanwhile.
pub const BLEND_DURATION_CEILING: f64 = 1.25;

/// The rules of `docs/format.md`'s *Validation* list, over one puppet.
///
/// Holds the puppet and the violations found so far, and nothing else: every
/// check reads the puppet and appends, so a rule added later is a method and a
/// call rather than a change of shape.
struct Checks<'a> {
    puppet: &'a Puppet,
    nodes: BTreeMap<Id, &'a Node>,
    parameters: BTreeMap<Id, &'a Parameter>,
    textures: BTreeSet<Id>,
    /// Every joint of every chain, by the identifier a `joint` binding names it
    /// by — and **never by its position in `joints`**, which is the whole of
    /// [I3](../../../docs/invariants.md) here.
    joints: BTreeMap<Id, JointSite>,
    /// Every entry of the stored `nodes` array — the ones this build reads and
    /// the ones it cannot — against the inhabitant of the `kind` field each
    /// declares, and the parent each names.
    ///
    /// **A node of an unfamiliar kind is still in the tree**, even though it is
    /// no reported entity and is not in [`Checks::nodes`]. Two rules need it
    /// there: the parent of a node beneath it resolves to something the puppet
    /// carries, and containment has a stated answer on both sides of the pair
    /// (`UNK-5`). Reading it for anything else would be interpreting a kind
    /// this build has no code for.
    tree: BTreeMap<Id, Placed>,
    found: Vec<Violation>,
}

/// One entry of the stored `nodes` array, as the tree rules see it.
#[derive(Clone, Copy)]
struct Placed {
    kind: StoredKind,
    parent: Id,
}

/// Where one joint sits: which chain holds it, and whether it is that chain's
/// last.
///
/// The second is what [`Rule::JointLengthNotOnALastJoint`] is decided on. It is
/// *last in the authored order*, which is the polyline — not highest
/// identifier, which the order deliberately disagrees with.
#[derive(Clone, Copy)]
struct JointSite {
    chain: Id,
    last: bool,
}

impl<'a> Checks<'a> {
    fn new(puppet: &'a Puppet) -> Self {
        let mut joints = BTreeMap::new();
        for node in &puppet.nodes {
            let NodeBody::ChainDeformer(chain) = &node.body else {
                continue;
            };
            let count = chain.joints.len();
            for (at, joint) in chain.joints.iter().enumerate() {
                // A duplicate identifier is `identifiers` to report; the first
                // of the pair is kept so that one defect names one rule.
                joints.entry(joint.id).or_insert(JointSite {
                    chain: node.id,
                    last: at + 1 == count,
                });
            }
        }
        let mut tree: BTreeMap<Id, Placed> = puppet
            .nodes
            .iter()
            .map(|node| {
                (
                    node.id,
                    Placed {
                        kind: StoredKind::Known(node.body.kind()),
                        parent: node.parent,
                    },
                )
            })
            .collect();
        for node in &puppet.preserved.opaque_nodes {
            tree.entry(node.id).or_insert(Placed {
                kind: StoredKind::Unfamiliar,
                parent: node.parent,
            });
        }

        Checks {
            puppet,
            nodes: puppet.nodes.iter().map(|node| (node.id, node)).collect(),
            parameters: puppet
                .parameters
                .iter()
                .map(|parameter| (parameter.id, parameter))
                .collect(),
            textures: puppet.textures.iter().map(|texture| texture.id).collect(),
            joints,
            tree,
            found: Vec::new(),
        }
    }

    /// Records one broken rule.
    ///
    /// Never records a violation naming nothing: `VAL-12` asks every rejection
    /// to name at least one offending identifier, and a rule broken by the
    /// puppet as a whole names the puppet.
    fn violate(&mut self, rule: Rule, offenders: Vec<Id>, field: Option<&str>, detail: String) {
        if self.found.len() >= MAX_VIOLATIONS {
            return;
        }
        let offenders = if offenders.is_empty() {
            vec![self.puppet.id]
        } else {
            offenders
        };
        self.found.push(Violation {
            rule,
            offenders,
            field: field.map(str::to_owned),
            detail,
        });
    }

    // ------------------------------------------------------- identity

    /// Identifiers unique, none above the high-water mark, none the reserved
    /// zero (`ID-5`, `docs/format.md` — *Identifiers are integers, not UUIDs*).
    ///
    /// Driven over [`Puppet::stored_identifiers`], which enumerates every piece
    /// *What a puppet is* lists **and every entry this build could not read**,
    /// so a kind added to that list is covered here without an edit and an
    /// unfamiliar kind is covered without being reported.
    ///
    /// **Not [`Puppet::identifiers`]**, which is what the API *reports* and
    /// which `EXT-7` requires an opaque entry to stay out of. Uniqueness and the
    /// high-water mark are file-integrity rules: they report nothing, interpret
    /// nothing and read no field but `id`, so an entry whose kind we cannot read
    /// is as bound by them as one we can. Without this an identifier on an
    /// opaque node or binding is checked by nothing, and the next identifier
    /// this build issues silently collides with it.
    fn identifiers(&mut self) {
        let mut seen = BTreeSet::new();
        let mut repeated = BTreeSet::new();
        let mut zero = false;
        let mut above = BTreeSet::new();
        for id in self.puppet.stored_identifiers() {
            if !seen.insert(id) {
                repeated.insert(id);
            }
            if id == Id::NONE {
                zero = true;
            }
            if id.0 > self.puppet.high_water_mark {
                above.insert(id);
            }
        }

        if !repeated.is_empty() {
            let offenders: Vec<Id> = repeated.iter().copied().collect();
            self.violate(
                Rule::IdentifiersUnique,
                offenders,
                None,
                String::from("one identifier names more than one entity"),
            );
        }
        if zero {
            self.violate(
                Rule::IdentifierZeroReserved,
                vec![Id::NONE],
                None,
                String::from(
                    "an entity carries the reserved identifier zero, which means no reference",
                ),
            );
        }
        if !above.is_empty() {
            let mark = self.puppet.high_water_mark;
            let offenders: Vec<Id> = above.iter().copied().collect();
            self.violate(
                Rule::IdentifierWithinHighWaterMark,
                offenders,
                None,
                format!("above the high-water mark the puppet records, {mark}"),
            );
        }
    }

    // ----------------------------------------------------------- tree

    /// One root, that root a kind that contains, the tree acyclic, and every
    /// parent–child pair one the containment table permits.
    fn tree(&mut self) {
        self.one_root();
        self.root_contains();
        self.acyclic();
        self.containment();
    }

    fn one_root(&mut self) {
        let parentless: Vec<Id> = self
            .puppet
            .nodes
            .iter()
            .filter(|node| node.parent == Id::NONE)
            .map(|node| node.id)
            .collect();
        let named = self.puppet.root;

        if parentless.len() != 1 {
            let count = parentless.len();
            self.violate(
                Rule::ExactlyOneRoot,
                parentless,
                None,
                format!("{count} nodes have no parent, and exactly one may"),
            );
            return;
        }
        if parentless[0] != named {
            let root = parentless[0];
            let mut offenders = vec![root];
            if named != Id::NONE {
                offenders.push(named);
            }
            self.violate(
                Rule::ExactlyOneRoot,
                offenders,
                Some("root"),
                format!(
                    "the puppet names {} as its root and {} is the node with no parent",
                    named.0, root.0
                ),
            );
        }
    }

    fn root_contains(&mut self) {
        let Some(root) = self.nodes.get(&self.puppet.root).copied() else {
            // Either there is no root at all or it names nothing, which
            // `one_root` has already reported.
            return;
        };
        let kind = root.body.kind();
        if may_be_root(kind) != Some(true) {
            self.violate(
                Rule::RootIsAKindThatContains,
                vec![root.id],
                Some("root"),
                format!("{kind:?} is not a kind the containment declaration lets be the root"),
            );
        }
    }

    /// The tree is acyclic.
    ///
    /// Binds the **tree** and nothing else: a physics node driving a parameter
    /// that a binding on its own ancestor reads is a dataflow cycle broken in
    /// time by the previous-frame read, and is valid (`PHYS-9`).
    ///
    /// Every node has at most one parent, so the walk is up a chain rather than
    /// a search: each node is coloured once, which keeps a hostile file from
    /// costing more than one pass.
    fn acyclic(&mut self) {
        let order: BTreeMap<Id, usize> = self
            .puppet
            .nodes
            .iter()
            .enumerate()
            .map(|(at, node)| (node.id, at))
            .collect();
        // 0: not walked, 1: on the path being walked now, 2: settled.
        let mut colour = vec![0u8; self.puppet.nodes.len()];
        let mut cycle: Option<Vec<Id>> = None;

        for start in 0..self.puppet.nodes.len() {
            if colour[start] != 0 {
                continue;
            }
            let mut path: Vec<usize> = Vec::new();
            let mut at = start;
            loop {
                if colour[at] == 1 {
                    let from = path.iter().position(|step| *step == at).unwrap_or(0);
                    cycle.get_or_insert_with(|| {
                        path[from..]
                            .iter()
                            .map(|step| self.puppet.nodes[*step].id)
                            .collect()
                    });
                    break;
                }
                if colour[at] == 2 {
                    break;
                }
                colour[at] = 1;
                path.push(at);
                let parent = self.puppet.nodes[at].parent;
                match order.get(&parent) {
                    Some(next) => at = *next,
                    // No parent, or one that does not resolve — `references`
                    // reports the second.
                    None => break,
                }
            }
            for step in path {
                colour[step] = 2;
            }
        }

        if let Some(offenders) = cycle {
            self.violate(
                Rule::TreeAcyclic,
                offenders,
                Some("parent"),
                String::from("these nodes contain one another"),
            );
        }
    }

    /// Every node's kind is one its parent's kind may contain, **read from the
    /// table** rather than from rules naming kinds (`VAL-16`, `VAL-22`,
    /// `VAL-23`).
    ///
    /// A pair the declaration has no answer for fails the check rather than
    /// inheriting one: a kind added later must arrive with a stated answer
    /// (`VAL-24`).
    /// Driven over [`Checks::tree`] rather than over [`Puppet::nodes`], so that
    /// a node of a kind this build has never heard of is checked on **both**
    /// sides: what holds it, and what it holds. The declaration states that
    /// answer rather than leaving it to a default (`UNK-5`), which is what lets
    /// the subtree beneath an unrecognised deformer load and draw at rest
    /// instead of being refused.
    fn containment(&mut self) {
        let pairs: Vec<(Id, Id, StoredKind, StoredKind)> = self
            .tree
            .iter()
            .filter_map(|(id, placed)| {
                let parent = self.tree.get(&placed.parent)?;
                Some((*id, placed.parent, parent.kind, placed.kind))
            })
            .collect();
        for (id, parent_id, above, below) in pairs {
            if may_contain_stored(above, below) == Some(true) {
                continue;
            }
            self.violate(
                Rule::Containment,
                vec![id, parent_id],
                Some("parent"),
                match may_contain_stored(above, below) {
                    Some(false) => format!("{above:?} may not contain {below:?}"),
                    _ => {
                        format!("the containment declaration has no answer for {above:?}/{below:?}")
                    }
                },
            );
        }
    }

    // --------------------------------------------------------- masks

    /// Every mask's `source` names a **part** that is not the node carrying it,
    /// and no two of a node's masks name the same one (`VAL-36`, `VAL-37`).
    ///
    /// **What may be masked is wider than what may mask.** The target is the
    /// node carrying the array — a part or a composite — and the source is
    /// always a part: a composite's geometry is its children's, so there is
    /// nothing to restrict by, and a deformer draws nothing at all.
    ///
    /// A source naming **nothing** is skipped, because that is
    /// [`Rule::ReferenceResolves`]'s and a rejection names one rule per defect.
    /// A source naming a node of a kind this build has never heard of is
    /// skipped too, for the reason [`Checks::binding_targets`] gives: every
    /// answer about that kind would be a guess about a later version.
    fn masks(&mut self) {
        let puppet = self.puppet;
        for node in &puppet.nodes {
            let mut seen: BTreeSet<Id> = BTreeSet::new();
            for mask in node.body.masks() {
                if !seen.insert(mask.source) {
                    let names = mask.source.0;
                    self.violate(
                        Rule::MaskSourcesDistinct,
                        vec![node.id, mask.source],
                        Some("masks"),
                        format!(
                            "two of this node's masks name {names}, and a union with \
                             itself is the first entry"
                        ),
                    );
                }
                if mask.source == node.id {
                    self.violate(
                        Rule::MaskSourceIsAPart,
                        vec![node.id],
                        Some("masks"),
                        String::from("a node masking itself is circular and has no reading"),
                    );
                    continue;
                }
                if self.targets_an_unfamiliar_kind(mask.source) {
                    continue;
                }
                let Some(source) = self.nodes.get(&mask.source) else {
                    // Naming nothing at all is `references`'s.
                    continue;
                };
                if matches!(source.body, NodeBody::Part(_)) {
                    continue;
                }
                let names = mask.source.0;
                let found_kind = source.body.kind();
                self.violate(
                    Rule::MaskSourceIsAPart,
                    vec![node.id, mask.source],
                    Some("masks"),
                    format!(
                        "names {names}, which is a {}; only a part's evaluated \
                         geometry can restrict",
                        found_kind.as_str()
                    ),
                );
            }
        }
    }

    /// Every stored `opacity` is at or above zero and at or below one
    /// (`VAL-34`) — the node's own, and every value an `opacity` binding
    /// stores.
    ///
    /// **Two rules over the two sites**, because a rejection sends a rigger to
    /// the node or to the binding and never to both; see
    /// [`Rule::OpacityBindingValueWithinRange`].
    ///
    /// **Finiteness is not here**, as it is not in [`Checks::cages`]: a
    /// non-finite opacity is [`Rule::NumbersFinite`]'s, reached by the walk
    /// over every stored number. The comparisons below are written to measure
    /// only a finite value, so one defect names one rule.
    fn opacities(&mut self) {
        let puppet = self.puppet;
        for node in &puppet.nodes {
            let Some(opacity) = node.body.opacity() else {
                continue;
            };
            if in_range(opacity) {
                continue;
            }
            self.violate(
                Rule::OpacityWithinRange,
                vec![node.id],
                Some("opacity"),
                format!(
                    "{opacity} is not at or above zero and at or below one, and a \
                     stored rest value nobody can mean is refused rather than clamped"
                ),
            );
        }

        for binding in &puppet.bindings {
            let BindingValues::Opacity(values) = &binding.values else {
                continue;
            };
            for held in values {
                if in_range(*held) {
                    continue;
                }
                self.violate(
                    Rule::OpacityBindingValueWithinRange,
                    vec![binding.id, binding.target],
                    Some("values"),
                    format!(
                        "{held} is not at or above zero and at or below one; the \
                         composition clamps a factor the separable extension \
                         completed, never one the file states"
                    ),
                );
                break;
            }
        }
    }

    /// Whether this identifier names a stored entry whose `kind` this build has
    /// never heard of.
    ///
    /// The one question the rules ask about an opaque entry beyond *is it
    /// there*: what is bound to it is inert rather than wrong (`UNK-1`).
    fn targets_an_unfamiliar_kind(&self, target: Id) -> bool {
        self.tree
            .get(&target)
            .is_some_and(|placed| placed.kind == StoredKind::Unfamiliar)
    }

    // ---------------------------------------------------- references

    /// Every stored reference resolves, or is the reserved zero (`VAL-3`).
    ///
    /// The reserved zero means *no reference* wherever a reference is optional —
    /// a part with no mask, a physics node driving nothing (`PHYS-4`).
    fn references(&mut self) {
        for node in &self.puppet.nodes {
            // Resolved against the whole stored tree, not only the nodes this
            // build reads: a node beneath a kind it has never heard of names a
            // parent the puppet does carry, and refusing it would make that
            // subtree unloadable (`UNK-5`).
            if node.parent != Id::NONE && !self.tree.contains_key(&node.parent) {
                let names = node.parent.0;
                self.violate(
                    Rule::ReferenceResolves,
                    vec![node.id],
                    Some("parent"),
                    format!("names node {names}, which the puppet does not carry"),
                );
            }
            match &node.body {
                NodeBody::Part(part) => {
                    if part.texture != Id::NONE && !self.textures.contains(&part.texture) {
                        let names = part.texture.0;
                        self.violate(
                            Rule::ReferenceResolves,
                            vec![node.id],
                            Some("texture"),
                            format!("names texture {names}, which the puppet does not carry"),
                        );
                    }
                }
                NodeBody::Physics(physics) => {
                    if physics.output != Id::NONE && !self.parameters.contains_key(&physics.output)
                    {
                        let names = physics.output.0;
                        self.violate(
                            Rule::ReferenceResolves,
                            vec![node.id],
                            Some("output"),
                            format!("names parameter {names}, which the puppet does not carry"),
                        );
                    }
                }
                // A cage and a chain deformer reference nothing of their own;
                // a joint names nothing either. A composite's references are
                // its masks, which every kind that carries them is checked for
                // below.
                NodeBody::Cage(_) | NodeBody::ChainDeformer(_) | NodeBody::Composite(_) => {}
            }

            // Against the whole stored tree, for the reason the parent above
            // it is: a mask naming a node of a kind this build has never heard
            // of names something the puppet carries and round-trips (`UNK-1`),
            // and refusing it would make the file unopenable over material the
            // format says to preserve.
            //
            // Read through [`NodeBody::masks`] rather than per kind, so that a
            // part and a composite are checked by one walk — and a kind given
            // masks later is checked without a branch being added here.
            for mask in node.body.masks() {
                if mask.source != Id::NONE && !self.tree.contains_key(&mask.source) {
                    let names = mask.source.0;
                    self.violate(
                        Rule::ReferenceResolves,
                        vec![node.id],
                        Some("masks"),
                        format!("names node {names}, which the puppet does not carry"),
                    );
                }
            }
        }

        for binding in &self.puppet.bindings {
            if !self.parameters.contains_key(&binding.parameter) {
                let names = binding.parameter.0;
                self.violate(
                    Rule::ReferenceResolves,
                    vec![binding.id],
                    Some("parameter"),
                    format!("names parameter {names}, which the puppet does not carry"),
                );
            }
            // **Resolving and resolving to the right sort of thing are two
            // rules**, so this one asks only whether the puppet carries the
            // entity at all. A `joint` binding names a joint, which is not a
            // node; whether the kind and the entity agree is
            // [`Rule::BindingTargetKindAdmits`]'s, and splitting them is what
            // lets one fixture carry one defect.
            //
            // **The nodes are the whole stored tree**, opaque entries
            // included. A later version adding a node kind writes ordinary
            // bindings against it, and `UNK-1` says such a file opens with the
            // unrecognised subtree inert — not that the whole puppet is
            // unopenable. The reference resolves to something the file
            // carries, which is what [I3](../../../docs/invariants.md) is
            // about; it merely resolves to nothing this build reports.
            if !self.tree.contains_key(&binding.target)
                && !self.joints.contains_key(&binding.target)
            {
                let names = binding.target.0;
                self.violate(
                    Rule::ReferenceResolves,
                    vec![binding.id],
                    Some("target"),
                    format!("names {names}, which the puppet does not carry"),
                );
            }
        }

        for animation in &self.puppet.animations {
            for track in &animation.tracks {
                if !self.parameters.contains_key(&track.parameter) {
                    let names = track.parameter.0;
                    self.violate(
                        Rule::ReferenceResolves,
                        vec![animation.id, track.id],
                        Some("parameter"),
                        format!("names parameter {names}, which the puppet does not carry"),
                    );
                }
            }
        }

        for mapping in &self.puppet.channel_mappings {
            if !self.parameters.contains_key(&mapping.parameter) {
                let names = mapping.parameter.0;
                self.violate(
                    Rule::ReferenceResolves,
                    vec![mapping.id],
                    Some("parameter"),
                    format!("names parameter {names}, which the puppet does not carry"),
                );
            }
        }
    }

    // --------------------------------------------------- parameters

    /// Keypoints ordered, one coordinate per axis, within the range their
    /// parameter declares, and exactly one of them neutral (`VAL-4`, `VAL-15`,
    /// `VAL-30`).
    fn parameters(&mut self) {
        for parameter in &self.puppet.parameters {
            let axes = parameter.axes.len();
            let mut previous: Option<&[f64]> = None;
            for keypoint in &parameter.keypoints {
                if keypoint.position.len() != axes {
                    let found = keypoint.position.len();
                    self.violate(
                        Rule::OneCoordinatePerAxis,
                        vec![parameter.id, keypoint.id],
                        Some("position"),
                        arity_detail(found, axes),
                    );
                }

                if let Some(before) = previous
                    && !ascends(before, &keypoint.position)
                {
                    self.violate(
                        Rule::KeypointsOrdered,
                        vec![parameter.id, keypoint.id],
                        Some("position"),
                        String::from("a keypoint does not come after the one before it"),
                    );
                }
                previous = Some(&keypoint.position);

                for (axis, coordinate) in parameter.axes.iter().zip(&keypoint.position) {
                    let (low, high) = span(axis.range);
                    if *coordinate < low || *coordinate > high {
                        self.violate(
                            Rule::KeypointWithinDeclaredRange,
                            vec![parameter.id, keypoint.id],
                            Some("position"),
                            format!("{coordinate} is outside the declared range {low}..{high}"),
                        );
                    }
                }
            }

            let neutral: Vec<Id> = parameter
                .keypoints
                .iter()
                .filter(|keypoint| keypoint.neutral)
                .map(|keypoint| keypoint.id)
                .collect();
            if neutral.len() != 1 {
                let count = neutral.len();
                let mut offenders = vec![parameter.id];
                offenders.extend(neutral);
                self.violate(
                    Rule::ExactlyOneNeutralKeypoint,
                    offenders,
                    Some("neutral"),
                    format!("{count} keypoints are neutral, and exactly one must be"),
                );
            }
        }
    }

    // ----------------------------------------------------- bindings

    /// A binding's value counts agree with the mark it carries, in **both**
    /// directions (`VAL-5`, `VAL-9`, `ART-5`).
    ///
    /// Stale is a state, not a failure: a binding whose values no longer match
    /// the mesh they apply to, **and which carries the mark**, is valid, loads,
    /// renders as absent and saves unchanged. The same mismatch without the mark
    /// is malformed, and so is the mark with a matching count — without the
    /// second half a file can claim a staleness that is not there, and retained
    /// work and a corrupt file look identical.
    fn bindings(&mut self) {
        self.binding_targets();
        self.joint_bindings();
        for binding in &self.puppet.bindings {
            let Some(parameter) = self.parameters.get(&binding.parameter).copied() else {
                // A reference that does not resolve is `references`'s to report,
                // and there is nothing to compare the counts against.
                continue;
            };
            let node = self.nodes.get(&binding.target).copied();
            if node.is_none() && !self.joints.contains_key(&binding.target) {
                // Likewise: a target naming nothing has no count to be wrong
                // against — and neither has one of a kind this build cannot
                // read, whose points, grid and drivable members are all
                // unknown. See [`Checks::binding_targets`] for why that is
                // inertness rather than leniency.
                continue;
            }

            let cage = node.and_then(cage_of);
            // Where the rules below want the node, a joint binding has none and
            // the puppet stands in as the offender it names beside the binding.
            let target = node.map(|node| node.id).unwrap_or(binding.target);
            let on_a_cage = cage.is_some() && binding.kind == BindingKind::Deformation;
            match (on_a_cage, binding.grid) {
                (true, None) => self.violate(
                    Rule::CageBindingDeclaresItsGrid,
                    vec![binding.id, target],
                    Some("grid"),
                    String::from(
                        "deforms a cage and declares no grid, so nothing says which \
                         resolution its offsets were authored against",
                    ),
                ),
                (false, Some(_)) => self.violate(
                    Rule::CageBindingDeclaresItsGrid,
                    vec![binding.id, target],
                    Some("grid"),
                    String::from(
                        "carries a grid and does not deform a cage, and a vertex \
                         count has no factorisation that means anything",
                    ),
                ),
                _ => {}
            }

            let keypoints = parameter.keypoints.len();
            let mut agrees = binding.values.len() == keypoints;
            let mut detail = format!(
                "{} values against {keypoints} keypoints",
                binding.values.len()
            );
            if let BindingValues::Deformation(values) = &binding.values {
                // **What staleness is derived from is per binding kind**
                // (`VAL-5`). On a cage it is the stored grid against the
                // cage's resolution, because a re-grid preserving the point
                // count leaves a count-only rule silent while every offset
                // re-attaches to a different point. Everywhere else it is the
                // count against the points the target owns.
                if let (Some(cage), Some([rows, columns])) = (cage, binding.grid) {
                    let stored = rows.saturating_mul(columns) as usize;
                    if !values.iter().all(|offsets| offsets.len() == stored) {
                        // Malformed, not stale: a file contradicting itself is
                        // not a rig whose subject moved.
                        self.violate(
                            Rule::CageBindingValuesMatchItsOwnGrid,
                            vec![binding.id, target],
                            Some("values"),
                            format!(
                                "offsets against the {rows} by {columns} grid this \
                                 binding itself declares, which is {stored} points"
                            ),
                        );
                    }
                    if [rows, columns] != [cage.rows, cage.columns] {
                        detail = format!(
                            "a grid of {rows} by {columns} against a cage of {} by {}",
                            cage.rows, cage.columns
                        );
                        agrees = false;
                    }
                } else if let Some(points) = node.and_then(points_of) {
                    let matched = values.iter().all(|offsets| offsets.len() == points);
                    if !matched {
                        detail = format!("per-point offsets against a target of {points} points");
                    }
                    agrees = agrees && matched;
                }
            }

            match (agrees, binding.stale) {
                (false, false) => self.violate(
                    Rule::BindingValueCountAgreesWithStaleMark,
                    vec![binding.id, target],
                    Some("values"),
                    format!("{detail}, and the binding is not marked stale"),
                ),
                (true, true) => self.violate(
                    Rule::BindingValueCountAgreesWithStaleMark,
                    vec![binding.id, target],
                    Some("stale"),
                    String::from("marked stale, and its values match what they apply to"),
                ),
                _ => {}
            }
        }
    }

    /// A binding's `target` resolves to something **its kind admits**
    /// (`docs/format.md`, *Validation*).
    ///
    /// The kinds and what each admits are the table in *A binding*: a
    /// `transform` binding drives a node, a `deformation` binding a node that
    /// owns points — a part or a cage — and a `joint` binding one joint of a
    /// chain deformer.
    ///
    /// **A target naming nothing is skipped**, because that is
    /// [`Rule::ReferenceResolves`]'s and a rejection names one rule per defect.
    ///
    /// **A target of an unfamiliar kind is skipped too, and the binding is
    /// inert** (`UNK-1`). This build has no code for that kind, so it does not
    /// know what the kind drives, whether it owns points, or how many: every
    /// answer here would be a guess about a kind a later version defined, and
    /// the one thing the format does say is that unrecognised material is
    /// preserved rather than a reason to stop. The binding therefore
    /// contributes nothing and is checked for nothing beyond its own identity
    /// and finiteness — which is exactly what an unfamiliar *binding* kind
    /// already gets, so the two halves of section L stay one mechanism.
    fn binding_targets(&mut self) {
        for binding in &self.puppet.bindings {
            if self.targets_an_unfamiliar_kind(binding.target) {
                continue;
            }
            let node = self.nodes.get(&binding.target).copied();
            let joint = self.joints.get(&binding.target).copied();
            let (admits, wanted) = match binding.kind {
                BindingKind::Transform => (node.is_some(), "a node"),
                // `points_of` is the one place that says which kinds own
                // points, so the rule and the count check cannot disagree
                // about what a `deformation` binding may drive.
                BindingKind::Deformation => {
                    (node.and_then(points_of).is_some(), "a part or a cage")
                }
                // **A node that draws**, read from the containment table's
                // `draws` column rather than from a list of kinds here, for the
                // reason `points_of` is the one place that says which kinds own
                // points: the rule and the stored form cannot disagree about
                // which kinds carry an opacity at all.
                BindingKind::Opacity => (
                    node.is_some_and(|node| crate::draws(node.body.kind()) == Some(true)),
                    "a part or a composite",
                ),
                BindingKind::Joint => (joint.is_some(), "a joint of a chain deformer"),
            };
            if admits || (node.is_none() && joint.is_none()) {
                continue;
            }
            let found = match (node, joint) {
                (Some(node), _) => format!("{:?}", node.body.kind()),
                (None, Some(_)) => String::from("a joint"),
                (None, None) => unreachable!("a target naming nothing is skipped above"),
            };
            let names = binding.target.0;
            self.violate(
                Rule::BindingTargetKindAdmits,
                vec![binding.id, binding.target],
                Some("target"),
                format!(
                    "a {} binding naming {names}, which is {found}; this kind drives {wanted}",
                    binding.kind.as_str()
                ),
            );
        }
    }

    /// What a `joint` binding may store: a finite, strictly positive length
    /// scale, and no length at all on a chain's last joint (`DEG-1`, `JNT-4`,
    /// `JNT-9`).
    ///
    /// **Finiteness is not here**, as it is not in [`Checks::cages`]: a
    /// non-finite scale is [`Rule::NumbersFinite`]'s, reached by the walk over
    /// every stored number. `NaN > 0.0` is false, so the positive check below
    /// is written to measure only a finite scale and one defect names one rule.
    ///
    /// **The angle is unchecked here on purpose.** Every finite angle is legal
    /// — a chain is posed by walking it, so no angle is out of range — and a
    /// non-finite one is the finiteness walk's.
    fn joint_bindings(&mut self) {
        for binding in &self.puppet.bindings {
            let BindingValues::Joint(values) = &binding.values else {
                continue;
            };
            let site = self.joints.get(&binding.target).copied();
            let mut drives_a_length = false;
            for drive in values {
                let Some(length) = drive.length else {
                    continue;
                };
                drives_a_length = true;
                // A non-finite scale is the finiteness walk's, so it is not
                // refused twice — [`finite`] and not `f64::is_finite`, so one
                // that overflows `f32` falls to that walk alone.
                if !finite(length) {
                    continue;
                }
                let scaled = length as f32;
                if scaled.is_normal() && scaled > 0.0 {
                    continue;
                }
                self.violate(
                    Rule::JointLengthPositive,
                    vec![binding.id, binding.target],
                    Some("length"),
                    format!(
                        "a length scale of {length:e}, which is {scaled:e} at the \
                         precision evaluation uses; a scale on a rest length is a \
                         normal positive number there, because a negative one \
                         reverses the link and anything at or below {:e} collapses \
                         it to a length the arc-length parameterisation divides by",
                        f32::MIN_POSITIVE
                    ),
                );
            }
            if let Some(site) = site
                && site.last
                && drives_a_length
            {
                let names = binding.target.0;
                self.violate(
                    Rule::JointLengthNotOnALastJoint,
                    vec![binding.id, binding.target, site.chain],
                    Some("length"),
                    format!(
                        "drives a length on joint {names}, which is the last of its \
                         chain and has no link leaving it for the scale to apply to"
                    ),
                );
            }
        }
    }

    // --------------------------------------------------- animations

    /// A track's keyframes carry the rules a parameter's keypoints do, and an
    /// animation carries at most one track per parameter (`VAL-26`, `VAL-27`).
    ///
    /// Every violation here names **the animation and the track**, because a
    /// track is only reachable through the animation that holds it.
    fn animations(&mut self) {
        for animation in &self.puppet.animations {
            self.triggers(animation);
            let mut driven: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
            for track in &animation.tracks {
                driven.entry(track.parameter).or_default().push(track.id);
                self.segments(animation.id, track);

                for (field, found) in [
                    ("blend_in_duration", track.blend_in_duration),
                    ("blend_out_duration", track.blend_out_duration),
                ] {
                    // Non-finite is `numbers-finite`'s and is reported there;
                    // a comparison against a `NaN` is false either way, so
                    // this must not be the rule that lets one through.
                    if found < 0.0 {
                        self.violate(
                            Rule::BlendDurationWithinBounds,
                            vec![animation.id, track.id],
                            Some(field),
                            format!("{found} is below zero"),
                        );
                    } else if found > BLEND_DURATION_CEILING {
                        self.violate(
                            Rule::BlendDurationWithinBounds,
                            vec![animation.id, track.id],
                            Some(field),
                            format!("{found} is above {BLEND_DURATION_CEILING}"),
                        );
                    }
                }

                let mut previous: Option<f64> = None;
                for keyframe in &track.keyframes {
                    if let Some(before) = previous
                        && !follows(before, keyframe.time)
                    {
                        self.violate(
                            Rule::KeyframesOrdered,
                            vec![animation.id, track.id],
                            Some("time"),
                            String::from("a keyframe does not come after the one before it"),
                        );
                    }
                    previous = Some(keyframe.time);

                    let Some(parameter) = self.parameters.get(&track.parameter).copied() else {
                        continue;
                    };
                    let axes = parameter.axes.len();
                    if keyframe.value.len() != axes {
                        let found = keyframe.value.len();
                        self.violate(
                            Rule::OneCoordinatePerAxis,
                            vec![animation.id, track.id],
                            Some("value"),
                            arity_detail(found, axes),
                        );
                    }
                    for (axis, coordinate) in parameter.axes.iter().zip(&keyframe.value) {
                        let (low, high) = span(axis.range);
                        if *coordinate < low || *coordinate > high {
                            self.violate(
                                Rule::KeyframeWithinDeclaredRange,
                                vec![animation.id, track.id],
                                Some("value"),
                                format!("{coordinate} is outside the declared range {low}..{high}"),
                            );
                        }
                    }
                }
            }

            for (parameter, tracks) in driven {
                if tracks.len() < 2 {
                    continue;
                }
                let count = tracks.len();
                let mut offenders = vec![animation.id, parameter];
                offenders.extend(tracks);
                self.violate(
                    Rule::AtMostOneTrackPerParameter,
                    offenders,
                    Some("parameter"),
                    format!("{count} tracks drive one parameter, and at most one may"),
                );
            }
        }
    }

    /// One animation names one scene event once (`docs/format.md`, *A
    /// trigger*).
    ///
    /// An **unrecognised** name is never a failure, at any version: the scene
    /// that raises it may not be loaded. What is refused is the same name
    /// twice, which says nothing the first did not.
    fn triggers(&mut self, animation: &crate::puppet::Animation) {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for trigger in &animation.triggers {
            if !seen.insert(trigger.event.as_str()) {
                let event = trigger.event.clone();
                self.violate(
                    Rule::TriggerEventsUnique,
                    vec![animation.id],
                    Some("triggers"),
                    format!("{event:?} is named twice, and one animation names one event once"),
                );
            }
        }
    }

    /// The rules over a track's **segments**: where a mode may sit, and what a
    /// Bézier segment's control points must satisfy.
    ///
    /// A mode is stored on the keyframe that **opens** its segment, so the last
    /// keyframe carries none. Each Bézier segment's control times lie in the
    /// **closed** interval between its two keyframes — the endpoints count,
    /// because a control point coincident with a keyframe is the only way to
    /// express a degenerate curve — and every control value is finite and
    /// carries one coordinate per axis.
    ///
    /// **The control-point rules are gated differently, deliberately.** A
    /// control *time* is meaningless without a segment to sit inside, so it is
    /// checked only where one exists: a Bézier mode on a keyframe that is not
    /// the track's last. The two rules about a control *value* — that it is
    /// finite ([`Rule::BezierControlValueFinite`]) and that it carries one
    /// coordinate per axis ([`Rule::OneCoordinatePerAxis`]) — have no such
    /// dependence, and [`crate::decode`] reads `control_points` on **every**
    /// keyframe whatever its mode, so every keyframe carrying them is checked.
    /// Gating the value on the mode let a non-finite number through `validate`
    /// and into the writer, which has nothing to spell it with
    /// (`docs/format.md`, *Validation*, *every number finite*); the arity rule
    /// is ungated for the same reason, plus one of its own — a rigger changing
    /// a segment to Bézier would otherwise make a valid file invalid without
    /// touching the control point.
    ///
    /// Control points stay out of [`Self::numbers`] rather than being folded
    /// into [`Rule::NumbersFinite`], so that one defect names one rule.
    fn segments(&mut self, animation: Id, track: &crate::puppet::Track) {
        use crate::puppet::Interpolation;

        let axes = self
            .parameters
            .get(&track.parameter)
            .map(|parameter| parameter.axes.len());

        let last = track.keyframes.len().saturating_sub(1);
        for (at, keyframe) in track.keyframes.iter().enumerate() {
            if let Some(controls) = keyframe.control_points.as_ref() {
                for (which, control) in controls.iter().enumerate() {
                    // A reference that does not resolve is `references`'s to
                    // report, and there is no axis count to compare against.
                    if let Some(axes) = axes
                        && control.value.len() != axes
                    {
                        let found = control.value.len();
                        let detail = arity_detail(found, axes);
                        // The pair is the handle **leaving** the earlier
                        // keyframe and the handle **arriving at** the later
                        // one, which is what each one means and what locates
                        // it: the two are not sorted and cannot be exchanged.
                        let at_time = keyframe.time;
                        let position = if which == 0 {
                            format!("leaving the keyframe at {at_time}")
                        } else {
                            format!("arriving at the keyframe after the one at {at_time}")
                        };
                        self.violate(
                            Rule::OneCoordinatePerAxis,
                            vec![animation, track.id],
                            Some("control_points"),
                            format!("{detail}, on the control point {position}"),
                        );
                    }
                    for coordinate in &control.value {
                        if !finite(*coordinate) {
                            let found = *coordinate;
                            self.violate(
                                Rule::BezierControlValueFinite,
                                vec![animation, track.id],
                                Some("control_points"),
                                format!(
                                    "{found} is not a finite number at the precision \
                                     evaluation uses"
                                ),
                            );
                        }
                    }
                }
            }
            if at == last {
                if keyframe.interpolation != Interpolation::Linear {
                    self.violate(
                        Rule::InterpolationOpensASegment,
                        vec![animation, track.id],
                        Some("interpolation"),
                        String::from(
                            "the last keyframe of a track opens no segment and carries no mode",
                        ),
                    );
                }
                continue;
            }
            if keyframe.interpolation != Interpolation::Bezier {
                continue;
            }
            let Some(controls) = keyframe.control_points.as_ref() else {
                self.violate(
                    Rule::BezierSegmentCarriesControlPoints,
                    vec![animation, track.id],
                    Some("control_points"),
                    String::from("a Bézier segment carries no control points to pass through"),
                );
                continue;
            };
            let opens = keyframe.time;
            let closes = track.keyframes[at + 1].time;
            for control in controls {
                if !(control.time >= opens && control.time <= closes) {
                    let found = control.time;
                    self.violate(
                        Rule::BezierControlTimeInsideSegment,
                        vec![animation, track.id],
                        Some("control_points"),
                        format!("{found} is outside the segment {opens}..{closes}"),
                    );
                }
            }
        }
    }

    // ------------------------------------------------- base drivers

    /// Every parameter carries at most one base driver — a channel mapping, a
    /// physics output, or none (`docs/format.md`).
    ///
    /// Two is the validation failure the evaluation pass relies on: with two,
    /// what the parameter holds depends on which driver ran last.
    fn base_drivers(&mut self) {
        let mut drivers: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
        for mapping in &self.puppet.channel_mappings {
            drivers
                .entry(mapping.parameter)
                .or_default()
                .push(mapping.id);
        }
        for node in &self.puppet.nodes {
            if let NodeBody::Physics(physics) = &node.body
                && physics.output != Id::NONE
            {
                drivers.entry(physics.output).or_default().push(node.id);
            }
        }

        for (parameter, by) in drivers {
            if by.len() < 2 {
                continue;
            }
            let count = by.len();
            let mut offenders = vec![parameter];
            offenders.extend(by);
            self.violate(
                Rule::AtMostOneBaseDriver,
                offenders,
                None,
                format!("{count} base drivers feed one parameter, and at most one may"),
            );
        }
    }

    // ---------------------------------------------- channel mappings

    /// One channel and one response curve per axis, and each curve a function
    /// over a domain (`VAL-31`, `VAL-32`).
    ///
    /// The arity half needs the parameter resolved, so it is here rather than
    /// in the reader, exactly as [`Rule::OneCoordinatePerAxis`] is. A mapping
    /// naming a parameter the puppet does not carry is already
    /// [`Rule::ReferenceResolves`]'s, and is skipped here so that one defect
    /// names one rule.
    ///
    /// The curve rules are checked on **every** stored curve, including one
    /// the arity rule has already refused: a surplus curve is still a curve
    /// somebody wrote, and the two rules are about different things.
    fn channel_mappings(&mut self) {
        for mapping in &self.puppet.channel_mappings {
            let Some((parameter, axes)) = self
                .parameters
                .get(&mapping.parameter)
                .map(|parameter| (parameter.id, parameter.axes.len()))
            else {
                continue;
            };
            let counts = [
                ("channel", mapping.channel.len()),
                ("response_curve", mapping.response_curve.len()),
            ];
            for (field, found) in counts {
                if found != axes {
                    self.violate(
                        Rule::OneEntryPerAxis,
                        vec![mapping.id, parameter],
                        Some(field),
                        entry_detail(found, axes),
                    );
                }
            }
        }

        for mapping in &self.puppet.channel_mappings {
            for (axis, curve) in mapping.response_curve.iter().enumerate() {
                if curve.points.len() < 2 {
                    let found = curve.points.len();
                    self.violate(
                        Rule::ResponseCurveAtLeastTwoPoints,
                        vec![mapping.id],
                        Some("response_curve"),
                        format!(
                            "the curve on axis {axis} carries {found} points, and a function \
                             over a domain needs two"
                        ),
                    );
                    continue;
                }
                for pair in curve.points.windows(2) {
                    // A non-finite input is [`Rule::NumbersFinite`]'s and only
                    // its: it compares as neither before nor after, so without
                    // this guard one defect would name two rules, which is the
                    // opposite of what the one-defect corpus is for.
                    if !finite(pair[0][0]) || !finite(pair[1][0]) {
                        continue;
                    }
                    if !follows(pair[0][0], pair[1][0]) {
                        let (before, after) = (pair[0][0], pair[1][0]);
                        self.violate(
                            Rule::ResponseCurvePointsOrdered,
                            vec![mapping.id],
                            Some("response_curve"),
                            format!(
                                "on axis {axis} an input of {after} does not come after {before}"
                            ),
                        );
                        break;
                    }
                }
            }
        }
    }

    // ----------------------------------------------------- physics

    /// A physics node's simulation constants are within their declared ranges,
    /// and a constant with **no stated range** fails the check (`VAL-25`);
    /// and its two per-axis lists carry **one entry per axis** of the
    /// parameter it drives ([`Rule::OneEntryPerAxis`]).
    ///
    /// The range half is driven over [`PhysicsConstant::ALL`], so a constant
    /// added to the format arrives needing a stated range rather than being
    /// silently unchecked.
    ///
    /// The arity half is the same rule a channel mapping's `channel` and
    /// `response_curve` take, on the **other base driver the format defines**,
    /// and it is here for the same reason it is not in the reader: it needs
    /// the parameter resolved. `docs/format.md` states both lists are per axis
    /// of the parameter the node drives; nothing counted them until the
    /// evaluation pass had something to read them with, and a node driving a
    /// two-dimensional parameter through one entry drove one axis and left the
    /// other at neutral.
    ///
    /// **Checked only where the node drives a parameter that resolves.** A
    /// node driving nothing has no axis count to be wrong against — driving
    /// nothing is ordinary and never a defect (`PHYS-4`) — and a node naming a
    /// parameter the puppet does not carry is already
    /// [`Rule::ReferenceResolves`]'s, skipped here so that one defect names
    /// one rule.
    ///
    /// **An absent list is an empty one**, and a node that drives a parameter
    /// is refused for it. The *default* `docs/format.md` gives each field is
    /// the default of an **entry** — `angle`, and a gain of one — and not a
    /// value the field itself can hold, so *a defaulted field is absent when
    /// it holds its default* does not reach these two.
    /// A cage's rest geometry is non-degenerate: at least one cell, and an
    /// extent with a size on both axes (`DEG-1`, `docs/format.md`).
    ///
    /// Below either, the cell size the install derivation divides by is zero —
    /// which is why these are refused at load rather than guarded at install:
    /// install cannot fail ([I4](../../../docs/invariants.md)).
    ///
    /// **The floor is on the cell size, not on the extent alone**, and it is
    /// measured at the precision evaluation uses. `extent / (rows − 1)` is the
    /// quantity install divides by — the runtime derives a cage's rest grid by
    /// interpolating across the extent and narrowing each coordinate — so an
    /// extent of `1e-300` is a perfectly positive double whose whole grid
    /// collapses onto one `f32` point. Checking the stored number's sign and
    /// not the quantity derived from it is the same hole the link floor had,
    /// and `DEG-1` names it: *a rule written as equality is evadable by a
    /// stranger's writer in a different spelling*.
    ///
    /// **Finiteness is not here.** A non-finite extent is
    /// [`Rule::NumbersFinite`]'s, reached by the finiteness walk over every
    /// stored number, and keeping the two apart is what lets one fixture carry
    /// one defect and name one rule. The guard below is [`finite`] rather than
    /// `f64::is_finite`, so an extent that overflows `f32` falls to that walk
    /// alone rather than to both.
    ///
    /// **A resolution below two is skipped**, because `rows - 1` is the cell
    /// count and a cage of one row has none: that is
    /// [`Rule::CageResolutionAtLeastTwo`]'s defect, already named above.
    fn cages(&mut self) {
        for node in &self.puppet.nodes {
            let Some(cage) = cage_of(node) else {
                continue;
            };
            for (field, found) in [("rows", cage.rows), ("columns", cage.columns)] {
                if found < 2 {
                    self.violate(
                        Rule::CageResolutionAtLeastTwo,
                        vec![node.id],
                        Some(field),
                        format!("{found}, and a cage is at least one cell on both axes"),
                    );
                }
            }
            // Axis zero is spanned by the columns and axis one by the rows,
            // which is the row-major grid `docs/format.md` derives.
            let resolution = [cage.columns, cage.rows];
            for (axis, found) in cage.extent.iter().enumerate() {
                // A non-finite extent is the finiteness walk's, so it is not
                // refused twice.
                if !finite(*found) {
                    continue;
                }
                let cells = resolution[axis];
                if cells < 2 {
                    // No cell on this axis at all, which the resolution rule
                    // above has already named.
                    continue;
                }
                let cell = *found as f32 / (cells - 1) as f32;
                if cell.is_normal() && cell > 0.0 {
                    continue;
                }
                self.violate(
                    Rule::CageExtentPositive,
                    vec![node.id],
                    Some("extent"),
                    format!(
                        "{found:e} across {cells} points on axis {axis}, which is a \
                         cell of {cell:e} at the precision evaluation uses; a cage's \
                         extent is strictly positive and its cells are normal \
                         positive numbers there — at or below {:e} a cell's \
                         reciprocal overflows and the install derivation divides by \
                         it",
                        f32::MIN_POSITIVE
                    ),
                );
            }
        }
    }

    /// A chain deformer's rest geometry is non-degenerate: at least one link,
    /// and every link long enough to divide by (`DEG-1`, `docs/format.md`).
    ///
    /// Refused at load rather than guarded at install, because install cannot
    /// fail ([I4](../../../docs/invariants.md)) and the arc-length
    /// parameterisation divides by a link's length.
    ///
    /// **Finiteness is not here.** A non-finite joint position is
    /// [`Rule::NumbersFinite`]'s, reached by the walk over every stored number,
    /// which is what lets one fixture carry one defect and name one rule. A
    /// position that fails that walk also fails the floor below, so the walk's
    /// verdict is the one that has to be first past the post: it is, because a
    /// non-finite coordinate makes the link length non-finite, and this check
    /// is written so that **only a finite pair** is measured.
    fn chains(&mut self) {
        for node in &self.puppet.nodes {
            let NodeBody::ChainDeformer(chain) = &node.body else {
                continue;
            };
            if chain.joints.len() < 2 {
                self.violate(
                    Rule::ChainAtLeastTwoJoints,
                    vec![node.id],
                    Some("joints"),
                    format!("{}, and a chain is at least one link", chain.joints.len()),
                );
                continue;
            }
            for pair in chain.joints.windows(2) {
                let (from, to) = (pair[0], pair[1]);
                if !finite(from.position[0])
                    || !finite(from.position[1])
                    || !finite(to.position[0])
                    || !finite(to.position[1])
                {
                    // The finiteness walk names this one. Measuring a link
                    // against a coordinate that is not a number would refuse it
                    // twice, under two rules.
                    continue;
                }
                let length = link_length(from.position, to.position);
                if !length.is_normal() {
                    // Both figures, because they differ on the case the floor
                    // exists for: a link a double calls `1e-300` is zero to the
                    // thing that divides by it, and a rejection naming only the
                    // zero sends the rigger looking for two joints they can see
                    // are apart.
                    let authored = (to.position[0] - from.position[0])
                        .hypot(to.position[1] - from.position[1]);
                    self.violate(
                        Rule::ChainLinkAboveFloor,
                        vec![node.id, from.id, to.id],
                        Some("joints"),
                        format!(
                            "a link of {authored:e} between two adjacent joints, which \
                             is {length:e} at the precision evaluation uses; a link is \
                             a normal positive number there — at or below {:e} its \
                             reciprocal overflows and the arc-length parameterisation \
                             divides by it",
                            f32::MIN_POSITIVE
                        ),
                    );
                }
            }
        }
    }

    fn physics(&mut self) {
        for node in &self.puppet.nodes {
            let NodeBody::Physics(physics) = &node.body else {
                continue;
            };
            if physics.output != Id::NONE
                && let Some(parameter) = self.parameters.get(&physics.output)
            {
                let (parameter, axes) = (parameter.id, parameter.axes.len());
                let counts = [
                    ("output_source", physics.output_source.len()),
                    ("output_scale", physics.output_scale.len()),
                ];
                for (field, found) in counts {
                    if found != axes {
                        self.violate(
                            Rule::OneEntryPerAxis,
                            vec![node.id, parameter],
                            Some(field),
                            entry_detail(found, axes),
                        );
                    }
                }
            }
            for constant in PhysicsConstant::ALL {
                let held = match constant {
                    PhysicsConstant::Length => physics.length,
                    PhysicsConstant::Gravity => physics.gravity,
                    PhysicsConstant::Frequency => physics.frequency,
                    PhysicsConstant::AngleDamping => physics.angle_damping,
                    PhysicsConstant::LengthDamping => physics.length_damping,
                };
                let field = constant.as_str();
                let Some(range) = declared_range(*constant) else {
                    self.violate(
                        Rule::PhysicsConstantWithinRange,
                        vec![node.id],
                        Some(field),
                        String::from("no valid range has been stated for this constant"),
                    );
                    continue;
                };
                let below = if range.min_inclusive {
                    held < range.min
                } else {
                    held <= range.min
                };
                if below {
                    let edge = if range.min_inclusive {
                        "at or above"
                    } else {
                        "above"
                    };
                    let min = range.min;
                    self.violate(
                        Rule::PhysicsConstantWithinRange,
                        vec![node.id],
                        Some(field),
                        format!("{held} is not {edge} {min}"),
                    );
                    continue;
                }
                if let Some(max) = range.max
                    && held > max
                {
                    self.violate(
                        Rule::PhysicsConstantWithinRange,
                        vec![node.id],
                        Some(field),
                        format!("{held} is above {max}"),
                    );
                }
            }
        }
    }

    // ----------------------------------------------------- numbers

    /// Every number this build interprets is finite, at the precision
    /// evaluation uses (`VAL-6`, `VAL-18`).
    ///
    /// A number inside material this build does not interpret is **not** here:
    /// it is bytes under [`crate::Preserved`] or an extension's `data`, never
    /// read as a number at all, which is what lets a later-version file carry
    /// `1e400` through a round trip untouched (`EXT-9`).
    fn numbers(&mut self) {
        let puppet = self.puppet;
        self.number(puppet.id, "gravity", puppet.gravity);

        for node in &puppet.nodes {
            self.transform(node.id, "transform", &node.transform);
            // Every stored number, which a node's own opacity is. Its *range*
            // is [`Rule::OpacityWithinRange`]'s and this is the finite half,
            // kept apart so that one defect names one rule.
            if let Some(opacity) = node.body.opacity() {
                self.number(node.id, "opacity", opacity);
            }
            match &node.body {
                NodeBody::Part(part) => self.mesh(node.id, &part.mesh),
                NodeBody::Cage(cage) => self.pair(node.id, "extent", cage.extent),
                NodeBody::ChainDeformer(chain) => {
                    for joint in &chain.joints {
                        self.pair(joint.id, "position", joint.position);
                    }
                }
                NodeBody::Composite(_) => {}
                NodeBody::Physics(physics) => {
                    for constant in PhysicsConstant::ALL {
                        let held = match constant {
                            PhysicsConstant::Length => physics.length,
                            PhysicsConstant::Gravity => physics.gravity,
                            PhysicsConstant::Frequency => physics.frequency,
                            PhysicsConstant::AngleDamping => physics.angle_damping,
                            PhysicsConstant::LengthDamping => physics.length_damping,
                        };
                        self.number(node.id, constant.as_str(), held);
                    }
                    for gain in &physics.output_scale {
                        self.number(node.id, "output_scale", *gain);
                    }
                }
            }
        }

        for parameter in &puppet.parameters {
            for axis in &parameter.axes {
                self.pair(parameter.id, "range", axis.range);
            }
            for keypoint in &parameter.keypoints {
                for coordinate in &keypoint.position {
                    self.number(keypoint.id, "position", *coordinate);
                }
            }
        }

        for binding in &puppet.bindings {
            match &binding.values {
                BindingValues::Transform(values) => {
                    for held in values {
                        self.transform(binding.id, "values", held);
                    }
                }
                BindingValues::Deformation(values) => {
                    for offsets in values {
                        for offset in offsets {
                            self.pair(binding.id, "values", *offset);
                        }
                    }
                }
                // Both numbers a joint binding stores, and the length only
                // where one is driven: the walk covers every stored number,
                // and an absent length is not one.
                BindingValues::Opacity(values) => {
                    for held in values {
                        self.number(binding.id, "values", *held);
                    }
                }
                BindingValues::Joint(values) => {
                    for drive in values {
                        self.number(binding.id, "angle", drive.angle);
                        if let Some(length) = drive.length {
                            self.number(binding.id, "length", length);
                        }
                    }
                }
            }
        }

        for animation in &puppet.animations {
            for track in &animation.tracks {
                self.number(track.id, "blend_in_duration", track.blend_in_duration);
                self.number(track.id, "blend_out_duration", track.blend_out_duration);
                for keyframe in &track.keyframes {
                    self.number(track.id, "time", keyframe.time);
                    for coordinate in &keyframe.value {
                        self.number(track.id, "value", *coordinate);
                    }
                }
            }
        }

        for mapping in &puppet.channel_mappings {
            for curve in &mapping.response_curve {
                for point in &curve.points {
                    self.pair(mapping.id, "response_curve", *point);
                }
            }
        }
    }

    fn number(&mut self, owner: Id, field: &str, held: f64) {
        if finite(held) {
            return;
        }
        self.violate(
            Rule::NumbersFinite,
            vec![owner],
            Some(field),
            format!("{held} is not a finite number at the precision evaluation uses"),
        );
    }

    fn pair(&mut self, owner: Id, field: &str, held: [f64; 2]) {
        for coordinate in held {
            self.number(owner, field, coordinate);
        }
    }

    fn transform(&mut self, owner: Id, field: &str, held: &Transform) {
        self.pair(owner, field, held.translation);
        self.number(owner, field, held.rotation);
        self.pair(owner, field, held.scale);
    }

    fn mesh(&mut self, owner: Id, held: &crate::puppet::Mesh) {
        for vertex in &held.vertices {
            self.pair(owner, "vertices", *vertex);
        }
        for uv in &held.uvs {
            self.pair(owner, "uvs", *uv);
        }
    }
}

/// The detail [`Rule::OneCoordinatePerAxis`] carries.
///
/// Worded around the counts rather than with them, so that it reads at a count
/// of one as well as at any other.
fn arity_detail(found: usize, axes: usize) -> String {
    format!("a coordinate count of {found} against an axis count of {axes}")
}

/// The detail [`Rule::OneEntryPerAxis`] carries.
///
/// Worded around the counts for the reason [`arity_detail`] is, and saying
/// *entry* rather than *coordinate* because a channel name is not a number in
/// the parameter's space.
fn entry_detail(found: usize, axes: usize) -> String {
    format!("an entry count of {found} against an axis count of {axes}")
}

/// Whether one keypoint position comes strictly after another.
///
/// Compared coordinate by coordinate, which is the order
/// `docs/format.md` stores keypoints in — *keypoints by position along their
/// axis* — and which gives a two-dimensional parameter a total order without a
/// second rule. Strict, so two keypoints at one position are out of order as
/// well: interpolating between them has no defined result.
///
/// **The differing-length branch is unreachable from a valid file and stays
/// anyway.** [`Rule::OneCoordinatePerAxis`] gives every keypoint of one
/// parameter the same length, so no valid file reaches it. An *invalid* one
/// does, because [`validate`] collects every violation rather than stopping at
/// the first, and a keypoint short of a coordinate would otherwise read as out
/// of order as well — two violations from one defect, which is the opposite of
/// what the one-defect corpus is for.
fn ascends(before: &[f64], after: &[f64]) -> bool {
    for (held, next) in before.iter().zip(after) {
        if next > held {
            return true;
        }
        if next < held {
            return false;
        }
    }
    // Equal as far as both go: longer is after, equal is not.
    after.len() > before.len()
}

/// Whether one keyframe time comes strictly after another.
///
/// The rule [`ascends`] applies to a keypoint position, over the one coordinate
/// a time is. Ordering is load-bearing rather than cosmetic: a lookup that seeks
/// rather than scans returns wrong values silently on unordered times instead of
/// failing (`VAL-26`).
fn follows(before: f64, after: f64) -> bool {
    ascends(&[before], &[after])
}

/// A declared range as `(low, high)`, whichever way round it was written.
fn span(range: [f64; 2]) -> (f64, f64) {
    (range[0].min(range[1]), range[0].max(range[1]))
}

/// How many points a node **owns**, or `None` for a node that owns none.
///
/// The two kinds a `deformation` binding may target, and nothing else: a part's
/// mesh vertices, and a cage's grid points — which are `rows * columns` and are
/// derived from the resolution rather than stored (`docs/format.md`, *A
/// binding*). A composite, a chain deformer and a physics node own no points,
/// which is what makes a `deformation` binding on any of them a kind mismatch
/// rather than a count one — a chain is driven through its joints, by a `joint`
/// binding, and never by offsets on points it does not have.
fn points_of(node: &Node) -> Option<usize> {
    match &node.body {
        NodeBody::Part(part) => Some(part.mesh.vertices.len()),
        NodeBody::Cage(cage) => Some(cage.points() as usize),
        NodeBody::ChainDeformer(_) | NodeBody::Composite(_) | NodeBody::Physics(_) => None,
    }
}

/// The length of the link between two adjacent joints, **at the precision
/// evaluation uses**.
///
/// Measured in `f32` because that is what divides by it, and because `VAL-18`
/// requires finiteness to be judged where evaluation happens rather than where
/// the file was parsed: a link a double calls `1e-300` is zero to the thing
/// that takes its reciprocal, and two tools reading one file must not disagree
/// about whether it is valid.
///
/// **Each coordinate is narrowed first and subtracted afterwards**, which is
/// the order evaluation computes in: `rigel-runtime`'s `rest_vertices` narrows
/// a stored number at the boundary, once, and a chain is then posed from `f32`
/// positions. Subtracting at `f64` and narrowing the difference measures a
/// quantity nothing evaluates, and the two readings disagree wherever the
/// joints sit far from the origin — two positions a double tells apart are one
/// `f32` point once their gap falls below an ulp at that exponent, so the link
/// evaluation would divide by is exactly zero while the `f64` difference is a
/// perfectly normal number. That is `DEG-1`'s *evadable in a different
/// spelling*, moved from the value to the origin.
fn link_length(from: [f64; 2], to: [f64; 2]) -> f32 {
    let dx = to[0] as f32 - from[0] as f32;
    let dy = to[1] as f32 - from[1] as f32;
    dx.hypot(dy)
}

/// The cage a node is, or `None` for a node of any other kind.
fn cage_of(node: &Node) -> Option<&crate::puppet::Cage> {
    match &node.body {
        NodeBody::Cage(cage) => Some(cage),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::containment::may_contain;
    use crate::puppet::{Composite, OpaqueNode};

    /// Every constant the format defines has a stated range, which is the half
    /// of `VAL-25` that holds before a file is read.
    #[test]
    fn every_constant_has_a_range() {
        for constant in PhysicsConstant::ALL {
            assert!(
                declared_range(*constant).is_some(),
                "{constant:?} has no stated range"
            );
            let rows = RANGES.iter().filter(|r| r.constant == *constant).count();
            assert_eq!(rows, 1, "{constant:?} has {rows} rows in RANGES");
        }
        assert_eq!(
            RANGES.len(),
            PhysicsConstant::ALL.len(),
            "RANGES carries a row for every constant and no others"
        );
    }

    /// The sign rules `docs/format.md` states: two constants must be **above**
    /// zero and three may be zero. Conflating them rejects a rig that turns
    /// gravity off for one strand, which is the documented way to make a spike.
    #[test]
    fn the_lower_bounds_are_what_the_format_states() {
        let above_zero = [PhysicsConstant::Length, PhysicsConstant::Frequency];
        for constant in PhysicsConstant::ALL {
            let range = declared_range(*constant).expect("a range");
            assert_eq!(range.min, 0.0, "{constant:?}'s lower bound is zero");
            assert_eq!(
                range.min_inclusive,
                !above_zero.contains(constant),
                "{constant:?}: whether zero itself is admitted"
            );
        }
    }

    /// Upper bounds are `[open]` in `docs/format.md`. An invented one would be a
    /// measurement nobody took, presented as a rule.
    #[test]
    fn no_upper_bound_is_stated_yet() {
        for constant in PhysicsConstant::ALL {
            assert_eq!(
                declared_range(*constant).expect("a range").max,
                None,
                "{constant:?} has an upper bound the format does not state"
            );
        }
    }

    // ------------------------------------------------------ the subject

    use crate::containment::NodeKind;
    use crate::puppet::{
        Animation, Axis, AxisPolarity, Binding, Cage, ChainDeformer, ChannelMapping,
        CompositionMode, Extensions, Joint, JointDrive, Keyframe, Keypoint, Mesh, Node,
        OpaqueBinding, OutputSource, Parameter, Part, PhysicsNode, Preserved, ResponseCurve,
        TextureFlip, TextureRecord, Track,
    };

    /// The cage every test subject here carries: a three-by-four grid, which
    /// is the one resolution with a second factorisation of the same point
    /// count — the case `CAGE-6` exists for.
    fn cage() -> Cage {
        Cage {
            rows: 3,
            columns: 4,
            extent: [128.0, 96.0],
        }
    }

    /// The chain every test subject here carries: two joints a whole unit
    /// apart, which is well clear of the link floor.
    fn chain() -> ChainDeformer {
        ChainDeformer {
            joints: vec![
                Joint {
                    id: Id(80),
                    position: [0.0, 0.0],
                },
                Joint {
                    id: Id(81),
                    position: [0.0, 24.0],
                },
            ],
        }
    }

    fn transform() -> Transform {
        Transform {
            translation: [0.0, 0.0],
            rotation: 0.0,
            scale: [1.0, 1.0],
        }
    }

    fn mesh(vertices: usize) -> Mesh {
        Mesh {
            vertices: (0..vertices).map(|n| [n as f64, 0.0]).collect(),
            uvs: (0..vertices).map(|n| [n as f64, 0.0]).collect(),
            triangles: vec![[0, 1, 2]],
        }
    }

    fn node(id: u64, parent: u64, body: NodeBody) -> Node {
        Node {
            id: Id(id),
            parent: Id(parent),
            name: format!("node {id}"),
            transform: transform(),
            body,
            extensions: Extensions::default(),
        }
    }

    fn physics() -> PhysicsNode {
        PhysicsNode {
            length: 100.0,
            gravity: 1.0,
            frequency: 1.0,
            angle_damping: 0.5,
            length_damping: 0.5,
            output: Id::NONE,
            // One entry each, for the subject's one-axis parameter, so that a
            // test pointing `output` at it breaks the one thing it means to
            // break: both lists empty is itself an `one-entry-per-axis`
            // violation the moment the node drives anything.
            output_source: vec![OutputSource::Angle],
            output_scale: vec![1.0],
        }
    }

    fn part() -> Part {
        Part {
            mesh: mesh(3),
            texture: Id(10),
            texture_flip: TextureFlip::default(),
            opacity: crate::puppet::DEFAULT_OPACITY,
            blend_mode: crate::puppet::BlendMode::Normal,
            masks: Vec::new(),
            provenance: None,
        }
    }

    /// A puppet carrying one of everything a rule here is about, and valid.
    ///
    /// Every test below starts from this and breaks exactly one thing, which is
    /// the same discipline the fixture corpus is built on: a rejection that
    /// cannot be attributed to the change is not evidence about the rule.
    fn subject() -> Puppet {
        Puppet {
            id: Id(1),
            name: String::from("subject"),
            high_water_mark: 100,
            root: Id(2),
            gravity: 1.0,
            composition_mode: CompositionMode::Sum,
            declared_version: None,
            nodes: vec![
                node(2, 0, NodeBody::Composite(Composite::default())),
                node(3, 2, NodeBody::Part(part())),
                node(4, 2, NodeBody::Physics(physics())),
            ],
            parameters: vec![Parameter {
                order: None,
                mappable: true,
                id: Id(20),
                name: String::from("head_turn"),
                axes: vec![Axis {
                    range: [-1.0, 1.0],
                    polarity: AxisPolarity::Bilateral,
                }],
                keypoints: vec![
                    Keypoint {
                        id: Id(21),
                        position: vec![-1.0],
                        neutral: false,
                    },
                    Keypoint {
                        id: Id(22),
                        position: vec![0.0],
                        neutral: true,
                    },
                    Keypoint {
                        id: Id(23),
                        position: vec![1.0],
                        neutral: false,
                    },
                ],
            }],
            bindings: vec![Binding {
                id: Id(30),
                kind: BindingKind::Transform,
                parameter: Id(20),
                target: Id(3),
                values: BindingValues::Transform(vec![transform(), transform(), transform()]),
                stale: false,
                grid: None,
            }],
            animations: vec![Animation {
                end_behaviour: crate::puppet::EndBehaviour::Loop,
                triggers: Vec::new(),
                id: Id(40),
                name: String::from("idle"),
                tracks: vec![Track {
                    id: Id(41),
                    parameter: Id(20),
                    blend_in_duration: 0.0,
                    blend_out_duration: 0.25,
                    keyframes: vec![
                        Keyframe {
                            interpolation: crate::puppet::Interpolation::Linear,
                            control_points: None,
                            time: 0.0,
                            value: vec![0.0],
                        },
                        Keyframe {
                            interpolation: crate::puppet::Interpolation::Linear,
                            control_points: None,
                            time: 1.0,
                            value: vec![1.0],
                        },
                    ],
                }],
            }],
            channel_mappings: vec![ChannelMapping {
                id: Id(50),
                channel: vec![String::from("head_turn")],
                parameter: Id(20),
                source: String::new(),
                response_curve: vec![ResponseCurve {
                    points: vec![[0.0, 0.0], [1.0, 1.0]],
                }],
            }],
            textures: vec![TextureRecord {
                id: Id(10),
                name: String::from("face"),
                authored_size: [16, 16],
                crop: [0, 0, 16, 16],
                payload: Vec::new(),
            }],
            extensions: Extensions::default(),
            preserved: Preserved::default(),
        }
    }

    /// The rules a puppet is rejected for, or an empty list for one that is not.
    fn rules(puppet: &Puppet) -> Vec<Rule> {
        match validate(puppet) {
            Ok(()) => Vec::new(),
            Err(found) => {
                for broken in &found {
                    assert!(
                        !broken.offenders.is_empty(),
                        "{:?} names no offending identifier, which VAL-12 requires",
                        broken.rule
                    );
                }
                found.into_iter().map(|broken| broken.rule).collect()
            }
        }
    }

    /// Asserts a puppet is rejected naming **this** rule, not merely rejected.
    fn assert_names(puppet: &Puppet, rule: Rule) {
        let named = rules(puppet);
        assert!(
            named.contains(&rule),
            "expected {rule:?}, and the verdict was {named:?}"
        );
    }

    /// The premise every test below rests on. If this fails, every assertion
    /// that something *is* rejected is passing for the wrong reason.
    #[test]
    fn the_subject_is_valid() {
        assert_eq!(rules(&subject()), Vec::new());
    }

    // ------------------------------------------------------- the cage

    /// A subject whose node 3 is a cage, with the binding on it made a
    /// deformation of the right shape — one offset per grid point, per
    /// keypoint — and carrying the grid it was authored against.
    fn with_a_cage() -> Puppet {
        let mut puppet = subject();
        puppet.nodes[1] = node(3, 2, NodeBody::Cage(cage()));
        let points = cage().points() as usize;
        let keypoints = puppet.parameters[0].keypoints.len();
        puppet.bindings[0].kind = BindingKind::Deformation;
        puppet.bindings[0].values =
            BindingValues::Deformation(vec![vec![[0.0, 0.0]; points]; keypoints]);
        puppet.bindings[0].grid = Some([cage().rows, cage().columns]);
        puppet
    }

    #[test]
    fn a_well_formed_cage_and_its_binding_are_valid() {
        assert_eq!(rules(&with_a_cage()), Vec::new());
    }

    /// Below two on either axis, the cell size the install derivation divides
    /// by is zero. One rule, with the field naming which axis fell short.
    #[test]
    fn a_cage_below_one_cell_is_refused() {
        for axis in ["rows", "columns"] {
            let mut puppet = with_a_cage();
            let NodeBody::Cage(held) = &mut puppet.nodes[1].body else {
                panic!("node 3 is a cage")
            };
            if axis == "rows" {
                held.rows = 1;
            } else {
                held.columns = 1;
            }
            // The binding's grid follows, or the fixture carries two defects
            // and the rule it names is ambiguous.
            let (rows, columns) = match &puppet.nodes[1].body {
                NodeBody::Cage(held) => (held.rows, held.columns),
                _ => unreachable!(),
            };
            puppet.bindings[0].grid = Some([rows, columns]);
            puppet.bindings[0].values =
                BindingValues::Deformation(vec![
                    vec![[0.0, 0.0]; (rows * columns) as usize];
                    puppet.parameters[0].keypoints.len()
                ]);
            assert_names(&puppet, Rule::CageResolutionAtLeastTwo);
        }
    }

    /// Zero and negative are both refused, and **finiteness is a different
    /// rule** — keeping them apart is what lets one fixture name one rule.
    #[test]
    fn a_cages_extent_is_strictly_positive_on_both_axes() {
        for extent in [[0.0, 96.0], [128.0, 0.0], [-128.0, 96.0]] {
            let mut puppet = with_a_cage();
            let NodeBody::Cage(held) = &mut puppet.nodes[1].body else {
                panic!("node 3 is a cage")
            };
            held.extent = extent;
            assert_names(&puppet, Rule::CageExtentPositive);
        }
    }

    /// **The floor is on the cell size and is measured where install measures
    /// it.** An extent of `1e-300` is a positive double, so a rule reading only
    /// the sign lets it through — and the whole derived grid is one `f32`
    /// point, so the cell the install derivation divides by is exactly zero.
    /// This is `DEG-1`'s *evadable in a different spelling* on the cage's side.
    #[test]
    fn a_cage_whose_cells_collapse_in_the_evaluation_precision_is_refused() {
        for extent in [[1e-300, 96.0], [128.0, 1e-300], [1e-40, 1e-40]] {
            assert!(
                extent.iter().all(|found| *found > 0.0),
                "the premise: a rule reading only the sign accepts these"
            );
            let mut puppet = with_a_cage();
            let NodeBody::Cage(held) = &mut puppet.nodes[1].body else {
                panic!("node 3 is a cage")
            };
            held.extent = extent;
            assert_names(&puppet, Rule::CageExtentPositive);
        }
    }

    /// And a cage whose cells sit **at** the floor is accepted, which is what
    /// keeps the rule from drifting into a rig-sanity threshold — that is
    /// Studio's warning rather than the validator's, the split the link floor
    /// already makes.
    #[test]
    fn a_cage_whose_cells_sit_at_the_floor_is_accepted() {
        let mut puppet = with_a_cage();
        let NodeBody::Cage(held) = &mut puppet.nodes[1].body else {
            panic!("node 3 is a cage")
        };
        // A cell of exactly `f32::MIN_POSITIVE` on each axis: the extent is
        // that times the cells the resolution has.
        held.extent = [
            f64::from(f32::MIN_POSITIVE) * (held.columns - 1) as f64,
            f64::from(f32::MIN_POSITIVE) * (held.rows - 1) as f64,
        ];
        assert_eq!(rules(&puppet), Vec::new());
    }

    #[test]
    fn a_non_finite_extent_is_the_finiteness_rule_and_not_the_sign_one() {
        let mut puppet = with_a_cage();
        let NodeBody::Cage(held) = &mut puppet.nodes[1].body else {
            panic!("node 3 is a cage")
        };
        held.extent = [f64::INFINITY, 96.0];
        let named = rules(&puppet);
        assert!(named.contains(&Rule::NumbersFinite), "{named:?}");
        assert!(
            !named.contains(&Rule::CageExtentPositive),
            "a non-finite extent must not be refused twice: {named:?}"
        );
    }

    /// `grid` is a conditional member, refused in **both** directions: absent
    /// where the condition holds, and present where it does not.
    #[test]
    fn a_grid_belongs_to_a_cage_binding_and_to_nothing_else() {
        let mut absent = with_a_cage();
        absent.bindings[0].grid = None;
        assert_names(&absent, Rule::CageBindingDeclaresItsGrid);

        let mut surplus = subject();
        surplus.bindings[0].grid = Some([3, 4]);
        assert_names(&surplus, Rule::CageBindingDeclaresItsGrid);
    }

    /// A value count disagreeing with the binding's **own** grid is malformed:
    /// a file contradicting itself, not a rig whose subject moved.
    #[test]
    fn a_cage_binding_disagreeing_with_its_own_grid_is_malformed() {
        let mut puppet = with_a_cage();
        let BindingValues::Deformation(values) = &mut puppet.bindings[0].values else {
            panic!("a deformation binding")
        };
        values[0].pop();
        let named = rules(&puppet);
        assert!(
            named.contains(&Rule::CageBindingValuesMatchItsOwnGrid),
            "{named:?}"
        );
        assert!(
            !named.contains(&Rule::BindingValueCountAgreesWithStaleMark),
            "self-contradiction is not staleness, and a rejection names one rule: {named:?}"
        );
    }

    /// **The case a count-only rule is silent on.** Three by four becomes four
    /// by three: twelve points either way, so the count still matches while
    /// every offset has re-attached to a different point.
    #[test]
    fn a_regrid_preserving_the_point_count_is_still_stale() {
        let mut puppet = with_a_cage();
        puppet.bindings[0].grid = Some([cage().columns, cage().rows]);
        assert_eq!(
            cage().rows * cage().columns,
            cage().columns * cage().rows,
            "the premise: the product is preserved, so a count tells the validator nothing"
        );
        assert_names(&puppet, Rule::BindingValueCountAgreesWithStaleMark);

        // With the mark it is a state, not a failure.
        puppet.bindings[0].stale = true;
        assert_eq!(rules(&puppet), Vec::new());
    }

    /// And the other direction: the mark without the disagreement is as
    /// malformed as the disagreement without the mark (`VAL-5`).
    #[test]
    fn a_cage_binding_marked_stale_against_its_own_cage_is_refused() {
        let mut puppet = with_a_cage();
        puppet.bindings[0].stale = true;
        assert_names(&puppet, Rule::BindingValueCountAgreesWithStaleMark);
    }

    // ----------------------------------------------- the chain deformer

    /// A subject whose node 3 is a chain deformer, with the binding moved off
    /// it: a chain owns no points, so a `deformation` binding on one is a kind
    /// mismatch and would be a second defect.
    fn with_a_chain() -> Puppet {
        let mut puppet = subject();
        puppet.nodes[1] = node(3, 2, NodeBody::ChainDeformer(chain()));
        puppet.bindings.clear();
        puppet
    }

    #[test]
    fn a_well_formed_chain_is_valid() {
        assert_eq!(rules(&with_a_chain()), Vec::new());
    }

    /// One joint bounds no link, so there is nothing to parameterise by arc
    /// length. Zero joints is the same defect and names the same rule.
    #[test]
    fn a_chain_below_two_joints_is_refused() {
        for keep in [0, 1] {
            let mut puppet = with_a_chain();
            let NodeBody::ChainDeformer(held) = &mut puppet.nodes[1].body else {
                panic!("node 3 is a chain deformer")
            };
            held.joints.truncate(keep);
            assert_names(&puppet, Rule::ChainAtLeastTwoJoints);
        }
    }

    /// **The link floor, and why it is not equality.** Exact coincidence is the
    /// limiting case; a link of `1e-300` is finite, strictly positive and not
    /// coincident, and is zero at the precision that takes its reciprocal. A
    /// build written as `a != b` accepts the second row and divides by zero at
    /// install.
    #[test]
    fn two_adjacent_joints_below_the_link_floor_are_refused() {
        for position in [[0.0, 0.0], [1e-300, 0.0], [0.0, 1e-300]] {
            let mut puppet = with_a_chain();
            let NodeBody::ChainDeformer(held) = &mut puppet.nodes[1].body else {
                panic!("node 3 is a chain deformer")
            };
            held.joints[1].position = position;
            assert_names(&puppet, Rule::ChainLinkAboveFloor);
        }
    }

    /// **The floor is measured where evaluation measures it, not where the
    /// file was parsed.** Two joints a thousand units out, `1e-5` apart as
    /// doubles, are **one point** in `f32`: the gap is far below an ulp at that
    /// exponent, so the link the arc-length parameterisation divides by is
    /// exactly zero while the `f64` difference is an ordinary normal number.
    ///
    /// A build that subtracts at `f64` and narrows the **difference** accepts
    /// every row here. That is the same hole `1e-300` is, reached by choosing
    /// an origin rather than a value — which is why every case above, sitting
    /// at or beside zero, cannot tell the two readings apart.
    #[test]
    fn a_link_below_the_floor_away_from_the_origin_is_refused() {
        let cases: [([f64; 2], [f64; 2]); 3] = [
            ([1000.0, 0.0], [1000.00001, 0.0]),
            ([0.0, 1000.0], [0.0, 1000.00001]),
            ([-65_536.0, 0.0], [-65_536.001, 0.0]),
        ];
        for (from, to) in cases {
            assert_ne!(
                from, to,
                "the premise: a double tells these two positions apart"
            );
            assert!(
                (to[0] - from[0]).hypot(to[1] - from[1]) as f32 > f32::MIN_POSITIVE,
                "the premise: narrowing the difference calls this link normal"
            );
            let mut puppet = with_a_chain();
            let NodeBody::ChainDeformer(held) = &mut puppet.nodes[1].body else {
                panic!("node 3 is a chain deformer")
            };
            held.joints[0].position = from;
            held.joints[1].position = to;
            assert_names(&puppet, Rule::ChainLinkAboveFloor);
        }
    }

    /// The floor is where the reciprocal stops being finite, so a link just
    /// above it is **accepted**: the rule is not a rig-sanity threshold, which
    /// is Studio's warning rather than the validator's.
    #[test]
    fn a_link_just_above_the_floor_is_accepted() {
        let mut puppet = with_a_chain();
        let NodeBody::ChainDeformer(held) = &mut puppet.nodes[1].body else {
            panic!("node 3 is a chain deformer")
        };
        held.joints[1].position = [f64::from(f32::MIN_POSITIVE), 0.0];
        assert_eq!(rules(&puppet), Vec::new());
        assert!(
            (1.0f32 / f32::MIN_POSITIVE).is_finite(),
            "the premise: at the floor the reciprocal is still finite"
        );
    }

    /// **The converse, and the clause a *refuse every coincident pair* build
    /// fails.** A chain doubling back so that two **non-adjacent** joints
    /// coincide is valid: arc length stays monotone along the polyline and no
    /// divisor is zero.
    #[test]
    fn a_folded_chain_whose_non_adjacent_joints_coincide_is_valid() {
        let mut puppet = with_a_chain();
        let NodeBody::ChainDeformer(held) = &mut puppet.nodes[1].body else {
            panic!("node 3 is a chain deformer")
        };
        held.joints.push(Joint {
            id: Id(82),
            position: [24.0, 12.0],
        });
        held.joints.push(Joint {
            id: Id(83),
            // Back where the first joint sits, and not adjacent to it.
            position: held.joints[0].position,
        });
        assert_eq!(rules(&puppet), Vec::new());
    }

    /// A non-finite joint position is the finiteness walk's, and the link floor
    /// stays silent on it: one defect names one rule.
    #[test]
    fn a_non_finite_joint_position_is_the_finiteness_rule_alone() {
        let mut puppet = with_a_chain();
        let NodeBody::ChainDeformer(held) = &mut puppet.nodes[1].body else {
            panic!("node 3 is a chain deformer")
        };
        held.joints[1].position = [f64::INFINITY, 0.0];
        let named = rules(&puppet);
        assert!(named.contains(&Rule::NumbersFinite), "{named:?}");
        assert!(
            !named.contains(&Rule::ChainLinkAboveFloor),
            "a position that is not a number must not be measured as a link too: {named:?}"
        );
    }

    /// A chain deformer **owns no points**, so a `deformation` binding on one
    /// is never judged against a count: a chain is driven through its joints
    /// and never by offsets on points it does not have.
    ///
    /// Such a binding **is** refused, by
    /// [`Rule::BindingTargetKindAdmits`] — and the point of this test is that
    /// it is refused by *that* rule and not by a count rule. A build which
    /// started comparing a chain against zero points would fail here rather
    /// than silently refusing a valid count under the wrong name.
    #[test]
    fn a_chain_deformer_owns_no_points() {
        assert_eq!(
            points_of(&node(3, 2, NodeBody::ChainDeformer(chain()))),
            None
        );
        let mut puppet = subject();
        puppet.nodes[1] = node(3, 2, NodeBody::ChainDeformer(chain()));
        puppet.bindings[0].kind = BindingKind::Deformation;
        puppet.bindings[0].values =
            BindingValues::Deformation(vec![
                vec![[0.0, 0.0]; 3];
                puppet.parameters[0].keypoints.len()
            ]);
        assert!(
            !rules(&puppet).contains(&Rule::BindingValueCountAgreesWithStaleMark),
            "a chain owns no points, so there is no count for a binding to disagree with"
        );
    }

    // ------------------------------------------------- the joint binding

    /// A subject whose node 3 is a chain deformer with three joints, and whose
    /// one binding drives the **middle** one by angle and length.
    ///
    /// The middle joint deliberately: the first and the last are the two ends
    /// the length rule is about, and a test for one of them should have to say
    /// so.
    fn with_a_joint_binding() -> Puppet {
        let mut puppet = with_a_chain();
        let NodeBody::ChainDeformer(held) = &mut puppet.nodes[1].body else {
            panic!("node 3 is a chain deformer")
        };
        held.joints.push(Joint {
            id: Id(82),
            position: [0.0, 48.0],
        });
        puppet.bindings.push(Binding {
            id: Id(30),
            kind: BindingKind::Joint,
            parameter: Id(20),
            target: Id(81),
            values: BindingValues::Joint(
                [-0.2, 0.0, 0.2]
                    .into_iter()
                    .map(|angle| JointDrive {
                        angle,
                        length: Some(1.0),
                    })
                    .collect(),
            ),
            stale: false,
            grid: None,
        });
        puppet
    }

    #[test]
    fn a_well_formed_joint_binding_is_valid() {
        assert_eq!(rules(&with_a_joint_binding()), Vec::new());
    }

    /// **Not driven is the default, and it is an absence.** A binding that
    /// stores no length at all is as valid as one that stores a scale at every
    /// keypoint, and there is nothing else anywhere saying which it is.
    #[test]
    fn a_joint_binding_driving_an_angle_alone_is_valid() {
        let mut puppet = with_a_joint_binding();
        let BindingValues::Joint(values) = &mut puppet.bindings[0].values else {
            panic!("the binding drives a joint")
        };
        for drive in values {
            drive.length = None;
        }
        assert_eq!(rules(&puppet), Vec::new());
    }

    /// A joint binding names its joint **by identifier**, and the joint it
    /// names here sits at a different index in `joints` than its identifier —
    /// so a build resolving by position reaches nothing and this fails.
    #[test]
    fn a_joint_binding_resolves_by_identifier_and_not_by_position() {
        let mut puppet = with_a_joint_binding();
        let NodeBody::ChainDeformer(held) = &mut puppet.nodes[1].body else {
            panic!("node 3 is a chain deformer")
        };
        held.joints.swap(0, 2);
        assert_eq!(
            rules(&puppet),
            Vec::new(),
            "reordering joints leaves every joint binding resolving to the same joint"
        );
    }

    /// Zero and negative are both refused, and **finiteness is a different
    /// rule** — the split the cage's extent already makes, for the reason one
    /// fixture names one rule.
    #[test]
    fn a_joint_length_scale_is_strictly_positive() {
        for scale in [0.0, -1.0, -0.5] {
            let mut puppet = with_a_joint_binding();
            let BindingValues::Joint(values) = &mut puppet.bindings[0].values else {
                panic!("the binding drives a joint")
            };
            values[1].length = Some(scale);
            assert_names(&puppet, Rule::JointLengthPositive);
        }
    }

    /// **A scale positive to a double and zero to the thing that multiplies
    /// by it.** The scale multiplies a rest length the arc-length
    /// parameterisation then divides by, so a scale that narrows to zero
    /// collapses the link exactly as a coincident pair of joints does — the
    /// same hole as the cage's extent, in the other degenerate quantity
    /// `DEG-1` lists.
    #[test]
    fn a_length_scale_below_the_floor_is_refused() {
        for scale in [1e-300, 1e-45, -1e-300] {
            let mut puppet = with_a_joint_binding();
            let BindingValues::Joint(values) = &mut puppet.bindings[0].values else {
                panic!("the binding drives a joint")
            };
            values[1].length = Some(scale);
            assert_names(&puppet, Rule::JointLengthPositive);
        }
    }

    /// And a scale **at** the floor is accepted, for the reason a link at the
    /// floor is: this is a divisor rule, not a plausibility one.
    #[test]
    fn a_length_scale_at_the_floor_is_accepted() {
        let mut puppet = with_a_joint_binding();
        let BindingValues::Joint(values) = &mut puppet.bindings[0].values else {
            panic!("the binding drives a joint")
        };
        values[1].length = Some(f64::from(f32::MIN_POSITIVE));
        assert_eq!(rules(&puppet), Vec::new());
    }

    #[test]
    fn a_non_finite_length_scale_is_the_finiteness_rule_and_not_the_sign_one() {
        for scale in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
            let mut puppet = with_a_joint_binding();
            let BindingValues::Joint(values) = &mut puppet.bindings[0].values else {
                panic!("the binding drives a joint")
            };
            values[1].length = Some(scale);
            let named = rules(&puppet);
            assert!(named.contains(&Rule::NumbersFinite), "{scale}: {named:?}");
            assert!(
                !named.contains(&Rule::JointLengthPositive),
                "{scale} is not a number this format admits anywhere, so the sign \
                 rule must stay silent: {named:?}"
            );
        }
    }

    /// **The last joint has no link leaving it**, so a length on it scales
    /// nothing — and the rule is about the length rather than about the joint,
    /// which the second half asserts by driving that same joint's angle.
    #[test]
    fn a_length_on_a_chains_last_joint_is_refused_and_an_angle_is_not() {
        let mut puppet = with_a_joint_binding();
        puppet.bindings[0].target = Id(82);
        assert_names(&puppet, Rule::JointLengthNotOnALastJoint);

        let BindingValues::Joint(values) = &mut puppet.bindings[0].values else {
            panic!("the binding drives a joint")
        };
        for drive in values {
            drive.length = None;
        }
        assert_eq!(
            rules(&puppet),
            Vec::new(),
            "an angle on a last joint is ordinary: the chain still bends there"
        );
    }

    /// *Last* is last in the **authored order**, which is the polyline — not
    /// the highest identifier, which the order deliberately disagrees with.
    #[test]
    fn the_last_joint_is_the_last_in_authored_order() {
        let mut puppet = with_a_joint_binding();
        // 80, 81, 82 authored becomes 80, 82, 81: the highest identifier is
        // now in the middle and the last joint is 81.
        let NodeBody::ChainDeformer(held) = &mut puppet.nodes[1].body else {
            panic!("node 3 is a chain deformer")
        };
        held.joints.swap(1, 2);
        assert_names(&puppet, Rule::JointLengthNotOnALastJoint);
    }

    /// Every kind drives what its row in `docs/format.md`'s table says, and
    /// nothing else. Table-driven over [`BindingKind::ALL`], so a kind added
    /// to the format arrives here needing an answer.
    #[test]
    fn a_bindings_target_resolves_to_something_its_kind_admits() {
        // Node 2 is a composite, node 3 a chain deformer, node 4 physics, and
        // 80, 81, 82 are the chain's joints.
        let admitted: &[(BindingKind, &[u64])] = &[
            (BindingKind::Transform, &[2, 3, 4]),
            (BindingKind::Deformation, &[]),
            // Node 2 is the composite, which is the only kind in this subject
            // that draws — a chain deformer and a physics node draw nothing of
            // their own, so neither has an opacity to drive.
            (BindingKind::Opacity, &[2]),
            (BindingKind::Joint, &[80, 81, 82]),
        ];
        assert_eq!(admitted.len(), BindingKind::ALL.len());

        for (kind, targets) in admitted {
            for target in [2, 3, 4, 80, 81, 82] {
                let mut puppet = with_a_joint_binding();
                puppet.bindings[0].kind = *kind;
                puppet.bindings[0].target = Id(target);
                puppet.bindings[0].values = match kind {
                    BindingKind::Transform => {
                        BindingValues::Transform(vec![transform(), transform(), transform()])
                    }
                    BindingKind::Deformation => {
                        BindingValues::Deformation(vec![vec![[0.0, 0.0]; 3]; 3])
                    }
                    BindingKind::Opacity => BindingValues::Opacity(vec![1.0, 1.0, 1.0]),
                    BindingKind::Joint => puppet.bindings[0].values.clone(),
                };
                let named = rules(&puppet);
                assert_eq!(
                    !named.contains(&Rule::BindingTargetKindAdmits),
                    targets.contains(&target),
                    "a {} binding on {target}: {named:?}",
                    kind.as_str()
                );
            }
        }
    }

    /// A target naming **nothing at all** is the dangling-reference rule's and
    /// not the kind rule's, so that one defect names one rule.
    #[test]
    fn a_target_naming_nothing_is_a_dangling_reference_and_not_a_kind_mismatch() {
        let mut puppet = with_a_joint_binding();
        puppet.bindings[0].target = Id(99);
        let named = rules(&puppet);
        assert!(named.contains(&Rule::ReferenceResolves), "{named:?}");
        assert!(!named.contains(&Rule::BindingTargetKindAdmits), "{named:?}");
    }

    /// A joint binding's value count is judged against its parameter's
    /// keypoints — **the ordinary rule**, which is what `VAL-5` says staleness
    /// is derived from for any binding that is not on a cage.
    #[test]
    fn a_joint_bindings_count_is_against_its_parameters_keypoints() {
        let mut puppet = with_a_joint_binding();
        let BindingValues::Joint(values) = &mut puppet.bindings[0].values else {
            panic!("the binding drives a joint")
        };
        values.pop();
        assert_names(&puppet, Rule::BindingValueCountAgreesWithStaleMark);
    }

    // --------------------------------------------------------- identity

    #[test]
    fn a_repeated_identifier_is_rejected() {
        let mut broken = subject();
        broken.textures[0].id = Id(20);
        assert_names(&broken, Rule::IdentifiersUnique);

        let mut across_kinds = subject();
        across_kinds.nodes[1].id = Id(10);
        assert_names(&across_kinds, Rule::IdentifiersUnique);
    }

    /// The reserved zero means *no reference*, so an entity carrying it is
    /// invalid while an optional reference holding it is simply empty.
    #[test]
    fn the_reserved_zero_is_rejected_as_an_entity_and_admitted_as_a_reference() {
        let mut broken = subject();
        broken.parameters[0].keypoints[0].id = Id::NONE;
        assert_names(&broken, Rule::IdentifierZeroReserved);

        let mut empty_reference = subject();
        if let NodeBody::Part(part) = &mut empty_reference.nodes[1].body {
            part.masks.clear();
        }
        assert_eq!(rules(&empty_reference), Vec::new());
    }

    #[test]
    fn an_identifier_above_the_high_water_mark_is_rejected() {
        let mut broken = subject();
        broken.high_water_mark = 30;
        assert_names(&broken, Rule::IdentifierWithinHighWaterMark);
    }

    /// An identifier carried by an entry of an **unfamiliar kind** is bound by
    /// both identity rules, although the entry itself is reported nowhere.
    ///
    /// `EXT-7` governs what the API reports; these two are file-integrity rules
    /// and report nothing. Without this, the next identifier the build issues
    /// collides with an opaque one and a future build that understands that kind
    /// sees two entities sharing it — written by us, from a file we accepted.
    #[test]
    fn an_opaque_entrys_identifier_is_bound_by_both_identity_rules() {
        let opaque_node = |id: u64, parent: u64| OpaqueNode {
            id: Id(id),
            parent: Id(parent),
            kind: String::from("warp_deformer"),
            typed_siblings_before: 0,
            source: Vec::new(),
        };

        let mut clear = subject();
        clear.preserved.opaque_nodes.push(opaque_node(90, 2));
        assert_eq!(rules(&clear), Vec::new(), "90 is free and under the mark");

        let mut collides = subject();
        collides.preserved.opaque_nodes.push(opaque_node(3, 2));
        assert_names(&collides, Rule::IdentifiersUnique);

        let mut above = subject();
        above
            .preserved
            .opaque_nodes
            .push(opaque_node(above.high_water_mark + 1, 2));
        assert_names(&above, Rule::IdentifierWithinHighWaterMark);

        let mut binding = subject();
        binding.preserved.opaque_bindings.push(OpaqueBinding {
            id: Id(binding.high_water_mark + 1),
            kind: String::from("warp"),
            source: Vec::new(),
        });
        assert_names(&binding, Rule::IdentifierWithinHighWaterMark);
    }

    // ------------------------------------------------------------- tree

    /// A cycle must be **found**, and finding it must terminate — a walk up the
    /// parent chain with no colouring loops for ever on this puppet.
    #[test]
    fn a_cycle_is_rejected_and_the_walk_terminates() {
        let mut broken = subject();
        broken
            .nodes
            .push(node(5, 6, NodeBody::Composite(Composite::default())));
        broken
            .nodes
            .push(node(6, 5, NodeBody::Composite(Composite::default())));
        assert_names(&broken, Rule::TreeAcyclic);
    }

    #[test]
    fn no_root_and_two_roots_are_both_rejected() {
        let mut none = subject();
        none.root = Id::NONE;
        assert_names(&none, Rule::ExactlyOneRoot);

        let mut two = subject();
        two.nodes[1].parent = Id::NONE;
        assert_names(&two, Rule::ExactlyOneRoot);
    }

    #[test]
    fn a_root_that_is_not_a_kind_that_contains_is_rejected() {
        let mut broken = subject();
        broken.nodes = vec![node(2, 0, NodeBody::Part(part()))];
        broken.bindings.clear();
        assert_names(&broken, Rule::RootIsAKindThatContains);
    }

    /// Read from the containment declaration in both directions, over the square
    /// of the kinds, so a kind added to the table is covered without a new test.
    #[test]
    fn containment_is_read_from_the_declaration() {
        let body = |kind: NodeKind| match kind {
            NodeKind::Part => NodeBody::Part(part()),
            NodeKind::Cage => NodeBody::Cage(cage()),
            NodeKind::ChainDeformer => NodeBody::ChainDeformer(chain()),
            NodeKind::Composite => NodeBody::Composite(Composite::default()),
            NodeKind::Physics => NodeBody::Physics(physics()),
        };

        for parent in NodeKind::ALL {
            for child in NodeKind::ALL {
                let mut puppet = subject();
                puppet.bindings.clear();
                puppet.nodes = vec![
                    node(2, 0, NodeBody::Composite(Composite::default())),
                    node(3, 2, body(*parent)),
                    node(4, 3, body(*child)),
                ];
                let permitted = may_contain(*parent, *child).expect("a stated answer");
                let named = rules(&puppet);
                assert_eq!(
                    named.contains(&Rule::Containment),
                    !permitted || may_contain(NodeKind::Composite, *parent) != Some(true),
                    "{parent:?} containing {child:?}: the declaration says {permitted}, \
                     and the verdict was {named:?}"
                );
            }
        }
    }

    /// The unfamiliar inhabitant is read from the declaration too, on both
    /// sides of the pair (`UNK-5`).
    ///
    /// A node this build cannot read is still a tree entry: what may hold it,
    /// and what it may hold, are both stated rather than inherited. The second
    /// half is the one with teeth — refusing its children would make the
    /// subtree unloadable, which is the wrong build the criterion names.
    #[test]
    fn an_unfamiliar_node_kind_is_placed_from_the_declaration() {
        let opaque = |id: u64, parent: u64| OpaqueNode {
            id: Id(id),
            parent: Id(parent),
            kind: String::from("warp_deformer"),
            typed_siblings_before: 0,
            source: format!(r#"{{"id":{id},"kind":"warp_deformer","parent":{parent}}}"#)
                .into_bytes(),
        };

        // A composite contains any kind, so an unfamiliar one sits inside it;
        // and the unfamiliar one contains any kind, so the part beneath it
        // loads rather than being refused as a dangling parent.
        let mut held = subject();
        held.bindings.clear();
        held.nodes = vec![
            node(2, 0, NodeBody::Composite(Composite::default())),
            node(4, 3, NodeBody::Part(part())),
        ];
        held.preserved.opaque_nodes = vec![opaque(3, 2)];
        assert!(
            rules(&held).is_empty(),
            "the subtree beneath an unrecognised kind is refused: {:?}",
            rules(&held)
        );

        // Physics contains only physics, and that row answers for the
        // unfamiliar inhabitant as much as for the kinds the format defines.
        let mut inside_physics = subject();
        inside_physics.bindings.clear();
        inside_physics.nodes = vec![
            node(2, 0, NodeBody::Composite(Composite::default())),
            node(3, 2, NodeBody::Physics(physics())),
        ];
        inside_physics.preserved.opaque_nodes = vec![opaque(5, 3)];
        assert!(
            rules(&inside_physics).contains(&Rule::Containment),
            "a physics node contains only physics, whatever the kind is called"
        );
    }

    // ------------------------------------------------------ references

    /// **A reference to an entry of an unfamiliar kind resolves, and what
    /// points at it is inert.**
    ///
    /// The puppet *carries* the entry — it is in `preserved.opaque_nodes`, it
    /// is bound by the identity rules and it round-trips — so a binding or a
    /// mask naming it names something the file contains. Refusing it makes the
    /// whole file unopenable over the most ordinary thing a later version
    /// writes for a node kind it added, which contradicts `UNK-1`, the
    /// later-declared-version rule and *unrecognised data is preserved, not a
    /// reason to stop*.
    ///
    /// Inert, not admitted-as-a-node: no kind rule fires either way, because
    /// this build does not know what that kind drives or whether it owns
    /// points.
    #[test]
    fn a_reference_to_an_entry_of_an_unfamiliar_kind_resolves_and_is_inert() {
        let opaque = OpaqueNode {
            id: Id(9),
            parent: Id(2),
            kind: String::from("warp_deformer"),
            source: br#"{"id":9,"kind":"warp_deformer","parent":2}"#.to_vec(),
            typed_siblings_before: 0,
        };

        // A `transform` binding is the ordinary case; a `deformation` binding
        // is the one a kind rule would have an opinion about, since nothing
        // here knows whether the unfamiliar kind owns points.
        for kind in [BindingKind::Transform, BindingKind::Deformation] {
            let mut held = subject();
            held.preserved.opaque_nodes = vec![opaque.clone()];
            held.bindings[0].kind = kind;
            held.bindings[0].target = Id(9);
            if kind == BindingKind::Deformation {
                held.bindings[0].values = BindingValues::Deformation(vec![vec![[0.0, 0.0]; 7]; 3]);
            }
            assert_eq!(
                rules(&held),
                Vec::new(),
                "a {kind:?} binding on a node of a kind this build cannot read"
            );
        }

        // The same for a mask, which is the other reference resolved against
        // the nodes rather than the tree.
        let mut masked = subject();
        masked.preserved.opaque_nodes = vec![opaque.clone()];
        let NodeBody::Part(held) = &mut masked.nodes[1].body else {
            panic!("node 3 is a part")
        };
        held.masks = vec![crate::puppet::Mask {
            source: Id(9),
            invert: false,
        }];
        assert_eq!(rules(&masked), Vec::new());

        // And the converse still holds: a target naming nothing at all is
        // still a dangling reference.
        let mut dangling = subject();
        dangling.bindings[0].target = Id(9);
        assert_names(&dangling, Rule::ReferenceResolves);
    }

    #[test]
    fn every_kind_of_dangling_reference_is_rejected() {
        let missing = Id(999);

        let mut parent = subject();
        parent.nodes[1].parent = missing;
        assert_names(&parent, Rule::ReferenceResolves);

        let mut texture = subject();
        if let NodeBody::Part(part) = &mut texture.nodes[1].body {
            part.texture = missing;
        }
        assert_names(&texture, Rule::ReferenceResolves);

        let mut mask = subject();
        if let NodeBody::Part(part) = &mut mask.nodes[1].body {
            part.masks = vec![crate::puppet::Mask {
                source: missing,
                invert: false,
            }];
        }
        assert_names(&mask, Rule::ReferenceResolves);

        let mut output = subject();
        if let NodeBody::Physics(node) = &mut output.nodes[2].body {
            node.output = missing;
        }
        assert_names(&output, Rule::ReferenceResolves);

        let mut parameter = subject();
        parameter.bindings[0].parameter = missing;
        assert_names(&parameter, Rule::ReferenceResolves);

        let mut target = subject();
        target.bindings[0].target = missing;
        assert_names(&target, Rule::ReferenceResolves);

        let mut track = subject();
        track.animations[0].tracks[0].parameter = missing;
        assert_names(&track, Rule::ReferenceResolves);

        let mut mapping = subject();
        mapping.channel_mappings[0].parameter = missing;
        assert_names(&mapping, Rule::ReferenceResolves);
    }

    /// A physics node driving a parameter that a binding on its own **ancestor**
    /// reads is valid: the acyclicity rule binds the tree, and that dataflow
    /// cycle is broken in time by the previous-frame read (`PHYS-9`).
    #[test]
    fn a_physics_node_driving_its_own_ancestors_binding_is_valid() {
        let mut puppet = subject();
        puppet.nodes = vec![
            node(2, 0, NodeBody::Composite(Composite::default())),
            node(3, 2, NodeBody::Cage(cage())),
            node(4, 3, NodeBody::Physics(physics())),
        ];
        if let NodeBody::Physics(driver) = &mut puppet.nodes[2].body {
            driver.output = Id(20);
            driver.output_source = vec![crate::puppet::OutputSource::Angle];
            driver.output_scale = vec![1.0];
        }
        // The binding on node 3 reads the parameter the physics node below it
        // drives, and the channel mapping is gone so the parameter has one base
        // driver.
        puppet.channel_mappings.clear();
        assert_eq!(rules(&puppet), Vec::new());
    }

    // ------------------------------------------------------ parameters

    #[test]
    fn keypoints_are_ordered_and_within_the_declared_range() {
        let mut unordered = subject();
        unordered.parameters[0].keypoints[0].position = vec![0.5];
        assert_names(&unordered, Rule::KeypointsOrdered);

        let mut repeated = subject();
        repeated.parameters[0].keypoints[1].position = vec![-1.0];
        assert_names(&repeated, Rule::KeypointsOrdered);

        let mut outside = subject();
        outside.parameters[0].keypoints[2].position = vec![1.5];
        assert_names(&outside, Rule::KeypointWithinDeclaredRange);
    }

    /// A two-dimensional parameter is ordered coordinate by coordinate, which is
    /// what gives it a total order without a second rule.
    #[test]
    fn a_two_dimensional_parameter_is_ordered_coordinate_by_coordinate() {
        assert!(ascends(&[-1.0, 1.0], &[0.0, 0.0]));
        assert!(ascends(&[0.0, 0.0], &[0.0, 1.0]));
        assert!(!ascends(&[0.0, 1.0], &[0.0, 0.0]));
        assert!(!ascends(&[0.0, 0.0], &[0.0, 0.0]), "equal is not after");
    }

    /// `VAL-30` — a keypoint's `position` carries exactly one coordinate per
    /// axis, refused in **both** directions.
    ///
    /// Each case asserts the verdict names *only* this rule: a keypoint short
    /// of a coordinate would read as out of order too if [`ascends`] had no
    /// differing-length branch, and a surplus one is the case that used to be
    /// range-checked against nothing.
    #[test]
    fn a_keypoint_carries_one_coordinate_per_axis() {
        let mut short = subject();
        short.parameters[0].keypoints[0].position = Vec::new();
        assert_eq!(rules(&short), vec![Rule::OneCoordinatePerAxis]);

        let mut long = subject();
        long.parameters[0].keypoints[2].position = vec![1.0, 0.0];
        assert_eq!(rules(&long), vec![Rule::OneCoordinatePerAxis]);
    }

    /// `VAL-30` counts the parameter's **axes**, not a fixed number: the same
    /// position that is right on a one-dimensional parameter is short on a
    /// two-dimensional one.
    #[test]
    fn the_coordinate_count_is_read_from_the_parameters_axes() {
        let two_dimensional = || {
            let mut puppet = subject();
            puppet.parameters[0].axes.push(Axis {
                range: [0.0, 1.0],
                polarity: AxisPolarity::Unipolar,
            });
            for keypoint in &mut puppet.parameters[0].keypoints {
                keypoint.position.push(0.0);
            }
            for keyframe in &mut puppet.animations[0].tracks[0].keyframes {
                keyframe.value.push(0.0);
            }
            // The mapping onto this parameter carries one channel and one
            // curve per axis, so a second axis needs a second of each
            // ([`Rule::OneEntryPerAxis`]) — otherwise this subject is invalid
            // for a reason that has nothing to do with coordinate counts.
            for mapping in &mut puppet.channel_mappings {
                if mapping.parameter == Id(20) {
                    mapping.channel.push(String::from("head_tilt"));
                    mapping.response_curve.push(ResponseCurve {
                        points: vec![[0.0, 0.0], [1.0, 1.0]],
                    });
                }
            }
            puppet
        };
        assert_eq!(rules(&two_dimensional()), Vec::new());

        let mut short = two_dimensional();
        short.parameters[0].keypoints[1].position.pop();
        assert_eq!(rules(&short), vec![Rule::OneCoordinatePerAxis]);
    }

    /// `VAL-30` — a keyframe's `value` carries one coordinate per axis of the
    /// parameter its track drives, named against the animation and the track
    /// the way every other keyframe rule is.
    #[test]
    fn a_keyframes_value_carries_one_coordinate_per_axis() {
        let mut short = subject();
        short.animations[0].tracks[0].keyframes[0].value = Vec::new();
        assert_eq!(rules(&short), vec![Rule::OneCoordinatePerAxis]);

        let mut long = subject();
        long.animations[0].tracks[0].keyframes[1].value = vec![1.0, 0.0];
        let found = validate(&long).expect_err("one coordinate too many is refused");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].rule, Rule::OneCoordinatePerAxis);
        assert_eq!(
            found[0].offenders,
            vec![Id(40), Id(41)],
            "the animation and the track, as VAL-26's rules are named"
        );
        assert_eq!(found[0].field.as_deref(), Some("value"));
    }

    /// `VAL-30` reaches a **control point's** `value` too, on the same rule —
    /// and ungated, the way [`Rule::BezierControlValueFinite`] is.
    ///
    /// The ungated half is the one worth asserting: a keyframe that declares
    /// no Bézier segment still carries control points the reader reads and the
    /// writer writes back, and a rigger changing that segment to Bézier must
    /// not be able to make a valid file invalid without touching the control
    /// point.
    #[test]
    fn a_control_points_value_carries_one_coordinate_per_axis() {
        use crate::puppet::{ControlPoint, Interpolation};

        let with_controls = |mode: Interpolation, value: Vec<f64>| {
            let mut puppet = subject();
            let keyframe = &mut puppet.animations[0].tracks[0].keyframes[0];
            keyframe.interpolation = mode;
            keyframe.control_points = Some([
                ControlPoint {
                    time: 0.25,
                    value: vec![0.25],
                },
                ControlPoint { time: 0.75, value },
            ]);
            puppet
        };

        // The well-formed Bézier segment the two below depart from.
        assert_eq!(
            rules(&with_controls(Interpolation::Bezier, vec![0.75])),
            Vec::new()
        );

        let long = with_controls(Interpolation::Bezier, vec![0.75, 0.0]);
        assert_eq!(rules(&long), vec![Rule::OneCoordinatePerAxis]);

        let short = with_controls(Interpolation::Bezier, Vec::new());
        assert_eq!(rules(&short), vec![Rule::OneCoordinatePerAxis]);

        // Ungated: the same control point on a segment that declares no mode
        // at all, which is the linear — absent — form.
        let unstated = with_controls(Interpolation::Linear, vec![0.75, 0.0]);
        assert_eq!(rules(&unstated), vec![Rule::OneCoordinatePerAxis]);

        let found = validate(&long).expect_err("one coordinate too many is refused");
        assert_eq!(found[0].field.as_deref(), Some("control_points"));
        assert_eq!(
            found[0].offenders,
            vec![Id(40), Id(41)],
            "the animation and the track, as every other control-point rule names them"
        );
        assert!(
            found[0].detail.contains("arriving at"),
            "and the detail locates which of the pair: {}",
            found[0].detail
        );
    }

    // ---------------------------------------------- channel mappings

    /// A puppet whose one mapping feeds a parameter of `axes` axes, with the
    /// channels and curves the caller names.
    ///
    /// The parameter's keypoints, and the keyframes of the track on it, are
    /// widened with it, so that the only thing a case departs from is the
    /// mapping's own arity.
    fn mapped(axes: usize, channels: usize, curves: usize) -> Puppet {
        let mut puppet = subject();
        while puppet.parameters[0].axes.len() < axes {
            puppet.parameters[0].axes.push(Axis {
                range: [0.0, 1.0],
                polarity: AxisPolarity::Unipolar,
            });
            for keypoint in &mut puppet.parameters[0].keypoints {
                keypoint.position.push(0.0);
            }
            for keyframe in &mut puppet.animations[0].tracks[0].keyframes {
                keyframe.value.push(0.0);
            }
        }
        let mapping = &mut puppet.channel_mappings[0];
        mapping.channel = (0..channels).map(|at| format!("channel_{at}")).collect();
        mapping.response_curve = (0..curves)
            .map(|_| ResponseCurve {
                points: vec![[0.0, 0.0], [1.0, 1.0]],
            })
            .collect();
        puppet
    }

    /// `VAL-31` — a channel mapping carries one channel and one response
    /// curve per axis of the parameter it feeds, in both directions and on
    /// both lists.
    #[test]
    fn a_channel_mapping_carries_one_entry_per_axis() {
        assert_eq!(rules(&mapped(1, 1, 1)), Vec::new());
        assert_eq!(rules(&mapped(2, 2, 2)), Vec::new());

        for (axes, channels, curves, field) in [
            (2, 1, 2, "channel"),
            (2, 3, 2, "channel"),
            (2, 2, 1, "response_curve"),
            (2, 2, 3, "response_curve"),
            (1, 0, 1, "channel"),
        ] {
            let subject = mapped(axes, channels, curves);
            let found = validate(&subject).expect_err("the arity is wrong");
            assert_eq!(
                found.len(),
                1,
                "{channels}/{curves} against {axes}: {found:?}"
            );
            assert_eq!(found[0].rule, Rule::OneEntryPerAxis);
            assert_eq!(found[0].field.as_deref(), Some(field));
            assert_eq!(
                found[0].offenders,
                vec![Id(50), Id(20)],
                "the mapping and the parameter, so the rejection can be acted on"
            );
            assert!(
                found[0].detail.contains("entry count"),
                "the detail says entries rather than coordinates: {}",
                found[0].detail
            );
        }
    }

    /// The arity rule reads the **axis count**, not a fixed number: the same
    /// pair of entries is right against two axes and wrong against one.
    #[test]
    fn the_entry_count_is_read_from_the_parameters_axes() {
        assert_eq!(rules(&mapped(2, 2, 2)), Vec::new());
        assert_eq!(
            rules(&mapped(1, 2, 2)),
            vec![Rule::OneEntryPerAxis, Rule::OneEntryPerAxis],
            "both lists are counted, and both are wrong here"
        );
    }

    /// `VAL-32` — a response curve carries at least two points.
    #[test]
    fn a_response_curve_carries_at_least_two_points() {
        for points in [Vec::new(), vec![[0.5, 0.5]]] {
            let mut subject = subject();
            subject.channel_mappings[0].response_curve[0].points = points;
            let found = validate(&subject).expect_err("a curve of fewer than two points");
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].rule, Rule::ResponseCurveAtLeastTwoPoints);
            assert_eq!(found[0].offenders, vec![Id(50)]);
            assert_eq!(found[0].field.as_deref(), Some("response_curve"));
        }
    }

    /// `VAL-32` — a response curve's points ascend **strictly** by input, so
    /// two at one input are as wrong as two in the wrong order.
    #[test]
    fn a_response_curves_points_ascend_strictly_by_input() {
        for points in [
            vec![[1.0, 1.0], [0.0, 0.0]],
            vec![[0.0, 0.0], [0.5, 0.5], [0.5, 0.9], [1.0, 1.0]],
        ] {
            let mut subject = subject();
            subject.channel_mappings[0].response_curve[0].points = points;
            let found = validate(&subject).expect_err("the points do not ascend");
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].rule, Rule::ResponseCurvePointsOrdered);
            assert_eq!(found[0].offenders, vec![Id(50)]);
        }

        let mut ascending = subject();
        ascending.channel_mappings[0].response_curve[0].points =
            vec![[0.0, 1.0], [0.5, 0.0], [1.0, 1.0]];
        assert_eq!(
            rules(&ascending),
            Vec::new(),
            "the rule is about the input, and an output may go either way"
        );
    }

    /// A non-finite input is [`Rule::NumbersFinite`]'s alone: it compares as
    /// neither before nor after, and without the guard in
    /// [`Checks::channel_mappings`] one defect would name two rules.
    #[test]
    fn a_non_finite_curve_input_names_only_the_finiteness_rule() {
        let mut subject = subject();
        subject.channel_mappings[0].response_curve[0].points[0] = [f64::NAN, 0.0];
        assert_eq!(rules(&subject), vec![Rule::NumbersFinite]);
    }

    #[test]
    fn a_parameter_carries_exactly_one_neutral_keypoint() {
        let mut none = subject();
        none.parameters[0].keypoints[1].neutral = false;
        assert_names(&none, Rule::ExactlyOneNeutralKeypoint);

        let mut two = subject();
        two.parameters[0].keypoints[0].neutral = true;
        assert_names(&two, Rule::ExactlyOneNeutralKeypoint);
    }

    // -------------------------------------------------------- bindings

    /// The three-way distinction the mark exists for: a mismatch with the mark
    /// is a **state**, a mismatch without it is malformed, and the mark with no
    /// mismatch is malformed too. Without the third, a file from a stranger can
    /// claim a staleness that is not there.
    #[test]
    fn the_stale_mark_must_agree_with_the_counts_in_both_directions() {
        let deforming = |offsets: usize, stale: bool| {
            let mut puppet = subject();
            puppet.bindings[0].kind = BindingKind::Deformation;
            puppet.bindings[0].values = BindingValues::Deformation(vec![
                vec![[0.0, 0.0]; offsets],
                vec![[0.0, 0.0]; offsets],
                vec![[0.0, 0.0]; offsets],
            ]);
            puppet.bindings[0].stale = stale;
            puppet
        };

        // The target's mesh carries three vertices.
        assert_eq!(rules(&deforming(3, false)), Vec::new());
        assert_eq!(
            rules(&deforming(2, true)),
            Vec::new(),
            "a mismatch carrying the mark is a state, not a failure"
        );
        assert_names(
            &deforming(2, false),
            Rule::BindingValueCountAgreesWithStaleMark,
        );
        assert_names(
            &deforming(3, true),
            Rule::BindingValueCountAgreesWithStaleMark,
        );
    }

    /// The other count the mark governs: one value per keypoint of the
    /// parameter, whatever the binding drives.
    #[test]
    fn a_binding_stores_one_value_per_keypoint_or_is_marked_stale() {
        let mut short = subject();
        short.bindings[0].values = BindingValues::Transform(vec![transform()]);
        assert_names(&short, Rule::BindingValueCountAgreesWithStaleMark);

        short.bindings[0].stale = true;
        assert_eq!(rules(&short), Vec::new());
    }

    // ------------------------------------------------------ animations

    #[test]
    fn a_tracks_keyframes_carry_the_rules_a_parameters_keypoints_do() {
        let mut unordered = subject();
        unordered.animations[0].tracks[0].keyframes[0].time = 1.5;
        assert_names(&unordered, Rule::KeyframesOrdered);

        let mut outside = subject();
        outside.animations[0].tracks[0].keyframes[1].value = vec![1.5];
        assert_names(&outside, Rule::KeyframeWithinDeclaredRange);

        // Exactly the ceiling is **valid**, which is what `docs/format.md`'s
        // *at or below* says and what nothing else asserts: every fixture in
        // the corpus sits clear of the bound, so `>` could become `>=` and
        // the whole suite would stay green while the build refused a file the
        // specification calls valid.
        let mut at_the_ceiling = subject();
        at_the_ceiling.animations[0].tracks[0].blend_in_duration = BLEND_DURATION_CEILING;
        at_the_ceiling.animations[0].tracks[0].blend_out_duration = BLEND_DURATION_CEILING;
        assert!(
            rules(&at_the_ceiling).is_empty(),
            "a duration of exactly the ceiling is valid"
        );

        // Each field in its own right (`VAL-26`): a build that checks
        // whichever one it checked before the rename passes the other's case.
        let mut leaving = subject();
        leaving.animations[0].tracks[0].blend_out_duration = -0.25;
        assert_names(&leaving, Rule::BlendDurationWithinBounds);

        let mut entering = subject();
        entering.animations[0].tracks[0].blend_in_duration = -0.25;
        assert_names(&entering, Rule::BlendDurationWithinBounds);
    }

    /// `VAL-26` asks each of these to name the animation **and** the track, and
    /// a track is reachable only through the animation that holds it.
    #[test]
    fn a_track_rejection_names_the_animation_and_the_track() {
        for field in ["blend_in_duration", "blend_out_duration"] {
            let mut broken = subject();
            match field {
                "blend_in_duration" => broken.animations[0].tracks[0].blend_in_duration = -1.0,
                _ => broken.animations[0].tracks[0].blend_out_duration = -1.0,
            }
            let found = validate(&broken).expect_err("a negative blend duration is rejected");
            let named = found
                .iter()
                .find(|broken| broken.rule == Rule::BlendDurationWithinBounds)
                .expect("the rule");
            assert!(named.offenders.contains(&Id(40)), "the animation");
            assert!(named.offenders.contains(&Id(41)), "the track");
            // Which field, and not merely which rule: one rule covers both, so
            // the field is what tells a reader where to look.
            assert_eq!(named.field.as_deref(), Some(field));
        }
    }

    // --------------------------------- segments, triggers and the ending

    /// The mode belongs to the keyframe that **opens** its segment, so the last
    /// keyframe of a track carries none: a mode there names a segment that does
    /// not exist.
    #[test]
    fn a_mode_on_a_tracks_last_keyframe_is_rejected() {
        use crate::puppet::Interpolation;

        let mut opening = subject();
        opening.animations[0].tracks[0].keyframes[0].interpolation = Interpolation::Stepped;
        assert_eq!(
            rules(&opening),
            Vec::new(),
            "a mode on a keyframe that opens a segment is ordinary"
        );

        for mode in [
            Interpolation::Stepped,
            Interpolation::InverseStepped,
            Interpolation::Unfamiliar(String::from("ease_elastic")),
        ] {
            let mut last = subject();
            let track = &mut last.animations[0].tracks[0];
            let at = track.keyframes.len() - 1;
            track.keyframes[at].interpolation = mode;
            assert_names(&last, Rule::InterpolationOpensASegment);
        }
    }

    /// A Bézier segment's control points: present, inside the **closed**
    /// interval of their own segment, and finite.
    #[test]
    fn a_bezier_segments_control_points_are_checked_over_the_closed_interval() {
        use crate::puppet::{ControlPoint, Interpolation};

        let control = |time: f64, value: f64| ControlPoint {
            time,
            value: vec![value],
        };
        let bezier = |controls: Option<[ControlPoint; 2]>| {
            let mut puppet = subject();
            let opening = &mut puppet.animations[0].tracks[0].keyframes[0];
            opening.interpolation = Interpolation::Bezier;
            opening.control_points = controls;
            puppet
        };

        assert_names(&bezier(None), Rule::BezierSegmentCarriesControlPoints);

        // The segment runs from 0.0 to 1.0. Both endpoints are admitted, which
        // is the only way to express the degenerate curve.
        for controls in [
            [control(0.25, 0.0), control(0.75, 1.0)],
            [control(0.0, 0.0), control(0.0, 0.0)],
            [control(1.0, 1.0), control(1.0, 1.0)],
        ] {
            assert_eq!(
                rules(&bezier(Some(controls))),
                Vec::new(),
                "a control time in the closed interval is admitted"
            );
        }

        for controls in [
            [control(-0.5, 0.0), control(0.75, 1.0)],
            [control(0.25, 0.0), control(1.5, 1.0)],
        ] {
            assert_names(
                &bezier(Some(controls)),
                Rule::BezierControlTimeInsideSegment,
            );
        }

        assert_names(
            &bezier(Some([control(0.25, f64::INFINITY), control(0.75, 1.0)])),
            Rule::BezierControlValueFinite,
        );
        // Named apart from NumbersFinite deliberately: one defect, one rule.
        assert!(
            !rules(&bezier(Some([
                control(0.25, f64::INFINITY),
                control(0.75, 1.0)
            ])))
            .contains(&Rule::NumbersFinite),
            "a control value is checked where the rest of the segment is"
        );
    }

    /// A control value is checked on **every** keyframe carrying control
    /// points, not only on the ones that open a Bézier segment.
    ///
    /// [`crate::decode`] reads `control_points` whatever the mode says and
    /// wherever the keyframe sits, so a keyframe with no `interpolation`
    /// member — linear, the absent form — can carry one. Gated on the mode,
    /// the number reached the writer, which has nothing to spell a non-finite
    /// value with.
    #[test]
    fn a_control_value_is_checked_whatever_the_segment_interpolates() {
        use crate::puppet::{ControlPoint, Interpolation};

        let control = |time: f64, value: f64| ControlPoint {
            time,
            value: vec![value],
        };
        let carried = |at: usize, mode: Interpolation| {
            let mut puppet = subject();
            let keyframe = &mut puppet.animations[0].tracks[0].keyframes[at];
            keyframe.interpolation = mode;
            keyframe.control_points = Some([control(0.25, f64::INFINITY), control(0.75, 1.0)]);
            puppet
        };

        let last = subject().animations[0].tracks[0].keyframes.len() - 1;
        for (at, mode) in [
            (0, Interpolation::Linear),
            (0, Interpolation::Stepped),
            (0, Interpolation::InverseStepped),
            (0, Interpolation::Unfamiliar(String::from("ease_out"))),
            // The last keyframe opens no segment, so no control *time* is
            // meaningful there — the value still is.
            (last, Interpolation::Linear),
        ] {
            assert!(
                rules(&carried(at, mode.clone())).contains(&Rule::BezierControlValueFinite),
                "a non-finite control value under {mode:?} at {at} reached the writer"
            );
        }

        // And the time rule stays Bézier-only: it names no segment otherwise.
        let mut outside = subject();
        let opening = &mut outside.animations[0].tracks[0].keyframes[0];
        opening.interpolation = Interpolation::Stepped;
        opening.control_points = Some([control(-5.0, 0.0), control(9.0, 1.0)]);
        assert_eq!(
            rules(&outside),
            Vec::new(),
            "a control time is meaningless without a segment and is not checked"
        );
    }

    /// One animation names one scene event once. An **unrecognised** name is
    /// never a failure, at any version.
    #[test]
    fn one_animation_names_one_scene_event_once() {
        use crate::puppet::Trigger;

        let triggered = |events: &[&str]| {
            let mut puppet = subject();
            puppet.animations[0].triggers = events
                .iter()
                .map(|event| Trigger {
                    event: (*event).to_owned(),
                })
                .collect();
            puppet
        };

        assert_eq!(
            rules(&triggered(&[
                "on_load",
                "plugin_ribbon_snapped",
                "source_lost"
            ])),
            Vec::new(),
            "a name nothing raises is an ordinary puppet"
        );
        assert_names(
            &triggered(&["on_load", "on_load"]),
            Rule::TriggerEventsUnique,
        );
    }

    #[test]
    fn two_tracks_for_one_parameter_are_rejected() {
        let mut broken = subject();
        let mut second = broken.animations[0].tracks[0].clone();
        second.id = Id(42);
        broken.animations[0].tracks.push(second);
        assert_names(&broken, Rule::AtMostOneTrackPerParameter);
    }

    // ---------------------------------------------------- base drivers

    #[test]
    fn a_parameter_carries_at_most_one_base_driver() {
        let mut broken = subject();
        if let NodeBody::Physics(driver) = &mut broken.nodes[2].body {
            driver.output = Id(20);
        }
        assert_names(&broken, Rule::AtMostOneBaseDriver);

        // One or the other alone is ordinary.
        let mut physics_only = broken.clone();
        physics_only.channel_mappings.clear();
        assert_eq!(rules(&physics_only), Vec::new());
    }

    // --------------------------------------------------------- physics

    /// Driven over `PhysicsConstant::ALL`, so a constant added to the format is
    /// covered here without a new case.
    #[test]
    fn every_physics_constant_is_range_validated_and_names_itself() {
        for constant in PhysicsConstant::ALL {
            let range = declared_range(*constant).expect("a stated range");
            let degenerate = if range.min_inclusive {
                range.min - 1.0
            } else {
                range.min
            };

            let mut broken = subject();
            if let NodeBody::Physics(node) = &mut broken.nodes[2].body {
                match constant {
                    PhysicsConstant::Length => node.length = degenerate,
                    PhysicsConstant::Gravity => node.gravity = degenerate,
                    PhysicsConstant::Frequency => node.frequency = degenerate,
                    PhysicsConstant::AngleDamping => node.angle_damping = degenerate,
                    PhysicsConstant::LengthDamping => node.length_damping = degenerate,
                }
            }
            let found = validate(&broken).expect_err("a degenerate constant is rejected");
            let named = found
                .iter()
                .find(|broken| broken.rule == Rule::PhysicsConstantWithinRange)
                .unwrap_or_else(|| panic!("{constant:?} was not range-validated"));
            assert_eq!(named.field.as_deref(), Some(constant.as_str()));
            assert!(named.offenders.contains(&Id(4)), "the node");
        }
    }

    /// A puppet whose physics node drives a parameter of `axes` axes through
    /// the per-axis lists the caller names.
    ///
    /// The channel mapping goes, so the node is that parameter's only base
    /// driver and a case departs in its arity and nothing else.
    fn driven(axes: usize, sources: usize, scales: usize) -> Puppet {
        let mut puppet = mapped(axes, axes, axes);
        puppet.channel_mappings.clear();
        if let NodeBody::Physics(node) = &mut puppet.nodes[2].body {
            node.output = Id(20);
            node.output_source = (0..sources).map(|_| OutputSource::Angle).collect();
            node.output_scale = (0..scales).map(|_| 1.0).collect();
        }
        puppet
    }

    /// A physics node's `output_source` and `output_scale` carry one entry per
    /// axis of the parameter it drives, in both directions on both lists.
    ///
    /// The **other base driver the format defines**, under the same rule as a
    /// channel mapping's two lists and for the same reason: the shape is the
    /// one physics had first and the mapping copied.
    #[test]
    fn a_physics_node_carries_one_entry_per_axis() {
        assert_eq!(rules(&driven(1, 1, 1)), Vec::new());
        assert_eq!(rules(&driven(2, 2, 2)), Vec::new());

        for (axes, sources, scales, field) in [
            (2, 1, 2, "output_source"),
            (2, 3, 2, "output_source"),
            (2, 2, 1, "output_scale"),
            (2, 2, 3, "output_scale"),
            (1, 0, 1, "output_source"),
            (1, 1, 0, "output_scale"),
        ] {
            let subject = driven(axes, sources, scales);
            let found = validate(&subject).expect_err("the arity is wrong");
            assert_eq!(
                found.len(),
                1,
                "{sources}/{scales} against {axes}: {found:?}"
            );
            assert_eq!(found[0].rule, Rule::OneEntryPerAxis);
            assert_eq!(found[0].field.as_deref(), Some(field));
            assert_eq!(
                found[0].offenders,
                vec![Id(4), Id(20)],
                "the node and the parameter, so the rejection can be acted on"
            );
        }
    }

    /// A physics node driving **nothing** is not counted against anything.
    ///
    /// Driving no parameter is ordinary and never a defect (`PHYS-4`), and
    /// with no parameter there is no axis count for a list to disagree with —
    /// so the rule is silent rather than demanding the lists be empty.
    #[test]
    fn a_physics_node_driving_nothing_is_not_counted() {
        let mut puppet = driven(1, 2, 2);
        if let NodeBody::Physics(node) = &mut puppet.nodes[2].body {
            node.output = Id::NONE;
        }
        assert_eq!(rules(&puppet), Vec::new());
    }

    /// Turning gravity off for one strand is the documented way to make a spike,
    /// so zero must be admitted where the format admits it.
    #[test]
    fn zero_is_admitted_where_the_format_admits_it() {
        let mut spike = subject();
        if let NodeBody::Physics(node) = &mut spike.nodes[2].body {
            node.gravity = 0.0;
            node.angle_damping = 0.0;
            node.length_damping = 0.0;
        }
        assert_eq!(rules(&spike), Vec::new());
    }

    // --------------------------------------------------------- numbers

    #[test]
    fn a_non_finite_number_is_rejected_wherever_it_sits() {
        let mut rotation = subject();
        rotation.nodes[1].transform.rotation = f64::INFINITY;
        assert_names(&rotation, Rule::NumbersFinite);

        let mut vertex = subject();
        if let NodeBody::Part(part) = &mut vertex.nodes[1].body {
            part.mesh.vertices[0] = [f64::NAN, 0.0];
        }
        assert_names(&vertex, Rule::NumbersFinite);

        let mut keyframe = subject();
        keyframe.animations[0].tracks[0].keyframes[0].time = f64::NEG_INFINITY;
        assert_names(&keyframe, Rule::NumbersFinite);

        let mut curve = subject();
        curve.channel_mappings[0].response_curve[0].points[0] = [f64::INFINITY, 0.0];
        assert_names(&curve, Rule::NumbersFinite);
    }

    /// `VAL-18`: judged at the precision evaluation uses. A value finite as a
    /// double and infinite as a single is what two tools reading one file would
    /// otherwise disagree about.
    #[test]
    fn finiteness_is_judged_at_the_precision_evaluation_uses() {
        assert!(finite(3.4e38));
        assert!(!finite(3.5e38), "finite at 64 bits, infinite at 32");
        assert!(!finite(f64::INFINITY));
        assert!(!finite(f64::NAN));

        let mut broken = subject();
        broken.nodes[1].transform.translation = [3.5e38, 0.0];
        assert_names(&broken, Rule::NumbersFinite);
    }

    // ---------------------------------------- the version gate is not here

    /// **`validate` admits an unfamiliar enumerated value unconditionally**, and
    /// this test is the record of why rather than an incidental assertion.
    ///
    /// Whether one is legal depends on the file's declared version, and a
    /// `Puppet` carries none — deliberately, because a save decides whether it is
    /// upgrading by reading the file it replaces. Gating it here would let
    /// `VER-1` load a later-minor file that could then never be saved, which is
    /// the compatibility rule inverted. The gate lives where the declaration is
    /// readable: `load` and `validate_file`, through `crate::decode`.
    #[test]
    fn an_unfamiliar_enumerated_value_is_admitted_in_memory() {
        let mut later = subject();
        later.parameters[0].axes[0].polarity = AxisPolarity::Unfamiliar(String::from("radial"));
        later.composition_mode = CompositionMode::Unfamiliar(String::from("multiply"));
        if let NodeBody::Physics(node) = &mut later.nodes[2].body {
            node.output = Id(20);
            node.output_source = vec![crate::puppet::OutputSource::Unfamiliar(String::from(
                "torque",
            ))];
            node.output_scale = vec![1.0];
        }
        later.channel_mappings.clear();
        assert_eq!(rules(&later), Vec::new());
    }

    /// The declared value *unknown* is a value, not an absence, and is valid.
    #[test]
    fn the_declared_value_unknown_is_valid() {
        let mut puppet = subject();
        puppet.parameters[0].axes[0].polarity = AxisPolarity::Unknown;
        assert_eq!(rules(&puppet), Vec::new());
    }

    // ------------------------------------------------- bounded output

    #[test]
    fn the_verdict_is_bounded_however_broken_the_puppet_is() {
        let mut broken = subject();
        for n in 0..4096u64 {
            broken
                .nodes
                .push(node(1000 + n, 999, NodeBody::Part(part())));
        }
        let found = validate(&broken).expect_err("every one of those is dangling");
        assert!(
            found.len() <= MAX_VIOLATIONS,
            "{} violations is not bounded output",
            found.len()
        );
    }

    // -------------------------------------------------- the whole corpus

    fn corpus() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
    }

    /// **Every fixture reaches the outcome `catalogue.json` records for it**,
    /// through the standalone verdict.
    ///
    /// The sweep task 5 added for the reader, carried to the validator, which is
    /// where the other direction becomes checkable: a fixture the catalogue calls
    /// invalid is refused *here* if it was not refused earlier, so a rule quietly
    /// left out shows up as a fixture that loads.
    #[test]
    fn every_fixture_reaches_its_catalogued_outcome() {
        let directory = corpus();
        let raw = std::fs::read(directory.join("catalogue.json")).expect("the catalogue reads");
        let catalogue = crate::json::parse(&raw).expect("the catalogue is JSON");
        let rows = catalogue
            .get("fixtures")
            .and_then(crate::json::Json::as_array)
            .expect("a fixtures array");
        assert!(
            rows.len() > 50,
            "the corpus is there, or this asserts nothing"
        );

        for row in rows {
            let name = row
                .get("name")
                .and_then(crate::json::Json::as_str)
                .expect("a name");
            let file = row
                .get("file")
                .and_then(crate::json::Json::as_str)
                .expect("a file");
            let accepted =
                row.get("expect").and_then(crate::json::Json::as_str) == Some("accepted");

            let verdict = validate_file(&directory.join(file));
            match (&verdict, accepted) {
                (Ok(()), true) | (Err(_), false) => {}
                (Ok(()), false) => panic!("{name} is catalogued rejected and was accepted"),
                (Err(rejection), true) => panic!("{name} is catalogued accepted: {rejection}"),
            }

            if let Err(rejection) = verdict {
                assert!(
                    !rejection.rule_name().is_empty(),
                    "{name} is refused without naming a rule"
                );
                let rendered = rejection.to_string();
                assert!(
                    !rendered.is_empty()
                        && rendered.len() <= crate::load::Rejection::MAX_MESSAGE_BYTES,
                    "{name}'s message is {} bytes, which is not bounded",
                    rendered.len()
                );
                if !rejection.violations().is_empty() {
                    assert!(
                        !rejection.offenders().is_empty(),
                        "{name} breaks a rule and names no offending identifier"
                    );
                }
            }
        }
    }

    /// The standalone verdict and the loader's are the same verdict on every
    /// fixture, which is the whole of `VAL-13` and the reason both go through
    /// [`verdict`].
    #[test]
    fn the_standalone_verdict_and_the_loaders_agree() {
        let directory = corpus();
        let raw = std::fs::read(directory.join("catalogue.json")).expect("the catalogue reads");
        let catalogue = crate::json::parse(&raw).expect("the catalogue is JSON");
        for row in catalogue
            .get("fixtures")
            .and_then(crate::json::Json::as_array)
            .expect("a fixtures array")
        {
            let name = row
                .get("name")
                .and_then(crate::json::Json::as_str)
                .expect("a name");
            let path = directory.join(
                row.get("file")
                    .and_then(crate::json::Json::as_str)
                    .expect("a file"),
            );
            assert_eq!(
                crate::load::load(&path).is_ok(),
                validate_file(&path).is_ok(),
                "{name}: the standalone verdict and the loader's disagree"
            );
        }
    }

    // ------------------------------------------------------- the schema

    fn schema() -> crate::json::Json {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("schema")
            .join("puppet.schema.json");
        let raw = std::fs::read(&path).unwrap_or_else(|e| panic!("{path:?} reads: {e}"));
        crate::json::parse(&raw).expect("the schema is JSON")
    }

    /// The published schema and its README state the version they describe,
    /// and it is the version this build writes.
    ///
    /// **A fourth copy of the version, and the only one nothing checked.**
    /// `rigel-format` owns it, `rigel-fixtures` repeats it, `rigel-workload`
    /// repeats it again — and the schema directory repeats it in five more
    /// places. It went stale at the 1→2 break and nobody noticed:
    /// `rigel2d.schema.json` still said *This schema describes 1.1* while the
    /// format was at 2.1, which is the evidence that this copy drifts every
    /// time and that a reader is the only thing that has ever caught it.
    ///
    /// It matters more than the other copies, not less. `schema/README.md`
    /// says the directory exists so that **a third party who runs the schema
    /// knows exactly what they have and have not checked**, and serving that
    /// third party is the whole reason a rename was worth a major version
    /// (`docs/format.md`, *An animation and its tracks*). A conformance
    /// artifact labelled at a major this build refuses tells them the one
    /// thing it exists to get right.
    #[test]
    fn the_published_schema_declares_the_version_this_build_writes() {
        let current = crate::FormatVersion::CURRENT;
        let version = format!("{}.{}", current.major, current.minor);
        let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("schema");

        for name in ["puppet.schema.json", "rigel2d.schema.json", "README.md"] {
            let path = directory.join(name);
            let raw = std::fs::read(&path).unwrap_or_else(|e| panic!("{path:?} reads: {e}"));
            let text = String::from_utf8(raw).expect("the schema directory is UTF-8");

            assert!(
                text.contains(&version),
                "{name} states no version, or not {version}: the schema directory must say \
                 which version it describes, because that is what a third party reads it for"
            );
            // Any other `<major>.<minor>` here is a version this build does
            // not write. A superseded one is the shape a break left behind and
            // belongs in prose about that break, not in a claim about what the
            // schema describes — and there is no such prose in this directory,
            // so a mention of one is drift.
            //
            // Matched by hand rather than by substring, because `3.1.` ends a
            // sentence and contains `1.`, which is how the first draft of this
            // test failed against the file it had just corrected.
            //
            // **Only lines that make a version claim**, because a schema is
            // full of numbers — `1.0` is a scale's default and not a version,
            // and the second draft failed on one.
            for major in 1..current.major {
                for line in text.lines() {
                    let claim = ["version", "title", "major", "minor"]
                        .iter()
                        .any(|word| line.to_ascii_lowercase().contains(word));
                    if !claim {
                        continue;
                    }
                    let bytes = line.as_bytes();
                    for (at, _) in line.match_indices(&format!("{major}.")) {
                        let before = at.checked_sub(1).map(|i| bytes[i]);
                        let after = bytes.get(at + 2).copied();
                        let is_version = !matches!(before, Some(b'0'..=b'9' | b'.'))
                            && matches!(after, Some(b'0'..=b'9'));
                        assert!(
                            !is_version,
                            "{name} still mentions version {major}.x: {line:?}"
                        );
                    }
                }
            }
        }
    }

    /// The members one `$defs` object lists, with `x` dropped: the marker is
    /// legal on any object and is not a member the core format defines.
    fn members(schema: &crate::json::Json, definition: &str) -> Vec<String> {
        let mut found: Vec<String> = schema
            .get("$defs")
            .and_then(|defs| defs.get(definition))
            .and_then(|object| object.get("properties"))
            .and_then(crate::json::Json::as_object)
            .unwrap_or_else(|| panic!("the schema defines no {definition} with properties"))
            .iter()
            .map(|(name, _)| name.clone())
            .filter(|name| name != "x")
            .collect();
        found.sort();
        found
    }

    fn expected(keys: &[&str]) -> Vec<String> {
        let mut out: Vec<String> = keys.iter().map(|key| (*key).to_owned()).collect();
        out.sort();
        out
    }

    /// **The committed schema and the reader name the same members.**
    ///
    /// The schema is the half of validation a third party can run without our
    /// code, which makes it exactly the kind of artifact that drifts: nothing
    /// compiles it and nothing loads it. Holding it against `crate::decode`'s key
    /// sets — which are what the reader accepts and what `Rule::UnmarkedData`
    /// is judged against — turns a member added to one and not the other into a
    /// failure here.
    #[test]
    fn the_schema_lists_the_members_the_reader_knows() {
        use crate::decode::{
            ANIMATION_KEYS, AXIS_KEYS, BINDING_KEYS, CHAIN_KEYS, CONTROL_POINT_KEYS, CURVE_KEYS,
            EXTENSION_KEYS, FLIP_KEYS, JOINT_DRIVE_KEYS, JOINT_KEYS, KEYFRAME_KEYS, KEYPOINT_KEYS,
            MAPPING_KEYS, MESH_KEYS, NODE_KEYS, PARAMETER_KEYS, PROVENANCE_KEYS, PUPPET_KEYS,
            TEXTURE_KEYS, TRACK_KEYS, TRANSFORM_KEYS, TRIGGER_KEYS,
        };

        let schema = schema();
        for (definition, keys) in [
            ("puppet", PUPPET_KEYS),
            ("node", NODE_KEYS),
            ("transform", TRANSFORM_KEYS),
            ("mesh", MESH_KEYS),
            ("texture_flip", FLIP_KEYS),
            ("provenance", PROVENANCE_KEYS),
            ("chain_deformer", CHAIN_KEYS),
            ("joint", JOINT_KEYS),
            ("joint_drive", JOINT_DRIVE_KEYS),
            ("parameter", PARAMETER_KEYS),
            ("axis", AXIS_KEYS),
            ("keypoint", KEYPOINT_KEYS),
            ("binding", BINDING_KEYS),
            ("animation", ANIMATION_KEYS),
            ("track", TRACK_KEYS),
            ("keyframe", KEYFRAME_KEYS),
            ("control_point", CONTROL_POINT_KEYS),
            ("trigger", TRIGGER_KEYS),
            ("channel_mapping", MAPPING_KEYS),
            ("response_curve", CURVE_KEYS),
            ("texture", TEXTURE_KEYS),
        ] {
            assert_eq!(
                members(&schema, definition),
                expected(keys),
                "the schema's {definition} and the reader's key set disagree"
            );
        }

        // An extension entry is the one object keyed by its own namespace, so
        // its members sit under `additionalProperties`.
        let mut entry: Vec<String> = schema
            .get("$defs")
            .and_then(|defs| defs.get("extensions"))
            .and_then(|object| object.get("additionalProperties"))
            .and_then(|object| object.get("properties"))
            .and_then(crate::json::Json::as_object)
            .expect("the schema defines an extension entry")
            .iter()
            .map(|(name, _)| name.clone())
            .collect();
        entry.sort();
        assert_eq!(entry, expected(EXTENSION_KEYS));
    }

    /// **The schema and the reader name the same binding kinds**, and the
    /// schema shapes `values` for each.
    ///
    /// A kind's token selects the shape of its values, so a kind listed in the
    /// enum with no branch beneath it is a kind the schema admits and says
    /// nothing about — the drift this test exists to catch. The node kinds'
    /// equivalent is below.
    #[test]
    fn the_schemas_binding_branches_match_the_kinds_the_reader_knows() {
        let schema = schema();
        let binding = schema
            .get("$defs")
            .and_then(|defs| defs.get("binding"))
            .expect("the schema defines a binding");

        let mut kinds: Vec<String> = binding
            .get("properties")
            .and_then(|properties| properties.get("kind"))
            .and_then(|kind| kind.get("enum"))
            .and_then(crate::json::Json::as_array)
            .expect("the kind enum")
            .iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect();
        kinds.sort();
        assert_eq!(
            kinds,
            expected(
                &BindingKind::ALL
                    .iter()
                    .map(BindingKind::as_str)
                    .collect::<Vec<_>>()
            ),
            "the schema's binding kinds and the reader's disagree"
        );

        let branches = binding
            .get("allOf")
            .and_then(crate::json::Json::as_array)
            .expect("one branch per kind");
        for kind in BindingKind::ALL {
            assert!(
                branches.iter().any(|branch| {
                    branch
                        .get("if")
                        .and_then(|guard| guard.get("properties"))
                        .and_then(|properties| properties.get("kind"))
                        .and_then(|held| held.get("const"))
                        .and_then(crate::json::Json::as_str)
                        == Some(kind.as_str())
                }),
                "the schema shapes no `values` for a {} binding",
                kind.as_str()
            );
        }
    }

    /// A node's members depend on its kind, so the schema states them as
    /// conditionals — and each branch must carry that kind's key set.
    #[test]
    fn the_schemas_node_branches_match_the_kinds_the_reader_knows() {
        use crate::decode::{CAGE_KEYS, COMPOSITE_KEYS, PART_KEYS, PHYSICS_KEYS};

        let schema = schema();
        let node = schema
            .get("$defs")
            .and_then(|defs| defs.get("node"))
            .expect("the schema defines a node");

        let mut kinds: Vec<String> = node
            .get("properties")
            .and_then(|properties| properties.get("kind"))
            .and_then(|kind| kind.get("enum"))
            .and_then(crate::json::Json::as_array)
            .expect("the kind enum")
            .iter()
            .filter_map(|value| value.as_str().map(str::to_owned))
            .collect();
        kinds.sort();
        assert_eq!(
            kinds,
            // Derived from the kinds the reader knows rather than from a
            // second list of tokens, so a kind added to the format cannot be
            // known to the reader and missing from the schema.
            expected(
                &NodeKind::ALL
                    .iter()
                    .map(|kind| kind.as_str())
                    .collect::<Vec<_>>(),
            ),
            "the schema's node kinds and the reader's disagree"
        );

        let branches = node
            .get("allOf")
            .and_then(crate::json::Json::as_array)
            .expect("one branch per kind");
        for (kind, keys) in [
            ("part", PART_KEYS),
            ("cage", CAGE_KEYS),
            ("composite", COMPOSITE_KEYS),
            ("physics", PHYSICS_KEYS),
        ] {
            let branch = branches
                .iter()
                .find(|branch| {
                    branch
                        .get("if")
                        .and_then(|guard| guard.get("properties"))
                        .and_then(|properties| properties.get("kind"))
                        .and_then(|held| held.get("const"))
                        .and_then(crate::json::Json::as_str)
                        == Some(kind)
                })
                .unwrap_or_else(|| panic!("the schema has no branch for {kind}"));
            let mut found: Vec<String> = branch
                .get("then")
                .and_then(|then| then.get("properties"))
                .and_then(crate::json::Json::as_object)
                .unwrap_or_else(|| panic!("{kind}'s branch states no properties"))
                .iter()
                .map(|(name, _)| name.clone())
                .collect();
            found.sort();
            assert_eq!(found, expected(keys), "{kind}'s members in the schema");
        }
    }

    /// Every rule has a row in the schema's boundary document, saying whether a
    /// schema can express it.
    ///
    /// That document is the whole point of committing a schema — a third party
    /// who runs it has to know what they have *not* checked — and a rule added
    /// to [`Rule`] with no row leaves them a silent gap.
    #[test]
    fn the_schema_boundary_document_accounts_for_every_rule() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("schema")
            .join("README.md");
        let boundary = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
        for rule in EVERY_RULE {
            assert!(
                boundary.contains(rule.as_str()),
                "{}'s side of the schema boundary is not stated in schema/README.md",
                rule.as_str()
            );
        }
    }

    /// Every variant of [`Rule`], for the test above.
    ///
    /// Written out rather than derived, so that adding a variant fails to
    /// compile the `match` below until it is added here too.
    const EVERY_RULE: &[Rule] = &[
        Rule::IdentifiersUnique,
        Rule::IdentifierWithinHighWaterMark,
        Rule::IdentifierZeroReserved,
        Rule::TreeAcyclic,
        Rule::ExactlyOneRoot,
        Rule::RootIsAKindThatContains,
        Rule::Containment,
        Rule::ReferenceResolves,
        Rule::KeypointsOrdered,
        Rule::KeypointWithinDeclaredRange,
        Rule::ExactlyOneNeutralKeypoint,
        Rule::OneCoordinatePerAxis,
        Rule::OneEntryPerAxis,
        Rule::ResponseCurvePointsOrdered,
        Rule::ResponseCurveAtLeastTwoPoints,
        Rule::AxisPolarityDeclared,
        Rule::EnumeratedValueKnown,
        Rule::UnmarkedData,
        Rule::ExtensionDeclaresVersion,
        Rule::ExtensionDeclaresName,
        Rule::AtMostOneBaseDriver,
        Rule::BindingValueCountAgreesWithStaleMark,
        Rule::NumbersFinite,
        Rule::KeyframesOrdered,
        Rule::KeyframeWithinDeclaredRange,
        Rule::BlendDurationWithinBounds,
        Rule::AtMostOneTrackPerParameter,
        Rule::EndBehaviourDeclared,
        Rule::InterpolationOpensASegment,
        Rule::TriggerEventsUnique,
        Rule::BezierSegmentCarriesControlPoints,
        Rule::BezierControlTimeInsideSegment,
        Rule::BezierControlValueFinite,
        Rule::PhysicsConstantWithinRange,
        Rule::CageResolutionAtLeastTwo,
        Rule::CageExtentPositive,
        Rule::CageBindingDeclaresItsGrid,
        Rule::CageBindingValuesMatchItsOwnGrid,
        Rule::ChainAtLeastTwoJoints,
        Rule::ChainLinkAboveFloor,
        Rule::BindingTargetKindAdmits,
        Rule::JointLengthPositive,
        Rule::JointLengthNotOnALastJoint,
        Rule::FieldOnAKindThatDrawsNothing,
        Rule::OpacityWithinRange,
        Rule::OpacityBindingValueWithinRange,
        Rule::MaskSourceIsAPart,
        Rule::MaskSourcesDistinct,
        Rule::NeverBothMaskAndMasks,
    ];

    /// [`EVERY_RULE`] really is every rule: the `match` is exhaustive, so a
    /// variant added to [`Rule`] stops this compiling until it is listed.
    #[test]
    fn every_rule_is_listed() {
        for rule in EVERY_RULE {
            // The arms are the point; the value is not.
            let _: &'static str = match rule {
                Rule::IdentifiersUnique => "",
                Rule::IdentifierWithinHighWaterMark => "",
                Rule::IdentifierZeroReserved => "",
                Rule::TreeAcyclic => "",
                Rule::ExactlyOneRoot => "",
                Rule::RootIsAKindThatContains => "",
                Rule::Containment => "",
                Rule::ReferenceResolves => "",
                Rule::KeypointsOrdered => "",
                Rule::KeypointWithinDeclaredRange => "",
                Rule::ExactlyOneNeutralKeypoint => "",
                Rule::OneCoordinatePerAxis => "",
                Rule::OneEntryPerAxis => "",
                Rule::ResponseCurvePointsOrdered => "",
                Rule::ResponseCurveAtLeastTwoPoints => "",
                Rule::AxisPolarityDeclared => "",
                Rule::EnumeratedValueKnown => "",
                Rule::UnmarkedData => "",
                Rule::ExtensionDeclaresVersion => "",
                Rule::ExtensionDeclaresName => "",
                Rule::AtMostOneBaseDriver => "",
                Rule::BindingValueCountAgreesWithStaleMark => "",
                Rule::NumbersFinite => "",
                Rule::KeyframesOrdered => "",
                Rule::KeyframeWithinDeclaredRange => "",
                Rule::BlendDurationWithinBounds => "",
                Rule::AtMostOneTrackPerParameter => "",
                Rule::EndBehaviourDeclared => "",
                Rule::InterpolationOpensASegment => "",
                Rule::TriggerEventsUnique => "",
                Rule::BezierSegmentCarriesControlPoints => "",
                Rule::BezierControlTimeInsideSegment => "",
                Rule::BezierControlValueFinite => "",
                Rule::PhysicsConstantWithinRange => "",
                Rule::CageResolutionAtLeastTwo => "",
                Rule::CageExtentPositive => "",
                Rule::CageBindingDeclaresItsGrid => "",
                Rule::CageBindingValuesMatchItsOwnGrid => "",
                Rule::ChainAtLeastTwoJoints => "",
                Rule::ChainLinkAboveFloor => "",
                Rule::BindingTargetKindAdmits => "",
                Rule::JointLengthPositive => "",
                Rule::JointLengthNotOnALastJoint => "",
                Rule::FieldOnAKindThatDrawsNothing => "",
                Rule::OpacityWithinRange => "",
                Rule::OpacityBindingValueWithinRange => "",
                Rule::MaskSourceIsAPart => "",
                Rule::MaskSourcesDistinct => "",
                Rule::NeverBothMaskAndMasks => "",
            };
        }
        let mut names: Vec<&str> = EVERY_RULE.iter().map(|rule| rule.as_str()).collect();
        names.sort_unstable();
        let listed = names.len();
        names.dedup();
        assert_eq!(listed, names.len(), "two rules share a name");
    }
}
