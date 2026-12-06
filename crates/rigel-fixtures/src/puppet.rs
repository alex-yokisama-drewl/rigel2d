//! `rigged` — the base valid puppet every other fixture is a variant of.
//!
//! Built item by item against the catalogue row in
//! `docs/requirements/puppet-acceptance.md`, and encoded against
//! `docs/format.md`. The row is long and dense; the comments below name which
//! clause each block satisfies so the two can be checked against each other
//! without reading the whole file.

use serde_json::{Map, Value, json};

use crate::json::Doc;

/// The format version this build knows.
///
/// **3.2** carries an opacity and a blend mode on a part and a composite, and a
/// node's masks as a bounded array rather than one reference. It has never been
/// `x.0`, because `rigged:old-version` has to declare "an earlier version this
/// build upgrades" (VER-4) and an earlier *minor* only exists if the current one
/// is not the first. README.md carries the note. That held at 1.1 and at 2.1 and
/// it holds again here: a major bump does not retire VER-4, so the first
/// *usable* minor of a major is 1.
pub const VERSION_MAJOR: u64 = 3;
pub const VERSION_MINOR: u64 = 2;

/// The opacity `rigged`'s **face part** carries, and the blend mode beside it.
///
/// Below one and **different from the composite's**, with a different mode, so
/// that no two nodes in the fixture carry the same pair: a build holding one
/// opacity or one blend mode per puppet has nowhere to put what the file
/// carries (`OPA-1`).
pub const FACE_OPACITY: f64 = 0.6;
/// The opacity `rigged`'s **root composite** carries. See [`FACE_OPACITY`].
pub const ROOT_OPACITY: f64 = 0.85;

/// The provisional limit on **one node's `masks`**.
///
/// `masks` is a new stored collection at 3.2, sized from the file, so
/// `LIM-8` requires a figure and `LIM-10` requires a fixture just over it.
/// **The figure in `crates/rigel-format/src/limits.rs` must match this one**,
/// or `rigged:masks-over-node-limit` stops being just over anything.
pub const PROVISIONAL_MASKS_PER_NODE: usize = 320;

/// The major the deformation model broke away from, and the one
/// `superseded-part-deformer` declares.
///
/// Stated rather than written as `VERSION_MAJOR - n` so that a later major bump
/// does not silently move it: the fixture is for *that* stored shape — a part
/// that owns its chain deformer — and not for whatever the previous number
/// happens to be. That note was here before there was a second break, and the
/// second break is what it was written for.
pub const DEFORMATION_BREAK_MAJOR: u64 = 1;

/// The major the blend fields broke away from, and the one
/// `superseded-blend-duration` declares.
///
/// Its stored shape is a track carrying `blend_duration`, which at the current
/// major is unmarked core data — so this fixture and `rigged:blend-duration-old-name`
/// are the same defect either side of the version rule, and that is deliberate:
/// one proves the file is refused for its version, the other that the field is
/// refused on its own at a version that admits no such field.
pub const BLEND_FIELDS_BREAK_MAJOR: u64 = 2;

/// The minor every superseded fixture declares.
///
/// One value for both, because the minor carries no meaning across a major and
/// `1` is what each of those majors actually shipped.
pub const SUPERSEDED_MINOR: u64 = 1;

pub const PUPPET: u64 = 1;

// The node tree. Depth-first preorder is the canonical order of `nodes`, and
// order among siblings is draw order — the one thing order is allowed to decide.
pub const N_ROOT: u64 = 10; // composite, the root
pub const N_BODY: u64 = 11; // cage
pub const N_FACE: u64 = 12; // part, under the cage
pub const N_HAIR: u64 = 13; // part, under the chain deformer — the strand
pub const N_PHYSICS: u64 = 14; // physics, under the cage
pub const N_PHYSICS_TIP: u64 = 15; // physics, under the physics node
pub const N_HAIR_BACK: u64 = 16; // part at root, sharing the hair texture
pub const N_FACE_MASK: u64 = 17; // part at root, masking the hair
/// The strand's **highlight**: the second part beneath the chain deformer.
///
/// `DEF-3`'s whole case, and the one a per-part deformer could not express — a
/// strand drawn as two parts sharing one chain. Without it `rigged` cannot
/// carry the clause the move off the part was made for.
pub const N_HAIR_HIGHLIGHT: u64 = 18; // part, under the chain deformer

pub const T_FACE: u64 = 20; // content inside transparent padding
pub const T_HAIR: u64 = 21; // shared by two parts
pub const T_MASK: u64 = 22;

pub const P_HEAD_TURN: u64 = 30; // one-dimensional, bilateral
pub const P_MOUTH_OPEN: u64 = 31; // one-dimensional, unipolar, fed by the mapping
pub const P_BODY_LEAN: u64 = 32; // two-dimensional, one axis of each polarity
pub const P_HAIR_SWAY: u64 = 33; // a single keypoint, driven by physics

pub const K_HEAD_LEFT: u64 = 300;
pub const K_HEAD_NEUTRAL: u64 = 301;
pub const K_HEAD_RIGHT: u64 = 302;
pub const K_MOUTH_SHUT: u64 = 310;
pub const K_MOUTH_OPEN: u64 = 311;
/// The **first** keypoint of the two-dimensional parameter, at the low end of
/// both its axes.
///
/// Named because `rigged:keypoint-coordinates-too-few` needs the first one
/// specifically: a position short of a coordinate anywhere else reads as out of
/// order against the keypoint before it, and the fixture would carry two
/// defects instead of one.
pub const K_LEAN_FIRST: u64 = 320;
pub const K_LEAN_NEUTRAL: u64 = 322;

pub const B_FACE_TRANSFORM: u64 = 50;
pub const B_FACE_DEFORMATION: u64 = 51;
pub const B_BODY_TRANSFORM: u64 = 52;
pub const B_BACK_TRANSFORM: u64 = 53;
/// The deformation binding on the **cage**, carrying the `grid` it was
/// authored against. Without it a cage binding's staleness has no subject and
/// `CAGE-6` asserts nothing.
pub const B_BODY_DEFORMATION: u64 = 54;
/// A `joint` binding driving one joint's **angle alone**, which is the default
/// state of a length: not driven, with no stored flag saying so.
pub const B_JOINT_ANGLE: u64 = 55;
/// A `joint` binding driving one joint's angle **and a scale on its length**.
///
/// The pair is what `JNT-3` reads: a joint whose length a binding drives and a
/// joint whose length nothing drives, in one puppet, so that *drivable* can be
/// shown to have exactly one stored form. It targets a joint that is **not the
/// chain's last**, which has no link leaving it for a scale to apply to
/// (`JNT-9`).
pub const B_JOINT_LENGTH: u64 = 56;
/// An **`opacity` binding** on the strand's highlight, reading the one
/// parameter no transform and no deformation binding reads.
///
/// A third part, so that a build attaching an opacity binding to whichever node
/// already carries one is visible. Its target draws, which is what the binding
/// table admits for the kind (`OPA-5`).
pub const B_HIGHLIGHT_OPACITY: u64 = 57;

pub const A_IDLE: u64 = 60;
pub const TR_HEAD: u64 = 61;
pub const TR_LEAN: u64 = 62;

pub const CM_MOUTH: u64 = 70;

/// The chain deformer, which is a **node** at format major 2. Its identifier is
/// the node's, and the joints below carry their own.
pub const N_CHAIN: u64 = 80; // chain deformer, under the cage

// The joints, in **authored** order root to tip — and deliberately not in
// identifier order. The mid joint carries the highest identifier of the three,
// as a joint inserted mid-chain after the first two were authored does, so that
// a build which sorted `joints` is caught by `CHN-1` rather than passing it
// unchanged. Ascending identifiers would make the two builds indistinguishable.
pub const CHAIN_JOINT_ROOT: u64 = 81;
pub const CHAIN_JOINT_TIP: u64 = 82;
pub const CHAIN_JOINT_MID: u64 = 83;

pub const HIGH_WATER_MARK: u64 = 10000;

/// Identifiers from here up are free for a variant to allocate without
/// colliding with anything `rigged` carries. Still under the high-water mark.
pub const SPARE: u64 = 900;

/// The second extension namespace, carried beside the wiggle one on the cage
/// so that `rigged:ext-moved` has a pair to present in the other order.
pub fn notes_extension() -> Value {
    extension(
        "0.4",
        "Rig Notes",
        json!({"note": "the body group carries the lean"}),
    )
}

/// The provisional node-count load limit `rigged:near-limit` sits just under.
///
/// Provisional: `LIM-4` ties every limit to four times the `stress` workload's
/// corresponding dimension, and that workload is S3's. README.md says what has
/// to happen when the real figure arrives.
pub const PROVISIONAL_NODE_LIMIT: usize = 256;

/// The provisional limit on one animation's `triggers`.
///
/// `triggers` is a new stored collection, so `LIM-8` requires a figure and
/// `LIM-1` requires a fixture just over it. No `stress` dimension counts
/// triggers and none ever will — an animation waits on a handful of scene
/// events — so this is a `Provisional` figure in `limits.rs`'s sense: far past
/// any authored rig and far below anything that costs memory. **The figure in
/// `crates/rigel-format/src/limits.rs` must match this one**, or
/// `rigged:triggers-over-limit` stops being just over anything.
pub const PROVISIONAL_TRIGGERS_PER_ANIMATION: usize = 64;

/// The provisional limit on **one stored coordinate list** — a keypoint's
/// `position`, a keyframe's `value`, a Bézier control point's `value`.
///
/// Each of those is an array whose length comes from the file and is used to
/// size an allocation, so `docs/concerns/security.md` requires a limit in front
/// of it and `LIM-1` requires a fixture just over that limit.
///
/// **It is not the arity rule.** That rule — one coordinate per axis — is in
/// `docs/format.md` *Validation* and is checked once a whole puppet is in
/// memory; this figure is checked by the reader before the list is allocated,
/// where no parameter has been resolved. A parameter is one- or
/// two-dimensional, so the arity rule admits a very small number and this
/// figure is deliberately three orders of magnitude clear of it: it bounds the
/// allocation and decides nothing else. **The figure in
/// `crates/rigel-format/src/limits.rs` must match this one**, or
/// `rigged:coordinates-over-limit` stops being just over anything.
pub const PROVISIONAL_COORDINATE_COUNT: usize = 1024;

/// `rigged`'s cage, which every criterion about a cage reads.
///
/// **Three by four, deliberately asymmetric.** A square grid has no second
/// factorisation of its point count that is a different shape, so a square
/// cage could not carry `rigged:cage-regrid` — the fixture for a re-grid
/// preserving the product, which is the case a count-only staleness rule is
/// silent on (`CAGE-6`). Three by four becomes four by three with twelve
/// points either way.
pub const CAGE_ROWS: u64 = 3;
pub const CAGE_COLUMNS: u64 = 4;
/// The cage's width and height in its own node space. Finite and strictly
/// positive on both axes, and different on the two so that a build swapping
/// them is visible.
pub const CAGE_EXTENT: [f64; 2] = [128.0, 96.0];

/// How many grid points `rigged`'s cage owns — row-major, and what the
/// deformation binding on it stores one offset per.
pub const CAGE_POINTS: usize = (CAGE_ROWS * CAGE_COLUMNS) as usize;

/// The provisional limit on a cage's `rows`, and the same figure on its
/// `columns`.
///
/// No `stress` dimension counts a cage's resolution, so this is a
/// `Provisional` figure in `limits.rs`'s sense: far past any rig and far below
/// anything that costs memory. **The figures in
/// `crates/rigel-format/src/limits.rs` must match these**, or
/// `rigged:cage-rows-over-limit` and `rigged:cage-columns-over-limit` stop
/// being just over anything.
pub const PROVISIONAL_CAGE_ROWS: u64 = 256;
pub const PROVISIONAL_CAGE_COLUMNS: u64 = 256;

/// The limit on a cage's grid points — **the product of its rows and its
/// columns**, which is a check of its own rather than a consequence of the two
/// above (`docs/concerns/security.md`).
///
/// `rigged:cage-grid-over-limit` is the fixture that tells the product check
/// apart from the two factor checks: it sits over this figure while clearing
/// both of them, so a build with two independent checks and no product one
/// accepts it. **The figure in `crates/rigel-format/src/limits.rs` must match
/// this one.**
pub const PROVISIONAL_CAGE_GRID_POINTS: u64 = 16_384;

/// The limit on one chain deformer's `joints`.
///
/// No `stress` dimension counts a chain's joints, so this is a `Provisional`
/// figure in `limits.rs`'s sense. **The figure in
/// `crates/rigel-format/src/limits.rs` must match this one**, or
/// `rigged:joints-over-limit` stops being just over anything.
pub const PROVISIONAL_CHAIN_JOINTS: u64 = 256;

/// The limit on how deep **deformers** may nest over one node, well below the
/// tree-depth limit (`docs/format.md`, *Load limits*).
///
/// Provisional: `WORK-9` adds a nesting-depth row to the workload dimension
/// table and `LIM-4` then fixes this at four times it. **The figure in
/// `crates/rigel-format/src/limits.rs` must match this one**, or
/// `deformer-nesting-over-limit` stops being just over anything.
pub const PROVISIONAL_DEFORMER_NESTING: u64 = 16;

/// The limit on **install work**, in operations — the one limit that is about
/// how long a load takes rather than what it holds (`docs/format.md`, *Load
/// limits*; `docs/evaluation.md`, *Install derivation*).
///
/// Exactly 256 cubed, which is what makes a just-over fixture expressible: the
/// dominant term is cubic in a parameter grid's rows plus columns, so the charge
/// moves in jumps and a figure between two cubes has no file sitting just over
/// it. **The figure in `crates/rigel-format/src/limits.rs` must match this
/// one**, or `install-work-worst-case:over` stops being just over anything.
pub const INSTALL_WORK_LIMIT: u64 = 16_777_216;

/// The limit on **derived influence**, in bytes — what the install derivation
/// *keeps*, as against how long it takes (`docs/format.md`, *Load limits*;
/// `docs/evaluation.md`, *Install derivation*).
///
/// **The figure in `crates/rigel-format/src/limits.rs` must match this one**, or
/// `derived-influence-over-limit` is just over nothing.
pub const DERIVED_INFLUENCE_LIMIT: u64 = 64 * 1024 * 1024;

/// Bytes one point-pass and one node-pass are charged against
/// [`DERIVED_INFLUENCE_LIMIT`].
///
/// **Both must match the constants of the same names in
/// `crates/rigel-format/src/limits.rs`**, which is where they are reasoned
/// about and where the runtime's own store is asserted against them. They are
/// repeated here because this crate depends on no other crate in the workspace,
/// and the straddle below cannot be stated without them.
pub const DERIVED_INFLUENCE_ENTRY_BYTES: u64 = 20;
/// See [`DERIVED_INFLUENCE_ENTRY_BYTES`].
pub const DERIVED_INFLUENCE_NODE_PASS_BYTES: u64 = 64;

/// Cages nested over `derived-influence-over-limit`'s leaves.
///
/// One short of [`PROVISIONAL_DEFORMER_NESTING`], because the leaf cages are
/// themselves deformers and stand one level further down: a path through a leaf
/// carries this many deformers **and the leaf**, which is exactly the nesting
/// cap. One more and the fixture is refused by the nesting limit instead of its
/// own.
pub const DERIVED_INFLUENCE_NESTING: u64 = PROVISIONAL_DEFORMER_NESTING - 1;

/// Rows and columns on every cage of `derived-influence-over-limit`.
///
/// Square, and at exactly [`PROVISIONAL_CAGE_GRID_POINTS`] — the densest cage
/// the format admits, which is what keeps the fixture's **node count** in the
/// twenties while its derived store runs to tens of megabytes. That ratio is
/// the point of the fixture: a cage's grid points are derived from its `rows`
/// and `columns`, so a few kilobytes of JSON owns millions of point-passes and
/// no payload or parse-tree figure can see them coming.
pub const DERIVED_INFLUENCE_CAGE_SIDE: u64 = 128;

/// Cages hanging beneath the nested stack, each at the full grid.
///
/// The quantity the straddle below is expressed in: this many leaves is over
/// the limit and one fewer is under it.
pub const DERIVED_INFLUENCE_LEAVES: u64 = 7;

/// `derived-influence-over-limit` straddles its limit by **one leaf cage** —
/// at compile time, because neither half is visible in the file and both can
/// be lost by an edit elsewhere.
///
/// The three neighbouring limits it has to clear are asserted here too. A cage
/// denser than the grid limit, or a stack one deeper than the nesting cap,
/// makes the fixture a just-over fixture for somebody else's limit — which is
/// the failure `docs/requirements/puppet-acceptance.md` names and the
/// completeness walk in `crates/rigel-format/tests/limits_completeness.rs`
/// checks by reading the rejection back.
const _: () = {
    let points = DERIVED_INFLUENCE_CAGE_SIDE * DERIVED_INFLUENCE_CAGE_SIDE;
    assert!(
        points <= PROVISIONAL_CAGE_GRID_POINTS,
        "every cage must clear the grid-point limit"
    );
    assert!(
        DERIVED_INFLUENCE_CAGE_SIDE <= PROVISIONAL_CAGE_ROWS
            && DERIVED_INFLUENCE_CAGE_SIDE <= PROVISIONAL_CAGE_COLUMNS,
        "every cage must clear both factor limits"
    );
    // The stack and one leaf cage below it: strictly fewer than the cap, which
    // is the same statement as `stack + the leaf <= the cap`.
    assert!(
        DERIVED_INFLUENCE_NESTING < PROVISIONAL_DEFORMER_NESTING,
        "a path through a leaf cage must clear the nesting cap"
    );

    // What one node-pass costs: an entry for each point the node owns, one
    // more for its own origin, and the bookkeeping that locates both.
    let cage_pass =
        (points + 1) * DERIVED_INFLUENCE_ENTRY_BYTES + DERIVED_INFLUENCE_NODE_PASS_BYTES;
    let n = DERIVED_INFLUENCE_NESTING;
    // The stack: the cage at level L is beneath L deformers.
    let nested = n * (n - 1) / 2 * cage_pass;
    // One quad beneath the whole stack, so the fixture draws something.
    let art = n * ((4 + 1) * DERIVED_INFLUENCE_ENTRY_BYTES + DERIVED_INFLUENCE_NODE_PASS_BYTES);
    // Each leaf cage is beneath the whole stack.
    let leaf = n * cage_pass;
    assert!(
        nested + art + (DERIVED_INFLUENCE_LEAVES - 1) * leaf <= DERIVED_INFLUENCE_LIMIT,
        "one leaf cage fewer must be inside the limit"
    );
    assert!(
        nested + art + DERIVED_INFLUENCE_LEAVES * leaf > DERIVED_INFLUENCE_LIMIT,
        "derived-influence-over-limit must be refused"
    );
};

/// The limit on **cage grid points over the whole puppet** — the aggregate
/// [`PROVISIONAL_CAGE_GRID_POINTS`] stands to as a per-item figure, the way
/// total keyframes stands to keyframes per track (`docs/format.md`, *Load
/// limits*).
///
/// A cage's grid points are derived from its `rows` and `columns` rather than
/// stored, so this is the one aggregate no payload or parse-tree figure can
/// see coming. **The figure in `crates/rigel-format/src/limits.rs` must match
/// this one**, or `cage-grid-points-over-aggregate` is just over nothing.
pub const TOTAL_CAGE_GRID_POINT_LIMIT: u64 = 1024 * 1024;

/// Rows and columns on every full cage of `cage-grid-points-over-aggregate`:
/// the densest cage the format admits, so the fixture's node count stays in the
/// dozens while the geometry it would materialise runs to tens of megabytes.
pub const CAGE_AGGREGATE_SIDE: u64 = 128;

/// How many of those cages the fixture carries: **exactly the figure**, so what
/// makes it over is the one minimal cage beside them.
pub const CAGE_AGGREGATE_FULL_CAGES: u64 =
    TOTAL_CAGE_GRID_POINT_LIMIT / (CAGE_AGGREGATE_SIDE * CAGE_AGGREGATE_SIDE);

/// `cage-grid-points-over-aggregate` straddles its limit by **one 2×2 cage** —
/// at compile time, because neither half is visible in the file and both can be
/// lost by an edit elsewhere.
///
/// Four points is the smallest a cage can add (`cage-resolution-at-least-two`),
/// so this is as *just* over as a limit on a product of two stored counts can
/// be made. The per-item limits it has to clear are asserted here too: a cage
/// denser than the grid limit would make it a just-over fixture for somebody
/// else's limit, which is the failure
/// `docs/requirements/puppet-acceptance.md` names and the completeness walk in
/// `crates/rigel-format/tests/limits_completeness.rs` checks by reading the
/// rejection back.
const _: () = {
    let full = CAGE_AGGREGATE_SIDE * CAGE_AGGREGATE_SIDE;
    assert!(
        full == PROVISIONAL_CAGE_GRID_POINTS,
        "every full cage sits exactly on the per-cage grid limit"
    );
    assert!(
        CAGE_AGGREGATE_SIDE <= PROVISIONAL_CAGE_ROWS
            && CAGE_AGGREGATE_SIDE <= PROVISIONAL_CAGE_COLUMNS,
        "and clears both factor limits"
    );
    assert!(
        CAGE_AGGREGATE_FULL_CAGES * full == TOTAL_CAGE_GRID_POINT_LIMIT,
        "the full cages land exactly on the aggregate, so the minimal one is \
         what carries it over"
    );
    // The tree is **flat** — a composite root with every cage directly beneath
    // it — so the deformer nesting depth is one and no point is beneath any
    // deformer at all. That is the whole shape: both install charges are over
    // passes, and a flat tree has none.
    assert!(
        PROVISIONAL_DEFORMER_NESTING >= 1,
        "a flat fan of cages must be admitted"
    );
};

/// Keypoints on `install-work-worst-case`'s diagonal parameter.
///
/// The worst case `docs/concerns/performance.md` records: a **sparse
/// two-dimensional parameter** whose keypoints lie on a diagonal, so every
/// coordinate on both axes is distinct and the derived grid is maximally sparse.
/// A diagonal of `n` keypoints has a grid span of `2n`, and the fill solve is
/// cubic in it — so this count and the next one straddle [`INSTALL_WORK_LIMIT`]:
/// `2 * 127` cubed is under it and `2 * 128` cubed is over, and the two fixtures
/// differ by **one keypoint**.
///
/// A complete grid of the same keypoint count has a span of about `2 * sqrt(n)`
/// and costs nothing, which is why no ordinary rig reaches this limit and why no
/// fixture did before these two.
pub const INSTALL_WORK_DIAGONAL_KEYPOINTS: u64 = 127;

/// The install-work pair straddles the limit — **at compile time**, because
/// neither half is visible in the files and both can be lost by an edit
/// elsewhere.
///
/// The charge is dominated by a cubic term, so it moves in jumps: the pair can
/// differ by one keypoint only while the limit sits between the right two cubes.
/// And the nesting term — one two-by-two cage per level charged against the
/// deformers above it, then one quad beneath all of them — is what makes the
/// fixture *the worst case* rather than merely a large parameter, and it pushes
/// the under-case up. Raising the nesting cap far enough carries that fixture
/// over the limit, and it would then be a just-over fixture for the wrong side
/// of its own pair.
///
/// **Every node's own origin is one more point of the deformers above it**
/// (`docs/requirements/deformation.md`, *A deformer moves points, not only
/// vertices*), so the nesting term counts five points per entry and not four:
/// the charge prices node-origin passes, and a term here that did not would
/// under-state the under-case and stop proving it loads.
const _: () = {
    let levels = PROVISIONAL_DEFORMER_NESTING;
    // Each cage owns four grid points and carries its own origin, and the cage
    // at level L is beneath L deformers.
    let stack = (4 + 1) * (levels * (levels - 1) / 2);
    // One quad beneath the whole stack: four vertices and its origin.
    let art = (4 + 1) * levels;
    let nesting = stack + art;
    let under = 2 * INSTALL_WORK_DIAGONAL_KEYPOINTS;
    assert!(
        nesting + under * under * under <= INSTALL_WORK_LIMIT,
        "install-work-worst-case must load"
    );
    let over = under + 2;
    assert!(
        nesting + over * over * over > INSTALL_WORK_LIMIT,
        "install-work-worst-case:over must be refused"
    );
};

/// The most keyframes one track may carry, from `docs/format.md` *Load limits*.
///
/// `rigged:keyframes-over-aggregate` has to stay at or under it on every track,
/// or that fixture is refused for this limit instead of the aggregate one.
pub const KEYFRAMES_PER_TRACK: usize = 65_536;

/// The most keyframes one **puppet** may carry, over every animation and track,
/// from `docs/format.md` *Load limits*.
///
/// Not a figure this crate invented, unlike [`PROVISIONAL_NODE_LIMIT`] and
/// [`PROVISIONAL_TRIGGERS_PER_ANIMATION`]: `format.md` states it, states the
/// arithmetic behind it, and records the two earlier figures that could never
/// fire. It is repeated here only because this crate depends on no other crate
/// in the workspace and so cannot read `limits.rs`. **Task 3's row must carry
/// this figure.**
///
/// It is small because a keyframe costs about 458 bytes in the parse tree
/// against 24 resident, so `ParseTreeBytes` binds some five times tighter than
/// the payload limit does — the ceiling both earlier figures were set without
/// checking.
pub const AGGREGATE_KEYFRAME_LIMIT: usize = 262_144;

/// The end behaviours `docs/format.md` *How an animation ends* defines. Always
/// written, because no default is stated for the field.
pub const END_LOOP: &str = "loop";
pub const END_HOLD: &str = "hold";
pub const END_RELEASE: &str = "release";

/// The interpolation modes `docs/format.md` *How a segment interpolates*
/// defines beyond linear. **Linear is the absent form** and so has no constant:
/// a track whose segments are all linear stores no mode anywhere.
pub const INTERP_STEPPED: &str = "stepped";
pub const INTERP_INVERSE_STEPPED: &str = "inverse_stepped";
pub const INTERP_BEZIER: &str = "bezier";

/// The two scene events `docs/format.md` *A trigger* names a use for. The set
/// is open: an unrecognised name never fires and is never a validation failure,
/// which is what `rigged:triggered` carries a third name for.
pub const EVENT_ON_LOAD: &str = "on_load";
pub const EVENT_SOURCE_LOST: &str = "source_lost";

/// One trigger: the name of the scene event its animation waits for, and
/// nothing else. No identifier, no target, no command — see `docs/format.md`.
pub fn trigger(event: &str) -> Value {
    json!({"event": event})
}

/// One keyframe of a one-axis track.
pub fn keyframe(time: f64, value: f64) -> Value {
    json!({"time": time, "value": [value]})
}

/// A keyframe that opens a segment interpolating in a stated mode. The mode
/// belongs to the **earlier** keyframe of its segment.
pub fn keyframe_with(time: f64, value: f64, mode: &str) -> Value {
    let mut frame = keyframe(time, value);
    frame
        .as_object_mut()
        .expect("keyframe is an object")
        .insert("interpolation".into(), json!(mode));
    frame
}

/// A keyframe opening a Bézier segment, carrying the two control points the
/// cubic passes through.
///
/// A control point is shaped like a keyframe — a time and a value per axis — so
/// that its arity follows the parameter's axes the way a keyframe's does, and
/// so that a reader meets one shape rather than two.
pub fn keyframe_bezier(time: f64, value: f64, controls: [(f64, f64); 2]) -> Value {
    let mut frame = keyframe_with(time, value, INTERP_BEZIER);
    frame.as_object_mut().unwrap().insert(
        "control_points".into(),
        json!([
            keyframe(controls[0].0, controls[0].1),
            keyframe(controls[1].0, controls[1].1),
        ]),
    );
    frame
}

/// `rigel2d.json`: the format name and version, and nothing else.
pub fn manifest(major: u64, minor: u64) -> String {
    serde_json::to_string(&json!({
        "format": "rigel2d-puppet",
        "version": {"major": major, "minor": minor},
    }))
    .expect("manifest is serialisable")
}

fn transform(tx: f64, ty: f64, rotation: f64, sx: f64, sy: f64) -> Value {
    json!({"rotation": rotation, "scale": [sx, sy], "translation": [tx, ty]})
}

fn identity() -> Value {
    transform(0.0, 0.0, 0.0, 1.0, 1.0)
}

/// A four-vertex quad in the authored pixel space of its texture.
///
/// `uvs` are in the texture's **authored** space, which is what lets the loader
/// reconstruct that space from the crop rectangle and the authored dimensions.
fn quad(width: f64, height: f64) -> Value {
    json!({
        "triangles": [[0, 1, 2], [0, 2, 3]],
        "uvs": [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]],
        "vertices": [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]],
    })
}

/// Import provenance: a source identifier and a content hash, and nothing that
/// is a path, a username or a machine name (FILE-5, CANON-2).
fn provenance(source_id: &str, hash: &str) -> Value {
    json!({"content_hash": hash, "source_id": source_id})
}

/// One extension-data entry: the marker is the namespace key it sits under.
pub fn extension(version: &str, name: &str, data: Value) -> Value {
    json!({"data": data, "name": name, "version": version})
}

/// The wiggle extension `rigged` carries at two places in the tree. No build
/// understands this namespace, which is the point of it.
pub fn wiggle_extension() -> Value {
    extension(
        "1.2",
        "Wiggle Deformer",
        json!({"amplitude": 0.25, "axis": "horizontal", "segments": 4}),
    )
}

/// The same values with the marker gone: no namespace, no version, no name.
/// `rigged:ext-unmarked` and `rigged:future-minor` both carry exactly this, at
/// exactly this position, which is what makes EXT-8's differential assertion a
/// difference of declared version alone.
pub fn wiggle_unmarked() -> Value {
    json!({"amplitude": 0.25, "axis": "horizontal", "segments": 4})
}

fn node(id: u64, kind: &str, name: &str, parent: u64, local: Value) -> Value {
    json!({"id": id, "kind": kind, "name": name, "parent": parent, "transform": local})
}

/// A cage node: a resolution and an extent, and **no rest points**. They are
/// regular by construction and derived from these three numbers.
pub fn cage_node(
    id: u64,
    name: &str,
    parent: u64,
    rows: u64,
    columns: u64,
    extent: [f64; 2],
) -> Value {
    let mut value = node(id, "cage", name, parent, identity());
    {
        let object = value.as_object_mut().expect("node is an object");
        object.insert("rows".into(), json!(rows));
        object.insert("columns".into(), json!(columns));
        object.insert("extent".into(), json!(extent));
    }
    value
}

/// A chain deformer node: its `joints`, in **authored** order, and nothing else.
///
/// The order is the polyline and is written as it stands. Nothing stores a
/// joint's length — that is the rest length of the link leaving it — and
/// nothing stores per-point influence.
pub fn chain_node(id: u64, name: &str, parent: u64, joints: &[(u64, [f64; 2])]) -> Value {
    let mut value = node(id, "chain_deformer", name, parent, identity());
    {
        let object = value.as_object_mut().expect("node is an object");
        object.insert(
            "joints".into(),
            Value::Array(
                joints
                    .iter()
                    .map(|(id, position)| json!({"id": id, "position": position}))
                    .collect(),
            ),
        );
    }
    value
}

/// A leaf node of a given kind, for the containment fixtures. A part needs a
/// texture and a mesh to be a part at all, and a cage needs its resolution and
/// extent; a composite and a physics node are complete empty.
pub fn leaf_node(id: u64, kind: &str, name: &str, parent: u64) -> Value {
    if kind == "cage" {
        return cage_node(id, name, parent, CAGE_ROWS, CAGE_COLUMNS, CAGE_EXTENT);
    }
    if kind == "chain_deformer" {
        // The shortest well-formed chain: two joints, one link, far clear of
        // the link floor. A containment fixture must carry one defect, so the
        // chain it adds has to be valid in itself.
        return chain_node(
            id,
            name,
            parent,
            &[(id * 10, [0.0, 0.0]), (id * 10 + 1, [0.0, 24.0])],
        );
    }
    let mut value = node(id, kind, name, parent, identity());
    if kind == "part" {
        let object = value.as_object_mut().expect("node is an object");
        object.insert("texture".into(), json!(T_HAIR));
        object.insert("mesh".into(), quad(48.0, 16.0));
        object.insert(
            "provenance".into(),
            provenance(
                "layer-added",
                "0000000000000000000000000000000000000000000000000000000000000000",
            ),
        );
    }
    value
}

fn nodes() -> Vec<Value> {
    // The root is a composite, which is a kind that contains — and, since 3.2,
    // a kind that draws: it carries an opacity and a blend mode of its own,
    // which apply to the composed group rather than to each child.
    let mut root = node(N_ROOT, "composite", "root", 0, identity());
    {
        let object = root.as_object_mut().unwrap();
        object.insert("opacity".into(), json!(ROOT_OPACITY));
        object.insert("blend_mode".into(), json!("screen"));
    }

    // A cage with two part children, and the physics subtree under it. Its
    // rest points are not stored: they are regular by construction, evenly
    // spaced across the extent and centred on the node's origin.
    let mut body = cage_node(N_BODY, "body", N_ROOT, CAGE_ROWS, CAGE_COLUMNS, CAGE_EXTENT);
    // Extension data, site one of two: two namespaces, so `rigged:ext-moved` has
    // a pair to present in the other order.
    body.as_object_mut().unwrap().insert(
        "x".into(),
        json!({
            "com.alt.notes": notes_extension(),
            "com.example.wiggle": wiggle_extension(),
        }),
    );

    let mut face = node(
        N_FACE,
        "part",
        "face",
        N_BODY,
        transform(0.0, -8.0, 0.0, 1.0, 1.0),
    );
    {
        let object = face.as_object_mut().unwrap();
        object.insert("texture".into(), json!(T_FACE));
        object.insert("mesh".into(), quad(64.0, 64.0));
        // An opacity below one and a blend mode, neither of them the pair the
        // root composite carries.
        object.insert("opacity".into(), json!(FACE_OPACITY));
        object.insert("blend_mode".into(), json!("multiply"));
        object.insert(
            "provenance".into(),
            provenance(
                "layer-face",
                "1f0a3c5d7e9b1d3f5a7c9e0b2d4f6a8c0e1b3d5f7a9c0e2b4d6f8a0c2e4b6d8f",
            ),
        );
        // Extension data, site two of two.
        object.insert(
            "x".into(),
            json!({"com.example.wiggle": wiggle_extension()}),
        );
    }

    // A chain deformer, a permanent part of the rig rather than a bulk edit, and
    // a **node** of its own: it holds the strand and its highlight, which is the
    // case a deformer owned by a part could not express (`DEF-3`).
    let chain = chain_node(
        N_CHAIN,
        "hair_chain",
        N_BODY,
        &[
            (CHAIN_JOINT_ROOT, [24.0, 0.0]),
            (CHAIN_JOINT_MID, [24.0, 6.0]),
            (CHAIN_JOINT_TIP, [24.0, 12.0]),
        ],
    );

    let mut hair = node(
        N_HAIR,
        "part",
        "hair",
        N_CHAIN,
        transform(0.0, -40.0, 0.0, 1.0, 1.0),
    );
    {
        let object = hair.as_object_mut().unwrap();
        object.insert("texture".into(), json!(T_HAIR));
        object.insert("mesh".into(), quad(48.0, 16.0));
        // One part acting as a mask for another: the reference is held by the
        // part that is masked, so deleting the mask leaves this one unmasked.
        // Stored as a **one-entry array** — the shape 3.2 widened the single
        // `mask` field to — and with no `invert`, which is absent when false.
        object.insert("masks".into(), json!([{"source": N_FACE_MASK}]));
        object.insert(
            "provenance".into(),
            provenance(
                "layer-hair",
                "2b4d6f8a0c2e4b6d8f1f0a3c5d7e9b1d3f5a7c9e0b2d4f6a8c0e1b3d5f7a9c0e",
            ),
        );
    }

    // The strand's highlight: the **second** part beneath that one chain. A
    // per-part deformer would need its own duplicate of the strand's chain here.
    let mut highlight = node(
        N_HAIR_HIGHLIGHT,
        "part",
        "hair_highlight",
        N_CHAIN,
        transform(0.0, -40.0, 0.0, 1.0, 1.0),
    );
    {
        let object = highlight.as_object_mut().unwrap();
        object.insert("texture".into(), json!(T_HAIR));
        object.insert("mesh".into(), quad(48.0, 16.0));
        object.insert(
            "provenance".into(),
            provenance(
                "layer-hair-highlight",
                "5e7f9b0d2f4a6c8e0b1d3f5a7c9e0b2d4f6a8c0e1b3d5f7a9c0e2b4d6f8a0c2e",
            ),
        );
    }

    // A physics node anchored under the cage, offset from its anchor,
    // driving one parameter nothing else drives, containing a second physics
    // node that drives nothing. Each carries its own gravity multiplier. Every
    // field at its default is absent, which is the stored-form rule.
    let mut physics = node(
        N_PHYSICS,
        "physics",
        "hair_physics",
        N_BODY,
        transform(18.0, -36.0, 0.0, 1.0, 1.0),
    );
    {
        let object = physics.as_object_mut().unwrap();
        object.insert("length".into(), json!(120.0));
        object.insert("gravity".into(), json!(0.8));
        object.insert("frequency".into(), json!(1.4));
        object.insert("angle_damping".into(), json!(0.35));
        object.insert("length_damping".into(), json!(0.6));
        object.insert("output".into(), json!(P_HAIR_SWAY));
        object.insert("output_source".into(), json!(["length"]));
        object.insert("output_scale".into(), json!([0.75]));
    }

    let mut physics_tip = node(
        N_PHYSICS_TIP,
        "physics",
        "hair_physics_tip",
        N_PHYSICS,
        transform(0.0, 40.0, 0.0, 1.0, 1.0),
    );
    {
        let object = physics_tip.as_object_mut().unwrap();
        object.insert("length".into(), json!(60.0));
        object.insert("gravity".into(), json!(0.4));
        object.insert("frequency".into(), json!(2.0));
        object.insert("angle_damping".into(), json!(0.3));
        object.insert("length_damping".into(), json!(0.55));
        // `output` absent: this one drives nothing, which is legal.
    }

    // A third part at root referencing the same texture as one of the two above.
    let mut hair_back = node(
        N_HAIR_BACK,
        "part",
        "hair_back",
        N_ROOT,
        transform(0.0, -44.0, 0.0, 1.0, 1.0),
    );
    {
        let object = hair_back.as_object_mut().unwrap();
        object.insert("texture".into(), json!(T_HAIR));
        object.insert("mesh".into(), quad(48.0, 16.0));
        object.insert(
            "provenance".into(),
            provenance(
                "layer-hair-back",
                "3c5d7e9b1d3f5a7c9e0b2d4f6a8c0e1b3d5f7a9c0e2b4d6f8a0c2e4b6d8f1f0a",
            ),
        );
    }

    let mut face_mask = node(
        N_FACE_MASK,
        "part",
        "face_mask",
        N_ROOT,
        transform(0.0, -8.0, 0.0, 1.0, 1.0),
    );
    {
        let object = face_mask.as_object_mut().unwrap();
        object.insert("texture".into(), json!(T_MASK));
        object.insert("mesh".into(), quad(32.0, 24.0));
        object.insert(
            "provenance".into(),
            provenance(
                "layer-face-mask",
                "4d6f8a0c2e4b6d8f1f0a3c5d7e9b1d3f5a7c9e0b2d4f6a8c0e1b3d5f7a9c0e2b",
            ),
        );
    }

    vec![
        root,
        body,
        face,
        chain,
        hair,
        highlight,
        physics,
        physics_tip,
        hair_back,
        face_mask,
    ]
}

/// Three textures of distinct dimensions, one of them content surrounded by
/// transparent padding of known extent.
fn textures() -> Vec<Value> {
    vec![
        json!({
            "authored_size": [64, 64],
            "crop": [16, 12, 24, 20],
            "id": T_FACE,
            "name": "face",
        }),
        json!({
            "authored_size": [48, 16],
            "crop": [0, 0, 48, 16],
            "id": T_HAIR,
            "name": "hair",
        }),
        json!({
            "authored_size": [32, 24],
            "crop": [0, 0, 32, 24],
            "id": T_MASK,
            "name": "face_mask",
        }),
    ]
}

/// The payload bytes for each texture record, cropped to the crop rectangle.
pub fn texture_payloads() -> Vec<(u64, Vec<u8>)> {
    vec![
        (T_FACE, crate::image::payload(24, 20, 1)),
        (T_HAIR, crate::image::payload(48, 16, 2)),
        (T_MASK, crate::image::payload(32, 24, 3)),
    ]
}

/// Four parameters: two one-dimensional, one two-dimensional, one with a single
/// keypoint. Each declares its axis range and carries exactly one neutral
/// keypoint, and each axis declares its own polarity.
fn parameters() -> Vec<Value> {
    vec![
        json!({
            "axes": [{"polarity": "bilateral", "range": [-1.0, 1.0]}],
            "id": P_HEAD_TURN,
            "keypoints": [
                {"id": K_HEAD_LEFT, "position": [-1.0]},
                {"id": K_HEAD_NEUTRAL, "neutral": true, "position": [0.0]},
                {"id": K_HEAD_RIGHT, "position": [1.0]},
            ],
            "name": "head_turn",
        }),
        json!({
            "axes": [{"polarity": "unipolar", "range": [0.0, 1.0]}],
            "id": P_MOUTH_OPEN,
            "keypoints": [
                {"id": K_MOUTH_SHUT, "neutral": true, "position": [0.0]},
                {"id": K_MOUTH_OPEN, "position": [1.0]},
            ],
            "name": "mouth_open",
        }),
        json!({
            "axes": [
                {"polarity": "bilateral", "range": [-1.0, 1.0]},
                {"polarity": "unipolar", "range": [0.0, 1.0]},
            ],
            "id": P_BODY_LEAN,
            "keypoints": [
                {"id": K_LEAN_FIRST, "position": [-1.0, 0.0]},
                {"id": 321, "position": [-1.0, 1.0]},
                {"id": K_LEAN_NEUTRAL, "neutral": true, "position": [0.0, 0.0]},
                {"id": 323, "position": [0.0, 1.0]},
                {"id": 324, "position": [1.0, 0.0]},
                {"id": 325, "position": [1.0, 1.0]},
            ],
            "name": "body_lean",
        }),
        json!({
            "axes": [{"polarity": "bilateral", "range": [-1.0, 1.0]}],
            "id": P_HAIR_SWAY,
            "keypoints": [{"id": 330, "neutral": true, "position": [0.0]}],
            "name": "hair_sway",
        }),
    ]
}

/// One keypoint's worth of a transform binding: a translation and a rotation,
/// at unit scale.
pub fn delta(tx: f64, ty: f64, rotation: f64) -> Value {
    transform(tx, ty, rotation, 1.0, 1.0)
}

/// One keypoint's worth of offsets on the cage's grid: one per grid point,
/// row-major, which is the index a cage binding stores values against.
///
/// Each offset is a small multiple of the point's row and column, so that a
/// build which re-ordered or re-permuted them produces different numbers
/// rather than the same ones in a different place (`CAGE-8`).
pub fn cage_offsets(scale: f64) -> Value {
    let mut offsets = Vec::with_capacity(CAGE_POINTS);
    for row in 0..CAGE_ROWS {
        for column in 0..CAGE_COLUMNS {
            offsets.push(json!([scale * column as f64, scale * row as f64,]));
        }
    }
    Value::Array(offsets)
}

/// Against one node — the face part — both a transform binding and a
/// deformation binding. The deformation's value count matches its mesh, so it
/// is not stale and carries no mark.
fn bindings() -> Vec<Value> {
    vec![
        json!({
            "id": B_FACE_TRANSFORM,
            "kind": "transform",
            "parameter": P_HEAD_TURN,
            "target": N_FACE,
            "values": [delta(-6.0, 0.0, -0.08), delta(0.0, 0.0, 0.0), delta(6.0, 0.0, 0.08)],
        }),
        json!({
            "id": B_FACE_DEFORMATION,
            "kind": "deformation",
            "parameter": P_HEAD_TURN,
            "target": N_FACE,
            "values": [
                [[-2.0, 0.0], [-1.0, 0.0], [-1.0, 1.0], [-2.0, 1.0]],
                [[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [0.0, 0.0]],
                [[2.0, 0.0], [1.0, 0.0], [1.0, -1.0], [2.0, -1.0]],
            ],
        }),
        json!({
            "id": B_BODY_TRANSFORM,
            "kind": "transform",
            "parameter": P_BODY_LEAN,
            "target": N_BODY,
            "values": [
                delta(-10.0, 0.0, -0.12),
                delta(-10.0, -4.0, -0.12),
                delta(0.0, 0.0, 0.0),
                delta(0.0, -4.0, 0.0),
                delta(10.0, 0.0, 0.12),
                delta(10.0, -4.0, 0.12),
            ],
        }),
        // A binding on the parameter the physics node drives, on a node that is
        // **not** an ancestor of that physics node. `rigged:physics-drives-ancestor`
        // is this binding repointed at one that is.
        json!({
            "id": B_BACK_TRANSFORM,
            "kind": "transform",
            "parameter": P_HAIR_SWAY,
            "target": N_HAIR_BACK,
            "values": [delta(0.0, 0.0, 0.0)],
        }),
        // A deformation binding on the **cage**, carrying the `grid` it was
        // authored against — the rows and columns, never their product. One
        // offset per grid point, which is what a cage owns; nothing here grows
        // with the art beneath it. Last, because `bindings` is in identifier
        // order and this one's is the highest.
        //
        // **It reads `body_lean`, the parameter the transform binding on this
        // same cage already reads**, and that is deliberate rather than
        // arbitrary. The other three are each entangled with something:
        // `head_turn` and `mouth_open` are read by variants that change what
        // they carry, and `rigged`'s cage is an ancestor of its physics node,
        // which `crates/rigel-runtime/tests/acceptance/animation.rs` reads as
        // *this parameter moves that node's anchor*. `body_lean` already
        // satisfies that reading through `B_BODY_TRANSFORM`, so adding this
        // binding changes no answer anywhere.
        json!({
            "grid": [CAGE_ROWS, CAGE_COLUMNS],
            "id": B_BODY_DEFORMATION,
            "kind": "deformation",
            "parameter": P_BODY_LEAN,
            "target": N_BODY,
            "values": [
                cage_offsets(-2.0),
                cage_offsets(-1.0),
                cage_offsets(0.0),
                cage_offsets(0.5),
                cage_offsets(2.0),
                cage_offsets(3.0),
            ],
        }),
        // **Two `joint` bindings, on two joints of the one chain.** Several
        // driven joints are several bindings — one binding over a whole chain
        // could match its values to joints only by position, which is the
        // stored reference by position I3 forbids (`JNT-1`).
        //
        // Each names its joint by **identifier**, and neither identifier is
        // that joint's index in `joints`: the chain is authored 81, 83, 82, so
        // a build resolving a target by position reaches a different joint —
        // or none — rather than passing unchanged.
        //
        // **This one drives an angle and nothing else**, which is what *not
        // driven* looks like for a length: an absence, with no flag beside it
        // (`JNT-3`). The angle is written at every keypoint, including the one
        // where it changes nothing, because `0` is the contribution that
        // changes nothing for a quantity that composes by addition.
        json!({
            "id": B_JOINT_ANGLE,
            "kind": "joint",
            "parameter": P_BODY_LEAN,
            "target": CHAIN_JOINT_MID,
            "values": [
                {"angle": -0.25},
                {"angle": -0.2},
                {"angle": 0.0},
                {"angle": 0.05},
                {"angle": 0.25},
                {"angle": 0.3},
            ],
        }),
        // **And this one drives a length as well**, on a joint that is not the
        // chain's last — the last has no link leaving it, so a scale there
        // applies to nothing (`JNT-9`). A length is a *scale on the rest
        // length*, finite and strictly positive, and the contribution that
        // changes nothing is `1` because scales multiply.
        json!({
            "id": B_JOINT_LENGTH,
            "kind": "joint",
            "parameter": P_BODY_LEAN,
            "target": CHAIN_JOINT_ROOT,
            "values": [
                {"angle": 0.1, "length": 0.8},
                {"angle": 0.12, "length": 0.9},
                {"angle": 0.0, "length": 1.0},
                {"angle": -0.02, "length": 1.05},
                {"angle": -0.1, "length": 1.2},
                {"angle": -0.12, "length": 1.25},
            ],
        }),
        // **An `opacity` binding**, reading `mouth_open` — the one parameter
        // the transform and deformation bindings above do not read — against a
        // part that draws. One opacity per keypoint, and that parameter
        // declares two. Last, because `bindings` is in identifier order and
        // this one's is the highest.
        //
        // The values are factors the composition **multiplies**, so the one
        // that changes nothing is `1` rather than `0`; this one fades the
        // highlight as the mouth opens.
        json!({
            "id": B_HIGHLIGHT_OPACITY,
            "kind": "opacity",
            "parameter": P_MOUTH_OPEN,
            "target": N_HAIR_HIGHLIGHT,
            "values": [1.0, 0.4],
        }),
    ]
}

/// An animation carrying one track for each of two parameters.
///
/// **`end_behaviour` is written**, because `docs/format.md` states no default
/// for it and a field with no stated default is always written. It is the one
/// field of the 2026-11-28 animation round that `rigged` itself must carry:
/// every other one is absent in its default form, and `rigged` is the control
/// the variants below are read against.
///
/// So no track carries an `interpolation` — every segment here is linear, which
/// is the absent form, and `INTERP-2` asserts that an all-linear track stores
/// no mode anywhere. No animation carries `triggers`, no parameter carries an
/// `order`, and no parameter carries `mappable`, which is absent when true.
fn animations() -> Vec<Value> {
    vec![json!({
        "end_behaviour": END_LOOP,
        "id": A_IDLE,
        "name": "idle",
        "tracks": [
            {
                "blend_in_duration": 0.0,
                "blend_out_duration": 0.25,
                "id": TR_HEAD,
                "keyframes": [
                    {"time": 0.0, "value": [0.0]},
                    {"time": 0.5, "value": [0.5]},
                    {"time": 1.0, "value": [0.0]},
                ],
                "parameter": P_HEAD_TURN,
            },
            {
                "blend_in_duration": 0.0,
                "blend_out_duration": 0.1,
                "id": TR_LEAN,
                "keyframes": [
                    {"time": 0.0, "value": [0.0, 0.0]},
                    {"time": 1.0, "value": [0.5, 0.25]},
                ],
                "parameter": P_BODY_LEAN,
            },
        ],
    })]
}

/// A channel mapping from one named channel to a parameter no physics node
/// drives, with a response curve over the normalised channel.
///
/// `channel` and `response_curve` are lists because a mapping carries one of
/// each **per axis** of the parameter it feeds; `P_MOUTH_OPEN` declares one
/// axis, so each list holds one entry. `rigged:two-axis-mapping` is the
/// fixture where both hold two.
fn channel_mappings() -> Vec<Value> {
    vec![json!({
        "channel": ["mouth_open"],
        "id": CM_MOUTH,
        "parameter": P_MOUTH_OPEN,
        "response_curve": [{"points": [[0.0, 0.0], [0.5, 0.7], [1.0, 1.0]]}],
        "source": "",
    })]
}

/// `rigged` itself.
///
/// No `mirror_axes` key: the axes default to derived, and MAXIS-1 asserts the
/// base fixture stores none.
pub fn rigged() -> Doc {
    let mut root = Map::new();
    root.insert("animations".into(), Value::Array(animations()));
    root.insert("bindings".into(), Value::Array(bindings()));
    root.insert("channel_mappings".into(), Value::Array(channel_mappings()));
    root.insert("composition_mode".into(), json!("sum"));
    root.insert("gravity".into(), json!(1.6));
    root.insert("high_water_mark".into(), json!(HIGH_WATER_MARK));
    root.insert("id".into(), json!(PUPPET));
    root.insert("name".into(), json!("rigged"));
    root.insert("nodes".into(), Value::Array(nodes()));
    root.insert("parameters".into(), Value::Array(parameters()));
    root.insert("root".into(), json!(N_ROOT));
    root.insert("textures".into(), Value::Array(textures()));
    Doc::new(Value::Object(root))
}

/// `one-part`: the smallest puppet `docs/format.md` calls valid — a root that
/// contains, one part, one texture, nothing else.
///
/// README.md records why this is not literally "one root part": the format
/// requires the root to be a kind that contains.
pub fn one_part() -> Doc {
    let mut part = node(N_FACE, "part", "face", N_ROOT, identity());
    {
        let object = part.as_object_mut().unwrap();
        object.insert("texture".into(), json!(T_FACE));
        object.insert("mesh".into(), quad(64.0, 64.0));
        object.insert(
            "provenance".into(),
            provenance(
                "layer-face",
                "1f0a3c5d7e9b1d3f5a7c9e0b2d4f6a8c0e1b3d5f7a9c0e2b4d6f8a0c2e4b6d8f",
            ),
        );
    }
    let mut root = Map::new();
    root.insert("composition_mode".into(), json!("sum"));
    root.insert("high_water_mark".into(), json!(HIGH_WATER_MARK));
    root.insert("id".into(), json!(2));
    root.insert("name".into(), json!("one-part"));
    root.insert(
        "nodes".into(),
        json!([node(N_ROOT, "composite", "root", 0, identity()), part]),
    );
    root.insert("root".into(), json!(N_ROOT));
    root.insert(
        "textures".into(),
        json!([{
            "authored_size": [64, 64],
            "crop": [16, 12, 24, 20],
            "id": T_FACE,
            "name": "face",
        }]),
    );
    Doc::new(Value::Object(root))
}

/// `chain-folded`: a chain doubling back so two **non-adjacent** joints
/// coincide, with art beneath it. **Valid, and the converse `DEG-1` names.**
///
/// Arc length stays monotone along the polyline and no link has zero length, so
/// nothing a derivation divides by is zero. A build that refused every
/// coincident pair rather than every coincident *adjacent* pair turns this legal
/// folded strand into an unopenable file.
pub fn chain_folded() -> Doc {
    let mut part = node(N_FACE, "part", "strand", N_CHAIN, identity());
    {
        let object = part.as_object_mut().unwrap();
        object.insert("texture".into(), json!(T_FACE));
        object.insert("mesh".into(), quad(64.0, 64.0));
    }
    // Out and back: the first and the last joint share a rest position, and
    // every adjacent pair is a whole link apart.
    let chain = chain_node(
        N_CHAIN,
        "folded",
        N_ROOT,
        &[
            (CHAIN_JOINT_ROOT, [0.0, 0.0]),
            (CHAIN_JOINT_TIP, [0.0, 32.0]),
            (CHAIN_JOINT_MID, [24.0, 16.0]),
            (CHAIN_JOINT_MID + 1, [0.0, 0.0]),
        ],
    );

    let mut root = Map::new();
    root.insert("composition_mode".into(), json!("sum"));
    root.insert("high_water_mark".into(), json!(HIGH_WATER_MARK));
    root.insert("id".into(), json!(4));
    root.insert("name".into(), json!("chain-folded"));
    root.insert(
        "nodes".into(),
        json!([
            node(N_ROOT, "composite", "root", 0, identity()),
            chain,
            part,
        ]),
    );
    root.insert("root".into(), json!(N_ROOT));
    root.insert(
        "textures".into(),
        json!([{
            "authored_size": [64, 64],
            "crop": [16, 12, 24, 20],
            "id": T_FACE,
            "name": "face",
        }]),
    );
    Doc::new(Value::Object(root))
}

/// The puppet the install-work limit is built against: deformers nested to a
/// stated depth with art beneath all of them, and a **sparse two-dimensional
/// parameter** whose keypoints lie on a diagonal.
///
/// The two terms of the install charge, one fixture:
///
/// - `levels` nested cages, each a two-by-two grid, with one part beneath all of
///   them — *deformers nested to the declared cap with every vertex beneath all
///   of them*, which is `docs/concerns/security.md`'s worst-case legal file;
/// - `diagonal_keypoints` keypoints at `(i, i)`, which makes every coordinate on
///   both axes distinct and the derived grid maximally sparse. The fill solve is
///   cubic in rows plus columns, and this is where the charge actually lives: the
///   nesting term is in the hundreds and this one in the millions.
///
/// **No binding reads the diagonal parameter**, so the fixture carries the
/// factorisation term and not the per-binding one. A binding would have to carry
/// one entry per keypoint, which is a second large collection in the file for no
/// extra assertion.
///
/// Nothing here is a variant of [`rigged`]: the shape is a deep stack of
/// deformers and a parameter with more keypoints than `rigged` has nodes, and
/// imposing it on `rigged` would reshape the puppet every other fixture is a
/// variant of.
pub fn install_work_worst_case(levels: u64, diagonal_keypoints: u64) -> Doc {
    assert!(levels >= 1, "the root is a cage, so there is always one");
    // Numbered clear of `rigged`'s blocks, and clear of the textures in
    // particular: a cage sharing a texture's identifier is a duplicate, and the
    // fixture would be refused for that rather than for its install cost.
    const FIRST: u64 = 100;
    let mut nodes = Vec::new();
    for level in 0..levels {
        let id = FIRST + level;
        let parent = if level == 0 { 0 } else { id - 1 };
        nodes.push(cage_node(
            id,
            &format!("cage_{level}"),
            parent,
            2,
            2,
            CAGE_EXTENT,
        ));
    }
    let mut part = node(
        FIRST + levels,
        "part",
        "art",
        FIRST + levels - 1,
        identity(),
    );
    {
        let object = part.as_object_mut().expect("a node is an object");
        object.insert("texture".into(), json!(T_FACE));
        object.insert("mesh".into(), quad(64.0, 64.0));
    }
    nodes.push(part);

    let mut parameters = Vec::new();
    if diagonal_keypoints > 0 {
        let last = (diagonal_keypoints - 1) as f64;
        let keypoints: Vec<Value> = (0..diagonal_keypoints)
            .map(|step| {
                let at = step as f64;
                let mut keypoint = json!({"id": 1000 + step, "position": [at, at]});
                if step == 0 {
                    keypoint
                        .as_object_mut()
                        .expect("a keypoint is an object")
                        .insert("neutral".into(), json!(true));
                }
                keypoint
            })
            .collect();
        parameters.push(json!({
            "axes": [
                {"polarity": "unipolar", "range": [0.0, last]},
                {"polarity": "unipolar", "range": [0.0, last]},
            ],
            "id": P_HEAD_TURN,
            "keypoints": keypoints,
            "name": "diagonal",
        }));
    }

    let mut root = Map::new();
    root.insert("composition_mode".into(), json!("sum"));
    root.insert("high_water_mark".into(), json!(HIGH_WATER_MARK));
    root.insert("id".into(), json!(5));
    root.insert("name".into(), json!("install-work-worst-case"));
    root.insert("nodes".into(), Value::Array(nodes));
    if !parameters.is_empty() {
        root.insert("parameters".into(), Value::Array(parameters));
    }
    root.insert("root".into(), json!(FIRST));
    root.insert(
        "textures".into(),
        json!([{
            "authored_size": [64, 64],
            "crop": [16, 12, 24, 20],
            "id": T_FACE,
            "name": "face",
        }]),
    );
    Doc::new(Value::Object(root))
}

/// The puppet the **derived-influence** limit is built against: a stack of
/// cages with a fan of dense cages hanging beneath all of them.
///
/// The quantity is what install **keeps**, not how long it takes — one entry
/// per point-pass and one more per node-pass — so the shape that reaches it is
/// not the one `install_work_worst_case` is built on. That fixture's cost is a
/// sparse parameter's cubic fill solve and its tree is twelve points in all;
/// this one carries no parameter at all and is nothing but tree.
///
/// **A cage is the amplifier.** Its grid points are derived from its `rows` and
/// `columns`, so each node here is a hundred-odd bytes of JSON owning
/// [`DERIVED_INFLUENCE_CAGE_SIDE`] squared points, every one of which takes an
/// entry under each of the cages above it. The file is a few kilobytes and the
/// store it would keep is tens of megabytes, which is the amplification no
/// payload or parse-tree figure can see.
///
/// The `leaves` hang from the bottom of the stack rather than extending it:
/// a deeper stack would be refused by the nesting cap, and leaves beneath the
/// whole stack multiply by the same depth without adding to it.
pub fn derived_influence_worst_case(levels: u64, side: u64, leaves: u64) -> Doc {
    assert!(levels >= 1, "the root is a cage, so there is always one");
    // Numbered clear of `rigged`'s blocks, as `install_work_worst_case`'s are
    // and for the same reason.
    const FIRST: u64 = 100;
    let mut nodes = Vec::new();
    for level in 0..levels {
        let id = FIRST + level;
        let parent = if level == 0 { 0 } else { id - 1 };
        nodes.push(cage_node(
            id,
            &format!("cage_{level}"),
            parent,
            side,
            side,
            CAGE_EXTENT,
        ));
    }
    let deepest = FIRST + levels - 1;
    for leaf in 0..leaves {
        nodes.push(cage_node(
            FIRST + levels + leaf,
            &format!("leaf_{leaf}"),
            deepest,
            side,
            side,
            CAGE_EXTENT,
        ));
    }

    let mut part = node(FIRST + levels + leaves, "part", "art", deepest, identity());
    {
        let object = part.as_object_mut().expect("a node is an object");
        object.insert("texture".into(), json!(T_FACE));
        object.insert("mesh".into(), quad(64.0, 64.0));
    }
    nodes.push(part);

    let mut root = Map::new();
    root.insert("composition_mode".into(), json!("sum"));
    root.insert("high_water_mark".into(), json!(HIGH_WATER_MARK));
    root.insert("id".into(), json!(6));
    root.insert("name".into(), json!("derived-influence-over-limit"));
    root.insert("nodes".into(), Value::Array(nodes));
    root.insert("root".into(), json!(FIRST));
    root.insert(
        "textures".into(),
        json!([{
            "authored_size": [64, 64],
            "crop": [16, 12, 24, 20],
            "id": T_FACE,
            "name": "face",
        }]),
    );
    Doc::new(Value::Object(root))
}

/// The puppet the **cage-grid aggregate** is built against: a composite root
/// with a flat fan of cages beneath it, and one 2×2 cage more than the figure
/// admits.
///
/// **Flat is the point.** `install-work` and `derived-influence-bytes` are both
/// charges over *passes* — a point beneath a deformer — and nothing here is
/// beneath one, so this file charges **zero** under each of them. It charges
/// nothing a payload or parse-tree figure can see either: a cage's grid points
/// are derived from its `rows` and `columns`, so the file is a few kilobytes
/// and the geometry it would materialise is tens of megabytes. That
/// amplification, in a quantity every other limit is blind to, is why the
/// aggregate exists.
///
/// The `minimal` cage at the end is what carries it over, by four points — the
/// smallest a cage can add, since `cage-resolution-at-least-two` is the floor.
pub fn cage_grid_points_over_aggregate(full_cages: u64, side: u64) -> Doc {
    // Numbered clear of `rigged`'s blocks and of the textures, as
    // `install_work_worst_case`'s are and for the same reason.
    const FIRST: u64 = 100;
    let mut nodes = vec![node(FIRST, "composite", "root", 0, identity())];
    for cage in 0..full_cages {
        nodes.push(cage_node(
            FIRST + 1 + cage,
            &format!("cage_{cage}"),
            FIRST,
            side,
            side,
            CAGE_EXTENT,
        ));
    }
    let minimal = FIRST + 1 + full_cages;
    nodes.push(cage_node(minimal, "one_cell", FIRST, 2, 2, CAGE_EXTENT));

    let mut part = node(minimal + 1, "part", "art", FIRST, identity());
    {
        let object = part.as_object_mut().expect("a node is an object");
        object.insert("texture".into(), json!(T_FACE));
        object.insert("mesh".into(), quad(64.0, 64.0));
    }
    nodes.push(part);

    let mut root = Map::new();
    root.insert("composition_mode".into(), json!("sum"));
    root.insert("high_water_mark".into(), json!(HIGH_WATER_MARK));
    root.insert("id".into(), json!(7));
    root.insert("name".into(), json!("cage-grid-points-over-aggregate"));
    root.insert("nodes".into(), Value::Array(nodes));
    root.insert("root".into(), json!(FIRST));
    root.insert(
        "textures".into(),
        json!([{
            "authored_size": [64, 64],
            "crop": [16, 12, 24, 20],
            "id": T_FACE,
            "name": "face",
        }]),
    );
    Doc::new(Value::Object(root))
}

/// `superseded-part-deformer`: the stored shape format 2 replaced, declaring the
/// version that wrote it.
///
/// A part carrying a `chain_deformer` of its own, beneath a node whose kind is
/// spelled `mesh_group` — the two shapes `docs/format.md` lists as what the
/// major bump was for.
///
/// **The `mesh_group` token below is the only one left in this repository, and
/// it is deliberate.** It is a value in a superseded *file*, not a name for
/// anything this build has: the node kind is a **cage** everywhere the current
/// format reaches. Rewriting this token to `cage` would make the fixture a
/// 1.x file carrying a 2.x kind, which is a shape nobody ever wrote.
///
/// A 2.x build
/// refuses it on the major alone, before `puppet.json` is read at all, so what is
/// inside it is never parsed by our loader; it is written faithfully anyway so
/// that the file a person opens in a text editor is the shape its name claims
/// (`BRK-1`, and `docs/concerns/ops.md`'s *each superseded stored shape has a
/// committed fixture*).
///
/// **Frozen. Never rebuild this from [`rigged`].** `rigged` is the puppet at the
/// *current* version and tasks 2 to 4 of the deformation subsystem reshape it
/// into the cage, the chain-deformer node kind and the `joint` binding. A
/// fixture for the superseded shape derived from `rigged` would quietly become a
/// second copy of the current shape on the day the rename lands, and `BRK-1`
/// would stop testing anything — the same failure mode the catalogue's
/// *declaring a later version would make the criterion vacuous* note describes.
pub fn superseded_part_deformer() -> Doc {
    let mut body = node(N_BODY, "mesh_group", "body", N_ROOT, identity());
    body.as_object_mut().unwrap().insert(
        "mesh".into(),
        json!({
            "triangles": [[0, 1, 2], [0, 2, 3]],
            "uvs": [[0.0, 0.0], [128.0, 0.0], [128.0, 128.0], [0.0, 128.0]],
            "vertices": [[-64.0, -64.0], [64.0, -64.0], [64.0, 64.0], [-64.0, 64.0]],
        }),
    );

    let mut hair = node(
        N_HAIR,
        "part",
        "hair",
        N_BODY,
        transform(0.0, -40.0, 0.0, 1.0, 1.0),
    );
    {
        let object = hair.as_object_mut().unwrap();
        object.insert("texture".into(), json!(T_FACE));
        object.insert("mesh".into(), quad(48.0, 16.0));
        // The field 2.0 removed: a part owning its deformer.
        object.insert(
            "chain_deformer".into(),
            // Literals, not the constants `rigged` uses: this fixture is
            // frozen at the superseded shape, and a constant that moves with
            // `rigged` would drag it along.
            json!({
                "id": 80,
                "joints": [
                    {"id": 81, "position": [24.0, 0.0]},
                    {"id": 82, "position": [24.0, 6.0]},
                    {"id": 83, "position": [24.0, 12.0]},
                ],
            }),
        );
        object.insert(
            "provenance".into(),
            provenance(
                "layer-hair",
                "2b4d6f8a0c2e4b6d8f1f0a3c5d7e9b1d3f5a7c9e0b2d4f6a8c0e1b3d5f7a9c0e",
            ),
        );
    }

    let mut root = Map::new();
    root.insert("composition_mode".into(), json!("sum"));
    root.insert("high_water_mark".into(), json!(HIGH_WATER_MARK));
    root.insert("id".into(), json!(3));
    root.insert("name".into(), json!("superseded-part-deformer"));
    root.insert(
        "nodes".into(),
        json!([node(N_ROOT, "composite", "root", 0, identity()), body, hair]),
    );
    root.insert("root".into(), json!(N_ROOT));
    root.insert(
        "textures".into(),
        json!([{
            "authored_size": [64, 64],
            "crop": [16, 12, 24, 20],
            "id": T_FACE,
            "name": "face",
        }]),
    );
    Doc::new(Value::Object(root))
}

/// A puppet in the shape major 2 admitted: a track carrying `blend_duration`.
///
/// **Frozen, and built from literals for the reason [`superseded_part_deformer`]
/// is** — the fixture is for *that* stored shape. Deriving it from `rigged`
/// would make a later change to `rigged` put a shape no major-2 build ever
/// wrote inside a file declaring major 2, and the fixture would go on passing
/// while asserting about a file that never existed.
///
/// The body is **never read**: the version rule refuses the file before
/// `puppet.json` is parsed, which is the whole of `VER-7`. What it is for is
/// the reader of the corpus, who should be able to see what the shape was.
pub fn superseded_blend_duration() -> Doc {
    let mut root = Map::new();
    root.insert("composition_mode".into(), json!("sum"));
    root.insert("high_water_mark".into(), json!(HIGH_WATER_MARK));
    root.insert("id".into(), json!(3));
    root.insert("name".into(), json!("superseded-blend-duration"));
    root.insert(
        "nodes".into(),
        json!([node(N_ROOT, "composite", "root", 0, identity())]),
    );
    root.insert("root".into(), json!(N_ROOT));
    // A texture, because every well-formed fixture in this corpus carries a
    // payload — the archive is ordinary in every way but its version, which is
    // what makes the refusal legible as a version refusal and not as a reader
    // tripping over something else.
    root.insert(
        "textures".into(),
        json!([{
            "authored_size": [64, 64],
            "crop": [16, 12, 24, 20],
            "id": T_FACE,
            "name": "face",
        }]),
    );
    root.insert(
        "parameters".into(),
        json!([{
            "axes": [{"maximum": 1.0, "minimum": -1.0, "neutral": 0.0}],
            "id": 60,
            "keypoints": [[-1.0], [0.0], [1.0]],
            "name": "head_turn",
        }]),
    );
    root.insert(
        "animations".into(),
        json!([{
            "end_behaviour": "release",
            "id": 70,
            "name": "idle",
            "tracks": [{
                // The field major 3 renamed. A literal, not a constant: this
                // spelling must not move when the current one does.
                "blend_duration": 0.25,
                "id": 71,
                "keyframes": [
                    {"time": 0.0, "value": [0.0]},
                    {"time": 1.0, "value": [0.5]},
                ],
                "parameter": 60,
            }],
        }]),
    );
    Doc::new(Value::Object(root))
}

// ------------------------------------------------- the render stage's corpus

/// Identifiers the render fixtures use, in a block of their own.
pub const NR_ROOT: u64 = 1700;
pub const NR_A: u64 = 1701;
pub const NR_B: u64 = 1702;
pub const NR_C: u64 = 1703;
pub const NR_TARGET: u64 = 1704;
pub const NR_VEIL: u64 = 1705;
pub const NR_VEIL_TWO: u64 = 1706;
pub const NR_CONTROL: u64 = 1707;
pub const NR_PARENT: u64 = 1708;
pub const NR_CHILD: u64 = 1709;
pub const PR_REVEAL: u64 = 1720;
pub const KR_NEUTRAL: u64 = 1721;
pub const KR_FAR: u64 = 1722;
pub const BR_VEIL: u64 = 1723;

/// How far `masked`'s veil moves along x between its two keypoints.
///
/// A whole-number shift so that the committed sample points are exact, and
/// large enough that the veil's rest region and its driven region are
/// **disjoint** in x — a build resolving the mask against rest geometry then
/// disagrees at every one of them rather than at a few.
pub const VEIL_SHIFT: f64 = 60.0;

/// The side of a veil's square region, and of the masked part's.
pub const VEIL_SIDE: f64 = 40.0;
pub const TARGET_SIDE: f64 = 100.0;

fn render_root(name: &str, id: u64, nodes: Value, textures: Value) -> Doc {
    let mut root = Map::new();
    root.insert("composition_mode".into(), json!("sum"));
    root.insert("high_water_mark".into(), json!(HIGH_WATER_MARK));
    root.insert("id".into(), json!(id));
    root.insert("name".into(), json!(name));
    root.insert("nodes".into(), nodes);
    root.insert("root".into(), json!(NR_ROOT));
    root.insert("textures".into(), textures);
    Doc::new(Value::Object(root))
}

/// One texture record, cropped to its whole authored rectangle.
fn whole_texture(id: u64, name: &str, width: u64, height: u64) -> Value {
    json!({
        "authored_size": [width, height],
        "crop": [0, 0, width, height],
        "id": id,
        "name": name,
    })
}

/// A part at a stated position, with a rectangular mesh of a stated size.
///
/// The mesh's `uvs` span the same rectangle as its vertices, so the texture a
/// part of this shape references is authored at exactly this size and is drawn
/// once across it.
fn rect_part(
    id: u64,
    name: &str,
    parent: u64,
    at: [f64; 2],
    size: [f64; 2],
    texture: u64,
) -> Value {
    let mut value = node(
        id,
        "part",
        name,
        parent,
        transform(at[0], at[1], 0.0, 1.0, 1.0),
    );
    {
        let object = value.as_object_mut().expect("a node is an object");
        object.insert("texture".into(), json!(texture));
        object.insert("mesh".into(), quad(size[0], size[1]));
    }
    value
}

/// A part at a stated position, with a square mesh of a stated side.
fn square_part(id: u64, name: &str, parent: u64, at: [f64; 2], side: f64, texture: u64) -> Value {
    rect_part(id, name, parent, at, [side, side], texture)
}

/// `y-pair`: two parts with identical meshes, one translated from the other by
/// a **positive `y`** in puppet space.
///
/// Puppet space has `+y` downward (`docs/evaluation.md`, *The axis
/// convention*), and the render stage introduces no flip of its own — any flip
/// in a frame is in the transform the application supplied (`CONV-3`,
/// `CONV-8`).
///
/// **Which wrong build this separates:** one that flips `y` inside the stage.
/// Every other structural assertion in `platform-acceptance.md` passes
/// unchanged under a vertical flip, which is what this fixture exists to stop.
/// The two parts are otherwise identical, so a difference in the frame can only
/// be the translation.
pub fn y_pair() -> Doc {
    let nodes = json!([
        node(NR_ROOT, "composite", "root", 0, identity()),
        square_part(NR_A, "upper", NR_ROOT, [0.0, 0.0], 32.0, T_FACE),
        square_part(NR_B, "lower", NR_ROOT, [0.0, 64.0], 32.0, T_FACE),
    ]);
    render_root(
        "y-pair",
        3100,
        nodes,
        json!([whole_texture(T_FACE, "face", 32, 32)]),
    )
}

/// `transform-chain`: a rotated, **non-uniformly scaled** parent over a
/// translated, rotated child, with a part whose vertices sit at known
/// positions.
///
/// **Which wrong builds this separates.** A child's accumulated transform is
/// `above * own` with a **column-major** linear part (`docs/evaluation.md`,
/// *5–6*). Three plausible readings disagree here and agree on a simpler
/// fixture:
///
/// - the **other multiplication order**, which agrees wherever the ancestor is
///   unrotated or its scale uniform — so the parent is rotated **and** scaled
///   non-uniformly;
/// - a **transposed linear part**, which agrees for every symmetric matrix — so
///   the composed linear part has to be asymmetric, which a rotation under a
///   non-uniform scale makes it;
/// - a build composing a **translation-rotation-scale triple** rather than a
///   matrix product, which cannot represent the shear an ancestor with
///   non-uniform scale and a rotated descendant produce.
///
/// **The angles are radians**, which is what `docs/format.md` states for every
/// angle in a puppet file — a node transform's `rotation` and a joint's
/// `angle` alike. This fixture was authored before that was written down and
/// carried degrees; nothing in the file says which, which is why the rule
/// needed stating rather than inferring.
///
/// **The expected vertices are not committed here, and the row that said they
/// would be was wrong.** A rotation's sine and cosine are not exact in `f32`
/// — `90°` in radians has a cosine of about `−4.4e−8` rather than `0` — so a
/// committed vertex list would be a committed rounding, and an equality against
/// it would fail a correct build. What is committed is the **inputs**: the
/// angles, the scales and the translations, in the expectation block. The
/// criterion derives the expectation from the stated composition rule, which is
/// the thing under test, using the same precision the pass evaluates in.
pub fn transform_chain() -> Doc {
    let parent = node(
        NR_PARENT,
        "composite",
        "parent",
        NR_ROOT,
        transform(10.0, -20.0, 0.5, 2.0, 0.5),
    );
    let child = node(
        NR_CHILD,
        "composite",
        "child",
        NR_PARENT,
        transform(40.0, 0.0, 0.25, 1.0, 1.0),
    );
    let mut part = square_part(NR_A, "art", NR_CHILD, [0.0, 0.0], 16.0, T_FACE);
    part.as_object_mut()
        .expect("a node is an object")
        .insert("transform".into(), identity());

    render_root(
        "transform-chain",
        3101,
        json!([
            node(NR_ROOT, "composite", "root", 0, identity()),
            parent,
            child,
            part,
        ]),
        json!([whole_texture(T_FACE, "face", 16, 16)]),
    )
}

/// `textures-few` and `textures-many`: equal part counts, equal meshes, equal
/// tree shape, differing only in how many **distinct** textures the parts
/// reference.
///
/// **Which wrong build the pair separates:** one that scans the texture list or
/// the prepared set per part, which is free on a fixture with one texture and
/// linear in the rig (`LOOP-2`). The counter asserted is **iterations**, not
/// evaluations, and the assertion is an equality between the two fixtures
/// rather than a number — a per-part scan makes `textures-many` cost more than
/// `textures-few` while every per-frame work assertion passes.
pub fn texture_pair(name: &str, id: u64, distinct: bool) -> Doc {
    let references = if distinct {
        [T_FACE, T_HAIR, T_MASK]
    } else {
        [T_FACE, T_FACE, T_FACE]
    };
    let nodes = json!([
        node(NR_ROOT, "composite", "root", 0, identity()),
        square_part(NR_A, "one", NR_ROOT, [0.0, 0.0], 24.0, references[0]),
        square_part(NR_B, "two", NR_ROOT, [32.0, 0.0], 24.0, references[1]),
        square_part(NR_C, "three", NR_ROOT, [64.0, 0.0], 24.0, references[2]),
    ]);
    // Only the textures a part references are carried: an unreferenced one is
    // valid but would make the two fixtures differ in a second way.
    let mut textures = vec![whole_texture(T_FACE, "face", 24, 24)];
    if distinct {
        textures.push(whole_texture(T_HAIR, "hair", 24, 24));
        textures.push(whole_texture(T_MASK, "veil", 24, 24));
    }
    render_root(name, id, nodes, Value::Array(textures))
}

/// The payloads `textures` needs, for whichever of the two it is.
pub fn texture_payloads_for(distinct: bool) -> Vec<(u64, Vec<u8>)> {
    let all = texture_payloads();
    if distinct { all } else { vec![all[0].clone()] }
}

/// `masked`: a part masked by a second part whose **evaluated** geometry moves
/// while its rest geometry does not, and a third, unmasked part covering the
/// same extent as a control.
///
/// **Which wrong build this separates:** one that resolves a mask against
/// **rest** geometry. The two readings agree at the neutral keypoint and
/// nowhere else, which is the failure a rigger sees only in motion — so a
/// fixture whose mask never moves cannot fail the criterion at all.
///
/// **The veil moves by a deformation binding, not beneath a driven cage.** The
/// row specified a cage; building it showed the cage buys nothing the criterion
/// needs. What `DRAW-6` separates is *evaluated* from *rest*, and a deformation
/// binding moves evaluated geometry while leaving rest geometry alone exactly
/// as a cage does — with an offset per vertex that is hand-derivable in one
/// line, where a cage's bilinear weights are not. A fixture whose expectation
/// needs a derivation nobody can check is a fixture whose expectation nobody
/// checks.
///
/// # The regions, and the committed points
///
/// The veil is a square of side `40` at the origin, shifted `+60` in x at the
/// far keypoint, so its rest region and its driven region are **disjoint**:
///
/// ```text
/// neutral   veil covers [0, 40] × [0, 40]
/// driven    veil covers [60, 100] × [0, 40]
/// ```
///
/// Three sample points, in target pixels under an identity framing:
///
/// | Point | At the neutral keypoint | Driven |
/// |---|---|---|
/// | `(10, 10)` | admitted | excluded |
/// | `(30, 30)` | admitted | excluded |
/// | `(80, 10)` | excluded | admitted |
///
/// The third is what the row did not ask for and is worth having: two points
/// that both go from admitted to excluded are also satisfied by a build whose
/// mask merely **shrinks**, and the third one fails that build.
pub fn masked() -> Doc {
    let target = square_part(
        NR_TARGET,
        "target",
        NR_ROOT,
        [0.0, 0.0],
        TARGET_SIDE,
        T_FACE,
    );
    let mut target = target;
    target
        .as_object_mut()
        .expect("a node is an object")
        .insert("masks".into(), json!([{"source": NR_VEIL}]));

    let nodes = json!([
        node(NR_ROOT, "composite", "root", 0, identity()),
        target,
        square_part(NR_VEIL, "veil", NR_ROOT, [0.0, 0.0], VEIL_SIDE, T_MASK),
        square_part(
            NR_CONTROL,
            "control",
            NR_ROOT,
            [0.0, 0.0],
            TARGET_SIDE,
            T_FACE
        ),
    ]);

    let mut doc = render_root(
        "masked",
        3102,
        nodes,
        json!([
            whole_texture(T_FACE, "face", 100, 100),
            whole_texture(T_MASK, "veil", 40, 40),
        ]),
    );
    doc.obj().insert(
        "parameters".into(),
        json!([{
            "axes": [{"polarity": "unipolar", "range": [0.0, 1.0]}],
            "id": PR_REVEAL,
            "keypoints": [
                {"id": KR_NEUTRAL, "neutral": true, "position": [0.0]},
                {"id": KR_FAR, "position": [1.0]},
            ],
            "name": "reveal",
        }]),
    );
    doc.obj().insert(
        "bindings".into(),
        json!([{
            "id": BR_VEIL,
            "kind": "deformation",
            "parameter": PR_REVEAL,
            "target": NR_VEIL,
            "values": [
                [[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [0.0, 0.0]],
                [
                    [VEIL_SHIFT, 0.0],
                    [VEIL_SHIFT, 0.0],
                    [VEIL_SHIFT, 0.0],
                    [VEIL_SHIFT, 0.0],
                ],
            ],
        }]),
    );
    doc
}

/// `masked:two`: a node carrying **two** masks whose hard-edged regions overlap
/// partially, with four committed sample points.
///
/// **Which wrong builds this separates.** Several masks on one node **union**
/// (`DRAW-10`), and the four points are chosen so that each candidate rule
/// answers differently somewhere:
///
/// ```text
/// veil   covers [0, 40]  × [0, 40]
/// second covers [20, 60] × [20, 60]
/// ```
///
/// | Point | Union | Intersection | Last mask only |
/// |---|---|---|---|
/// | `(30, 30)` — inside both | admitted | admitted | admitted |
/// | `(10, 10)` — inside the first | admitted | **excluded** | **excluded** |
/// | `(50, 50)` — inside the second | admitted | **excluded** | admitted |
/// | `(80, 80)` — outside both | excluded | excluded | excluded |
///
/// Intersecting is the other obvious reading and looks correct on every fixture
/// carrying one mask; keeping only the last mask read agrees with the union
/// wherever the masks nest, which is why neither region contains the other.
pub fn masked_two() -> Doc {
    let mut target = square_part(
        NR_TARGET,
        "target",
        NR_ROOT,
        [0.0, 0.0],
        TARGET_SIDE,
        T_FACE,
    );
    target.as_object_mut().expect("a node is an object").insert(
        "masks".into(),
        json!([{"source": NR_VEIL}, {"source": NR_VEIL_TWO}]),
    );

    let nodes = json!([
        node(NR_ROOT, "composite", "root", 0, identity()),
        target,
        square_part(NR_VEIL, "veil", NR_ROOT, [0.0, 0.0], VEIL_SIDE, T_MASK),
        square_part(
            NR_VEIL_TWO,
            "second",
            NR_ROOT,
            [20.0, 20.0],
            VEIL_SIDE,
            T_MASK
        ),
    ]);

    let mut doc = render_root(
        "masked-two",
        3103,
        nodes,
        json!([
            whole_texture(T_FACE, "face", 100, 100),
            whole_texture(T_MASK, "veil", 40, 40),
        ]),
    );
    doc.obj().insert("name".into(), json!("masked:two"));
    doc
}

pub const NR_GROUP: u64 = 1710;
pub const NR_INNER: u64 = 1711;
pub const NR_SINGULAR: u64 = 1712;
pub const NR_DEEP_A: u64 = 1713;
pub const NR_DEEP_B: u64 = 1714;
pub const NR_DEEP_C: u64 = 1715;
pub const NR_SHARED: u64 = 1716;
pub const PR_FADE: u64 = 1730;
pub const KR_FADE_HALF: u64 = 1731;
pub const KR_FADE_FULL: u64 = 1732;
pub const BR_FADE: u64 = 1733;

/// The opacity a group carries at its neutral keypoint.
pub const GROUP_OPACITY: f64 = 0.5;

/// A parameter with two keypoints: the neutral one, and one at **exactly
/// one**.
///
/// The far keypoint is `1.0` deliberately. `DRAW-16`'s clause that matters is
/// that driving a composite's opacity **to exactly one** leaves its offscreen
/// pass in place — flattening is decided from what the puppet *can reach* and
/// never from what a frame holds — and a parameter that stops short of one
/// cannot exercise it.
fn fade_parameter() -> Value {
    json!({
        "axes": [{"polarity": "unipolar", "range": [0.0, 1.0]}],
        "id": PR_FADE,
        "keypoints": [
            {"id": KR_FADE_HALF, "neutral": true, "position": [0.0]},
            {"id": KR_FADE_FULL, "position": [1.0]},
        ],
        "name": "fade",
    })
}

/// An `opacity` binding whose contributions are [`GROUP_OPACITY`] and one.
///
/// **Contributions, not values the node takes.** An opacity binding multiplies
/// the node's stored opacity rather than replacing it, so a node storing one
/// composes to `GROUP_OPACITY` at the near keypoint and to **exactly one** at
/// the far one — which is what `DRAW-16` needs and what a node storing
/// `GROUP_OPACITY` could never reach.
fn fade_binding(target: u64) -> Value {
    json!({
        "id": BR_FADE,
        "kind": "opacity",
        "parameter": PR_FADE,
        "target": target,
        "values": [GROUP_OPACITY, 1.0],
    })
}

/// `grouped`: a cage root holding a **composite at an opacity below one**,
/// which holds two fully opaque parts whose meshes overlap.
///
/// **Which wrong builds this separates, and why `rigged` cannot.** `rigged`'s
/// root composite carries `screen` **and** an opacity below one, so it is
/// non-flattenable for two independent reasons and nothing drives its opacity.
/// A test that drove every parameter on `rigged` therefore never moves that
/// composite's opacity at all, and would still see a pass if it did — because
/// of the blend mode. This composite carries **`normal`, no mask, and an
/// opacity that is the only reason it is not flattened**, driven to **exactly
/// one**: the single case in which a build deciding flattening per frame
/// differs from one deciding it at install.
///
/// The group's opacity is also what makes the grouping observable at all:
/// composed once, the overlap shows the upper part at that opacity; composed
/// per member, it shows one semi-transparent part through another. That is
/// `DRAW-5`, whose structural half is the pass and whose picture half is a
/// gate.
pub fn grouped() -> Doc {
    // **The stored opacity is one and the binding is what goes below it.** An
    // `opacity` binding **multiplies** the stored value (`docs/evaluation.md`
    // stage 4), so a group storing `0.5` and binding `[0.5, 1.0]` composes to
    // `0.5` at both ends and never reaches one — which is the clause `DRAW-16`
    // turns on. Storing one instead also makes the fixture harder: the stored
    // value alone would flatten this composite, and only what the binding can
    // **reach** keeps its pass.
    let group = node(NR_GROUP, "composite", "group", NR_ROOT, identity());

    let nodes = json!([
        cage_node(NR_ROOT, "root", 0, CAGE_ROWS, CAGE_COLUMNS, CAGE_EXTENT),
        group,
        square_part(NR_A, "under", NR_GROUP, [0.0, 0.0], 60.0, T_FACE),
        square_part(NR_B, "over", NR_GROUP, [30.0, 30.0], 60.0, T_FACE),
    ]);
    let mut doc = render_root(
        "grouped",
        3106,
        nodes,
        json!([whole_texture(T_FACE, "face", 60, 60)]),
    );
    doc.obj()
        .insert("parameters".into(), json!([fade_parameter()]));
    doc.obj()
        .insert("bindings".into(), json!([fade_binding(NR_GROUP)]));
    doc
}

/// `grouped:flat`: the same cage root, the same two parts, the same overlap,
/// with **no composite** — the two parts carrying the group's opacity each
/// instead.
///
/// One structural difference from [`grouped`] and no other, chosen so that a
/// build treating a composite as a plain container produces this file's
/// picture from that one's.
pub fn grouped_flat() -> Doc {
    let mut under = square_part(NR_A, "under", NR_ROOT, [0.0, 0.0], 60.0, T_FACE);
    let mut over = square_part(NR_B, "over", NR_ROOT, [30.0, 30.0], 60.0, T_FACE);
    for part in [&mut under, &mut over] {
        part.as_object_mut()
            .expect("a node is an object")
            .insert("opacity".into(), json!(GROUP_OPACITY));
    }
    let nodes = json!([
        cage_node(NR_ROOT, "root", 0, CAGE_ROWS, CAGE_COLUMNS, CAGE_EXTENT),
        under,
        over,
    ]);
    render_root(
        "grouped-flat",
        3107,
        nodes,
        json!([whole_texture(T_FACE, "face", 60, 60)]),
    )
}

/// `masked:composite`: a **composite** masked by one part, holding two opaque
/// parts whose meshes overlap.
///
/// **Which wrong build this separates:** one that expands a mask on a composite
/// into a mask on each of its members. The two are not equivalent — where the
/// mask has soft edges and the group's parts overlap, masking the members
/// separately applies the mask's partial alpha twice and leaves a seam
/// (`docs/requirements/puppet.md`). The structural half is assertable and is
/// what this pair is for: the composite's restriction is carried on the
/// **composition back**, after its members have composed, and the members'
/// own draws carry none. The seam itself is a claim about values and is a gate.
pub fn masked_composite(on_members: bool) -> Doc {
    let mut group = node(NR_GROUP, "composite", "group", NR_ROOT, identity());
    group
        .as_object_mut()
        .expect("a node is an object")
        .insert("opacity".into(), json!(GROUP_OPACITY));
    let mut under = square_part(NR_A, "under", NR_GROUP, [0.0, 0.0], 60.0, T_FACE);
    let mut over = square_part(NR_B, "over", NR_GROUP, [30.0, 30.0], 60.0, T_FACE);

    let entry = json!([{"source": NR_VEIL}]);
    if on_members {
        for part in [&mut under, &mut over] {
            part.as_object_mut()
                .expect("a node is an object")
                .insert("masks".into(), entry.clone());
        }
    } else {
        group
            .as_object_mut()
            .expect("a node is an object")
            .insert("masks".into(), entry);
    }

    let nodes = json!([
        cage_node(NR_ROOT, "root", 0, CAGE_ROWS, CAGE_COLUMNS, CAGE_EXTENT),
        group,
        under,
        over,
        square_part(NR_VEIL, "veil", NR_ROOT, [0.0, 0.0], VEIL_SIDE, T_MASK),
    ]);
    let (name, id) = if on_members {
        ("masked-members", 3109)
    } else {
        ("masked-composite", 3108)
    };
    render_root(
        name,
        id,
        nodes,
        json!([
            whole_texture(T_FACE, "face", 60, 60),
            whole_texture(T_MASK, "veil", 40, 40),
        ]),
    )
}

/// `render-variety`: one puppet exercising the render stage's whole variety at
/// once.
///
/// **Which wrong build this separates:** one that allocates on a path the
/// per-stage tests never combine. `concerns/performance.md` carries the entry
/// this answers to, and it exists precisely because the existing assertions
/// each cover one path and a release blend, a Bézier segment and a physics node
/// had never run together. The same argument reaches the render stage: a
/// composite inside a composite, a masked part inside the inner one, every
/// blend mode, a driven opacity, two parts sharing a texture, an **inert**
/// deformer and a node whose composed transform is **not finite** have never
/// been recorded in one frame.
///
/// The non-finite transform is reached by **nesting finite scales that
/// overflow when they compose** — each stored value is finite and the file is
/// valid, which a stored infinity would not be (`VAL-6`, `VAL-18`). The inert
/// deformer is a cage whose own transform has a zero scale on one axis, which
/// `rigged:cage-singular` already establishes is **valid and inert** rather
/// than refused (`DEG-2`).
pub fn render_variety() -> Doc {
    let mut group = node(NR_GROUP, "composite", "group", NR_ROOT, identity());
    group
        .as_object_mut()
        .expect("a node is an object")
        .insert("opacity".into(), json!(GROUP_OPACITY));

    let mut inner = node(NR_INNER, "composite", "inner", NR_GROUP, identity());
    {
        let object = inner.as_object_mut().expect("a node is an object");
        object.insert("blend_mode".into(), json!("multiply"));
        object.insert("opacity".into(), json!(0.75));
    }

    // A masked part inside the inner composite, and the part that masks it.
    let mut masked_part = square_part(NR_TARGET, "masked", NR_INNER, [0.0, 0.0], 48.0, T_FACE);
    masked_part
        .as_object_mut()
        .expect("a node is an object")
        .insert("masks".into(), json!([{"source": NR_VEIL}]));

    // Every blend mode, each used by something: `multiply` on the inner
    // composite above, `screen` here, `normal` by absence on the rest.
    let mut screened = square_part(NR_C, "screened", NR_INNER, [12.0, 12.0], 48.0, T_HAIR);
    screened
        .as_object_mut()
        .expect("a node is an object")
        .insert("blend_mode".into(), json!("screen"));

    // Two parts sharing one texture.
    let shared = square_part(NR_SHARED, "shared", NR_GROUP, [60.0, 0.0], 48.0, T_HAIR);

    // A cage whose own transform is singular: inert, and valid.
    let mut singular = cage_node(
        NR_SINGULAR,
        "singular",
        NR_ROOT,
        CAGE_ROWS,
        CAGE_COLUMNS,
        CAGE_EXTENT,
    );
    singular
        .as_object_mut()
        .expect("a node is an object")
        .insert("transform".into(), transform(0.0, 0.0, 0.0, 0.0, 1.0));
    let under_singular = square_part(NR_A, "inert", NR_SINGULAR, [0.0, 0.0], 24.0, T_FACE);

    // Three nested scales, each finite and each representable, whose product
    // leaves `f32`: the composed transform is not finite and the tree stage's
    // fallback fires.
    let huge = transform(0.0, 0.0, 0.0, 1.0e30, 1.0e30);
    let deep_a = node(NR_DEEP_A, "composite", "deep-a", NR_ROOT, huge.clone());
    let deep_b = node(NR_DEEP_B, "composite", "deep-b", NR_DEEP_A, huge.clone());
    let deep_c = node(NR_DEEP_C, "composite", "deep-c", NR_DEEP_B, huge);
    let overflowed = square_part(NR_B, "overflowed", NR_DEEP_C, [0.0, 0.0], 24.0, T_FACE);

    let nodes = json!([
        cage_node(NR_ROOT, "root", 0, CAGE_ROWS, CAGE_COLUMNS, CAGE_EXTENT),
        group,
        inner,
        masked_part,
        screened,
        shared,
        square_part(NR_VEIL, "veil", NR_ROOT, [0.0, 0.0], VEIL_SIDE, T_MASK),
        singular,
        under_singular,
        deep_a,
        deep_b,
        deep_c,
        overflowed,
    ]);

    let mut doc = render_root(
        "render-variety",
        3110,
        nodes,
        json!([
            whole_texture(T_FACE, "face", 48, 48),
            whole_texture(T_HAIR, "hair", 48, 48),
            whole_texture(T_MASK, "veil", 40, 40),
        ]),
    );
    doc.obj()
        .insert("parameters".into(), json!([fade_parameter()]));
    doc.obj()
        .insert("bindings".into(), json!([fade_binding(NR_TARGET)]));
    doc
}

/// A plain part for the fixtures that need bulk: a square of a fixed side,
/// stepped along x so that no two share a position.
pub fn spare_part(id: u64, parent: u64, step: u64) -> Value {
    square_part(id, "spare", parent, [8.0 * step as f64, 120.0], 8.0, T_FACE)
}

// ----------------------------------------------------- `legible`, for a person

// The gate fixture's own identifiers. A separate block from the render
// corpus's `NR_`/`PR_` names above because nothing is shared with it: this
// puppet is read by a person and by no criterion.
pub const NL_BACK: u64 = 1740;
pub const NL_MIDDLE: u64 = 1741;
pub const NL_FRONT: u64 = 1742;
/// The disc whose mask entry is **not** inverted: it keeps only what the mask
/// covers.
pub const NL_RESTRICTED: u64 = 1743;
pub const NL_RESTRICTED_CORNER: u64 = 1744;
/// The disc whose mask entry **is** inverted: it keeps everything the mask
/// does not cover.
pub const NL_COMPLEMENT: u64 = 1745;
pub const NL_COMPLEMENT_CORNER: u64 = 1746;
pub const NL_BACKDROP: u64 = 1747;
pub const NL_GROUP: u64 = 1748;
pub const NL_UNDER: u64 = 1749;
pub const NL_OVER: u64 = 1750;

pub const TL_CYAN: u64 = 1760;
pub const TL_YELLOW: u64 = 1761;
pub const TL_MAGENTA: u64 = 1762;
pub const TL_RED_DISC: u64 = 1763;
pub const TL_BLUE_DISC: u64 = 1764;
pub const TL_BLUE: u64 = 1765;
pub const TL_CORNER: u64 = 1766;
pub const TL_BACKDROP: u64 = 1767;

/// The side of every square and every disc in `legible`, in puppet space and
/// in its texture's authored pixels — the two are equal, so a part's artwork
/// is drawn at its authored scale and a shape's edge is the mesh's edge.
pub const LEGIBLE_SIDE: u64 = 80;
/// The side of the square region each mask part covers: **a quarter of a
/// disc's bounding box**, placed over its top-left quadrant.
///
/// A quarter rather than a half because the two readings then produce shapes
/// that cannot be mistaken for one another — a wedge, and a disc with a square
/// bite out of it — where two half-discs differ only in which way they face.
pub const LEGIBLE_CORNER: u64 = LEGIBLE_SIDE / 2;
/// The backdrop behind the group: wide enough to sit under both members with
/// a margin, so every texel of the overlap is composed over one known colour.
pub const LEGIBLE_BACKDROP: [u64; 2] = [220, 110];
/// The opacity the group reaches, as a composite in `legible` and as a value
/// on each member in `legible:flat`.
pub const LEGIBLE_GROUP_OPACITY: f64 = 0.5;

/// Where each of `legible`'s parts sits, in puppet space with **`+y`
/// downward**.
///
/// Three clusters, far enough apart that a part is identified on its own and
/// overlapped enough inside a cluster that order is observable — which is the
/// tension this layout exists to resolve.
const LEGIBLE_BACK: [f64; 2] = [0.0, 0.0];
const LEGIBLE_MIDDLE: [f64; 2] = [55.0, 10.0];
const LEGIBLE_FRONT: [f64; 2] = [110.0, 20.0];
const LEGIBLE_RESTRICTED: [f64; 2] = [240.0, 0.0];
const LEGIBLE_COMPLEMENT: [f64; 2] = [350.0, 0.0];
const LEGIBLE_BACKDROP_AT: [f64; 2] = [105.0, 180.0];
const LEGIBLE_UNDER: [f64; 2] = [125.0, 195.0];
const LEGIBLE_OVER: [f64; 2] = [175.0, 195.0];

/// The colours `legible`'s parts carry, as straight-alpha sRGB.
///
/// **Every channel is `0` or `255`, deliberately.** The viewer presents a
/// linear-light frame and an X11 compositor reads it as encoded
/// (`docs/runtime.md`, *The frame has one convention*), which darkens every
/// intermediate value and leaves those two alone. A colour built from them is
/// the colour on the desktop that it is in the file, so what a person is asked
/// to name is the puppet rather than the capture route.
///
/// **No distinction here is red against green.** The pairs that actually touch
/// are blue-ish against yellow-ish, which is the axis the common colour-vision
/// deficiencies leave intact; where two colours could still be confused, the
/// parts carrying them do not overlap and their shapes differ.
pub const CYAN: [u8; 3] = [0, 255, 255];
pub const YELLOW: [u8; 3] = [255, 255, 0];
pub const MAGENTA: [u8; 3] = [255, 0, 255];
pub const RED: [u8; 3] = [255, 0, 0];
pub const BLUE: [u8; 3] = [0, 0, 255];
pub const WHITE: [u8; 3] = [255, 255, 255];

/// `legible`: the fixture built to be **looked at**, and the only one that is.
///
/// **Why it exists.** S5's gate asks a person to confirm draw order, a
/// restriction and a group composited as a group from captures, and the corpus
/// made that impossible rather than merely hard. Every other fixture's texture
/// is one pattern — a checkerboard whose red and green ramp by position and
/// seed — so two parts differ by a colour offset; and in `rigged` the three
/// parts whose stacking the gate turns on reference **one texture**, at nearly
/// one position. Telling those apart by eye is not difficult, it is
/// impossible, and no amount of looking fixes it.
///
/// So: one flat colour and one plain shape per part, and three clusters a
/// sentence can name.
///
/// | Cluster | Parts | What a person reads off it |
/// |---|---|---|
/// | Draw order | `back` cyan square, `middle` yellow square, `front` magenta square, cascading | Each square is over the one before it. Nothing else in the picture is cyan, yellow or magenta |
/// | The restriction | `restricted` red disc, `complement` blue disc, each with one mask over its **top-left quarter** | The red one keeps that quarter and nothing else; the blue one keeps everything **but** it. Side by side the two shapes make a whole disc |
/// | The group | `backdrop` white rectangle, with `under` yellow and `over` blue overlapping above it | The right of `over` lies on the backdrop and the left of it lies on `under`. In this file those two read alike; in `legible:flat` they do not |
///
/// **The mask parts are not drawn** (`DRAW-9`), so neither appears: what a
/// person sees of a mask is the shape of what survives it.
///
/// `grouped` is **not what this cluster carries**, and the difference matters.
/// That fixture's opacity is driven by a parameter to exactly one, because
/// `DRAW-16` turns on what a composite can *reach*. Here the opacity is
/// stored, reached at rest, and driven by nothing — a gate fixture whose
/// picture depends on a parameter sitting where the viewer left it is a gate
/// that can fail for a reason the person looking cannot see.
pub fn legible(grouped: bool) -> Doc {
    let side = LEGIBLE_SIDE as f64;
    let corner = LEGIBLE_CORNER as f64;

    // The draw-order cluster: three squares, each stepped right and down so
    // that it covers a corner of the one before it. The two overlaps are
    // cyan-on-yellow and yellow-on-magenta, never one bluish colour on
    // another.
    let back = square_part(NL_BACK, "back", NR_ROOT, LEGIBLE_BACK, side, TL_CYAN);
    let middle = square_part(
        NL_MIDDLE,
        "middle",
        NR_ROOT,
        LEGIBLE_MIDDLE,
        side,
        TL_YELLOW,
    );
    let front = square_part(NL_FRONT, "front", NR_ROOT, LEGIBLE_FRONT, side, TL_MAGENTA);

    // The restriction cluster. Each disc carries one mask entry over its own
    // top-left quadrant; the entries differ in nothing but `invert`, so the
    // two pictures are each other's complement and a build that applied
    // neither, or both, is visible at a glance.
    let mut restricted = square_part(
        NL_RESTRICTED,
        "restricted",
        NR_ROOT,
        LEGIBLE_RESTRICTED,
        side,
        TL_RED_DISC,
    );
    restricted
        .as_object_mut()
        .expect("a node is an object")
        .insert("masks".into(), json!([{"source": NL_RESTRICTED_CORNER}]));
    let restricted_corner = square_part(
        NL_RESTRICTED_CORNER,
        "restricted_corner",
        NR_ROOT,
        LEGIBLE_RESTRICTED,
        corner,
        TL_CORNER,
    );

    let mut complement = square_part(
        NL_COMPLEMENT,
        "complement",
        NR_ROOT,
        LEGIBLE_COMPLEMENT,
        side,
        TL_BLUE_DISC,
    );
    complement
        .as_object_mut()
        .expect("a node is an object")
        .insert(
            "masks".into(),
            json!([{"invert": true, "source": NL_COMPLEMENT_CORNER}]),
        );
    let complement_corner = square_part(
        NL_COMPLEMENT_CORNER,
        "complement_corner",
        NR_ROOT,
        LEGIBLE_COMPLEMENT,
        corner,
        TL_CORNER,
    );

    // The group cluster. The backdrop is opaque and is **not** in the group:
    // what the two members fade over is then one known colour rather than
    // whatever a viewer shows for transparency, which is the difference
    // between a comparison a person can make and one they cannot.
    let backdrop = rect_part(
        NL_BACKDROP,
        "backdrop",
        NR_ROOT,
        LEGIBLE_BACKDROP_AT,
        [LEGIBLE_BACKDROP[0] as f64, LEGIBLE_BACKDROP[1] as f64],
        TL_BACKDROP,
    );

    let members = if grouped { NL_GROUP } else { NR_ROOT };
    let mut under = square_part(NL_UNDER, "under", members, LEGIBLE_UNDER, side, TL_YELLOW);
    let mut over = square_part(NL_OVER, "over", members, LEGIBLE_OVER, side, TL_BLUE);

    let mut nodes = vec![
        node(NR_ROOT, "composite", "root", 0, identity()),
        back,
        middle,
        front,
        restricted,
        restricted_corner,
        complement,
        complement_corner,
        backdrop,
    ];
    if grouped {
        let mut group = node(NL_GROUP, "composite", "group", NR_ROOT, identity());
        group
            .as_object_mut()
            .expect("a node is an object")
            .insert("opacity".into(), json!(LEGIBLE_GROUP_OPACITY));
        nodes.push(group);
    } else {
        for part in [&mut under, &mut over] {
            part.as_object_mut()
                .expect("a node is an object")
                .insert("opacity".into(), json!(LEGIBLE_GROUP_OPACITY));
        }
    }
    nodes.push(under);
    nodes.push(over);

    let (name, id) = if grouped {
        ("legible", 3111)
    } else {
        ("legible:flat", 3112)
    };
    render_root(
        name,
        id,
        Value::Array(nodes),
        json!([
            whole_texture(TL_CYAN, "cyan_block", LEGIBLE_SIDE, LEGIBLE_SIDE),
            whole_texture(TL_YELLOW, "yellow_block", LEGIBLE_SIDE, LEGIBLE_SIDE),
            whole_texture(TL_MAGENTA, "magenta_block", LEGIBLE_SIDE, LEGIBLE_SIDE),
            whole_texture(TL_RED_DISC, "red_disc", LEGIBLE_SIDE, LEGIBLE_SIDE),
            whole_texture(TL_BLUE_DISC, "blue_disc", LEGIBLE_SIDE, LEGIBLE_SIDE),
            whole_texture(TL_BLUE, "blue_block", LEGIBLE_SIDE, LEGIBLE_SIDE),
            whole_texture(TL_CORNER, "corner_block", LEGIBLE_CORNER, LEGIBLE_CORNER),
            whole_texture(
                TL_BACKDROP,
                "backdrop_block",
                LEGIBLE_BACKDROP[0],
                LEGIBLE_BACKDROP[1]
            ),
        ]),
    )
}

/// The payloads `legible` and `legible:flat` both need.
///
/// One per texture record and in the same order, each a flat colour: a block
/// fills its rectangle, a disc fills the ellipse inscribed in it and is
/// transparent outside.
pub fn legible_payloads() -> Vec<(u64, Vec<u8>)> {
    let side = LEGIBLE_SIDE as u32;
    let corner = LEGIBLE_CORNER as u32;
    vec![
        (TL_CYAN, crate::image::block_payload(side, side, CYAN)),
        (TL_YELLOW, crate::image::block_payload(side, side, YELLOW)),
        (TL_MAGENTA, crate::image::block_payload(side, side, MAGENTA)),
        (TL_RED_DISC, crate::image::disc_payload(side, side, RED)),
        (TL_BLUE_DISC, crate::image::disc_payload(side, side, BLUE)),
        (TL_BLUE, crate::image::block_payload(side, side, BLUE)),
        (
            TL_CORNER,
            crate::image::block_payload(corner, corner, WHITE),
        ),
        (
            TL_BACKDROP,
            crate::image::block_payload(
                LEGIBLE_BACKDROP[0] as u32,
                LEGIBLE_BACKDROP[1] as u32,
                WHITE,
            ),
        ),
    ]
}
