//! Unit tests over the corpus the builder produces.
//!
//! The expensive half of this task is checking a long, dense catalogue row item
//! by item, and checking a rule — one defect per fixture, the current version
//! unless the name says otherwise — across seventy-odd files. Both are done
//! here rather than by reading, because both are exactly the kind of thing a
//! reader skips.

use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::fixtures::{self, Expect, Fixture};
use crate::puppet::{self, *};

/// Fixtures whose defect is in the archive container, so a zip reader is
/// entitled to refuse them before any entry is reached.
const MALFORMED_CONTAINER: &[&str] = &[
    "rigged:decompression-bomb",
    "rigged:entry-name-overlong",
    "rigged:duplicate-entry-names",
    "rigged:overlapping-local-header-data",
];

/// Fixtures that are valid puppets in a container the canonical writer would
/// not have produced. They carry every entry the format defines, so the
/// structural assertions still apply; the canonical-archive ones do not,
/// because the point of the fixture is that a reader accepts a container
/// ordinary tooling wrote.
const NONCANONICAL_CONTAINER: &[&str] = &[
    "rigged:directory-marker",
    "rigged:directory-marker-deflated",
    "rigged:directory-marker-undefined",
    "rigged:directory-marker-not-empty",
];

/// Fixtures whose name says they declare something other than the current
/// version.
fn declares_another_version(name: &str) -> bool {
    name.contains("future-minor")
        || name.contains("old-version")
        || name.contains("breaking-version")
        || name.contains("superseded")
        || names_a_version(name)
}

/// Whether a fixture name **ends in a version number** — `rigged:single-mask-3.1`.
///
/// The catalogue's rule is *unless its name says otherwise*, and naming the
/// version outright is the plainest way a name can say it. Read rather than
/// listed, so a fixture for an earlier minor added later is covered on arrival.
fn names_a_version(name: &str) -> bool {
    let Some(last) = name.rsplit('-').next() else {
        return false;
    };
    let mut halves = last.split('.');
    let (Some(major), Some(minor), None) = (halves.next(), halves.next(), halves.next()) else {
        return false;
    };
    !major.is_empty()
        && !minor.is_empty()
        && major.bytes().all(|b| b.is_ascii_digit())
        && minor.bytes().all(|b| b.is_ascii_digit())
}

/// The corpus, built once for the whole test binary. Building it is not cheap —
/// the decompression bomb alone deflates a quarter of a gigabyte — and every
/// test below wants the same copy.
fn corpus() -> &'static [Fixture] {
    static CORPUS: OnceLock<Vec<Fixture>> = OnceLock::new();
    CORPUS.get_or_init(fixtures::all)
}

fn entry(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).ok()?;
    let mut file = archive.by_name(name).ok()?;
    let mut out = Vec::new();
    file.read_to_end(&mut out).ok()?;
    Some(out)
}

fn puppet_json(bytes: &[u8]) -> Option<Value> {
    serde_json::from_slice(&entry(bytes, "puppet.json")?).ok()
}

fn fixture(name: &str) -> &'static Fixture {
    corpus()
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no fixture {name}"))
}

/// The parsed `puppet.json` of a named fixture.
fn parsed(name: &str) -> Value {
    puppet_json(&fixture(name).bytes).expect("fixture carries a parseable puppet.json")
}

fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("no `{key}` collection"))
        .as_slice()
}

fn node_by_id(puppet: &Value, id: u64) -> &Value {
    array(puppet, "nodes")
        .iter()
        .find(|n| n.get("id").and_then(Value::as_u64) == Some(id))
        .unwrap_or_else(|| panic!("no node {id}"))
}

#[test]
fn names_and_files_are_unique() {
    let corpus = corpus();
    let names: BTreeSet<_> = corpus.iter().map(|f| f.name.clone()).collect();
    let files: BTreeSet<_> = corpus.iter().map(|f| f.file.clone()).collect();
    assert_eq!(names.len(), corpus.len(), "fixture names collide");
    assert_eq!(files.len(), corpus.len(), "fixture file names collide");
}

#[test]
fn file_names_are_portable() {
    // The push gates check the tree out on Windows, where `:` cannot appear in
    // a path. Catching it here is cheaper than a red matrix job.
    for fixture in corpus() {
        assert!(
            !fixture.file.contains(':'),
            "{} is not a legal Windows path",
            fixture.file
        );
    }
}

#[test]
fn the_builder_is_deterministic() {
    let first = corpus();
    let second = fixtures::all();
    assert_eq!(first.len(), second.len());
    for (a, b) in first.iter().zip(second.iter()) {
        assert_eq!(a.name, b.name);
        assert_eq!(a.bytes, b.bytes, "{} is not reproducible", a.name);
    }
}

#[test]
fn every_fixture_declares_the_current_version_unless_its_name_says_otherwise() {
    for fixture in corpus() {
        let Some(bytes) = entry(&fixture.bytes, "rigel2d.json") else {
            assert!(
                MALFORMED_CONTAINER.contains(&fixture.name.as_str()),
                "{} has no readable rigel2d.json and is not a container fixture",
                fixture.name
            );
            continue;
        };
        let manifest: Value = serde_json::from_slice(&bytes).expect("manifest parses");
        let version = &manifest["version"];
        if declares_another_version(&fixture.name) {
            assert_ne!(
                (version["major"].as_u64(), version["minor"].as_u64()),
                (Some(VERSION_MAJOR), Some(VERSION_MINOR)),
                "{} is named for another version and declares the current one",
                fixture.name
            );
        } else {
            assert_eq!(
                (version["major"].as_u64(), version["minor"].as_u64()),
                (Some(VERSION_MAJOR), Some(VERSION_MINOR)),
                "{} must declare the current version",
                fixture.name
            );
        }
    }
}

#[test]
fn the_manifest_carries_the_version_and_nothing_else() {
    let bytes = entry(&fixture("rigged").bytes, "rigel2d.json").expect("rigged has a manifest");
    let manifest: Value = serde_json::from_slice(&bytes).unwrap();
    let keys: Vec<_> = manifest.as_object().unwrap().keys().cloned().collect();
    assert_eq!(keys, vec!["format".to_string(), "version".to_string()]);
}

#[test]
fn every_well_formed_fixture_carries_the_entries_the_format_defines() {
    for fixture in corpus() {
        if MALFORMED_CONTAINER.contains(&fixture.name.as_str()) {
            continue;
        }
        let mut archive = zip::ZipArchive::new(Cursor::new(fixture.bytes.clone()))
            .unwrap_or_else(|error| panic!("{} is not a readable archive: {error}", fixture.name));
        let names: Vec<String> = (0..archive.len())
            .map(|index| archive.by_index(index).unwrap().name().unwrap().to_string())
            .collect();
        assert!(
            names.contains(&"puppet.json".to_string()),
            "{} has no puppet.json",
            fixture.name
        );
        assert!(
            names.contains(&"rigel2d.json".to_string()),
            "{} has no rigel2d.json",
            fixture.name
        );
        assert!(
            names.iter().any(|n| n.starts_with("textures/")),
            "{} has no texture payload",
            fixture.name
        );
        // A non-canonical fixture is exempt from exactly its stated
        // deviation and from nothing else: the entries that are not directory
        // names must still be sorted, and it may carry at most the one
        // directory entry that is the point of the fixture. Exempting the
        // whole assertion would let a second stray entry in unnoticed.
        let directories: Vec<&String> = names.iter().filter(|n| n.ends_with('/')).collect();
        if NONCANONICAL_CONTAINER.contains(&fixture.name.as_str()) {
            assert!(
                directories.len() <= 1,
                "{} carries more than one directory entry: {directories:?}",
                fixture.name
            );
            let mut rest: Vec<&String> = names.iter().filter(|n| !n.ends_with('/')).collect();
            let ordered = rest.clone();
            rest.sort();
            assert_eq!(
                rest, ordered,
                "{}'s non-directory entries are not sorted",
                fixture.name
            );
            continue;
        }
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(sorted, names, "{}'s entries are not sorted", fixture.name);
        assert!(
            directories.is_empty(),
            "{} carries a directory entry",
            fixture.name
        );
    }
}

#[test]
fn rigged_is_canonical_json() {
    // Reparsing into a BTreeMap and reserialising reproduces canonical form:
    // keys sorted, no insignificant whitespace, one number format. If the
    // committed bytes already are that, the two texts are equal.
    for name in ["rigged", "one-part"] {
        let bytes = entry(&fixture(name).bytes, "puppet.json").unwrap();
        let text = String::from_utf8(bytes).expect("puppet.json is UTF-8");
        let value: Value = serde_json::from_str(&text).expect("puppet.json parses");
        assert_eq!(
            serde_json::to_string(&value).unwrap(),
            text,
            "{name} is not canonically serialised"
        );
    }
}

#[test]
fn nothing_but_the_hostile_fixture_carries_a_path_a_url_or_a_command() {
    // docs/invariants.md I1. A fixture that quietly acquired a path-shaped
    // string would make every criterion asserting the hostile case weaker, and
    // nothing else would notice.
    fn strings(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::String(text) => out.push(text.clone()),
            Value::Array(items) => items.iter().for_each(|item| strings(item, out)),
            Value::Object(map) => {
                for (key, item) in map {
                    out.push(key.clone());
                    strings(item, out);
                }
            }
            _ => {}
        }
    }
    for fixture in corpus() {
        if fixture.name == "rigged:ext-hostile" {
            continue;
        }
        let Some(puppet) = puppet_json(&fixture.bytes) else {
            continue;
        };
        let mut found = Vec::new();
        strings(&puppet, &mut found);
        for text in found {
            for shape in ["/", "\\", "://", "$(", "%n"] {
                assert!(
                    !text.contains(shape),
                    "{} carries {text:?}, which is shaped like a path or a command",
                    fixture.name
                );
            }
        }
    }
}

#[test]
fn every_defect_fixture_differs_from_rigged() {
    let rigged = fixture("rigged");
    for fixture in corpus() {
        if fixture.name == "rigged" || fixture.expect != Expect::Rejected {
            continue;
        }
        assert_ne!(
            fixture.bytes, rigged.bytes,
            "{} is byte-identical to rigged and so carries no defect",
            fixture.name
        );
    }
}

/// `rigged` carries everything the catalogue row says it carries.
///
/// The row is one long sentence and it is easy to lose a clause in it, so each
/// clause is a block here with the clause quoted above it.
#[test]
fn rigged_carries_everything_the_catalogue_row_names() {
    let puppet = &parsed("rigged");

    // "A root composite"
    assert_eq!(puppet["root"].as_u64(), Some(N_ROOT));
    assert_eq!(node_by_id(puppet, N_ROOT)["kind"], "composite");
    assert_eq!(node_by_id(puppet, N_ROOT)["parent"].as_u64(), Some(0));

    // "a cage with two part children"
    let cage = node_by_id(puppet, N_BODY);
    assert_eq!(cage["kind"], "cage");
    assert_eq!(cage["rows"].as_u64(), Some(CAGE_ROWS));
    assert_eq!(cage["columns"].as_u64(), Some(CAGE_COLUMNS));
    assert_eq!(cage["extent"], serde_json::json!(CAGE_EXTENT));
    assert!(
        cage.get("mesh").is_none(),
        "a cage holds no mesh and groups nothing"
    );
    for key in ["rest_points", "grid_points", "points", "vertices"] {
        assert!(
            cage.get(key).is_none(),
            "a cage's rest points are regular by construction and are not stored"
        );
    }
    let part_children: Vec<u64> = array(puppet, "nodes")
        .iter()
        .filter(|n| n["parent"].as_u64() == Some(N_BODY) && n["kind"] == "part")
        .map(|n| n["id"].as_u64().unwrap())
        .collect();
    assert_eq!(part_children, vec![N_FACE]);

    // "a third part at root referencing the same texture as one of those two"
    assert_eq!(
        node_by_id(puppet, N_HAIR_BACK)["parent"].as_u64(),
        Some(N_ROOT)
    );
    assert_eq!(
        node_by_id(puppet, N_HAIR_BACK)["texture"],
        node_by_id(puppet, N_HAIR)["texture"]
    );

    // "one part acting as a mask for another", stored as a one-entry array
    assert_eq!(
        node_by_id(puppet, N_HAIR)["masks"],
        json!([{"source": N_FACE_MASK}])
    );
    assert_eq!(node_by_id(puppet, N_FACE_MASK)["kind"], "part");

    // "three textures of distinct dimensions, one of them content surrounded by
    // transparent padding of known extent"
    let textures = array(puppet, "textures");
    assert_eq!(textures.len(), 3);
    let sizes: BTreeSet<String> = textures
        .iter()
        .map(|t| t["authored_size"].to_string())
        .collect();
    assert_eq!(sizes.len(), 3, "texture dimensions are not distinct");
    let padded = textures
        .iter()
        .find(|t| t["id"].as_u64() == Some(T_FACE))
        .unwrap();
    assert_eq!(padded["authored_size"], serde_json::json!([64, 64]));
    assert_eq!(padded["crop"], serde_json::json!([16, 12, 24, 20]));

    // "four parameters — two one-dimensional, one two-dimensional, one with a
    // single keypoint — each declaring its axis range and carrying exactly one
    // neutral keypoint"
    let parameters = array(puppet, "parameters");
    assert_eq!(parameters.len(), 4);
    let dimensions: Vec<usize> = parameters
        .iter()
        .map(|p| p["axes"].as_array().unwrap().len())
        .collect();
    assert_eq!(dimensions.iter().filter(|d| **d == 1).count(), 3);
    assert_eq!(dimensions.iter().filter(|d| **d == 2).count(), 1);
    assert!(
        parameters
            .iter()
            .any(|p| p["keypoints"].as_array().unwrap().len() == 1),
        "no parameter carries a single keypoint"
    );
    for parameter in parameters {
        for axis in parameter["axes"].as_array().unwrap() {
            assert!(axis.get("range").is_some(), "an axis declares no range");
            assert!(
                axis.get("polarity").is_some(),
                "an axis declares no polarity"
            );
        }
        let neutral = parameter["keypoints"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|k| k.get("neutral") == Some(&Value::Bool(true)))
            .count();
        assert_eq!(neutral, 1, "a parameter has {neutral} neutral keypoints");
    }
    // "one bilateral axis and one unipolar" on the two-dimensional one (POL-1)
    let two_dimensional = parameters
        .iter()
        .find(|p| p["axes"].as_array().unwrap().len() == 2)
        .unwrap();
    let polarities: Vec<&str> = two_dimensional["axes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["polarity"].as_str().unwrap())
        .collect();
    assert_eq!(polarities, vec!["bilateral", "unipolar"]);

    // "against one node both a transform binding and a deformation binding"
    let on_face: BTreeSet<&str> = array(puppet, "bindings")
        .iter()
        .filter(|b| b["target"].as_u64() == Some(N_FACE))
        .map(|b| b["kind"].as_str().unwrap())
        .collect();
    assert_eq!(
        on_face,
        ["deformation", "transform"]
            .into_iter()
            .collect::<BTreeSet<_>>()
    );
    // and that deformation's value count matches its mesh, so it is not stale
    let deformation = array(puppet, "bindings")
        .iter()
        .find(|b| b["id"].as_u64() == Some(B_FACE_DEFORMATION))
        .unwrap();
    let vertices = node_by_id(puppet, N_FACE)["mesh"]["vertices"]
        .as_array()
        .unwrap()
        .len();
    for per_keypoint in deformation["values"].as_array().unwrap() {
        assert_eq!(per_keypoint.as_array().unwrap().len(), vertices);
    }
    assert!(deformation.get("stale").is_none());

    // "a deformation binding on the cage carrying its `grid`, so that a cage
    // binding's staleness has a subject"
    let on_cage = array(puppet, "bindings")
        .iter()
        .find(|b| b["id"].as_u64() == Some(B_BODY_DEFORMATION))
        .expect("the cage's deformation binding");
    assert_eq!(on_cage["kind"], "deformation");
    assert_eq!(on_cage["target"].as_u64(), Some(N_BODY));
    // The rows and columns, **not their product**: a re-grid preserving the
    // point count is the case the grid exists for.
    assert_eq!(
        on_cage["grid"],
        serde_json::json!([CAGE_ROWS, CAGE_COLUMNS])
    );
    for per_keypoint in on_cage["values"].as_array().unwrap() {
        assert_eq!(
            per_keypoint.as_array().unwrap().len(),
            CAGE_POINTS,
            "one offset per grid point"
        );
    }
    assert!(on_cage.get("stale").is_none());

    // "a chain deformer node with joints, holding two sibling parts of its own
    // — a strand and its highlight — and with its joints stored in an authored
    // order that differs from their identifier order"
    let chain = node_by_id(puppet, N_CHAIN);
    assert_eq!(chain["kind"], "chain_deformer");
    assert_eq!(chain["parent"].as_u64(), Some(N_BODY));
    assert!(
        chain.get("mesh").is_none() && chain.get("texture").is_none(),
        "a chain deformer draws nothing of its own"
    );
    let joint_ids: Vec<u64> = chain["joints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|j| j["id"].as_u64().unwrap())
        .collect();
    assert_eq!(
        joint_ids,
        vec![CHAIN_JOINT_ROOT, CHAIN_JOINT_MID, CHAIN_JOINT_TIP]
    );
    assert!(
        joint_ids.windows(2).any(|pair| pair[0] > pair[1]),
        "the authored order must differ from the identifier order, or a build \
         that sorted `joints` would pass CHN-1 unchanged: {joint_ids:?}"
    );
    for joint in chain["joints"].as_array().unwrap() {
        assert!(
            joint.get("length").is_none(),
            "nothing stores a joint's length: it is the rest length of the link \
             leaving it"
        );
    }
    let beneath: Vec<u64> = array(puppet, "nodes")
        .iter()
        .filter(|n| n["parent"].as_u64() == Some(N_CHAIN))
        .map(|n| n["id"].as_u64().unwrap())
        .collect();
    assert_eq!(
        beneath,
        vec![N_HAIR, N_HAIR_HIGHLIGHT],
        "a strand and its highlight share one chain"
    );

    // "a part is a leaf and carries no deformer of its own"
    for node in array(puppet, "nodes") {
        if node["kind"] != "part" {
            continue;
        }
        for key in ["chain_deformer", "joints", "rows", "columns", "extent"] {
            assert!(
                node.get(key).is_none(),
                "a part carries {key}, and a part is a leaf"
            );
        }
    }

    // "a physics subtree — a physics node anchored under the cage, offset
    // from its anchor and driving one parameter that nothing else drives,
    // containing a second physics node that drives nothing — each carrying its
    // own gravity multiplier"
    let head = node_by_id(puppet, N_PHYSICS);
    assert_eq!(head["kind"], "physics");
    assert_eq!(head["parent"].as_u64(), Some(N_BODY));
    assert_ne!(
        head["transform"]["translation"],
        serde_json::json!([0.0, 0.0])
    );
    assert_eq!(head["output"].as_u64(), Some(P_HAIR_SWAY));
    let tip = node_by_id(puppet, N_PHYSICS_TIP);
    assert_eq!(tip["kind"], "physics");
    assert_eq!(tip["parent"].as_u64(), Some(N_PHYSICS));
    assert!(tip.get("output").is_none(), "the tip drives something");
    assert!(head["gravity"].is_number() && tip["gravity"].is_number());
    // nothing else drives P_HAIR_SWAY
    assert!(
        !array(puppet, "channel_mappings")
            .iter()
            .any(|m| m["parameter"].as_u64() == Some(P_HAIR_SWAY))
    );

    // "one gravity for the puppet"
    assert!(puppet["gravity"].is_number());
    assert!(
        array(puppet, "nodes")
            .iter()
            .filter(|n| n["kind"] == "physics")
            .all(|n| n["gravity"].is_number()),
        "a physics node carries no multiplier"
    );

    // "an animation carrying one track for each of two parameters"
    let animations = array(puppet, "animations");
    assert_eq!(animations.len(), 1);
    let tracks = animations[0]["tracks"].as_array().unwrap();
    assert_eq!(tracks.len(), 2);
    let driven: BTreeSet<u64> = tracks
        .iter()
        .map(|t| t["parameter"].as_u64().unwrap())
        .collect();
    assert_eq!(driven.len(), 2, "both tracks drive one parameter");

    // "a channel mapping from one named channel to a parameter no physics node
    // drives, with a response curve"
    let mappings = array(puppet, "channel_mappings");
    assert_eq!(mappings.len(), 1);
    // One channel and one response curve per axis of the parameter the
    // mapping feeds, which here is one of each.
    let channels = mappings[0]["channel"].as_array().expect("a channel list");
    let curves = mappings[0]["response_curve"]
        .as_array()
        .expect("a curve list");
    let axes = array(puppet, "parameters")
        .iter()
        .find(|p| p["id"] == mappings[0]["parameter"])
        .expect("the parameter the mapping feeds")["axes"]
        .as_array()
        .expect("axes")
        .len();
    assert_eq!(channels.len(), axes);
    assert_eq!(curves.len(), axes);
    assert!(
        channels
            .iter()
            .all(|name| !name.as_str().expect("a channel name").is_empty())
    );
    let physics_outputs: BTreeSet<u64> = array(puppet, "nodes")
        .iter()
        .filter_map(|n| n.get("output").and_then(Value::as_u64))
        .collect();
    assert!(!physics_outputs.contains(&mappings[0]["parameter"].as_u64().unwrap()));

    // "import provenance on every part"
    for node in array(puppet, "nodes")
        .iter()
        .filter(|n| n["kind"] == "part")
    {
        let provenance = node
            .get("provenance")
            .unwrap_or_else(|| panic!("{} carries no provenance", node["name"]));
        assert!(provenance.get("source_id").is_some());
        assert!(provenance.get("content_hash").is_some());
    }

    // "extension data in a namespace no build understands, at two places in the
    // tree"
    let with_extensions: Vec<u64> = array(puppet, "nodes")
        .iter()
        .filter(|n| n.get("x").is_some())
        .map(|n| n["id"].as_u64().unwrap())
        .collect();
    assert_eq!(with_extensions, vec![N_BODY, N_FACE]);
    for id in with_extensions {
        for (_, extension) in node_by_id(puppet, id)["x"].as_object().unwrap() {
            assert!(extension.get("version").is_some());
            assert!(extension.get("name").is_some());
            assert!(extension.get("data").is_some());
        }
    }

    // The composition mode is stored from the first version (DET-6), and the
    // mirror axes are derived rather than stored (MAXIS-1).
    assert_eq!(puppet["composition_mode"], "sum");
    assert!(puppet.get("mirror_axes").is_none());
}

#[test]
fn one_part_is_the_smallest_valid_puppet() {
    let puppet = &parsed("one-part");
    assert_eq!(array(puppet, "nodes").len(), 2);
    assert_eq!(array(puppet, "textures").len(), 1);
    assert_eq!(
        node_by_id(puppet, puppet["root"].as_u64().unwrap())["kind"],
        "composite"
    );
    assert!(puppet.get("parameters").is_none());
    assert!(puppet.get("bindings").is_none());
}

#[test]
fn the_unmarked_material_is_byte_identical_across_the_version_gate() {
    // EXT-8 and VAL-20 are differential assertions: the same material, one file
    // declaring the current version and one a later one. If the two differ in
    // anything but the declaration, neither criterion tests what it says.
    for (current, later, needle) in [
        ("rigged:ext-unmarked", "rigged:future-minor", "\"wiggle\":"),
        (
            "rigged:polarity-value-unfamiliar",
            "rigged:future-minor-polarity-unfamiliar",
            "\"polarity\":\"radial\"",
        ),
        (
            "rigged:interpolation-value-unfamiliar",
            "rigged:future-minor-interpolation-unfamiliar",
            "\"interpolation\":\"ease_elastic\"",
        ),
        (
            "rigged:end-behaviour-value-unfamiliar",
            "rigged:future-minor-end-behaviour-unfamiliar",
            "\"end_behaviour\":\"ping_pong\"",
        ),
        (
            "rigged:binding-kind-unfamiliar",
            "rigged:future-minor-binding-kind",
            "\"kind\":\"warp\"",
        ),
    ] {
        let pick = |name: &str| {
            let bytes = entry(&fixture(name).bytes, "puppet.json").unwrap();
            let text = String::from_utf8(bytes).unwrap();
            let at = text.find(needle).unwrap_or_else(|| {
                panic!("{name} does not carry {needle}");
            });
            text[at..at + needle.len() + 40].to_string()
        };
        assert_eq!(pick(current), pick(later), "{current} and {later} differ");
    }
}

#[test]
fn the_degenerate_physics_fixtures_cover_every_constant_with_a_range() {
    // VAL-25 is table-driven over the constants the format defines, and a
    // constant with no stated valid range fails the check. The format states a
    // range for five of them; this is the other half, that each has a fixture.
    for constant in [
        "length",
        "gravity",
        "frequency",
        "angle_damping",
        "length_damping",
    ] {
        let hyphenated = constant.replace('_', "-");
        assert!(
            corpus()
                .iter()
                .any(|f| f.name.starts_with(&format!("rigged:physics-{hyphenated}"))),
            "no degenerate fixture for `{constant}`"
        );
    }
}

#[test]
fn the_decompression_bomb_declares_a_small_size_and_expands_far_beyond_it() {
    let fixture = fixture("rigged:decompression-bomb");
    // Read the declared uncompressed size out of the central directory the same
    // way a loader would, without decompressing anything.
    let mut archive = zip::ZipArchive::new(Cursor::new(fixture.bytes.clone()))
        .expect("the bomb is a readable archive");
    let declared = archive
        .by_name(&format!("textures/{T_FACE}.png"))
        .expect("the bombed entry is there")
        .size();
    assert_eq!(declared, 1024, "the declaration is not small");
    assert!(
        fixture.bytes.len() < 1024 * 1024,
        "the fixture itself is too large to commit"
    );
}

#[test]
fn the_payloads_are_cropped_to_the_crop_rectangle() {
    // docs/format.md: one entry per distinct texture, cropped to its own
    // content. The record carries the authored dimensions; the payload does not.
    for (id, bytes) in puppet::texture_payloads() {
        assert_eq!(
            &bytes[..8],
            b"\x89PNG\r\n\x1a\n",
            "texture {id} is not a PNG"
        );
        let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
        let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
        let expected = match id {
            T_FACE => (24, 20),
            T_HAIR => (48, 16),
            _ => (32, 24),
        };
        assert_eq!((width, height), expected, "texture {id} is not cropped");
    }
}

// ---------------- the animation shape: modes, endings, triggers and order

/// Every track of every animation in a fixture, with its parent animation.
fn tracks_of(puppet: &Value) -> Vec<(&Value, &Value)> {
    puppet
        .get("animations")
        .and_then(Value::as_array)
        .map(|animations| {
            animations
                .iter()
                .flat_map(|animation| {
                    animation["tracks"]
                        .as_array()
                        .expect("an animation has tracks")
                        .iter()
                        .map(move |track| (animation, track))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn rigged_carries_the_end_behaviour_and_no_other_field_of_the_animation_round() {
    // `rigged` is the control every variant below is read against. Only
    // `end_behaviour` is always written; the rest are absent in their default
    // form, and a `rigged` that quietly acquired one would make
    // INTERP-2, ORD-1 and MAP-1 test nothing.
    let puppet = &parsed("rigged");
    let animations = array(puppet, "animations");
    for animation in animations {
        assert_eq!(
            animation["end_behaviour"].as_str(),
            Some(END_LOOP),
            "an animation carries no end behaviour"
        );
        assert!(
            animation.get("triggers").is_none(),
            "rigged carries a trigger"
        );
    }
    for (_, track) in tracks_of(puppet) {
        for keyframe in track["keyframes"].as_array().unwrap() {
            assert!(
                keyframe.get("interpolation").is_none(),
                "rigged stores an interpolation mode, but every segment in it is linear"
            );
            assert!(keyframe.get("control_points").is_none());
        }
    }
    for parameter in array(puppet, "parameters") {
        assert!(parameter.get("order").is_none(), "rigged stores an order");
        assert!(
            parameter.get("mappable").is_none(),
            "rigged stores `mappable`, which is absent when true"
        );
    }
}

#[test]
fn the_mixed_interpolation_fixture_carries_one_segment_per_mode() {
    let puppet = &parsed("rigged:mixed-interpolation");
    let mut modes: Vec<Option<&str>> = Vec::new();
    let mut all_linear_track_seen = false;
    for (_, track) in tracks_of(puppet) {
        let keyframes = track["keyframes"].as_array().unwrap();
        // The last keyframe opens no segment, so it carries no mode.
        assert!(
            keyframes.last().unwrap().get("interpolation").is_none(),
            "a track's last keyframe carries a mode"
        );
        if track["id"].as_u64() == Some(TR_HEAD) {
            modes = keyframes
                .iter()
                .map(|k| k.get("interpolation").and_then(Value::as_str))
                .collect();
        } else if keyframes.iter().all(|k| k.get("interpolation").is_none()) {
            all_linear_track_seen = true;
        }
    }
    assert_eq!(
        modes,
        vec![
            Some(INTERP_STEPPED),
            Some(INTERP_INVERSE_STEPPED),
            None, // linear is the absent form
            Some(INTERP_BEZIER),
            Some(INTERP_BEZIER),
            None, // the last keyframe
        ]
    );
    assert!(
        all_linear_track_seen,
        "the fixture carries no all-linear track, so INTERP-2's other half is untested"
    );

    // The expectations ride as extension data, because outside `x` they would
    // be unmarked core data and invalid.
    let animation = array(puppet, "animations")
        .iter()
        .find(|a| a["id"].as_u64() == Some(A_IDLE))
        .unwrap();
    let expectations = &animation["x"]["com.rigel2d.fixture-expectations"];
    assert_eq!(expectations["version"], "1.0");
    assert_eq!(expectations["data"]["track"].as_u64(), Some(TR_HEAD));
    let samples = expectations["data"]["samples"].as_array().unwrap();
    assert_eq!(samples.len(), 6);
    // Every sample time lies inside the track's extent, or it is an expectation
    // about nothing.
    let keyframes: Vec<f64> = array(puppet, "animations")
        .iter()
        .flat_map(|a| a["tracks"].as_array().unwrap())
        .find(|t| t["id"].as_u64() == Some(TR_HEAD))
        .unwrap()["keyframes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["time"].as_f64().unwrap())
        .collect();
    let (first, last) = (keyframes[0], *keyframes.last().unwrap());
    for sample in samples {
        let time = sample["time"].as_f64().unwrap();
        assert!(
            (first..=last).contains(&time),
            "the expectation at {time} is outside the track"
        );
        assert!(sample["value"].as_f64().unwrap().is_finite());
    }
}

#[test]
fn every_bezier_segment_in_an_accepted_fixture_is_well_formed() {
    // docs/format.md: a Bézier segment's control times lie inside the segment
    // and every control value is finite. The defect fixtures break exactly one
    // of those; an *accepted* fixture that broke one would be rejected for a
    // reason its catalogue note does not name, and nothing else would notice.
    for fixture in corpus() {
        if fixture.expect != Expect::Accepted {
            continue;
        }
        let Some(puppet) = puppet_json(&fixture.bytes) else {
            continue;
        };
        for (_, track) in tracks_of(&puppet) {
            let keyframes = track["keyframes"].as_array().unwrap();
            for (index, keyframe) in keyframes.iter().enumerate() {
                if keyframe.get("interpolation").and_then(Value::as_str) != Some(INTERP_BEZIER) {
                    continue;
                }
                let start = keyframe["time"].as_f64().unwrap();
                let end = keyframes[index + 1]["time"].as_f64().unwrap();
                let controls = keyframe["control_points"]
                    .as_array()
                    .unwrap_or_else(|| panic!("{} has a Bézier with no controls", fixture.name));
                assert_eq!(controls.len(), 2, "{} is not a cubic", fixture.name);
                for control in controls {
                    let time = control["time"].as_f64().unwrap();
                    assert!(
                        (start..=end).contains(&time),
                        "{}: a control time {time} is outside [{start}, {end}]",
                        fixture.name
                    );
                    for value in control["value"].as_array().unwrap() {
                        assert!(
                            value.as_f64().is_some_and(f64::is_finite),
                            "{}: a control value is not finite",
                            fixture.name
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn the_endings_fixture_carries_one_animation_per_end_behaviour() {
    let puppet = &parsed("rigged:endings");
    let behaviours: BTreeSet<&str> = array(puppet, "animations")
        .iter()
        .map(|a| a["end_behaviour"].as_str().unwrap())
        .collect();
    assert_eq!(
        behaviours,
        [END_HOLD, END_LOOP, END_RELEASE]
            .into_iter()
            .collect::<BTreeSet<_>>()
    );
    // "each with a known last keyframe, duration and blend"
    for (_, track) in tracks_of(puppet) {
        for field in ["blend_in_duration", "blend_out_duration"] {
            assert!(track[field].as_f64().is_some_and(f64::is_finite));
        }
        assert!(track["keyframes"].as_array().unwrap().len() >= 2);
    }
    // The releasing animation blends out at two different rates, which is the
    // half of END-3 that only a fixture can carry.
    let releasing = array(puppet, "animations")
        .iter()
        .find(|a| a["end_behaviour"] == END_RELEASE)
        .unwrap();
    let rates: BTreeSet<String> = releasing["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["blend_out_duration"].to_string())
        .collect();
    assert_eq!(
        rates.len(),
        2,
        "the releasing tracks share a blend duration"
    );
}

#[test]
fn a_trigger_carries_an_event_name_and_nothing_else() {
    // docs/format.md: no identifier, no target, no command. The rejected
    // fixture is the one place a trigger carries more, and it is named for it.
    //
    // `x` is the one further key a trigger may carry, because `x` is permitted
    // on any object and the material under it is inert by construction. It is
    // also the one key that must not be reached for to widen this rule: a
    // trigger growing a condition or a target is what the assertion exists to
    // catch, so `x` is admitted only on the fixture named for carrying it.
    for fixture in corpus() {
        let Some(puppet) = puppet_json(&fixture.bytes) else {
            continue;
        };
        let Some(animations) = puppet.get("animations").and_then(Value::as_array) else {
            continue;
        };
        for animation in animations {
            let Some(triggers) = animation.get("triggers").and_then(Value::as_array) else {
                continue;
            };
            for trigger in triggers {
                let keys: Vec<&str> = trigger
                    .as_object()
                    .unwrap()
                    .keys()
                    .map(String::as_str)
                    .collect();
                if fixture.name == "rigged:trigger-extra-field" {
                    assert!(keys.len() > 1, "the extra-field fixture carries no extra");
                    continue;
                }
                let marked = fixture.name == "rigged:ext-on-trigger" && keys == ["event", "x"];
                assert!(
                    keys == ["event"] || marked,
                    "{} carries a trigger with more than an event name: {keys:?}",
                    fixture.name
                );
                assert!(trigger["event"].is_string());
            }
        }
    }
}

#[test]
fn the_triggered_fixture_carries_a_raised_a_lost_and_an_unraised_event() {
    let puppet = &parsed("rigged:triggered");
    // Per animation, because triggers are ordered by event name **within the
    // animation that owns them** and this fixture now carries two animations
    // that have any.
    let by_animation: Vec<Vec<&str>> = array(puppet, "animations")
        .iter()
        .filter_map(|a| a.get("triggers"))
        .map(|t| {
            t.as_array()
                .unwrap()
                .iter()
                .map(|t| t["event"].as_str().unwrap())
                .collect()
        })
        .collect();
    assert_eq!(
        by_animation,
        vec![
            vec![EVENT_ON_LOAD, "plugin_ribbon_snapped", EVENT_SOURCE_LOST],
            vec!["plugin_ribbon_snapped"],
        ]
    );
    // The second animation waits on the unraised name and on nothing else,
    // which is what makes *the animation behind the unraised name never
    // starts* observable while the raised events start the first one. Without
    // it `LOST-3` and `LOST-4` cannot both hold of this fixture.
    let waiting_alone = by_animation
        .iter()
        .filter(|events| {
            events
                .iter()
                .all(|event| ![EVENT_ON_LOAD, EVENT_SOURCE_LOST].contains(event))
        })
        .count();
    assert_eq!(
        waiting_alone, 1,
        "exactly one animation waits on unraised names alone"
    );
    // Canonically, triggers are ordered by event name.
    for events in &by_animation {
        let mut sorted = events.clone();
        sorted.sort_unstable();
        assert_eq!(&sorted, events, "the triggers are not in canonical order");
    }
    // And `rigged:triggers-unsorted` is the fixture that is deliberately not.
    let unsorted = &parsed("rigged:triggers-unsorted");
    let events: Vec<&str> = array(unsorted, "animations")
        .iter()
        .filter_map(|a| a.get("triggers"))
        .flat_map(|t| t.as_array().unwrap())
        .map(|t| t["event"].as_str().unwrap())
        .collect();
    let mut sorted = events.clone();
    sorted.sort_unstable();
    assert_ne!(sorted, events, "the unsorted fixture is in canonical order");
}

#[test]
fn the_ordered_parameters_fixture_presents_unlike_identifier_order() {
    let puppet = &parsed("rigged:ordered-parameters");
    let parameters = array(puppet, "parameters");
    // The collection itself stays in identifier order — the arrangement is a
    // field, never the order of the collection (I3).
    let ids: Vec<u64> = parameters
        .iter()
        .map(|p| p["id"].as_u64().unwrap())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted, "`parameters` is not in identifier order");

    // The stored order differs from it, or the fixture tests nothing. Absent
    // sorts last, ties break by identifier.
    let mut presented: Vec<(Option<i64>, u64)> = parameters
        .iter()
        .map(|p| {
            (
                p.get("order").and_then(Value::as_i64),
                p["id"].as_u64().unwrap(),
            )
        })
        .collect();
    presented.sort_by_key(|(order, id)| (order.is_none(), *order, *id));
    let presented_ids: Vec<u64> = presented.into_iter().map(|(_, id)| id).collect();
    assert_ne!(
        presented_ids, ids,
        "the rigger's order is identifier order, so ORD-1 asserts nothing"
    );
    assert!(
        parameters.iter().any(|p| p.get("order").is_none()),
        "no parameter carries no order, so the absent case is untested"
    );

    // One parameter not mappable and fed by a channel mapping (MAP-2, MAP-3),
    // and one not mappable and fed by nothing (MAP-1).
    let mapped: BTreeSet<u64> = array(puppet, "channel_mappings")
        .iter()
        .map(|m| m["parameter"].as_u64().unwrap())
        .collect();
    let hidden: Vec<u64> = parameters
        .iter()
        .filter(|p| p.get("mappable") == Some(&Value::Bool(false)))
        .map(|p| p["id"].as_u64().unwrap())
        .collect();
    assert!(hidden.iter().any(|id| mapped.contains(id)));
    assert!(hidden.iter().any(|id| !mapped.contains(id)));

    // And the mapped one is animated too, which is MAP-4's "both mapped and
    // animated keeps the flag it was given".
    let animated: BTreeSet<u64> = tracks_of(puppet)
        .iter()
        .map(|(_, t)| t["parameter"].as_u64().unwrap())
        .collect();
    assert!(
        hidden
            .iter()
            .any(|id| mapped.contains(id) && animated.contains(id))
    );
}

/// The cage whose defect a fixture was built for: the one `rigged` does not
/// already carry.
fn added_cage(name: &str) -> Value {
    let puppet = parsed(name);
    array(&puppet, "nodes")
        .iter()
        .find(|n| n["kind"] == "cage" && n["id"].as_u64() != Some(N_BODY))
        .cloned()
        .unwrap_or_else(|| panic!("{name} carries a cage beside rigged's own"))
}

/// Each cage resolution fixture is **just** over the figure it names, and
/// clears the other two — a file over two limits is refused by whichever fires
/// first and asserts nothing about the one in its name.
#[test]
fn the_cage_limit_fixtures_are_each_one_over_their_own_figure() {
    let rows = added_cage("rigged:cage-rows-over-limit");
    assert_eq!(rows["rows"].as_u64(), Some(PROVISIONAL_CAGE_ROWS + 1));
    assert!(rows["columns"].as_u64().unwrap() <= PROVISIONAL_CAGE_COLUMNS);

    let columns = added_cage("rigged:cage-columns-over-limit");
    assert_eq!(
        columns["columns"].as_u64(),
        Some(PROVISIONAL_CAGE_COLUMNS + 1)
    );
    assert!(columns["rows"].as_u64().unwrap() <= PROVISIONAL_CAGE_ROWS);

    // The one the product check exists for: both factors inside their own
    // limits, and only their product over.
    let grid = added_cage("rigged:cage-grid-over-limit");
    let (r, c) = (
        grid["rows"].as_u64().unwrap(),
        grid["columns"].as_u64().unwrap(),
    );
    assert!(
        r <= PROVISIONAL_CAGE_ROWS && c <= PROVISIONAL_CAGE_COLUMNS,
        "a build with two independent checks and no product one must accept \
         both factors, or this fixture tests a factor limit instead"
    );
    assert!(
        r * c > PROVISIONAL_CAGE_GRID_POINTS,
        "the just-over fixture is not just over"
    );
}

/// Each degenerate-cage fixture carries **one** defect, and the two extent
/// fixtures are different defects rather than one written twice.
#[test]
fn the_degenerate_cage_fixtures_carry_one_defect_each() {
    assert_eq!(
        added_cage("rigged:cage-rows-below-two")["rows"].as_u64(),
        Some(1)
    );
    assert_eq!(
        added_cage("rigged:cage-columns-below-two")["columns"].as_u64(),
        Some(1)
    );

    // Non-finite is the finiteness walk's rule; non-positive is the cage's
    // own. Read out of the bytes rather than a parsed tree, because the
    // overflowing literal has no `as_f64` to read it back with — the same
    // reason `rigged:positive-infinity` is asserted this way.
    let bytes = entry(
        &fixture("rigged:cage-extent-nonfinite").bytes,
        "puppet.json",
    )
    .expect("the fixture carries a puppet.json");
    let text = String::from_utf8(bytes).expect("UTF-8");
    assert!(
        text.contains("\"extent\":[1e400,"),
        "the extent's first axis must carry a literal that overflows on parse"
    );

    let nonpositive = added_cage("rigged:cage-extent-nonpositive")["extent"].clone();
    let axes: Vec<f64> = nonpositive
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    assert!(
        axes.iter().all(|a| a.is_finite()),
        "this fixture's defect is the sign, not finiteness"
    );
    assert_eq!(
        axes.iter().filter(|a| **a <= 0.0).count(),
        1,
        "one axis, so one defect"
    );
}

#[test]
fn the_trigger_limit_fixture_is_one_over_the_declared_figure() {
    let puppet = &parsed("rigged:triggers-over-limit");
    let longest = array(puppet, "animations")
        .iter()
        .filter_map(|a| a.get("triggers").and_then(Value::as_array))
        .map(Vec::len)
        .max()
        .expect("the fixture carries triggers");
    assert_eq!(
        longest,
        PROVISIONAL_TRIGGERS_PER_ANIMATION + 1,
        "the just-over fixture is not just over"
    );
    // Distinct names, or it would be refused as a duplicate event instead.
    let events: BTreeSet<&str> = array(puppet, "animations")
        .iter()
        .filter_map(|a| a.get("triggers").and_then(Value::as_array))
        .flatten()
        .map(|t| t["event"].as_str().unwrap())
        .collect();
    assert_eq!(
        events.len(),
        longest,
        "the fixture also duplicates an event"
    );
}

/// Each arity fixture disagrees with its parameter's axes by exactly one, in
/// the direction its name says, and nothing else in the file disagrees at all.
///
/// Written here because the defect is a **relation between two collections**:
/// reading the fixture alone cannot show it, and a builder edit that moved the
/// change to another keypoint would still produce a rejected file — for the
/// ordering rule rather than for the arity one, with every acceptance
/// assertion still green. The control-point pair has the same hazard with a
/// different neighbour: a control time outside its segment already has a
/// fixture of its own, and a wrong-arity fixture that also moved a time would
/// be attributable to either.
#[test]
fn each_arity_fixture_disagrees_with_its_parameters_axes_by_one() {
    /// The axis count of every parameter, by identifier.
    fn axes_by_parameter(puppet: &Value) -> std::collections::BTreeMap<u64, usize> {
        array(puppet, "parameters")
            .iter()
            .map(|p| {
                (
                    p["id"].as_u64().expect("a parameter carries an identifier"),
                    array(p, "axes").len(),
                )
            })
            .collect()
    }

    /// Every stored coordinate list in the file, against the axis count of the
    /// parameter it belongs to.
    fn arities(puppet: &Value) -> Vec<(usize, usize)> {
        let axes = axes_by_parameter(puppet);
        let mut out = Vec::new();
        for parameter in array(puppet, "parameters") {
            let declared = axes[&parameter["id"].as_u64().unwrap()];
            for keypoint in array(parameter, "keypoints") {
                out.push((array(keypoint, "position").len(), declared));
            }
        }
        for animation in array(puppet, "animations") {
            for track in array(animation, "tracks") {
                let declared = axes[&track["parameter"].as_u64().unwrap()];
                for keyframe in array(track, "keyframes") {
                    out.push((array(keyframe, "value").len(), declared));
                    // A control point is in the same parameter space and
                    // carries the same arity, whatever mode its keyframe
                    // declares.
                    if keyframe.get("control_points").is_some() {
                        for control in array(keyframe, "control_points") {
                            out.push((array(control, "value").len(), declared));
                        }
                    }
                }
            }
        }
        out
    }

    assert!(
        arities(&parsed("rigged"))
            .iter()
            .all(|(held, declared)| held == declared),
        "the control fixture must carry the arity every variant below departs from"
    );

    for (name, offset) in [
        ("rigged:keypoint-coordinates-too-few", -1i64),
        ("rigged:keypoint-coordinates-too-many", 1),
        ("rigged:keyframe-coordinates-too-few", -1),
        ("rigged:keyframe-coordinates-too-many", 1),
        ("rigged:control-point-coordinates-too-few", -1),
        ("rigged:control-point-coordinates-too-many", 1),
    ] {
        let departures: Vec<(usize, usize)> = arities(&parsed(name))
            .into_iter()
            .filter(|(held, declared)| held != declared)
            .collect();
        assert_eq!(departures.len(), 1, "{name} carries more than one defect");
        let (held, declared) = departures[0];
        assert_eq!(
            held as i64 - declared as i64,
            offset,
            "{name} departs by {held} against {declared}, which its name does not say"
        );
    }
}

/// Each mapping-arity fixture disagrees with its parameter's axes by exactly
/// one, on exactly one of the two per-axis lists, in the direction its name
/// says.
///
/// Here for the reason the keypoint arity test above is: the defect is a
/// relation between a mapping's lists and a parameter's axes, so reading the
/// fixture alone cannot show it, and a builder edit that departed on both
/// lists at once would still produce a rejected file naming the right rule —
/// twice, from one fixture that is supposed to carry one defect.
#[test]
fn each_mapping_arity_fixture_disagrees_with_its_parameters_axes_by_one() {
    /// Every mapping's two per-axis list lengths, against the axis count of
    /// the parameter it feeds: `(channels, curves, axes)`.
    fn arities(puppet: &Value) -> Vec<(usize, usize, usize)> {
        let axes: std::collections::BTreeMap<u64, usize> = array(puppet, "parameters")
            .iter()
            .map(|p| {
                (
                    p["id"].as_u64().expect("an identifier"),
                    array(p, "axes").len(),
                )
            })
            .collect();
        array(puppet, "channel_mappings")
            .iter()
            .map(|mapping| {
                (
                    array(mapping, "channel").len(),
                    array(mapping, "response_curve").len(),
                    axes[&mapping["parameter"].as_u64().expect("an identifier")],
                )
            })
            .collect()
    }

    for control in ["rigged", "rigged:two-axis-mapping"] {
        assert!(
            arities(&parsed(control))
                .iter()
                .all(|(channels, curves, axes)| channels == axes && curves == axes),
            "{control} must carry the arity every variant below departs from"
        );
    }

    for (name, list, offset) in [
        ("rigged:mapping-channels-too-few", "channel", -1i64),
        ("rigged:mapping-channels-too-many", "channel", 1),
        ("rigged:mapping-curves-too-few", "curve", -1),
        ("rigged:mapping-curves-too-many", "curve", 1),
    ] {
        let departures: Vec<(i64, i64)> = arities(&parsed(name))
            .into_iter()
            .filter(|(channels, curves, axes)| channels != axes || curves != axes)
            .map(|(channels, curves, axes)| {
                (channels as i64 - axes as i64, curves as i64 - axes as i64)
            })
            .collect();
        assert_eq!(departures.len(), 1, "{name} carries more than one defect");
        let expected = if list == "channel" {
            (offset, 0)
        } else {
            (0, offset)
        };
        assert_eq!(
            departures[0], expected,
            "{name} departs on a list or by an amount its name does not say"
        );
    }
}

/// Each physics arity fixture disagrees with its driven parameter's axes by
/// one, on one of the two lists, and `rigged` itself agrees on both.
///
/// The same shape as the mapping test above, on the **other base driver the
/// format defines**. An absent list counts as none, which is the whole of what
/// the too-few fixtures carry: a writer that read the physics table's
/// per-entry defaults as list-level ones would emit exactly that.
#[test]
fn each_physics_arity_fixture_disagrees_with_its_parameters_axes_by_one() {
    /// Every physics node's two list lengths against the axis count of the
    /// parameter it drives: `(sources, scales, axes)`, and nothing for a node
    /// that drives no parameter.
    fn arities(puppet: &Value) -> Vec<(usize, usize, usize)> {
        let axes: std::collections::BTreeMap<u64, usize> = array(puppet, "parameters")
            .iter()
            .map(|p| {
                (
                    p["id"].as_u64().expect("an identifier"),
                    array(p, "axes").len(),
                )
            })
            .collect();
        array(puppet, "nodes")
            .iter()
            .filter(|node| node["kind"] == "physics")
            .filter_map(|node| {
                let driven = node["output"].as_u64().filter(|id| *id != 0)?;
                let list = |key: &str| node[key].as_array().map_or(0, Vec::len);
                Some((list("output_source"), list("output_scale"), axes[&driven]))
            })
            .collect()
    }

    assert!(
        arities(&parsed("rigged"))
            .iter()
            .all(|(sources, scales, axes)| sources == axes && scales == axes),
        "rigged must carry the arity every variant below departs from"
    );

    for (name, list, offset) in [
        ("rigged:physics-sources-too-few", "source", -1i64),
        ("rigged:physics-sources-too-many", "source", 1),
        ("rigged:physics-scales-too-few", "scale", -1),
        ("rigged:physics-scales-too-many", "scale", 1),
    ] {
        let departures: Vec<(i64, i64)> = arities(&parsed(name))
            .into_iter()
            .filter(|(sources, scales, axes)| sources != axes || scales != axes)
            .map(|(sources, scales, axes)| {
                (sources as i64 - axes as i64, scales as i64 - axes as i64)
            })
            .collect();
        assert_eq!(departures.len(), 1, "{name} carries more than one defect");
        let expected = if list == "source" {
            (offset, 0)
        } else {
            (0, offset)
        };
        assert_eq!(
            departures[0], expected,
            "{name} departs on a list or by an amount its name does not say"
        );
    }
}

/// The two curve-shape fixtures each break exactly one of the two curve rules,
/// and the base fixture breaks neither.
///
/// A curve whose points descend is easy to build so that it also carries one
/// point, or so that a second mapping drifted with it; this is what pins both.
#[test]
fn each_curve_shape_fixture_breaks_exactly_one_curve_rule() {
    /// `(points below two, points not strictly ascending)`, over every curve
    /// of every mapping.
    fn broken(puppet: &Value) -> (usize, usize) {
        let mut short = 0;
        let mut unordered = 0;
        for mapping in array(puppet, "channel_mappings") {
            for curve in array(mapping, "response_curve") {
                let points = array(curve, "points");
                if points.len() < 2 {
                    short += 1;
                }
                if points.windows(2).any(|pair| {
                    pair[1][0].as_f64().expect("an input") <= pair[0][0].as_f64().expect("an input")
                }) {
                    unordered += 1;
                }
            }
        }
        (short, unordered)
    }

    assert_eq!(broken(&parsed("rigged")), (0, 0));
    assert_eq!(broken(&parsed("rigged:curve-one-point")), (1, 0));
    assert_eq!(broken(&parsed("rigged:curve-points-unordered")), (0, 1));
}

/// The coordinate-list fixture is one over its figure, and clear of every
/// neighbouring limit — the per-track and aggregate keyframe counts above all,
/// since it is a keyframe it lengthens.
#[test]
fn the_coordinate_limit_fixture_is_one_over_the_declared_figure() {
    let puppet = &parsed("rigged:coordinates-over-limit");
    let lists: Vec<usize> = array(puppet, "animations")
        .iter()
        .filter_map(|a| a.get("tracks").and_then(Value::as_array))
        .flatten()
        .filter_map(|t| t.get("keyframes").and_then(Value::as_array))
        .flatten()
        .filter_map(|k| k.get("value").and_then(Value::as_array))
        .map(Vec::len)
        .collect();
    assert_eq!(
        lists.iter().copied().max(),
        Some(PROVISIONAL_COORDINATE_COUNT + 1),
        "the just-over fixture is not just over"
    );
    assert_eq!(
        lists.iter().filter(|held| **held > 2).count(),
        1,
        "exactly one coordinate list is over, so the fixture names one defect"
    );
    // A keyframe is what it lengthens, so both keyframe counts have to stay
    // far inside their own limits or the fixture is refused for the wrong
    // rule — the mistake that cost `rigged:keyframes-over-aggregate` two
    // rounds.
    let per_track: Vec<usize> = array(puppet, "animations")
        .iter()
        .filter_map(|a| a.get("tracks").and_then(Value::as_array))
        .flatten()
        .filter_map(|t| t.get("keyframes").and_then(Value::as_array))
        .map(Vec::len)
        .collect();
    let longest = per_track.iter().copied().max().unwrap_or_default();
    let total: usize = per_track.iter().sum();
    assert!(
        longest < KEYFRAMES_PER_TRACK,
        "a track carries {longest} keyframes and the fixture would be refused per track"
    );
    assert!(
        total < AGGREGATE_KEYFRAME_LIMIT,
        "the fixture carries {total} keyframes and would be refused for the aggregate"
    );
}

/// A keyframe carrying control points on a segment that is **not** Bézier is
/// still refused for a non-finite control value.
///
/// The fixture exists because the check was gated on the mode while the reader
/// reads `control_points` whatever the mode says, so the number reached a
/// writer with no way to spell it. This holds the fixture to the shape that
/// makes it that defect and no other.
///
/// Asserted over the **text**, because the fixture's whole point is a number
/// `serde_json` refuses to parse — the same reason
/// `rigged:positive-infinity` carries one.
#[test]
fn the_non_bezier_control_value_fixture_declares_no_mode() {
    let bytes = entry(
        &fixture("rigged:control-value-nonfinite-without-bezier").bytes,
        "puppet.json",
    )
    .expect("the fixture carries a puppet.json");
    let text = String::from_utf8(bytes).expect("UTF-8");
    assert_eq!(
        text.matches("control_points").count(),
        1,
        "one keyframe carries control points, so the fixture names one defect"
    );
    assert!(
        text.contains("1e400"),
        "the overflowing control value is gone, so the fixture tests nothing"
    );
    assert!(
        !text.contains("interpolation"),
        "a mode is declared somewhere, so the defect is not the one the name says"
    );
}

#[test]
fn the_aggregate_keyframe_fixture_is_one_over_and_clear_of_every_neighbouring_limit() {
    // The fixture that took three attempts. Two earlier figures for this limit
    // could never fire, because a file just over either was refused by the
    // payload limit or by the parse-tree limit first — and a fixture refused
    // for a rule its catalogue note does not name tests the wrong thing while
    // looking green. So this asserts both halves: that it is exactly one over
    // the aggregate, and that nothing else is anywhere near firing.
    let fixture = fixture("rigged:keyframes-over-aggregate");
    let text = entry(&fixture.bytes, "puppet.json").expect("the fixture carries a puppet.json");
    let puppet: Value = serde_json::from_slice(&text).expect("it parses");

    let per_track: Vec<usize> = array(&puppet, "animations")
        .iter()
        .flat_map(|a| a["tracks"].as_array().unwrap())
        .map(|t| t["keyframes"].as_array().unwrap().len())
        .collect();

    assert_eq!(
        per_track.iter().sum::<usize>(),
        AGGREGATE_KEYFRAME_LIMIT + 1,
        "the just-over fixture is not just over"
    );

    // Every neighbouring count, with room to spare. `docs/format.md` *Load
    // limits* carries the ceilings these are read against.
    assert!(
        *per_track.iter().max().unwrap() <= KEYFRAMES_PER_TRACK / 2,
        "a track is close enough to the per-track limit that an inclusive \
         reading of it would refuse this fixture first"
    );
    assert!(
        array(&puppet, "animations").len() * 8 <= 128,
        "too many animations"
    );
    assert!(
        array(&puppet, "parameters").len() <= 600,
        "too many parameters"
    );
    for animation in array(&puppet, "animations") {
        assert!(animation["tracks"].as_array().unwrap().len() <= 600);
        // An animation carries at most one track per parameter.
        let driven: BTreeSet<u64> = animation["tracks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["parameter"].as_u64().unwrap())
            .collect();
        assert_eq!(
            driven.len(),
            animation["tracks"].as_array().unwrap().len(),
            "an animation carries two tracks for one parameter"
        );
    }

    // The payload text, against `DecompressedPayloadBytes` at 64 MiB. The
    // parse tree is what actually binds and cannot be measured from here
    // without the reader — `docs/format.md` carries that arithmetic — but the
    // text is the half this crate can hold itself to.
    assert!(
        text.len() * 4 < 64 * 1024 * 1024,
        "the payload is within a factor of four of its limit, which is less \
         margin than this fixture was built with"
    );

    // And it stays committable.
    assert!(
        fixture.bytes.len() < 2 * 1024 * 1024,
        "the committed fixture has grown past two megabytes"
    );
}

/// Each fixture hanging marked extension data on one entity of the animation
/// shape is its base fixture plus exactly that, and nothing else.
///
/// The assertion is differential: reach the entity the fixture is named for,
/// take the `x` block off it, require that block to hold the one namespace and
/// to be marked — a namespace key, a declared version and a human-readable
/// name — and then require what is left to equal the base fixture's document.
/// Without the differential half, a variant that quietly changed a second
/// thing would exercise a shape nobody described, and the acceptance test
/// driven off the catalogue would still pass.
#[test]
fn the_marked_material_fixtures_are_their_base_plus_one_namespace() {
    fn by_id(items: &mut Value, id: u64) -> &mut Value {
        items
            .as_array_mut()
            .expect("a collection")
            .iter_mut()
            .find(|item| item["id"].as_u64() == Some(id))
            .unwrap_or_else(|| panic!("no entity {id}"))
    }

    type Reach = fn(&mut Value) -> &mut Value;
    let on_trigger: Reach = |doc| &mut by_id(&mut doc["animations"], A_IDLE)["triggers"][1];
    let on_keyframe: Reach = |doc| {
        &mut by_id(
            &mut by_id(&mut doc["animations"], A_IDLE)["tracks"],
            TR_HEAD,
        )["keyframes"][0]
    };
    let on_control_point: Reach = |doc| {
        &mut by_id(
            &mut by_id(&mut doc["animations"], A_IDLE)["tracks"],
            TR_HEAD,
        )["keyframes"][3]["control_points"][0]
    };
    let on_parameter: Reach = |doc| by_id(&mut doc["parameters"], P_HEAD_TURN);

    for (name, base, reach, what) in [
        (
            "rigged:ext-on-trigger",
            "rigged:triggered",
            on_trigger,
            "a trigger",
        ),
        (
            "rigged:ext-on-keyframe",
            "rigged:mixed-interpolation",
            on_keyframe,
            "a keyframe",
        ),
        (
            "rigged:ext-on-control-point",
            "rigged:mixed-interpolation",
            on_control_point,
            "a control point",
        ),
        (
            "rigged:ext-on-parameter",
            "rigged:ordered-parameters",
            on_parameter,
            "a parameter",
        ),
    ] {
        let mut doc = parsed(name);
        let entity = reach(&mut doc);
        let block = entity
            .as_object_mut()
            .expect("an object")
            .remove("x")
            .unwrap_or_else(|| panic!("{name} carries no marked material on {what}"));
        let block = block.as_object().expect("`x` is an object");
        assert_eq!(
            block.keys().map(String::as_str).collect::<Vec<&str>>(),
            vec!["com.alt.notes"],
            "{name} carries more than the one namespace on {what}"
        );
        let entry = &block["com.alt.notes"];
        for part in ["version", "name", "data"] {
            assert!(
                entry.get(part).is_some(),
                "{name}: the material on {what} declares no {part}, so it is not marked"
            );
        }
        assert_eq!(
            doc,
            parsed(base),
            "{name} differs from {base} in more than the marked material on {what}"
        );
    }
}

/// The entity each of those fixtures is named for is the one a reader reaches
/// by position, or by a field this build also reads — which is what makes them
/// worth having beyond the animation `rigged:mixed-interpolation` already
/// carries material on.
#[test]
fn the_marked_material_sits_beside_what_the_build_reads() {
    let keyframe = &parsed("rigged:ext-on-keyframe")["animations"][0]["tracks"];
    let keyframe = &keyframe
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"].as_u64() == Some(TR_HEAD))
        .expect("the head track")["keyframes"][0];
    assert!(
        keyframe.get("interpolation").is_some(),
        "the annotated keyframe opens no segment, so the material sits beside no core field"
    );

    let parameter = parsed("rigged:ext-on-parameter")["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"].as_u64() == Some(P_HEAD_TURN))
        .expect("the head-turn parameter")
        .clone();
    assert!(
        parameter.get("order").is_some(),
        "the annotated parameter carries no order, so a reordering would disturb nothing"
    );
}

/// `rigged:sparse-grid` exists to be the one fixture a complete grid cannot
/// stand in for, so this holds it to being sparse — and to committing three
/// answers no two of which agree anywhere.
///
/// Without this, a builder edit that authored the fourth keypoint would leave
/// a fixture that loads, evaluates and asserts exactly nothing: every rule
/// anyone has proposed for an unstored position agrees over a complete grid,
/// which is why the corpus could not tell them apart before this fixture
/// existed.
#[test]
fn the_sparse_grid_fixture_is_sparse_and_its_three_answers_differ() {
    let puppet = parsed("rigged:sparse-grid");
    let parameter = array(&puppet, "parameters")
        .iter()
        .find(|p| p["name"].as_str() == Some("pupil_position"))
        .expect("the fixture carries the pupil parameter");

    let axes = array(parameter, "axes").len();
    let keypoints = array(parameter, "keypoints");
    let mut along: Vec<Vec<String>> = vec![Vec::new(); axes];
    for keypoint in keypoints {
        for (axis, coordinate) in array(keypoint, "position").iter().enumerate() {
            let coordinate = coordinate.to_string();
            if !along[axis].contains(&coordinate) {
                along[axis].push(coordinate);
            }
        }
    }
    let positions: usize = along.iter().map(Vec::len).product();
    assert_eq!(axes, 2, "the parameter is no longer two-dimensional");
    assert!(
        keypoints.len() < positions,
        "the grid is complete — {} keypoints over {positions} positions — so every rule for \
         an unstored position agrees over this fixture",
        keypoints.len()
    );

    let expectations = &puppet["x"]["com.rigel2d.fixture-expectations"]["data"];
    let cases = array(expectations, "cases");
    assert!(!cases.is_empty(), "the fixture commits no case");
    for case in cases {
        let name = case["name"].as_str().expect("a case names itself");
        for other in ["identity", "renormalised"] {
            if case[other].is_null() {
                continue;
            }
            assert_ne!(
                case["expected"], case[other],
                "{name}: the separable extension and {other} agree here, so the case \
                 distinguishes nothing"
            );
        }
    }
}

// ------------------------------------------------- `legible`, read as a picture

/// The axis-aligned box a part occupies in puppet space.
///
/// Every part in `legible` carries an unrotated, unit-scaled transform, so the
/// box is the translation plus the mesh's own extent and nothing composes.
fn part_box(puppet: &Value, id: u64) -> ([f64; 2], [f64; 2]) {
    let part = node_by_id(puppet, id);
    let at = &part["transform"]["translation"];
    assert_eq!(
        part["transform"]["rotation"].as_f64(),
        Some(0.0),
        "node {id} is rotated, so its box is not its mesh's"
    );
    assert_eq!(
        part["transform"]["scale"],
        json!([1.0, 1.0]),
        "node {id} is scaled, so its box is not its mesh's"
    );
    let origin = [
        at[0].as_f64().expect("a translation is numeric"),
        at[1].as_f64().expect("a translation is numeric"),
    ];
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for vertex in array(&part["mesh"], "vertices") {
        for axis in 0..2 {
            let value = origin[axis] + vertex[axis].as_f64().expect("a vertex is numeric");
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    (min, max)
}

fn overlaps(a: ([f64; 2], [f64; 2]), b: ([f64; 2], [f64; 2])) -> bool {
    (0..2).all(|axis| a.0[axis] < b.1[axis] && b.0[axis] < a.1[axis])
}

/// Every texel of a payload, as RGBA8.
fn decoded(payload: &[u8]) -> (u32, u32, Vec<u8>) {
    let decoder = png::Decoder::new(Cursor::new(payload));
    let mut reader = decoder.read_info().expect("a payload is a readable PNG");
    let mut pixels = vec![0u8; reader.output_buffer_size().expect("a bounded buffer")];
    let info = reader.next_frame(&mut pixels).expect("a payload decodes");
    assert_eq!(info.color_type, png::ColorType::Rgba);
    pixels.truncate(info.buffer_size());
    (info.width, info.height, pixels)
}

/// Each payload `legible` carries is **one colour**, which is the whole of why
/// the fixture exists.
///
/// The corpus's other payloads are a checkerboard whose red and green ramp
/// with position, so two parts are told apart by reading a texel's value — and
/// a person looking at a capture cannot. Asserted over the payload rather than
/// the builder's argument so that a shape function that tinted its edge, or an
/// encoder that resampled, is caught here rather than at the gate.
#[test]
fn every_legible_payload_carries_exactly_one_colour() {
    for (id, payload) in puppet::legible_payloads() {
        let (width, height, pixels) = decoded(&payload);
        let mut seen: BTreeSet<[u8; 3]> = BTreeSet::new();
        for texel in pixels.chunks_exact(4) {
            if texel[3] == 0 {
                continue;
            }
            seen.insert([texel[0], texel[1], texel[2]]);
        }
        assert_eq!(
            seen.len(),
            1,
            "texture {id} carries {} colours, so a person cannot name it",
            seen.len()
        );
        let colour = *seen.iter().next().unwrap();
        for channel in colour {
            // The viewer presents linear light that the desktop reads as
            // encoded, which moves every value but these two.
            assert!(
                channel == 0 || channel == 255,
                "texture {id} carries {channel}, which the capture route will shift"
            );
        }
        assert_eq!(pixels.len() as u32, width * height * 4);
    }
}

/// A disc payload is a shape: opaque at the centre, absent at the corners, and
/// partly covered at its edge.
#[test]
fn a_disc_payload_is_round() {
    let side = LEGIBLE_SIDE as u32;
    let payload = crate::image::disc_payload(side, side, RED);
    let (width, height, pixels) = decoded(&payload);
    let alpha_at = |x: u32, y: u32| pixels[((y * width + x) * 4 + 3) as usize];

    assert_eq!(alpha_at(width / 2, height / 2), 255, "the centre is filled");
    for corner in [
        (0, 0),
        (width - 1, 0),
        (0, height - 1),
        (width - 1, height - 1),
    ] {
        assert_eq!(
            alpha_at(corner.0, corner.1),
            0,
            "a corner of a disc's crop is outside the shape"
        );
    }
    // Analytically covered rather than thresholded: without it the shape reads
    // as a staircase at the magnification the viewer uses.
    assert!(
        pixels
            .chunks_exact(4)
            .any(|texel| texel[3] > 0 && texel[3] < 255),
        "no texel is partly covered, so the edge is hard"
    );
}

/// A block payload fills its whole rectangle.
#[test]
fn a_block_payload_is_opaque_everywhere() {
    let payload = crate::image::block_payload(LEGIBLE_BACKDROP[0] as u32, 4, WHITE);
    let (_, _, pixels) = decoded(&payload);
    assert!(pixels.chunks_exact(4).all(|texel| texel[3] == 255));
}

/// No two parts a person has to tell apart share a texture.
///
/// This is the defect the fixture was built against, stated as an assertion:
/// `rigged` draws `hair`, `hair_highlight` and `hair_back` from **one**
/// texture at nearly one position, so the gate that turns on their order
/// cannot be answered by looking. The deliberate share is `middle` and
/// `under`, which are in different clusters and never touch.
#[test]
fn legible_gives_each_part_a_texture_of_its_own_within_its_cluster() {
    let puppet = parsed("legible");
    for cluster in [
        vec![NL_BACK, NL_MIDDLE, NL_FRONT],
        vec![NL_RESTRICTED, NL_COMPLEMENT],
        vec![NL_BACKDROP, NL_UNDER, NL_OVER],
    ] {
        let textures: BTreeSet<u64> = cluster
            .iter()
            .map(|id| {
                node_by_id(&puppet, *id)["texture"]
                    .as_u64()
                    .expect("a part names a texture")
            })
            .collect();
        assert_eq!(
            textures.len(),
            cluster.len(),
            "two parts of one cluster draw the same picture: {cluster:?}"
        );
    }
    assert_eq!(
        node_by_id(&puppet, NL_MIDDLE)["texture"],
        node_by_id(&puppet, NL_UNDER)["texture"],
        "the one deliberate share has gone, and with it the case for two parts to one texture"
    );
}

/// The layout holds the tension the fixture exists to resolve: overlapped
/// enough inside a cluster that order is observable, separated enough between
/// clusters that a part is identified on its own.
#[test]
fn legible_overlaps_within_a_cluster_and_nowhere_else() {
    let puppet = parsed("legible");
    let at = |id| part_box(&puppet, id);

    // Within the draw-order cascade: each square covers a corner of the one
    // before it, and the first and the last do not touch — so every overlap in
    // that cluster is one bluish colour against one yellowish one.
    assert!(overlaps(at(NL_BACK), at(NL_MIDDLE)));
    assert!(overlaps(at(NL_MIDDLE), at(NL_FRONT)));
    assert!(!overlaps(at(NL_BACK), at(NL_FRONT)));

    // Within the group: `over` lies partly on `under` and partly on the
    // backdrop alone, which is what puts the whole comparison inside one
    // square.
    assert!(overlaps(at(NL_UNDER), at(NL_OVER)));
    assert!(
        at(NL_OVER).1[0] > at(NL_UNDER).1[0],
        "`over` reaches past `under`"
    );
    for member in [NL_UNDER, NL_OVER] {
        let (member_min, member_max) = at(member);
        let (backdrop_min, backdrop_max) = at(NL_BACKDROP);
        for axis in 0..2 {
            assert!(
                backdrop_min[axis] < member_min[axis] && member_max[axis] < backdrop_max[axis],
                "a group member reaches past the backdrop, so part of the overlap is composed \
                 over whatever a viewer shows for transparency"
            );
        }
    }

    // Between clusters: nothing from one touches anything from another.
    let clusters = [
        vec![NL_BACK, NL_MIDDLE, NL_FRONT],
        vec![NL_RESTRICTED, NL_COMPLEMENT],
        vec![NL_BACKDROP, NL_UNDER, NL_OVER],
    ];
    for (first, second) in [(0, 1), (0, 2), (1, 2)] {
        for a in &clusters[first] {
            for b in &clusters[second] {
                assert!(!overlaps(at(*a), at(*b)), "clusters touch at {a} and {b}");
            }
        }
    }
    assert!(
        !overlaps(at(NL_RESTRICTED), at(NL_COMPLEMENT)),
        "the two discs touch, so neither shape can be read on its own"
    );
}

/// The two mask entries differ in `invert` and in nothing else, and each mask
/// covers a quarter of its own disc.
///
/// The complement is only obvious if the two masks are the same shape in the
/// same place on their parts: a pair differing in position as well would leave
/// a person comparing two unrelated pictures.
#[test]
fn legible_puts_one_mask_over_each_disc_and_inverts_exactly_one() {
    let puppet = parsed("legible");
    assert_eq!(
        node_by_id(&puppet, NL_RESTRICTED)["masks"],
        json!([{"source": NL_RESTRICTED_CORNER}])
    );
    assert_eq!(
        node_by_id(&puppet, NL_COMPLEMENT)["masks"],
        json!([{"invert": true, "source": NL_COMPLEMENT_CORNER}])
    );

    for (disc, mask) in [
        (NL_RESTRICTED, NL_RESTRICTED_CORNER),
        (NL_COMPLEMENT, NL_COMPLEMENT_CORNER),
    ] {
        assert_eq!(node_by_id(&puppet, mask)["kind"], "part");
        let (disc_min, disc_max) = part_box(&puppet, disc);
        let (mask_min, mask_max) = part_box(&puppet, mask);
        assert_eq!(
            mask_min, disc_min,
            "a mask does not start at its disc's corner"
        );
        for axis in 0..2 {
            assert_eq!(
                mask_max[axis] - mask_min[axis],
                (disc_max[axis] - disc_min[axis]) / 2.0,
                "a mask is not a quarter of its disc's box"
            );
        }
    }
}

/// `legible:flat` differs from `legible` in the composite and in nothing else.
///
/// The gate compares two pictures, so a second difference anywhere would make
/// the comparison answer a question nobody asked.
#[test]
fn legible_flat_differs_from_legible_only_in_where_the_opacity_sits() {
    let grouped = parsed("legible");
    let flat = parsed("legible:flat");

    assert_eq!(grouped["textures"], flat["textures"]);
    assert!(
        grouped.get("parameters").is_none(),
        "a gate fixture is driven by nothing"
    );
    assert!(
        grouped.get("bindings").is_none(),
        "a gate fixture is driven by nothing"
    );

    let group = node_by_id(&grouped, NL_GROUP);
    assert_eq!(group["kind"], "composite");
    assert_eq!(group["opacity"].as_f64(), Some(LEGIBLE_GROUP_OPACITY));
    assert!(
        !array(&flat, "nodes")
            .iter()
            .any(|n| n["id"].as_u64() == Some(NL_GROUP)),
        "`legible:flat` still carries the composite"
    );

    for member in [NL_UNDER, NL_OVER] {
        let inside = node_by_id(&grouped, member);
        let loose = node_by_id(&flat, member);
        assert_eq!(inside["parent"].as_u64(), Some(NL_GROUP));
        assert_eq!(loose["parent"].as_u64(), Some(NR_ROOT));
        assert!(
            inside.get("opacity").is_none(),
            "a member of the group carries none"
        );
        assert_eq!(loose["opacity"].as_f64(), Some(LEGIBLE_GROUP_OPACITY));
        assert_eq!(inside["transform"], loose["transform"]);
        assert_eq!(inside["mesh"], loose["mesh"]);
        assert_eq!(inside["texture"], loose["texture"]);
    }

    // Everything outside the group cluster is the same node.
    for id in [
        NL_BACK,
        NL_MIDDLE,
        NL_FRONT,
        NL_RESTRICTED,
        NL_RESTRICTED_CORNER,
        NL_COMPLEMENT,
        NL_COMPLEMENT_CORNER,
        NL_BACKDROP,
    ] {
        assert_eq!(
            node_by_id(&grouped, id),
            node_by_id(&flat, id),
            "node {id} differs"
        );
    }
}

/// Neither gate fixture carries a blend mode.
///
/// `multiply` and `screen` are arithmetic a person would have to reason about
/// to answer the three questions this fixture is for, and the modes are read
/// elsewhere — `render-variety` uses all three.
#[test]
fn legible_carries_no_blend_mode() {
    for name in ["legible", "legible:flat"] {
        for node in array(&parsed(name), "nodes") {
            assert!(
                node.get("blend_mode").is_none(),
                "{name}: node {} carries a blend mode",
                node["id"]
            );
        }
    }
}
