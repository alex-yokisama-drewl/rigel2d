//! Unit tests for the generator.
//!
//! What they hold is the generator's own contract: determinism, the dimensions
//! it claims to reproduce exactly, and the two traps in the dimension table it
//! is easiest to get silently wrong. **What the output *is* — that it validates
//! and loads, and that the loaded puppet carries the declared dimensions — is
//! not here**: this crate cannot see `rigel-format`, and an assertion written
//! from inside the writer would be the writer agreeing with itself.

use serde_json::Value;

use crate::dimensions::{self, AnimationShape, Dimensions, EndBehaviour, KeyframeShape, Problem};
use crate::distribution;
use crate::mesh;
use crate::rng::Rng;

/// Read `puppet.json` back out of a built archive, as a third party would.
fn structure(bytes: &[u8]) -> Value {
    let mut reader =
        zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).expect("the archive opens");
    let mut entry = reader.by_name("puppet.json").expect("puppet.json is there");
    serde_json::from_reader(&mut entry).expect("puppet.json parses")
}

fn entry_names(bytes: &[u8]) -> Vec<String> {
    let reader =
        zip::ZipArchive::new(std::io::Cursor::new(bytes.to_vec())).expect("the archive opens");
    let mut reader = reader;
    (0..reader.len())
        .map(|index| {
            reader
                .by_index(index)
                .expect("an entry")
                .name()
                .expect("a name")
                .to_string()
        })
        .collect()
}

fn array<'a>(value: &'a Value, key: &str) -> &'a Vec<Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("no `{key}` collection"))
}

// ------------------------------------------------------------ determinism

/// **The whole case for not committing the output.** The same dimensions,
/// twice, byte for byte — which is what lets a digest manifest stand in for the
/// workload, and what makes drift visible.
#[test]
fn the_same_dimensions_produce_the_same_bytes() {
    let declared = Dimensions::probe();
    let first = crate::build(&declared).expect("buildable");
    let second = crate::build(&declared).expect("buildable");
    assert_eq!(
        first.bytes, second.bytes,
        "two builds of one declaration differ"
    );
    assert_eq!(first.achieved, second.achieved);
}

/// A build is a function of the declaration and nothing else — in particular
/// not of how many builds have run in this process, which a generator holding
/// one sequence across builds would quietly become.
#[test]
fn a_build_is_not_affected_by_one_before_it() {
    let declared = Dimensions::probe();
    let alone = crate::build(&declared).expect("buildable").bytes;
    let _ = crate::build(&Dimensions {
        name: String::from("other"),
        ..declared.clone()
    });
    let after = crate::build(&declared).expect("buildable").bytes;
    assert_eq!(alone, after);
}

/// A different seed is a different workload at the same dimensions. Without
/// this the determinism test above would pass on a generator that ignored the
/// seed entirely.
#[test]
fn the_seed_reaches_the_output() {
    let declared = Dimensions::probe();
    let seeded = Dimensions {
        seed: declared.seed ^ 1,
        ..declared.clone()
    };
    assert_ne!(
        crate::build(&declared).expect("buildable").bytes,
        crate::build(&seeded).expect("buildable").bytes
    );
}

// ------------------------------------------------- the canonical container

#[test]
fn the_archive_is_canonical() {
    let built = crate::build(&Dimensions::probe()).expect("buildable");
    let names = entry_names(&built.bytes);
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted, "entries are sorted by path");
    assert!(
        names.iter().all(|name| !name.ends_with('/')),
        "no directory entries"
    );
    assert!(
        names.iter().all(|name| !name.contains('\\')),
        "no platform path separators"
    );

    let reader = zip::ZipArchive::new(std::io::Cursor::new(built.bytes.clone())).expect("opens");
    let mut reader = reader;
    for index in 0..reader.len() {
        let entry = reader.by_index(index).expect("an entry");
        let name = entry.name().expect("a name").to_string();
        assert_eq!(
            entry.last_modified().map(|time| time.year()),
            Some(1980),
            "{name} carries a time from a clock"
        );
        // Masked past the file-type bits the mode carries above the
        // permissions: `0o100644` is a regular file at `0644`.
        assert_eq!(
            entry.unix_mode().map(|mode| mode & 0o7777),
            Some(0o644),
            "{name} carries a umask"
        );
        let expected = if name.ends_with(".png") {
            zip::CompressionMethod::Stored
        } else {
            zip::CompressionMethod::Deflated
        };
        assert_eq!(
            entry.compression(),
            expected,
            "{name} is compressed wrongly"
        );
    }
}

#[test]
fn every_texture_record_has_a_payload_and_every_payload_a_record() {
    let built = crate::build(&Dimensions::probe()).expect("buildable");
    let puppet = structure(&built.bytes);
    let mut wanted: Vec<String> = array(&puppet, "textures")
        .iter()
        .map(|texture| format!("textures/{}.png", texture["id"].as_u64().expect("an id")))
        .collect();
    wanted.sort();
    let mut found: Vec<String> = entry_names(&built.bytes)
        .into_iter()
        .filter(|name| name.starts_with("textures/"))
        .collect();
    found.sort();
    assert_eq!(wanted, found);
}

#[test]
fn the_json_keys_are_sorted_and_carry_no_whitespace() {
    let built = crate::build(&Dimensions::probe()).expect("buildable");
    let mut reader =
        zip::ZipArchive::new(std::io::Cursor::new(built.bytes.clone())).expect("opens");
    let mut text = String::new();
    {
        use std::io::Read;
        reader
            .by_name("puppet.json")
            .expect("puppet.json")
            .read_to_string(&mut text)
            .expect("read");
    }
    assert!(!text.contains('\n') && !text.contains(": "), "whitespace");
    // serde_json's map is a BTreeMap without `preserve_order`, so sorted keys
    // come for free — asserted because the feature is a dependency away.
    let head = &text[..text.find("\"bindings\"").expect("bindings is a key")];
    assert!(head.contains("\"animations\""), "keys are not sorted");
}

// ----------------------------------------- the dimensions, as emitted

#[test]
fn the_declared_dimensions_are_what_is_emitted() {
    let declared = Dimensions::probe();
    let built = crate::build(&declared).expect("buildable");
    let puppet = structure(&built.bytes);

    let nodes = array(&puppet, "nodes");
    let kinds = |kind: &str| {
        nodes
            .iter()
            .filter(|node| node["kind"] == Value::String(kind.into()))
            .count()
    };
    assert_eq!(kinds("part"), declared.parts, "parts");
    assert_eq!(kinds("composite"), declared.composites, "composites");
    assert_eq!(kinds("cage"), declared.cages(), "cages");
    assert_eq!(
        kinds("chain_deformer"),
        declared.chain_deformers,
        "chain deformers"
    );
    assert_eq!(kinds("physics"), declared.physics_nodes, "physics nodes");
    // The trap: the Nodes row excludes physics, and the tree is the sum.
    assert_eq!(
        nodes.len() - declared.physics_nodes,
        declared.nodes,
        "the Nodes row"
    );
    assert_eq!(nodes.len(), declared.tree_entries(), "tree entries");

    // `masks`, the array, and never the single `mask` a 3.1 file spelled: the
    // canonical writer emits only the array.
    assert_eq!(
        nodes
            .iter()
            .filter(|node| node.get("masks").is_some())
            .count(),
        declared.mask_references,
        "mask references"
    );
    assert!(
        nodes.iter().all(|node| node.get("mask").is_none()),
        "the single `mask` field is the 3.1 spelling and the writer emits only `masks`"
    );
    assert_eq!(
        nodes
            .iter()
            .filter(|node| node["kind"] == Value::String("composite".into())
                && node.get("masks").is_some())
            .count(),
        declared.masked_composites,
        "masked composites"
    );
    assert_eq!(
        nodes
            .iter()
            .filter(|node| node.get("blend_mode").is_some())
            .count(),
        declared.non_normal_blend_modes,
        "non-normal blend modes"
    );

    let vertices: usize = nodes
        .iter()
        .filter_map(|node| node.get("mesh"))
        .map(|mesh| array(mesh, "vertices").len())
        .sum();
    let triangles: usize = nodes
        .iter()
        .filter_map(|node| node.get("mesh"))
        .map(|mesh| array(mesh, "triangles").len())
        .sum();
    assert_eq!(vertices, declared.vertices, "vertices");
    assert_eq!(triangles, declared.triangles, "triangles");

    assert_eq!(array(&puppet, "parameters").len(), declared.parameters);
    assert_eq!(array(&puppet, "bindings").len(), declared.bindings);
    // **A share of the row above rather than an addition to it**, which the two
    // assertions together are what hold: a generator appending the opacity
    // bindings would satisfy this one and overshoot the one before it.
    assert_eq!(
        array(&puppet, "bindings")
            .iter()
            .filter(|binding| binding["kind"] == Value::String("opacity".into()))
            .count(),
        declared.opacity_bindings,
        "opacity bindings"
    );
    assert_eq!(
        array(&puppet, "channel_mappings").len(),
        declared.channel_mappings
    );
    assert_eq!(array(&puppet, "textures").len(), declared.textures.count);

    let pixels: u64 = array(&puppet, "textures")
        .iter()
        .map(|texture| {
            let size = array(texture, "authored_size");
            size[0].as_u64().expect("a width") * size[1].as_u64().expect("a height")
        })
        .sum();
    assert_eq!(pixels, declared.textures.authored_pixels, "source artwork");
    assert_eq!(
        pixels * declared.textures.bytes_per_pixel,
        declared.textures.resident_bytes(),
        "GPU-resident texture bytes"
    );

    let animations = array(&puppet, "animations");
    assert_eq!(animations.len(), declared.animations.len());
    for (animation, shape) in animations.iter().zip(&declared.animations) {
        let tracks = array(animation, "tracks");
        assert_eq!(tracks.len(), shape.tracks, "tracks per animation");
        let keyframes: usize = tracks
            .iter()
            .map(|track| array(track, "keyframes").len())
            .sum();
        if let KeyframeShape::Corpus { total, peak, .. } = shape.keyframes {
            assert_eq!(keyframes, total, "keyframes per animation");
            let longest = tracks
                .iter()
                .map(|track| array(track, "keyframes").len())
                .max()
                .expect("a track");
            assert_eq!(longest, peak, "the longest track");
        }
    }
}

/// Every reference a stored puppet carries is by stable identifier
/// ([I3](../../../docs/invariants.md)), and every one of them resolves.
#[test]
fn every_reference_resolves_by_identifier() {
    let built = crate::build(&Dimensions::probe()).expect("buildable");
    let puppet = structure(&built.bytes);

    let mut known: Vec<u64> = Vec::new();
    let mut collect = |value: &Value| {
        if let Some(id) = value.get("id").and_then(Value::as_u64) {
            known.push(id);
        }
    };
    for collection in ["nodes", "parameters", "bindings", "textures", "animations"] {
        for item in array(&puppet, collection) {
            collect(item);
            // `joints` among them: a joint carries an identifier of its own,
            // and it is drawn from the same counter every other entity is.
            for nested in ["joints", "keypoints", "tracks"] {
                if let Some(items) = item.get(nested).and_then(Value::as_array) {
                    for inner in items {
                        collect(inner);
                    }
                }
            }
        }
    }
    collect(&puppet);
    for item in array(&puppet, "channel_mappings") {
        collect(item);
    }

    let high_water = puppet["high_water_mark"].as_u64().expect("a mark");
    assert!(
        known.iter().all(|id| *id > 0 && *id <= high_water),
        "an identifier is zero or above the high-water mark"
    );
    let mut sorted = known.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), known.len(), "identifiers are not unique");

    let resolves = |id: u64| id == 0 || known.contains(&id);
    assert!(resolves(puppet["root"].as_u64().expect("a root")));
    for node in array(&puppet, "nodes") {
        for key in ["parent", "texture", "mask", "output"] {
            if let Some(reference) = node.get(key).and_then(Value::as_u64) {
                assert!(resolves(reference), "{key} does not resolve");
            }
        }
    }
    for binding in array(&puppet, "bindings") {
        for key in ["parameter", "target"] {
            assert!(resolves(binding[key].as_u64().expect("a reference")));
        }
    }
}

/// A parameter carries at most one base driver, so the channel mappings and the
/// physics outputs must name disjoint parameters.
#[test]
fn no_parameter_carries_two_base_drivers() {
    let built = crate::build(&Dimensions::probe()).expect("buildable");
    let puppet = structure(&built.bytes);
    let mut driven: Vec<u64> = array(&puppet, "channel_mappings")
        .iter()
        .map(|mapping| mapping["parameter"].as_u64().expect("a parameter"))
        .collect();
    driven.extend(
        array(&puppet, "nodes")
            .iter()
            .filter_map(|node| node.get("output").and_then(Value::as_u64))
            .filter(|id| *id != 0),
    );
    let count = driven.len();
    driven.sort_unstable();
    driven.dedup();
    assert_eq!(count, driven.len(), "a parameter carries two base drivers");
}

/// Every generated mapping carries one channel and one response curve per
/// axis of the parameter it feeds, and every curve is a function over a
/// domain: at least two points, ascending strictly by input.
///
/// Worth asserting here rather than relying on the validator alone, because
/// the parameters a mapping lands on are the first ones built — which are the
/// **two-dimensional** ones — so the generator reaches the two-axis case on
/// every workload and would otherwise be where a one-entry generator hid.
#[test]
fn every_mapping_carries_one_entry_per_axis_and_a_curve_over_a_domain() {
    let built = crate::build(&Dimensions::probe()).expect("buildable");
    let puppet = structure(&built.bytes);
    let axes: std::collections::BTreeMap<u64, usize> = array(&puppet, "parameters")
        .iter()
        .map(|p| {
            (
                p["id"].as_u64().expect("an identifier"),
                array(p, "axes").len(),
            )
        })
        .collect();

    let mut two_dimensional = 0;
    for mapping in array(&puppet, "channel_mappings") {
        let declared = axes[&mapping["parameter"].as_u64().expect("a parameter")];
        if declared == 2 {
            two_dimensional += 1;
        }
        assert_eq!(array(mapping, "channel").len(), declared);
        let curves = array(mapping, "response_curve");
        assert_eq!(curves.len(), declared);
        for curve in curves {
            let points = array(curve, "points");
            assert!(points.len() >= 2, "a curve of fewer than two points");
            assert!(
                points.windows(2).all(|pair| {
                    pair[1][0].as_f64().expect("an input") > pair[0][0].as_f64().expect("an input")
                }),
                "a curve's points do not ascend strictly by input"
            );
        }
    }
    assert!(
        two_dimensional > 0,
        "no generated mapping feeds a two-dimensional parameter, so this asserts \
         nothing about the case the per-axis shape exists for"
    );
}

/// An animation carries at most one track per parameter — which is also why a
/// track count can never exceed a parameter count.
#[test]
fn an_animation_carries_at_most_one_track_per_parameter() {
    let built = crate::build(&Dimensions::probe()).expect("buildable");
    let puppet = structure(&built.bytes);
    for animation in array(&puppet, "animations") {
        let mut driven: Vec<u64> = array(animation, "tracks")
            .iter()
            .map(|track| track["parameter"].as_u64().expect("a parameter"))
            .collect();
        let count = driven.len();
        driven.sort_unstable();
        driven.dedup();
        assert_eq!(count, driven.len());
    }
}

/// Keyframes ordered in time, values inside the parameter's range, a Bézier
/// segment's control times inside the segment, and no interpolation mode on a
/// track's last keyframe.
#[test]
fn the_tracks_are_well_formed() {
    let built = crate::build(&Dimensions::probe()).expect("buildable");
    let puppet = structure(&built.bytes);
    let ranges: std::collections::BTreeMap<u64, Vec<(f64, f64)>> = array(&puppet, "parameters")
        .iter()
        .map(|parameter| {
            let id = parameter["id"].as_u64().expect("an id");
            let axes = array(parameter, "axes")
                .iter()
                .map(|axis| {
                    let range = array(axis, "range");
                    (
                        range[0].as_f64().expect("a low"),
                        range[1].as_f64().expect("a high"),
                    )
                })
                .collect();
            (id, axes)
        })
        .collect();

    for animation in array(&puppet, "animations") {
        for track in array(animation, "tracks") {
            let axes = &ranges[&track["parameter"].as_u64().expect("a parameter")];
            let keyframes = array(track, "keyframes");
            let mut previous = f64::NEG_INFINITY;
            for (at, keyframe) in keyframes.iter().enumerate() {
                let time = keyframe["time"].as_f64().expect("a time");
                assert!(time > previous, "keyframes are not ordered in time");
                previous = time;

                let value = array(keyframe, "value");
                assert_eq!(value.len(), axes.len(), "one coordinate per axis");
                for (coordinate, (low, high)) in value.iter().zip(axes) {
                    let coordinate = coordinate.as_f64().expect("a coordinate");
                    assert!(coordinate >= *low && coordinate <= *high, "out of range");
                }

                let last = at + 1 == keyframes.len();
                assert!(
                    !last || keyframe.get("interpolation").is_none(),
                    "the last keyframe of a track opens no segment"
                );
                if keyframe.get("interpolation") == Some(&Value::String("bezier".into())) {
                    let next = keyframes[at + 1]["time"].as_f64().expect("a time");
                    let controls = array(keyframe, "control_points");
                    assert_eq!(controls.len(), 2);
                    for control in controls {
                        let at = control["time"].as_f64().expect("a time");
                        assert!(
                            at >= time && at <= next,
                            "a control time leaves its segment"
                        );
                        assert_eq!(array(control, "value").len(), axes.len());
                    }
                } else {
                    assert!(
                        keyframe.get("control_points").is_none(),
                        "control points without a Bézier segment"
                    );
                }
            }
        }
    }
}

// ----------------------------------------------- the keyframe distribution

/// **The trap the brief names as the one most likely to be got wrong
/// silently.** A flat median emits about half the keyframe data a real
/// animation holds, so the draw has to come from the corpus distribution and
/// its total has to land on the declared figure.
#[test]
fn the_keyframe_draw_keeps_the_floor_and_reaches_the_total() {
    let mut rng = Rng::new(crate::DEFAULT_SEED);
    let drawn = distribution::keyframes_per_track(&mut rng, 54, 284, 67, Some(3));
    assert_eq!(drawn.counts.iter().sum::<usize>(), 284);
    assert_eq!(drawn.counts.iter().copied().max(), Some(67));
    assert_eq!(drawn.median, 3.0, "the median is the corpus floor");
    let flat: usize = 54 * 3;
    assert!(
        drawn.counts.iter().sum::<usize>() > flat,
        "a flat median would emit {flat}, which is the shape this test exists to refuse"
    );
}

/// The histogram's own shape: a floor carrying most of the tracks, and a thin
/// tail carrying the data. Asserted on a large draw so the figures are the
/// distribution's rather than one sample's.
#[test]
fn the_draw_has_the_corpus_shape() {
    let mut rng = Rng::new(crate::DEFAULT_SEED);
    let tracks = 4000;
    let drawn = distribution::keyframes_per_track(&mut rng, tracks, tracks * 5, 67, None);
    let floor = drawn.counts.iter().filter(|count| **count <= 3).count() as f64 / tracks as f64;
    assert!(
        (0.55..0.68).contains(&floor),
        "{floor} of tracks at the floor, against the corpus's 0.61"
    );
    assert_eq!(drawn.median, 3.0);
}

/// A declared median is reproduced **exactly**, at both track parities and
/// over many draws — not left wherever one draw happened to put it, which is
/// what a `platform.md` row stated as a median needs.
#[test]
fn a_declared_median_is_reproduced_exactly() {
    let mut rng = Rng::new(crate::DEFAULT_SEED);
    for tracks in [41usize, 42, 54, 200] {
        for round in 0..40 {
            let total = tracks * 5 + round;
            let drawn = distribution::keyframes_per_track(&mut rng, tracks, total, 67, Some(3));
            assert_eq!(drawn.counts.iter().sum::<usize>(), total, "{tracks} tracks");
            assert_eq!(drawn.median, 3.0, "{tracks} tracks, {total} keyframes");
            assert_eq!(drawn.counts.iter().copied().max(), Some(67));
        }
    }
}

#[test]
fn a_flat_shape_puts_the_same_count_on_every_track() {
    let declared = Dimensions {
        animations: vec![AnimationShape {
            tracks: 4,
            seconds: 2.0,
            keyframes: KeyframeShape::Flat { per_track: 9 },
            end_behaviour: EndBehaviour::Hold,
        }],
        ..Dimensions::probe()
    };
    let built = crate::build(&declared).expect("buildable");
    let puppet = structure(&built.bytes);
    for track in array(&array(&puppet, "animations")[0], "tracks") {
        assert_eq!(array(track, "keyframes").len(), 9);
    }
}

#[test]
fn one_keyframe_per_frame_is_a_frame_count_plus_one() {
    assert!(matches!(
        KeyframeShape::per_frame(60.0, 60.0),
        KeyframeShape::Flat { per_track: 3601 }
    ));
}

// ----------------------------------------------------------------- meshes

#[test]
fn a_mesh_carries_exactly_what_it_was_built_to() {
    for (vertices, triangles) in [(4, 3), (38, 55), (40, 60), (120, 176)] {
        let built = mesh::disc(vertices, triangles, 100.0, 80.0);
        assert_eq!(built.vertices.len(), vertices);
        assert_eq!(built.triangles.len(), triangles);
        for face in &built.triangles {
            for index in face {
                assert!(
                    *index < vertices,
                    "a triangle names a vertex that is not there"
                );
            }
            assert!(
                face[0] != face[1] && face[1] != face[2] && face[0] != face[2],
                "a degenerate triangle"
            );
        }
    }
}

/// The corpus ratio is about 1.47 triangles per vertex, which a rectangular
/// grid cannot reach at these mesh sizes. This is the assertion that would fail
/// if the mesh builder were replaced by one.
#[test]
fn a_mesh_reaches_the_corpus_triangle_ratio() {
    let vertices = 3_200;
    let parts = 85;
    let most = mesh::most_triangles(vertices, parts);
    assert!(
        most >= 4_700,
        "{most} triangles over {vertices} vertices in {parts} parts, against a corpus 4700"
    );
}

#[test]
fn a_share_is_exact_and_even() {
    let share = mesh::share(3_200, 85);
    assert_eq!(share.iter().sum::<usize>(), 3_200);
    let (low, high) = (
        *share.iter().min().expect("a part"),
        *share.iter().max().expect("a part"),
    );
    assert!(high - low <= 1, "the share is not even");
}

// --------------------------------------------------------------- textures

#[test]
fn the_artwork_total_is_reproduced_exactly() {
    for (count, pixels) in [
        (4u64, 40_000u64),
        (85, 25_000_000),
        (300, 75_000_000),
        (1, 65_536),
    ] {
        let sizes = crate::image::texture_sizes(count as usize, pixels)
            .unwrap_or_else(|| panic!("{count} textures over {pixels} pixels is not tileable"));
        assert_eq!(sizes.len(), count as usize);
        let total: u64 = sizes
            .iter()
            .map(|size| u64::from(size[0]) * u64::from(size[1]))
            .sum();
        assert_eq!(total, pixels, "the artwork total drifted");
        for size in &sizes {
            assert!(size[0] >= 1 && size[1] >= 1);
            assert!(
                size[0] <= 16_384 && size[1] <= 16_384,
                "a side is too large"
            );
        }
    }
}

// ------------------------------------------------- the configuration rows

/// Every blend mode emitted is one of the two tokens beside `normal`, and
/// **both of them appear** — a workload carrying one would leave the other out
/// of every figure measured against it.
///
/// `normal` is never written: it is the absent form, and absence is the one
/// stored form of a default.
#[test]
fn every_blend_mode_is_a_token_the_format_lists_and_both_are_used() {
    let built = crate::build(&Dimensions::reference()).expect("buildable");
    let puppet = structure(&built.bytes);
    let found: Vec<&str> = array(&puppet, "nodes")
        .iter()
        .filter_map(|node| node.get("blend_mode").and_then(Value::as_str))
        .collect();
    assert_eq!(
        found.len(),
        Dimensions::reference().non_normal_blend_modes,
        "the non-normal blend-mode row"
    );
    assert!(
        found
            .iter()
            .all(|mode| ["multiply", "screen"].contains(mode)),
        "a blend mode outside what docs/format.md lists: {found:?}"
    );
    for wanted in ["multiply", "screen"] {
        assert!(
            found.contains(&wanted),
            "no node carries {wanted}, so no figure measured here covers it"
        );
    }
}

/// None of the three members only a drawing node may carry appears on a kind
/// that draws nothing of its own, which the validator refuses outright.
#[test]
fn only_a_part_or_a_composite_carries_a_blend_mode_or_a_mask() {
    let built = crate::build(&Dimensions::probe()).expect("buildable");
    let puppet = structure(&built.bytes);
    for node in array(&puppet, "nodes") {
        let kind = node["kind"].as_str().expect("a kind");
        if kind == "part" || kind == "composite" {
            continue;
        }
        for member in ["opacity", "blend_mode", "masks", "mask"] {
            assert!(
                node.get(member).is_none(),
                "a {kind} carries {member}, which draws nothing of its own"
            );
        }
    }
}

/// **The composites install cannot flatten**, counted out of the emitted file
/// against the rule `docs/evaluation.md` states: a mask on it, a blend mode, or
/// an opacity binding naming it.
///
/// *Offscreen passes per frame* is an outcome rather than a row a writer emits,
/// so this is as far as this crate can go — the row itself is asserted against
/// a recorded frame in `crates/rigel-runtime/tests/acceptance/`, which is the
/// only place a frame exists.
#[test]
fn the_composites_kept_open_are_the_three_reasons_together() {
    for declared in [
        Dimensions::probe(),
        Dimensions::reference(),
        Dimensions::stress(),
    ] {
        let built = crate::build(&declared).expect("buildable");
        let puppet = structure(&built.bytes);
        let drivable: Vec<u64> = array(&puppet, "bindings")
            .iter()
            .filter(|binding| binding["kind"] == Value::String("opacity".into()))
            .filter_map(|binding| binding["target"].as_u64())
            .collect();
        let open = array(&puppet, "nodes")
            .iter()
            .filter(|node| node["kind"] == Value::String("composite".into()))
            .filter(|node| {
                node.get("masks").is_some()
                    || node.get("blend_mode").is_some()
                    || node["id"].as_u64().is_some_and(|id| drivable.contains(&id))
            })
            .count();
        assert_eq!(
            open,
            declared.unflattened_composites(),
            "{}: composites install cannot flatten",
            declared.name
        );
        assert_eq!(
            built.achieved.unflattened_composites,
            declared.unflattened_composites(),
            "{}: what the builder reports it left open",
            declared.name
        );
    }
}

/// **The selector group, and the clause that is the whole of it.** Options
/// under one parent, every one fully transparent except the selected one, each
/// visible at its own keypoint.
///
/// A group whose options were invisible at every keypoint would be removed by
/// an install-time test that reads what a puppet can reach, and would make the
/// row useless. So the assertion is not *they are mostly transparent* but *each
/// one is opaque at a keypoint of its own, and no two share one*.
#[test]
fn every_selector_option_is_visible_at_a_keypoint_of_its_own() {
    for declared in [Dimensions::probe(), Dimensions::stress()] {
        let built = crate::build(&declared).expect("buildable");
        let puppet = structure(&built.bytes);
        let options = declared.selector_group;
        assert!(options > 0, "{} declares no selector group", declared.name);

        let selector = declared.selector_parameter().expect("a selector parameter");
        let parameter = &array(&puppet, "parameters")[selector];
        assert_eq!(
            array(parameter, "keypoints").len(),
            options,
            "{}: one keypoint per option",
            declared.name
        );
        let parameter_id = parameter["id"].as_u64().expect("an identifier");

        let group: Vec<&Value> = array(&puppet, "bindings")
            .iter()
            .filter(|binding| {
                binding["kind"] == Value::String("opacity".into())
                    && binding["parameter"].as_u64() == Some(parameter_id)
            })
            .collect();
        assert_eq!(
            group.len(),
            options,
            "{}: one opacity binding per option",
            declared.name
        );

        // One parent for the lot.
        let targets: Vec<u64> = group
            .iter()
            .map(|binding| binding["target"].as_u64().expect("a target"))
            .collect();
        let parents: std::collections::BTreeSet<u64> = array(&puppet, "nodes")
            .iter()
            .filter(|node| node["id"].as_u64().is_some_and(|id| targets.contains(&id)))
            .map(|node| node["parent"].as_u64().expect("a parent"))
            .collect();
        assert_eq!(
            parents.len(),
            1,
            "{}: the options sit under {} parents",
            declared.name,
            parents.len()
        );

        // And each is opaque at exactly one keypoint, no two of them the same.
        let mut visible_at: Vec<usize> = Vec::with_capacity(options);
        for binding in &group {
            let values = array(binding, "values");
            assert_eq!(
                values.len(),
                options,
                "{}: one value per keypoint",
                declared.name
            );
            let opaque: Vec<usize> = values
                .iter()
                .enumerate()
                .filter(|(_, value)| value.as_f64() != Some(0.0))
                .map(|(at, _)| at)
                .collect();
            assert_eq!(
                opaque.len(),
                1,
                "{}: an option visible at {} keypoints, and every option must be \
                 reachable at exactly one",
                declared.name,
                opaque.len()
            );
            visible_at.push(opaque[0]);
        }
        let distinct: std::collections::BTreeSet<usize> = visible_at.iter().copied().collect();
        assert_eq!(
            distinct.len(),
            options,
            "{}: two options share a keypoint, so one of them is never the selected one",
            declared.name
        );
    }
}

// ------------------------------------------------------------- deformers

/// Every generated cage carries the declared grid, and nothing else that would
/// make it a mesh: a cage's rest points are derived from `rows`, `columns` and
/// `extent`, never stored.
#[test]
fn every_cage_carries_the_declared_resolution_and_no_points() {
    let declared = Dimensions::reference();
    let built = crate::build(&declared).expect("buildable");
    let puppet = structure(&built.bytes);
    let cages: Vec<&Value> = array(&puppet, "nodes")
        .iter()
        .filter(|node| node["kind"] == Value::String("cage".into()))
        .collect();
    assert_eq!(cages.len(), declared.cages());
    for cage in cages {
        assert_eq!(cage["rows"].as_u64(), Some(declared.cage_rows), "rows");
        assert_eq!(
            cage["columns"].as_u64(),
            Some(declared.cage_columns),
            "columns"
        );
        assert_eq!(array(cage, "extent").len(), 2, "an extent on both axes");
        for key in ["mesh", "points", "vertices"] {
            assert!(cage.get(key).is_none(), "a cage carries no `{key}`");
        }
    }
}

/// Every generated chain deformer carries the declared joints, each with an
/// identifier and a rest position, and **nothing stores a length**: a joint's
/// length is the rest length of the link that leaves it.
#[test]
fn every_chain_carries_the_declared_joints_and_no_length() {
    let declared = Dimensions::reference();
    let built = crate::build(&declared).expect("buildable");
    let puppet = structure(&built.bytes);
    let chains: Vec<&Value> = array(&puppet, "nodes")
        .iter()
        .filter(|node| node["kind"] == Value::String("chain_deformer".into()))
        .collect();
    assert_eq!(chains.len(), declared.chain_deformers);
    for chain in chains {
        let joints = array(chain, "joints");
        assert_eq!(joints.len(), declared.joints_per_chain, "joints");
        for joint in joints {
            assert!(joint.get("id").and_then(Value::as_u64).is_some());
            assert_eq!(array(joint, "position").len(), 2);
            assert!(joint.get("length").is_none(), "a joint stores no length");
        }
        // Every link is above the floor `docs/format.md` states — far above,
        // since the spacing is uniform and nothing here is degenerate.
        for pair in joints.windows(2) {
            let at = |joint: &Value| {
                let p = array(joint, "position");
                [
                    p[0].as_f64().expect("a number"),
                    p[1].as_f64().expect("a number"),
                ]
            };
            let (a, b) = (at(&pair[0]), at(&pair[1]));
            let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            assert!(
                (length as f32).is_normal(),
                "a link at {length} is degenerate"
            );
        }
    }
}

/// **The declared nesting depth is reached exactly**, by the emitted tree's own
/// parent links rather than by the layout's intention.
///
/// Walked here out of `puppet.json` as a stranger would, so that the figure the
/// builder reports and the figure the file carries are two readings rather than
/// one.
#[test]
fn the_deformer_columns_reach_the_declared_nesting_depth() {
    for declared in [
        Dimensions::probe(),
        Dimensions::reference(),
        Dimensions::stress(),
    ] {
        let built = crate::build(&declared).expect("buildable");
        let puppet = structure(&built.bytes);
        let nodes = array(&puppet, "nodes");
        let kind_of = |id: u64| {
            nodes
                .iter()
                .find(|node| node["id"].as_u64() == Some(id))
                .map(|node| node["kind"].as_str().expect("a kind").to_string())
        };
        let mut deepest = 0usize;
        for node in nodes {
            let mut found = 0usize;
            let mut at = node["id"].as_u64().expect("an identifier");
            while let Some(kind) = kind_of(at) {
                if kind == "cage" || kind == "chain_deformer" {
                    found += 1;
                }
                at = nodes
                    .iter()
                    .find(|candidate| candidate["id"].as_u64() == Some(at))
                    .and_then(|candidate| candidate["parent"].as_u64())
                    .unwrap_or(0);
                if at == 0 {
                    break;
                }
            }
            deepest = deepest.max(found);
        }
        assert_eq!(
            deepest, declared.deformer_nesting,
            "{} does not nest its deformers as declared",
            declared.name
        );
        assert_eq!(
            built.achieved.deformer_nesting, declared.deformer_nesting,
            "{} reports a nesting depth it did not emit",
            declared.name
        );
    }
}

/// A chain deformer hangs **beneath** a cage, which is the arrangement the
/// format describes — a cage over a region and a chain for one long thin thing
/// within it. The column layout is what produces it, by taking the feet first.
#[test]
fn a_chain_deformer_sits_beneath_a_cage() {
    let built = crate::build(&Dimensions::reference()).expect("buildable");
    let puppet = structure(&built.bytes);
    let nodes = array(&puppet, "nodes");
    let beneath_a_cage = nodes
        .iter()
        .filter(|node| node["kind"] == Value::String("chain_deformer".into()))
        .filter(|chain| {
            let parent = chain["parent"].as_u64().expect("a parent");
            nodes
                .iter()
                .any(|node| node["id"].as_u64() == Some(parent) && node["kind"] == "cage")
        })
        .count();
    assert!(beneath_a_cage > 0, "no chain deformer is under a cage");
}

// ------------------------------------------------- refusing a declaration

/// **The arithmetic that cannot be satisfied is refused before anything is
/// written**, and named, rather than being met part-way through a build.
#[test]
fn a_track_count_above_the_parameter_count_is_refused() {
    let declared = Dimensions {
        parameters: 8,
        animations: vec![AnimationShape {
            tracks: 12,
            seconds: 2.0,
            keyframes: KeyframeShape::Flat { per_track: 3 },
            end_behaviour: EndBehaviour::Loop,
        }],
        ..Dimensions::probe()
    };
    assert_eq!(
        crate::build(&declared).err().expect("refused"),
        vec![Problem::MoreTracksThanParameters {
            animation: 0,
            tracks: 12,
            parameters: 8,
        }]
    );
}

#[test]
fn a_triangle_row_no_mesh_can_carry_is_refused() {
    let declared = Dimensions {
        vertices: 180,
        triangles: 100_000,
        ..Dimensions::probe()
    };
    assert!(
        crate::build(&declared)
            .err()
            .expect("refused")
            .iter()
            .any(|problem| matches!(problem, Problem::TooManyTriangles { .. }))
    );
}

/// **Every workload carries both deformer kinds.** A split leaving no cage is
/// arithmetic over the declared rows, so it is refused rather than emitted.
#[test]
fn a_deformer_split_leaving_no_cage_is_refused() {
    let declared = Dimensions {
        chain_deformers: Dimensions::probe().deformers(),
        ..Dimensions::probe()
    };
    assert!(
        crate::build(&declared)
            .err()
            .expect("refused")
            .iter()
            .any(|problem| matches!(problem, Problem::DeformersDoNotCover { .. }))
    );
}

/// **A row stated as a share of another, declared above it.** Four rows of the
/// table are shares and none is additional to what it divides, so each is
/// arithmetic over two declared figures rather than a judgement — and a
/// workload emitted from one would reproduce neither row.
#[test]
fn a_share_declared_above_the_row_it_divides_is_refused() {
    let declarations = [
        // More masked composites than mask references to be a share of.
        Dimensions {
            masked_composites: Dimensions::probe().mask_references + 1,
            ..Dimensions::probe()
        },
        // More opacity bindings than bindings.
        Dimensions {
            opacity_bindings: Dimensions::probe().bindings + 1,
            ..Dimensions::probe()
        },
        // More blend modes than nodes that may carry one.
        Dimensions {
            non_normal_blend_modes: 999,
            ..Dimensions::probe()
        },
        // More selector options than parts.
        Dimensions {
            selector_group: Dimensions::probe().parts + 1,
            ..Dimensions::probe()
        },
        // And the one that is not a row: more composites kept unflattened than
        // there are composites to keep open.
        Dimensions {
            masked_composites: Dimensions::probe().mask_references,
            mask_references: Dimensions::probe().mask_references,
            composites: 2,
            ..Dimensions::probe()
        },
    ];
    for declared in declarations {
        let problems = crate::build(&declared).err().expect("refused");
        assert!(
            problems
                .iter()
                .any(|problem| matches!(problem, Problem::ShareExceedsItsRow { .. })),
            "not refused as a share above its row: {problems:?}"
        );
    }
}

/// A row that has to supply a reason for a composite to stay unflattened, and
/// does not leave enough to go round once its other claims are taken out.
///
/// *Offscreen passes per frame* is an **outcome**, so a declaration whose
/// opacity row is entirely spent on a selector group leaves nothing to keep a
/// composite open and could not reach the figure the table states.
#[test]
fn a_row_too_small_to_keep_its_composites_open_is_refused() {
    let probe = Dimensions::probe();
    let declarations = [
        // Every opacity binding spent on the selector group.
        Dimensions {
            opacity_bindings: probe.selector_group,
            ..Dimensions::probe()
        },
        // No blend mode left for the composites that need one.
        Dimensions {
            masked_composites: 2,
            non_normal_blend_modes: 0,
            ..Dimensions::probe()
        },
    ];
    for declared in declarations {
        let problems = crate::build(&declared).err().expect("refused");
        assert!(
            problems
                .iter()
                .any(|problem| matches!(problem, Problem::ShortOfWhatKeepsACompositeOpen { .. })),
            "not refused as short of what keeps a composite open: {problems:?}"
        );
    }
}

/// A nesting depth deeper than there are deformers to stack cannot be reached
/// by any arrangement of them.
#[test]
fn a_nesting_depth_no_arrangement_reaches_is_refused() {
    let declared = Dimensions {
        deformer_nesting: 99,
        ..Dimensions::probe()
    };
    assert!(
        crate::build(&declared)
            .err()
            .expect("refused")
            .iter()
            .any(|problem| matches!(problem, Problem::DeformersBelowNesting { .. }))
    );
}

/// A grid or a chain below the floor `docs/format.md` states would emit a file
/// the validator refuses, so the declaration is refused first.
#[test]
fn a_deformer_below_the_formats_floor_is_refused() {
    for declared in [
        Dimensions {
            cage_rows: 1,
            ..Dimensions::probe()
        },
        Dimensions {
            cage_columns: 0,
            ..Dimensions::probe()
        },
        Dimensions {
            joints_per_chain: 1,
            ..Dimensions::probe()
        },
    ] {
        assert!(
            crate::build(&declared)
                .err()
                .expect("refused")
                .iter()
                .any(|problem| matches!(problem, Problem::BelowTheFormatsFloor { .. }))
        );
    }
}

#[test]
fn every_problem_is_reported_at_once() {
    let declared = Dimensions {
        parts: 40,
        nodes: 4,
        physics_outputs: 99,
        ..Dimensions::probe()
    };
    let problems = crate::build(&declared).err().expect("refused");
    assert!(problems.len() > 1, "{problems:?}");
}

#[test]
fn a_problem_says_what_disagrees() {
    let problem = Problem::MoreTracksThanParameters {
        animation: 0,
        tracks: 54,
        parameters: 42,
    };
    let said = problem.to_string();
    assert!(said.contains("54") && said.contains("42"), "{said}");
}

// -------------------------------------------------------------------- rng

/// SplitMix64 against the reference sequence for seed zero, so that a change to
/// the generator is a changed test rather than a silently different corpus.
#[test]
fn the_sequence_is_splitmix64() {
    let mut rng = Rng::new(0);
    assert_eq!(rng.next_u64(), 0xE220_A839_7B1D_CDAF);
    assert_eq!(rng.next_u64(), 0x6E78_9E6A_A1B9_65F4);
    assert_eq!(rng.next_u64(), 0x06C4_5D18_8009_454F);
}

#[test]
fn a_real_stays_inside_its_range() {
    let mut rng = Rng::new(crate::DEFAULT_SEED);
    for _ in 0..1000 {
        let value = rng.real(0.0, 1.0);
        assert!((0.0..=1.0).contains(&value), "{value}");
    }
}

// -------------------------------------------- the two committed declarations

/// Neither declaration may be refused. **A refusal here is a finding about
/// `docs/requirements/platform.md`'s dimension table, not something to work
/// around** — two of its rows were found impossible exactly this way.
#[test]
fn the_committed_declarations_are_buildable() {
    for declared in [Dimensions::reference(), Dimensions::stress()] {
        let problems = declared.problems();
        assert!(
            problems.is_empty(),
            "{} is refused: {problems:?}",
            declared.name
        );
    }
}

/// The relations `platform.md` states **about** its rows, rather than the rows
/// themselves. Each is a way to declare a workload that is internally wrong
/// while every individual figure looks right.
#[test]
fn the_committed_declarations_hold_the_tables_own_relations() {
    for declared in [Dimensions::reference(), Dimensions::stress()] {
        let name = &declared.name;

        // *Tracks per animation* equals the *Parameters* row and can never
        // exceed it: a track drives one parameter.
        for (at, animation) in declared.animations.iter().enumerate() {
            assert_eq!(
                animation.tracks, declared.parameters,
                "{name} animation {at} drives a different number of tracks than the \
                 puppet has parameters"
            );
        }

        // *Masks and composites* names both and was measured in one of them,
        // so one figure is read twice — as composites, and as mask references.
        // **Not the offscreen row**, which this assertion's comment used to
        // reach for: that row is an outcome and carries its own figures.
        assert_eq!(
            declared.mask_references, declared.composites,
            "{name} apportions the masks-and-composites figure unevenly"
        );

        // The four rows stated as a **share** of another, none of them
        // additional to what it divides.
        for (share, declared_share, row, total) in [
            (
                "masked composites",
                declared.masked_composites,
                "mask references",
                declared.mask_references,
            ),
            (
                "opacity bindings",
                declared.opacity_bindings,
                "bindings",
                declared.bindings,
            ),
            (
                "non-normal blend modes",
                declared.non_normal_blend_modes,
                "nodes that draw",
                declared.parts + declared.composites,
            ),
            (
                "selector-group options",
                declared.selector_group,
                "parts",
                declared.parts,
            ),
        ] {
            assert!(
                declared_share <= total,
                "{name} declares {declared_share} {share} against {total} {row}"
            );
        }

        // *Offscreen passes per frame* is an outcome of the three rows above
        // it, and the composites have to hold it — the root included, which
        // carries none of the three.
        assert!(
            declared.unflattened_composites() < declared.composites,
            "{name} cannot keep {} composites unflattened out of {}",
            declared.unflattened_composites(),
            declared.composites
        );
        assert!(
            declared.mask_references + declared.composites <= declared.nodes,
            "{name} puts more masks and composites in the tree than the Nodes row holds"
        );

        // *GPU-resident texture bytes* is four times *Source artwork* in both
        // declared columns, which holds only if nothing is cropped.
        assert_eq!(
            declared.textures.resident_bytes(),
            declared.textures.authored_pixels * 4,
            "{name} breaks the identity the two texture rows already satisfy"
        );

        // The trap the Nodes row states in the row itself.
        assert_eq!(
            declared.tree_entries(),
            declared.nodes + declared.physics_nodes,
            "{name} does not add the physics row to the nodes row"
        );

        // The Nodes row is what the deformer rows come out of, so the parts,
        // the composites and the two deformer kinds account for it exactly. A
        // chain-deformer row that grew without the cage row shrinking would be
        // a tree larger than the row the budgets are stated against.
        assert_eq!(
            declared.parts + declared.composites + declared.cages() + declared.chain_deformers,
            declared.nodes,
            "{name}'s kinds do not account for the Nodes row"
        );
    }
}

/// `platform.md` states the reference column at the corpus median and the
/// stress column above the largest rig measured, so no row may fall back.
#[test]
fn stress_is_above_reference_on_every_row() {
    let (reference, stress) = (Dimensions::reference(), Dimensions::stress());
    let rows: &[(&str, usize, usize)] = &[
        ("parts", reference.parts, stress.parts),
        ("nodes", reference.nodes, stress.nodes),
        ("composites", reference.composites, stress.composites),
        (
            "mask references",
            reference.mask_references,
            stress.mask_references,
        ),
        (
            "masked composites",
            reference.masked_composites,
            stress.masked_composites,
        ),
        (
            "non-normal blend modes",
            reference.non_normal_blend_modes,
            stress.non_normal_blend_modes,
        ),
        (
            "physics nodes",
            reference.physics_nodes,
            stress.physics_nodes,
        ),
        ("cages", reference.cages(), stress.cages()),
        (
            "chain deformers",
            reference.chain_deformers,
            stress.chain_deformers,
        ),
        (
            "deformer nesting depth",
            reference.deformer_nesting,
            stress.deformer_nesting,
        ),
        (
            "cage rows",
            reference.cage_rows as usize,
            stress.cage_rows as usize,
        ),
        (
            "cage columns",
            reference.cage_columns as usize,
            stress.cage_columns as usize,
        ),
        (
            "joints per chain",
            reference.joints_per_chain,
            stress.joints_per_chain,
        ),
        ("vertices", reference.vertices, stress.vertices),
        ("triangles", reference.triangles, stress.triangles),
        ("parameters", reference.parameters, stress.parameters),
        ("bindings", reference.bindings, stress.bindings),
        (
            "opacity bindings",
            reference.opacity_bindings,
            stress.opacity_bindings,
        ),
        (
            "largest selector group",
            reference.selector_group,
            stress.selector_group,
        ),
        (
            "animations",
            reference.animations.len(),
            stress.animations.len(),
        ),
        ("textures", reference.textures.count, stress.textures.count),
    ];
    for (what, low, high) in rows {
        assert!(high > low, "stress is not above reference on {what}");
    }
    assert!(stress.textures.authored_pixels > reference.textures.authored_pixels);
}

/// The keyframe rows are per animation and none derives from another. Every
/// animation of a committed declaration carries all three, and the total has to
/// sit inside what the tracks can hold — which is what
/// [`Problem::KeyframeTotalOutOfReach`] refuses, and what the two corrected
/// rows of the table were corrected to satisfy.
#[test]
fn every_committed_animation_declares_a_median_a_longest_and_a_total() {
    for declared in [Dimensions::reference(), Dimensions::stress()] {
        for (at, animation) in declared.animations.iter().enumerate() {
            let KeyframeShape::Corpus {
                total,
                peak,
                median,
            } = animation.keyframes
            else {
                panic!("{} animation {at} is not at corpus density", declared.name);
            };
            let median = median.expect("a declared median");
            assert!(
                median < peak,
                "{} animation {at}: a median of {median} is not below a longest of {peak}",
                declared.name
            );
            assert!(
                total >= animation.tracks * distribution::LEAST_KEYFRAMES
                    && total <= peak * animation.tracks,
                "{} animation {at}: {total} keyframes over {} tracks",
                declared.name,
                animation.tracks
            );
        }
    }
}

// ------------------------------------------------------ the long-animation fixture

/// A refusal here is a finding about the dimension table or about the load
/// limits, exactly as it is for the two `platform.md` columns — not something
/// to shrink the workload until it passes.
#[test]
fn the_long_animation_declaration_is_buildable() {
    let declared = Dimensions::long_animation();
    let problems = declared.problems();
    assert!(
        problems.is_empty(),
        "long-animation is refused: {problems:?}"
    );
}

/// The fixture `docs/requirements/puppet-acceptance.md` describes, read back
/// off the declaration: *an animation of a minute or more at two keyframes and
/// one at a keyframe per frame*.
#[test]
fn long_animation_carries_a_minute_at_two_keyframes_and_one_at_a_keyframe_per_frame() {
    let declared = Dimensions::long_animation();
    let [sparse, dense] = declared.animations.as_slice() else {
        panic!(
            "long-animation carries two animations, not {}",
            declared.animations.len()
        );
    };

    for animation in [sparse, dense] {
        assert!(
            animation.seconds >= 60.0,
            "a minute or more, not {}s",
            animation.seconds
        );
    }
    assert!(
        matches!(sparse.keyframes, KeyframeShape::Flat { per_track: 2 }),
        "the low-density animation is not at two keyframes: {:?}",
        sparse.keyframes
    );
    let KeyframeShape::Flat { per_track } = dense.keyframes else {
        panic!("the dense animation is not flat: {:?}", dense.keyframes);
    };
    // A keyframe per frame over the whole minute, endpoints included.
    assert_eq!(
        per_track,
        (dimensions::LONG_SECONDS * dimensions::LONG_RATE) as usize + 1
    );
}

/// **The dense animation must sit on few tracks**, and what bounds how few is
/// the aggregate keyframe limit rather than anything in the dimension table.
///
/// The figure is restated here rather than read from `limits.rs`, for the
/// reason `image::MOST_PER_SIDE` is: this crate depends on no other crate in
/// the workspace. Nothing about the declaration is derived from it — it is a
/// ceiling the declaration is checked against, which is the other direction
/// from the circular derivation `docs/wip/s3-workload-generator.md` rules out.
#[test]
fn long_animation_stays_under_the_aggregate_keyframe_limit() {
    /// `docs/format.md`, *Load limits*: total keyframes per puppet.
    const TOTAL_KEYFRAMES: usize = 262_144;

    let declared = Dimensions::long_animation();
    let total: usize = declared
        .animations
        .iter()
        .map(|animation| match animation.keyframes {
            KeyframeShape::Flat { per_track } => per_track * animation.tracks,
            KeyframeShape::Corpus { total, .. } => total,
        })
        .sum();
    assert!(
        total < TOTAL_KEYFRAMES,
        "{total} keyframes against a limit of {TOTAL_KEYFRAMES}: the loader would refuse the \
         fixture, which is a finding and not a reason to shrink it"
    );
}

/// The track count is the rig's whole parameter list, and a track drives one
/// parameter. Pinned so that changing [`Dimensions::probe`]'s parameter row
/// fails here rather than as a `MoreTracksThanParameters` at generate time.
#[test]
fn long_animations_tracks_are_the_rigs_parameters() {
    assert_eq!(dimensions::LONG_TRACKS, Dimensions::probe().parameters);
    let declared = Dimensions::long_animation();
    for (at, animation) in declared.animations.iter().enumerate() {
        assert_eq!(
            animation.tracks, declared.parameters,
            "long-animation {at} drives a different number of tracks than the rig has parameters"
        );
    }
}

/// What the writer actually emitted, read back out of `puppet.json` as a third
/// party would. That it *loads* is `TOOL-1`'s, which this crate cannot see.
#[test]
fn long_animation_emits_the_two_animations_it_declares() {
    let declared = Dimensions::long_animation();
    let built = crate::build(&declared).expect("buildable");
    let structure = structure(&built.bytes);
    let animations = array(&structure, "animations");
    assert_eq!(animations.len(), 2);

    let counts: Vec<Vec<usize>> = animations
        .iter()
        .map(|animation| {
            array(animation, "tracks")
                .iter()
                .map(|track| array(track, "keyframes").len())
                .collect()
        })
        .collect();
    assert_eq!(counts[0], vec![2; dimensions::LONG_TRACKS]);
    assert_eq!(counts[1], vec![3_601; dimensions::LONG_TRACKS]);
}

/// The artwork stays near-incompressible, which **nothing in the dimension
/// table watches**.
///
/// The gradient-and-checker pattern this writer started with deflated about a
/// hundred to one: a twenty-five-megapixel workload came to a one-megabyte
/// archive that reproduced every declared row exactly and made every *Puppet
/// load* figure measured against it meaningless. Replacing [`crate::image`]'s
/// pattern with a smooth one again would pass every other assertion in this
/// crate, every row of `TOOL-1`, and `scripts/workloads-check.sh` after one
/// `--record`.
///
/// **The fraction is nine tenths of the raw RGBA8 size**, and it is a floor
/// rather than the figure. At the workload sizes the archives come to within a
/// quarter of a per cent of their declared resident bytes, so a tenth is slack
/// enough for a small image's header and row-filter bytes and still an order of
/// magnitude above anything a smooth pattern reaches. A deflating pattern does
/// not land at 0.8; it lands at 0.01.
///
/// Small deliberately: a few hundred microseconds, so it costs nothing to run
/// on every build.
#[test]
fn payload_is_near_incompressible() {
    const SIDE: u32 = 64;
    let raw = (SIDE as usize) * (SIDE as usize) * 4;
    let payload = crate::image::payload(SIDE, SIDE, crate::DEFAULT_SEED);
    let floor = raw * 9 / 10;
    assert!(
        payload.len() >= floor,
        "a {SIDE}x{SIDE} payload compressed to {} bytes against {raw} raw — below the \
         {floor}-byte floor, so the artwork has become compressible and every *Puppet load* \
         figure measured against this generator is flattered",
        payload.len()
    );
}
