//! Load limits — the maxima the loader enforces on a file **before allocating**.
//!
//! A load limit is not a ceiling and not an authoring limit: it is a defence
//! against a corrupt or hostile file, generous against the `stress` workload, and
//! never a choice presented to the person rigging (`LIM-5`, `docs/vocabulary.md`).
//!
//! **They are declared here and nowhere else** (`LIM-1`), and every stored
//! collection and string the loader trusts has one (`LIM-8`).
//!
//! # Where the figures come from
//!
//! `LIM-4` fixes every limit at **four times the corresponding `stress`
//! dimension**, and those dimensions are committed in
//! `docs/requirements/platform.md`, *The reference puppet and the stress
//! puppet*. The table is what these are derived from, so most of these figures
//! are derived rather than chosen. [`Figure::basis`] says which kind of figure
//! each one is and [`Figure::note`] says how it was reached, so that
//! nothing here is a number without a reason behind it.
//!
//! # What is not a multiple of the workload
//!
//! Two bases exist because two figures are about something else. A
//! [`Basis::Memory`] figure stops a file exhausting memory; a [`Basis::Work`]
//! figure stops one taking minutes to install. Each says so in its own doc
//! comment, and each is deliberately not a multiple of a `stress` dimension —
//! which is how the keyframe limits came to carry a figure a one-minute
//! animation already exceeded.
//!
//! Two traps in that table, both stated in it:
//!
//! - its *Nodes* row counts tree entries **except physics**, so a node limit is
//!   four times the **sum** of the Nodes and Physics nodes rows;
//! - its *Bindings* row is marked **understated** — one Cubism keyform set
//!   carries three inochi2d bindings — so [`LimitKind::BindingCount`] is the
//!   derived figure most likely to need raising when a real rig meets it.
//!
//! # What is provisional, and what that means
//!
//! A [`Basis::Provisional`] figure is one the table carries **no measured row
//! for** — either no row at all, or a row declared provisionally, which is a
//! placeholder itself and so nothing to take four times. It is a placeholder
//! with a stated reason, not a measurement, and it is marked here and nowhere
//! else, so that landing the real figure is an edit to this table rather than a
//! hunt through the loader.
//!
//! `docs/wip/s2-format.md` named six such kinds. Walking [`LimitKind::ALL`]
//! against the table turns up more — a keypoint count, a response curve, an
//! entry name, a texture dimension and extension data have no dimension at all,
//! and the deformer rows have only provisional ones — and that gap is reported
//! there rather than papered over by deriving a figure from a row that is about
//! something else.

/// One size or count the loader refuses to trust.
///
/// A collection or a string added to the format is added here, which is what
/// bounds a kind added later on arrival rather than after someone notices
/// (`LIM-8`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LimitKind {
    /// Bytes actually decompressed out of **one archive entry**. Enforced
    /// against bytes produced, never against the entry's declared size, which is
    /// attacker-controlled (`LIM-3`).
    DecompressedPayloadBytes,
    /// Resident bytes across the whole load, successful or failed.
    TotalLoadMemory,
    /// Heap bytes the parsed JSON tree of **one entry** is allowed to occupy.
    ///
    /// Distinct from [`LimitKind::DecompressedPayloadBytes`], which bounds the
    /// *text*. A tree costs several times its text — every value is a 32-byte
    /// enum and every number is a separately allocated string — so a payload
    /// inside its own limit can still exceed the whole load's budget. Nothing
    /// downstream can refuse it, because every collection limit in `decode`
    /// runs after the tree exists.
    ParseTreeBytes,
    /// Entries in the archive.
    ArchiveEntries,
    /// Bytes in one archive entry's name.
    EntryNameBytes,
    /// Either dimension of one texture's authored or stored image.
    TextureDimension,
    /// Texture entities in one puppet.
    TextureCount,
    /// Vertices in one mesh.
    VertexCount,
    /// Triangles in one mesh.
    TriangleCount,
    /// Nodes in one puppet, physics nodes included — they are tree entries
    /// additional to the drawn ones (`LIM-4`).
    NodeCount,
    /// Depth of the node tree, counted through a physics chain like any other
    /// subtree.
    TreeDepth,
    /// Parameters in one puppet.
    ParameterCount,
    /// Axes on one parameter, and so also the length of every list the format
    /// states is *per axis of that parameter*: a physics node's
    /// `output_source` and `output_scale`, and a channel mapping's `channel`
    /// and `response_curve`.
    ///
    /// Bounding those four here rather than by the arity rule is the same
    /// division [`LimitKind::CoordinateCount`]'s note draws: this figure
    /// bounds an allocation sized from the file, before any parameter is
    /// resolved. It happens to equal the axis maximum because a parameter is
    /// one- or two-dimensional, which is a fact about the format rather than
    /// the rule being enforced here.
    AxisCount,
    /// Keypoints on one parameter.
    KeypointCount,
    /// Numbers in **one stored coordinate list**: a keypoint's `position`, a
    /// keyframe's `value`, a Bézier control point's `value`.
    ///
    /// **This is not the arity rule and must not be mistaken for it.** The
    /// arity rule — one coordinate per axis, `Rule::OneCoordinatePerAxis` —
    /// was settled on 2026-11-29 and lives in the validator, which reaches it
    /// only once a whole puppet is in memory and a parameter can be resolved.
    /// This figure bounds the allocation **before** that, where no axis count
    /// is known, so it cannot be the axis count and is deliberately far above
    /// it. Bounding these by [`LimitKind::AxisCount`] would move an arity
    /// decision into the reader, which is why it is a kind of its own.
    CoordinateCount,
    /// Bindings in one puppet.
    BindingCount,
    /// Animations in one puppet.
    AnimationCount,
    /// Tracks in one animation.
    TracksPerAnimation,
    /// Keyframes in one track.
    KeyframesPerTrack,
    /// Keyframes over the **whole puppet**, across every animation and every
    /// track.
    ///
    /// The per-item figures multiply — animations times tracks times keyframes
    /// permits hundreds of millions — so an aggregate is what actually bounds a
    /// load. Charged as a running total across the decode path rather than
    /// over a finished collection, so it bites before the decoded keyframes
    /// are allocated — which is what *before allocating* means for a count
    /// only a running total can reach (`LIM-2`).
    ///
    /// **It does not precede the parsed tree**, and nothing here could: the
    /// note on [`LimitKind::ParseTreeBytes`] states that every collection
    /// limit in `decode` runs after the tree exists, and that is why that
    /// budget exists at all. A file one keyframe over this limit therefore
    /// has to be read almost entirely before the count can exceed it, so the
    /// tree for the admitted keyframes is built either way. The figure is
    /// derived from what a keyframe costs *once parsed* — see `docs/format.md`
    /// *Load limits* — so this limit is bounded by the tree budget rather than
    /// being an escape from it.
    TotalKeyframeCount,
    /// Triggers on one animation.
    TriggersPerAnimation,
    /// Channel mappings in one puppet.
    ChannelMappingCount,
    /// Points in one response curve.
    ResponseCurvePoints,
    /// Joints in one chain deformer.
    ChainJointCount,
    /// Rows of grid points in one cage.
    CageRowCount,
    /// Columns of grid points in one cage.
    CageColumnCount,
    /// Grid points in one cage — **the product of its rows and its columns**.
    ///
    /// A kind of its own because two checked factors do not bound a
    /// multiplication, and the product is what gets sized from: a deformation
    /// binding on a cage stores one offset per grid point, and install derives
    /// one influence per point beneath per enclosing cage. An unchecked
    /// `rows * columns` in a sizing expression is the defect
    /// `scripts/allocation-bounded.sh` is being extended to catch
    /// (`docs/concerns/security.md`, *A product of two file-derived counts in a
    /// sizing expression has its own limit check*).
    ///
    /// It sits **below** the product of the two factor limits, or it would
    /// bound nothing they did not already bound — the same test
    /// [`LimitKind::TotalKeyframeCount`] carries.
    CageGridPointCount,
    /// Grid points across **every cage in the puppet**, summed.
    ///
    /// [`LimitKind::CageGridPointCount`]'s aggregate, standing to it as
    /// [`LimitKind::TotalKeyframeCount`] stands to
    /// [`LimitKind::KeyframesPerTrack`]: the per-item figures multiply, so
    /// [`LimitKind::NodeCount`] cages each at the per-cage maximum is 35 million
    /// points, and an aggregate is what actually bounds a load.
    ///
    /// **A cage's grid points are derived from its `rows` and `columns` rather
    /// than stored**, so no figure over what the file *contains* can see them: a
    /// hundred-odd bytes of JSON owns up to [`LimitKind::CageGridPointCount`]
    /// points, and the runtime materialises every one of them into its rest
    /// buffer with a deformation and a geometry buffer beside it. Neither is
    /// [`LimitKind::DerivedInfluenceBytes`], which counts what a point takes
    /// *from a deformer above it* — a flat tree of cages beneath a composite
    /// root has no deformer above anything and charges **zero** there and zero
    /// install work, both of those being charges over passes.
    ///
    /// **Checked at load and never at install**, for the reason
    /// [`LimitKind::InstallWork`] gives: install cannot fail
    /// ([`I4`](../../../docs/invariants.md)).
    ///
    /// Charged as a running total across the node walk rather than over a
    /// finished collection, which is what *before allocating* means for a count
    /// only a running total can reach (`LIM-2`) — the same shape
    /// [`LimitKind::TotalKeyframeCount`] takes, in `crate::decode`.
    TotalCageGridPointCount,
    /// Mask entries on **one node**.
    ///
    /// `masks` is a new stored collection at minor 3.2 — the shape that
    /// replaced a single `mask` reference — so it is sized from the file and
    /// needs a figure in front of it (`LIM-8`, `docs/concerns/security.md`).
    ///
    /// **It exists so that a rejection names the node.** The aggregate below is
    /// what decides whether a load can exhaust memory; this one is what turns
    /// *too many masks* into an identifier a rigger can go and look at
    /// (`LIM-10`, `docs/format.md`, *Load limits*).
    MaskCountPerNode,
    /// Mask entries across **every node in the puppet**, summed.
    ///
    /// [`LimitKind::MaskCountPerNode`]'s aggregate, standing to it as
    /// [`LimitKind::TotalCageGridPointCount`] stands to
    /// [`LimitKind::CageGridPointCount`]: a per-node figure multiplied by a
    /// node count permits a quantity no per-node limit describes, which is the
    /// shape that made [`LimitKind::TotalKeyframeCount`] necessary.
    ///
    /// Charged as a running total across the node walk, for the reason the two
    /// aggregates above are.
    TotalMaskCount,
    /// **Deformers on the path from the root to any one node**, counted through
    /// every entry of the stored tree and refused well below
    /// [`LimitKind::TreeDepth`].
    ///
    /// Nesting is what multiplies install work: a point beneath *n* deformers
    /// has its influence derived *n* times, so the depth is the multiplier in
    /// [`LimitKind::InstallWork`]'s first term and bounding it bounds the
    /// multiplier before the sum is taken (`docs/format.md`, *Load limits* —
    /// *the deformer nesting depth is limited alongside it*).
    ///
    /// A node of a kind this build does not recognise is **not** counted as a
    /// deformer. It may be one at the version that wrote it, but this build
    /// derives nothing for it, so counting it would charge work nobody does.
    /// Its children are walked through all the same — the entries are there and
    /// so are the deformers above them (`UNK-5`).
    DeformerNestingDepth,
    /// **Operations the install derivation performs over a whole puppet**,
    /// computed from stored counts before any derivation runs.
    ///
    /// The one limit about how long a load takes rather than what it holds. A
    /// file can be inside every byte figure above and still take minutes to
    /// install: nesting multiplies the derivation over points, and filling a
    /// **sparse two-dimensional parameter** solves a system cubic in its grid's
    /// rows plus columns. A load that never finishes is neither a load that
    /// failed nor one that succeeded, so
    /// [`I4`](../../../docs/invariants.md) does not bite and nothing reports a
    /// failure either (`docs/format.md`, *Load limits*;
    /// `docs/evaluation.md`, *Install derivation*).
    ///
    /// **It is not a memory limit.** A build that **keeps** what it derives —
    /// which is the whole point of deriving once — holds one entry per pass, and
    /// no work figure sees that. What the store holds is
    /// [`LimitKind::DerivedInfluenceBytes`], a figure of its own.
    ///
    /// **Checked at load and never at install**, because install cannot fail:
    /// there is no refusal path once it has started.
    ///
    /// What the charge counts is in `crate::install_work`, which is the one
    /// place the function lives.
    InstallWork,
    /// **Bytes of derived influence the install derivation would keep**, over
    /// the whole puppet, computed from stored counts before any of it runs.
    ///
    /// Influence is derived once at install and **kept** — that is what
    /// deriving once is for — so the store is one entry per point-pass and one
    /// more per node-pass, and neither is anything a file states. The quantity
    /// this bounds therefore appears in no byte figure above:
    /// [`LimitKind::ParseTreeBytes`] and [`LimitKind::TotalLoadMemory`] bound
    /// the load, and this store is allocated afterwards.
    ///
    /// **A cage amplifies, which is why this is a limit and not a budget.** A
    /// cage's grid points are derived from its `rows` and `columns`, so a
    /// hundred bytes of JSON owns up to [`LimitKind::CageGridPointCount`]
    /// points, each taking an entry under every deformer enclosing it. A file
    /// of a few kilobytes can reach hundreds of megabytes of resident derived
    /// influence, which is the decompression bomb's shape in a quantity no
    /// decompressed-byte figure can see.
    ///
    /// **Checked at load and never at install**, for the reason
    /// [`LimitKind::InstallWork`] gives: install cannot fail
    /// ([`I4`](../../../docs/invariants.md)).
    ///
    /// What the charge counts is in `crate::derived_influence`.
    DerivedInfluenceBytes,
    /// Bytes in any stored string.
    StringBytes,
    /// Namespaces carried under **one object's** `x` marker — how many distinct
    /// extensions have written data on it.
    ///
    /// Counts the namespaces; [`LimitKind::ExtensionDataBytes`] bounds what one
    /// of them carries. The two multiply and neither subsumes the other, which
    /// is why this is a kind of its own rather than a reading of that one.
    ExtensionNamespaceCount,
    /// Bytes of extension data carried on one object, under **one** namespace.
    ExtensionDataBytes,
}

impl LimitKind {
    /// Every limit the loader enforces. `LIM-1`'s *declared in one place* is this
    /// slice. Its *and every declared limit has a fixture just over it* half is
    /// checked by `tests/limits_completeness.rs`, which walks every kind and holds
    /// the ones still without a fixture in its `OWED` table; the fixtures
    /// themselves are not all written.
    pub const ALL: &'static [LimitKind] = &[
        LimitKind::DecompressedPayloadBytes,
        LimitKind::TotalLoadMemory,
        LimitKind::ParseTreeBytes,
        LimitKind::ArchiveEntries,
        LimitKind::EntryNameBytes,
        LimitKind::TextureDimension,
        LimitKind::TextureCount,
        LimitKind::VertexCount,
        LimitKind::TriangleCount,
        LimitKind::NodeCount,
        LimitKind::TreeDepth,
        LimitKind::ParameterCount,
        LimitKind::AxisCount,
        LimitKind::KeypointCount,
        LimitKind::CoordinateCount,
        LimitKind::BindingCount,
        LimitKind::AnimationCount,
        LimitKind::TracksPerAnimation,
        LimitKind::KeyframesPerTrack,
        LimitKind::TotalKeyframeCount,
        LimitKind::TriggersPerAnimation,
        LimitKind::ChannelMappingCount,
        LimitKind::ResponseCurvePoints,
        LimitKind::ChainJointCount,
        LimitKind::CageRowCount,
        LimitKind::CageColumnCount,
        LimitKind::CageGridPointCount,
        LimitKind::TotalCageGridPointCount,
        LimitKind::MaskCountPerNode,
        LimitKind::TotalMaskCount,
        LimitKind::DeformerNestingDepth,
        LimitKind::InstallWork,
        LimitKind::DerivedInfluenceBytes,
        LimitKind::StringBytes,
        LimitKind::ExtensionNamespaceCount,
        LimitKind::ExtensionDataBytes,
    ];

    /// The name a rejection uses for this kind, in `kebab-case`.
    pub fn as_str(self) -> &'static str {
        match self {
            LimitKind::DecompressedPayloadBytes => "decompressed-payload-bytes",
            LimitKind::TotalLoadMemory => "total-load-memory",
            LimitKind::ParseTreeBytes => "parse-tree-bytes",
            LimitKind::ArchiveEntries => "archive-entries",
            LimitKind::EntryNameBytes => "entry-name-bytes",
            LimitKind::TextureDimension => "texture-dimension",
            LimitKind::TextureCount => "texture-count",
            LimitKind::VertexCount => "vertex-count",
            LimitKind::TriangleCount => "triangle-count",
            LimitKind::NodeCount => "node-count",
            LimitKind::TreeDepth => "tree-depth",
            LimitKind::ParameterCount => "parameter-count",
            LimitKind::AxisCount => "axis-count",
            LimitKind::KeypointCount => "keypoint-count",
            LimitKind::CoordinateCount => "coordinate-count",
            LimitKind::BindingCount => "binding-count",
            LimitKind::AnimationCount => "animation-count",
            LimitKind::TracksPerAnimation => "tracks-per-animation",
            LimitKind::KeyframesPerTrack => "keyframes-per-track",
            LimitKind::TotalKeyframeCount => "total-keyframe-count",
            LimitKind::TriggersPerAnimation => "triggers-per-animation",
            LimitKind::ChannelMappingCount => "channel-mapping-count",
            LimitKind::ResponseCurvePoints => "response-curve-points",
            LimitKind::ChainJointCount => "chain-joint-count",
            LimitKind::CageRowCount => "cage-row-count",
            LimitKind::CageColumnCount => "cage-column-count",
            LimitKind::CageGridPointCount => "cage-grid-point-count",
            LimitKind::TotalCageGridPointCount => "total-cage-grid-point-count",
            LimitKind::MaskCountPerNode => "mask-count-per-node",
            LimitKind::TotalMaskCount => "total-mask-count",
            LimitKind::DeformerNestingDepth => "deformer-nesting-depth",
            LimitKind::InstallWork => "install-work",
            LimitKind::DerivedInfluenceBytes => "derived-influence-bytes",
            LimitKind::StringBytes => "string-bytes",
            LimitKind::ExtensionNamespaceCount => "extension-namespace-count",
            LimitKind::ExtensionDataBytes => "extension-data-bytes",
        }
    }
}

/// How a figure was arrived at.
///
/// Carried per row so that the provisional ones are visible here and nowhere
/// else, and so that landing a measurement is an edit to [`FIGURES`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    /// Four times a committed `stress` dimension, which is what `LIM-4` fixes
    /// every limit at.
    Stress,
    /// Derived from another limit or from the format's own shape, because the
    /// format bounds this kind by something already bounded here.
    Derived,
    /// **No `stress` dimension exists for this kind.** A placeholder with a
    /// stated reason, to be replaced by a measurement.
    Provisional,
    /// **Set from memory safety, not from what an author would write.**
    ///
    /// The distinction `docs/requirements/puppet.md` draws between a *limit*
    /// and a *budget*: a budget describes the workload the frame targets are
    /// measured against, a limit only stops a file from exhausting memory. A
    /// figure on this basis is deliberately far above any authored puppet, and
    /// raising it is a memory argument rather than a workload one.
    ///
    /// Not `Provisional`: nothing is missing and no measurement would replace
    /// it. Not `Stress`: a multiple of the workload would be the wrong
    /// quantity, and is how this kind came to carry a figure a one-minute
    /// animation already exceeded.
    Memory,
    /// **Set from how long a load may take, not from what it may hold.**
    ///
    /// [`Basis::Memory`]'s sibling, for the second shape `docs/format.md`
    /// *Load limits* names: a file inside every byte figure that still takes
    /// minutes to install. The quantity is an **operation count** — what the
    /// install derivation performs — and the figure is what a person waiting
    /// on a stream will sit through, which is a human-factors argument rather
    /// than a memory one. Raising it is that argument again.
    ///
    /// Not `Provisional`: nothing is missing and no measurement of a *workload*
    /// would replace it, because the worst case is a shape no workload carries
    /// — a sparse two-dimensional parameter whose keypoints lie on a diagonal.
    /// Not `Stress`: install work is cubic in a figure **derived** from stored
    /// keypoints, a grid's rows plus columns, and no `stress` dimension carries
    /// that figure, so a multiple of the workload would be a multiple of the
    /// wrong quantity.
    ///
    /// Charged units — stating this in bytes the way [`LimitKind::ParseTreeBytes`]
    /// does — were considered and rejected: a byte figure standing for an
    /// operation count is one the next reader has to decode before they can
    /// judge it.
    Work,
}

/// One kind's stated figure, or its absence.
#[derive(Clone, Copy, Debug)]
pub struct Figure {
    /// The kind this row declares.
    pub kind: LimitKind,
    /// The maximum enforced. `None` is a defect rather than *no limit* — see
    /// [`declared_limit`].
    pub limit: Option<u64>,
    /// Whether the figure is derived or provisional.
    pub basis: Basis,
    /// How it was reached, in one line, so the next reader can re-derive it.
    pub note: &'static str,
}

/// Four times a `stress` dimension, which is the multiple `LIM-4` fixes.
const fn stress(dimension: u64) -> Option<u64> {
    Some(4 * dimension)
}

/// Bytes one **point-pass** holds in the derived influence store: one point's
/// influence under one deformer enclosing it.
///
/// A cage's entry is a cell and a pair of bilinear coordinates and a chain's is
/// a link and a fraction of it, so the two kinds differ — this is the **wider**
/// of them, charged for both. Over-charging a chain by the difference is safe;
/// under-charging is the hole the limit exists to close
/// (`docs/evaluation.md`, *Install derivation*).
///
/// **The store is the runtime's and this figure describes it from outside.**
/// `rigel-format` installs nothing and cannot see `rigel_runtime::influence`,
/// so the contract is asserted from the other side: a test there fails if an
/// entry of either kind outgrows this figure. Raising it there without raising
/// it here would leave this limit measuring a store that no longer exists.
pub const DERIVED_INFLUENCE_ENTRY_BYTES: u64 = 20;

/// Bytes one **node-pass** holds beyond its origin's entry: the bookkeeping
/// the store keeps per node per enclosing deformer.
///
/// A node beneath a deformer costs a record locating its run of entries and a
/// record locating its own origin's. Both are per node-pass rather than per
/// point-pass, so they are charged separately and the charge over-states a
/// node that owns no points — which has only the second.
///
/// Asserted from `rigel-runtime` like [`DERIVED_INFLUENCE_ENTRY_BYTES`].
pub const DERIVED_INFLUENCE_NODE_PASS_BYTES: u64 = 64;

/// Bytes one **point** costs resident once a puppet is installed, across every
/// buffer the runtime holds one in.
///
/// Today that is three: the rest buffer the install materialises a cage's grid
/// into, and the deformation and geometry buffers the pose keeps beside it,
/// each a pair of `f32`. A cage's points are the ones that matter, because they
/// are the only ones **derived** rather than stored — a mesh's vertices are
/// text in the file and the payload and parse-tree figures see them coming.
///
/// [`LimitKind::TotalCageGridPointCount`] is stated in points rather than in
/// bytes, as [`LimitKind::TotalKeyframeCount`] is, because points are what a
/// file's counts multiply out to; this figure is what turns that count into the
/// memory argument the limit was set by. **A fourth buffer makes the figure
/// wrong without making the limit fail**, which is what the assertion in
/// `rigel_runtime::pose` is for — `rigel-format` depends on nothing in that
/// crate and must not, so the figure lives here and the contract is checked
/// from the other side, as [`DERIVED_INFLUENCE_ENTRY_BYTES`]'s is.
pub const CAGE_GRID_POINT_RESIDENT_BYTES: u64 = 24;

/// The one place every load limit is declared (`LIM-1`).
///
/// One row per [`LimitKind`], each saying what it enforces and how that figure
/// was reached. The `stress` dimensions are
/// `docs/requirements/platform.md`'s, *The reference puppet and the stress
/// puppet*.
pub const FIGURES: &[Figure] = &[
    Figure {
        kind: LimitKind::DecompressedPayloadBytes,
        limit: Some(64 * 1024 * 1024),
        basis: Basis::Provisional,
        note: "no dimension: the table's artwork rows are totals over a puppet, not \
               the size of one entry, and it calls them its least trustworthy. 64 MiB \
               is far above any single stress-scale PNG and far below the quarter of \
               a gigabyte rigged:decompression-bomb produces",
    },
    Figure {
        kind: LimitKind::TotalLoadMemory,
        limit: Some(1024 * 1024 * 1024),
        basis: Basis::Provisional,
        note: "no dimension: half the 2 GB resident budget platform.md gives the \
               editor with a reference puppet and its source artwork open, so a file \
               needing more than this could not be held open anyway",
    },
    Figure {
        kind: LimitKind::ParseTreeBytes,
        limit: Some(256 * 1024 * 1024),
        basis: Basis::Provisional,
        note: "no dimension: a quarter of TotalLoadMemory, which leaves room for the                payload text and the decoded puppet beside the tree. Far above any                stress-scale puppet.json, whose tree is tens of megabytes, and far                below the 1.9 GiB a 63 KB archive of tiny array elements reached                before this limit existed",
    },
    Figure {
        kind: LimitKind::ArchiveEntries,
        limit: Some(4 * 300 + 2),
        basis: Basis::Derived,
        note: "the format defines one entry per texture plus rigel2d.json and \
               puppet.json, so this is the texture-count limit and two",
    },
    Figure {
        kind: LimitKind::EntryNameBytes,
        limit: Some(255),
        basis: Basis::Provisional,
        note: "no dimension: the longest name the format defines is \
               textures/<20 digits>.png, which is 33 bytes. 255 is the conventional \
               path-component maximum and is generous against that",
    },
    Figure {
        kind: LimitKind::TextureDimension,
        limit: Some(16384),
        basis: Basis::Provisional,
        note: "no dimension: the table gives source artwork as megapixels over a \
               whole puppet and calls those rows its least trustworthy. 16384 is the \
               largest dimension mainstream hardware samples, so a texture past it \
               could not be drawn whatever the limit said",
    },
    Figure {
        kind: LimitKind::TextureCount,
        limit: stress(300),
        basis: Basis::Stress,
        note: "the Parts row: a part references one texture, so distinct textures \
               cannot outnumber parts in any puppet a rigger authored",
    },
    Figure {
        kind: LimitKind::VertexCount,
        limit: stress(9_600),
        basis: Basis::Stress,
        note: "the Vertices row, which counts a whole puppet — one mesh cannot \
               exceed it",
    },
    Figure {
        kind: LimitKind::TriangleCount,
        limit: stress(14_100),
        basis: Basis::Stress,
        note: "the Triangles row, which counts a whole puppet — one mesh cannot \
               exceed it",
    },
    Figure {
        kind: LimitKind::NodeCount,
        limit: stress(500 + 40),
        basis: Basis::Stress,
        note: "the Nodes row plus the Physics nodes row. The first excludes \
               physics and the table says so: a limit derived from it alone is too \
               small by every physics node in the puppet",
    },
    Figure {
        kind: LimitKind::TreeDepth,
        limit: Some(256),
        basis: Basis::Provisional,
        note: "no dimension: the table counts tree entries, never how deep they \
               nest. 256 is far past any authored rig and far below what would \
               cost a recursive walk its stack",
    },
    Figure {
        kind: LimitKind::ParameterCount,
        limit: stress(150),
        basis: Basis::Stress,
        note: "the Parameters row",
    },
    Figure {
        kind: LimitKind::AxisCount,
        limit: Some(2),
        basis: Basis::Derived,
        note: "docs/vocabulary.md defines a parameter as a one- or two-dimensional                axis, which governs. Not a provisional figure to be measured later:                a third axis is not a large parameter, it is not a parameter",
    },
    Figure {
        kind: LimitKind::KeypointCount,
        limit: Some(256),
        basis: Basis::Provisional,
        note: "no dimension: the table counts parameters, never keypoints along \
               one. 256 positions on one axis is far past any authored rig",
    },
    Figure {
        kind: LimitKind::CoordinateCount,
        limit: Some(1024),
        basis: Basis::Provisional,
        note: "no dimension: the table counts keypoints and keyframes, never the \
               numbers inside one. Deliberately far above the arity rule — a \
               parameter is one- or two-dimensional, so one coordinate per axis \
               is at most AxisCount, and 1024 is three orders of magnitude clear \
               of it. The two are enforced at different moments and cannot be \
               merged: this bounds an allocation sized from the file, before any \
               parameter is resolved, while the arity rule needs a whole puppet \
               in memory. It must match PROVISIONAL_COORDINATE_COUNT in \
               crates/rigel-fixtures, or rigged:coordinates-over-limit is just \
               over nothing",
    },
    Figure {
        kind: LimitKind::BindingCount,
        limit: stress(780),
        basis: Basis::Stress,
        note: "the Bindings row, which the table marks UNDERSTATED — the corpus \
               undercounts the Cubism half, so this is the derived figure most \
               likely to need raising",
    },
    Figure {
        kind: LimitKind::AnimationCount,
        limit: stress(32),
        basis: Basis::Stress,
        note: "the Animations row",
    },
    Figure {
        kind: LimitKind::TracksPerAnimation,
        limit: Some(600),
        basis: Basis::Derived,
        note: "an animation carries at most one track per parameter (VAL-27), so the \
               parameter limit bounds this one and the derivation is exact. The \
               dimension was measured on 2026-11-28 \
               (docs/research/2026-11-28-animation-dimensions.md) at 150 for stress, \
               and four times that is 600 — the same figure, so the derived bound \
               and the multiple of a workload agree",
    },
    Figure {
        kind: LimitKind::KeyframesPerTrack,
        limit: Some(65536),
        basis: Basis::Memory,
        note: "set from memory rather than from authoring, which is why it is far \
               above the measured corpus. One keyframe per frame is ordinary for \
               script-generated motion and reaches 65536 at about eighteen minutes \
               at 60fps, so a one-minute animation at 60fps is nowhere near it. \
               docs/format.md, *Load limits*",
    },
    Figure {
        kind: LimitKind::TotalKeyframeCount,
        limit: Some(262_144),
        basis: Basis::Memory,
        note: "the aggregate keyframe figure, over the whole puppet. Set from \
               memory and not from the workload: the per-item limits multiply to \
               hundreds of millions, and this is what decides whether a load can \
               exhaust memory. A keyframe costs some 458 bytes in the parse tree \
               against 24 resident, so ParseTreeBytes admits about 586,000 and is \
               the real ceiling; this sits below it with more than double the \
               margin, because the per-keyframe charge is an estimate that may be \
               retuned. docs/format.md, *Load limits*",
    },
    Figure {
        kind: LimitKind::TriggersPerAnimation,
        limit: Some(64),
        basis: Basis::Provisional,
        note: "no dimension: the table counts animations, never the scene events \
               one waits for. An animation waits on a handful of triggers and no \
               stress dimension will ever count them, so 64 is far past any \
               authored rig. It must match PROVISIONAL_TRIGGERS_PER_ANIMATION in \
               crates/rigel-fixtures, or rigged:triggers-over-limit is just over \
               nothing",
    },
    Figure {
        kind: LimitKind::ChannelMappingCount,
        limit: stress(150),
        basis: Basis::Derived,
        note: "the parameter limit: a parameter carries at most one base driver, so \
               mappings cannot outnumber parameters",
    },
    Figure {
        kind: LimitKind::ResponseCurvePoints,
        limit: Some(256),
        basis: Basis::Provisional,
        note: "no dimension: the table has no response-curve row. 256 points of \
               authored shaping on one channel is far past any rig",
    },
    Figure {
        kind: LimitKind::ChainJointCount,
        limit: Some(256),
        basis: Basis::Provisional,
        note: "no dimension that is a measurement: the table's Joints per chain \
               row was added provisionally and nothing has counted a chain's \
               joints, so there is no measured figure to take four times. 256 \
               joints along one strand is far past any rig",
    },
    Figure {
        kind: LimitKind::CageRowCount,
        limit: Some(256),
        basis: Basis::Provisional,
        note: "no dimension that is a measurement: the table's Cage resolution \
               row was added provisionally and nothing has measured what a \
               rigger builds a region cage at, so there is no measured figure \
               to take four times. 256 rows across one region of art is far \
               past any rig — a cage is a coarse frame over several parts, not \
               a mesh. It must match PROVISIONAL_CAGE_ROWS in \
               crates/rigel-fixtures, or rigged:cage-rows-over-limit is just over \
               nothing",
    },
    Figure {
        kind: LimitKind::CageColumnCount,
        limit: Some(256),
        basis: Basis::Provisional,
        note: "no dimension that is a measurement: the same figure as \
               CageRowCount, and for the same reason — the two axes of a cage's \
               grid are the same quantity and nothing distinguishes them. It \
               must match \
               PROVISIONAL_CAGE_COLUMNS in crates/rigel-fixtures, or \
               rigged:cage-columns-over-limit is just over nothing",
    },
    Figure {
        kind: LimitKind::CageGridPointCount,
        limit: Some(16_384),
        basis: Basis::Derived,
        note: "the product of a cage's rows and columns, which is what gets \
               sized from — a deformation binding stores one offset per grid \
               point. Below the 65536 the two factor limits permit together, \
               deliberately: an aggregate at the product bounds nothing the \
               factors did not. 16384 points is a 128-square grid over one \
               region of art and far past any rig, and it stays under \
               VertexCount so a cage binding's offsets meet this limit first. \
               It must match PROVISIONAL_CAGE_GRID_POINTS in \
               crates/rigel-fixtures, or rigged:cage-grid-over-limit is just \
               over nothing",
    },
    Figure {
        kind: LimitKind::TotalCageGridPointCount,
        limit: Some(1024 * 1024),
        basis: Basis::Memory,
        note: "set from memory and not from the workload, and from the player's \
               budget rather than from any count a file states. A cage's grid \
               points are derived from its rows and columns rather than stored, \
               so no figure over what a file contains reaches them: the runtime \
               materialises every one into its rest buffer and the pose keeps a \
               deformation and a geometry buffer beside it, which is \
               CAGE_GRID_POINT_RESIDENT_BYTES a point. 2^20 points is 25 MB \
               across the three, or 34 MB while the rest buffer's growing vector \
               holds twice its length -- under a twentieth of \
               docs/requirements/platform.md's 700 MB resident budget for the \
               player, on a machine where RAM and GPU memory are one pool and \
               the stress workload already spends 300 MB of it on textures. The \
               stress workload carries 6,720 cage grid points and the reference \
               1,328 -- measured on 2026-12-01 by summing rows times columns \
               over the generated declarations -- so this is some 156 times \
               stress, and a cage is a coarse frame over a region rather than a \
               mesh, so no authored rig comes near it. What it closes: a flat \
               fan of cages, each at CageGridPointCount, reaches tens of millions \
               of points from a file of a few kilobytes, charging zero install \
               work and zero derived influence because both of those are charges \
               over passes and a flat tree has none. A fourth per-point buffer moves what this figure buys without \
               moving the figure, which is what the runtime's own assertion \
               against CAGE_GRID_POINT_RESIDENT_BYTES is there to catch. It must \
               match TOTAL_CAGE_GRID_POINT_LIMIT in crates/rigel-fixtures, or \
               cage-grid-points-over-aggregate is just over nothing",
    },
    Figure {
        kind: LimitKind::MaskCountPerNode,
        limit: stress(80),
        basis: Basis::Stress,
        note: "the Masks and composites row, which platform.md states as mask \
               references over a whole puppet. No row counts masks per node and \
               none is likely to -- a rigger unions two or three -- so the \
               puppet-wide figure is what this takes four times, which makes it \
               deliberately generous: a node may carry as many masks as four \
               stress puppets hold between them. A tighter figure derived from \
               one mask per part, which is how the stress corpus is shaped, \
               would be an authoring limit wearing a load limit's clothes. **It \
               equals the aggregate below on purpose**: this figure is a naming \
               device rather than a tighter bound, so that too many masks on one \
               node is refused with that node's identifier rather than with a \
               whole-puppet total, and a node past it is past the aggregate as \
               well. Do not close the equality as though it were an oversight. \
               It must match PROVISIONAL_MASKS_PER_NODE in crates/rigel-fixtures, \
               or rigged:masks-over-node-limit is just over nothing",
    },
    Figure {
        kind: LimitKind::TotalMaskCount,
        limit: stress(80),
        basis: Basis::Stress,
        note: "the same Masks and composites row, read in the unit it is stated \
               in: this is the aggregate and the row is a whole-puppet count, so \
               four times it is the figure LIM-4 fixes. It equals the per-node \
               row above and bounds something different -- the per-node figure \
               multiplied by NodeCount permits 691,200 mask references, which is \
               the quantity no per-node limit describes and the shape that made \
               TotalKeyframeCount necessary",
    },
    Figure {
        kind: LimitKind::DeformerNestingDepth,
        limit: Some(16),
        basis: Basis::Provisional,
        note: "no dimension that is a measurement: the table's Deformer nesting \
               depth row was added provisionally and nothing has measured how \
               deep a rig nests them, so there is no measured figure to take \
               four times — WORK-9 is what lands one, and LIM-4 then fixes this \
               at four times it. The provisional stress figure is 4, which this \
               already is four times, so a measurement landing there moves \
               nothing. A rig nests a cage over a region and a chain beneath it \
               — two or three — so 16 is far past any authored rig and sixteen \
               times below TreeDepth, which is what *well below* asks for. It \
               must match PROVISIONAL_DEFORMER_NESTING in \
               crates/rigel-fixtures, or deformer-nesting-over-limit is just \
               over nothing",
    },
    Figure {
        kind: LimitKind::InstallWork,
        limit: Some(16_777_216),
        basis: Basis::Work,
        note: "set from how long an install may take and not from what it holds -- \
               what it holds is DerivedInfluenceBytes, which this figure used to \
               stand in for transitively and no longer has to. \
               See docs/evaluation.md, *Install derivation*. \
               2^24 operations, where an operation is one point's influence \
               derived under one deformer, one link projection of a chain's \
               per-point arc search, or one step of a sparse parameter's fill \
               solve — each tens of nanoseconds, so the figure is well \
               under a second of work on the reference machine and far short of \
               the minutes docs/concerns/performance.md records. **An operation \
               is a unit of work and not a unit of file content**, which is why \
               a pass under a chain is charged by that chain's joints and a \
               back-substitution by the components it solves for: charging \
               either per entity would make one charged operation buy hundreds, \
               and the figure's wall clock would be a fiction. The stress \
               workload charges two orders of magnitude less — measured \
               by generating that declaration and summing the same terms over \
               the file — so this is generous against it the way LIM-4 asks, \
               without being a multiple of it. It is exactly 256 cubed, so a parameter whose grid is 256 \
               rows plus columns sits exactly on it and one coordinate more is \
               over — which is what makes a just-over fixture expressible at \
               all for a cubic quantity. It must match INSTALL_WORK_LIMIT in \
               crates/rigel-fixtures, or install-work-worst-case:over is just \
               over nothing",
    },
    Figure {
        kind: LimitKind::DerivedInfluenceBytes,
        limit: Some(64 * 1024 * 1024),
        basis: Basis::Memory,
        note: "set from memory and not from the workload, and from the player's \
               budget rather than from any count a file states. The stress \
               workload derives 441,320 bytes of influence and the reference \
               153,400 -- measured on 2026-12-01 by charging this function over \
               the generated declarations -- so 64 MiB is some 150 times stress \
               and no authored rig comes near it. The \
               ceiling it sits under is docs/requirements/platform.md's 700 MB \
               resident for the player, on a machine where RAM and GPU memory \
               are one pool and the stress workload already spends 300 MB of it \
               on textures. 64 MiB is under a tenth of that budget, and still \
               under a fifth of it if the store's growing vectors hold twice \
               their length, which a doubling allocator permits. Without this \
               figure the only thing bounding the store was InstallWork, \
               transitively, at 2^24 point-passes -- some 335 MB of kept \
               influence, which is half the player's whole budget reachable \
               from a few kilobytes of JSON, because a cage's grid points are \
               derived from its rows and columns rather than stored. It must \
               match DERIVED_INFLUENCE_LIMIT in crates/rigel-fixtures, or \
               derived-influence-over-limit is just over nothing",
    },
    Figure {
        kind: LimitKind::StringBytes,
        limit: Some(4096),
        basis: Basis::Provisional,
        note: "no dimension: the table counts entities, never the length of a name. \
               The longest string the format defines is a content hash; 4096 bytes \
               is generous against every name a person types",
    },
    Figure {
        kind: LimitKind::ExtensionNamespaceCount,
        limit: Some(128),
        basis: Basis::Provisional,
        note: "no dimension: the table counts entities, never how many extensions \
               write on one of them, and it never will — extension data is by \
               definition not something that table measured. An object carries \
               data for a handful of extensions, so 128 is far past any file a \
               real toolchain produces. Not 64, which is TriggersPerAnimation's: \
               the acceptance suite finds that figure's row by the figure, so two \
               rows sharing it make the limit it pins ambiguous. It neither \
               subsumes ExtensionDataBytes nor is subsumed by it — that figure \
               bounds what one namespace carries here, this one bounds how many \
               namespaces there are, and the two multiply. Their product is above \
               DecompressedPayloadBytes, which is what bounds the total; what \
               these two bound is the reservation taken before the structure is \
               walked, which no byte ceiling reaches in time",
    },
    Figure {
        kind: LimitKind::ExtensionDataBytes,
        limit: Some(1024 * 1024),
        basis: Basis::Provisional,
        note: "no dimension: extension data is by definition not something this \
               table measured. 1 MiB under one namespace on one object is \
               generous for structured values and well short of a payload \
               smuggled through the marker. How many namespaces an object may \
               carry is ExtensionNamespaceCount, not this",
    },
];

/// The figure enforced for this kind.
///
/// `None` means no figure has been stated, which is a defect rather than *no
/// limit*: a size the loader trusts with nothing bounding it is the evasion load
/// limits exist to close (`LIM-1`, `LIM-8`). The loader therefore **refuses** a
/// file rather than treating an absent figure as unlimited.
pub fn declared_limit(kind: LimitKind) -> Option<u64> {
    FIGURES
        .iter()
        .find(|figure| figure.kind == kind)
        .and_then(|figure| figure.limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind the loader trusts has a row, so a kind added to the format
    /// arrives needing a figure rather than silently having none.
    #[test]
    fn every_kind_has_a_row() {
        for kind in LimitKind::ALL {
            let rows = FIGURES.iter().filter(|f| f.kind == *kind).count();
            assert_eq!(rows, 1, "{kind:?} has {rows} rows in FIGURES");
        }
        assert_eq!(
            FIGURES.len(),
            LimitKind::ALL.len(),
            "FIGURES carries a row for every kind and no others"
        );
    }

    /// A figure, once stated, must be usable: zero is not a limit, it is a
    /// refusal of every file.
    #[test]
    fn a_stated_figure_is_usable() {
        for figure in FIGURES {
            if let Some(limit) = figure.limit {
                assert!(limit > 0, "{:?}'s limit must be usable", figure.kind);
            }
        }
    }

    #[test]
    fn the_lookup_goes_through_the_table() {
        for figure in FIGURES {
            assert_eq!(declared_limit(figure.kind), figure.limit);
        }
    }

    /// `LIM-1` in its assertable half: every kind resolves to a figure. A
    /// kind added with no figure fails here before it fails in the acceptance
    /// suite.
    #[test]
    fn every_kind_resolves_to_a_figure() {
        for kind in LimitKind::ALL {
            assert!(
                declared_limit(*kind).is_some(),
                "{kind:?} is trusted by the loader and has no figure"
            );
        }
    }

    /// Every row says how it was reached, and a provisional one says so in the
    /// one place `docs/wip/s2-format.md` asks for it to be marked.
    #[test]
    fn every_row_states_its_basis() {
        for figure in FIGURES {
            assert!(!figure.note.is_empty(), "{:?} has no note", figure.kind);
            if figure.basis == Basis::Provisional {
                assert!(
                    figure.note.contains("no dimension"),
                    "{:?} is provisional and must say which dimension is missing",
                    figure.kind
                );
            }
            if figure.basis == Basis::Memory {
                assert!(
                    figure.note.contains("memory"),
                    "{:?} is set from memory and must say so, because the figure \
                     looks arbitrary beside a workload-derived one",
                    figure.kind
                );
            }
            if figure.basis == Basis::Work {
                assert!(
                    figure.note.contains("operation"),
                    "{:?} is set from bounded work and must say what one \
                     operation is, or the figure is a number in units nobody \
                     can re-derive",
                    figure.kind
                );
            }
        }
    }

    /// `docs/format.md` *Load limits*: the deformer nesting depth is limited
    /// **well below** `TreeDepth`.
    ///
    /// Not merely below. A nesting cap equal to the tree's depth bounds the
    /// install multiplier at the same figure a stack walk is sized for, which
    /// is two orders of magnitude more deformers than any rig has.
    #[test]
    fn deformer_nesting_is_limited_well_below_the_tree_depth() {
        let nesting = declared_limit(LimitKind::DeformerNestingDepth).expect("a figure");
        let tree = declared_limit(LimitKind::TreeDepth).expect("a figure");
        assert!(
            nesting * 8 <= tree,
            "deformer nesting is capped at {nesting} against a tree depth of \
             {tree}, which is not *well below* it"
        );
        assert!(nesting >= 2, "a deformer must be allowed to nest at all");
    }

    /// The install-work figure is a perfect cube, so that a just-over fixture
    /// exists at all.
    ///
    /// The dominant term is cubic in a parameter grid's rows plus columns, and
    /// that term moves in jumps. A figure between two cubes is one no fixture
    /// can sit *just* over: the nearest file above it is the next cube, which
    /// may be half as much again. `install-work-worst-case` and its `:over`
    /// sibling differ by one keypoint only because this figure is 256 cubed.
    #[test]
    fn the_install_work_figure_is_a_cube() {
        let figure = declared_limit(LimitKind::InstallWork).expect("a figure");
        let root = (figure as f64).cbrt().round() as u64;
        assert_eq!(root * root * root, figure, "{figure} is not a cube");
    }

    /// The derived-influence figure binds tighter than the install-work figure
    /// already did transitively, or it bounds nothing that was not bounded.
    ///
    /// The assertion [`LimitKind::TotalKeyframeCount`] carries against the
    /// per-item limits it aggregates, applied to the one quantity two limits
    /// reach from different directions. A point-pass under a cage is one
    /// operation *and* one entry, so the work figure already caps the store at
    /// its own figure times an entry; a memory figure at or above that product
    /// would leave every file install-work admits inside it and refuse nothing.
    #[test]
    fn the_influence_store_is_bounded_below_what_the_work_figure_already_reached() {
        let store = declared_limit(LimitKind::DerivedInfluenceBytes).expect("a figure");
        let transitive = declared_limit(LimitKind::InstallWork).expect("a figure")
            * DERIVED_INFLUENCE_ENTRY_BYTES;
        assert!(
            store < transitive,
            "install work already held the store under {transitive} bytes and \
             this figure is {store}, which bounds nothing it did not"
        );
    }

    /// `LIM-4` fixes a derived limit at four times a `stress` dimension, and
    /// the two traps in that table are the ones a reader of it misses. Asserted
    /// against the figures written out here, so that editing one without the
    /// other fails.
    #[test]
    fn the_stress_derivations_are_four_times_the_committed_dimensions() {
        assert_eq!(
            declared_limit(LimitKind::NodeCount),
            Some(4 * (500 + 40)),
            "the Nodes row excludes physics, so a node limit uses the sum"
        );
        assert_eq!(declared_limit(LimitKind::ParameterCount), Some(4 * 150));
        assert_eq!(declared_limit(LimitKind::BindingCount), Some(4 * 780));
        assert_eq!(declared_limit(LimitKind::AnimationCount), Some(4 * 32));
        assert_eq!(declared_limit(LimitKind::VertexCount), Some(4 * 9_600));
        assert_eq!(declared_limit(LimitKind::TriangleCount), Some(4 * 14_100));
        assert_eq!(declared_limit(LimitKind::TextureCount), Some(4 * 300));
    }

    /// The decompression limit has to sit below what the catalogued bomb
    /// produces, or `rigged:decompression-bomb` expands to a quarter of a
    /// gigabyte before anything refuses it.
    #[test]
    fn the_payload_limit_refuses_the_catalogued_bomb() {
        let limit = declared_limit(LimitKind::DecompressedPayloadBytes).expect("a figure");
        assert!(
            limit < 256 * 1024 * 1024,
            "the bomb expands to 256 MiB and must exceed this limit"
        );
        assert!(
            declared_limit(LimitKind::TotalLoadMemory).expect("a figure") >= limit,
            "the whole load may hold at least one entry's worth"
        );
    }

    /// A cage's grid-point limit binds tighter than its two factor limits
    /// together, or it bounds nothing they did not already bound.
    ///
    /// The assertion [`LimitKind::TotalKeyframeCount`] carries against its own
    /// per-item limits, applied to the one other product the format declares.
    /// A figure raised to `rows * columns` would leave both factor checks green
    /// and make the product check decorative.
    #[test]
    fn the_cage_grid_limit_binds_tighter_than_its_two_factors() {
        let rows = declared_limit(LimitKind::CageRowCount).expect("a figure");
        let columns = declared_limit(LimitKind::CageColumnCount).expect("a figure");
        let points = declared_limit(LimitKind::CageGridPointCount).expect("a figure");
        assert!(
            points < rows * columns,
            "the factor limits permit {} grid points and the product limit is \
             {points}, which bounds nothing they did not",
            rows * columns
        );
        assert!(
            points >= rows.max(columns),
            "a cage at the maximum on one axis and two on the other must still \
             be admitted, or the factor limits can never fire"
        );
    }

    /// A puppet of one cage at the per-cage maximum still loads.
    ///
    /// The aggregate's other half — that it binds tighter than the per-item
    /// limits it aggregates — is in `tests/limits_completeness.rs`, which is
    /// the home `docs/concerns/security.md` names for that claim and already
    /// carries it for the keyframe chain. This is the half that goes the other
    /// way: an aggregate below the per-cage figure would make
    /// `rigged:cage-grid-over-limit` refused by this limit instead of its own.
    #[test]
    fn the_cage_grid_aggregate_admits_a_cage_at_the_per_cage_maximum() {
        let per_cage = declared_limit(LimitKind::CageGridPointCount).expect("a figure");
        let aggregate = declared_limit(LimitKind::TotalCageGridPointCount).expect("a figure");
        assert!(
            aggregate >= per_cage,
            "a single cage at the per-cage maximum must still load, or the \
             per-cage figure can never fire"
        );
    }

    /// The cage grid aggregate is what it claims in memory: a figure justified
    /// against the player's resident budget has to be re-derivable from it.
    ///
    /// Not a tolerance — the arithmetic is exact and the assertion is that the
    /// product sits where the note says it does. A figure raised without the
    /// budget argument being made again fails here.
    #[test]
    fn the_cage_grid_aggregate_costs_what_its_note_says_against_the_player_budget() {
        let aggregate = declared_limit(LimitKind::TotalCageGridPointCount).expect("a figure");
        let resident = aggregate * CAGE_GRID_POINT_RESIDENT_BYTES;
        // `docs/requirements/platform.md`, *The budgets*: 700 MB resident for
        // the player, decimal as that table's byte rows are, on a machine where
        // RAM and GPU memory are one pool.
        const PLAYER_RESIDENT_BUDGET: u64 = 700_000_000;
        // The rest buffer is grown by `extend` and so may hold twice its
        // length, which is the trap `docs/wip/s4c-deformer-evaluation.md`
        // records against the derived-influence figure.
        let worst = resident + aggregate * 8;
        assert!(
            worst * 10 < PLAYER_RESIDENT_BUDGET,
            "{worst} bytes of materialised cage geometry is not a small share \
             of the player's {PLAYER_RESIDENT_BUDGET}-byte budget"
        );
    }

    /// A cage binding's offsets are one per grid point, so the grid limit has
    /// to fire before the per-keypoint offset list meets `VertexCount`.
    ///
    /// Otherwise `rigged:cage-grid-over-limit` is refused by a mesh limit for a
    /// node that carries no mesh, which is the just-over fixture testing the
    /// wrong rule.
    #[test]
    fn a_cages_grid_is_bounded_below_the_vertex_limit() {
        assert!(
            declared_limit(LimitKind::CageGridPointCount).expect("a figure")
                < declared_limit(LimitKind::VertexCount).expect("a figure")
        );
    }

    /// An entry name is bounded well below what a zip name field can express,
    /// which is what `rigged:entry-name-overlong` is built against.
    #[test]
    fn the_entry_name_limit_refuses_the_longest_name_a_zip_can_hold() {
        let limit = declared_limit(LimitKind::EntryNameBytes).expect("a figure");
        assert!(limit < u64::from(u16::MAX));
        assert!(
            limit > "textures/18446744073709551615.png".len() as u64,
            "and admits the longest name the format defines"
        );
    }

    #[test]
    fn every_kind_names_itself() {
        let mut seen: Vec<&str> = LimitKind::ALL.iter().map(|k| k.as_str()).collect();
        seen.sort_unstable();
        let before = seen.len();
        seen.dedup();
        assert_eq!(before, seen.len(), "two kinds share a name");
        assert!(seen.iter().all(|name| !name.is_empty()));
    }
}
