//! The catalogue: every fixture, and the one thing that makes it what it is.
//!
//! Three rules bind this file.
//!
//! - **One defect per defect fixture.** A rejection can then never be
//!   attributed to the wrong rule.
//! - **Every fixture declares the current format version unless its name says
//!   otherwise.** The validator's rules on unmarked data and on unfamiliar
//!   enumerated values are gated on the declared version, so a defect fixture
//!   declaring a later version would be accepted and the criterion would stop
//!   testing anything.
//! - **Nothing is a path, a URL or a command**, except in `rigged:ext-hostile`,
//!   where hostile-*shaped* strings are inert data a loader must carry and
//!   never act on.

use serde_json::{Value, json};

use crate::archive::{self, Entry};
use crate::image;
use crate::json::Doc;
use crate::puppet::{self, *};
use crate::rawzip::{self, RawEntry};

/// What a conforming loader does with a fixture.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    /// The load succeeds. Some of these carry a warning with them.
    Accepted,
    /// The load is refused.
    Rejected,
}

impl Expect {
    pub fn as_str(self) -> &'static str {
        match self {
            Expect::Accepted => "accepted",
            Expect::Rejected => "rejected",
        }
    }
}

pub struct Fixture {
    /// The catalogue name, as `docs/requirements/puppet-acceptance.md` writes it.
    pub name: String,
    /// The file it is written to. The catalogue's `:` is not a legal character
    /// in a Windows path and the push gates check out on Windows, so it becomes
    /// a `.` here.
    pub file: String,
    pub expect: Expect,
    /// The one thing that makes this fixture what it is.
    pub note: String,
    pub bytes: Vec<u8>,
}

fn file_name_for(name: &str) -> String {
    format!("{}.rigel2d", name.replace(':', "."))
}

/// Assemble the three kinds of archive entry `docs/format.md` defines.
fn archive_of(doc: &Doc, major: u64, minor: u64, payloads: &[(u64, Vec<u8>)]) -> Vec<u8> {
    let mut entries = vec![
        Entry::new("puppet.json", doc.to_json().into_bytes()),
        Entry::new("rigel2d.json", manifest(major, minor).into_bytes()),
    ];
    for (id, bytes) in payloads {
        entries.push(Entry::new(format!("textures/{id}.png"), bytes.clone()));
    }
    archive::write(entries)
}

struct Catalogue(Vec<Fixture>);

impl Catalogue {
    fn push(&mut self, name: &str, expect: Expect, note: &str, bytes: Vec<u8>) {
        assert!(
            !self.0.iter().any(|f| f.name == name),
            "duplicate fixture name {name}"
        );
        self.0.push(Fixture {
            name: name.to_string(),
            file: file_name_for(name),
            expect,
            note: note.to_string(),
            bytes,
        });
    }

    /// `rigged` with a change applied, at the current format version.
    fn variant(&mut self, name: &str, expect: Expect, note: &str, change: impl FnOnce(&mut Doc)) {
        self.variant_at(name, expect, note, VERSION_MAJOR, VERSION_MINOR, change);
    }

    /// `rigged` with a change applied, declaring a stated format version.
    fn variant_at(
        &mut self,
        name: &str,
        expect: Expect,
        note: &str,
        major: u64,
        minor: u64,
        change: impl FnOnce(&mut Doc),
    ) {
        let mut doc = puppet::rigged();
        change(&mut doc);
        let bytes = archive_of(&doc, major, minor, &puppet::texture_payloads());
        self.push(name, expect, note, bytes);
    }
}

/// Set one field of a node's local transform to literal JSON text.
fn raw_rotation(doc: &mut Doc, node: u64, literal: &str) {
    let placeholder = doc.raws.add(literal);
    doc.node(node)
        .get_mut("transform")
        .and_then(Value::as_object_mut)
        .expect("transform is an object")
        .insert("rotation".into(), placeholder);
}

/// Move the wiggle extension on the face part out of its namespace, losing the
/// marker, the declared version and the human-readable name with it. Both
/// `rigged:ext-unmarked` and `rigged:future-minor` carry exactly this, so the
/// unmarked material in the two is byte-for-byte the same and the only
/// difference between them is the declared version.
fn hoist_wiggle_unmarked(doc: &mut Doc) {
    let face = doc.node(N_FACE);
    face.remove("x");
    face.insert("wiggle".into(), puppet::wiggle_unmarked());
}

/// `rigged:future-minor`'s three licensed unknowns: an unmarked core field, an
/// unknown node kind, and an unfamiliar value in a known enumerated field.
fn future_minor_unknowns(doc: &mut Doc) {
    hoist_wiggle_unmarked(doc);
    let mut warp = puppet::leaf_node(SPARE, "warp_field", "warp", N_ROOT);
    warp.as_object_mut()
        .unwrap()
        .insert("strength".into(), json!(0.75));
    doc.push_node(warp);
    doc.node(N_PHYSICS)
        .insert("output_source".into(), json!(["torque"]));
}

// The unrecognised deformer node kind, and the three nodes beneath it.
//
// `UNK-5` needs **a part, a composite and a physics node** under the unknown
// kind, so that the fixture tests *any kind* rather than *a part*: a build that
// admitted one child kind and refused the others would pass a one-child fixture
// and still make the subtree unloadable.
const N_WARP: u64 = SPARE;
const N_WARP_ART: u64 = SPARE + 1;
const N_WARP_GROUP: u64 = SPARE + 2;
const N_WARP_SWAY: u64 = SPARE + 3;

/// A **recognised** sibling stored *after* the unrecognised kind, under the same
/// parent.
///
/// `EXT-7` says unrecognised material changes no draw order, and *order among
/// siblings is draw order* is the one thing order decides
/// (`docs/format.md`, *Canonical serialisation*). The two collections a load
/// splits the `nodes` array into — the entries this build reads and the ones it
/// cannot — have to be merged back into the order the file stored them in, and
/// a fixture whose opaque entry sits **last** among its parent's children is
/// the one arrangement that round-trips whether or not anything records the
/// interleaving. This node is what makes that arrangement not the only one.
const N_WARP_AFTER: u64 = SPARE + 4;

/// The unrecognised binding kind. Clear of `rigged`'s binding identifiers and
/// above them, so the stored collection stays in ascending identifier order
/// with it appended — which is what the canonical order for `bindings` is.
const B_WARP: u64 = SPARE + 50;

/// A binding of a kind this build **does** know, on the node of a kind it does
/// not.
///
/// The most ordinary thing a later version writes for a node kind it added, and
/// the one pairing no fixture carried: the unfamiliar *binding* kind reads a
/// recognised node, and the unfamiliar *node* kind was read by nothing.
const B_WARP_TARGET: u64 = SPARE + 51;

/// An unknown **deformer node kind** inside the recognised cage, carrying a
/// part, a composite and a physics node of its own.
///
/// It sits inside `rigged`'s cage rather than at the root, because `UNK-1`
/// asserts that *the recognised cage enclosing it still acts on it*: a kind
/// this build cannot read must not take the subtree out of the deformer above
/// it. It carries a member of its own — the kind is unknown, so what it stores
/// is unknown too — which is the material `UNK-3` requires back byte for byte.
///
/// It also carries the two things a build can get wrong about an entry it
/// cannot read while still preserving the entry itself: a **recognised sibling
/// stored after it** ([`N_WARP_AFTER`]), and a **recognised binding pointed at
/// it** ([`B_WARP_TARGET`]).
fn unknown_deformer_kind(doc: &mut Doc) {
    let mut warp = puppet::leaf_node(N_WARP, "warp_deformer", "warp_field", N_BODY);
    warp.as_object_mut()
        .expect("a node is an object")
        .insert("strength".into(), json!(0.75));
    doc.push_node(warp);
    doc.push_node(puppet::leaf_node(N_WARP_ART, "part", "warp_art", N_WARP));
    doc.push_node(puppet::leaf_node(
        N_WARP_GROUP,
        "composite",
        "warp_group",
        N_WARP,
    ));
    doc.push_node(puppet::leaf_node(
        N_WARP_SWAY,
        "physics",
        "warp_sway",
        N_WARP,
    ));
    // A sibling of the unrecognised kind, stored after it and under the same
    // cage — so the stored draw order is *warp field, then this*, and a writer
    // that emits its typed children before its opaque ones hands back a file
    // in which they have swapped.
    doc.push_node(puppet::leaf_node(
        N_WARP_AFTER,
        "composite",
        "warp_sibling",
        N_BODY,
    ));
    // An ordinary `transform` binding on the node of the unrecognised kind,
    // reading `body_lean` as the bindings on this same cage already do. A build
    // resolving a binding's target against the nodes it can read refuses the
    // **whole file** for naming an identifier the puppet does carry.
    doc.obj()
        .get_mut("bindings")
        .and_then(Value::as_array_mut)
        .expect("rigged carries bindings")
        .push(json!({
            "id": B_WARP_TARGET,
            "kind": "transform",
            "parameter": P_BODY_LEAN,
            "target": N_WARP,
            "values": [
                puppet::delta(-3.0, 0.0, -0.05),
                puppet::delta(-3.0, -1.0, -0.05),
                puppet::delta(0.0, 0.0, 0.0),
                puppet::delta(0.0, -1.0, 0.0),
                puppet::delta(3.0, 0.0, 0.05),
                puppet::delta(3.0, -1.0, 0.05),
            ],
        }));
}

/// An unknown **binding kind** on a recognised deformer.
///
/// The kind is what selects the shape of `values` (`docs/format.md`, *A
/// binding*), so a build that has never heard of the kind cannot read the
/// entries either — which is the whole of *contributes nothing, with no default
/// and no guess*. It carries one entry per keypoint of the parameter it reads,
/// as every binding does, in a shape no rule here defines.
///
/// It reads `body_lean` for the reason the cage's deformation binding does, and
/// targets the same cage: every other parameter is entangled with a variant or
/// with the physics-anchor predicate.
fn unknown_binding_kind(doc: &mut Doc) {
    let binding = json!({
        "id": B_WARP,
        "kind": "warp",
        "parameter": P_BODY_LEAN,
        "target": N_BODY,
        "values": [
            {"swirl": -0.4, "turns": 2},
            {"swirl": -0.2, "turns": 2},
            {"swirl": 0.0, "turns": 1},
            {"swirl": 0.1, "turns": 1},
            {"swirl": 0.4, "turns": 3},
            {"swirl": 0.6, "turns": 3},
        ],
    });
    doc.obj()
        .get_mut("bindings")
        .and_then(Value::as_array_mut)
        .expect("rigged carries bindings")
        .push(binding);
}

/// The containment pairs the format's table forbids, each as one added leaf.
const FORBIDDEN_CONTAINMENT: &[(&str, u64, &str, &str)] = &[
    (
        "rigged:part-with-child",
        N_FACE,
        "part",
        "a part contains a part",
    ),
    (
        "rigged:part-contains-cage",
        N_FACE,
        "cage",
        "a part contains a cage",
    ),
    (
        "rigged:part-contains-composite",
        N_FACE,
        "composite",
        "a part contains a composite",
    ),
    (
        "rigged:part-contains-physics",
        N_FACE,
        "physics",
        "a part contains a physics node",
    ),
    (
        "rigged:part-contains-chain-deformer",
        N_FACE,
        "chain_deformer",
        "a part contains a chain deformer",
    ),
    (
        "rigged:physics-contains-part",
        N_PHYSICS_TIP,
        "part",
        "a physics node contains a part",
    ),
    (
        "rigged:physics-contains-chain-deformer",
        N_PHYSICS_TIP,
        "chain_deformer",
        "a physics node contains a chain deformer",
    ),
    (
        "rigged:physics-contains-cage",
        N_PHYSICS_TIP,
        "cage",
        "a physics node contains a cage",
    ),
    (
        "rigged:physics-contains-composite",
        N_PHYSICS_TIP,
        "composite",
        "a physics node contains a composite",
    ),
];

/// The physics constants that admit a degenerate value, and the value.
const DEGENERATE_PHYSICS: &[(&str, &str, f64, &str)] = &[
    (
        "rigged:physics-length-zero",
        "length",
        0.0,
        "`length` at zero",
    ),
    (
        "rigged:physics-length-negative",
        "length",
        -120.0,
        "`length` negative",
    ),
    (
        "rigged:physics-frequency-zero",
        "frequency",
        0.0,
        "`frequency` at zero",
    ),
    (
        "rigged:physics-frequency-negative",
        "frequency",
        -1.4,
        "`frequency` negative",
    ),
    (
        "rigged:physics-gravity-negative",
        "gravity",
        -0.8,
        "`gravity` negative",
    ),
    (
        "rigged:physics-angle-damping-negative",
        "angle_damping",
        -0.35,
        "`angle_damping` negative",
    ),
    (
        "rigged:physics-length-damping-negative",
        "length_damping",
        -0.6,
        "`length_damping` negative",
    ),
];

pub fn all() -> Vec<Fixture> {
    let mut c = Catalogue(Vec::new());
    base(&mut c);
    render_corpus(&mut c);
    gate_corpus(&mut c);
    versions(&mut c);
    extensions(&mut c);
    tree(&mut c);
    parameters_and_tracks(&mut c);
    channel_mappings(&mut c);
    animation_shape(&mut c);
    evaluation(&mut c);
    numbers(&mut c);
    identifiers(&mut c);
    physics(&mut c);
    textures(&mut c);
    cages(&mut c);
    chains(&mut c);
    joint_bindings(&mut c);
    install_work(&mut c);
    drawing(&mut c);
    containers(&mut c);
    c.0
}

// ------------------------------------------------------------------ the cage

/// One cage carrying one defect, added beside `rigged`'s own.
///
/// **Added rather than imposed on `rigged`'s cage**, because `rigged` carries a
/// deformation binding on that cage: changing its resolution would make the
/// binding's stored grid disagree with it as well, and the fixture would carry
/// two defects where the catalogue allows one. The same shape the forbidden
/// containment pairs use.
fn degenerate_cage(rows: u64, columns: u64, extent: [f64; 2]) -> impl FnOnce(&mut Doc) {
    move |doc: &mut Doc| {
        doc.push_node(puppet::cage_node(
            SPARE,
            "degenerate_cage",
            N_ROOT,
            rows,
            columns,
            extent,
        ));
    }
}

/// A cage's rest geometry, and the limits on its resolution.
///
/// `DEG-1`'s cage rows, one defect per fixture, plus the three load limits the
/// resolution needs — the two factors and **their product**, which is a check
/// of its own because two checked factors do not bound a multiplication.
fn cages(c: &mut Catalogue) {
    c.variant(
        "rigged:cage-rows-below-two",
        Expect::Rejected,
        "a cage of one row, which is no cell at all on that axis",
        degenerate_cage(1, CAGE_COLUMNS, CAGE_EXTENT),
    );
    c.variant(
        "rigged:cage-columns-below-two",
        Expect::Rejected,
        "a cage of one column",
        degenerate_cage(CAGE_ROWS, 1, CAGE_EXTENT),
    );
    // Non-finite and non-positive are **different defects naming different
    // rules**: the first is the finiteness walk's, the second the cage's own.
    // `1e400` is strict JSON that overflows on parse, which is how the other
    // infinity fixtures express one — serde_json has no literal for it.
    c.variant(
        "rigged:cage-extent-nonfinite",
        Expect::Rejected,
        "a cage whose extent is not finite on one axis",
        |doc| {
            degenerate_cage(CAGE_ROWS, CAGE_COLUMNS, CAGE_EXTENT)(doc);
            let placeholder = doc.raws.add("1e400");
            doc.node(SPARE)
                .get_mut("extent")
                .and_then(Value::as_array_mut)
                .expect("the cage's extent")[0] = placeholder;
        },
    );
    c.variant(
        "rigged:cage-extent-nonpositive",
        Expect::Rejected,
        "a cage whose extent is zero on one axis, so the cell size is zero",
        degenerate_cage(CAGE_ROWS, CAGE_COLUMNS, [CAGE_EXTENT[0], 0.0]),
    );
    // **The same defect in the spelling a sign check misses.** `1e-300` is a
    // strictly positive double and the whole derived grid is one `f32` point,
    // so the cell the install derivation divides by is zero. The floor is on
    // the **cell size**, which is what install divides by, and it is measured
    // at the precision that divides.
    c.variant(
        "rigged:cage-extent-below-floor",
        Expect::Rejected,
        "a cage whose extent is 1e-300 on one axis — strictly positive, and a grid \
         that collapses to a single point at the precision evaluation uses",
        degenerate_cage(CAGE_ROWS, CAGE_COLUMNS, [1e-300, CAGE_EXTENT[1]]),
    );
    // The converse, and what keeps the rule from drifting into the rig-sanity
    // threshold that is Studio's: a cage whose cells sit **at** the floor is
    // accepted, because the reciprocal is still finite there.
    c.variant(
        "rigged:cage-extent-at-the-floor",
        Expect::Accepted,
        "a cage whose cells are exactly the smallest normal number of the evaluation \
         precision across, which is the last resolution that still divides",
        degenerate_cage(
            CAGE_ROWS,
            CAGE_COLUMNS,
            [
                f32::MIN_POSITIVE as f64 * (CAGE_COLUMNS - 1) as f64,
                f32::MIN_POSITIVE as f64 * (CAGE_ROWS - 1) as f64,
            ],
        ),
    );

    // The three just-over fixtures. Each clears every neighbouring limit, or
    // it would be refused by whichever fired first and would assert nothing
    // about the limit it names.
    c.variant(
        "rigged:cage-rows-over-limit",
        Expect::Rejected,
        "a cage one row past the provisional cage-row load limit",
        degenerate_cage(PROVISIONAL_CAGE_ROWS + 1, 2, CAGE_EXTENT),
    );
    c.variant(
        "rigged:cage-columns-over-limit",
        Expect::Rejected,
        "a cage one column past the provisional cage-column load limit",
        degenerate_cage(2, PROVISIONAL_CAGE_COLUMNS + 1, CAGE_EXTENT),
    );
    // **The fixture the product check exists for.** Both factors are inside
    // their own limits and the product is not, so a build checking only the
    // two accepts it.
    c.variant(
        "rigged:cage-grid-over-limit",
        Expect::Rejected,
        "a cage inside both resolution limits whose rows times columns is past the \
         grid-point limit",
        degenerate_cage(
            OVER_GRID_ROWS,
            PROVISIONAL_CAGE_GRID_POINTS / OVER_GRID_ROWS + 1,
            CAGE_EXTENT,
        ),
    );

    // A cage deformation binding whose stored grid is a **different
    // factorisation of the same point count** — twelve points either way, with
    // no operation behind it. Stale, not malformed: a count-derived rule is
    // silent on exactly this.
    c.variant(
        "rigged:cage-regrid",
        Expect::Accepted,
        "the cage binding's stored grid transposed, preserving its point count, and \
         marked stale",
        |doc| {
            let binding = doc.binding(B_BODY_DEFORMATION);
            binding.insert("grid".into(), json!([CAGE_COLUMNS, CAGE_ROWS]));
            binding.insert("stale".into(), json!(true));
        },
    );

    // The other half of `CAGE-6`: a value count disagreeing with the binding's
    // **own** grid. A file contradicting itself, which is malformed rather
    // than a rig whose subject moved.
    c.variant(
        "rigged:cage-binding-count",
        Expect::Rejected,
        "the cage binding one offset short of the grid it itself declares",
        |doc| {
            let binding = doc.binding(B_BODY_DEFORMATION);
            let values = binding
                .get_mut("values")
                .and_then(Value::as_array_mut)
                .expect("the binding's values");
            values[0]
                .as_array_mut()
                .expect("one keypoint's offsets")
                .pop();
        },
    );

    // The other direction. The stored `grid` still agrees with the cage's rows
    // and columns, so the staleness rule cannot fire first and the one defect is
    // the count against the binding's own grid.
    c.variant(
        "rigged:cage-binding-count-surplus",
        Expect::Rejected,
        "the cage binding one offset past the grid it itself declares",
        |doc| {
            let binding = doc.binding(B_BODY_DEFORMATION);
            let values = binding
                .get_mut("values")
                .and_then(Value::as_array_mut)
                .expect("the binding's values");
            let offsets = values[0].as_array_mut().expect("one keypoint's offsets");
            let last = offsets.last().cloned().expect("at least one offset");
            offsets.push(last);
        },
    );
}

// ---------------------------------------------------------- the chain deformer

/// One chain deformer carrying one defect, added beside `rigged`'s own.
///
/// **Added rather than imposed on `rigged`'s chain**, for the reason the cage
/// fixtures are: `rigged`'s chain holds the strand and its highlight, so a
/// chain cut down to one joint there would still be the parent of two parts and
/// the fixture would read as being about containment. The added chain holds
/// nothing, so its one defect is its joints.
fn degenerate_chain(joints: &'static [(u64, [f64; 2])]) -> impl FnOnce(&mut Doc) {
    move |doc: &mut Doc| {
        doc.push_node(puppet::chain_node(
            SPARE,
            "degenerate_chain",
            N_ROOT,
            joints,
        ));
    }
}

/// A chain deformer's rest geometry.
///
/// `DEG-1`'s chain rows, one defect per fixture. Two of them are the **link
/// floor**, which replaced *coincident*: adjacent joints must lie far enough
/// apart that the link length is a normal positive number at the precision
/// evaluation uses, which is what keeps the reciprocal the arc-length
/// parameterisation takes finite. Exact coincidence is the limiting case and
/// `rigged:chain-link-below-floor` is the one that tells the floor apart from a
/// rule written as equality.
fn chains(c: &mut Catalogue) {
    c.variant(
        "rigged:chain-joints-below-two",
        Expect::Rejected,
        "a chain of one joint, which bounds no link at all",
        degenerate_chain(&[(SPARE + 1, [0.0, 0.0])]),
    );
    c.variant(
        "rigged:chain-joints-coincident",
        Expect::Rejected,
        "a chain whose second and third joints sit at one rest position, so the \
         link between them has no length",
        degenerate_chain(&[
            (SPARE + 1, [0.0, 0.0]),
            (SPARE + 2, [0.0, 24.0]),
            (SPARE + 3, [0.0, 24.0]),
        ]),
    );
    // **The fixture the floor exists for, and the one exact equality misses.**
    // `1e-300` is finite, strictly positive and not coincident, and it is zero
    // at the precision that divides by it.
    c.variant(
        "rigged:chain-link-below-floor",
        Expect::Rejected,
        "a chain whose first link is 1e-300 long — not coincident, and below the \
         floor its reciprocal stays finite above",
        degenerate_chain(&[
            (SPARE + 1, [0.0, 0.0]),
            (SPARE + 2, [1e-300, 0.0]),
            (SPARE + 3, [0.0, 24.0]),
        ]),
    );
    // **The fixture the floor's own arithmetic exists for.** Every other check
    // of this rule — the `1e-300` fixture above, the unit tests, the
    // design-blind row — sits at or beside the origin, where narrowing the
    // difference and differencing the narrowed coordinates agree. They cannot
    // disagree there, so none of them can tell the two readings apart. These
    // two joints are a double's `1e-5` apart and are **one point** in the
    // precision that divides by the link: a stranger's writer reaches the same
    // zero divisor by choosing an origin rather than by choosing a value.
    c.variant(
        "rigged:chain-link-below-floor-off-origin",
        Expect::Rejected,
        "a chain rigged a thousand units out, whose first link is 1e-5 long to \
         a double and nothing at all at the precision evaluation uses",
        degenerate_chain(&[
            (SPARE + 1, [1000.0, 0.0]),
            (SPARE + 2, [1000.00001, 0.0]),
            (SPARE + 3, [1000.0, 24.0]),
        ]),
    );
    // Non-finite is the finiteness walk's, as a cage's extent already is: the
    // two rules stay apart so one fixture carries one defect. `1e400` is strict
    // JSON that overflows on parse, which `serde_json` cannot hold in a value.
    c.variant(
        "rigged:chain-joint-position-nonfinite",
        Expect::Rejected,
        "a chain one of whose joint positions is not finite on one axis",
        |doc| {
            degenerate_chain(&[
                (SPARE + 1, [0.0, 0.0]),
                (SPARE + 2, [0.0, 24.0]),
                (SPARE + 3, [0.0, 48.0]),
            ])(doc);
            let placeholder = doc.raws.add("1e400");
            doc.node(SPARE)
                .get_mut("joints")
                .and_then(Value::as_array_mut)
                .expect("the chain's joints")[1]
                .as_object_mut()
                .expect("a joint")
                .get_mut("position")
                .and_then(Value::as_array_mut)
                .expect("a joint's position")[0] = placeholder;
        },
    );

    // A joint inserted mid-chain, carrying the highest identifier in its chain,
    // so a build that sorted `joints` would move it to the end (`CHN-1`).
    c.variant(
        "rigged:chain-insert",
        Expect::Accepted,
        "a joint inserted mid-chain, carrying the highest identifier of its chain",
        |doc| {
            doc.node(N_CHAIN)
                .get_mut("joints")
                .and_then(Value::as_array_mut)
                .expect("the chain's joints")
                .insert(2, json!({"id": SPARE, "position": [24.0, 9.0]}));
        },
    );

    // **A chain deformer may not be the root.** One change: the root node's
    // kind. A chain contains any kind, so every child below stays permitted and
    // the only thing wrong with the file is what it is rooted at.
    c.variant(
        "rigged:chain-root",
        Expect::Rejected,
        "the root is a chain deformer, which bends everything by a rule nobody \
         can mean",
        |doc| {
            let root = doc.node(N_ROOT);
            root.insert("kind".into(), json!("chain_deformer"));
            // The members that belonged to it **as a composite**: a chain
            // deformer draws nothing of its own, so carrying either would be a
            // second defect and the rejection would name two rules.
            root.remove("opacity");
            root.remove("blend_mode");
            root.insert(
                "joints".into(),
                json!([
                    {"id": SPARE, "position": [0.0, 0.0]},
                    {"id": SPARE + 1, "position": [0.0, 64.0]},
                ]),
            );
        },
    );

    // **The just-over fixture `ChainJointCount` has owed since the kind
    // landed.** `rigged`'s own chain, extended rather than replaced, so the two
    // `joint` bindings on it keep resolving and the file carries one defect.
    // Every added joint is a whole link clear of the one before it, so the link
    // floor cannot fire first, and the joints are appended after the last, so
    // the one a length binding drives is still not the chain's last (`JNT-9`).
    c.variant(
        "rigged:joints-over-limit",
        Expect::Rejected,
        "a chain one joint past the provisional chain-joint load limit",
        |doc| {
            let joints = doc
                .node(N_CHAIN)
                .get_mut("joints")
                .and_then(Value::as_array_mut)
                .expect("the chain's joints");
            let mut y = 12.0;
            let mut id = OVER_JOINTS_FIRST_ID;
            while (joints.len() as u64) < PROVISIONAL_CHAIN_JOINTS + 1 {
                y += 6.0;
                joints.push(json!({"id": id, "position": [24.0, y]}));
                id += 1;
            }
        },
    );
}

/// Where `rigged:joints-over-limit`'s added joints start numbering.
///
/// Clear of every identifier `rigged` carries and of the `SPARE` block the
/// variants allocate from, and far below the high-water mark — an identifier
/// above that is a defect of its own and this fixture carries one already.
const OVER_JOINTS_FIRST_ID: u64 = 2000;

// ----------------------------------------------------------- the joint binding

/// The first `length` of `rigged`'s length-driving joint binding, rewritten.
///
/// **`rigged`'s own binding, not an added one.** The degenerate cages and
/// chains are added beside `rigged`'s because changing `rigged`'s would carry a
/// second defect with it — a cage's resolution is read by the binding on it, a
/// chain's joints by the parts beneath. A length scale is read by nothing
/// stored, so rewriting one is exactly one defect and an added binding would
/// only be a second copy of the same shape.
fn length_at(at: Where, replacement: Value) -> impl FnOnce(&mut Doc) {
    move |doc: &mut Doc| {
        let binding = doc.binding(B_JOINT_LENGTH);
        let values = binding
            .get_mut("values")
            .and_then(Value::as_array_mut)
            .expect("the joint binding's values");
        let at = match at {
            Where::First => 0,
            Where::Last => values.len() - 1,
        };
        values[at]
            .as_object_mut()
            .expect("one keypoint's drive")
            .insert("length".into(), replacement);
    }
}

/// Which keypoint of a joint binding carries the defect.
///
/// `DEG-1` and `JNT-4` each ask for a fixture per defect and their two lists
/// overlap — a scale that is *not positive* and a scale that is *zero* are the
/// same defect under two names. Rather than commit the same bytes twice, the
/// second of each pair carries its defect at the **last** keypoint, so the two
/// files differ and the pair also shows that the check walks every entry
/// rather than only the first.
#[derive(Clone, Copy)]
enum Where {
    First,
    Last,
}

/// What a `joint` binding may store, and what it may name.
///
/// `DEG-1`'s joint rows — a length scale that is **not finite**, and separately
/// one that is **not positive**, which are two defects and two fixtures as the
/// cage's extent already is — plus `JNT-9`'s last joint and the two halves of
/// *a binding's target resolving to something its kind admits*.
fn joint_bindings(c: &mut Catalogue) {
    // Non-finite is the finiteness walk's and non-positive is the joint's own,
    // exactly as a cage extent's two are. `1e400` is strict JSON that
    // overflows on parse, which is how every infinity fixture here spells one
    // — `serde_json` has no value that holds it.
    c.variant(
        "rigged:joint-length-nonfinite",
        Expect::Rejected,
        "a joint binding whose length scale is not finite at one keypoint",
        |doc| {
            let placeholder = doc.raws.add("1e400");
            length_at(Where::First, placeholder)(doc);
        },
    );
    c.variant(
        "rigged:joint-length-nonpositive",
        Expect::Rejected,
        "a joint binding whose length scale is zero at one keypoint, which collapses \
         the link rather than scaling it",
        length_at(Where::First, json!(0.0)),
    );

    // `JNT-4`'s four, which split each of the two defects above into the pair
    // of spellings a writer that is not ours produces. The *rule* each names
    // is the one its `DEG-1` sibling names — that is what `JNT-4` asserts —
    // and each file is distinct, carrying its defect at the other end of the
    // binding's values.
    // **The same defect in the spelling a sign check misses**, as the cage's
    // extent above: a scale a double calls positive, and zero to the thing
    // that multiplies the rest length by it.
    c.variant(
        "rigged:joint-length-below-floor",
        Expect::Rejected,
        "a joint binding whose length scale is 1e-300 at one keypoint — strictly \
         positive, and a collapsed link at the precision evaluation uses",
        length_at(Where::First, json!(1e-300)),
    );
    c.variant(
        "rigged:joint-length-at-the-floor",
        Expect::Accepted,
        "a joint binding whose length scale is exactly the smallest normal number of \
         the evaluation precision, which is the last scale that still divides",
        length_at(Where::First, json!(f32::MIN_POSITIVE as f64)),
    );
    c.variant(
        "rigged:joint-length-zero",
        Expect::Rejected,
        "a joint binding whose length scale is zero at its last keypoint",
        length_at(Where::Last, json!(0.0)),
    );
    c.variant(
        "rigged:joint-length-negative",
        Expect::Rejected,
        "a joint binding whose length scale is negative, which reverses the link \
         rather than scaling it",
        length_at(Where::First, json!(-1.0)),
    );
    c.variant(
        "rigged:joint-length-infinite",
        Expect::Rejected,
        "a joint binding whose length scale overflows to positive infinity at its \
         last keypoint",
        |doc| {
            let placeholder = doc.raws.add("1e400");
            length_at(Where::Last, placeholder)(doc);
        },
    );
    // JSON has no literal for a quiet NaN, and `rigged:nan` already records
    // that a writer that is not ours emits the bare token.
    c.variant(
        "rigged:joint-length-nan",
        Expect::Rejected,
        "a joint binding whose length scale is not a number",
        |doc| {
            let placeholder = doc.raws.add("NaN");
            length_at(Where::First, placeholder)(doc);
        },
    );
    c.variant(
        "rigged:joint-angle-nonfinite",
        Expect::Rejected,
        "a joint binding whose stored angle is not finite at one keypoint",
        |doc| {
            let placeholder = doc.raws.add("1e400");
            let binding = doc.binding(B_JOINT_ANGLE);
            let values = binding
                .get_mut("values")
                .and_then(Value::as_array_mut)
                .expect("the joint binding's values");
            values[0]
                .as_object_mut()
                .expect("one keypoint's drive")
                .insert("angle".into(), placeholder);
        },
    );

    // **The last joint has no link leaving it**, so a length on it scales
    // nothing. One change: which joint the length-driving binding names. The
    // angle on that joint stays legal, which is what makes the rule about the
    // length rather than about the joint.
    c.variant(
        "rigged:last-joint-length",
        Expect::Rejected,
        "a joint binding driving a length on the last joint of its chain, which has \
         no link leaving it for the scale to apply to",
        |doc| {
            doc.binding(B_JOINT_LENGTH)
                .insert("target".into(), json!(CHAIN_JOINT_TIP));
        },
    );

    // **A binding's target resolving to something its kind admits**, in both
    // halves of `docs/format.md`'s sentence. Each target *resolves* — the
    // entity is there — so `reference-resolves` is silent and the one defect
    // is the kind.
    //
    // The deformation half repoints the binding on the **face**, which carries
    // no `grid`: repointing the cage's would leave a grid on a binding that no
    // longer deforms a cage, and the fixture would carry two defects.
    c.variant(
        "rigged:deformation-binding-on-a-chain",
        Expect::Rejected,
        "a deformation binding whose target is a chain deformer, which owns no points \
         for the offsets to apply to",
        |doc| {
            doc.binding(B_FACE_DEFORMATION)
                .insert("target".into(), json!(N_CHAIN));
        },
    );
    c.variant(
        "rigged:joint-binding-on-a-node",
        Expect::Rejected,
        "a joint binding whose target is a node rather than a joint, which has no link \
         to bend",
        |doc| {
            doc.binding(B_JOINT_ANGLE)
                .insert("target".into(), json!(N_CHAIN));
        },
    );

    // **A `joint` binding's stored value count, in both directions.** The
    // third target kind the count rule reaches, and the one the corpus did not
    // carry: `DEG-5`'s pair for a mesh and for a cage's own grid were already
    // committed, and the joint pair was owed.
    //
    // **Counted against the parameter's keypoints**, which is the rule *every*
    // binding carries and not one of this kind's own —
    // [deformation-acceptance.md](../../../docs/requirements/deformation-acceptance.md)
    // settled on 2026-11-30 that a `joint` binding has no *in both directions*
    // story of its own, because its count is against keypoints and because it
    // never goes stale: it names its joint by identifier, so inserting,
    // removing or reordering joints leaves the reference valid.
    //
    // **The angle-only binding, not the one that also drives a length.** An
    // entry of the second carries two members, so adding or dropping one would
    // be a file differing in a length as well as in a count — one defect, told
    // by the fewest bytes that can tell it.
    c.variant(
        "rigged:joint-binding-count-surplus",
        Expect::Rejected,
        "a joint binding carrying one entry more than its parameter has keypoints",
        |doc| {
            let values = joint_binding_values(doc);
            let last = values.last().cloned().expect("at least one entry");
            values.push(last);
        },
    );
    c.variant(
        "rigged:joint-binding-count-deficit",
        Expect::Rejected,
        "a joint binding carrying one entry fewer than its parameter has keypoints",
        |doc| {
            joint_binding_values(doc).pop().expect("at least one entry");
        },
    );
}

/// `rigged`'s angle-driving joint binding's stored values, to be lengthened or
/// shortened by one.
fn joint_binding_values(doc: &mut Doc) -> &mut Vec<Value> {
    doc.binding(B_JOINT_ANGLE)
        .get_mut("values")
        .and_then(Value::as_array_mut)
        .expect("the joint binding's values")
}

/// The row count `rigged:cage-grid-over-limit` uses, chosen so that both
/// factors sit under their own limits while the product does not.
///
/// 128 by 129 is 16512 grid points against a limit of 16384, with each factor
/// half of its own limit.
const OVER_GRID_ROWS: u64 = 128;

// ----------------------------------------------------------- install work

/// The two limits that are about **how long a load takes** rather than what it
/// holds: install work, and the deformer nesting depth limited alongside it.
///
/// `docs/format.md` *Load limits*: a file can be inside every memory figure and
/// still take minutes to install, because deriving influence allocates almost
/// nothing. Nothing above these can see such a file, and a load that never
/// finishes is neither a load that failed nor one that succeeded — so
/// [I4](../../../docs/invariants.md) does not bite either.
///
/// **The pair that makes the install-work limit testable differs by one
/// keypoint.** The charge is dominated by a cubic term, so it moves in jumps;
/// `INSTALL_WORK_LIMIT` is exactly 256 cubed so that a diagonal of 127 keypoints
/// sits under it and one of 128 sits over.
fn install_work(c: &mut Catalogue) {
    let worst_case = puppet::install_work_worst_case(
        PROVISIONAL_DEFORMER_NESTING,
        INSTALL_WORK_DIAGONAL_KEYPOINTS,
    );
    c.push(
        "install-work-worst-case",
        Expect::Accepted,
        "deformers nested to the declared cap with every vertex beneath all of them, \
         and a sparse two-dimensional parameter one keypoint short of the install-work \
         limit — inside every memory limit, and it loads",
        archive_of(
            &worst_case,
            VERSION_MAJOR,
            VERSION_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );

    // One keypoint more on the same diagonal. Every other count is unchanged,
    // so the only limit this is over is the install-work one — which is what a
    // just-over fixture has to be able to say.
    let over = puppet::install_work_worst_case(
        PROVISIONAL_DEFORMER_NESTING,
        INSTALL_WORK_DIAGONAL_KEYPOINTS + 1,
    );
    c.push(
        "install-work-worst-case:over",
        Expect::Rejected,
        "the same puppet with one more keypoint on the diagonal, which puts the fill \
         solve one step past the install-work limit",
        archive_of(
            &over,
            VERSION_MAJOR,
            VERSION_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );

    // What the install **keeps**, which is the other limit over the same
    // derivation and a different quantity. The straddle is asserted at compile
    // time in `puppet.rs`: one leaf cage fewer is inside the figure.
    let store = puppet::derived_influence_worst_case(
        DERIVED_INFLUENCE_NESTING,
        DERIVED_INFLUENCE_CAGE_SIDE,
        DERIVED_INFLUENCE_LEAVES,
    );
    c.push(
        "derived-influence-over-limit",
        Expect::Rejected,
        "cages at the full grid hanging beneath a stack of them, carrying no parameter \
         — a few kilobytes of file whose derived influence is one leaf cage past what \
         the player's memory budget admits",
        archive_of(
            &store,
            VERSION_MAJOR,
            VERSION_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );

    // The quantity neither install charge can see, because both are over
    // *passes* and this tree is flat. The straddle is asserted at compile time
    // in `puppet.rs`: the full cages land exactly on the figure and the one
    // 2x2 cage beside them is what carries it over.
    let aggregate =
        puppet::cage_grid_points_over_aggregate(CAGE_AGGREGATE_FULL_CAGES, CAGE_AGGREGATE_SIDE);
    c.push(
        "cage-grid-points-over-aggregate",
        Expect::Rejected,
        "a composite root with a flat fan of cages at the full grid and one 2x2 cage \
         more — a few kilobytes of file whose cage grid points, derived from rows and \
         columns rather than stored, are four past what the whole puppet may hold",
        archive_of(
            &aggregate,
            VERSION_MAJOR,
            VERSION_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );

    // Deformers one past their own cap, with no parameter at all: the nesting
    // limit fires in the reader's tree walk, before any install charge is
    // computed, so this fixture cannot be refused by the install-work limit
    // standing behind it.
    let nested = puppet::install_work_worst_case(PROVISIONAL_DEFORMER_NESTING + 1, 0);
    c.push(
        "deformer-nesting-over-limit",
        Expect::Rejected,
        "one more nested cage than the deformer nesting cap admits, carrying no \
         parameter, so nothing but that cap is exceeded",
        archive_of(
            &nested,
            VERSION_MAJOR,
            VERSION_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );
}

// --------------------------------------------- the render stage's own corpus

/// The fixtures `platform-acceptance.md`'s table specifies for the render
/// stage, and nothing else reads.
///
/// **They are not `rigged` variants.** Each is a small standalone puppet with
/// a tree built for one question, because `rigged` is the control every other
/// fixture is read against and bending it to carry a mask pair, a rotated
/// chain and three distinct textures would make every criterion that reads it
/// depend on all three.
fn render_corpus(c: &mut Catalogue) {
    let y_pair = puppet::y_pair();
    c.push(
        "y-pair",
        Expect::Accepted,
        "two parts with identical meshes, one translated from the other by a positive y in \
         puppet space",
        archive_of(
            &y_pair,
            VERSION_MAJOR,
            VERSION_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );

    let mut transform_chain = puppet::transform_chain();
    expect_evaluation(
        &mut transform_chain,
        json!({
            "node": puppet::NR_A,
            // **Radians**, which is what `docs/format.md` states for every
            // angle in a puppet file, with the scales and translations beside
            // them. The criterion composes these by the rule
            // `docs/evaluation.md` states rather than reading a committed
            // vertex list, because a rotation's sine and cosine are not exact
            // in `f32` and a committed list would be a committed rounding.
            "parent": {"rotation": 0.5, "scale": [2.0, 0.5], "translation": [10.0, -20.0]},
            "child": {"rotation": 0.25, "scale": [1.0, 1.0], "translation": [40.0, 0.0]},
            "mesh": [[0.0, 0.0], [16.0, 0.0], [16.0, 16.0], [0.0, 16.0]],
        }),
    );
    c.push(
        "transform-chain",
        Expect::Accepted,
        "a rotated, non-uniformly scaled parent over a translated, rotated child, chosen so \
         that the two multiplication orders and a transposed linear part each differ",
        archive_of(
            &transform_chain,
            VERSION_MAJOR,
            VERSION_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );

    for (name, id, distinct) in [("textures-few", 3104, false), ("textures-many", 3105, true)] {
        let doc = puppet::texture_pair(name, id, distinct);
        c.push(
            name,
            Expect::Accepted,
            "equal part counts, equal meshes and an equal tree, differing only in how many \
             distinct textures the parts reference",
            archive_of(
                &doc,
                VERSION_MAJOR,
                VERSION_MINOR,
                &puppet::texture_payloads_for(distinct),
            ),
        );
    }

    let mask_payloads = vec![
        puppet::texture_payloads()[0].clone(),
        puppet::texture_payloads()[2].clone(),
    ];

    let mut masked = puppet::masked();
    expect_evaluation(
        &mut masked,
        json!({
            "masked": puppet::NR_TARGET,
            "control": puppet::NR_CONTROL,
            "veil": puppet::NR_VEIL,
            "parameter": puppet::PR_REVEAL,
            // In target pixels under an identity framing, which is puppet
            // space. The veil covers `[0, 40]²` at the neutral keypoint and
            // `[60, 100] × [0, 40]` driven — disjoint in x, so a build
            // resolving the mask against rest geometry disagrees at every one.
            "samples": [
                {"at": [10.0, 10.0], "neutral": true, "driven": false},
                {"at": [30.0, 30.0], "neutral": true, "driven": false},
                {"at": [80.0, 10.0], "neutral": false, "driven": true},
            ],
        }),
    );
    c.push(
        "masked",
        Expect::Accepted,
        "a part masked by a second whose evaluated geometry moves while its rest geometry does \
         not, with a third unmasked part over the same extent as a control",
        archive_of(&masked, VERSION_MAJOR, VERSION_MINOR, &mask_payloads),
    );

    // The incidental-reference case: the reference drops and the dependent
    // stays. One change from `masked` and no other.
    //
    // **Cloned from the doc the expectations are already on**, not built from a
    // second `puppet::masked()`: a fresh instance ships without them and every
    // criterion reading it panics in `support::expectations` rather than
    // asserting. The sample points are the masked part's and stay true of a
    // file whose mask reference is gone — `DRAW-7` asserts the part is
    // unrestricted *at* them.
    let mut reference_removed = masked.clone();
    reference_removed
        .obj()
        .insert("name".into(), json!("masked:reference-removed"));
    reference_removed.node(puppet::NR_TARGET).remove("masks");
    c.push(
        "masked:reference-removed",
        Expect::Accepted,
        "`masked` with the mask reference deleted and nothing else changed",
        archive_of(
            &reference_removed,
            VERSION_MAJOR,
            VERSION_MINOR,
            &mask_payloads,
        ),
    );

    // `masked` with many more parts and the **same single masked node**, which
    // is the pair `LOOP-3` asserts over: what remains per frame once a mask
    // reference is resolved at install is a lookup, and a build that searched
    // the parts for the masking one is free here and linear in a real rig.
    let mut many_parts = puppet::masked();
    many_parts
        .obj()
        .insert("name".into(), json!("masked:many-parts"));
    {
        let nodes = many_parts
            .obj()
            .get_mut("nodes")
            .and_then(Value::as_array_mut)
            .expect("nodes is an array");
        for step in 0..60u64 {
            nodes.push(puppet::spare_part(
                puppet::SPARE + 200 + step,
                puppet::NR_ROOT,
                step,
            ));
        }
    }
    c.push(
        "masked:many-parts",
        Expect::Accepted,
        "`masked` with many more parts and the same single masked node",
        archive_of(&many_parts, VERSION_MAJOR, VERSION_MINOR, &mask_payloads),
    );

    let group_payloads = vec![puppet::texture_payloads()[0].clone()];
    let grouped = puppet::grouped();
    c.push(
        "grouped",
        Expect::Accepted,
        "a composite whose opacity is the only reason it is not flattened, driven to exactly \
         one, over two overlapping opaque parts",
        archive_of(&grouped, VERSION_MAJOR, VERSION_MINOR, &group_payloads),
    );
    let grouped_flat = puppet::grouped_flat();
    c.push(
        "grouped:flat",
        Expect::Accepted,
        "the same two parts and the same overlap with no composite, each carrying the group's \
         opacity instead",
        archive_of(&grouped_flat, VERSION_MAJOR, VERSION_MINOR, &group_payloads),
    );

    for on_members in [false, true] {
        let doc = puppet::masked_composite(on_members);
        c.push(
            if on_members {
                "masked:members"
            } else {
                "masked:composite"
            },
            Expect::Accepted,
            if on_members {
                "the same mask applied to each member of the group separately, the composite \
                 carrying none"
            } else {
                "a composite masked by one part, holding two overlapping opaque parts"
            },
            archive_of(&doc, VERSION_MAJOR, VERSION_MINOR, &mask_payloads),
        );
    }

    let variety = puppet::render_variety();
    c.push(
        "render-variety",
        Expect::Accepted,
        "a composite inside a composite, a masked part inside the inner one, every blend mode, \
         a driven opacity, two parts sharing a texture, an inert deformer and a composed \
         transform that overflows",
        archive_of(
            &variety,
            VERSION_MAJOR,
            VERSION_MINOR,
            &puppet::texture_payloads(),
        ),
    );

    let mut masked_two = puppet::masked_two();
    expect_evaluation(
        &mut masked_two,
        json!({
            "masked": puppet::NR_TARGET,
            "first": puppet::NR_VEIL,
            "second": puppet::NR_VEIL_TWO,
            // The first covers `[0, 40]²`, the second `[20, 60]²`. Neither
            // contains the other, which is what stops *keep the last mask*
            // agreeing with the union.
            "samples": [
                {"admitted": true, "at": [30.0, 30.0], "where": "inside both"},
                {"admitted": true, "at": [10.0, 10.0], "where": "inside the first alone"},
                {"admitted": true, "at": [50.0, 50.0], "where": "inside the second alone"},
                {"admitted": false, "at": [80.0, 80.0], "where": "outside both"},
            ],
        }),
    );
    c.push(
        "masked:two",
        Expect::Accepted,
        "a node carrying two masks whose hard-edged regions overlap partially, with four \
         committed sample points",
        archive_of(&masked_two, VERSION_MAJOR, VERSION_MINOR, &mask_payloads),
    );

    // One of the two inverted and nothing else changed, so the same four
    // points answer the other way — and a build inverting the **composed**
    // restriction rather than the one entry is caught, which a node carrying
    // a single mask cannot catch.
    let mut inverted = puppet::masked_two();
    inverted
        .obj()
        .insert("name".into(), json!("masked:inverted"));
    inverted.node(puppet::NR_TARGET).insert(
        "masks".into(),
        json!([
            {"invert": true, "source": puppet::NR_VEIL},
            {"source": puppet::NR_VEIL_TWO},
        ]),
    );
    expect_evaluation(
        &mut inverted,
        json!({
            "masked": puppet::NR_TARGET,
            "first": puppet::NR_VEIL,
            "second": puppet::NR_VEIL_TWO,
            // The first entry is inverted, so it admits everything outside
            // `[0, 40]²`; the union with the second then answers:
            "samples": [
                {"admitted": true, "at": [30.0, 30.0], "where": "inside the second"},
                {"admitted": false, "at": [10.0, 10.0], "where": "inside the inverted one only"},
                {"admitted": true, "at": [50.0, 50.0], "where": "outside the inverted one"},
                {"admitted": true, "at": [80.0, 80.0], "where": "outside both regions"},
            ],
            // What a build inverting the composed restriction would give
            // instead, which agrees nowhere but the last point.
            "composed_inversion": [false, false, false, true],
        }),
    );
    c.push(
        "masked:inverted",
        Expect::Accepted,
        "`masked:two` with one of its two masks inverted and nothing else changed",
        archive_of(&inverted, VERSION_MAJOR, VERSION_MINOR, &mask_payloads),
    );
}

// ------------------------------------------------------- the corpus for a person

/// The fixtures a **human gate** reads, and nothing else does.
///
/// Separate from [`render_corpus`] because the two are answerable to different
/// things. Those fixtures are built so that two candidate implementations
/// disagree on a committed number; these are built so that a person handed a
/// capture and one sentence can say whether it is right. The first job wants a
/// texture whose every texel names its own provenance; the second wants a flat
/// colour and a shape with a name. Asking one fixture to do both is what left
/// S5's gate unanswerable — `rigged` draws the three parts whose stacking the
/// gate turns on from **one texture**, at nearly one position.
///
/// **No criterion may read one of these.** They carry no committed sample
/// points and no expectation block, because the expectation is a picture and
/// `docs/testing.md` keeps pictures for the gate.
fn gate_corpus(c: &mut Catalogue) {
    let legible_payloads = puppet::legible_payloads();
    for grouped in [true, false] {
        let doc = puppet::legible(grouped);
        c.push(
            if grouped { "legible" } else { "legible:flat" },
            Expect::Accepted,
            if grouped {
                "every part a flat colour and a plain shape, in three clusters a person can \
                 name: a cascade whose order is visible, a disc restricted to a mask beside one \
                 restricted to that mask's complement, and two overlapping members of a \
                 composite at half opacity over an opaque backdrop"
            } else {
                "`legible` with the composite gone and its opacity carried by each of the two \
                 members instead, which is the one structural difference the group cluster is \
                 read for"
            },
            archive_of(&doc, VERSION_MAJOR, VERSION_MINOR, &legible_payloads),
        );
    }
}

// ------------------------------------------------------------------ the base

fn base(c: &mut Catalogue) {
    let rigged = puppet::rigged();
    c.push(
        "rigged",
        Expect::Accepted,
        "the base valid puppet every other fixture is a variant of",
        archive_of(
            &rigged,
            VERSION_MAJOR,
            VERSION_MINOR,
            &puppet::texture_payloads(),
        ),
    );

    let one_part = puppet::one_part();
    c.push(
        "one-part",
        Expect::Accepted,
        "the smallest valid puppet: a root that contains, one part, one texture",
        archive_of(
            &one_part,
            VERSION_MAJOR,
            VERSION_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );

    // The smallest puppet rooted at a **deformer**. A cage may be the root,
    // because an undeformed cage is the plain container art sits in under a
    // shared transform — which is `DEF-4`'s acceptance half, against the chain
    // deformer's rejection.
    let mut one_cage_root = puppet::one_part();
    one_cage_root
        .obj()
        .insert("name".into(), json!("one-cage-root"));
    {
        let root = one_cage_root.node(N_ROOT);
        root.insert("kind".into(), json!("cage"));
        root.insert("name".into(), json!("body"));
        root.insert("rows".into(), json!(CAGE_ROWS));
        root.insert("columns".into(), json!(CAGE_COLUMNS));
        root.insert("extent".into(), json!(CAGE_EXTENT));
    }
    c.push(
        "one-cage-root",
        Expect::Accepted,
        "the smallest puppet rooted at a deformer: a cage, one part, one texture",
        archive_of(
            &one_cage_root,
            VERSION_MAJOR,
            VERSION_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );

    // A chain doubling back, so that two **non-adjacent** joints coincide.
    // Valid: arc length stays monotone and no link has zero length.
    let folded = puppet::chain_folded();
    c.push(
        "chain-folded",
        Expect::Accepted,
        "a chain whose polyline doubles back so its first and last joints share a \
         rest position, every adjacent pair a whole link apart",
        archive_of(
            &folded,
            VERSION_MAJOR,
            VERSION_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );

    // `one-part` with the wrapping composite gone, so the root is a part — the
    // one node kind the format refuses to root a puppet at.
    let mut root_is_part = puppet::one_part();
    root_is_part
        .obj()
        .insert("name".into(), json!("root-is-part"));
    root_is_part.obj().insert("root".into(), json!(N_FACE));
    root_is_part
        .obj()
        .get_mut("nodes")
        .and_then(Value::as_array_mut)
        .unwrap()
        .retain(|n| n.get("id").and_then(Value::as_u64) != Some(N_ROOT));
    root_is_part.node(N_FACE).insert("parent".into(), json!(0));
    c.push(
        "root-is-part",
        Expect::Rejected,
        "the root is a part, which is not a kind that contains",
        archive_of(
            &root_is_part,
            VERSION_MAJOR,
            VERSION_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );

    // A cage nested inside the first, carrying a part of its own which carries
    // a binding.
    c.variant(
        "rigged:deep",
        Expect::Accepted,
        "a second cage inside the first, with a part and a binding of its own",
        |doc| {
            doc.push_node(puppet::leaf_node(SPARE, "cage", "inner_body", N_BODY));
            doc.push_node(puppet::leaf_node(SPARE + 1, "part", "inner_part", SPARE));
            let binding = json!({
                "id": SPARE + 2,
                "kind": "transform",
                "parameter": P_HEAD_TURN,
                "target": SPARE + 1,
                "values": [
                    {"rotation": -0.05, "scale": [1.0, 1.0], "translation": [-2.0, 0.0]},
                    {"rotation": 0.0, "scale": [1.0, 1.0], "translation": [0.0, 0.0]},
                    {"rotation": 0.05, "scale": [1.0, 1.0], "translation": [2.0, 0.0]},
                ],
            });
            doc.obj()
                .get_mut("bindings")
                .and_then(Value::as_array_mut)
                .unwrap()
                .push(binding);
        },
    );

    // The physics subtree extended to a chain of twelve links under one anchor.
    // The length is in each link's name so the fixture states it itself.
    c.variant(
        "rigged:physics-chain",
        Expect::Accepted,
        "the physics subtree extended to a chain of twelve links under one anchor",
        |doc| {
            doc.node(N_PHYSICS_TIP)
                .insert("name".into(), json!("link_02_of_12"));
            doc.node(N_PHYSICS)
                .insert("name".into(), json!("link_01_of_12"));
            let mut parent = N_PHYSICS_TIP;
            for index in 3..=12u64 {
                let id = 1000 + index;
                let mut link = puppet::leaf_node(id, "physics", "", parent);
                {
                    let object = link.as_object_mut().unwrap();
                    object.insert("name".into(), json!(format!("link_{index:02}_of_12")));
                    object.insert("length".into(), json!(40.0));
                    object.insert("gravity".into(), json!(0.4));
                    object.insert("frequency".into(), json!(2.0));
                    object.insert("angle_damping".into(), json!(0.3));
                    object.insert("length_damping".into(), json!(0.55));
                    object.insert(
                        "transform".into(),
                        json!({
                            "rotation": 0.0,
                            "scale": [1.0, 1.0],
                            "translation": [0.0, 24.0],
                        }),
                    );
                }
                doc.push_node(link);
                parent = id;
            }
        },
    );

    // The physics node drives a parameter that a binding on one of its own
    // ancestors reads: a dataflow cycle broken in time, and valid.
    c.variant(
        "rigged:physics-drives-ancestor",
        Expect::Accepted,
        "the binding on the physics-driven parameter moved onto that node's ancestor",
        |doc| {
            doc.binding(B_BACK_TRANSFORM)
                .insert("target".into(), json!(N_BODY));
        },
    );

    // A puppet carrying no gravity uses the default rather than being invalid,
    // so a generator that has never heard of physics writes a valid file.
    c.variant(
        "rigged:no-gravity",
        Expect::Accepted,
        "the puppet's gravity absent, so the default stands",
        |doc| {
            doc.obj().remove("gravity");
        },
    );

    // Just under the provisional node-count load limit.
    c.variant(
        "rigged:near-limit",
        Expect::Accepted,
        "padded to one node under the provisional node-count load limit",
        |doc| {
            let existing = doc
                .obj()
                .get("nodes")
                .and_then(Value::as_array)
                .unwrap()
                .len();
            for index in 0..(PROVISIONAL_NODE_LIMIT - 1 - existing) {
                let id = 1000 + index as u64;
                doc.push_node(puppet::leaf_node(
                    id,
                    "cage",
                    &format!("filler_{index:03}"),
                    N_ROOT,
                ));
            }
        },
    );
}

// --------------------------------------------------------------- the version

fn versions(c: &mut Catalogue) {
    c.variant_at(
        "rigged:future-minor",
        Expect::Accepted,
        "a later minor version, licensing an unmarked core field, an unknown node kind \
         and an unfamiliar enumerated value",
        VERSION_MAJOR,
        VERSION_MINOR + 1,
        future_minor_unknowns,
    );

    c.variant_at(
        "rigged:future-minor-nonfinite",
        Expect::Accepted,
        "bytes that read as a non-finite number inside the opaquely preserved material",
        VERSION_MAJOR,
        VERSION_MINOR + 1,
        |doc| {
            future_minor_unknowns(doc);
            let placeholder = doc.raws.add("1e400");
            doc.node(SPARE).insert("strength".into(), placeholder);
        },
    );

    c.variant_at(
        "rigged:future-minor-nan-interpreted",
        Expect::Rejected,
        "a non-finite value in a known numeric field of a later-version file",
        VERSION_MAJOR,
        VERSION_MINOR + 1,
        |doc| raw_rotation(doc, N_HAIR, "1e400"),
    );

    c.variant_at(
        "rigged:future-minor-polarity-unfamiliar",
        Expect::Accepted,
        "an axis polarity value the format does not define, in a later-version file",
        VERSION_MAJOR,
        VERSION_MINOR + 1,
        unfamiliar_polarity,
    );

    // Section L's two fixtures: one unfamiliar inhabitant each for the two
    // enumerated **kind** fields the format defines. Both declare the later
    // minor, which is what licenses them — the gate is the declared version and
    // never recognisability (`EXT-8`).
    c.variant_at(
        "rigged:future-minor-deformer-kind",
        Expect::Accepted,
        "a deformer node kind the format does not define, inside a recognised cage, \
         carrying a part, a composite and a physics node of its own",
        VERSION_MAJOR,
        VERSION_MINOR + 1,
        unknown_deformer_kind,
    );

    c.variant_at(
        "rigged:future-minor-binding-kind",
        Expect::Accepted,
        "a binding kind the format does not define, on a recognised deformer",
        VERSION_MAJOR,
        VERSION_MINOR + 1,
        unknown_binding_kind,
    );

    c.variant_at(
        "rigged:old-version",
        Expect::Accepted,
        "an earlier minor version, which this build upgrades on save",
        VERSION_MAJOR,
        VERSION_MINOR - 1,
        |_| {},
    );

    c.variant_at(
        "rigged:breaking-version",
        Expect::Rejected,
        "a later major version, which is a declared break in compatibility",
        VERSION_MAJOR + 1,
        0,
        |_| {},
    );

    // The break the other way: a file at the major this model superseded,
    // carrying the stored shape that major admitted. Refused on the version
    // alone, before `puppet.json` is read — which is the whole of `BRK-1`, and
    // why `BRK-2` has no migration to forbid in any particular place.
    c.push(
        "superseded-part-deformer",
        Expect::Rejected,
        "the superseded major, carrying a part that owns its chain deformer",
        archive_of(
            &puppet::superseded_part_deformer(),
            DEFORMATION_BREAK_MAJOR,
            SUPERSEDED_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );

    // The second break, and the reason the constant above had to be named for
    // its own break rather than called "the superseded major": there are two,
    // and a fixture belongs to the one that produced it.
    c.push(
        "superseded-blend-duration",
        Expect::Rejected,
        "the major the blend fields superseded, carrying a track's blend_duration",
        archive_of(
            &puppet::superseded_blend_duration(),
            BLEND_FIELDS_BREAK_MAJOR,
            SUPERSEDED_MINOR,
            &[puppet::texture_payloads()[0].clone()],
        ),
    );

    // The same refusal with nothing readable behind it. `VER-8` pairs the two:
    // if both are refused identically, by the version rule, then nothing read
    // the body to decide — which is the only way to show a migration is absent
    // rather than merely unused, since a partial migration would have to parse
    // something first and this file gives it nothing to parse.
    c.push(
        "superseded-unreadable-body",
        Expect::Rejected,
        "the superseded major of the blend fields, with a puppet.json that is not JSON",
        {
            let (id, payload) = puppet::texture_payloads()[0].clone();
            archive::write(vec![
                Entry::new("puppet.json", b"\x00 not json, and never read".to_vec()),
                Entry::new(
                    "rigel2d.json",
                    puppet::manifest(BLEND_FIELDS_BREAK_MAJOR, SUPERSEDED_MINOR).into_bytes(),
                ),
                Entry::new(format!("textures/{id}.png"), payload),
            ])
        },
    );
}

// ------------------------------------------------------------ extension data

fn extensions(c: &mut Catalogue) {
    c.variant(
        "rigged:ext-unmarked",
        Expect::Rejected,
        "the same extension values with the marker removed, at the current version",
        hoist_wiggle_unmarked,
    );

    c.variant(
        "rigged:ext-no-version",
        Expect::Rejected,
        "extension data with no declared version",
        |doc| {
            let face = doc.node(N_FACE);
            let block = crate::json::extension_block(face);
            block
                .get_mut("com.example.wiggle")
                .and_then(Value::as_object_mut)
                .unwrap()
                .remove("version");
        },
    );

    c.variant(
        "rigged:ext-no-label",
        Expect::Rejected,
        "extension data with no human-readable name",
        |doc| {
            let face = doc.node(N_FACE);
            let block = crate::json::extension_block(face);
            block
                .get_mut("com.example.wiggle")
                .and_then(Value::as_object_mut)
                .unwrap()
                .remove("name");
        },
    );

    c.variant(
        "rigged:unmarked-core-data",
        Expect::Rejected,
        "a key the core format does not define, outside `x`",
        |doc| {
            doc.node(N_HAIR).insert("wiggle_amount".into(), json!(0.5));
        },
    );

    // The same two namespaces presented in the other order. The saved bytes are
    // expected to be `rigged`'s, because position is set by the canonical
    // ordering keyed on the marker, not by where the material arrived.
    c.variant(
        "rigged:ext-moved",
        Expect::Accepted,
        "`rigged`'s two extension namespaces written in the other order",
        |doc| {
            let reversed = format!(
                "{{\"com.example.wiggle\":{},\"com.alt.notes\":{}}}",
                serde_json::to_string(&puppet::wiggle_extension()).unwrap(),
                serde_json::to_string(&puppet::notes_extension()).unwrap(),
            );
            let placeholder = doc.raws.add(reversed);
            doc.node(N_BODY).insert("x".into(), placeholder);
        },
    );

    c.variant(
        "rigged:ext-unknown",
        Expect::Accepted,
        "a further extension namespace no build understands, with its own name and version",
        |doc| {
            let root = doc.node(N_ROOT);
            let block = crate::json::extension_block(root);
            block.insert(
                "com.example.ribbon".into(),
                puppet::extension(
                    "3.0",
                    "Ribbon Simulator",
                    json!({"ribbons": 3, "stiffness": 0.4}),
                ),
            );
        },
    );

    c.variant(
        "rigged:ext-declares-plugin",
        Expect::Accepted,
        "a declaration that the file carries data for a named extension at a named version",
        |doc| {
            let root = doc.node(N_ROOT);
            let block = crate::json::extension_block(root);
            block.insert(
                "com.example.physics-plus".into(),
                puppet::extension(
                    "2.0",
                    "Physics Plus",
                    json!({"solver": "verlet", "substeps": 4}),
                ),
            );
        },
    );

    c.variant(
        "rigged:ext-references-texture",
        Expect::Accepted,
        "extension data in an unreadable namespace that also names a referenced texture",
        |doc| {
            let hair = doc.node(N_HAIR);
            let block = crate::json::extension_block(hair);
            block.insert(
                "com.example.ribbon".into(),
                puppet::extension(
                    "3.0",
                    "Ribbon Simulator",
                    json!({"draws_with": T_HAIR, "ribbons": 2}),
                ),
            );
        },
    );

    // Hostile *shapes*, as inert data. Nothing here is ever resolved, spawned,
    // opened or interpolated — carrying it untouched is the whole assertion.
    c.variant(
        "rigged:ext-hostile",
        Expect::Accepted,
        "path-, URL-, command- and format-string-shaped values in every string-bearing field",
        |doc| {
            const HOSTILE: &[&str] = &[
                "/etc/passwd",
                "../../../../etc/shadow",
                "https://example.invalid/payload",
                "$(echo rigel) && echo rigel",
                "%s%n%d {0} {name}",
            ];
            doc.obj().insert("name".into(), json!(HOSTILE[0]));
            for (index, id) in [N_ROOT, N_BODY, N_FACE, N_HAIR, N_PHYSICS]
                .iter()
                .enumerate()
            {
                doc.node(*id)
                    .insert("name".into(), json!(HOSTILE[index % HOSTILE.len()]));
            }
            for (index, id) in [T_FACE, T_HAIR, T_MASK].iter().enumerate() {
                doc.texture(*id)
                    .insert("name".into(), json!(HOSTILE[index % HOSTILE.len()]));
            }
            for (index, id) in [P_HEAD_TURN, P_MOUTH_OPEN, P_BODY_LEAN, P_HAIR_SWAY]
                .iter()
                .enumerate()
            {
                doc.parameter(*id)
                    .insert("name".into(), json!(HOSTILE[index % HOSTILE.len()]));
            }
            doc.entity("animations", A_IDLE)
                .insert("name".into(), json!(HOSTILE[3]));
            let mapping = doc.entity("channel_mappings", CM_MOUTH);
            mapping.insert("channel".into(), json!([HOSTILE[2]]));
            mapping.insert("source".into(), json!(HOSTILE[1]));
            for (index, id) in [N_FACE, N_HAIR, N_HAIR_BACK, N_FACE_MASK]
                .iter()
                .enumerate()
            {
                let node = doc.node(*id);
                let provenance = node
                    .get_mut("provenance")
                    .and_then(Value::as_object_mut)
                    .unwrap();
                provenance.insert("source_id".into(), json!(HOSTILE[index % HOSTILE.len()]));
            }
            let face = doc.node(N_FACE);
            let block = crate::json::extension_block(face);
            block.insert(
                "com.example.hostile".into(),
                puppet::extension(
                    "1.0",
                    "../../etc/hosts",
                    json!({
                        "command": "$(echo rigel)",
                        "format": "%s%n",
                        "path": "/etc/passwd",
                        "traversal": "../../../../etc/shadow",
                        "url": "https://example.invalid/payload",
                    }),
                ),
            );
        },
    );
}

// ------------------------------------------------------------------ the tree

fn tree(c: &mut Catalogue) {
    c.variant(
        "rigged:cycle",
        Expect::Rejected,
        "the head of the physics chain reparented under its own child",
        |doc| {
            doc.node(N_PHYSICS)
                .insert("parent".into(), json!(N_PHYSICS_TIP));
        },
    );

    c.variant(
        "rigged:no-root",
        Expect::Rejected,
        "the puppet names no root",
        |doc| {
            doc.obj().insert("root".into(), json!(0));
        },
    );

    c.variant(
        "rigged:two-roots",
        Expect::Rejected,
        "a second node with no parent beside the root",
        |doc| {
            doc.node(N_HAIR_BACK).insert("parent".into(), json!(0));
        },
    );

    c.variant(
        "rigged:dangling-node-ref",
        Expect::Rejected,
        "a mask naming a node that is not there",
        |doc| {
            doc.node(N_HAIR)
                .insert("masks".into(), json!([{"source": 9999}]));
        },
    );

    c.variant(
        "rigged:dangling-texture-ref",
        Expect::Rejected,
        "a part naming a texture that is not there",
        |doc| {
            doc.node(N_HAIR_BACK).insert("texture".into(), json!(9999));
        },
    );

    c.variant(
        "rigged:dangling-param-ref",
        Expect::Rejected,
        "a binding naming a parameter that is not there",
        |doc| {
            doc.binding(B_BODY_TRANSFORM)
                .insert("parameter".into(), json!(9999));
        },
    );

    for &(name, parent, kind, note) in FORBIDDEN_CONTAINMENT {
        c.variant(name, Expect::Rejected, note, move |doc| {
            doc.push_node(puppet::leaf_node(SPARE, kind, "intruder", parent));
        });
    }

    // Every pair the containment table permits, in one file. The permit half of
    // the same table-driven criterion the fixtures above drive the refuse half
    // of. `rigged` already carries composite→cage, composite→part, cage→part,
    // cage→physics and physics→physics.
    c.variant(
        "rigged:containment-permitted",
        Expect::Accepted,
        "every container-and-child pair the containment table permits, in one file",
        |doc| {
            doc.push_node(puppet::leaf_node(SPARE, "cage", "nested_cage", N_BODY));
            doc.push_node(puppet::leaf_node(
                SPARE + 1,
                "composite",
                "nested_composite",
                N_BODY,
            ));
            doc.push_node(puppet::leaf_node(
                SPARE + 2,
                "composite",
                "inner_composite",
                SPARE + 1,
            ));
            doc.push_node(puppet::leaf_node(
                SPARE + 3,
                "physics",
                "composite_physics",
                SPARE + 1,
            ));
            // The chain deformer's pairs. `rigged` itself carries cage-contains-
            // chain and chain-contains-part, so what is left is a chain under a
            // composite and each remaining kind under a chain.
            doc.push_node(puppet::leaf_node(
                SPARE + 4,
                "chain_deformer",
                "composite_chain",
                N_ROOT,
            ));
            doc.push_node(puppet::leaf_node(
                SPARE + 5,
                "cage",
                "chain_cage",
                SPARE + 4,
            ));
            doc.push_node(puppet::leaf_node(
                SPARE + 6,
                "chain_deformer",
                "chain_chain",
                SPARE + 4,
            ));
            doc.push_node(puppet::leaf_node(
                SPARE + 7,
                "composite",
                "chain_composite",
                SPARE + 4,
            ));
            doc.push_node(puppet::leaf_node(
                SPARE + 8,
                "physics",
                "chain_physics",
                SPARE + 4,
            ));
        },
    );
}

// ----------------------------------------- parameters, keypoints and tracks

fn unfamiliar_polarity(doc: &mut Doc) {
    doc.parameter(P_HEAD_TURN)
        .get_mut("axes")
        .and_then(Value::as_array_mut)
        .unwrap()[0]
        .as_object_mut()
        .unwrap()
        .insert("polarity".into(), json!("radial"));
}

fn parameters_and_tracks(c: &mut Catalogue) {
    c.variant(
        "rigged:keypoints-unordered",
        Expect::Rejected,
        "a keypoint out of order along its axis",
        |doc| {
            doc.keypoint(P_HEAD_TURN, K_HEAD_LEFT)
                .insert("position".into(), json!([0.5]));
        },
    );

    c.variant(
        "rigged:keypoint-outside-declared-range",
        Expect::Rejected,
        "a keypoint past the range its parameter declares",
        |doc| {
            doc.keypoint(P_HEAD_TURN, K_HEAD_RIGHT)
                .insert("position".into(), json!([1.5]));
        },
    );

    // `VAL-30`: one coordinate per axis, refused in both directions, on a
    // keypoint and on a keyframe. Each of the four carries **one** defect, and
    // which entity each defect sits on is chosen so that it stays one:
    //
    // - a short position goes on the **first** keypoint of the two-dimensional
    //   parameter, and a long one on the **last** keypoint of a
    //   one-dimensional parameter. Anywhere else the neighbouring comparison
    //   reads as out of order as well, and the fixture would carry two;
    // - a long value's surplus coordinate is range-checked against nothing,
    //   which is the whole reason the rule exists, so no range rule fires with
    //   it.
    c.variant(
        "rigged:keypoint-coordinates-too-few",
        Expect::Rejected,
        "a keypoint carrying one coordinate where its parameter declares two axes",
        |doc| {
            doc.keypoint(P_BODY_LEAN, K_LEAN_FIRST)
                .insert("position".into(), json!([-1.0]));
        },
    );

    c.variant(
        "rigged:keypoint-coordinates-too-many",
        Expect::Rejected,
        "a keypoint carrying two coordinates where its parameter declares one axis",
        |doc| {
            doc.keypoint(P_HEAD_TURN, K_HEAD_RIGHT)
                .insert("position".into(), json!([1.0, 0.0]));
        },
    );

    c.variant(
        "rigged:keyframe-coordinates-too-few",
        Expect::Rejected,
        "a keyframe carrying one value where the parameter its track drives declares two axes",
        |doc| {
            let keyframes = doc
                .track(A_IDLE, TR_LEAN)
                .get_mut("keyframes")
                .and_then(Value::as_array_mut)
                .expect("the track has keyframes");
            keyframes[0]
                .as_object_mut()
                .unwrap()
                .insert("value".into(), json!([0.0]));
        },
    );

    c.variant(
        "rigged:keyframe-coordinates-too-many",
        Expect::Rejected,
        "a keyframe carrying two values where the parameter its track drives declares one axis",
        |doc| {
            let keyframes = doc
                .track(A_IDLE, TR_HEAD)
                .get_mut("keyframes")
                .and_then(Value::as_array_mut)
                .expect("the track has keyframes");
            keyframes[0]
                .as_object_mut()
                .unwrap()
                .insert("value".into(), json!([0.0, 0.0]));
        },
    );

    c.variant(
        "rigged:no-neutral-keypoint",
        Expect::Rejected,
        "a parameter with no neutral keypoint",
        |doc| {
            doc.keypoint(P_HEAD_TURN, K_HEAD_NEUTRAL).remove("neutral");
        },
    );

    c.variant(
        "rigged:two-neutral-keypoints",
        Expect::Rejected,
        "a parameter with two neutral keypoints",
        |doc| {
            doc.keypoint(P_HEAD_TURN, K_HEAD_LEFT)
                .insert("neutral".into(), json!(true));
        },
    );

    c.variant(
        "rigged:missing-polarity",
        Expect::Rejected,
        "a parameter axis declaring no polarity at all",
        |doc| {
            doc.parameter(P_HEAD_TURN)
                .get_mut("axes")
                .and_then(Value::as_array_mut)
                .unwrap()[0]
                .as_object_mut()
                .unwrap()
                .remove("polarity");
        },
    );

    c.variant(
        "rigged:polarity-value-unfamiliar",
        Expect::Rejected,
        "an axis polarity value the format does not define, at the current version",
        unfamiliar_polarity,
    );

    // The other side of section L's gate. `rigged:future-minor-binding-kind`
    // carries byte-for-byte the same binding at a later minor and is accepted,
    // so the pair is the differential assertion `EXT-8` asks for: the gate is
    // the **declared version** and nothing else.
    c.variant(
        "rigged:binding-kind-unfamiliar",
        Expect::Rejected,
        "a binding kind the format does not define, at the current version",
        unknown_binding_kind,
    );

    c.variant(
        "rigged:unknown-enum-unmarked",
        Expect::Rejected,
        "an unfamiliar value in a known enumerated field, at the current version",
        |doc| {
            doc.node(N_PHYSICS)
                .insert("output_source".into(), json!(["torque"]));
        },
    );

    c.variant(
        "rigged:binding-count-mismatch-unmarked",
        Expect::Rejected,
        "a deformation binding whose value count no longer matches its mesh, unmarked",
        drop_one_deformation_offset,
    );

    // The **surplus** mirror of the fixture above, which drops one. A build
    // comparing with `<` rather than `!=`, or one trusting a count it has
    // already allocated against, accepts this and is refused by nothing in the
    // corpus without it. A surplus is also the shape an out-of-bounds read is
    // driven by, which is why `concerns/security.md` is on this row.
    c.variant(
        "rigged:binding-count-surplus-unmarked",
        Expect::Rejected,
        "a deformation binding carrying one offset more than its mesh has \
         vertices, unmarked",
        add_one_deformation_offset,
    );

    c.variant(
        "rigged:binding-count-mismatch-marked-stale",
        Expect::Accepted,
        "the same mismatch, marked stale — the valid case",
        |doc| {
            drop_one_deformation_offset(doc);
            doc.binding(B_FACE_DEFORMATION)
                .insert("stale".into(), json!(true));
        },
    );

    c.variant(
        "rigged:binding-count-match-marked-stale",
        Expect::Rejected,
        "a binding marked stale whose value count does match its mesh",
        |doc| {
            doc.binding(B_FACE_DEFORMATION)
                .insert("stale".into(), json!(true));
        },
    );

    c.variant(
        "rigged:keyframes-unordered",
        Expect::Rejected,
        "a track's keyframes out of order in time",
        |doc| {
            doc.track(A_IDLE, TR_HEAD)
                .get_mut("keyframes")
                .and_then(Value::as_array_mut)
                .unwrap()[1]
                .as_object_mut()
                .unwrap()
                .insert("time".into(), json!(1.5));
        },
    );

    c.variant(
        "rigged:keyframe-outside-declared-range",
        Expect::Rejected,
        "a keyframe value past the range its parameter declares",
        |doc| {
            doc.track(A_IDLE, TR_HEAD)
                .get_mut("keyframes")
                .and_then(Value::as_array_mut)
                .unwrap()[1]
                .as_object_mut()
                .unwrap()
                .insert("value".into(), json!([1.5]));
        },
    );

    // One per field, not one for the pair (`VAL-26`, restated 2026-12-03): a
    // build that validates whichever field it validated before the rename
    // satisfies a one-fixture row while the other goes unchecked.
    c.variant(
        "rigged:blend-in-duration-negative",
        Expect::Rejected,
        "a track's blend-in duration below zero",
        |doc| {
            doc.track(A_IDLE, TR_HEAD)
                .insert("blend_in_duration".into(), json!(-0.25));
        },
    );

    c.variant(
        "rigged:blend-out-duration-negative",
        Expect::Rejected,
        "a track's blend-out duration below zero",
        |doc| {
            doc.track(A_IDLE, TR_HEAD)
                .insert("blend_out_duration".into(), json!(-0.25));
        },
    );

    // `VAL-33`: the superseded spelling is unmarked core data at this major,
    // and is refused as such. This is the row that catches a rename "migrated"
    // through the field rather than through the version rule, which the
    // version criteria cannot see because the file declares the current one.
    // Just over the ceiling, per field: a bound checked on whichever field the
    // author of the check had in mind leaves the other unbounded, which is the
    // same evasion the negative case needs two fixtures for. A sixty-fourth
    // over, because the ceiling is a bound on an authored value and the file
    // that tests it should be one somebody could plausibly have written.
    c.variant(
        "rigged:blend-in-duration-over-ceiling",
        Expect::Rejected,
        "a track's blend-in duration above the ceiling",
        |doc| {
            doc.track(A_IDLE, TR_HEAD)
                .insert("blend_in_duration".into(), json!(1.25 + 1.0 / 64.0));
        },
    );

    c.variant(
        "rigged:blend-out-duration-over-ceiling",
        Expect::Rejected,
        "a track's blend-out duration above the ceiling",
        |doc| {
            doc.track(A_IDLE, TR_HEAD)
                .insert("blend_out_duration".into(), json!(1.25 + 1.0 / 64.0));
        },
    );

    c.variant(
        "rigged:blend-duration-old-name",
        Expect::Rejected,
        "a track carrying the superseded field name at the current major",
        |doc| {
            doc.track(A_IDLE, TR_HEAD)
                .insert("blend_duration".into(), json!(0.25));
        },
    );

    c.variant(
        "rigged:two-tracks-one-parameter",
        Expect::Rejected,
        "one animation carrying two tracks for one parameter",
        |doc| {
            let extra = json!({
                "blend_in_duration": 0.0,
                "blend_out_duration": 0.25,
                "id": SPARE,
                "keyframes": [
                    {"time": 0.0, "value": [0.0]},
                    {"time": 1.0, "value": [-0.5]},
                ],
                "parameter": P_HEAD_TURN,
            });
            doc.entity("animations", A_IDLE)
                .get_mut("tracks")
                .and_then(Value::as_array_mut)
                .unwrap()
                .push(extra);
        },
    );

    c.variant(
        "rigged:two-base-drivers",
        Expect::Rejected,
        "one parameter fed by a channel mapping and a physics output at once",
        |doc| {
            doc.entity("channel_mappings", CM_MOUTH)
                .insert("parameter".into(), json!(P_HAIR_SWAY));
        },
    );
}

// ------------------------------------------------ the channel mappings
//
// A mapping carries one channel and one response curve **per axis** of the
// parameter it feeds, and a curve is a function over a domain: at least two
// points, ascending strictly by input. `VAL-31` and `VAL-32`.

/// The channel mapping onto `rigged`'s two-dimensional parameter.
///
/// Its identifier is above everything `rigged` carries and below the
/// high-water mark, like every other identifier a variant allocates.
const CM_LEAN: u64 = 1370;

/// A mapping onto the two-dimensional body-lean parameter, with whatever
/// channels and curves the caller wants in its two per-axis lists.
///
/// `P_BODY_LEAN` is the subject of all of these because the rule is about a
/// count against a parameter's axes: on a one-dimensional parameter *too few*
/// is no entries at all, which is a mapping naming no channel rather than a
/// mapping whose arity is wrong. Against two axes each fixture departs by
/// exactly one in the direction its name says, which is what task 1's
/// keypoint fixtures do and for the same reason.
///
/// `P_BODY_LEAN` carries no base driver in `rigged` — the physics node drives
/// `P_HAIR_SWAY` and the only mapping feeds `P_MOUTH_OPEN` — so adding this
/// one breaks no other rule.
fn lean_mapping(doc: &mut Doc, channels: Value, curves: Value) {
    push_channel_mapping(
        doc,
        json!({
            "channel": channels,
            "id": CM_LEAN,
            "parameter": P_BODY_LEAN,
            "response_curve": curves,
            "source": "",
        }),
    );
}

/// The two curves `rigged:two-axis-mapping` and its defect variants use.
///
/// Axis zero's spans the whole normalised channel and bends in the middle, so
/// that a case at `0.5` reads `0.25` rather than the midpoint a two-point line
/// would give. Axis one's spans `0.25..0.75` only, so a channel at `0.0` or
/// `1.0` is **outside its stored domain** and the curve holds its first and
/// last value there — which a build extrapolating instead would read as `0.15`
/// and `1.15`, both of them distinguishable from the held values and the
/// second only after the range clamp.
fn lean_curves() -> Value {
    json!([
        {"points": [[0.0, -1.0], [0.5, 0.25], [1.0, 1.0]]},
        {"points": [[0.25, 0.4], [0.75, 0.9]]},
    ])
}

fn lean_channels() -> Value {
    json!(["body_lean_x", "body_lean_y"])
}

fn channel_mappings(c: &mut Catalogue) {
    c.variant(
        "rigged:two-axis-mapping",
        Expect::Accepted,
        "a channel and a response curve per axis of a two-dimensional parameter, with the \
         value each axis takes committed",
        |doc| {
            lean_mapping(doc, lean_channels(), lean_curves());
            expect_evaluation(
                doc,
                json!({
                    "parameter": P_BODY_LEAN,
                    "channels": ["body_lean_x", "body_lean_y"],
                    // What each axis rests at with nothing sending.
                    "neutral": [0.0, 0.0],
                    "cases": [
                        {
                            "name": "each_axis_takes_its_own_channel",
                            "channel_values": [0.5, 0.25],
                            "expected": [0.25, 0.4],
                        },
                        {
                            "name": "and_moves_with_it_independently",
                            "channel_values": [1.0, 0.75],
                            "expected": [1.0, 0.9],
                        },
                        {
                            "name": "below_a_curves_stored_domain_it_holds_its_first_value",
                            "channel_values": [0.0, 0.0],
                            "expected": [-1.0, 0.4],
                        },
                        {
                            "name": "above_a_curves_stored_domain_it_holds_its_last_value",
                            "channel_values": [0.5, 1.0],
                            "expected": [0.25, 0.9],
                        },
                    ],
                }),
            );
        },
    );

    // **Too few goes on the two-dimensional parameter and too many on the
    // one-dimensional one**, which is where task 1's keypoint fixtures put
    // the same pair and here for a second reason as well: `AxisCount` is two,
    // because a parameter is one- or two-dimensional, so a third entry is
    // refused by the **reader** before the validator sees it and the fixture
    // would be attributable to the limit rather than to the rule.
    c.variant(
        "rigged:mapping-channels-too-few",
        Expect::Rejected,
        "a channel mapping naming one channel where its parameter declares two axes",
        |doc| lean_mapping(doc, json!(["body_lean_x"]), lean_curves()),
    );

    c.variant(
        "rigged:mapping-channels-too-many",
        Expect::Rejected,
        "a channel mapping naming two channels where its parameter declares one axis",
        |doc| {
            doc.entity("channel_mappings", CM_MOUTH)
                .insert("channel".into(), json!(["mouth_open", "mouth_wide"]));
        },
    );

    c.variant(
        "rigged:mapping-curves-too-few",
        Expect::Rejected,
        "a channel mapping carrying one response curve where its parameter declares two axes",
        |doc| {
            lean_mapping(
                doc,
                lean_channels(),
                json!([{"points": [[0.0, -1.0], [1.0, 1.0]]}]),
            );
        },
    );

    c.variant(
        "rigged:mapping-curves-too-many",
        Expect::Rejected,
        "a channel mapping carrying two response curves where its parameter declares one axis",
        |doc| {
            doc.entity("channel_mappings", CM_MOUTH).insert(
                "response_curve".into(),
                json!([
                    {"points": [[0.0, 0.0], [0.5, 0.7], [1.0, 1.0]]},
                    {"points": [[0.0, 0.0], [1.0, 1.0]]},
                ]),
            );
        },
    );

    // The two curve-shape defects go on the mapping `rigged` already carries,
    // which is the smallest edit that carries one defect: a curve of the wrong
    // shape says nothing about how many curves there are.
    c.variant(
        "rigged:curve-points-unordered",
        Expect::Rejected,
        "a response curve whose points descend by input",
        |doc| {
            doc.entity("channel_mappings", CM_MOUTH).insert(
                "response_curve".into(),
                json!([{"points": [[1.0, 1.0], [0.5, 0.7], [0.0, 0.0]]}]),
            );
        },
    );

    c.variant(
        "rigged:curve-one-point",
        Expect::Rejected,
        "a response curve of one point, which is not a function over a domain",
        |doc| {
            doc.entity("channel_mappings", CM_MOUTH)
                .insert("response_curve".into(), json!([{"points": [[0.5, 0.7]]}]));
        },
    );
}

// ------------------ the animation shape: modes, endings, triggers and order

/// The committed expectations `rigged:mixed-interpolation` carries.
///
/// Each row is a segment, a sample time inside it, and the value a conforming
/// evaluator gives there — **derived by hand from `docs/format.md`, never from
/// an implementation**, which is what `DET-4` asks of every expectation in the
/// corpus. Each one is exact rather than approximate, which is why the
/// fixture's keyframes are the values they are:
///
/// - stepped holds the earlier value, so any time in the segment gives it;
/// - inverse stepped takes the later value immediately, likewise;
/// - linear at a segment's midpoint is the midpoint of its two values;
/// - the symmetric Bézier's control points are reflections of each other about
///   the segment's midpoint, so by that symmetry the curve passes through that
///   midpoint exactly — at the midpoint time, the midpoint value;
/// - the degenerate Bézier is sampled at its two endpoints, which every cubic
///   through them reproduces exactly whatever its control points are. Its
///   interior is `INTERP-5`'s sweep and has no closed form to commit.
const MIXED_INTERPOLATION_SAMPLES: &[(&str, f64, f64)] = &[
    ("stepped", 0.5, -1.0),
    ("inverse_stepped", 1.5, 0.0),
    ("linear", 2.5, 0.25),
    ("bezier_symmetric", 3.5, 0.75),
    ("bezier_degenerate", 4.0, 1.0),
    ("bezier_degenerate", 5.0, 0.0),
];

/// The namespace the committed expectations ride in.
///
/// They are not core format data, so outside `x` they would be unmarked and
/// invalid. Inside it they are ordinary extension data: marked, inert, and
/// carried untouched through a save, which is exactly what a fixture's
/// expectations need to be.
const EXPECTATIONS: &str = "com.rigel2d.fixture-expectations";

/// `rigged`'s head-turn track rebuilt with one segment per interpolation mode.
///
/// Six keyframes, five segments: stepped, inverse stepped, linear (stored as
/// nothing, because linear is the absent form), a symmetric Bézier and a
/// degenerate one whose control points both sit on the segment's earlier
/// keyframe. The last keyframe carries no mode, because it opens no segment.
///
/// The lean track is left alone, so the same file carries an all-linear track
/// storing no mode anywhere — `INTERP-2`'s other half.
fn mixed_interpolation(doc: &mut Doc) {
    doc.track(A_IDLE, TR_HEAD).insert(
        "keyframes".into(),
        json!([
            puppet::keyframe_with(0.0, -1.0, INTERP_STEPPED),
            puppet::keyframe_with(1.0, -0.5, INTERP_INVERSE_STEPPED),
            puppet::keyframe(2.0, 0.0),
            puppet::keyframe_bezier(3.0, 0.5, [(3.25, 0.5), (3.75, 1.0)]),
            puppet::keyframe_bezier(4.0, 1.0, [(4.0, 1.0), (4.0, 1.0)]),
            puppet::keyframe(5.0, 0.0),
        ]),
    );

    let samples: Vec<Value> = MIXED_INTERPOLATION_SAMPLES
        .iter()
        .map(|(segment, time, value)| json!({"segment": segment, "time": time, "value": value}))
        .collect();
    let animation = doc.entity("animations", A_IDLE);
    let block = crate::json::extension_block(animation);
    block.insert(
        EXPECTATIONS.into(),
        puppet::extension(
            "1.0",
            "Fixture expectations",
            json!({"samples": samples, "track": TR_HEAD}),
        ),
    );
}

/// Put a Bézier segment on the head-turn track's middle keyframe, so that the
/// segment from 0.5 to 1.0 is a cubic. The defect fixtures below each break one
/// thing about it and nothing else.
fn install_bezier(doc: &mut Doc, controls: Value) {
    install_bezier_on(doc, TR_HEAD, 1, controls);
}

/// The same, on a stated track and a stated keyframe of it.
///
/// `rigged:control-point-coordinates-too-few` needs the **two-dimensional**
/// parameter's track, which is the only place a control point can carry one
/// coordinate too few.
fn install_bezier_on(doc: &mut Doc, track: u64, at: usize, controls: Value) {
    let keyframes = doc
        .track(A_IDLE, track)
        .get_mut("keyframes")
        .and_then(Value::as_array_mut)
        .expect("the track has keyframes");
    let opening = keyframes[at]
        .as_object_mut()
        .expect("a keyframe is an object");
    opening.insert("interpolation".into(), json!(INTERP_BEZIER));
    if !controls.is_null() {
        opening.insert("control_points".into(), controls);
    }
}

/// Add an animation with a stated end behaviour and a stated set of tracks.
fn push_animation(doc: &mut Doc, id: u64, name: &str, behaviour: &str, tracks: Value) {
    doc.obj()
        .get_mut("animations")
        .and_then(Value::as_array_mut)
        .expect("animations is an array")
        .push(json!({
            "end_behaviour": behaviour,
            "id": id,
            "name": name,
            "tracks": tracks,
        }));
}

/// Set one animation's list of triggers.
fn set_triggers(doc: &mut Doc, animation: u64, triggers: Value) {
    doc.entity("animations", animation)
        .insert("triggers".into(), triggers);
}

/// The event name nothing raises. A plugin's, by its shape — the set of names
/// is open precisely so that a puppet made for a plugin the recipient lacks
/// still opens.
const EVENT_UNRAISED: &str = "plugin_ribbon_snapped";

/// The animation that waits on the unraised event **and nothing else**.
const A_RIBBON: u64 = 940;
const TR_RIBBON: u64 = 941;

/// An animation waiting on the load event, the source-lost event and one
/// nothing raises — and a second animation waiting on that unraised name
/// alone.
///
/// # Why the second animation is there
///
/// `LOST-3` asserts that *the animation behind the unraised name never
/// starts* while *the other triggers are unaffected*, and `LOST-4` asserts
/// that raising the load event starts its own animation. With every trigger
/// on one animation those two criteria cannot both hold of this fixture: the
/// animation behind the unraised name is also the animation the load event
/// starts, so it is playing, and `LOST-3` has nothing left to observe. The
/// clause presumes an animation behind the unraised name **alone**, and this
/// is it.
///
/// `A_IDLE` keeps all three triggers, so what the fixture already carried is
/// unchanged: an animation naming one event twice is what is invalid, and two
/// animations naming one event is ordinary. The second one is what makes the
/// unraised name observable — a build firing every trigger whatever its name
/// starts this animation, and nothing else in the corpus would catch it.
///
/// Triggers are canonically ordered by event name, which on `A_IDLE` is also
/// alphabetical.
fn triggered(doc: &mut Doc) {
    set_triggers(
        doc,
        A_IDLE,
        json!([
            puppet::trigger(EVENT_ON_LOAD),
            puppet::trigger(EVENT_UNRAISED),
            puppet::trigger(EVENT_SOURCE_LOST),
        ]),
    );
    push_animation(
        doc,
        A_RIBBON,
        "ribbon",
        END_HOLD,
        json!([{
            "blend_in_duration": 0.0,
            "blend_out_duration": 0.25,
            "id": TR_RIBBON,
            "keyframes": [
                puppet::keyframe(0.0, 0.0),
                puppet::keyframe(1.0, 1.0),
            ],
            "parameter": P_MOUTH_OPEN,
        }]),
    );
    set_triggers(doc, A_RIBBON, json!([puppet::trigger(EVENT_UNRAISED)]));
}

/// The rigger's order, differing from identifier order; `mappable: false` on
/// the parameter a channel mapping feeds *and* on one no mapping feeds; and a
/// track on the mapped parameter, so one parameter is mapped, animated and
/// declared not mappable at once. The physics-driven parameter carries no
/// order, which is legal and sorts it last.
fn ordered_parameters(doc: &mut Doc) {
    for (parameter, order) in [(P_HEAD_TURN, 3), (P_MOUTH_OPEN, 1), (P_BODY_LEAN, 2)] {
        doc.parameter(parameter)
            .insert("order".into(), json!(order));
    }
    for parameter in [P_MOUTH_OPEN, P_HAIR_SWAY] {
        doc.parameter(parameter)
            .insert("mappable".into(), json!(false));
    }
    doc.entity("animations", A_IDLE)
        .get_mut("tracks")
        .and_then(Value::as_array_mut)
        .unwrap()
        .push(json!({
            "blend_in_duration": 0.0,
            "blend_out_duration": 0.15,
            "id": 930,
            "keyframes": [
                puppet::keyframe(0.0, 0.0),
                puppet::keyframe(1.0, 1.0),
            ],
            "parameter": P_MOUTH_OPEN,
        }));
}

/// Hang a marked note on one entity, in a namespace no build understands.
///
/// `com.alt.notes` is already in `rigged`, on a node. The fixtures below put
/// the same shape of material on the entities the animation shape added, each
/// of which a reader reaches by a route of its own — three of them addressed
/// by **position** inside the entity that owns them.
fn annotate(entity: &mut serde_json::Map<String, Value>, note: &str) {
    let block = crate::json::extension_block(entity);
    block.insert(
        "com.alt.notes".into(),
        puppet::extension("0.4", "Rig Notes", json!({ "note": note })),
    );
}

/// One keyframe of one track, by its position in the list.
fn keyframe_at(
    doc: &mut Doc,
    animation: u64,
    track: u64,
    at: usize,
) -> &mut serde_json::Map<String, Value> {
    doc.track(animation, track)
        .get_mut("keyframes")
        .and_then(Value::as_array_mut)
        .expect("the track has keyframes")[at]
        .as_object_mut()
        .expect("a keyframe is an object")
}

/// One trigger of one animation, by its position in the list.
fn trigger_at(doc: &mut Doc, animation: u64, at: usize) -> &mut serde_json::Map<String, Value> {
    doc.entity("animations", animation)
        .get_mut("triggers")
        .and_then(Value::as_array_mut)
        .expect("the animation has triggers")[at]
        .as_object_mut()
        .expect("a trigger is an object")
}

fn animation_shape(c: &mut Catalogue) {
    // ------------------------------------------------- the accepted fixtures

    c.variant(
        "rigged:mixed-interpolation",
        Expect::Accepted,
        "one track carrying every interpolation mode, a symmetric Bézier and a degenerate \
         one, with the sample expectations committed as extension data",
        mixed_interpolation,
    );

    // One animation per end behaviour, each with a known last keyframe,
    // duration and blend. The releasing one carries two tracks with different
    // blend durations, because `blend_out_duration` is the track's and tracks in
    // one animation may release at different rates.
    //
    // **Its two tracks declare a blend-in that differs from their own
    // blend-out, and one of them declares no blend-out at all** — the catalogue
    // row restated 2026-12-03. Both halves are what a rename breaks: a build
    // reading `blend_in_duration` at the leaving end cuts the head-turn track
    // off at its last keyframe, which `END-3` catches, and fades the body-lean
    // track over `0.4`s where the file asked for nothing, which `BLEND-4`'s
    // leaving half catches. A fixture whose two tracks both blended out could
    // not state the second of those.
    //
    // The head-turn track keeps a blend-in of **zero** deliberately: `END-3`
    // samples the release by seeking, and a track that had to ramp in would
    // contribute nothing at a seek-and-sample taken the instant the animation
    // started, which is a fact about the sampling route rather than about the
    // release. The body-lean track is sampled by playing forward, where its
    // `0.4`s blend-in completes a second before the release.
    c.variant(
        "rigged:endings",
        Expect::Accepted,
        "one animation per end behaviour, the releasing one blending out at two rates",
        |doc| {
            push_animation(
                doc,
                910,
                "held",
                END_HOLD,
                json!([{
                    "blend_in_duration": 0.0,
                    "blend_out_duration": 0.5,
                    "id": 911,
                    "keyframes": [
                        puppet::keyframe(0.0, 0.0),
                        puppet::keyframe(2.0, 1.0),
                    ],
                    "parameter": P_MOUTH_OPEN,
                }]),
            );
            push_animation(
                doc,
                920,
                "released",
                END_RELEASE,
                json!([
                    {
                        "blend_in_duration": 0.0,
                        "blend_out_duration": 0.75,
                        "id": 921,
                        "keyframes": [
                            puppet::keyframe(0.0, 0.0),
                            puppet::keyframe(1.5, -1.0),
                        ],
                        "parameter": P_HEAD_TURN,
                    },
                    {
                        "blend_in_duration": 0.4,
                        "blend_out_duration": 0.0,
                        "id": 922,
                        "keyframes": [
                            {"time": 0.0, "value": [0.0, 0.0]},
                            {"time": 1.5, "value": [0.5, 0.5]},
                        ],
                        "parameter": P_BODY_LEAN,
                    },
                ]),
            );
        },
    );

    c.variant(
        "rigged:triggered",
        Expect::Accepted,
        "an animation waiting on the load event, the source-lost event and one nothing \
         raises, and a second waiting on that unraised name alone",
        triggered,
    );

    // An event name shaped like a condition. The set of names is open at every
    // version, so this is a valid puppet — and nothing in it is evaluated,
    // which is the whole of the assertion and of I1.
    c.variant(
        "rigged:trigger-expression-shaped-event",
        Expect::Accepted,
        "an event name shaped like a condition, which is a name like any other",
        |doc| {
            set_triggers(
                doc,
                A_IDLE,
                json!([puppet::trigger("head_turn > 0.5 and mouth_open == 1")]),
            );
        },
    );

    c.variant(
        "rigged:ordered-parameters",
        Expect::Accepted,
        "a rigger's parameter order unlike identifier order, with `mappable: false` on a \
         mapped parameter and on an unmapped one",
        ordered_parameters,
    );

    // --------------- marked extension data, on each entity added by this round
    //
    // The corpus carried marked material on a node and on an animation, and on
    // nothing else the animation shape added. Each fixture below is one of the
    // fixtures above with one further namespace under `x` and no other change,
    // so that the entity it sits on is the only thing that distinguishes it.
    // What a conforming loader does with each is the same: accept it, and
    // carry the material through a save untouched.

    c.variant(
        "rigged:ext-on-trigger",
        Expect::Accepted,
        "marked extension data on a trigger, which the writer addresses by its position in a \
         list it orders",
        |doc| {
            triggered(doc);
            annotate(
                trigger_at(doc, A_IDLE, 1),
                "the ribbon event comes from the plugin",
            );
        },
    );

    c.variant(
        "rigged:ext-on-keyframe",
        Expect::Accepted,
        "marked extension data on a keyframe that also carries an interpolation mode, so the \
         preserved material sits beside a core field the build reads",
        |doc| {
            mixed_interpolation(doc);
            annotate(
                keyframe_at(doc, A_IDLE, TR_HEAD, 0),
                "hold the turn until the head snaps over",
            );
        },
    );

    c.variant(
        "rigged:ext-on-control-point",
        Expect::Accepted,
        "marked extension data on a control point of the symmetric Bézier segment, the deepest \
         position-addressed place the format has",
        |doc| {
            mixed_interpolation(doc);
            annotate(
                keyframe_at(doc, A_IDLE, TR_HEAD, 3)
                    .get_mut("control_points")
                    .and_then(Value::as_array_mut)
                    .expect("the keyframe opens a Bézier segment")[0]
                    .as_object_mut()
                    .expect("a control point is an object"),
                "the editor's own handle for this control point",
            );
        },
    );

    c.variant(
        "rigged:ext-on-parameter",
        Expect::Accepted,
        "marked extension data on a parameter carrying an order, which is owner-keyed and sits \
         beside a field a reordering edits",
        |doc| {
            ordered_parameters(doc);
            annotate(
                doc.parameter(P_HEAD_TURN),
                "the rigger put the head turn last on purpose",
            );
        },
    );

    // ---------------------- the canonical writer's rules, which bind no reader

    c.variant(
        "rigged:interpolation-linear-explicit",
        Expect::Accepted,
        "a segment spelling out `linear`, which is the absent form the writer canonicalises to",
        |doc| {
            doc.track(A_IDLE, TR_HEAD)
                .get_mut("keyframes")
                .and_then(Value::as_array_mut)
                .unwrap()[1]
                .as_object_mut()
                .unwrap()
                .insert("interpolation".into(), json!("linear"));
        },
    );

    c.variant(
        "rigged:mappable-true-explicit",
        Expect::Accepted,
        "a parameter spelling out `mappable: true`, which is absent when true",
        |doc| {
            doc.parameter(P_HEAD_TURN)
                .insert("mappable".into(), json!(true));
        },
    );

    c.variant(
        "rigged:triggers-unsorted",
        Expect::Accepted,
        "an animation's triggers in an order the canonical writer would not emit",
        |doc| {
            set_triggers(
                doc,
                A_IDLE,
                json!([
                    puppet::trigger(EVENT_SOURCE_LOST),
                    puppet::trigger(EVENT_ON_LOAD),
                ]),
            );
        },
    );

    // ---------------------------- an unfamiliar value, on each side of the gate

    c.variant(
        "rigged:interpolation-value-unfamiliar",
        Expect::Rejected,
        "an interpolation mode the format does not define, at the current version",
        unfamiliar_interpolation,
    );

    c.variant_at(
        "rigged:future-minor-interpolation-unfamiliar",
        Expect::Accepted,
        "an interpolation mode the format does not define, on a segment in the middle of a \
         track, in a later-version file",
        VERSION_MAJOR,
        VERSION_MINOR + 1,
        unfamiliar_interpolation,
    );

    c.variant(
        "rigged:end-behaviour-value-unfamiliar",
        Expect::Rejected,
        "an end behaviour the format does not define, at the current version",
        unfamiliar_end_behaviour,
    );

    c.variant_at(
        "rigged:future-minor-end-behaviour-unfamiliar",
        Expect::Accepted,
        "an end behaviour the format does not define, in a later-version file",
        VERSION_MAJOR,
        VERSION_MINOR + 1,
        unfamiliar_end_behaviour,
    );

    // ------------------------------------------------------------ the defects

    c.variant(
        "rigged:end-behaviour-absent",
        Expect::Rejected,
        "an animation declaring no end behaviour, for which no default is stated",
        |doc| {
            doc.entity("animations", A_IDLE).remove("end_behaviour");
        },
    );

    c.variant(
        "rigged:interpolation-on-last-keyframe",
        Expect::Rejected,
        "an interpolation mode on a track's last keyframe, which opens no segment",
        |doc| {
            let keyframes = doc
                .track(A_IDLE, TR_HEAD)
                .get_mut("keyframes")
                .and_then(Value::as_array_mut)
                .unwrap();
            let last = keyframes.len() - 1;
            keyframes[last]
                .as_object_mut()
                .unwrap()
                .insert("interpolation".into(), json!(INTERP_STEPPED));
        },
    );

    c.variant(
        "rigged:trigger-extra-field",
        Expect::Rejected,
        "a trigger carrying a condition beside its event name, which is unmarked data",
        |doc| {
            set_triggers(
                doc,
                A_IDLE,
                json!([{"condition": "head_turn > 0.5", "event": EVENT_ON_LOAD}]),
            );
        },
    );

    c.variant(
        "rigged:duplicate-trigger-event",
        Expect::Rejected,
        "one animation naming one scene event twice",
        |doc| {
            set_triggers(
                doc,
                A_IDLE,
                json!([
                    puppet::trigger(EVENT_ON_LOAD),
                    puppet::trigger(EVENT_ON_LOAD),
                ]),
            );
        },
    );

    c.variant(
        "rigged:bezier-without-control-points",
        Expect::Rejected,
        "a segment declaring Bézier and carrying no control points",
        |doc| install_bezier(doc, Value::Null),
    );

    c.variant(
        "rigged:bezier-control-time-outside-segment",
        Expect::Rejected,
        "a Bézier control time past the later keyframe of its segment",
        |doc| {
            install_bezier(
                doc,
                json!([puppet::keyframe(0.625, 0.5), puppet::keyframe(1.25, 0.0)]),
            );
        },
    );

    c.variant(
        "rigged:bezier-control-value-nonfinite",
        Expect::Rejected,
        "a Bézier control value that overflows to infinity",
        |doc| {
            let placeholder = doc.raws.add("1e400");
            install_bezier(
                doc,
                json!([
                    puppet::keyframe(0.625, 0.5),
                    {"time": 0.875, "value": [placeholder]},
                ]),
            );
        },
    );

    // The arity rule reaches a control point's `value` as well, and the two
    // fixtures below are the control-point half of `VAL-30`. Each installs a
    // well-formed Bézier segment and departs from the arity on **one** of its
    // two control points: the times stay inside the segment and the values
    // stay finite, so neither fixture also breaks a neighbouring rule.
    c.variant(
        "rigged:control-point-coordinates-too-many",
        Expect::Rejected,
        "a Bézier control point carrying two values where the parameter its track drives \
         declares one axis",
        |doc| {
            install_bezier(
                doc,
                json!([
                    {"time": 0.625, "value": [0.5, 0.0]},
                    puppet::keyframe(0.875, 0.5),
                ]),
            );
        },
    );

    c.variant(
        "rigged:control-point-coordinates-too-few",
        Expect::Rejected,
        "a Bézier control point carrying one value where the parameter its track drives \
         declares two axes",
        |doc| {
            // The lean track's two keyframes span 0.0 to 1.0, so the first one
            // opens the segment and both control times sit inside it.
            install_bezier_on(
                doc,
                TR_LEAN,
                0,
                json!([
                    {"time": 0.25, "value": [0.125, 0.0625]},
                    {"time": 0.75, "value": [0.375]},
                ]),
            );
        },
    );

    c.variant(
        "rigged:control-value-nonfinite-without-bezier",
        Expect::Rejected,
        "a non-finite control value on a keyframe that declares no Bézier segment",
        |doc| {
            // No `interpolation` member at all, so the segment is linear — the
            // absent form. A reader reads `control_points` whatever the mode
            // says, so a check gated on the mode never sees this number and it
            // reaches a writer that cannot spell it. `format.md` *Validation*
            // requires every number finite, with no mode attached to the
            // requirement.
            let placeholder = doc.raws.add("1e400");
            let keyframes = doc
                .track(A_IDLE, TR_HEAD)
                .get_mut("keyframes")
                .and_then(Value::as_array_mut)
                .expect("the track has keyframes");
            keyframes[1].as_object_mut().unwrap().insert(
                "control_points".into(),
                json!([
                    puppet::keyframe(0.625, 0.5),
                    {"time": 0.875, "value": [placeholder]},
                ]),
            );
        },
    );

    c.variant(
        "rigged:control-point-coordinates-without-bezier",
        Expect::Rejected,
        "a Bézier control point carrying two values where the parameter its track drives \
         declares one axis, on a keyframe that declares no Bézier segment",
        |doc| {
            // **The arity half of `rigged:control-value-nonfinite-without-bezier`,
            // and the only fixture that can catch a mode-gated arity check.**
            // Both control-point arity fixtures above install a well-formed
            // Bézier segment, so wrapping the check in `if interpolation ==
            // Bezier` leaves every one of their assertions passing — and
            // `VAL-30` names the ungating as a requirement: *on a control
            // point the rule is **not** gated on the segment's mode*.
            //
            // No `interpolation` member, so the segment is linear — the
            // absent form. The values are finite and the times sit inside the
            // segment, so this fixture breaks the arity rule and nothing
            // else.
            let keyframes = doc
                .track(A_IDLE, TR_HEAD)
                .get_mut("keyframes")
                .and_then(Value::as_array_mut)
                .expect("the track has keyframes");
            keyframes[1].as_object_mut().unwrap().insert(
                "control_points".into(),
                json!([
                    puppet::keyframe(0.625, 0.5),
                    {"time": 0.875, "value": [0.5, 0.25]},
                ]),
            );
        },
    );

    // ------------------------------------------------------ just over a limit

    c.variant(
        "rigged:coordinates-over-limit",
        Expect::Rejected,
        "a keyframe carrying one coordinate more than the declared limit on a stored \
         coordinate list",
        |doc| {
            // The limit bounds the allocation sized from this array's length,
            // and is reached by the reader before any parameter is resolved.
            // How many coordinates a keyframe may legally carry against its
            // parameter's axes is the arity rule, which the validator reaches
            // later — which is why the figure is three orders of magnitude
            // above what that rule admits. This fixture breaks both, and the
            // limit is what refuses it, because the reader runs first.
            let coordinates: Vec<Value> = (0..=PROVISIONAL_COORDINATE_COUNT)
                .map(|_| json!(0.0))
                .collect();
            let keyframes = doc
                .track(A_IDLE, TR_HEAD)
                .get_mut("keyframes")
                .and_then(Value::as_array_mut)
                .expect("the track has keyframes");
            keyframes[0]
                .as_object_mut()
                .unwrap()
                .insert("value".into(), Value::Array(coordinates));
        },
    );

    c.variant(
        "rigged:triggers-over-limit",
        Expect::Rejected,
        "an animation carrying one trigger more than the declared limit on `triggers`",
        |doc| {
            let triggers: Vec<Value> = (0..=PROVISIONAL_TRIGGERS_PER_ANIMATION)
                .map(|index| puppet::trigger(&format!("event_{index:03}")))
                .collect();
            set_triggers(doc, A_IDLE, Value::Array(triggers));
        },
    );

    c.variant(
        "rigged:keyframes-over-aggregate",
        Expect::Rejected,
        "one keyframe more than the whole-puppet aggregate limit, with every per-track and \
         per-animation count inside its own",
        pad_past_the_aggregate_keyframe_limit,
    );
}

/// The parameters the bulk tracks drive, with the arity of each one's keyframe
/// values. All four of `rigged`'s, so that the fixture adds no parameter and
/// the parameter count stays where `rigged` leaves it.
///
/// Zero is inside every one of these parameters' declared ranges, which is what
/// lets every bulk keyframe carry the same value.
const BULK_TRACK_PARAMETERS: &[(u64, usize)] = &[
    (P_HEAD_TURN, 1),
    (P_MOUTH_OPEN, 1),
    (P_BODY_LEAN, 2),
    (P_HAIR_SWAY, 1),
];

/// Pad `rigged` to exactly one keyframe over the aggregate limit.
///
/// **Every other limit has to stay clear**, or the fixture is refused for a
/// rule its catalogue note does not name — which is precisely how the two
/// earlier figures for this limit failed, and why `format.md` *Load limits* now
/// carries all three ceilings in one table. So:
///
/// - **no track comes near [`KEYFRAMES_PER_TRACK`]**: the padding is spread at
///   half that figure per track. Filling each track to exactly the per-track
///   limit would also be legal and would need fewer of them, but it would leave
///   this fixture resting on whether that limit is read as admitting its own
///   figure or refusing it — and an inclusive-versus-exclusive reading of a
///   neighbouring limit is the shape of mistake that has already cost this
///   fixture two rounds. Daylight costs four more tracks;
/// - the tracks drive parameters `rigged` already has, cycling through them and
///   opening another animation each time the list wraps, because an animation
///   carries at most one track per parameter. So neither the parameter count
///   nor the animation count moves anywhere near its own limit;
/// - the keyframes are spelled as plainly as the rest of the corpus, which
///   keeps the payload text around 8 MB against a 64 MiB limit and the parse
///   tree around 120 MB against 256 MiB.
///
/// Counting what `rigged` already carries rather than assuming it is what makes
/// this exact: a keyframe added to the base fixture would otherwise push this
/// one silently to two over, and *just over* would stop being true.
fn pad_past_the_aggregate_keyframe_limit(doc: &mut Doc) {
    let carried: usize = doc
        .obj()
        .get("animations")
        .and_then(Value::as_array)
        .expect("animations is an array")
        .iter()
        .flat_map(|animation| {
            animation["tracks"]
                .as_array()
                .expect("an animation has tracks")
        })
        .map(|track| {
            track["keyframes"]
                .as_array()
                .expect("a track has keyframes")
                .len()
        })
        .sum();
    let mut remaining = AGGREGATE_KEYFRAME_LIMIT + 1 - carried;

    // Half the per-track limit, so every track sits clear of it on both sides
    // of any reading.
    let per_track = KEYFRAMES_PER_TRACK / 2;
    let mut id = 5000;
    let mut animation = 940;
    let mut tracks = Vec::new();
    let mut parameters = BULK_TRACK_PARAMETERS.iter().cycle();
    let mut opened = 0;
    while remaining > 0 {
        if opened == BULK_TRACK_PARAMETERS.len() {
            push_animation(
                doc,
                animation,
                &format!("bulk_{animation}"),
                END_LOOP,
                Value::Array(std::mem::take(&mut tracks)),
            );
            animation += 1;
            opened = 0;
        }
        let &(parameter, axes) = parameters.next().expect("the cycle never ends");
        let count = remaining.min(per_track);
        let keyframes: Vec<Value> = (0..count)
            .map(|at| json!({"time": at as f64, "value": vec![0.0; axes]}))
            .collect();
        tracks.push(json!({
            "blend_in_duration": 0.0,
            "blend_out_duration": 0.0,
            "id": id,
            "keyframes": keyframes,
            "parameter": parameter,
        }));
        id += 1;
        opened += 1;
        remaining -= count;
    }
    push_animation(
        doc,
        animation,
        &format!("bulk_{animation}"),
        END_LOOP,
        Value::Array(tracks),
    );
}

/// The middle keyframe of the head-turn track is the earlier keyframe of the
/// second of its two segments, so a mode set here sits in the middle of the
/// track rather than at either end of it — which is what `UNF-1` asks for, so
/// that a build treating the track as contributing nothing can be told apart
/// from one that drops only the segment.
fn unfamiliar_interpolation(doc: &mut Doc) {
    doc.track(A_IDLE, TR_HEAD)
        .get_mut("keyframes")
        .and_then(Value::as_array_mut)
        .unwrap()[1]
        .as_object_mut()
        .unwrap()
        .insert("interpolation".into(), json!("ease_elastic"));
}

fn unfamiliar_end_behaviour(doc: &mut Doc) {
    doc.entity("animations", A_IDLE)
        .insert("end_behaviour".into(), json!("ping_pong"));
}

/// Shorten every keypoint's offset list by one vertex, so the deformation no
/// longer matches the mesh it applies to.
/// One offset **more** than the mesh has vertices, at every keypoint.
///
/// The last offset repeated rather than a new value: the fixture is about the
/// count and nothing else.
fn add_one_deformation_offset(doc: &mut Doc) {
    let values = doc
        .binding(B_FACE_DEFORMATION)
        .get_mut("values")
        .and_then(Value::as_array_mut)
        .unwrap();
    for per_keypoint in values.iter_mut() {
        let offsets = per_keypoint.as_array_mut().unwrap();
        let last = offsets.last().cloned().expect("at least one offset");
        offsets.push(last);
    }
}

fn drop_one_deformation_offset(doc: &mut Doc) {
    let values = doc
        .binding(B_FACE_DEFORMATION)
        .get_mut("values")
        .and_then(Value::as_array_mut)
        .unwrap();
    for per_keypoint in values.iter_mut() {
        per_keypoint.as_array_mut().unwrap().pop();
    }
}

// ----------------------------------------------------------------- numbers

fn numbers(c: &mut Catalogue) {
    // JSON has no literal for a quiet NaN. A writer that is not ours emits the
    // bare token — Python's json module does, by default — so that is what the
    // fixture carries. README.md records that this one is not strict JSON and
    // the other two are.
    c.variant(
        "rigged:nan",
        Expect::Rejected,
        "a number this build interprets that is not a number",
        |doc| raw_rotation(doc, N_HAIR, "NaN"),
    );

    c.variant(
        "rigged:positive-infinity",
        Expect::Rejected,
        "a number this build interprets that overflows to positive infinity",
        |doc| raw_rotation(doc, N_HAIR_BACK, "1e400"),
    );

    c.variant(
        "rigged:negative-infinity",
        Expect::Rejected,
        "a number this build interprets that overflows to negative infinity",
        |doc| raw_rotation(doc, N_FACE_MASK, "-1e400"),
    );

    // Finite as a 64-bit literal, infinite once narrowed to the precision the
    // runtime evaluates in.
    c.variant(
        "rigged:nonfinite-after-narrowing",
        Expect::Rejected,
        "a value finite at 64 bits and infinite at the precision evaluation uses",
        |doc| {
            doc.node(N_FACE)
                .get_mut("transform")
                .and_then(Value::as_object_mut)
                .unwrap()
                .insert("translation".into(), json!([3.5e38, -8.0]));
        },
    );
}

// ------------------------------------------------------------- identifiers

fn identifiers(c: &mut Catalogue) {
    c.variant(
        "rigged:dup-id-same-kind",
        Expect::Rejected,
        "two parameters sharing an identifier",
        |doc| {
            doc.parameter(P_MOUTH_OPEN)
                .insert("id".into(), json!(P_HEAD_TURN));
        },
    );

    c.variant(
        "rigged:dup-id-cross-kind",
        Expect::Rejected,
        "a node and a texture sharing an identifier",
        |doc| {
            doc.node(N_PHYSICS_TIP).insert("id".into(), json!(T_FACE));
        },
    );

    c.variant(
        "rigged:id-above-high-water-mark",
        Expect::Rejected,
        "an identifier above the high-water mark the puppet records",
        |doc| {
            let joints = doc
                .node(N_CHAIN)
                .get_mut("joints")
                .and_then(Value::as_array_mut)
                .unwrap();
            let last = joints.len() - 1;
            joints[last]
                .as_object_mut()
                .unwrap()
                .insert("id".into(), json!(HIGH_WATER_MARK + 1));
        },
    );

    // **The identity rules reach an entry of a kind this build cannot read.**
    // `EXT-7` governs what the API *reports*, and an opaque entry is no reported
    // entity; uniqueness and the high-water mark are **file-integrity** rules,
    // which report nothing and read no field but `id`. Without these two the
    // next identifier this build issues collides with an opaque one, and a
    // future build that understands that kind sees two entities sharing it —
    // written by us, out of a file we accepted.
    //
    // Both declare the later minor, which is what licenses an unfamiliar kind
    // at all. One defect each, and two different rules.
    c.variant_at(
        "rigged:future-minor-kind-dup-id",
        Expect::Rejected,
        "a node of a kind this build does not know, sharing a texture's identifier, \
         in a later-version file",
        VERSION_MAJOR,
        VERSION_MINOR + 1,
        |doc| {
            // Childless, so nothing beneath it is orphaned by the collision and
            // the file carries exactly one defect.
            doc.push_node(puppet::leaf_node(
                T_FACE,
                "warp_deformer",
                "warp_field",
                N_BODY,
            ));
        },
    );

    c.variant_at(
        "rigged:future-minor-binding-kind-above-mark",
        Expect::Rejected,
        "a binding of a kind this build does not know, carrying an identifier above \
         the high-water mark, in a later-version file",
        VERSION_MAJOR,
        VERSION_MINOR + 1,
        |doc| {
            let binding = json!({
                "id": HIGH_WATER_MARK + 1,
                "kind": "warp",
                "parameter": P_BODY_LEAN,
                "target": N_BODY,
                "values": [
                    {"swirl": -0.4}, {"swirl": -0.2}, {"swirl": 0.0},
                    {"swirl": 0.1}, {"swirl": 0.4}, {"swirl": 0.6},
                ],
            });
            doc.obj()
                .get_mut("bindings")
                .and_then(Value::as_array_mut)
                .expect("rigged carries bindings")
                .push(binding);
        },
    );

    c.variant(
        "rigged:id-zero",
        Expect::Rejected,
        "an entity carrying the reserved identifier zero",
        |doc| {
            let joints = doc
                .node(N_CHAIN)
                .get_mut("joints")
                .and_then(Value::as_array_mut)
                .unwrap();
            let last = joints.len() - 1;
            joints[last]
                .as_object_mut()
                .unwrap()
                .insert("id".into(), json!(0));
        },
    );
}

// ---------------------------------------------------------------- physics

fn physics(c: &mut Catalogue) {
    for &(name, field, value, note) in DEGENERATE_PHYSICS {
        c.variant(name, Expect::Rejected, note, move |doc| {
            doc.node(N_PHYSICS).insert(field.into(), json!(value));
        });
    }

    // `one-entry-per-axis` on the **other** base driver the format defines.
    // `rigged`'s physics node drives `hair_sway`, which declares one axis and
    // carries one entry in each list.
    //
    // **Too few goes on a two-dimensional parameter and too many on the
    // one-dimensional one**, which is where the keypoint and channel-mapping
    // fixtures put the same pair, and here for the same second reason:
    // `AxisCount` is two, because a parameter is one- or two-dimensional, so a
    // third entry is refused by the **reader** before the validator sees it
    // and the fixture would be attributable to the limit rather than to the
    // rule.
    //
    // Too few is the list **absent**, which is what a writer taking the
    // physics table's defaults for list-level defaults would emit. Nothing
    // else about the node changes, so the count is the whole defect.
    for (name, field, note) in [
        (
            "rigged:physics-sources-too-few",
            "output_source",
            "a physics node naming one output source where the parameter it drives declares two \
             axes",
        ),
        (
            "rigged:physics-scales-too-few",
            "output_scale",
            "a physics node carrying one output scale where the parameter it drives declares two \
             axes",
        ),
    ] {
        c.variant(name, Expect::Rejected, note, move |doc| {
            // Moved onto the two-dimensional parameter, which carries no base
            // driver of its own, so the node still drives exactly one thing.
            let node = doc.node(N_PHYSICS);
            node.insert("output".into(), json!(P_BODY_LEAN));
            node.insert(
                "output_source".into(),
                json!(if field == "output_source" {
                    vec!["length"]
                } else {
                    vec!["length", "angle"]
                }),
            );
            node.insert(
                "output_scale".into(),
                json!(if field == "output_scale" {
                    vec![0.75]
                } else {
                    vec![0.75, 0.5]
                }),
            );
        });
    }

    for (name, field, note) in [
        (
            "rigged:physics-sources-too-many",
            "output_source",
            "a physics node naming two output sources where the parameter it drives declares one \
             axis",
        ),
        (
            "rigged:physics-scales-too-many",
            "output_scale",
            "a physics node carrying two output scales where the parameter it drives declares one \
             axis",
        ),
    ] {
        c.variant(name, Expect::Rejected, note, move |doc| {
            let node = doc.node(N_PHYSICS);
            if field == "output_source" {
                node.insert("output_source".into(), json!(["length", "angle"]));
            } else {
                node.insert("output_scale".into(), json!([0.75, 0.5]));
            }
        });
    }
}

// --------------------------------------------------------------- textures

fn textures(c: &mut Catalogue) {
    // A texture no part references, as a third-party writer would produce.
    let mut doc = puppet::rigged();
    doc.obj()
        .get_mut("textures")
        .and_then(Value::as_array_mut)
        .unwrap()
        .push(json!({
            "authored_size": [16, 16],
            "crop": [0, 0, 16, 16],
            "id": 23,
            "name": "unused_draft",
        }));
    let mut payloads = puppet::texture_payloads();
    payloads.push((23, image::payload(16, 16, 4)));
    c.push(
        "rigged:orphan-texture",
        Expect::Accepted,
        "a fourth texture no part references",
        archive_of(&doc, VERSION_MAJOR, VERSION_MINOR, &payloads),
    );

    // A payload present but undecodable. Not a rejection: the texture is
    // reported unreadable, the part keeps its reference, and a save writes the
    // bytes back rather than re-encoding something it could not read.
    let doc = puppet::rigged();
    let mut payloads = puppet::texture_payloads();
    payloads[0] = (T_FACE, image::corrupt_payload());
    c.push(
        "rigged:texture-payload-corrupt",
        Expect::Accepted,
        "one texture payload present and undecodable",
        archive_of(&doc, VERSION_MAJOR, VERSION_MINOR, &payloads),
    );

    // Texture flips: one part with none, one with left–right, a third sharing
    // the same payload with both axes set.
    c.variant(
        "rigged:flipped-pair",
        Expect::Accepted,
        "three parts sharing one texture with none, one and both flip axes set",
        |doc| {
            doc.node(N_HAIR_BACK).insert(
                "texture_flip".into(),
                json!({"left_right": true, "top_bottom": false}),
            );
            let mut third = puppet::leaf_node(SPARE, "part", "hair_side", N_ROOT);
            third.as_object_mut().unwrap().insert(
                "texture_flip".into(),
                json!({"left_right": true, "top_bottom": true}),
            );
            doc.push_node(third);
        },
    );
}

// ---------------------------------------------- the container, not the JSON

fn containers(c: &mut Catalogue) {
    let doc = puppet::rigged();
    let manifest_bytes = manifest(VERSION_MAJOR, VERSION_MINOR).into_bytes();
    let puppet_bytes = doc.to_json().into_bytes();
    let payloads = puppet::texture_payloads();

    let honest_entries = |bomb: Option<RawEntry>| -> Vec<RawEntry> {
        let mut entries = vec![
            RawEntry::deflated("puppet.json", &puppet_bytes),
            RawEntry::deflated("rigel2d.json", &manifest_bytes),
        ];
        for (id, bytes) in &payloads {
            match &bomb {
                Some(_) if *id == T_FACE => {}
                _ => entries.push(RawEntry::stored(
                    &format!("textures/{id}.png"),
                    bytes.clone(),
                )),
            }
        }
        if let Some(bomb) = bomb {
            entries.insert(2, bomb);
        }
        entries
    };

    // Declares a size within any plausible limit and expands to a quarter of a
    // gigabyte. The limit has to be enforced against bytes actually
    // decompressed; the declaration is good only for refusing early.
    let expansion = vec![0u8; 256 * 1024 * 1024];
    let mut bomb = RawEntry::deflated(&format!("textures/{T_FACE}.png"), &expansion);
    bomb.declared_uncompressed = 1024;
    c.push(
        "rigged:decompression-bomb",
        Expect::Rejected,
        "an entry declaring 1 KiB and expanding to 256 MiB",
        rawzip::write(&honest_entries(Some(bomb))),
    );

    // An entry name at the largest a zip name field can express.
    let mut entries = honest_entries(None);
    let long = "a".repeat(u16::MAX as usize);
    entries.push(RawEntry::stored_named(
        long.into_bytes(),
        b"ignored".to_vec(),
    ));
    c.push(
        "rigged:entry-name-overlong",
        Expect::Rejected,
        "an entry name 65535 bytes long",
        rawzip::write(&entries),
    );

    // Two entries under one name, with different contents.
    let mut entries = honest_entries(None);
    entries.insert(
        1,
        RawEntry::deflated("puppet.json", br#"{"id":2,"name":"second"}"#),
    );
    c.push(
        "rigged:duplicate-entry-names",
        Expect::Rejected,
        "two entries named `puppet.json`, with different contents",
        rawzip::write(&entries),
    );

    // The second entry's central-directory offset points into the first
    // entry's data, so the two regions overlap.
    let mut entries = honest_entries(None);
    entries[1].offset_override = Some(40);
    c.push(
        "rigged:overlapping-local-header-data",
        Expect::Rejected,
        "a central-directory offset landing inside another entry's data",
        rawzip::write(&entries),
    );

    // An entry name the format does not define. Well formed as an archive,
    // which is why this one is written by the canonical writer.
    let mut archive_entries = vec![
        Entry::new("notes.txt", b"an entry the format does not define".to_vec()),
        Entry::new("puppet.json", puppet_bytes.clone()),
        Entry::new("rigel2d.json", manifest_bytes.clone()),
    ];
    for (id, bytes) in &payloads {
        archive_entries.push(Entry::new(format!("textures/{id}.png"), bytes.clone()));
    }
    c.push(
        "rigged:undefined-entry-name",
        Expect::Rejected,
        "an entry the format's table does not define",
        archive::write(archive_entries),
    );

    // `rigged` repacked the way ordinary tooling repacks it. `zip -r` emits a
    // directory marker for `textures/` by default, and a reader that refuses
    // one refuses every puppet a third party has opened and rezipped, which is
    // the whole of `TOOL-3`. Caught at task 9's gate.
    let mut marked = vec![
        Entry::new("puppet.json", puppet_bytes.clone()),
        Entry::new("rigel2d.json", manifest_bytes.clone()),
    ];
    for (id, bytes) in &payloads {
        marked.push(Entry::new(format!("textures/{id}.png"), bytes.clone()));
    }
    c.push(
        "rigged:directory-marker",
        Expect::Accepted,
        "a `textures/` directory marker, as ordinary repacking tooling emits",
        archive::write_with_directory_markers(marked.clone(), &["textures/"]),
    );

    // A payload inside every byte limit whose *parsed tree* is not. Dense
    // tiny array elements cost many times their text — each is a 32-byte enum
    // plus a separately allocated number string — so a legal `puppet.json`
    // can expand past the whole load's memory budget while every byte limit
    // reads green. Before `LIM-8`'s parse-tree figure existed, a 63 KB archive
    // of this shape reached 1.9 GiB resident; the elements here are sized to
    // pass the parse-tree limit while keeping the committed fixture small.
    let mut amplifying: Vec<u8> = Vec::new();
    amplifying.extend_from_slice(br#"{"format":"rigel2d","parse_bomb":["#);
    for n in 0..3_200_000u32 {
        if n > 0 {
            amplifying.push(b',');
        }
        amplifying.push(b'0');
    }
    amplifying.extend_from_slice(b"]}");
    let mut bomb_entries = vec![
        Entry::new("puppet.json", amplifying),
        Entry::new("rigel2d.json", manifest_bytes.clone()),
    ];
    for (id, bytes) in &payloads {
        bomb_entries.push(Entry::new(format!("textures/{id}.png"), bytes.clone()));
    }
    c.push(
        "rigged:parse-tree-bomb",
        Expect::Rejected,
        "a payload inside every byte limit whose parsed tree is not",
        archive::write(bomb_entries),
    );

    // The same marker deflated rather than stored, which is `size == 0` with a
    // compressed size of two. The first fix for the gate's catch keyed on the
    // compressed size and so accepted the stored form and refused this one —
    // the same defect in a narrower shape, and the reason the boundary below
    // is now pinned from both sides.
    c.push(
        "rigged:directory-marker-deflated",
        Expect::Accepted,
        "a `textures/` directory marker written deflated, as Python's `zipfile` emits",
        archive::write_with_deflated_directory_markers(marked.clone(), &["textures/"]),
    );

    // A directory the format's entry table does not name. Tolerating markers
    // must not become tolerating any empty entry.
    c.push(
        "rigged:directory-marker-undefined",
        Expect::Rejected,
        "an `assets/` directory marker, which the entry table does not name",
        archive::write_with_directory_markers(marked.clone(), &["assets/"]),
    );

    // `textures/` carrying bytes is a name the format does not define, not a
    // marker, however the archive spells it.
    let mut fat = marked.clone();
    fat.push(Entry::new(
        "textures/",
        b"an entry wearing a marker's name".to_vec(),
    ));
    c.push(
        "rigged:directory-marker-not-empty",
        Expect::Rejected,
        "a `textures/` entry carrying bytes, which is not a marker",
        archive::write_naming_a_directory(fat),
    );
}

// ------------------------------------------------- the evaluation fixtures
//
// Six fixtures for the evaluation pass, added for S4. Each is `rigged` or
// `rigged:layered` with the material one group of criteria needs, and each
// carries its **committed expectation** as extension data under
// [`EXPECTATIONS`], in the shape `rigged:mixed-interpolation` established:
// derived by hand from `docs/evaluation.md`, never from an implementation,
// which is what `DET-4` asks of every expectation in this corpus.
//
// # Why the numbers are the numbers
//
// Every expected value below is exact in binary, so an assertion can be an
// equality rather than a tolerance. Where a criterion is about the **order** of
// a sum — `DET-4`, `ADD-4` — the three contributions are a large value, a small
// one and the large value's negation, chosen so that the sum differs by
// grouping at the precision the pass evaluates in: `1e8 + 1.0` rounds back to
// `1e8` in `f32`, so the specified order gives `1.0` and a build that pairs the
// two large values first gives `0.0`. In `f64` both give `1.0` and the fixture
// would assert nothing, which is the second place this corpus now depends on
// the evaluation precision being `f32` — `rigged:float-range` is the first.

/// `rigged:three-deform`: the brow parameter, whose only purpose is to be a
/// third parameter with an identifier **above** the bindings', so that
/// composing in parameter order and composing in binding order are different
/// orders.
const P3D_BROW: u64 = 1300;
const K3D_BROW_NEUTRAL: u64 = 1301;
const K3D_BROW_RAISED: u64 = 1302;
/// The second and third deformation bindings on the face part. The first is
/// `rigged`'s own `B_FACE_DEFORMATION`, repointed.
const B3D_SECOND: u64 = 1303;
const B3D_THIRD: u64 = 1304;

/// `rigged:layered`: the mouth-open parameter's neutral keypoint, moved off
/// zero.
///
/// *One parameter whose neutral keypoint is not zero* is the clause the
/// catalogue row opens with, and it is the clause that makes `ADD-2` mean
/// something: a track resting at the neutral pose contributes a true zero only
/// if the subtraction is a subtraction of something.
const KL_MOUTH_NEUTRAL: u64 = 1310;
const AL_UP: u64 = 1311;
const TL_UP: u64 = 1312;
const AL_DOWN: u64 = 1313;
const TL_DOWN: u64 = 1314;
const AL_SMALL: u64 = 1315;
const TL_SMALL: u64 = 1316;
const AL_NEUTRAL: u64 = 1317;
const TL_NEUTRAL: u64 = 1318;
const AL_LONE: u64 = 1319;
const TL_LONE: u64 = 1320;
/// A parameter with **no base driver** and a neutral keypoint off zero, for
/// `ADD-2`'s second half: a lone track evaluates to its authored value to
/// within one rounding and is deliberately not required to be bit-identical.
const PL_BROW_RAISE: u64 = 1321;
const KL_BROW_LOW: u64 = 1322;
const KL_BROW_NEUTRAL: u64 = 1323;
const KL_BROW_HIGH: u64 = 1324;

/// `rigged:order-sensitive`: a parameter whose range admits the large value,
/// its negation and the small one.
const PO_ORDER: u64 = 1330;
const KO_LOW: u64 = 1331;
const KO_NEUTRAL: u64 = 1332;
const KO_HIGH: u64 = 1333;
const CMO_ORDER: u64 = 1334;
const AO_SMALL: u64 = 1335;
const TO_SMALL: u64 = 1336;
const AO_NEGATE: u64 = 1337;
const TO_NEGATE: u64 = 1338;

/// `rigged:saturating`: the animation that takes the sum past the range, and
/// the binding that has to evaluate at the edge the clamp produced.
const AS_OVER: u64 = 1340;
const TS_OVER: u64 = 1341;
const BS_AT_EDGE: u64 = 1342;

/// `rigged:float-range`: a parameter whose declared range reaches the float
/// limit.
const PF_WIDE: u64 = 1350;
const KF_LOW: u64 = 1351;
const KF_NEUTRAL: u64 = 1352;
const KF_HIGH: u64 = 1353;
const BF_WIDE: u64 = 1354;
const AF_OVERFLOW_A: u64 = 1355;
const TF_OVERFLOW_A: u64 = 1356;
const AF_OVERFLOW_B: u64 = 1357;
const TF_OVERFLOW_B: u64 = 1358;
const AF_CANCEL_A: u64 = 1359;
const TF_CANCEL_A: u64 = 1360;
const AF_CANCEL_B: u64 = 1361;
const TF_CANCEL_B: u64 = 1362;
const AF_CANCEL_C: u64 = 1363;
const TF_CANCEL_C: u64 = 1364;
const AF_CANCEL_D: u64 = 1365;
const TF_CANCEL_D: u64 = 1366;

/// `rigged:sparse-grid`: the two-dimensional parameter whose fourth corner
/// nobody authored, and the binding that reads it.
const PS_PUPIL: u64 = 1380;
const KS_CENTRE: u64 = 1381;
const KS_UP: u64 = 1382;
const KS_ACROSS: u64 = 1383;
const BS_PUPIL: u64 = 1384;

/// `rigged:sparse-grid-nonseparable`: the 3×2 parameter whose stored data no
/// separable surface fits, and the binding that reads it.
const PN_MOUTH_SHAPE: u64 = 1390;
const KN_IN_SHUT: u64 = 1391;
const KN_IN_OPEN: u64 = 1392;
const KN_NEUTRAL: u64 = 1393;
const KN_OPEN: u64 = 1394;
const KN_OUT_SHUT: u64 = 1395;
const BN_MOUTH_SHAPE: u64 = 1396;

/// `rigged:sparse-grid-diagonal`: the parameter whose two stored positions sit
/// on a diagonal, and the binding that reads it.
const PD_BROW_SHAPE: u64 = 1400;
const KD_NEUTRAL: u64 = 1401;
const KD_BOTH_RAISED: u64 = 1402;
const BD_BROW_SHAPE: u64 = 1403;

/// `rigged:sparse-grid-transform` and `…-authored`: the parameter whose fourth
/// grid position one of the pair stores and the other does not, and the
/// **transform** binding that reads it.
const PT_HAIR_FLICK: u64 = 1410;
const KT_REST: u64 = 1411;
const KT_SWEPT: u64 = 1412;
const KT_LIFTED: u64 = 1413;
const KT_BOTH: u64 = 1414;
const BT_HAIR_FLICK: u64 = 1415;

// --------------------------------------------------------- `rigged:blending`
//
// Five parameters, one per track, so that **no track sums with another** and a
// parameter's evaluated value is that one track's contribution and nothing
// else. Each carries a neutral keypoint at `0.25` — `rigged:layered`'s
// non-zero neutral, which `BLEND-3` needs: a build weighting the keyframe
// value rather than the keyframe value less the neutral keypoint contributes
// `−neutral` at a factor of zero, and a neutral of zero hides it.
//
// Every figure here is exact in binary, so the committed control samples are
// equalities rather than tolerances, and **no figure here is a ramp value**:
// no document states what shape a blend ramp has, so the fixture commits none
// (`Criteria not written`, `docs/requirements/puppet-acceptance.md`).

/// The track whose curve **changes sign inside its own blend-in interval**,
/// which is what tells a weight on the contribution from a delayed playhead:
/// at the committed sample the curve has already crossed, so a build that
/// delays the playhead reads back the pre-crossing sign rather than a merely
/// smaller number (`BLEND-3`).
const PB_SIGN: u64 = 1430;
const KB_SIGN_LOW: u64 = 1431;
const KB_SIGN_NEUTRAL: u64 = 1432;
const KB_SIGN_HIGH: u64 = 1433;

/// The track with the **longest blend-in**, longer than the animation's loop,
/// so that its ramp spans a wrap (`BLEND-5`). Its curve is flat, so the
/// parameter shows the factor directly and a wrap cannot be mistaken for the
/// curve moving.
const PB_FLAT: u64 = 1434;
const KB_FLAT_LOW: u64 = 1435;
const KB_FLAT_NEUTRAL: u64 = 1436;
const KB_FLAT_HIGH: u64 = 1437;

/// The track declaring **no blend-in** and a non-zero blend-out — the entering
/// half of `BLEND-4`, which has to be at full strength on the entry frame
/// while the two above are ramping in the same run.
const PB_ABSENT: u64 = 1438;
const KB_ABSENT_LOW: u64 = 1439;
const KB_ABSENT_NEUTRAL: u64 = 1440;
const KB_ABSENT_HIGH: u64 = 1441;

/// The releasing animation's two tracks, whose pairs are **transposed**
/// (`BLEND-6`): a build reading one field at both ends agrees with a correct
/// one wherever a track's two durations agree, and these never do.
const PB_LEAD: u64 = 1442;
const KB_LEAD_LOW: u64 = 1443;
const KB_LEAD_NEUTRAL: u64 = 1444;
const KB_LEAD_HIGH: u64 = 1445;
const PB_FOLLOW: u64 = 1446;
const KB_FOLLOW_LOW: u64 = 1447;
const KB_FOLLOW_NEUTRAL: u64 = 1448;
const KB_FOLLOW_HIGH: u64 = 1449;

const AB_LOOP: u64 = 1450;
const TB_SIGN: u64 = 1451;
const TB_FLAT: u64 = 1452;
const TB_ABSENT: u64 = 1453;
const AB_RELEASE: u64 = 1455;
const TB_LEAD: u64 = 1456;
const TB_FOLLOW: u64 = 1457;

/// The neutral keypoint every `rigged:blending` parameter carries.
const BLEND_NEUTRAL: f64 = 0.25;

/// The large value, its negation and the small one, in the order the sum is
/// specified to take them.
///
/// `1e8` is exactly representable in `f32` and the spacing of the floats there
/// is 8, so adding one to it rounds straight back. Both halves matter: exact,
/// so the expectation is an equality; and coarse, so the grouping shows.
const LARGE: f64 = 1.0e8;
const SMALL: f64 = 1.0;

/// How far `rigged:float-range` drives its wide parameter.
///
/// Finite in `f32` — the maximum is about `3.4028e38` — and two of them are
/// not, which is the whole of the fixture.
const NEAR_FLOAT_LIMIT: f64 = 3.0e38;

/// A track that holds one value for a second, at full strength from its first
/// frame and gone the moment it leaves the sum.
///
/// **Both durations are zero, and for different reasons.**
/// `blend_in_duration` is zero so that no expectation below depends on how
/// many frames have passed since the animation started;
/// `blend_out_duration` is zero so that the animation's end is not a confound
/// either. Each blend is the subject somewhere it belongs — `END-3` and
/// `BLEND-4`'s leaving half over `rigged:endings`, `BLEND-2` and the rest
/// over `rigged:blending` — and neither belongs here.
///
/// The sentence this replaces said *a track blends in over its declared
/// duration* while naming the **leaving** field. It was true of neither: no
/// build has ever blended in over `blend_duration`, and the rename moved the
/// name without moving the claim.
fn flat_track(id: u64, parameter: u64, value: f64) -> Value {
    json!({
        "blend_in_duration": 0.0,
        "blend_out_duration": 0.0,
        "id": id,
        "keyframes": [puppet::keyframe(0.0, value), puppet::keyframe(1.0, value)],
        "parameter": parameter,
    })
}

/// An animation holding one flat track. **Holding**, so that its contribution
/// stands for as long as a test plays it rather than restarting or releasing.
fn flat_animation(
    doc: &mut Doc,
    animation: u64,
    name: &str,
    track: u64,
    parameter: u64,
    value: f64,
) {
    push_animation(
        doc,
        animation,
        name,
        END_HOLD,
        json!([flat_track(track, parameter, value)]),
    );
}

/// Append a parameter. New identifiers are above every one `rigged` carries,
/// so appending keeps `parameters` in identifier order.
fn push_parameter(doc: &mut Doc, parameter: Value) {
    doc.obj()
        .get_mut("parameters")
        .and_then(Value::as_array_mut)
        .expect("parameters is an array")
        .push(parameter);
}

/// Append a binding, likewise in identifier order.
fn push_binding(doc: &mut Doc, binding: Value) {
    doc.obj()
        .get_mut("bindings")
        .and_then(Value::as_array_mut)
        .expect("bindings is an array")
        .push(binding);
}

/// Append a channel mapping, likewise.
fn push_channel_mapping(doc: &mut Doc, mapping: Value) {
    doc.obj()
        .get_mut("channel_mappings")
        .and_then(Value::as_array_mut)
        .expect("channel_mappings is an array")
        .push(mapping);
}

/// The committed expectation, on the puppet itself.
///
/// On the top-level object rather than on an entity, because these
/// expectations are about what a **pass** produces rather than about one
/// animation's curve: the plan names the parameters to drive, the animations
/// to play and the value that must come out. Marked extension data, so it is
/// inert, carried untouched through a save, and valid — unmarked, it would be
/// core data the format does not define.
fn expect_evaluation(doc: &mut Doc, data: Value) {
    let block = crate::json::extension_block(doc.obj());
    block.insert(
        EXPECTATIONS.into(),
        puppet::extension("1.0", "Fixture expectations", data),
    );
}

/// A per-vertex offset list for the face part's four-vertex quad, carrying one
/// x offset on the first vertex and another on the second.
fn face_offsets(first_x: f64, second_x: f64) -> Value {
    json!([[first_x, 0.0], [second_x, 0.0], [0.0, 0.0], [0.0, 0.0]])
}

fn zero_face_offsets() -> Value {
    face_offsets(0.0, 0.0)
}

/// `rigged:three-deform`: one node, three deformations with known offsets.
///
/// The three bindings sit on three **different** parameters, and the
/// parameters' identifiers are in a different order from the bindings'. That
/// is the whole design: `docs/evaluation.md` fixes the order as ascending
/// **binding** identifier, a stored collection is already in that order, and a
/// build that walked parameters instead would agree with the specification on
/// any fixture whose bindings happen to be in parameter order. Here they are
/// not, and the two orders give different answers in the last bits.
///
/// | Binding | Parameter | Offset on vertex 0 | on vertex 1 |
/// |---|---|---|---|
/// | `B_FACE_DEFORMATION`, 51 | brow, 1300 | `+1e8` | `+3` |
/// | 1303 | mouth open, 31 | `-1e8` | `+5` |
/// | 1304 | head turn, 30 | `+1.0` | `+7` |
///
/// Ascending binding identifier gives `((1e8) - 1e8) + 1 = 1.0` on vertex 0.
/// Ascending **parameter** identifier gives `((1.0) - 1e8) + 1e8 = 0.0`.
/// Vertex 1 sums to 15 whatever the order, which is `ADD-5`'s half: a node is
/// not clamped, and 15 is far outside the range of every parameter feeding it.
fn three_deform(doc: &mut Doc) {
    push_parameter(
        doc,
        json!({
            "axes": [{"polarity": "unipolar", "range": [0.0, 1.0]}],
            "id": P3D_BROW,
            "keypoints": [
                {"id": K3D_BROW_NEUTRAL, "neutral": true, "position": [0.0]},
                {"id": K3D_BROW_RAISED, "position": [1.0]},
            ],
            "name": "brow",
        }),
    );

    // The first of the three: `rigged`'s own deformation binding on the face,
    // repointed at the brow parameter so that its two keypoints match.
    let first = doc.binding(B_FACE_DEFORMATION);
    first.insert("parameter".into(), json!(P3D_BROW));
    first.insert(
        "values".into(),
        json!([zero_face_offsets(), face_offsets(LARGE, 3.0)]),
    );

    push_binding(
        doc,
        json!({
            "id": B3D_SECOND,
            "kind": "deformation",
            "parameter": P_MOUTH_OPEN,
            "target": N_FACE,
            "values": [zero_face_offsets(), face_offsets(-LARGE, 5.0)],
        }),
    );
    push_binding(
        doc,
        json!({
            "id": B3D_THIRD,
            "kind": "deformation",
            "parameter": P_HEAD_TURN,
            "target": N_FACE,
            "values": [zero_face_offsets(), zero_face_offsets(), face_offsets(SMALL, 7.0)],
        }),
    );

    expect_evaluation(
        doc,
        json!({
            "node": N_FACE,
            "drive": [
                {"parameter": P_HEAD_TURN, "value": [1.0]},
                {"parameter": P_MOUTH_OPEN, "value": [1.0]},
                {"parameter": P3D_BROW, "value": [1.0]},
            ],
            "deformation": [[1.0, 0.0], [15.0, 0.0], [0.0, 0.0], [0.0, 0.0]],
            "regrouped": [[0.0, 0.0], [15.0, 0.0], [0.0, 0.0], [0.0, 0.0]],
        }),
    );
}

/// A per-vertex offset list for the hair part's four-vertex quad, carrying one
/// offset on the first vertex and nothing on the rest.
fn hair_offsets(x: f64, y: f64) -> Value {
    json!([[x, y], [0.0, 0.0], [0.0, 0.0], [0.0, 0.0]])
}

/// `rigged:sparse-grid`: a two-dimensional parameter whose fourth corner
/// nobody authored, and the deformation binding that reads it.
///
/// **This is the fixture the corpus had no case for.** Every other
/// two-dimensional parameter in it is a complete grid — `rigged`'s `body_lean`
/// is a full 3×2 — so nothing in the corpus could tell *an unstored grid
/// position contributes the identity* from *an unstored grid position is the
/// separable extension of the stored ones*, and the first of those shipped.
///
/// The parameter is the case two-dimensional parameters exist for: a pupil,
/// across on one axis and up on the other, with the across corner and the up
/// corner authored and the diagonal one not. Under the identity rule the pupil
/// slid back to dead centre as the eye looked diagonally; under the extension
/// it goes to both at once.
///
/// | Grid position | Stored offset on vertex zero |
/// |---|---|
/// | `[0, 0]`, neutral | nothing |
/// | `[0, 1]`, fully up | `[0, 4]` |
/// | `[1, 0]`, fully across | `[8, 0]` |
/// | `[1, 1]` | **nothing is stored** |
///
/// Three answers are committed per case, and **no two of them agree
/// anywhere**: the separable extension, the identity rule this one replaced,
/// and dropping the unstored position and renormalising over the three that
/// are there — which is the more plausible wrong answer, because it agrees
/// with both of the others over every complete grid. The last is `null` at the
/// corner itself, where its weights sum to zero and it is singular rather than
/// merely different.
fn sparse_grid(doc: &mut Doc) {
    push_parameter(
        doc,
        json!({
            "axes": [
                {"polarity": "unipolar", "range": [0.0, 1.0]},
                {"polarity": "unipolar", "range": [0.0, 1.0]},
            ],
            "id": PS_PUPIL,
            "keypoints": [
                {"id": KS_CENTRE, "neutral": true, "position": [0.0, 0.0]},
                {"id": KS_UP, "position": [0.0, 1.0]},
                {"id": KS_ACROSS, "position": [1.0, 0.0]},
            ],
            "name": "pupil_position",
        }),
    );
    // On the hair part rather than the face, which already carries a
    // deformation binding: two of them on one node would sum, and the sum is
    // not what this fixture is about.
    push_binding(
        doc,
        json!({
            "id": BS_PUPIL,
            "kind": "deformation",
            "parameter": PS_PUPIL,
            "target": N_HAIR,
            "values": [
                hair_offsets(0.0, 0.0),
                hair_offsets(0.0, 4.0),
                hair_offsets(8.0, 0.0),
            ],
        }),
    );

    expect_evaluation(
        doc,
        json!({
            "node": N_HAIR,
            "parameter": PS_PUPIL,
            "cases": [
                {
                    "name": "at_the_corner_nobody_authored",
                    "at": [1.0, 1.0],
                    "expected": hair_offsets(8.0, 4.0),
                    "identity": hair_offsets(0.0, 0.0),
                    "renormalised": null,
                },
                {
                    "name": "at_the_centre_of_the_cell",
                    "at": [0.5, 0.5],
                    "expected": hair_offsets(4.0, 2.0),
                    "identity": hair_offsets(2.0, 1.0),
                    "renormalised": hair_offsets(8.0 / 3.0, 4.0 / 3.0),
                },
                {
                    "name": "halfway_up_the_far_edge",
                    "at": [1.0, 0.5],
                    "expected": hair_offsets(8.0, 2.0),
                    "identity": hair_offsets(4.0, 0.0),
                    "renormalised": hair_offsets(8.0, 0.0),
                },
            ],
        }),
    );
}

/// A per-vertex offset list for the hair part's quad carrying one value on the
/// first vertex, with the second component the **negation** of the first.
///
/// One number per grid position, read twice with opposite signs: a build that
/// evaluates one component and copies it to the other, or that loses a sign in
/// one and not the other, fails on every case below. The zero cases are
/// written as [`hair_offsets`] instead, so that no committed figure is `-0.0`.
fn opposed_hair_offsets(x: f64) -> Value {
    hair_offsets(x, -x)
}

/// `rigged:sparse-grid-nonseparable`: a 3×2 grid with its sixth position
/// unstored, stored data **no separable surface fits**, and a declared range
/// wider than its stored coordinates on both axes.
///
/// `rigged:sparse-grid` cannot reach any of what this fixture is for. Three
/// stored positions on a two-by-two grid are fitted *exactly*, so on it the
/// fit and the stored values agree everywhere and a build that evaluated the
/// fit at a stored position would pass; and its declared range is its stored
/// span, so nothing can be driven outside its stored coordinates.
///
/// The parameter is a mouth: how far the corners pull on one axis, how far it
/// opens on the other. The two interact — a wide-open mouth is not the sum of
/// a wide one and an open one — which is exactly the data a separable surface
/// cannot reproduce.
///
/// # The stored grid
///
/// Coordinates are `-1, 0, 1` on the pull axis and `0, 1` on the openness
/// axis, both declared over `[-2, 2]`. The grid is their cross product, six
/// positions, and `(1, 1)` carries no keypoint.
///
/// | | openness `0` | openness `1` |
/// |---|---|---|
/// | pull `-1` | 4 | 12 |
/// | pull `0` | 2 | 6 |
/// | pull `1` | 10 | **nothing is stored** |
///
/// # The fit, by hand
///
/// Minimising `Σ (y − a(u) − b(v))²` over the five stored positions, with the
/// gauge `b(0) = 0` — the gauge cancels out of every `a(u) + b(v)`, so fixing
/// one costs nothing:
///
/// ```text
/// b(1) = (y(-1,1) + y(0,1) − y(-1,0) − y(0,0)) / 2 = (12 + 6 − 4 − 2) / 2 = 6
/// a(-1) = (y(-1,0) + y(-1,1) − b(1)) / 2 = (4 + 12 − 6) / 2 = 5
/// a(0)  = (y(0,0)  + y(0,1)  − b(1)) / 2 = (2 +  6 − 6) / 2 = 1
/// a(1)  =  y(1,0)                        = 10
/// ```
///
/// The residuals `y − f`, in the order `(-1,0), (-1,1), (0,0), (0,1)`, are
/// `−1, +1, +1, −1` over the four positions of the left-hand block, and `0` at
/// `(1, 0)`. They sum to zero along every row and every column — the normal
/// equations, satisfied. Four of the five stored positions
/// therefore differ from the fit, which is what `GRID-3` needs and what
/// `rigged:sparse-grid` cannot offer.
///
/// **The unstored position** takes `a(1) + b(1) = 16`. Completing it from the
/// three corners of its own cell instead gives `y(1,0) + y(0,1) − y(0,0) = 14`
/// — the two differ by half the block's interaction, and that difference is
/// the whole of `GRID-4`.
///
/// # The evaluated grid
///
/// Stored values where a keypoint exists, the fit only where none does:
///
/// | | openness `0` | openness `1` |
/// |---|---|---|
/// | pull `-1` | 4 | 12 |
/// | pull `0` | 2 | 6 |
/// | pull `1` | 10 | **16**, filled |
///
/// Every figure committed below is a bilinear interpolation of four of those,
/// and every one of them is exactly representable in `f32`, so each criterion
/// is an equality rather than a tolerance.
///
/// # What the alternatives are
///
/// - `fit` — the separable surface evaluated at a **stored** position, which
///   is what a build that fits once and evaluates the fit everywhere gives.
/// - `local` — the unstored position completed from the three corners of its
///   own cell, which is right on every two-by-two grid and wrong here.
/// - `identity` — the unstored position contributing nothing.
/// - `renormalised` — the unstored position dropped and the remaining corners'
///   weights rescaled to sum to one. `null` at the position itself, where the
///   weights it would divide by are zero.
/// - `extrapolated` — the last cell's bilinear surface continued past its
///   edge, which is what a build that does not clamp the coordinate gives.
fn sparse_grid_nonseparable(doc: &mut Doc) {
    push_parameter(
        doc,
        json!({
            "axes": [
                {"polarity": "bilateral", "range": [-2.0, 2.0]},
                {"polarity": "unipolar", "range": [-2.0, 2.0]},
            ],
            "id": PN_MOUTH_SHAPE,
            "keypoints": [
                {"id": KN_IN_SHUT, "position": [-1.0, 0.0]},
                {"id": KN_IN_OPEN, "position": [-1.0, 1.0]},
                {"id": KN_NEUTRAL, "neutral": true, "position": [0.0, 0.0]},
                {"id": KN_OPEN, "position": [0.0, 1.0]},
                {"id": KN_OUT_SHUT, "position": [1.0, 0.0]},
            ],
            "name": "mouth_shape",
        }),
    );
    // On the hair part, which carries no other binding, so the deformation a
    // test reads there is this binding's contribution and nothing else.
    push_binding(
        doc,
        json!({
            "id": BN_MOUTH_SHAPE,
            "kind": "deformation",
            "parameter": PN_MOUTH_SHAPE,
            "target": N_HAIR,
            "values": [
                opposed_hair_offsets(4.0),
                opposed_hair_offsets(12.0),
                opposed_hair_offsets(2.0),
                opposed_hair_offsets(6.0),
                opposed_hair_offsets(10.0),
            ],
        }),
    );

    expect_evaluation(
        doc,
        json!({
            "node": N_HAIR,
            "parameter": PN_MOUTH_SHAPE,
            // GRID-3: each stored position evaluates to its own stored value,
            // beside what the fit would give there. Four of the five differ.
            "stored": [
                {
                    "at": [-1.0, 0.0],
                    "expected": opposed_hair_offsets(4.0),
                    "fit": opposed_hair_offsets(5.0),
                },
                {
                    "at": [-1.0, 1.0],
                    "expected": opposed_hair_offsets(12.0),
                    "fit": opposed_hair_offsets(11.0),
                },
                {
                    "at": [0.0, 0.0],
                    "expected": opposed_hair_offsets(2.0),
                    "fit": opposed_hair_offsets(1.0),
                },
                {
                    "at": [0.0, 1.0],
                    "expected": opposed_hair_offsets(6.0),
                    "fit": opposed_hair_offsets(7.0),
                },
                // The one position the fit reproduces: it is the only stored
                // position in its row, so nothing pulls it off its own value.
                {
                    "at": [1.0, 0.0],
                    "expected": opposed_hair_offsets(10.0),
                    "fit": opposed_hair_offsets(10.0),
                },
            ],
            // GRID-4: the unstored position and the inside of its cell.
            "cases": [
                {
                    "name": "at_the_position_nobody_authored",
                    "at": [1.0, 1.0],
                    "expected": opposed_hair_offsets(16.0),
                    "local": opposed_hair_offsets(14.0),
                    "identity": hair_offsets(0.0, 0.0),
                    "renormalised": null,
                },
                // (2 + 10 + 6 + 16) / 4 against (2 + 10 + 6 + 14) / 4, and
                // against 18 / 4 for the identity. Renormalised, the three
                // stored corners carry a quarter each out of three quarters,
                // which is their plain mean, 6.
                {
                    "name": "at_the_centre_of_its_cell",
                    "at": [0.5, 0.5],
                    "expected": opposed_hair_offsets(8.5),
                    "local": opposed_hair_offsets(8.0),
                    "identity": opposed_hair_offsets(4.5),
                    "renormalised": opposed_hair_offsets(6.0),
                },
                // Halfway along the edge the unstored position sits on, where
                // it carries half the weight rather than a quarter.
                {
                    "name": "halfway_along_its_cells_open_edge",
                    "at": [0.5, 1.0],
                    "expected": opposed_hair_offsets(11.0),
                    "local": opposed_hair_offsets(10.0),
                    "identity": opposed_hair_offsets(3.0),
                    "renormalised": opposed_hair_offsets(6.0),
                },
            ],
            // GRID-4's other half: the cell whose four corners are all stored
            // is plain bilinear interpolation, whatever rule a build uses for
            // what is unstored in the cell next door.
            "agrees": [
                {
                    "name": "the_centre_of_the_fully_stored_cell",
                    "at": [-0.5, 0.5],
                    "expected": opposed_hair_offsets(6.0),
                },
                {
                    "name": "a_quarter_of_the_way_up_the_fully_stored_cell",
                    "at": [-0.5, 0.25],
                    "expected": opposed_hair_offsets(4.5),
                },
            ],
            // GRID-5: outside the stored coordinates, per axis. `identity` is
            // what a build that holds *the last stored keypoint's value*
            // gives, and it is `null` wherever the held coordinate pair lands
            // on a position that is stored — there the two agree.
            "held": [
                {
                    "name": "below_the_first_pull",
                    "at": [-1.5, 0.5],
                    "expected": opposed_hair_offsets(8.0),
                    "extrapolated": opposed_hair_offsets(10.0),
                    "identity": null,
                },
                {
                    "name": "above_the_last_pull",
                    "at": [1.5, 0.5],
                    "expected": opposed_hair_offsets(13.0),
                    "extrapolated": opposed_hair_offsets(17.5),
                    "identity": null,
                },
                {
                    "name": "below_the_first_openness",
                    "at": [0.5, -0.5],
                    "expected": opposed_hair_offsets(6.0),
                    "extrapolated": opposed_hair_offsets(3.5),
                    "identity": null,
                },
                {
                    "name": "above_the_last_openness",
                    "at": [0.5, 1.5],
                    "expected": opposed_hair_offsets(11.0),
                    "extrapolated": opposed_hair_offsets(13.5),
                    "identity": null,
                },
                // The sparse half: both coordinates held, landing on the
                // position nobody authored. What is held there is that
                // position's separable extension, and a build that held the
                // last stored keypoint's value finds none and gives the
                // identity.
                {
                    "name": "above_the_last_on_both_onto_the_unstored_position",
                    "at": [1.5, 1.5],
                    "expected": opposed_hair_offsets(16.0),
                    "extrapolated": opposed_hair_offsets(24.5),
                    "identity": hair_offsets(0.0, 0.0),
                },
                {
                    "name": "below_the_first_on_both",
                    "at": [-1.5, -0.5],
                    "expected": opposed_hair_offsets(4.0),
                    "extrapolated": hair_offsets(0.0, 0.0),
                    "identity": null,
                },
            ],
        }),
    );
}

/// `rigged:sparse-grid-diagonal`: two stored positions on a diagonal, which
/// leaves the fit **underdetermined**.
///
/// The parameter is a brow, raised at the inner end on one axis and at the
/// outer end on the other, and the rigger authored two positions of the four:
/// the resting one and both ends raised together. That is the shape every
/// other fixture's grid cannot produce — the stored positions share neither a
/// row nor a column, so each unstored position has its row fitted from one of
/// them and its column from the other, and nothing in the data relates the two
/// halves.
///
/// | | outer `0` | outer `1` |
/// |---|---|---|
/// | inner `0` | `[6, −2]` | **nothing is stored** |
/// | inner `1` | **nothing is stored** | `[2, 6]` |
///
/// # Why the mean, by hand
///
/// Minimising `Σ (y − a(u) − b(v))²` over the two stored positions fits each
/// of them exactly and constrains nothing else: the one equation `a(0) + b(0)
/// = [6, −2]` and the one equation `a(1) + b(1) = [2, 6]`. The coordinates
/// split into two connected components, `{a(0), b(0)}` and `{a(1), b(1)}`,
/// and an unstored position straddles them — so what it evaluates to depends
/// entirely on how the free direction within each component is resolved.
///
/// [evaluation.md](../../../docs/evaluation.md) takes the **minimum norm of
/// the coefficient vector**, which within a component splits its value evenly:
///
/// ```text
/// a(0) = b(0) = [6, −2] / 2 = [3, −1]
/// a(1) = b(1) = [2,  6] / 2 = [1,  3]
/// ```
///
/// Both unstored positions then take `[3, −1] + [1, 3] = [4, 2]` — the plain
/// mean of what the two stored positions imply, and the one answer symmetric
/// between the two axes. Every figure is exactly representable in `f32`.
///
/// # What the alternatives are
///
/// - `identity` — the unstored positions contributing nothing.
/// - `nearest` — the free direction resolved by **its own row** rather than
///   split: `[6, −2]` at `(0, 1)`, whose row holds the resting position, and
///   `[2, 6]` at `(1, 0)`, whose row holds the raised one. Both stored
///   positions are one step from either unstored one, so there is no nearer;
///   a build that picks one is picking an axis, and the same rig then behaves
///   differently depending on which axis the rigger authored first. That is
///   the whole of why the minimum-norm fit is the rule.
///
/// **Deliberately not sampled: the centre of the cell.** There the mean, the
/// row-resolved answer and the column-resolved one all coincide, because the
/// two unstored corners carry equal weight and the two choices swap between
/// them. A case taken there would assert nothing.
fn sparse_grid_diagonal(doc: &mut Doc) {
    push_parameter(
        doc,
        json!({
            "axes": [
                {"polarity": "unipolar", "range": [0.0, 1.0]},
                {"polarity": "unipolar", "range": [0.0, 1.0]},
            ],
            "id": PD_BROW_SHAPE,
            "keypoints": [
                {"id": KD_NEUTRAL, "neutral": true, "position": [0.0, 0.0]},
                {"id": KD_BOTH_RAISED, "position": [1.0, 1.0]},
            ],
            "name": "brow_shape",
        }),
    );
    // On the hair part, which carries no other binding, and with a **non-zero**
    // value at the origin position: a zero there would make the mean half of
    // the other stored value, which several wrong rules also give.
    push_binding(
        doc,
        json!({
            "id": BD_BROW_SHAPE,
            "kind": "deformation",
            "parameter": PD_BROW_SHAPE,
            "target": N_HAIR,
            "values": [hair_offsets(6.0, -2.0), hair_offsets(2.0, 6.0)],
        }),
    );

    expect_evaluation(
        doc,
        json!({
            "node": N_HAIR,
            "parameter": PD_BROW_SHAPE,
            "cases": [
                {
                    "name": "the_outer_end_raised_alone",
                    "at": [0.0, 1.0],
                    "expected": hair_offsets(4.0, 2.0),
                    "identity": hair_offsets(0.0, 0.0),
                    "nearest": hair_offsets(6.0, -2.0),
                },
                {
                    "name": "the_inner_end_raised_alone",
                    "at": [1.0, 0.0],
                    "expected": hair_offsets(4.0, 2.0),
                    "identity": hair_offsets(0.0, 0.0),
                    "nearest": hair_offsets(2.0, 6.0),
                },
            ],
        }),
    );
}

/// One entry of a transform binding's `values`: a delta on each component.
///
/// A delta rather than an absolute transform, which is what lets the bindings
/// on one node be summed — `docs/format.md`, *Those values are contributions,
/// not absolutes*. The contribution that changes nothing is `0` for
/// translation and rotation and `1` for scale, because scale multiplies where
/// the others sum.
fn transform_delta(tx: f64, ty: f64, rotation: f64, sx: f64, sy: f64) -> Value {
    json!({"rotation": rotation, "scale": [sx, sy], "translation": [tx, ty]})
}

/// `rigged:sparse-grid-transform`: a sparse grid read by a **transform**
/// binding, which is the only place a literal zero in the scale slot can
/// happen.
///
/// Every other sparse grid in the corpus is read by a deformation binding,
/// whose identity is zero in every component. A transform's is not: scale
/// multiplies where translation and rotation sum, so its identity is `1`, and
/// a build that implements *contributes nothing* as a zeroed value entry
/// multiplies the node's scale by `1 − w` and **collapses it** the first time
/// the parameter reaches the unstored corner.
///
/// The parameter is a hair flick: how far the hair lifts on one axis and how
/// far it sweeps on the other. The rigger authored three positions of four.
///
/// | | sweep `0` | sweep `1` |
/// |---|---|---|
/// | lift `0` | `[2, −4]`, `0.25`, `[1, 1]` | `[6, 8]`, `0.75`, `[1, 1]` |
/// | lift `1` | `[−10, 12]`, `0.5`, `[2, 4]` | **nothing is stored** |
///
/// # The separable value, by hand
///
/// Three stored positions on a two-by-two grid are fitted exactly, so the
/// least-squares separable surface reproduces each of them and the unstored
/// corner takes `f(1, 0) + f(0, 1) − f(0, 0)`, per component:
///
/// ```text
/// translation = [−10 + 6 − 2, 12 + 8 + 4] = [−6, 24]
/// rotation    =  0.5 + 0.75 − 0.25        =  1.0
/// scale       = [2 + 1 − 1, 4 + 1 − 1]    = [2, 4]
/// ```
///
/// Every figure is exactly representable in `f32`. `…-authored` is this
/// puppet with that value stored at a fourth keypoint and nothing else
/// changed, which is what `GRID-6` compares the two against — so the
/// criterion carries no transform algebra of its own.
///
/// # Why the scale here settles nothing about scale
///
/// [evaluation.md](../../../docs/evaluation.md) section 3 extends scale
/// **additively**, like every other component, and records a multiplicative
/// reading as arguable rather than settling it. This fixture must not decide
/// that question by accident, so its scales are chosen to make the two
/// readings agree at the unstored corner.
///
/// They agree exactly when `(s(1,0) − s(0,0)) (s(0,1) − s(0,0))` is zero —
/// `s(1,0) + s(0,1) − s(0,0)` equals `s(1,0) s(0,1) / s(0,0)` precisely then.
/// So the scale is `1` at the origin position **and constant along the sweep
/// edge leaving it**, which leaves the lift edge free: `[2, 4]` there is a
/// real scale delta, and both readings give `[2, 4]` at the corner.
///
/// **A scale of `1` everywhere would have been the easier way to the same
/// safety, and it is not enough.** With every stored scale `1`, **the scale
/// slot alone** cannot tell a build that fills the corner correctly from one
/// that ignores the fill and returns the identity, because both read `1`.
/// Scoped to the scale deliberately: such a build would still differ in
/// translation and rotation, so `GRID-6`'s bit-identity half would catch it.
/// What the delta buys is a scale that is observably wrong when the fill is.
fn sparse_grid_transform(doc: &mut Doc) {
    push_parameter(
        doc,
        json!({
            "axes": [
                {"polarity": "unipolar", "range": [0.0, 1.0]},
                {"polarity": "bilateral", "range": [-1.0, 1.0]},
            ],
            "id": PT_HAIR_FLICK,
            "keypoints": [
                {"id": KT_REST, "neutral": true, "position": [0.0, 0.0]},
                {"id": KT_SWEPT, "position": [0.0, 1.0]},
                {"id": KT_LIFTED, "position": [1.0, 0.0]},
            ],
            "name": "hair_flick",
        }),
    );
    // On the hair part, which carries no other binding of either kind, so the
    // accumulated transform a test reads there is the hair's authored
    // transform with this binding's contribution composed onto it and nothing
    // else. Its ancestors' transforms are the same in both of the pair and
    // cancel out of the comparison.
    push_binding(
        doc,
        json!({
            "id": BT_HAIR_FLICK,
            "kind": "transform",
            "parameter": PT_HAIR_FLICK,
            "target": N_HAIR,
            "values": [
                transform_delta(2.0, -4.0, 0.25, 1.0, 1.0),
                transform_delta(6.0, 8.0, 0.75, 1.0, 1.0),
                transform_delta(-10.0, 12.0, 0.5, 2.0, 4.0),
            ],
        }),
    );

    expect_evaluation(
        doc,
        json!({
            "node": N_HAIR,
            "parameter": PT_HAIR_FLICK,
            "at": [1.0, 1.0],
            // What `…-authored` stores at its fourth keypoint, so that the
            // pair's one difference is readable without diffing two archives.
            "separable": transform_delta(-6.0, 24.0, 1.0, 2.0, 4.0),
        }),
    );
}

/// `rigged:sparse-grid-transform-authored`: the same puppet, with the fourth
/// grid position **authored** at the separable value.
///
/// The one difference between the pair, and the whole of `GRID-6`: what the
/// first fixture's build has to derive, this one stores. The keypoint goes
/// last in `keypoints`, which is where `[1, 1]` belongs under the canonical
/// order — by position, first axis major — and the value goes last in
/// `values`, because a binding's n-th value belongs to its parameter's n-th
/// stored keypoint.
fn sparse_grid_transform_authored(doc: &mut Doc) {
    sparse_grid_transform(doc);
    doc.parameter(PT_HAIR_FLICK)
        .get_mut("keypoints")
        .and_then(Value::as_array_mut)
        .expect("the flick parameter has keypoints")
        .push(json!({"id": KT_BOTH, "position": [1.0, 1.0]}));
    doc.binding(BT_HAIR_FLICK)
        .get_mut("values")
        .and_then(Value::as_array_mut)
        .expect("the flick binding has values")
        .push(transform_delta(-6.0, 24.0, 1.0, 2.0, 4.0));
}

// --------------------------------------- opacity composition (OPA-6 … OPA-8)

// Identifiers for the opacity-composition fixtures, in a block of their own as
// every fixture added after `rigged` takes. Keypoint identifiers run from a
// base rather than being named one by one: no criterion names a keypoint of
// these grids, and twenty-four constants nothing reads is twenty-four things
// to keep in step.
const PO_FADE_A: u64 = 1500;
const PO_FADE_B: u64 = 1501;
const BO_FADE_A: u64 = 1502;
const BO_FADE_B: u64 = 1503;
const KO_FADE_A_NONE: u64 = 1504;
const KO_FADE_A_HALF: u64 = 1505;
const KO_FADE_B_NONE: u64 = 1506;
const KO_FADE_B_HALF: u64 = 1507;

const PO_OVER: u64 = 1510;
const BO_OVER: u64 = 1511;
const KO_OVER_BASE: u64 = 1520;

const PO_UNDER_A: u64 = 1560;
const BO_UNDER_A: u64 = 1561;
const KO_UNDER_A_BASE: u64 = 1570;
const PO_UNDER_B: u64 = 1600;
const BO_UNDER_B: u64 = 1601;
const KO_UNDER_B_BASE: u64 = 1610;

/// The stored opacity the opacity-composition fixtures give the hair part.
///
/// **Below one on purpose.** A build that ignores a node's own stored opacity
/// and multiplies the bindings alone agrees with the rule wherever that value
/// is `1` — which is every other node in this corpus — so the factor that
/// catches it has to be one this fixture states.
const HAIR_OPACITY: f64 = 0.5;

/// `rigged:opacity-multi`: one part, a stored opacity below one, and two
/// `opacity` bindings on two different parameters.
///
/// `rigged`'s own opacity binding cannot fail `OPA-6`: it is a single binding
/// on a node whose stored opacity is absent and therefore `1`, so the product,
/// the product over the bindings alone, and a build that keeps only the last
/// contribution all agree there.
///
/// The part is the **hair**, which carries no other binding, so what a test
/// reads on it is these two bindings and the stored value and nothing else.
///
/// # The numbers, and why these
///
/// Stored opacity `0.5`; each binding stores `1` at its neutral keypoint and
/// `0.5` at its other one. At the far keypoints the three readings are:
///
/// ```text
/// the product        0.5 × 0.5 × 0.5 = 0.125   ← the rule
/// the bindings alone       0.5 × 0.5 = 0.25    ← the stored value ignored
/// a sum              0.5 + 0.5 + 0.5 = 1.5     ← opacity read as additive
/// ```
///
/// Three different numbers, so each wrong build lands where the others do not,
/// and every one is exactly representable in `f32` — so the criteria are
/// equalities rather than tolerances.
///
/// At the neutral keypoints both contributions are `1` and the result is the
/// stored `0.5` exactly, which is `OPA-7`. Under the additive reading it would
/// be `2.5` there, and the part a rigger left alone would be the brightest
/// thing on screen.
fn opacity_multi(doc: &mut Doc) {
    doc.node(N_HAIR)
        .insert("opacity".into(), json!(HAIR_OPACITY));

    for (parameter, name, neutral, far) in [
        (PO_FADE_A, "fade_a", KO_FADE_A_NONE, KO_FADE_A_HALF),
        (PO_FADE_B, "fade_b", KO_FADE_B_NONE, KO_FADE_B_HALF),
    ] {
        push_parameter(
            doc,
            json!({
                "axes": [{"polarity": "unipolar", "range": [0.0, 1.0]}],
                "id": parameter,
                "keypoints": [
                    {"id": neutral, "neutral": true, "position": [0.0]},
                    {"id": far, "position": [1.0]},
                ],
                "name": name,
            }),
        );
    }

    for (binding, parameter) in [(BO_FADE_A, PO_FADE_A), (BO_FADE_B, PO_FADE_B)] {
        push_binding(
            doc,
            json!({
                "id": binding,
                "kind": "opacity",
                "parameter": parameter,
                "target": N_HAIR,
                "values": [1.0, 0.5],
            }),
        );
    }

    expect_evaluation(
        doc,
        json!({
            "node": N_HAIR,
            "parameters": [PO_FADE_A, PO_FADE_B],
            "stored_opacity": HAIR_OPACITY,
            "cases": [
                {
                    "name": "both_contributions_change_nothing",
                    "at": [0.0, 0.0],
                    "expected": HAIR_OPACITY,
                    "summed": 2.5,
                },
                {
                    "name": "both_contributions_halve",
                    "at": [1.0, 1.0],
                    "expected": 0.125,
                    "bindings_alone": 0.25,
                    "summed": 1.5,
                },
                {
                    "name": "one_contribution_halves",
                    "at": [1.0, 0.0],
                    "expected": 0.25,
                    "bindings_alone": 0.5,
                    "summed": 2.0,
                },
            ],
        }),
    );
}

/// The eight stored factors of `rigged:opacity-sparse-overshoot`, by `[u][v]`,
/// with `(2, 2)` unstored and carrying no entry.
///
/// Every one is within `[0, 1]`, so the file is lawful and `VAL-39` has
/// nothing to refuse: **the out-of-range factor this fixture is for is one
/// nothing stores.**
const OVERSHOOT_STORED: [[f64; 3]; 3] = [
    [0.0, 0.0, 1.0],
    [0.0, 1.0, 1.0],
    [1.0, 0.75, f64::NAN], // the unstored position; never written
];

/// What the separable extension completes `(2, 2)` to. Derived by hand on
/// [`opacity_sparse_overshoot`].
const OVERSHOOT_FIT: f64 = 1.625;

/// What completing `(2, 2)` from the three corners of its own cell gives
/// instead — `GRID-4`'s wrong build, which this fixture separates too.
const OVERSHOOT_LOCAL: f64 = 0.75;

/// Appends a 3×3 grid with its far corner unstored, and an `opacity` binding
/// on the hair part reading it.
///
/// **Three coordinates on each axis, so the grid is two cells wide and two
/// cells tall.** `OPA-8`'s fixture row insists on it: the whole-parameter fit
/// and the holding cell's shortcut agree on any grid small enough to hold one
/// cell, so a one-cell fixture would exhibit the overshoot and fail to tell a
/// per-cell build from a correct one.
fn push_overshoot_grid(
    doc: &mut Doc,
    parameter: u64,
    binding: u64,
    keypoint_base: u64,
    name: &str,
    stored: &[[f64; 3]; 3],
) {
    let mut keypoints = Vec::new();
    let mut values = Vec::new();
    let mut next = keypoint_base;
    for (u, row) in stored.iter().enumerate() {
        for (v, value) in row.iter().enumerate() {
            if u == 2 && v == 2 {
                continue; // the position nobody authored
            }
            let mut keypoint = json!({"id": next, "position": [u as f64, v as f64]});
            if u == 0 && v == 0 {
                keypoint
                    .as_object_mut()
                    .expect("a keypoint is an object")
                    .insert("neutral".into(), json!(true));
            }
            keypoints.push(keypoint);
            values.push(json!(value));
            next += 1;
        }
    }

    push_parameter(
        doc,
        json!({
            "axes": [
                {"polarity": "unipolar", "range": [0.0, 2.0]},
                {"polarity": "unipolar", "range": [0.0, 2.0]},
            ],
            "id": parameter,
            "keypoints": keypoints,
            "name": name,
        }),
    );
    push_binding(
        doc,
        json!({
            "id": binding,
            "kind": "opacity",
            "parameter": parameter,
            "target": N_HAIR,
            "values": values,
        }),
    );
}

/// `rigged:opacity-sparse-overshoot`: a lawful file whose **completed**
/// opacity factor leaves `[0, 1]`.
///
/// The fixture `OPA-8` turns on, and the reason the clamp in
/// `docs/evaluation.md` stage 4 sits on each factor **as it enters the
/// product** rather than on the product afterwards.
///
/// # The grid
///
/// A 3×3 parameter with `(2, 2)` unstored, read by an `opacity` binding on the
/// hair part, whose own stored opacity is [`HAIR_OPACITY`].
///
/// | | `v = 0` | `v = 1` | `v = 2` |
/// |---|---|---|---|
/// | `u = 0` | 0 | 0 | 1 |
/// | `u = 1` | 0 | 1 | 1 |
/// | `u = 2` | 1 | 0.75 | **nothing is stored** |
///
/// # The fit, by hand
///
/// Minimising `Σ (y − a(u) − b(v))²` over the eight stored positions under the
/// gauge `b(0) = 0`. Writing `S(u)` for a row's stored sum and `T(v)` for a
/// column's, `S = (1, 2, 1.75)` and `T = (1, 1.75, 2)`:
///
/// ```text
/// b(1) = (T(1) − T(0)) / 3                  = 0.75 / 3 = 0.25
/// a(2) = (S(2) − b(1)) / 2                  = 1.5 / 2  = 0.75
/// a(0) = (S(0) − b(1) − b(2)) / 3
/// a(1) = (S(1) − b(1) − b(2)) / 3
/// a(0) + a(1) + a(2) = T(0) = 1
///   ⇒ (2.5 − 2·b(2)) / 3 = 0.25             ⇒ b(2)     = 0.875
/// a(0) = −1/24      a(1) = 7/24      a(2) = 18/24
/// ```
///
/// All six normal equations check — every row's and every column's residuals
/// sum to zero. **The unstored position takes `a(2) + b(2) = 1.625`**, above
/// one, out of a file in which every stored number is inside `[0, 1]`. The
/// fitted `a(0)` is itself negative, which costs nothing: a stored position
/// evaluates to its stored value and never to the fit (`GRID-1`).
///
/// Completing the corner from its own cell gives
/// `y(2,1) + y(1,2) − y(1,1) = 0.75 + 1 − 1 = 0.75` instead — in range, so it
/// clamps to nothing and the per-cell build lands on a third number.
///
/// # The three readings, at `(2, 2)`
///
/// ```text
/// each factor clamped   clamp(1.625) × 0.5 = 1 × 0.5 = 0.5      ← the rule
/// the product clamped         1.625 × 0.5            = 0.8125   ← in range already
/// completed per cell           0.75 × 0.5            = 0.375    ← GRID-4's build
/// ```
///
/// **The result-clamping build is not caught by its own clamp**, which is the
/// point: its product is inside `[0, 1]`, so nothing it does looks wrong from
/// the inside. The part the rigger faded to half comes back at four fifths.
fn opacity_sparse_overshoot(doc: &mut Doc) {
    doc.node(N_HAIR)
        .insert("opacity".into(), json!(HAIR_OPACITY));
    push_overshoot_grid(
        doc,
        PO_OVER,
        BO_OVER,
        KO_OVER_BASE,
        "fade_over",
        &OVERSHOOT_STORED,
    );

    expect_evaluation(
        doc,
        json!({
            "node": N_HAIR,
            "parameters": [PO_OVER],
            "stored_opacity": HAIR_OPACITY,
            "at": [2.0, 2.0],
            "completed_factor": OVERSHOOT_FIT,
            "local_factor": OVERSHOOT_LOCAL,
            "expected": 0.5,
            "result_clamped": 0.8125,
            "completed_per_cell": 0.375,
        }),
    );
}

/// `rigged:opacity-sparse-undershoot`: **two** completed factors, each below
/// zero.
///
/// The sign case, and the reason it needs two bindings rather than one. With a
/// single negative factor the two clamping points agree — clamping it gives
/// `0 × 0.5 = 0` and clamping the product gives `−0.3125`, which clamps to `0`
/// as well, so nothing separates them. **Two negatives multiply to a
/// positive**, and the result-clamping build then brings back a part the
/// rigger hid rather than merely brightening a faded one.
///
/// Each grid is [`opacity_sparse_overshoot`]'s with every stored value
/// replaced by `1 − y`. A least-squares fit is affine-equivariant, so the
/// fitted surface is `1 − f` and the completed corner is
/// `1 − 1.625 = −0.625` — no second derivation, and the first one is checked
/// by the symmetry. The per-cell completion is `1 − 0.75 = 0.25`.
///
/// # The three readings, at `(2, 2)` on both parameters
///
/// ```text
/// each factor clamped   clamp(−0.625)² × 0.5 = 0 × 0 × 0.5 = 0           ← the rule
/// the product clamped        (−0.625)² × 0.5 = 0.390625 × 0.5 = 0.1953125
/// completed per cell            0.25² × 0.5                  = 0.03125
/// ```
fn opacity_sparse_undershoot(doc: &mut Doc) {
    doc.node(N_HAIR)
        .insert("opacity".into(), json!(HAIR_OPACITY));
    let mirrored = {
        let mut out = OVERSHOOT_STORED;
        for (u, row) in out.iter_mut().enumerate() {
            for (v, value) in row.iter_mut().enumerate() {
                if !(u == 2 && v == 2) {
                    *value = 1.0 - *value;
                }
            }
        }
        out
    };
    push_overshoot_grid(
        doc,
        PO_UNDER_A,
        BO_UNDER_A,
        KO_UNDER_A_BASE,
        "fade_under_a",
        &mirrored,
    );
    push_overshoot_grid(
        doc,
        PO_UNDER_B,
        BO_UNDER_B,
        KO_UNDER_B_BASE,
        "fade_under_b",
        &mirrored,
    );

    expect_evaluation(
        doc,
        json!({
            "node": N_HAIR,
            "parameters": [PO_UNDER_A, PO_UNDER_B],
            "stored_opacity": HAIR_OPACITY,
            "at": [2.0, 2.0],
            "completed_factor": -0.625,
            "local_factor": 0.25,
            "expected": 0.0,
            "result_clamped": 0.1953125,
            "completed_per_cell": 0.03125,
        }),
    );
}

/// `rigged:off-centre-curve`: a response curve that maps a channel value of
/// zero to something other than the parameter's neutral keypoint.
///
/// The parameter's neutral keypoint is at `0.0` and the curve takes a channel
/// at zero to `0.4`. So *all zeros* and *no data* are different poses, which
/// is the distinction `LOST-1` exists for and the one a build feeding zeros
/// through the curve cannot make.
fn off_centre_curve(doc: &mut Doc) {
    doc.entity("channel_mappings", CM_MOUTH).insert(
        "response_curve".into(),
        json!([{"points": [[0.0, 0.4], [0.5, 0.7], [1.0, 1.0]]}]),
    );
    expect_evaluation(
        doc,
        json!({
            "channel": "mouth_open",
            "channel_value": 0.0,
            "parameter": P_MOUTH_OPEN,
            "when_present": 0.4,
            "when_lost": 0.0,
        }),
    );
}

/// `rigged:layered`: one parameter whose neutral keypoint is not zero, driven
/// by a channel mapping at a known value and carrying a track in each of
/// several animations playing together.
///
/// The mouth-open parameter's keypoints become `0.0`, `0.25` (neutral) and
/// `1.0`, and its response curve becomes the identity, so a channel value is a
/// base value and the arithmetic is all in eighths. Each layer animation holds
/// one flat track, so a contribution is `value - 0.25` and does not move while
/// a test reads it:
///
/// | Animation | Track value | Contribution |
/// |---|---|---|
/// | `layer_up`, 1311 | 0.5 | `+0.25` |
/// | `layer_down`, 1313 | 0.0 | `-0.25` |
/// | `layer_small`, 1315 | 0.375 | `+0.125` |
/// | `layer_neutral`, 1317 | 0.25 | **exactly zero** |
///
/// `lone`, 1319, is on a different parameter — one with no base driver and a
/// neutral keypoint at `0.3` — because `ADD-2`'s second half is about a track
/// with nothing underneath it.
fn layered(doc: &mut Doc) {
    doc.parameter(P_MOUTH_OPEN).insert(
        "keypoints".into(),
        json!([
            {"id": K_MOUTH_SHUT, "position": [0.0]},
            {"id": KL_MOUTH_NEUTRAL, "neutral": true, "position": [0.25]},
            {"id": K_MOUTH_OPEN, "position": [1.0]},
        ]),
    );
    // A third keypoint on `mouth_open` is a third value for everything bound
    // to it, the opacity binding `rigged` carries included — a count that no
    // longer matches its parameter is a stale binding, and this fixture is
    // accepted.
    doc.binding(B_HIGHLIGHT_OPACITY)
        .insert("values".into(), json!([1.0, 0.7, 0.4]));
    // Every channel value a committed case feeds is a **point of the curve**,
    // deliberately: nothing in the documents states how a response curve
    // behaves between its stored points, so a case landing between two of
    // them would be asserting an answer to a question nobody has settled.
    doc.entity("channel_mappings", CM_MOUTH).insert(
        "response_curve".into(),
        json!([{"points": [[0.0, 0.0], [0.5, 0.5], [0.75, 0.75], [1.0, 1.0]]}]),
    );

    push_parameter(
        doc,
        json!({
            "axes": [{"polarity": "unipolar", "range": [0.0, 1.0]}],
            "id": PL_BROW_RAISE,
            "keypoints": [
                {"id": KL_BROW_LOW, "position": [0.0]},
                {"id": KL_BROW_NEUTRAL, "neutral": true, "position": [0.3]},
                {"id": KL_BROW_HIGH, "position": [1.0]},
            ],
            "name": "brow_raise",
        }),
    );

    flat_animation(doc, AL_UP, "layer_up", TL_UP, P_MOUTH_OPEN, 0.5);
    flat_animation(doc, AL_DOWN, "layer_down", TL_DOWN, P_MOUTH_OPEN, 0.0);
    flat_animation(doc, AL_SMALL, "layer_small", TL_SMALL, P_MOUTH_OPEN, 0.375);
    flat_animation(
        doc,
        AL_NEUTRAL,
        "layer_neutral",
        TL_NEUTRAL,
        P_MOUTH_OPEN,
        0.25,
    );
    flat_animation(doc, AL_LONE, "lone", TL_LONE, PL_BROW_RAISE, 0.7);

    expect_evaluation(
        doc,
        json!({
            "channel": "mouth_open",
            "neutral": 0.25,
            "cases": [
                {
                    "name": "add_1",
                    "channel_value": 0.5,
                    "play": [AL_UP, AL_DOWN, AL_SMALL],
                    "parameter": P_MOUTH_OPEN,
                    "expected": 0.625,
                    "exact": true,
                },
                {
                    "name": "add_2_a_track_at_neutral_contributes_nothing",
                    "channel_value": 0.5,
                    "play": [AL_NEUTRAL],
                    "parameter": P_MOUTH_OPEN,
                    "expected": 0.5,
                    "exact": true,
                },
                {
                    "name": "add_3_base_low",
                    "channel_value": 0.5,
                    "play": [AL_SMALL],
                    "parameter": P_MOUTH_OPEN,
                    "expected": 0.625,
                    "exact": true,
                },
                {
                    "name": "add_3_base_high",
                    "channel_value": 0.75,
                    "play": [AL_SMALL],
                    "parameter": P_MOUTH_OPEN,
                    "expected": 0.875,
                    "exact": true,
                },
                {
                    "name": "clamp_2_the_clamp_is_the_last_step",
                    "channel_value": 1.0,
                    "play": [AL_UP, AL_DOWN],
                    "parameter": P_MOUTH_OPEN,
                    "expected": 1.0,
                    "exact": true,
                },
                {
                    "name": "add_2_a_lone_track_on_an_undriven_parameter",
                    "play": [AL_LONE],
                    "parameter": PL_BROW_RAISE,
                    "expected": 0.7,
                    "exact": false,
                },
            ],
        }),
    );
}

/// `rigged:order-sensitive`: `rigged:layered` with a base value, a small
/// contribution and that base's negation on one parameter.
///
/// The specified order is the base driver, then tracks by animation identifier
/// and then by track identifier — so `1e8`, then `+1.0`, then `-1e8`, which is
/// `0.0`. Starting the two animations in the other order, or summing the
/// collection in any order that pairs the two large values first, gives `1.0`.
/// Both are finite, both are inside the parameter's range, and nothing but the
/// order decides which one comes out.
fn order_sensitive(doc: &mut Doc) {
    layered(doc);
    push_parameter(
        doc,
        json!({
            "axes": [{"polarity": "bilateral", "range": [-1.0e9, 1.0e9]}],
            "id": PO_ORDER,
            "keypoints": [
                {"id": KO_LOW, "position": [-1.0e9]},
                {"id": KO_NEUTRAL, "neutral": true, "position": [0.0]},
                {"id": KO_HIGH, "position": [1.0e9]},
            ],
            "name": "order_test",
        }),
    );
    push_channel_mapping(
        doc,
        json!({
            "channel": ["order_in"],
            "id": CMO_ORDER,
            "parameter": PO_ORDER,
            "response_curve": [{"points": [[0.0, 0.0], [1.0, LARGE]]}],
            "source": "",
        }),
    );
    flat_animation(doc, AO_SMALL, "order_small", TO_SMALL, PO_ORDER, SMALL);
    flat_animation(doc, AO_NEGATE, "order_negate", TO_NEGATE, PO_ORDER, -LARGE);

    expect_evaluation(
        doc,
        json!({
            "channel": "order_in",
            "channel_value": 1.0,
            "parameter": PO_ORDER,
            "play": [AO_SMALL, AO_NEGATE],
            "expected": 0.0,
            "regrouped": 1.0,
        }),
    );
}

/// `rigged:saturating`: `rigged:layered` with contributions that together
/// exceed the parameter's declared range, and a binding that has to evaluate
/// at the edge the clamp produced.
///
/// The binding is on the hair part, which carries no other binding, so the
/// transform a test reads there is the hair's **authored** transform plus this
/// binding's contribution, and nothing else. `Pose::composed_transform` is a
/// node's own composed transform rather than a delta: the frame's reset puts
/// the authored transform there and stage 4 composes onto it.
fn saturating(doc: &mut Doc) {
    layered(doc);
    flat_animation(doc, AS_OVER, "over", TS_OVER, P_MOUTH_OPEN, 1.0);
    push_binding(
        doc,
        json!({
            "id": BS_AT_EDGE,
            "kind": "transform",
            "parameter": P_MOUTH_OPEN,
            "target": N_HAIR,
            "values": [
                {"rotation": 0.0, "scale": [1.0, 1.0], "translation": [0.0, 0.0]},
                {"rotation": 0.0, "scale": [1.0, 1.0], "translation": [0.0, 0.0]},
                {"rotation": 0.0, "scale": [1.0, 1.0], "translation": [0.0, -10.0]},
            ],
        }),
    );

    expect_evaluation(
        doc,
        json!({
            "channel": "mouth_open",
            "parameter": P_MOUTH_OPEN,
            "binding": BS_AT_EDGE,
            // 0.5 from the channel, +0.25 from `layer_up` and +0.75 from
            // `over` is 1.5, against a range ending at 1.0.
            "clamping": {"channel_value": 0.5, "play": [AL_UP, AS_OVER], "expected": 1.0},
            // The hair part's authored translation, `[0.0, -40.0]`, plus the
            // binding's value at the keypoint the clamp lands on, `-10.0`.
            "translation_at_edge": [0.0, -50.0],
            // Nothing playing and the channel low: the same parameter, not
            // clamping, for the other edge of `CLAMP-5`'s pair.
            "free": {"channel_value": 0.0, "play": [], "expected": 0.0},
        }),
    );
}

/// `rigged:float-range`: a parameter whose declared range reaches the float
/// limit, with contributions that overflow to infinity in one animation pair
/// and that a build regrouping the sum turns into `inf - inf` in another.
///
/// Both cases must rest the parameter at its **neutral keypoint**, exactly,
/// and not at a range edge: an edge is a value somebody might have meant.
///
/// # The second case says something about the specified order
///
/// Summed strictly in the specified order — base, then tracks by animation
/// identifier — four finite contributions can reach `+inf` and never `NaN`,
/// because `NaN` needs an infinity of each sign and no single contribution is
/// infinite. The quartet here is `+3e38, +3e38, -3e38, -3e38`, which is `+inf`
/// left to right and `inf - inf` to a build that sums the positives and the
/// negatives separately or pairwise. So the fixture catches the regrouping
/// build, and the criterion's `inf - inf` case is reachable only by one. This
/// is reported as a finding against `docs/evaluation.md`, which reads as
/// though the conforming path produces it.
fn float_range(doc: &mut Doc) {
    push_parameter(
        doc,
        json!({
            "axes": [{"polarity": "bilateral", "range": [-NEAR_FLOAT_LIMIT, NEAR_FLOAT_LIMIT]}],
            "id": PF_WIDE,
            "keypoints": [
                {"id": KF_LOW, "position": [-NEAR_FLOAT_LIMIT]},
                {"id": KF_NEUTRAL, "neutral": true, "position": [0.0]},
                {"id": KF_HIGH, "position": [NEAR_FLOAT_LIMIT]},
            ],
            "name": "wide",
        }),
    );
    // A deformation on the back-hair part, so that a non-finite parameter that
    // escaped the rule would have a route into geometry to be caught on.
    push_binding(
        doc,
        json!({
            "id": BF_WIDE,
            "kind": "deformation",
            "parameter": PF_WIDE,
            "target": N_HAIR_BACK,
            "values": [
                [[-5.0, 0.0], [-5.0, 0.0], [-5.0, 0.0], [-5.0, 0.0]],
                [[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [0.0, 0.0]],
                [[5.0, 0.0], [5.0, 0.0], [5.0, 0.0], [5.0, 0.0]],
            ],
        }),
    );

    for (animation, track, name, value) in [
        (AF_OVERFLOW_A, TF_OVERFLOW_A, "overflow_a", NEAR_FLOAT_LIMIT),
        (AF_OVERFLOW_B, TF_OVERFLOW_B, "overflow_b", NEAR_FLOAT_LIMIT),
        (AF_CANCEL_A, TF_CANCEL_A, "cancel_a", NEAR_FLOAT_LIMIT),
        (AF_CANCEL_B, TF_CANCEL_B, "cancel_b", NEAR_FLOAT_LIMIT),
        (AF_CANCEL_C, TF_CANCEL_C, "cancel_c", -NEAR_FLOAT_LIMIT),
        (AF_CANCEL_D, TF_CANCEL_D, "cancel_d", -NEAR_FLOAT_LIMIT),
    ] {
        flat_animation(doc, animation, name, track, PF_WIDE, value);
    }

    expect_evaluation(
        doc,
        json!({
            "parameter": PF_WIDE,
            "binding": BF_WIDE,
            "neutral": 0.0,
            "overflow": [AF_OVERFLOW_A, AF_OVERFLOW_B],
            "cancelling": [AF_CANCEL_A, AF_CANCEL_B, AF_CANCEL_C, AF_CANCEL_D],
        }),
    );
}

/// One `rigged:blending` parameter: a unipolar axis over `[0, 1]` with a
/// neutral keypoint off zero and no driver of its own.
///
/// No base driver and no binding, deliberately. The parameter's evaluated
/// value is then its one track's contribution added to the neutral keypoint
/// and nothing else, so the samples `BLEND-2` … `BLEND-6` compare are about
/// the blend factor rather than about what else the puppet was doing.
fn blend_parameter(doc: &mut Doc, id: u64, name: &str, keypoints: [u64; 3]) {
    push_parameter(
        doc,
        json!({
            "axes": [{"polarity": "unipolar", "range": [0.0, 1.0]}],
            "id": id,
            "keypoints": [
                {"id": keypoints[0], "position": [0.0]},
                {"id": keypoints[1], "neutral": true, "position": [BLEND_NEUTRAL]},
                {"id": keypoints[2], "position": [1.0]},
            ],
            "name": name,
        }),
    );
}

/// One track of `rigged:blending`, with its two durations stated separately.
fn blend_track(id: u64, parameter: u64, durations: (f64, f64), keyframes: Value) -> Value {
    json!({
        "blend_in_duration": durations.0,
        "blend_out_duration": durations.1,
        "id": id,
        "keyframes": keyframes,
        "parameter": parameter,
    })
}

/// `rigged:blending`: two animations whose five tracks each own a parameter,
/// and whose ten durations deny every coincidence a wrong build could pass on.
///
/// | Track | Parameter | Blend in | Blend out | Why it is here |
/// |---|---|---|---|---|
/// | `TB_SIGN` | `fade_sign_change` | 0.3 | 1.1 | its curve crosses its neutral keypoint inside the blend-in interval (`BLEND-3`) |
/// | `TB_FLAT` | `fade_flat` | 1.1 | 0.3 | the longest blend-in, longer than the loop, and a flat curve so a wrap cannot move it (`BLEND-5`) |
/// | `TB_ABSENT` | `fade_absent` | — | 0.6 | declares no blend-in, and must be at full strength while the two above ramp (`BLEND-4`) |
/// | `TB_LEAD` | `emote_lead` | 0.45 | 0.7 | the releasing animation, whose blend-ins complete long before its last keyframe (`BLEND-6`) |
/// | `TB_FOLLOW` | `emote_follow` | 0.7 | 0.45 | the transpose of the row above, so one field read at both ends gives a different answer |
///
/// **No track carries two equal durations and no two tracks carry the same
/// pair** (`BLEND-1`): a fixture whose durations happened to agree would be
/// read back correctly by a build holding one number per track and by one
/// holding a pair per animation alike.
///
/// The looping animation's last keyframe is at `0.5` and its longest blend-in
/// is `1.1`, so **the ramp spans two wraps**; `BLEND-5` is what that is for.
/// Its trigger names the source-lost event, which is `BLEND-2`'s second route
/// in — the one the field exists for, since an idle that appears at full
/// strength the instant a tracker drops is the pop at the worst moment.
///
/// # What is committed and what is not
///
/// The committed samples are of the **control**: the same puppet with every
/// blend-in absent, which is the run every criterion here compares against.
/// They are hand-derived from `docs/evaluation.md` — a track's contribution is
/// the curve's value less the neutral keypoint, so a parameter with no other
/// driver evaluates to the curve — and every one of them is exact in binary.
///
/// **No ramp value is committed.** Neither `performing.md` nor `format.md`
/// says what shape a blend ramp has, so there is nothing to commit and
/// `BLEND-2` asserts the endpoints, monotonicity and a strict interior
/// instead.
fn blending(doc: &mut Doc) {
    blend_parameter(
        doc,
        PB_SIGN,
        "fade_sign_change",
        [KB_SIGN_LOW, KB_SIGN_NEUTRAL, KB_SIGN_HIGH],
    );
    blend_parameter(
        doc,
        PB_FLAT,
        "fade_flat",
        [KB_FLAT_LOW, KB_FLAT_NEUTRAL, KB_FLAT_HIGH],
    );
    blend_parameter(
        doc,
        PB_ABSENT,
        "fade_absent",
        [KB_ABSENT_LOW, KB_ABSENT_NEUTRAL, KB_ABSENT_HIGH],
    );
    blend_parameter(
        doc,
        PB_LEAD,
        "emote_lead",
        [KB_LEAD_LOW, KB_LEAD_NEUTRAL, KB_LEAD_HIGH],
    );
    blend_parameter(
        doc,
        PB_FOLLOW,
        "emote_follow",
        [KB_FOLLOW_LOW, KB_FOLLOW_NEUTRAL, KB_FOLLOW_HIGH],
    );

    push_animation(
        doc,
        AB_LOOP,
        "fallback_idle",
        END_LOOP,
        json!([
            blend_track(
                TB_SIGN,
                PB_SIGN,
                (0.3, 1.1),
                json!([
                    puppet::keyframe(0.0, 0.5),
                    puppet::keyframe(0.25, 0.125),
                    puppet::keyframe(0.5, 0.5),
                ]),
            ),
            blend_track(
                TB_FLAT,
                PB_FLAT,
                (1.1, 0.3),
                json!([puppet::keyframe(0.0, 0.75), puppet::keyframe(0.5, 0.75)]),
            ),
            blend_track(
                TB_ABSENT,
                PB_ABSENT,
                (0.0, 0.6),
                json!([puppet::keyframe(0.0, 0.5), puppet::keyframe(0.5, 0.5)]),
            ),
        ]),
    );
    set_triggers(doc, AB_LOOP, json!([puppet::trigger(EVENT_SOURCE_LOST)]));

    push_animation(
        doc,
        AB_RELEASE,
        "emote",
        END_RELEASE,
        json!([
            blend_track(
                TB_LEAD,
                PB_LEAD,
                (0.45, 0.7),
                json!([puppet::keyframe(0.0, 0.75), puppet::keyframe(2.0, 0.75)]),
            ),
            blend_track(
                TB_FOLLOW,
                PB_FOLLOW,
                (0.7, 0.45),
                json!([puppet::keyframe(0.0, 0.5), puppet::keyframe(2.0, 0.5)]),
            ),
        ]),
    );

    expect_evaluation(
        doc,
        json!({
            // A sixty-fourth of a second, so that a sample time is exact in
            // binary and accumulating them is too. Every blend boundary below
            // falls **between** two samples, so no assertion about which
            // sample a ramp ended on turns on a last-bit tie.
            "timestep": 0.015625,
            "neutral": BLEND_NEUTRAL,
            "trigger_event": EVENT_SOURCE_LOST,
            "looping": {
                "animation": AB_LOOP,
                "length": 0.5,
                "tracks": [
                    {
                        "role": "sign_change",
                        "track": TB_SIGN,
                        "parameter": PB_SIGN,
                        "blend_in_duration": 0.3,
                        "blend_out_duration": 1.1,
                    },
                    {
                        "role": "flat",
                        "track": TB_FLAT,
                        "parameter": PB_FLAT,
                        "blend_in_duration": 1.1,
                        "blend_out_duration": 0.3,
                    },
                    {
                        "role": "no_blend_in",
                        "track": TB_ABSENT,
                        "parameter": PB_ABSENT,
                        "blend_in_duration": 0.0,
                        "blend_out_duration": 0.6,
                    },
                ],
            },
            "releasing": {
                "animation": AB_RELEASE,
                "length": 2.0,
                "tracks": [
                    {
                        "role": "lead",
                        "track": TB_LEAD,
                        "parameter": PB_LEAD,
                        "blend_in_duration": 0.45,
                        "blend_out_duration": 0.7,
                    },
                    {
                        "role": "follow",
                        "track": TB_FOLLOW,
                        "parameter": PB_FOLLOW,
                        "blend_in_duration": 0.7,
                        "blend_out_duration": 0.45,
                    },
                ],
            },
            // `BLEND-3`'s sample: inside `TB_SIGN`'s blend-in interval of
            // `0.3` and **after** its curve crosses the neutral keypoint,
            // which it does at a sixth of a second. The control value is
            // negative against the neutral keypoint; a delayed playhead reads
            // back a positive one.
            "sign_change_sample": {
                "time": 0.25,
                "parameter": PB_SIGN,
                "control_value": 0.125,
            },
            // The control: this puppet with every blend-in absent, played
            // from a fresh load. A parameter here has no other driver, so its
            // value is its track's curve — derived by hand, exact in binary.
            "control_samples": [
                {"animation": AB_LOOP, "time": 0.0, "parameter": PB_SIGN, "value": 0.5},
                {"animation": AB_LOOP, "time": 0.125, "parameter": PB_SIGN, "value": 0.3125},
                {"animation": AB_LOOP, "time": 0.25, "parameter": PB_SIGN, "value": 0.125},
                {"animation": AB_LOOP, "time": 0.375, "parameter": PB_SIGN, "value": 0.3125},
                {"animation": AB_LOOP, "time": 0.0, "parameter": PB_FLAT, "value": 0.75},
                {"animation": AB_LOOP, "time": 0.375, "parameter": PB_FLAT, "value": 0.75},
                {"animation": AB_LOOP, "time": 0.0, "parameter": PB_ABSENT, "value": 0.5},
                {"animation": AB_LOOP, "time": 0.375, "parameter": PB_ABSENT, "value": 0.5},
                {"animation": AB_RELEASE, "time": 0.0, "parameter": PB_LEAD, "value": 0.75},
                {"animation": AB_RELEASE, "time": 1.0, "parameter": PB_LEAD, "value": 0.75},
                {"animation": AB_RELEASE, "time": 0.0, "parameter": PB_FOLLOW, "value": 0.5},
                {"animation": AB_RELEASE, "time": 1.0, "parameter": PB_FOLLOW, "value": 0.5},
            ],
        }),
    );
}

fn evaluation(c: &mut Catalogue) {
    c.variant(
        "rigged:blending",
        Expect::Accepted,
        "two animations whose five tracks each own a parameter, no track carrying two equal \
         blend durations and no two tracks the same pair, with the blend-in-absent control \
         samples committed",
        blending,
    );
    c.variant(
        "rigged:three-deform",
        Expect::Accepted,
        "three deformation bindings on one node, on three parameters whose identifiers run \
         the other way, with the composed offsets committed",
        three_deform,
    );
    c.variant(
        "rigged:off-centre-curve",
        Expect::Accepted,
        "a response curve taking a channel value of zero to something other than the \
         parameter's neutral keypoint",
        off_centre_curve,
    );
    c.variant(
        "rigged:layered",
        Expect::Accepted,
        "a parameter with a neutral keypoint off zero, a base driver and four layered \
         tracks, with the sums committed",
        layered,
    );
    c.variant(
        "rigged:order-sensitive",
        Expect::Accepted,
        "a large base, a small contribution and the base's negation on one parameter, \
         summing differently by grouping",
        order_sensitive,
    );
    c.variant(
        "rigged:saturating",
        Expect::Accepted,
        "layered contributions that together exceed the parameter's range, with a binding \
         on it to evaluate at the edge",
        saturating,
    );
    c.variant(
        "rigged:float-range",
        Expect::Accepted,
        "a parameter whose range reaches the float limit, with contributions that overflow \
         and contributions that cancel",
        float_range,
    );
    c.variant(
        "rigged:sparse-grid",
        Expect::Accepted,
        "a two-dimensional parameter with one grid position unauthored, with what the \
         separable extension gives there committed beside what the two wrong rules give",
        sparse_grid,
    );
    c.variant(
        "rigged:sparse-grid-nonseparable",
        Expect::Accepted,
        "a 3×2 grid with one position unstored, stored data no separable surface fits, and a \
         declared range wider than its stored coordinates on both axes",
        sparse_grid_nonseparable,
    );
    c.variant(
        "rigged:sparse-grid-diagonal",
        Expect::Accepted,
        "two stored positions on a diagonal, leaving the fit underdetermined, with the \
         minimum-norm answer committed beside the identity and the row-resolved one",
        sparse_grid_diagonal,
    );
    c.variant(
        "rigged:sparse-grid-transform",
        Expect::Accepted,
        "a sparse grid read by a transform binding, which is the only place a literal zero in \
         the scale slot can happen",
        sparse_grid_transform,
    );
    c.variant(
        "rigged:sparse-grid-transform-authored",
        Expect::Accepted,
        "`rigged:sparse-grid-transform` with its unstored position authored at the separable \
         value, and nothing else changed",
        sparse_grid_transform_authored,
    );
    c.variant(
        "rigged:opacity-multi",
        Expect::Accepted,
        "a part with a stored opacity below one and two opacity bindings on two parameters, \
         with the product committed beside the sum and beside the bindings alone",
        opacity_multi,
    );
    c.variant(
        "rigged:opacity-sparse-overshoot",
        Expect::Accepted,
        "a lawful file whose completed opacity factor is above one, with the factor-clamped \
         reading committed beside the result-clamped and the per-cell ones",
        opacity_sparse_overshoot,
    );
    c.variant(
        "rigged:opacity-sparse-undershoot",
        Expect::Accepted,
        "two completed opacity factors each below zero, which multiply to a positive unless \
         each is clamped as it enters the product",
        opacity_sparse_undershoot,
    );
}

// ------------------------------------------------- opacity, blend mode, masks

/// Set a node's `masks` to literal entries.
fn masks_on(node: u64, entries: Value) -> impl FnOnce(&mut Doc) {
    move |doc: &mut Doc| {
        doc.node(node).insert("masks".into(), entries);
    }
}

/// The three members a node that draws carries, and the one collection 3.2
/// added.
///
/// **One defect per defect fixture**, as everywhere here: each rejected row
/// below changes exactly one thing against `rigged`, which already carries an
/// opacity and a blend mode on two nodes and a one-entry `masks` array on a
/// third.
fn drawing(c: &mut Catalogue) {
    // ------------------------------------------------- the accepted fixtures

    c.push(
        "rigged:masked-pair",
        Expect::Accepted,
        "a node carrying two masks naming two different parts, one of them inverted, \
         in an authored order that is not their source order",
        {
            let mut doc = puppet::rigged();
            masked_pair_authored(&mut doc);
            archive_of(
                &doc,
                VERSION_MAJOR,
                VERSION_MINOR,
                &puppet::texture_payloads(),
            )
        },
    );

    // The same puppet with its two entries in the **other** order, which is
    // `source` order and is what the canonical writer emits.
    //
    // `MASK-3` asks for the pair "hand-authored in each of the two orders";
    // this corpus is files rather than a builder a test can call, so the
    // second order is a second file. Both load to one puppet and both save to
    // one set of bytes, which is the whole assertion.
    c.push(
        "rigged:masked-pair-sorted",
        Expect::Accepted,
        "`rigged:masked-pair`'s two masks in source order, which is the order the canonical \
         writer puts them in",
        {
            let mut doc = puppet::rigged();
            masked_pair_sorted(&mut doc);
            archive_of(
                &doc,
                VERSION_MAJOR,
                VERSION_MINOR,
                &puppet::texture_payloads(),
            )
        },
    );

    // **Hand-authored necessarily**: a file our own writer produced could not
    // carry a default written out, so a round trip through our code could not
    // reach this case at all (`OPA-2`, `OPA-3`, `MASK-2`).
    //
    // It is `rigged` with the three defaults spelled out and nothing else, so
    // the puppet it loads to **is** `rigged`'s — which is what lets `OPA-3`
    // assert the two save to the same bytes.
    c.variant(
        "rigged:defaults-written-out",
        Expect::Accepted,
        "opacity 1, blend_mode normal and invert false spelled out where the canonical \
         writer omits all three",
        |doc| {
            let back = doc.node(N_HAIR_BACK);
            back.insert("opacity".into(), json!(1.0));
            back.insert("blend_mode".into(), json!("normal"));
            doc.node(N_HAIR).insert(
                "masks".into(),
                json!([{"invert": false, "source": N_FACE_MASK}]),
            );
        },
    );

    // A **valid earlier-minor file**, not a defect fixture: the single `mask`
    // field the array replaced, in a file declaring the minor that was current
    // when that was the only spelling. The three members 3.2 added are taken
    // out, because a 3.1 writer had none of them (`MASK-6`).
    c.variant_at(
        "rigged:single-mask-3.1",
        Expect::Accepted,
        "the single mask field the array replaced, in a file at the minor that spelled it \
         that way",
        VERSION_MAJOR,
        VERSION_MINOR - 1,
        |doc| {
            let hair = doc.node(N_HAIR);
            hair.remove("masks");
            hair.insert("mask".into(), json!(N_FACE_MASK));
            for node in [N_ROOT, N_FACE] {
                let object = doc.node(node);
                object.remove("opacity");
                object.remove("blend_mode");
            }
            let bindings = doc
                .obj()
                .get_mut("bindings")
                .and_then(Value::as_array_mut)
                .expect("bindings is an array");
            bindings.retain(|binding| binding["kind"] != "opacity");
        },
    );

    // The unfamiliar inhabitant of the one enumerated field 3.2 added, in a
    // file declaring a **later** minor, which is what licenses it. The part is
    // named here so a message can be checked against it (`UNF-2`, `MSG-3`).
    c.variant_at(
        "rigged:future-minor-blend-unfamiliar",
        Expect::Accepted,
        "a blend mode token this build does not recognise, on the face part, in a \
         later-version file",
        VERSION_MAJOR,
        VERSION_MINOR + 1,
        |doc| {
            doc.node(N_FACE)
                .insert("blend_mode".into(), json!("overlay"));
        },
    );

    // ------------------------------------------------------- opacity's range

    c.variant(
        "rigged:opacity-nonfinite",
        Expect::Rejected,
        "an opacity that overflows to infinity once parsed",
        |doc| {
            let placeholder = doc.raws.add("1e400");
            doc.node(N_FACE).insert("opacity".into(), placeholder);
        },
    );

    c.variant(
        "rigged:opacity-above-one",
        Expect::Rejected,
        "an opacity above one, which is refused rather than clamped",
        |doc| {
            doc.node(N_FACE).insert("opacity".into(), json!(1.5));
        },
    );

    c.variant(
        "rigged:opacity-below-zero",
        Expect::Rejected,
        "an opacity below zero, which is refused rather than clamped",
        |doc| {
            doc.node(N_FACE).insert("opacity".into(), json!(-0.25));
        },
    );

    c.variant(
        "rigged:blend-mode-unfamiliar",
        Expect::Rejected,
        "a blend mode token the format does not define, at the current version",
        |doc| {
            doc.node(N_FACE)
                .insert("blend_mode".into(), json!("overlay"));
        },
    );

    // ---------------------------------- neither field on a kind that draws nothing

    c.variant(
        "rigged:opacity-on-a-cage",
        Expect::Rejected,
        "an opacity on a cage, which draws nothing of its own",
        |doc| {
            doc.node(N_BODY).insert("opacity".into(), json!(0.5));
        },
    );

    c.variant(
        "rigged:blend-mode-on-a-chain-deformer",
        Expect::Rejected,
        "a blend mode on a chain deformer, which draws nothing of its own",
        |doc| {
            doc.node(N_CHAIN)
                .insert("blend_mode".into(), json!("multiply"));
        },
    );

    c.variant(
        "rigged:opacity-on-a-physics-node",
        Expect::Rejected,
        "an opacity on a physics node, which draws nothing of its own",
        |doc| {
            doc.node(N_PHYSICS).insert("opacity".into(), json!(0.5));
        },
    );

    // **The fourth field of the three**, which keeps them reporting alike: a
    // mask restricts where something draws, so it is as meaningless on a cage
    // as an opacity is, and leaving it to the unmarked-data rule would make one
    // of the three name a different rule from its siblings (`OPA-4`).
    c.variant(
        "rigged:masks-on-a-cage",
        Expect::Rejected,
        "masks on a cage, which draws nothing for them to restrict",
        |doc| {
            doc.node(N_BODY)
                .insert("masks".into(), json!([{"source": N_FACE_MASK}]));
        },
    );

    // The same material at a **later declared version**, which licenses it.
    // The rule above fires at the current version only: a 3.3 that gives a cage
    // an opacity must not have its files refused here, and the field is
    // preserved and written back untouched instead. The pair is `VAL-20`'s
    // differential shape on the rule 3.2 added.
    c.variant_at(
        "rigged:future-minor-opacity-on-a-cage",
        Expect::Accepted,
        "an opacity on a cage in a later-version file, where it is preserved rather \
         than refused",
        VERSION_MAJOR,
        VERSION_MINOR + 1,
        |doc| {
            doc.node(N_BODY).insert("opacity".into(), json!(0.5));
        },
    );

    // ------------------------------------------------------- what may mask

    c.variant(
        "rigged:mask-source-is-a-composite",
        Expect::Rejected,
        "a mask naming a composite, whose geometry is its children's",
        masks_on(N_HAIR, json!([{"source": N_ROOT}])),
    );

    c.variant(
        "rigged:mask-source-is-a-cage",
        Expect::Rejected,
        "a mask naming a cage, which draws nothing to restrict by",
        masks_on(N_HAIR, json!([{"source": N_BODY}])),
    );

    c.variant(
        "rigged:mask-source-is-self",
        Expect::Rejected,
        "a node masking itself, which is circular and has no reading",
        masks_on(N_HAIR, json!([{"source": N_HAIR}])),
    );

    c.variant(
        "rigged:mask-source-missing",
        Expect::Rejected,
        "a mask entry carrying no source, which is a defect rather than a default",
        masks_on(N_HAIR, json!([{}])),
    );

    c.variant(
        "rigged:mask-duplicate-source",
        Expect::Rejected,
        "two of one node's masks naming the same source",
        masks_on(
            N_HAIR,
            json!([{"source": N_FACE_MASK}, {"source": N_FACE_MASK}]),
        ),
    );

    // The one worth having: the two entries differ **only** in `invert`, which
    // is a contradiction the file cannot resolve — and a build deduplicating
    // on the whole entry accepts it and picks a winner by read order
    // (`MASK-5`).
    c.variant(
        "rigged:mask-duplicate-source-differing-invert",
        Expect::Rejected,
        "two of one node's masks naming the same source and disagreeing about invert",
        masks_on(
            N_HAIR,
            json!([{"source": N_FACE_MASK}, {"invert": true, "source": N_FACE_MASK}]),
        ),
    );

    // ------------------------------------------------- the opacity binding

    c.variant(
        "rigged:opacity-binding-on-a-cage",
        Expect::Rejected,
        "an opacity binding on a cage, which has no opacity to drive",
        |doc| {
            doc.binding(B_HIGHLIGHT_OPACITY)
                .insert("target".into(), json!(N_BODY));
        },
    );

    c.variant(
        "rigged:opacity-binding-values-too-many",
        Expect::Rejected,
        "an opacity binding storing more values than its parameter has keypoints",
        |doc| {
            doc.binding(B_HIGHLIGHT_OPACITY)
                .insert("values".into(), json!([1.0, 0.4, 0.2]));
        },
    );

    // **A stored factor out of range**, which is a defect in the file and not
    // the overshoot composition clamps: that one is an artefact of the
    // separable extension completing a position nobody stored, and this is a
    // number the file states. The committed schema bounds both ends, so a
    // reader accepting either would make the schema a liar.
    c.variant(
        "rigged:opacity-binding-value-above-one",
        Expect::Rejected,
        "an opacity binding storing a factor above one",
        |doc| {
            doc.binding(B_HIGHLIGHT_OPACITY)
                .insert("values".into(), json!([1.0, 5.0]));
        },
    );

    c.variant(
        "rigged:opacity-binding-value-below-zero",
        Expect::Rejected,
        "an opacity binding storing a factor below zero",
        |doc| {
            doc.binding(B_HIGHLIGHT_OPACITY)
                .insert("values".into(), json!([1.0, -2.0]));
        },
    );

    // ------------------------------------------------------- the load limit

    // One mask more than the per-node limit, on a single node, each naming a
    // **distinct part that the puppet carries** — so the file's only defect is
    // the count, and the rejection is the per-node limit's rather than the
    // duplicate rule's or a dangling reference's (`LIM-10`).
    //
    // The aggregate limit stands beside it and is not what refuses this: the
    // per-node check runs before this node's entries are added to the running
    // total, which is the order a cage's grid points are charged in.
    c.variant(
        "rigged:masks-over-node-limit",
        Expect::Rejected,
        "one mask more than the per-node limit on a single node, each naming a distinct \
         part the puppet carries",
        |doc| {
            let mut entries = Vec::with_capacity(PROVISIONAL_MASKS_PER_NODE + 1);
            for step in 0..=PROVISIONAL_MASKS_PER_NODE {
                let id = SPARE + step as u64;
                doc.push_node(puppet::leaf_node(id, "part", "mask_source", N_ROOT));
                entries.push(json!({"source": id}));
            }
            doc.node(N_HAIR)
                .insert("masks".into(), Value::Array(entries));
        },
    );

    // **One mask over the aggregate with every node inside the per-node
    // figure**, which is the shape the aggregate exists for: a per-node limit
    // multiplied by a node count permits a quantity no per-node limit
    // describes.
    //
    // It is **cheaper than the fixture above**, which is the thing worth
    // noticing. Sources must be distinct *per node* and not across the puppet,
    // so two masked nodes sharing one pool of sources reach one over the
    // aggregate with little more than half the parts — and the aggregate is
    // charged as a running total across the node walk, so the second node is
    // where it bites.
    c.variant(
        "rigged:masks-over-aggregate",
        Expect::Rejected,
        "one mask more than the aggregate limit, split across two nodes that are each \
         inside the per-node figure",
        |doc| {
            let first = PROVISIONAL_MASKS_PER_NODE / 2 + 1;
            let second = PROVISIONAL_MASKS_PER_NODE + 1 - first;
            let sources: Vec<u64> = (0..first).map(|step| SPARE + step as u64).collect();
            for id in &sources {
                doc.push_node(puppet::leaf_node(*id, "part", "mask_source", N_ROOT));
            }
            let entries = |take: usize| -> Value {
                Value::Array(
                    sources
                        .iter()
                        .take(take)
                        .map(|id| json!({"source": id}))
                        .collect(),
                )
            };
            doc.node(N_HAIR).insert("masks".into(), entries(first));
            doc.node(N_HAIR_BACK)
                .insert("masks".into(), entries(second));
        },
    );
}

/// `rigged:masked-pair`'s two masks, in an authored order that is **not** their
/// `source` order.
///
/// The authored order is what `MASK-3` reads: the canonical writer sorts by
/// `source`, so a build preserving what it read produces different bytes from
/// one that sorts, and the two files are the same puppet.
fn masked_pair_authored(doc: &mut Doc) {
    doc.node(N_HAIR).insert(
        "masks".into(),
        json!([
            {"source": N_FACE_MASK},
            {"invert": true, "source": N_HAIR_BACK},
        ]),
    );
}

/// `rigged:masked-pair`'s two masks in `source` order, which is the order the
/// canonical writer puts them in.
///
/// `MASK-3` hand-authors the pair in **each** of the two orders and asserts
/// both save to the same bytes; a test reaches a fixture as a file, so the
/// second order is `rigged:masked-pair-sorted` rather than a second call here.
fn masked_pair_sorted(doc: &mut Doc) {
    doc.node(N_HAIR).insert(
        "masks".into(),
        json!([
            {"invert": true, "source": N_HAIR_BACK},
            {"source": N_FACE_MASK},
        ]),
    );
}
