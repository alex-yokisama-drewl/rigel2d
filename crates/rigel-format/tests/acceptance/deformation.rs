//! The deformation model's **stored form** — sections A, B, C, D, E, G, L and M
//! of `docs/requirements/deformation-acceptance.md`.
//!
//! Written from those criteria by `acceptance-planner`, **without sight of any
//! implementation**: not `crates/rigel-format/src`, not `crates/rigel-runtime/src`,
//! and not the section-M tests an implementer wrote while building task 1.
//! Section M here is a re-derivation from the criteria text alone, so that the
//! two readings can be compared (`docs/testing.md`, *Who writes what*).
//!
//! **An acceptance test that seems wrong is a finding, not an obstacle.** None of
//! these may be edited by the person implementing the thing they test.
//!
//! # Why almost everything here goes through bytes
//!
//! The types this model needs — a cage node, a chain deformer node, a `joint`
//! binding — do not exist yet, and a test naming one would not compile. Every
//! assertion below is therefore made on **what the file carries**, through the
//! public `load` / `validate_file` / `save` surface and the parsed `puppet.json`,
//! which is the half of each criterion this subsystem owns anyway. A kind is
//! found by the material that makes it that kind — a cage by its `rows`, a chain
//! deformer by its `joints` — rather than by the token the format spells it
//! with, so a spelling settled later does not silently stop these finding
//! anything.
//!
//! # What is not here
//!
//! `DEF-2`, `DEF-5`, `DEF-6`, `DEF-7` and sections **F**, **H** and **I** need
//! deformer *evaluation*, which this subsystem deliberately does not build.
//! Sections **J**, **K** and **N** are Studio's. `DEF-1`, `CAGE-5`, `INF-6`,
//! `JNT-8`, `WORK-6` and `BRK-2` are tagged `judgment` — read at review, and a
//! mechanical stand-in for one is a different claim wearing its identifier.
//!
//! # Ignored tests
//!
//! A test naming a fixture the corpus does not carry is `#[ignore]`d with that
//! fixture named in its reason. An ignored test asserts nothing: these rows are
//! what we want to be true and are not yet a check.

use std::collections::BTreeSet;

use rigel_format::{
    FormatVersion, Id, LimitKind, Rejection, declared_limit, load, save, validate_file,
};
use serde_json::Value;

use crate::support::{
    Expect, bytes, catalogue, fixture, fixture_copy, json_node, json_node_carrying, puppet_json,
    scratch, version_json,
};

// ---------------------------------------------------------------------------
// Scaffolding. Nothing here asserts a criterion.
// ---------------------------------------------------------------------------

/// The keys **every** node carries, from `docs/format.md`'s *The node tree*,
/// plus the extension marker every object may carry.
const NODE_KEYS: &[&str] = &["id", "kind", "name", "parent", "transform", "x"];

/// What a cage adds, from *A cage*. Its rest points are regular by construction
/// and are **not** among them.
const CAGE_KEYS: &[&str] = &["rows", "columns", "extent"];

/// What a chain deformer adds, from *A chain deformer*.
const CHAIN_KEYS: &[&str] = &["joints"];

/// What a joint carries. A joint's length is the rest length of the link that
/// leaves it, so **nothing stores a length**.
const JOINT_KEYS: &[&str] = &["id", "position", "x"];

/// What a binding carries, from *A binding*. `stale` is written only when set
/// and `grid` only on a cage deformation binding — both conditional, and both
/// in the set a binding **may** carry.
const BINDING_KEYS: &[&str] = &[
    "id",
    "kind",
    "parameter",
    "target",
    "values",
    "stale",
    "grid",
    "x",
];

/// What one entry of a `joint` binding's `values` carries: an angle, and a
/// `length` scale when the author drives one.
const JOINT_VALUE_KEYS: &[&str] = &["angle", "length"];

/// The stored token for each node kind this suite names directly.
const PART: &str = "part";
const PHYSICS: &str = "physics";

/// The stored token for each binding kind, from *A binding*'s table.
const DEFORMATION: &str = "deformation";
const JOINT: &str = "joint";

/// A field name that would make one node kind mean two things.
///
/// `DEF-1`'s wrong build is one kind with a discriminant selecting between a
/// cage's behaviour and a chain deformer's, after which the validator and the
/// deletion cascade each need an exception for the kind that means two things.
const DISCRIMINANT_KEYS: &[&str] = &[
    "mode",
    "deformer_mode",
    "deformer_kind",
    "subkind",
    "variant",
    "style",
    "shape",
];

/// A field name that would put a deformer back on a part.
const DEFORMER_KEYS: &[&str] = &[
    "chain_deformer",
    "chain",
    "joints",
    "deformer",
    "cage",
    "rows",
    "columns",
    "extent",
];

/// A field name that would record per-point influence.
///
/// *Influence* is derived from rest geometry at install and is **never stored
/// and never painted** (`docs/vocabulary.md`). *Weight* carries the stored,
/// painted sense this project bans outright; a bilinear coefficient is ordinary
/// arithmetic and has no stored form to name.
const INFLUENCE_KEYS: &[&str] = &[
    "weight",
    "weights",
    "influence",
    "influences",
    "cell",
    "cells",
    "cell_index",
    "arc_length",
    "arc_lengths",
    "bilinear",
    "barycentric",
    "skin",
    "bind_pose",
    "rest_points",
    "grid_points",
];

/// A field name that would give *drivable* a second stored form beside the
/// binding that makes it so.
const DRIVABILITY_FLAG_KEYS: &[&str] = &[
    "drivable",
    "length_drivable",
    "drives_length",
    "has_length",
    "length_driven",
];

/// Every node of a parsed `puppet.json` carrying a given key.
fn nodes_carrying(doc: &Value, key: &str) -> Vec<Value> {
    doc["nodes"]
        .as_array()
        .expect("a nodes array")
        .iter()
        .filter(|node| node.get(key).is_some())
        .cloned()
        .collect()
}

/// Every node of a parsed `puppet.json` of a given stored kind.
fn nodes_of_kind(doc: &Value, kind: &str) -> Vec<Value> {
    doc["nodes"]
        .as_array()
        .expect("a nodes array")
        .iter()
        .filter(|node| node["kind"].as_str() == Some(kind))
        .cloned()
        .collect()
}

/// Every binding of a parsed `puppet.json` of a given stored kind.
fn bindings_of_kind(doc: &Value, kind: &str) -> Vec<Value> {
    doc["bindings"]
        .as_array()
        .expect("a bindings array")
        .iter()
        .filter(|binding| binding["kind"].as_str() == Some(kind))
        .cloned()
        .collect()
}

/// The identifier out of a stored object.
fn id_of(object: &Value) -> u64 {
    object["id"]
        .as_u64()
        .expect("every entity carries an identifier")
}

/// The keys of a stored object, sorted.
fn keys_of(object: &Value) -> Vec<String> {
    object
        .as_object()
        .expect("a stored entity is an object")
        .keys()
        .cloned()
        .collect()
}

/// Asserts every key of a stored object is one the format defines for it.
///
/// The positive form — *carries a resolution and an extent* — is satisfied by a
/// build that also stores something derived beside them, so the assertion that
/// does the work is this one.
fn assert_keys_within(object: &Value, allowed: &[&[&str]], what: &str) {
    for key in keys_of(object) {
        assert!(
            allowed.iter().any(|set| set.contains(&key.as_str())),
            "{what} carries {key:?}, which the format does not define for it"
        );
    }
}

/// Whether one node is beneath another in the stored tree.
fn is_descendant_of(doc: &Value, start: u64, ancestor: u64) -> bool {
    let nodes = doc["nodes"].as_array().expect("a nodes array");
    let mut id = start;
    for _ in 0..nodes.len() {
        let Some(node) = nodes.iter().find(|n| id_of(n) == id) else {
            return false;
        };
        let parent = node["parent"].as_u64().unwrap_or_default();
        if parent == ancestor {
            return true;
        }
        if parent == 0 {
            return false;
        }
        id = parent;
    }
    false
}

/// The rejection a fixture produces, or a failure naming the fixture.
fn rejection_of(name: &str) -> Rejection {
    load(&fixture(name))
        .err()
        .unwrap_or_else(|| panic!("{name} carries a defect and must be refused"))
}

/// The one rule a one-defect fixture is refused by, spelled as the build spells
/// it.
///
/// **Why a name rather than a `Rule`.** `docs/format.md` gives rule tokens for
/// some of its rules — `one-entry-per-axis`, `response-curve-points-ordered` —
/// and gives none for any rule the deformation model adds, so a criterion
/// saying *refused naming the rule* has no name to be checked against. What can
/// be checked is what `docs/requirements/puppet-acceptance.md` actually asks of
/// a one-defect fixture: that it names **one** rule, that it names an offending
/// identifier, and that two different defects do not name the same rule.
fn the_rule_named(name: &str) -> String {
    let rejection = rejection_of(name);
    let named: Vec<String> = rejection
        .violations()
        .iter()
        .map(|violation| format!("{:?}", violation.rule))
        .collect();
    assert_eq!(
        named.len(),
        1,
        "{name} carries one defect and must be refused naming one rule: {named:?}"
    );
    assert!(
        !rejection.offenders().is_empty(),
        "{name}'s rejection names at least one offending identifier (VAL-12)"
    );
    named.into_iter().next().expect("one rule")
}

/// Collects every path at which a banned key appears, skipping extension data.
///
/// Extension data is marked, namespaced and **preserved untouched**; what an
/// extension calls its own fields is not this project's to judge.
fn banned_keys(value: &Value, banned: &[&str], path: &str, found: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if key == "x" {
                    continue;
                }
                if banned.contains(&key.as_str()) {
                    found.push(format!("{path}/{key}"));
                }
                banned_keys(child, banned, &format!("{path}/{key}"), found);
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                banned_keys(child, banned, &format!("{path}/{index}"), found);
            }
        }
        _ => {}
    }
}

/// The accepted fixtures whose material is this build's own.
///
/// A later-version file carries material licensed by its declared version and an
/// extension fixture material licensed by its marker, so a negative over field
/// names does not bind either.
fn our_own_fixtures() -> Vec<String> {
    catalogue()
        .fixtures
        .iter()
        .filter(|entry| entry.expect == Expect::Accepted)
        .filter(|entry| !entry.name.contains("future-minor") && !entry.name.contains("ext-"))
        .map(|entry| entry.name.clone())
        .collect()
}

// ---------------------------------------------------------------------------
// M. The format breaks cleanly
// ---------------------------------------------------------------------------

/// BRK-1 — a file in the superseded shape is refused **by name**.
///
/// Three clauses. The refusal names which version wrote the file and which this
/// build understands; nothing opens partially; and what was already held is
/// unchanged ([I4](../../../../docs/invariants.md)).
///
/// *Nothing opens partially* is asserted without a second fixture: the
/// superseded shape is one no rule at the current major admits — a part carrying
/// a deformer of its own is unmarked core data — so a loader that had read the
/// structure would have a structural rule to name. It names none, and it refuses
/// on the version. **Wrong build:** a generic parse failure, which sends a rigger
/// looking for a corrupt file rather than an old one.
#[test]
fn brk_1_a_file_in_the_superseded_shape_is_refused_by_name() {
    let path = fixture_copy("superseded-part-deformer");
    let before = bytes(&path);

    let declared = version_json(&path);
    let file_major = declared["version"]["major"]
        .as_u64()
        .expect("the fixture declares a major");
    let file_minor = declared["version"]["minor"]
        .as_u64()
        .expect("the fixture declares a minor");
    assert!(
        file_major < u64::from(FormatVersion::CURRENT.major),
        "the fixture must declare the superseded major, or it is not the fixture \
         for a clean break"
    );

    // What is already held is unchanged across the refused load.
    let held = load(&fixture("rigged"))
        .expect("a good puppet loads")
        .puppet;

    let rejection = load(&path).expect_err("a superseded shape is refused");
    let rendered = rejection.to_string();
    assert!(
        rendered.contains(&format!("{file_major}.{file_minor}")),
        "the refusal must name the version that wrote the file: {rendered:?}"
    );
    assert!(
        rendered.contains(&format!(
            "{}.{}",
            FormatVersion::CURRENT.major,
            FormatVersion::CURRENT.minor
        )),
        "and the version this build understands: {rendered:?}"
    );
    assert!(
        matches!(rejection, Rejection::IncompatibleVersion { .. }),
        "a generic parse failure sends a rigger looking for a corrupt file rather \
         than an old one: {rejection:?}"
    );
    assert!(
        rejection.violations().is_empty(),
        "the refusal names a structural rule, so the structure was read and the \
         file opened partially: {rejection:?}"
    );

    assert_eq!(before, bytes(&path), "a refused load never writes");
    assert_eq!(
        held,
        load(&fixture("rigged")).expect("it still loads").puppet,
        "a failed load never replaces what is already held (I4)"
    );
}

/// BRK-3, first clause — every fixture at the current version declares the new
/// major.
///
/// A defect fixture left at the superseded major would be refused on its version
/// and its criterion would silently stop testing anything; `rigged:old-version`
/// and the `future-minor` variants deviate in the **minor** and are inside this
/// claim rather than exceptions to it.
#[test]
fn brk_3_every_fixture_at_the_current_version_declares_the_new_major() {
    let current = FormatVersion::CURRENT;
    let (catalogue_major, catalogue_minor) = catalogue().version;
    assert_eq!(
        (catalogue_major, catalogue_minor),
        (current.major, current.minor),
        "the corpus and the build must name one version, or every version-gated \
         criterion is vacuous"
    );

    let mut at_current = 0;
    for entry in &catalogue().fixtures {
        // A fixture whose name says it declares another major.
        if entry.name.contains("breaking-version") || entry.name.contains("superseded") {
            continue;
        }
        let path = fixture(&entry.name);
        // An archive that cannot be opened at all carries no version to read;
        // its defect is the container, which `limits.rs` owns.
        if matches!(load(&path), Err(Rejection::Archive { .. })) {
            continue;
        }
        let found = version_json(&path)["version"]["major"]
            .as_u64()
            .expect("a declared major");
        assert_eq!(
            found,
            u64::from(current.major),
            "{} declares major {found}",
            entry.name
        );
        at_current += 1;
    }
    assert!(at_current > 0, "the corpus carries fixtures to walk");
}

/// BRK-3, second clause — the superseded major is **refused** rather than read
/// leniently under *the reader accepts more than the writer emits*.
///
/// The fixture's minor is one this build would open were the major the same, so
/// the lenient path is genuinely available and refusing is a decision rather
/// than an accident. **Wrong build:** reads the old shape because most of it
/// still parses, which is a migration written by accident.
#[test]
fn brk_3_the_superseded_major_is_refused_rather_than_read_leniently() {
    let path = fixture("superseded-part-deformer");
    let declared = version_json(&path);
    let major = declared["version"]["major"].as_u64().expect("a major");
    let minor = declared["version"]["minor"].as_u64().expect("a minor");

    assert!(major < u64::from(FormatVersion::CURRENT.major));
    assert!(
        minor <= u64::from(FormatVersion::CURRENT.minor),
        "the fixture's minor must be one the minor rule would open, or there is no \
         lenient reading for the major rule to refuse"
    );

    assert!(load(&path).is_err(), "the loader refuses it");
    assert!(
        validate_file(&path).is_err(),
        "and the standalone validator agrees — one validator gates both"
    );
}

// ---------------------------------------------------------------------------
// A. Two deformer node kinds, and the tree shows two
// ---------------------------------------------------------------------------

/// DEF-1, the half a file can carry — the tree shows **two** deformer kinds, and
/// neither carries a discriminant selecting between the two behaviours.
///
/// `DEF-1` itself is `judgment`, read at review against the format
/// specification. What a fixture can establish is the observable consequence:
/// the base puppet carries a node holding a grid and a node holding joints, the
/// two declare **different** kinds, and no node carries a field that would let
/// one kind mean both.
#[test]
fn def_1_the_tree_shows_two_deformer_kinds_and_neither_carries_a_mode() {
    let doc = puppet_json(&fixture("rigged"));

    let cages = nodes_carrying(&doc, "rows");
    let chains = nodes_carrying(&doc, "joints");
    assert!(
        !cages.is_empty(),
        "the base fixture carries a cage — a node that bends with a grid of points"
    );
    assert!(
        !chains.is_empty(),
        "and a chain deformer, as a node of its own rather than a field on a part"
    );

    let cage_kind = cages[0]["kind"].as_str().expect("a kind");
    let chain_kind = chains[0]["kind"].as_str().expect("a kind");
    assert_ne!(
        cage_kind, chain_kind,
        "two kinds, not one kind with a mode: the validator and the deletion \
         cascade reason over kind"
    );

    for node in doc["nodes"].as_array().expect("a nodes array") {
        for key in keys_of(node) {
            assert!(
                !DISCRIMINANT_KEYS.contains(&key.as_str()),
                "a node carries {key:?}, which selects between behaviours within one kind"
            );
        }
    }
}

/// DEF-3, the validation half — a part carrying a child is refused, naming the
/// containment rule.
///
/// Driven from the catalogue rather than from a list of fixture names here, so
/// that a pair renamed with the model — `rigged:part-contains-mesh-group` became
/// a cage — stays covered.
#[test]
fn def_3_a_part_carrying_a_child_is_refused_naming_one_containment_rule() {
    let names: Vec<String> = catalogue()
        .fixtures
        .iter()
        .filter(|entry| {
            entry.name.starts_with("rigged:part-contains") || entry.name == "rigged:part-with-child"
        })
        .map(|entry| entry.name.clone())
        .collect();
    assert!(
        !names.is_empty(),
        "the corpus carries a part with a child, or this asserts nothing"
    );

    let rules: BTreeSet<String> = names.iter().map(|name| the_rule_named(name)).collect();
    assert_eq!(
        rules.len(),
        1,
        "a part is a leaf under one rule, whatever kind the child is: {rules:?}"
    );
}

/// DEF-3, the stored half — **no part carries a deformer of its own**, in any
/// fixture.
///
/// The field that used to hold one is gone at the new major. A part is a leaf,
/// and the art a chain used to bend sits beneath a chain deformer node instead.
/// **Wrong build:** keeps the deformer on the part, and a strand's highlight
/// needs its own duplicate of the strand's chain.
#[test]
fn def_3_no_part_in_any_fixture_carries_a_deformer_of_its_own() {
    for name in our_own_fixtures() {
        let doc = puppet_json(&fixture(&name));
        let Some(nodes) = doc.get("nodes").and_then(Value::as_array) else {
            continue;
        };
        for node in nodes {
            if node["kind"].as_str() != Some(PART) {
                continue;
            }
            for key in keys_of(node) {
                assert!(
                    !DEFORMER_KEYS.contains(&key.as_str()),
                    "{name}: a part carries {key:?}. A part is a leaf and carries no \
                     deformer of its own"
                );
            }
        }
    }
}

/// DEF-3, the clause a per-part form could not express — two sibling parts
/// beneath **one** chain deformer.
///
/// A strand drawn as a base part and a separate highlight part share one chain.
/// This is the whole case the move off the part was made for, and no fixture in
/// the catalogue carries it: `rigged`'s chain holds one part.
#[test]
#[ignore = "needs rigged's chain deformer to hold two sibling parts — see DEF-3, and \
            the fixture catalogue in puppet-acceptance.md describes only one"]
fn def_3_two_sibling_parts_sit_beneath_one_chain_deformer() {
    let doc = puppet_json(&fixture("rigged"));
    let chain = json_node_carrying(&doc, "joints");
    let chain_id = id_of(&chain);
    let beneath: Vec<u64> = nodes_of_kind(&doc, PART)
        .iter()
        .filter(|node| node["parent"].as_u64() == Some(chain_id))
        .map(id_of)
        .collect();
    assert!(
        beneath.len() >= 2,
        "a strand and its highlight share one chain; this chain holds {beneath:?}"
    );
}

/// DEF-4, the rejection half — a chain deformer may **not** be the root.
///
/// It bends geometry along a line, and a puppet-wide one deforms everything by a
/// rule nobody can mean.
#[test]
#[ignore = "needs rigged:chain-root — a chain deformer as the root, otherwise the \
            base fixture's own shape. See DEF-4"]
fn def_4_a_chain_deformer_may_not_be_the_root() {
    let rule = the_rule_named("rigged:chain-root");
    assert!(
        !rule.is_empty(),
        "the refusal names the rule that forbids it: {rule}"
    );
    assert!(
        validate_file(&fixture("rigged:chain-root")).is_err(),
        "standalone as well as through the loader"
    );
}

/// DEF-4, the acceptance half — a **cage** may be the root.
///
/// An undeformed cage is the plain container art sits in under a shared
/// transform, which is the job the kind it replaced was doing as the root
/// already. *Evaluates* is S4c's.
#[test]
#[ignore = "needs one-cage-root — a cage as the root containing one part and one \
            texture, the smallest puppet rooted at a deformer. See DEF-4"]
fn def_4_a_cage_may_be_the_root() {
    let path = fixture("one-cage-root");
    assert!(
        validate_file(&path).is_ok(),
        "the standalone validator accepts a puppet rooted at a cage"
    );
    let subject = load(&path).expect("and so does the loader").puppet;
    let doc = puppet_json(&path);
    let root = doc["root"].as_u64().expect("a root");
    assert!(
        nodes_carrying(&doc, "rows")
            .iter()
            .any(|n| id_of(n) == root),
        "the root is the cage"
    );
    let dir = scratch("def-4-cage-root");
    save(&subject, &dir.join("cage-root.rigel2d")).expect("and it saves");
}

// ---------------------------------------------------------------------------
// B. A cage is a regular grid at rest
// ---------------------------------------------------------------------------

/// CAGE-1, the stored half — a cage carries a **resolution** and an **extent**
/// and **no rest point positions**.
///
/// The negative is what does the work: rest points are regular by construction,
/// derived from three numbers, so a build that stored them could carry a grid
/// that is not regular and every division-based cell lookup would be wrong for
/// it. A cage also holds **no mesh** — it is not the kind it replaced
/// (`docs/vocabulary.md`).
///
/// The centring clause — *reflecting each rest point across either axis finds
/// another rest point* — is a property of the derivation and has no stored form
/// to assert against here; it belongs with whatever derives the grid.
#[test]
fn cage_1_a_cage_stores_a_resolution_and_an_extent_and_no_rest_points() {
    let doc = puppet_json(&fixture("rigged"));
    let cage = json_node_carrying(&doc, "rows");

    assert_keys_within(&cage, &[NODE_KEYS, CAGE_KEYS], "a cage");
    for key in CAGE_KEYS {
        assert!(
            cage.get(*key).is_some(),
            "a cage carries {key:?}: its rest points are derived from it"
        );
    }

    assert!(
        cage["rows"].as_u64().expect("rows is a count") >= 2,
        "a cage is at least one cell"
    );
    assert!(
        cage["columns"].as_u64().expect("columns is a count") >= 2,
        "on both axes"
    );
    let extent = cage["extent"].as_array().expect("an extent on both axes");
    assert_eq!(extent.len(), 2, "a width and a height");
    for axis in extent {
        let figure = axis.as_f64().expect("an extent is a number");
        assert!(
            figure.is_finite() && figure > 0.0,
            "an extent is finite and strictly positive on both axes: {figure}"
        );
    }
}

/// CAGE-1, the second half — the cage's **own transform** positions the grid,
/// and the stored resolution and extent do not move with it.
///
/// **Wrong build:** folds the transform into the stored extent, after which
/// moving a cage changes the numbers a binding was authored against.
#[test]
fn cage_1_moving_a_cage_changes_its_transform_and_not_its_resolution() {
    let source = fixture("rigged");
    let before = puppet_json(&source);
    let cage_id = id_of(&json_node_carrying(&before, "rows"));

    let mut subject = load(&source).expect("it loads").puppet;
    let node = subject
        .nodes
        .iter_mut()
        .find(|node| node.id.0 == cage_id)
        .expect("the cage");
    node.transform.translation = [
        node.transform.translation[0] + 3.5,
        node.transform.translation[1] - 1.25,
    ];

    let dir = scratch("cage-1-transform");
    let written = dir.join("moved.rigel2d");
    save(&subject, &written).expect("moving a cage is an ordinary edit");

    let moved = json_node(&puppet_json(&written), cage_id);
    let stood = json_node(&before, cage_id);
    assert_ne!(
        moved["transform"], stood["transform"],
        "the edit reached the file"
    );
    for key in CAGE_KEYS {
        assert_eq!(
            moved[*key], stood[*key],
            "the cage's {key:?} moved with its transform"
        );
    }
}

/// CAGE-6 and the `grid` member's condition — a cage deformation binding carries
/// the **rows and columns** it was authored against, and a deformation binding
/// on anything else carries none.
///
/// *Not their product*: three by four to four by three keeps twelve points, so a
/// count tells the validator nothing while every offset re-attaches to a
/// different point. A mesh needs no equivalent, because a vertex count has no
/// factorisation that means anything — which makes `grid` a **conditional
/// member**, and a conditional member present where its condition does not hold
/// is a defect (`docs/concerns/security.md`).
#[test]
fn cage_6_a_cage_binding_carries_its_grid_and_a_mesh_binding_does_not() {
    let doc = puppet_json(&fixture("rigged"));
    let cage = json_node_carrying(&doc, "rows");
    let cage_id = id_of(&cage);

    let bindings = bindings_of_kind(&doc, DEFORMATION);
    assert!(
        !bindings.is_empty(),
        "the base fixture carries a deformation binding"
    );
    let mut on_a_cage = 0;
    for binding in &bindings {
        assert_keys_within(binding, &[BINDING_KEYS], "a binding");
        let targets_cage = binding["target"].as_u64() == Some(cage_id);
        assert_eq!(
            binding.get("grid").is_some(),
            targets_cage,
            "a deformation binding carries `grid` exactly when its target is a cage"
        );
        if !targets_cage {
            continue;
        }
        on_a_cage += 1;
        let grid = binding["grid"]
            .as_array()
            .expect("the rows and columns, not their product");
        assert_eq!(grid.len(), 2, "rows and columns, not their product");
        assert_eq!(
            grid[0], cage["rows"],
            "the grid agrees with the cage's rows"
        );
        assert_eq!(
            grid[1], cage["columns"],
            "and with the cage's columns — otherwise it is stale"
        );
    }
    assert!(
        on_a_cage > 0,
        "the base fixture carries a deformation binding on its cage, or every \
         criterion about a cage's offsets asserts nothing"
    );
}

/// CAGE-6 — a stored grid disagreeing with its cage is **stale**, not malformed,
/// even where the **product** is preserved.
///
/// Stale is a state: it loads, renders as absent and saves unchanged. **Wrong
/// build:** compares counts, so three by four to four by three passes validation
/// while every offset has re-attached to a different point, and the damage shows
/// only when the parameter moves.
#[test]
#[ignore = "needs rigged:cage-regrid — a cage deformation binding whose stored grid \
            is a different factorisation of the same point count, with no operation \
            behind it. See CAGE-6"]
fn cage_6_a_regridded_binding_is_stale_and_saves_unchanged() {
    let source = fixture("rigged:cage-regrid");
    assert!(
        validate_file(&source).is_ok(),
        "a disagreement nobody witnessed is a state, not a failure"
    );
    let loaded = load(&source).expect("it loads");
    assert!(
        !loaded.report.stale_bindings.is_empty(),
        "and is reported to the rigger as stale"
    );

    let before = puppet_json(&source);
    let dir = scratch("cage-6-regrid");
    let written = dir.join("regrid.rigel2d");
    save(&loaded.puppet, &written).expect("a stale binding saves");
    assert_eq!(
        before["bindings"],
        puppet_json(&written)["bindings"],
        "a stale binding's stored offsets are unchanged: there was no pair of grids \
         to interpolate between, so inventing one would be a guess about a file a \
         stranger wrote"
    );
}

/// CAGE-6, the other half — a cage binding whose value count disagrees with its
/// **own** stored grid is **malformed**, not stale.
///
/// A file contradicting itself is not a rig whose subject moved.
#[test]
#[ignore = "needs rigged:cage-binding-count — a cage deformation binding whose value \
            count disagrees with its own stored grid. See CAGE-6"]
fn cage_6_a_binding_disagreeing_with_its_own_grid_is_malformed() {
    let rule = the_rule_named("rigged:cage-binding-count");
    assert!(!rule.is_empty(), "refused naming one rule: {rule}");
    assert!(
        validate_file(&fixture("rigged:cage-binding-count")).is_err(),
        "standalone as well as through the loader"
    );
}

/// CAGE-8, the stored half — a cage binding's value count is one per **grid
/// point**, and nothing about it is derived from the tree.
///
/// **Wrong build:** indexes offsets by position in a concatenation derived from
/// the tree, which is what [I3](../../../../docs/invariants.md) is pointed at.
#[test]
fn cage_8_a_cage_bindings_values_are_one_per_grid_point() {
    let doc = puppet_json(&fixture("rigged"));
    let cage = json_node_carrying(&doc, "rows");
    let cage_id = id_of(&cage);
    let points = cage["rows"].as_u64().expect("rows") * cage["columns"].as_u64().expect("columns");

    let bindings: Vec<Value> = bindings_of_kind(&doc, DEFORMATION)
        .into_iter()
        .filter(|binding| binding["target"].as_u64() == Some(cage_id))
        .collect();
    assert!(
        !bindings.is_empty(),
        "the base fixture carries a deformation binding on its cage"
    );
    for binding in &bindings {
        for entry in binding["values"]
            .as_array()
            .expect("one entry per keypoint")
        {
            assert_eq!(
                entry.as_array().expect("one offset per point").len() as u64,
                points,
                "a cage binding stores one offset per grid point, and the cage has \
                 {points} of them"
            );
        }
    }
}

/// CAGE-8, the half that catches a tree-derived index — **reordering a cage's
/// children changes no offset**.
///
/// Sibling order is draw order, which is the one thing order is allowed to
/// decide. **Wrong build:** reordering two children silently re-permutes every
/// offset onto the wrong vertex.
#[test]
fn cage_8_reordering_a_cages_children_re_permutes_nothing() {
    let subject = load(&fixture("rigged:deep")).expect("it loads").puppet;

    let dir = scratch("cage-8-reorder");
    let stood = dir.join("stood.rigel2d");
    save(&subject, &stood).expect("it saves");

    // Two leaves sharing a parent, so the swap is a draw-order change and
    // nothing else.
    let doc = puppet_json(&stood);
    let nodes = doc["nodes"].as_array().expect("a nodes array");
    let has_children = |id: u64| nodes.iter().any(|n| n["parent"].as_u64() == Some(id));
    let leaves: Vec<(u64, u64)> = nodes
        .iter()
        .filter(|n| !has_children(id_of(n)))
        .map(|n| (n["parent"].as_u64().unwrap_or_default(), id_of(n)))
        .collect();
    let (parent, first) = leaves
        .iter()
        .find(|(parent, id)| {
            leaves
                .iter()
                .any(|(other, second)| other == parent && second != id)
        })
        .copied()
        .expect("two leaves sharing a parent");
    let second = leaves
        .iter()
        .find(|(other, id)| *other == parent && *id != first)
        .map(|(_, id)| *id)
        .expect("the second leaf");

    let mut reordered = subject.clone();
    let at_first = reordered
        .nodes
        .iter()
        .position(|n| n.id.0 == first)
        .expect("the first leaf");
    let at_second = reordered
        .nodes
        .iter()
        .position(|n| n.id.0 == second)
        .expect("the second leaf");
    reordered.nodes.swap(at_first, at_second);

    let swapped = dir.join("swapped.rigel2d");
    save(&reordered, &swapped).expect("reordering siblings is an ordinary edit");

    assert_ne!(
        bytes(&stood),
        bytes(&swapped),
        "the reorder reached the file, or this asserts nothing"
    );
    assert_eq!(
        puppet_json(&stood)["bindings"],
        puppet_json(&swapped)["bindings"],
        "no offset re-attached to a different point when draw order changed"
    );
}

// ---------------------------------------------------------------------------
// C. A chain deformer is parameterised by arc length
// ---------------------------------------------------------------------------

/// CHN-1 — **joint order is the polyline** and is never sorted by identifier.
///
/// The canonical form sorts every other stored collection by identifier; sorting
/// this one would rewire the chain into a different shape while every value in
/// the file stayed the same, which is a corruption no value comparison finds.
///
/// The fixture must carry a chain whose authored order differs from its
/// identifier order, or a build that sorted `joints` would be indistinguishable
/// from one that did not.
///
/// **The declaration half is not here.** `CHN-1` also asks that the canonical
/// ordering check exempt `joints` *by declaration rather than by omission*, so
/// that a collection added later cannot inherit the exemption. Nothing in the
/// public surface exposes that declaration, so there is nothing to assert
/// against; reported as a gap.
#[test]
fn chn_1_joints_are_stored_in_authored_order_and_never_sorted() {
    let source = fixture("rigged");
    let before = puppet_json(&source);
    let chain = json_node_carrying(&before, "joints");
    let chain_id = id_of(&chain);

    let ids: Vec<u64> = chain["joints"]
        .as_array()
        .expect("an ordered array")
        .iter()
        .map(id_of)
        .collect();
    assert!(ids.len() >= 2, "a chain carries at least two joints");
    assert!(
        ids.windows(2).any(|pair| pair[0] > pair[1]),
        "the fixture's authored joint order must differ from its identifier order \
         ({ids:?}), or a build that sorted `joints` would pass this unchanged"
    );

    let subject = load(&source).expect("it loads").puppet;
    let dir = scratch("chn-1");
    let written = dir.join("joints.rigel2d");
    save(&subject, &written).expect("it saves");

    assert_eq!(
        json_node(&puppet_json(&written), chain_id)["joints"],
        chain["joints"],
        "the order is the polyline and survives a canonical save"
    );
}

/// CHN-1, the insertion half — a joint inserted mid-chain stays mid-chain.
///
/// A rigger inserting a joint mid-chain would otherwise find the rig bend
/// somewhere else on the next save.
#[test]
#[ignore = "needs rigged:chain-insert — rigged with a joint inserted mid-chain, \
            carrying the highest identifier in that chain so a sort would move it \
            to the end. See CHN-1"]
fn chn_1_a_joint_inserted_mid_chain_keeps_its_place() {
    let source = fixture("rigged:chain-insert");
    let before = puppet_json(&source);
    let chain = json_node_carrying(&before, "joints");
    let ids: Vec<u64> = chain["joints"]
        .as_array()
        .expect("an ordered array")
        .iter()
        .map(id_of)
        .collect();
    let newest = ids.iter().copied().max().expect("a joint");
    let at = ids.iter().position(|id| *id == newest).expect("its place");
    assert!(
        at > 0 && at + 1 < ids.len(),
        "the inserted joint sits mid-chain ({ids:?}), or a sort would leave it where \
         it is and this asserts nothing"
    );

    let subject = load(&source).expect("it loads").puppet;
    let dir = scratch("chn-1-insert");
    let written = dir.join("inserted.rigel2d");
    save(&subject, &written).expect("it saves");
    assert_eq!(
        json_node(&puppet_json(&written), id_of(&chain))["joints"],
        chain["joints"],
        "the order survives save and reload"
    );
}

/// A chain deformer's stored shape, and CHN-7's negative — **no thickness,
/// radius or threshold**.
///
/// A joint carries an identifier and a rest position and nothing else: a joint's
/// length is the rest length of the link that leaves it, so the last joint has
/// none and **nothing stores a length**. A chain influences everything beneath
/// it with no threshold, so there is no knob whose effect nobody can predict.
#[test]
fn a_chain_deformer_stores_its_joints_and_nothing_else() {
    let doc = puppet_json(&fixture("rigged"));
    let chain = json_node_carrying(&doc, "joints");

    assert_keys_within(&chain, &[NODE_KEYS, CHAIN_KEYS], "a chain deformer");

    let joints = chain["joints"].as_array().expect("an ordered array");
    assert!(joints.len() >= 2, "a chain carries at least two joints");
    let identities: BTreeSet<u64> = joints.iter().map(id_of).collect();
    assert_eq!(
        identities.len(),
        joints.len(),
        "each joint is an entity with its own identifier, which is what a binding \
         names it by"
    );
    for joint in joints {
        assert_keys_within(joint, &[JOINT_KEYS], "a joint");
        let position = joint["position"]
            .as_array()
            .expect("a rest position in the chain's own node space");
        assert_eq!(position.len(), 2);
        for coordinate in position {
            assert!(
                coordinate.as_f64().expect("a number").is_finite(),
                "every joint position is finite"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// D. A parameter drives one joint's angle, and optionally its length
// ---------------------------------------------------------------------------

/// JNT-1 — a `joint` binding targets **one joint** and names it by identifier.
///
/// Several driven joints on one chain are several bindings. A binding over a
/// whole chain would carry a value per joint per keypoint and could match them to
/// joints only by position in a list, which is a stored reference by position and
/// is what [I3](../../../../docs/invariants.md) forbids.
///
/// **The rename clause cannot be asserted:** `JNT-1` asks that renaming joints
/// leave every joint binding resolving to the same joint, and a joint carries no
/// name in the stored form. What a file can carry instead is the position test:
/// the driven joint's identifier differs from its index in `joints`, so a build
/// resolving by position reaches a different joint.
#[test]
fn jnt_1_a_joint_binding_names_one_joint_by_identifier() {
    let doc = puppet_json(&fixture("rigged"));
    let chain = json_node_carrying(&doc, "joints");
    let joints: Vec<u64> = chain["joints"]
        .as_array()
        .expect("an ordered array")
        .iter()
        .map(id_of)
        .collect();

    let bindings = bindings_of_kind(&doc, JOINT);
    assert!(
        !bindings.is_empty(),
        "the base fixture carries a joint binding driving one of its joints"
    );

    let mut targets = BTreeSet::new();
    for binding in &bindings {
        assert_keys_within(binding, &[BINDING_KEYS], "a joint binding");
        assert!(
            binding.get("grid").is_none(),
            "`grid` belongs to a cage deformation binding and to nothing else"
        );
        let target = binding["target"].as_u64().expect("a target");
        let at = joints
            .iter()
            .position(|joint| *joint == target)
            .unwrap_or_else(|| panic!("a joint binding names a joint of this puppet"));
        assert_ne!(
            target, at as u64,
            "the joint this binding drives sits at index {at} and carries identifier \
             {target}; a build resolving by position would reach the same joint and \
             I3 would be untested"
        );
        assert!(
            targets.insert(target),
            "one binding targets one thing: two bindings name joint {target}"
        );
    }
}

/// JNT-3 — length is drivable, *not driven* is the default, and there is
/// **exactly one stored form**.
///
/// It is drivable when a binding drives it. A flag beside the binding would
/// admit two states that contradict each other and a rig that is marked drivable
/// and is not.
#[test]
fn jnt_3_length_is_drivable_with_exactly_one_stored_form() {
    let source = fixture("rigged");
    let doc = puppet_json(&source);
    let bindings = bindings_of_kind(&doc, JOINT);
    assert!(
        !bindings.is_empty(),
        "the base fixture carries a joint binding"
    );

    let drives_length = |binding: &Value| {
        binding["values"]
            .as_array()
            .expect("one entry per keypoint")
            .iter()
            .any(|entry| entry.get("length").is_some())
    };
    assert!(
        bindings.iter().any(drives_length),
        "the base fixture carries a joint whose length a binding drives"
    );
    assert!(
        bindings.iter().any(|binding| !drives_length(binding)),
        "and a joint binding that drives an angle alone"
    );

    for binding in &bindings {
        for entry in binding["values"]
            .as_array()
            .expect("one entry per keypoint")
        {
            assert_keys_within(entry, &[JOINT_VALUE_KEYS], "a joint binding's value");
            assert!(
                entry.get("angle").is_some(),
                "an angle composes by addition, so a contribution that changes \
                 nothing is `0` and is written rather than absent"
            );
            if let Some(length) = entry.get("length") {
                let scale = length.as_f64().expect("a scale on the rest length");
                assert!(
                    scale.is_finite() && scale > 0.0,
                    "a length is a finite, strictly positive scale: {scale}"
                );
            }
        }
    }

    // No stored flag for drivability, anywhere the question could be asked.
    let chain = json_node_carrying(&doc, "joints");
    let mut found = Vec::new();
    banned_keys(&chain, DRIVABILITY_FLAG_KEYS, "chain", &mut found);
    for binding in &bindings {
        banned_keys(binding, DRIVABILITY_FLAG_KEYS, "binding", &mut found);
    }
    assert!(
        found.is_empty(),
        "a stored flag for drivability admits two states that contradict each \
         other: {found:?}"
    );

    // And it round-trips.
    let subject = load(&source).expect("it loads").puppet;
    let dir = scratch("jnt-3");
    let written = dir.join("joints.rigel2d");
    save(&subject, &written).expect("it saves");
    assert_eq!(
        bindings_of_kind(&puppet_json(&written), JOINT),
        bindings,
        "both round-trip"
    );
}

/// JNT-4 — a length is a **finite, strictly positive** scale on the rest length.
///
/// A negative scale reverses a link, which nothing wants and which the symmetry
/// rules would then have to answer for; a zero collapses it. Each defect is
/// refused by **one** rule, and the strictly-positive rule is not the finiteness
/// rule wearing a different hat — asserted by the two naming a rule that
/// `rigged:positive-infinity` does not.
#[test]
#[ignore = "needs rigged:joint-length-zero, rigged:joint-length-negative, \
            rigged:joint-length-infinite and rigged:joint-length-nan — rigged with \
            exactly one stored length scale replaced. See JNT-4"]
fn jnt_4_a_length_scale_is_finite_and_strictly_positive() {
    let positive: BTreeSet<String> = ["rigged:joint-length-zero", "rigged:joint-length-negative"]
        .into_iter()
        .map(the_rule_named)
        .collect();
    assert_eq!(
        positive.len(),
        1,
        "a zero and a negative scale break one rule: {positive:?}"
    );
    let finiteness = the_rule_named("rigged:positive-infinity");
    assert!(
        !positive.contains(&finiteness),
        "the strictly-positive rule must be its own: a product approaching zero \
         collapses a link without ever being non-finite"
    );

    for name in ["rigged:joint-length-infinite", "rigged:joint-length-nan"] {
        assert!(
            load(&fixture(name)).is_err(),
            "{name} must be refused, never clamped"
        );
        assert!(
            validate_file(&fixture(name)).is_err(),
            "{name}: standalone as well as through the loader"
        );
    }
}

/// JNT-9 — a length binding on a chain's **last joint** is invalid, not inert.
///
/// The last joint has no link leaving it, so a length binding on it scales
/// nothing. **Wrong build:** accepts it and ignores it, so the file means less
/// than it appears to and the rigger's length never takes effect with nothing
/// saying why. A third-party writer will produce this file.
#[test]
#[ignore = "needs rigged:last-joint-length — a length binding targeting a chain's \
            last joint, every other value of rigged unchanged. See JNT-9"]
fn jnt_9_a_length_binding_on_the_last_joint_is_refused() {
    let rule = the_rule_named("rigged:last-joint-length");
    assert!(!rule.is_empty(), "refused naming one rule: {rule}");
    assert!(
        validate_file(&fixture("rigged:last-joint-length")).is_err(),
        "standalone as well as through the loader"
    );

    // And it is the *last* joint that is refused: an angle binding on the same
    // joint is legal, so the rule is about the length and not about the joint.
    let doc = puppet_json(&fixture("rigged:last-joint-length"));
    let chain = json_node_carrying(&doc, "joints");
    let joints: Vec<u64> = chain["joints"]
        .as_array()
        .expect("an ordered array")
        .iter()
        .map(id_of)
        .collect();
    let last = *joints.last().expect("a last joint");
    assert!(
        bindings_of_kind(&doc, JOINT)
            .iter()
            .any(|binding| binding["target"].as_u64() == Some(last)),
        "the fixture's defect is on the last joint"
    );
}

/// JNT-6, the stored negative — **nothing binds a channel or a physics node to a
/// joint**.
///
/// Tracking data reaches a joint through a parameter and by no other route: a
/// channel mapping feeds a parameter and a parameter drives the joint, so
/// `docs/vocabulary.md`'s rule that a channel binds only to a parameter is
/// untouched. **Wrong build:** a second path from a channel or a physics node to
/// a joint, which is a mechanism the model deliberately does not need.
#[test]
fn jnt_6_no_channel_mapping_and_no_physics_node_names_a_joint() {
    let doc = puppet_json(&fixture("rigged"));
    let joints: BTreeSet<u64> = nodes_carrying(&doc, "joints")
        .iter()
        .flat_map(|chain| {
            chain["joints"]
                .as_array()
                .expect("an ordered array")
                .iter()
                .map(id_of)
                .collect::<Vec<u64>>()
        })
        .collect();
    assert!(!joints.is_empty(), "the base fixture carries joints");

    for mapping in doc["channel_mappings"]
        .as_array()
        .expect("a channel_mappings array")
    {
        let fed = mapping["parameter"]
            .as_u64()
            .expect("a mapping names the parameter it feeds");
        assert!(
            !joints.contains(&fed),
            "a channel mapping names joint {fed}: a channel binds to a parameter"
        );
    }

    for node in nodes_of_kind(&doc, PHYSICS) {
        if let Some(output) = node["output"].as_u64() {
            assert!(
                !joints.contains(&output),
                "a physics node drives joint {output} directly: it drives the \
                 parameter it already may, and the parameter drives the joint"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// E. Influence is derived and never stored
// ---------------------------------------------------------------------------

/// INF-1 — **nothing per-point is in the file**, in any fixture.
///
/// No deformer and no binding carries a per-point weight, a cell index or an
/// arc-length value. **Wrong build:** caches the derivation into the file, after
/// which a stored weight can disagree with the geometry it applies to, which is
/// the state this model exists to make unreachable.
///
/// Extension data is skipped: it is marked, namespaced and preserved untouched,
/// and what an extension calls its own fields is not this project's to judge.
#[test]
fn inf_1_nothing_per_point_is_in_the_file() {
    let mut scanned = 0;
    for name in our_own_fixtures() {
        let doc = puppet_json(&fixture(&name));
        let mut found = Vec::new();
        banned_keys(&doc, INFLUENCE_KEYS, "", &mut found);
        assert!(
            found.is_empty(),
            "{name} stores derived per-point data at {found:?}. Influence is derived \
             from rest geometry at install and is never stored"
        );
        scanned += 1;
    }
    assert!(scanned > 0, "the corpus carries fixtures to walk");
}

/// INF-1, the second half — a deformer's stored form **does not grow with the
/// points beneath it**.
///
/// More art beneath the cage, no new entity, and the cage's stored object comes
/// back byte for byte. A deformer's stored size and its undo-step size do not
/// grow with the points beneath it, which is the whole of *nothing to carry in
/// the file*.
#[test]
fn inf_1_a_deformers_stored_form_does_not_grow_with_what_is_beneath_it() {
    let source = fixture("rigged");
    let before = puppet_json(&source);
    let cage = json_node_carrying(&before, "rows");
    let cage_id = id_of(&cage);

    let moved = before["nodes"]
        .as_array()
        .expect("a nodes array")
        .iter()
        .find(|node| {
            node["kind"].as_str() == Some(PART)
                && node["parent"].as_u64() != Some(cage_id)
                && !is_descendant_of(&before, id_of(node), cage_id)
        })
        .map(id_of)
        .expect("a part that does not already sit beneath the cage");

    let mut subject = load(&source).expect("it loads").puppet;
    subject
        .nodes
        .iter_mut()
        .find(|node| node.id.0 == moved)
        .expect("that part")
        .parent = Id(cage_id);

    let dir = scratch("inf-1-growth");
    let written = dir.join("denser.rigel2d");
    save(&subject, &written).expect("art beneath a cage is an ordinary puppet");

    let after = puppet_json(&written);
    assert!(
        is_descendant_of(&after, moved, cage_id),
        "the reparent reached the file, or this asserts nothing"
    );
    assert_eq!(
        json_node(&after, cage_id),
        cage,
        "the cage's stored form grew with the points beneath it"
    );
    let grid_bindings = |doc: &Value| -> Vec<Value> {
        bindings_of_kind(doc, DEFORMATION)
            .into_iter()
            .filter(|binding| binding["target"].as_u64() == Some(cage_id))
            .collect()
    };
    assert_eq!(
        grid_bindings(&after),
        grid_bindings(&before),
        "and neither did its bindings"
    );
}

// ---------------------------------------------------------------------------
// G. Work is bounded before any of it runs
// ---------------------------------------------------------------------------

/// WORK-1 — the install bound is a closed-form function of stored counts,
/// checked **before any derivation runs**.
///
/// A file can be inside every memory limit and still take minutes to install, and
/// a load that never finishes is neither a load that failed nor one that
/// succeeded — so [I4](../../../../docs/invariants.md) does not bite and nothing
/// reports a failure either.
///
/// *Refused by this limit and not a neighbour* is asserted differentially: the
/// just-under fixture loads, so every other limit is cleared, and the just-over
/// one is refused as a limit. The influence-derivation counter half is S4c's.
#[test]
#[ignore = "needs install-work-worst-case and install-work-worst-case:over — \
            deformers nested to the declared cap with every vertex beneath all of \
            them, inside every memory limit, and a variant one past the \
            install-work limit. See WORK-1"]
fn work_1_the_install_bound_is_checked_before_any_derivation_runs() {
    load(&fixture("install-work-worst-case"))
        .expect("inside the bound and inside every memory limit, it loads");

    let rejection = load(&fixture("install-work-worst-case:over"))
        .expect_err("one past the install-work bound is a clean load rejection");
    match rejection {
        Rejection::LimitExceeded {
            limit, declared, ..
        } => assert_eq!(
            Some(declared),
            declared_limit(limit),
            "the figure reported is the one declared in the one place"
        ),
        other => panic!("refused as {other:?} rather than as a limit"),
    }
}

/// WORK-7, the one quantity already declared — **joints per chain** has a fixture
/// just over its limit, refused by that limit and not by a neighbour.
///
/// The remaining five quantities `WORK-7` is table-driven over — a cage's rows,
/// its columns, **their product**, deformer nesting depth and the puppet-wide
/// aggregate of stored deformer binding values — have no `LimitKind` yet, and the
/// criteria name quantities rather than kinds, so there is nothing an
/// implementation-blind test can name. Reported as a gap.
#[test]
#[ignore = "needs rigged:joints-over-limit — a chain one joint past \
            ChainJointCount, clearing every neighbouring limit. See WORK-7, and \
            the ChainJointCount row of limits_completeness.rs OWED"]
fn work_7_joints_per_chain_has_a_fixture_just_over_its_limit() {
    let figure = declared_limit(LimitKind::ChainJointCount).expect("a declared figure");
    match load(&fixture("rigged:joints-over-limit")).expect_err("one joint over is refused") {
        Rejection::LimitExceeded {
            limit, declared, ..
        } => {
            assert_eq!(
                limit,
                LimitKind::ChainJointCount,
                "refused by {} instead, so the fixture tests the wrong rule",
                limit.as_str()
            );
            assert_eq!(declared, figure, "and reports the figure declared");
        }
        other => panic!("refused as {other:?} rather than as a limit"),
    }
}

// ---------------------------------------------------------------------------
// L. A deformer kind this build does not recognise
// ---------------------------------------------------------------------------

/// UNK-1, the stored half — a puppet carrying an unrecognised **deformer node
/// kind** loads, with the subtree beneath it present.
///
/// *Its subtree draws at rest, undeformed* is S4c's. What the file owns is that
/// nothing is dropped: on a stream, hair that is present but stiff beats hair
/// that is missing.
#[test]
#[ignore = "needs rigged:future-minor-deformer-kind — rigged:future-minor's shape \
            with an unknown deformer node kind inside a recognised cage, carrying a \
            part, a composite and a physics node of its own. See UNK-1 and UNK-5"]
fn unk_1_an_unrecognised_deformer_kind_loads_with_its_subtree_intact() {
    let path = fixture("rigged:future-minor-deformer-kind");
    assert!(
        validate_file(&path).is_ok(),
        "a later version licenses a kind this build has never heard of"
    );
    let loaded = load(&path).expect("and the loader opens it");
    assert!(
        loaded.report.version_gap.is_some(),
        "the version gap is what licenses it"
    );

    let doc = puppet_json(&path);
    let known: BTreeSet<&str> = ["part", "cage", "chain_deformer", "composite", "physics"]
        .into_iter()
        .collect();
    let unknown = doc["nodes"]
        .as_array()
        .expect("a nodes array")
        .iter()
        .find(|node| !known.contains(node["kind"].as_str().expect("a kind")))
        .cloned()
        .expect("the fixture carries a kind this build does not know");
    let beneath: Vec<u64> = doc["nodes"]
        .as_array()
        .expect("a nodes array")
        .iter()
        .filter(|node| is_descendant_of(&doc, id_of(node), id_of(&unknown)))
        .map(id_of)
        .collect();
    assert!(!beneath.is_empty(), "with nodes beneath it");
}

/// UNK-2 — the warning on open **names the kind and what sits beneath it**.
///
/// **Wrong build:** a generic *this file is newer* warning, which does not tell
/// the streamer which part of the rig is inert.
#[test]
#[ignore = "needs rigged:future-minor-deformer-kind — see UNK-2"]
fn unk_2_the_warning_names_the_unrecognised_kind_and_what_is_beneath_it() {
    let path = fixture("rigged:future-minor-deformer-kind");
    let loaded = load(&path).expect("it opens");
    let doc = puppet_json(&path);
    let known: BTreeSet<&str> = ["part", "cage", "chain_deformer", "composite", "physics"]
        .into_iter()
        .collect();
    let unknown = doc["nodes"]
        .as_array()
        .expect("a nodes array")
        .iter()
        .find(|node| !known.contains(node["kind"].as_str().expect("a kind")))
        .cloned()
        .expect("an unrecognised kind");
    let kind = unknown["kind"].as_str().expect("a kind");

    let said = loaded.report.warnings.join("\n");
    assert!(
        said.contains(kind),
        "the warning names the unrecognised kind: {said:?}"
    );
    for beneath in doc["nodes"]
        .as_array()
        .expect("a nodes array")
        .iter()
        .filter(|node| is_descendant_of(&doc, id_of(node), id_of(&unknown)))
    {
        let id = id_of(beneath).to_string();
        assert!(
            said.contains(&id),
            "and enumerates the nodes beneath it, by identifier: {id} is missing \
             from {said:?}"
        );
    }
}

/// UNK-3 — the unrecognised data **round-trips untouched**, byte-identically
/// through load and save.
#[test]
#[ignore = "needs rigged:future-minor-deformer-kind — see UNK-3"]
fn unk_3_unrecognised_deformer_data_round_trips_byte_identically() {
    let source = fixture("rigged:future-minor-deformer-kind");
    let arrived = puppet_json(&source);
    let subject = load(&source).expect("it opens").puppet;

    let dir = scratch("unk-3");
    let first = dir.join("first.rigel2d");
    let second = dir.join("second.rigel2d");
    save(&subject, &first).expect("it saves");
    save(&load(&first).expect("what we wrote loads").puppet, &second).expect("and saves again");

    let known: BTreeSet<&str> = ["part", "cage", "chain_deformer", "composite", "physics"]
        .into_iter()
        .collect();
    let unknown_nodes = |doc: &Value| -> Vec<Value> {
        doc["nodes"]
            .as_array()
            .expect("a nodes array")
            .iter()
            .filter(|node| !known.contains(node["kind"].as_str().expect("a kind")))
            .cloned()
            .collect()
    };
    assert!(
        !unknown_nodes(&arrived).is_empty(),
        "the fixture carries unrecognised material, or this asserts nothing"
    );
    assert_eq!(
        unknown_nodes(&arrived),
        unknown_nodes(&puppet_json(&first)),
        "the contents come back as they arrived"
    );
    assert_eq!(
        bytes(&first),
        bytes(&second),
        "and carrying them does not make the file churn"
    );
}

/// UNK-4, the stored half — an unrecognised **binding kind** round-trips, and
/// nothing is substituted for it.
///
/// *Contributes nothing, with no default and no guess* is S4c's. What the file
/// owns is that the binding is still there, unchanged, and that no known kind
/// has been written in its place.
#[test]
#[ignore = "needs rigged:future-minor-binding-kind — a later-version file carrying \
            an unknown binding kind on a recognised deformer. See UNK-4"]
fn unk_4_an_unrecognised_binding_kind_round_trips_and_nothing_is_substituted() {
    let source = fixture("rigged:future-minor-binding-kind");
    let arrived = puppet_json(&source);
    let known: BTreeSet<&str> = ["transform", "deformation", "joint"].into_iter().collect();
    let unfamiliar = |doc: &Value| -> Vec<Value> {
        doc["bindings"]
            .as_array()
            .expect("a bindings array")
            .iter()
            .filter(|binding| !known.contains(binding["kind"].as_str().expect("a kind")))
            .cloned()
            .collect()
    };
    assert!(
        !unfamiliar(&arrived).is_empty(),
        "the fixture carries a binding kind this build does not know"
    );

    let subject = load(&source).expect("a later version licenses it").puppet;
    let dir = scratch("unk-4");
    let written = dir.join("binding.rigel2d");
    save(&subject, &written).expect("it saves");
    let saved = puppet_json(&written);
    assert_eq!(
        unfamiliar(&arrived),
        unfamiliar(&saved),
        "the unrecognised binding comes back as it arrived"
    );
    assert_eq!(
        bindings_of_kind(&arrived, DEFORMATION).len(),
        bindings_of_kind(&saved, DEFORMATION).len(),
        "and nothing was substituted for it — guessing the nearest known kind \
         silently moves geometry by a rule the file never asked for"
    );
}

/// UNK-5 — an **unrecognised node kind may contain any kind**.
///
/// Refusing its children would make the subtree unloadable and contradict *draws
/// at rest*: the rule exists so that hair is stiff rather than missing, and a
/// build refusing the subtree has deleted the hair instead.
///
/// **The declaration half is not here.** `UNK-5` also asks that the containment
/// table declare this answer for the unknown-kind case rather than leave it to a
/// default, and the public surface's containment declaration is total over the
/// kinds the format defines, with no inhabitant for a kind it does not. Reported
/// as a gap.
#[test]
#[ignore = "needs rigged:future-minor-deformer-kind, carrying a part, a composite \
            and a physics node beneath the unknown kind. See UNK-5"]
fn unk_5_an_unrecognised_node_kind_may_contain_any_kind() {
    let path = fixture("rigged:future-minor-deformer-kind");
    assert!(validate_file(&path).is_ok(), "the file validates");
    let subject = load(&path).expect("and loads").puppet;

    let doc = puppet_json(&path);
    let known: BTreeSet<&str> = ["part", "cage", "chain_deformer", "composite", "physics"]
        .into_iter()
        .collect();
    let unknown = doc["nodes"]
        .as_array()
        .expect("a nodes array")
        .iter()
        .find(|node| !known.contains(node["kind"].as_str().expect("a kind")))
        .cloned()
        .expect("an unrecognised kind");
    let children: BTreeSet<&str> = doc["nodes"]
        .as_array()
        .expect("a nodes array")
        .iter()
        .filter(|node| node["parent"].as_u64() == Some(id_of(&unknown)))
        .map(|node| node["kind"].as_str().expect("a kind"))
        .collect();
    for kind in ["part", "composite", "physics"] {
        assert!(
            children.contains(kind),
            "the fixture tests *any kind* rather than *a part*: {kind} is missing"
        );
    }

    let dir = scratch("unk-5");
    let written = dir.join("any-kind.rigel2d");
    save(&subject, &written).expect("and it saves");
    assert_eq!(
        puppet_json(&written)["nodes"],
        doc["nodes"],
        "each round-trips"
    );
}
