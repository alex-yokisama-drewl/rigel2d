//! `TOOL-1` — the generated workloads validate, load, and reproduce what they
//! declare.
//!
//! Criterion: *every generated workload — `reference`, `stress` and
//! `long-animation` — written by the committed generator with no project code,
//! validates and loads, and **the loaded puppet reproduces every dimension
//! declared for that workload**.*
//!
//! # The last clause is the whole test
//!
//! A generator emitting a valid puppet of the wrong shape passes validation and
//! fails the budget it exists to define — and every frame budget in
//! `docs/requirements/platform.md` is stated against these two files. So the
//! comparison below is exhaustive, read back out of the **loaded** puppet, with
//! every row reported at once so a drifted generator is diagnosed in one run
//! rather than one dimension per run.
//!
//! # Exhaustive, and checked by the compiler
//!
//! [`compare`] destructures [`rigel_workload::Dimensions`] and
//! [`rigel_workload::AnimationShape`] **field by field with no `..`**, so a
//! field added to either fails to compile here until somebody decides whether
//! it is a dimension the loaded puppet must reproduce. This file previously
//! claimed to be exhaustive by construction and was not:
//! `AnimationShape::end_behaviour` and `AnimationShape::seconds` had no row,
//! which left `long-animation` — a fixture whose whole purpose is to be a
//! minute long — with nothing asserting its length. A claim of exhaustiveness
//! that nothing checks is how that gap arose, so the claim is now the
//! destructuring rather than a sentence.
//!
//! Two fields are exempt and are named in [`compare`] where they are bound:
//! `Dimensions::name`, which is the file's stem rather than a shape, and
//! `Dimensions::seed`, which fixes *which* puppet of the declared shape is
//! drawn and is asserted by the digest manifest instead.
//!
//! # A figure read off the declaration is not evidence
//!
//! Every row's expected side is the declaration and its found side comes from
//! the loaded file. Where the two would be the same arithmetic — the
//! GPU-resident byte row, which is authored pixels times a declared bytes per
//! pixel on both sides — the row asserts nothing. That row now reads its bytes
//! per pixel out of each payload's **PNG IHDR**: colour type and bit depth from
//! the artifact, so an RGB or sixteen-bit payload, or one whose header
//! disagrees with the JSON, fails here.
//!
//! **`rigel_workload::Achieved` is not used here, and must not be.** It is the
//! writer's own account of what it emitted; a test asserting against it would
//! assert that the generator agrees with itself. What is read here is
//! [`rigel_format::load`]'s output, on the other side of the archive, the JSON
//! and the decoder.
//!
//! # This is the one place the two crates meet
//!
//! `rigel-workload` depends on no crate in this workspace, so that a workload is
//! written from `docs/format.md` rather than through our writer. This test is a
//! third crate that may see both, and that is the point of it: the file crosses
//! from a stranger's encoder into our reader and nothing else connects them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rigel_format::{BindingValues, BlendMode, EndBehaviour, Id, NodeBody, Puppet};
use rigel_workload::{
    AnimationShape, Dimensions, EndBehaviour as DeclaredEnd, KeyframeShape, Textures,
};

use crate::support;

/// A scratch directory that goes away however the test leaves.
///
/// `validate_file`, `load` and every comparison below panic on failure, and the
/// failing run is the one performed over and over while a drifted generator is
/// chased. Removing the directory on the success path alone left up to three
/// hundred megabytes per run in the temporary directory, which on many Linux
/// distributions is tmpfs and therefore RAM.
struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        Scratch(support::scratch(label))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// TOOL-1, `reference`: the workload at the corpus median.
#[test]
fn tool_1_the_reference_workload_validates_loads_and_reproduces_its_dimensions() {
    assert_workload(&Dimensions::reference());
}

/// TOOL-1, `stress`: the workload above the largest rig measured.
#[test]
fn tool_1_the_stress_workload_validates_loads_and_reproduces_its_dimensions() {
    assert_workload(&Dimensions::stress());
}

/// `long-animation`, under the same comparison.
///
/// The criterion's text covers this fixture: it names every generated
/// workload, `long-animation` among them. It did not when this test was
/// written — it named `reference` and `stress`, and the third file was
/// asserted here anyway because the claim is the same claim and the comparison
/// below is already general. `puppet-acceptance.md` was widened at the end of
/// S3 so the test and the criterion agree.
///
/// `LONG-1` is the criterion this fixture exists for, and it belongs to the
/// evaluation pass. Nothing here plays an animation.
#[test]
fn tool_1_the_long_animation_workload_validates_loads_and_reproduces_its_dimensions() {
    assert_workload(&Dimensions::long_animation());
}

/// Generate, write, validate, load, and compare every declared dimension
/// against the loaded puppet.
fn assert_workload(declared: &Dimensions) {
    let built = rigel_workload::build(declared).unwrap_or_else(|problems| {
        let reasons: Vec<String> = problems.iter().map(|p| p.to_string()).collect();
        panic!(
            "the {} declaration cannot be built:\n  {}",
            declared.name,
            reasons.join("\n  ")
        )
    });
    // The archive is hundreds of megabytes, and the two workloads are written
    // beside each other. The guard removes it on every path out, the failing
    // one included.
    let directory = Scratch::new(&declared.name);
    let path = built
        .write_into(directory.path())
        .expect("the workload is written");

    // "validate and load" is two claims and the criterion makes both. The
    // standalone validator is the one a third party runs on a file we never
    // wrote; `load` is the one the applications run.
    if let Err(rejection) = rigel_format::validate_file(&path) {
        panic!("{} does not validate: {rejection}", declared.name);
    }
    let loaded = match rigel_format::load(&path) {
        Ok(loaded) => loaded,
        Err(rejection) => panic!("{} does not load: {rejection}", declared.name),
    };

    compare(declared, &loaded.puppet);
}

/// Every declared dimension against what the loaded puppet carries.
///
/// Collected and reported together rather than asserted one at a time: a
/// generator that has drifted has usually drifted on several rows, and finding
/// them one `cargo test` at a time costs a full regeneration each.
///
/// Both sides of every row are strings, so a row may carry a token or a
/// formatted length as readily as a count.
fn compare(declared: &Dimensions, loaded: &Puppet) {
    // Destructured with **no `..`**, which is what makes the exhaustiveness
    // claim in this file's header a thing the compiler checks: a field added to
    // `Dimensions` stops this test building until somebody decides whether the
    // loaded puppet must reproduce it.
    let Dimensions {
        // Exempt: the stem of the file written, not a shape the loaded puppet
        // can carry.
        name: _,
        // Exempt: the seed fixes *which* puppet of the declared shape is drawn,
        // not the shape itself, and nothing in a loaded puppet reports it.
        // `crates/rigel-workload/digests.txt` is what holds it.
        seed: _,
        parts: declared_parts,
        nodes: declared_nodes,
        composites: declared_composites,
        mask_references: declared_mask_references,
        masked_composites: declared_masked_composites,
        non_normal_blend_modes: declared_blend_modes,
        physics_nodes: declared_physics_nodes,
        chain_deformers: declared_chain_deformers,
        deformer_nesting: declared_deformer_nesting,
        cage_rows: declared_cage_rows,
        cage_columns: declared_cage_columns,
        joints_per_chain: declared_joints_per_chain,
        vertices: declared_vertices,
        triangles: declared_triangles,
        parameters: declared_parameters,
        two_dimensional_parameters: declared_two_dimensional,
        bindings: declared_bindings,
        opacity_bindings: declared_opacity_bindings,
        selector_group: declared_selector_group,
        channel_mappings: declared_channel_mappings,
        physics_outputs: declared_physics_outputs,
        animations: declared_animations,
        textures: declared_textures,
    } = declared;
    let Textures {
        count: declared_texture_count,
        authored_pixels: declared_authored_pixels,
        bytes_per_pixel: declared_bytes_per_pixel,
    } = declared_textures;

    let mut rows: Vec<(String, String, String)> = Vec::new();
    let mut row = |what: &str, declared: &dyn std::fmt::Display, found: &dyn std::fmt::Display| {
        rows.push((what.into(), declared.to_string(), found.to_string()))
    };

    let kinds = kind_counts(loaded);
    let parts = *kinds.get("part").unwrap_or(&0);
    let composites = *kinds.get("composite").unwrap_or(&0);
    let cages = *kinds.get("cage").unwrap_or(&0);
    let chain_deformers = *kinds.get("chain_deformer").unwrap_or(&0);
    let physics = *kinds.get("physics").unwrap_or(&0);

    row("parts", declared_parts, &parts);
    // `platform.md`'s Nodes row excludes physics, and the trap it states in the
    // row itself is that the tree is this figure *plus* the physics row. Both
    // halves are asserted, so a generator honouring one and not the other
    // fails here rather than in a counter six months later.
    row(
        "nodes (excluding physics)",
        declared_nodes,
        &(parts + composites + cages + chain_deformers),
    );
    row(
        "tree entries (nodes + physics)",
        &declared.tree_entries(),
        &(loaded.nodes.len() as i128),
    );
    row("composites", declared_composites, &composites);
    row("cages", &declared.cages(), &cages);
    row(
        "chain deformers",
        declared_chain_deformers,
        &chain_deformers,
    );
    row("physics nodes", declared_physics_nodes, &physics);

    // **The deformer rows, read out of the loaded tree.** `platform.md` states
    // all four provisionally — nothing has measured a cage's resolution, a
    // chain's joints or how deep deformers nest — and a provisional figure a
    // workload does not actually carry is worse than none, because S5 and S6
    // measure against these files on the strength of the row.
    //
    // Each found side is computed here, over `rigel_format`'s loaded types.
    // Nothing is read from `rigel_workload` but the declaration, which is the
    // whole point of the comparison: a counter sharing the generator's own
    // arithmetic would agree with it however either drifted.
    row(
        "deformer nesting depth",
        declared_deformer_nesting,
        &deepest_deformer_nesting(loaded),
    );
    row(
        "cage resolution, over every cage",
        &format!("{declared_cage_rows} x {declared_cage_columns}"),
        &join(&resolutions(loaded)),
    );
    row(
        "joints per chain, over every chain deformer",
        declared_joints_per_chain,
        &join(&joint_counts(loaded)),
    );

    // **Every kind that may be masked, not the part alone.** The row is mask
    // references over the whole puppet, and a composite carries them too — the
    // row below is the share of these that restricts one, and counting only
    // parts here would make the two rows contradict each other.
    row(
        "mask references",
        declared_mask_references,
        &count_nodes(loaded, |body| !body.masks().is_empty()),
    );
    row(
        "masked composites",
        declared_masked_composites,
        &count_nodes(loaded, |body| {
            matches!(body, NodeBody::Composite(_)) && !body.masks().is_empty()
        }),
    );
    // *Non-normal blend modes*, over every node that draws. `blend_mode()`
    // answers `None` for a kind that carries none at all, which is the
    // distinction the row rests on: a cage has no blend mode rather than a
    // normal one.
    row(
        "non-normal blend modes",
        declared_blend_modes,
        &count_nodes(loaded, |body| {
            !matches!(body.blend_mode(), None | Some(BlendMode::Normal))
        }),
    );
    row(
        "physics outputs",
        declared_physics_outputs,
        &count_nodes(loaded, |body| match body {
            NodeBody::Physics(physics) => physics.output != Id::NONE,
            _ => false,
        }),
    );

    let (vertices, triangles) = geometry(loaded);
    row("vertices", declared_vertices, &vertices);
    row("triangles", declared_triangles, &triangles);

    row("parameters", declared_parameters, &loaded.parameters.len());
    row(
        "two-dimensional parameters",
        declared_two_dimensional,
        &loaded
            .parameters
            .iter()
            .filter(|parameter| parameter.axes.len() == 2)
            .count(),
    );
    row("bindings", declared_bindings, &loaded.bindings.len());
    // *Opacity bindings*, **a share of the row above and not an addition to
    // it** — which the two rows together are what assert: a generator that
    // appended them would reproduce this row and overshoot the one above.
    row(
        "opacity bindings",
        declared_opacity_bindings,
        &loaded
            .bindings
            .iter()
            .filter(|binding| matches!(binding.values, BindingValues::Opacity(_)))
            .count(),
    );
    // *Largest selector group*, derived here from what the loaded puppet does
    // rather than from where the generator put it: sibling parts driven by one
    // parameter, each fully transparent at every keypoint but one, and no two
    // of them visible at the same keypoint. **The last clause is the row's
    // point** — each option reachable is what makes an install-time *invisible
    // at every keypoint* test unable to help, and a group whose options were
    // all invisible would satisfy a count and not the row.
    row(
        "largest selector group",
        declared_selector_group,
        &largest_selector_group(loaded),
    );
    row(
        "channel mappings",
        declared_channel_mappings,
        &loaded.channel_mappings.len(),
    );

    row("textures", declared_texture_count, &loaded.textures.len());
    // *Source artwork*, in pixels. Read from each texture's **authored** size,
    // which is the space the row is measured in; nothing here is cropped, and
    // the rows below are what hold the two texture rows to each other and to
    // the payloads they are supposed to describe.
    let authored: i128 = loaded
        .textures
        .iter()
        .map(|texture| i128::from(texture.authored_size[0]) * i128::from(texture.authored_size[1]))
        .sum();
    row("authored pixels", declared_authored_pixels, &authored);

    // The GPU-resident row, from the artifact rather than from the declaration.
    //
    // **This row used to assert nothing.** Its expected side is authored pixels
    // times a declared bytes per pixel, and its found side was loaded crop area
    // times *the same declared figure*: the factor cancelled and what was left
    // was the authored-pixel row above, restated. An RGB payload, a sixteen-bit
    // one, or one whose header disagreed with the JSON all passed.
    //
    // So the bytes per pixel now comes out of each payload's PNG IHDR — colour
    // type and bit depth — and the dimensions in that header are held against
    // the authored size and the crop beside it. A header read, not a decode:
    // this crate creates no GPU resource and `src/load.rs` reads the same chunk
    // the same way.
    let mut headers = 0usize;
    let mut header_size_agrees = 0usize;
    let mut crop_is_whole = 0usize;
    let mut found_bytes_per_pixel: BTreeSet<String> = BTreeSet::new();
    let mut resident = 0i128;
    for texture in &loaded.textures {
        let Some(header) = ihdr(&texture.payload) else {
            continue;
        };
        headers += 1;
        if [header.width, header.height] == texture.authored_size {
            header_size_agrees += 1;
        }
        let [x, y, width, height] = texture.crop;
        if x == 0 && y == 0 && width == header.width && height == header.height {
            crop_is_whole += 1;
        }
        match resident_bytes_per_pixel(&header) {
            Some(bytes) => {
                found_bytes_per_pixel.insert(bytes.to_string());
                resident += i128::from(width) * i128::from(height) * i128::from(bytes);
            }
            None => {
                found_bytes_per_pixel.insert(format!(
                    "colour type {} at {} bits, whose resident size is not the payload's",
                    header.colour_type, header.bit_depth
                ));
            }
        }
    }
    row(
        "texture payloads carrying a readable PNG header",
        declared_texture_count,
        &headers,
    );
    row(
        "texture payloads whose header size is the authored size",
        declared_texture_count,
        &header_size_agrees,
    );
    row(
        "texture payloads whose crop is the whole header rectangle",
        declared_texture_count,
        &crop_is_whole,
    );
    row(
        "bytes per pixel, from the payload headers",
        declared_bytes_per_pixel,
        &join(&found_bytes_per_pixel),
    );
    row(
        "GPU-resident texture bytes",
        &declared_textures.resident_bytes(),
        &resident,
    );

    row(
        "animations",
        &declared_animations.len(),
        &loaded.animations.len(),
    );

    for (at, shape) in declared_animations.iter().enumerate() {
        // No `..` here either, for the reason the header gives: the two fields
        // this file went without a row for were both on this struct.
        let AnimationShape {
            tracks: declared_tracks,
            seconds: declared_seconds,
            keyframes: declared_keyframes,
            end_behaviour: declared_end_behaviour,
        } = shape;
        let Some(animation) = loaded.animations.get(at) else {
            continue;
        };
        let counts: Vec<usize> = animation
            .tracks
            .iter()
            .map(|track| track.keyframes.len())
            .collect();
        row(
            &format!("animation {at}: tracks"),
            declared_tracks,
            &counts.len(),
        );

        // **What happens at the last keyframe.** Without this row,
        // `EndBehaviour::token()` could answer "loop" for all three variants
        // and every test here would stay green, while `LONG-1` is written
        // against two animations that hold. The expected token is spelled out
        // here rather than taken from the generator's own `token()`, which is
        // the function the row exists to watch.
        row(
            &format!("animation {at}: end behaviour"),
            &match declared_end_behaviour {
                DeclaredEnd::Loop => "loop",
                DeclaredEnd::Hold => "hold",
                DeclaredEnd::Release => "release",
            },
            &match &animation.end_behaviour {
                EndBehaviour::Loop => "loop",
                EndBehaviour::Hold => "hold",
                EndBehaviour::Release => "release",
                EndBehaviour::Unfamiliar(token) => token.as_str(),
            },
        );

        // **How long the animation is.** `long-animation` exists to be a minute
        // long and nothing asserted its length: a generator writing it at a
        // tenth of its span satisfied every other row, because the keyframe
        // rows are counts and the times are what carry the span.
        //
        // The loaded puppet has no length field — the format stores none — so
        // the span read back is the last keyframe's time, which is the declared
        // length because every track carries at least two keyframes and the
        // writer puts the last one at the end. Six decimal places is the
        // resolution keyframe times are written at.
        row(
            &format!("animation {at}: seconds (the last keyframe's time)"),
            &format!("{declared_seconds:.6}"),
            &format!("{:.6}", span(animation)),
        );

        match declared_keyframes {
            KeyframeShape::Corpus {
                total,
                peak,
                median,
            } => {
                row(
                    &format!("animation {at}: keyframes"),
                    total,
                    &counts.iter().sum::<usize>(),
                );
                row(
                    &format!("animation {at}: longest track"),
                    peak,
                    &counts.iter().copied().max().unwrap_or(0),
                );
                if let Some(median) = median {
                    // Doubled, so an even track count's half-integer median is
                    // compared exactly rather than through a float.
                    row(
                        &format!("animation {at}: median keyframes per track (doubled)"),
                        &(2 * *median as i128),
                        &doubled_median(&counts),
                    );
                }
            }
            KeyframeShape::Flat { per_track } => {
                for (track, count) in counts.iter().enumerate() {
                    row(
                        &format!("animation {at}: keyframes on track {track}"),
                        per_track,
                        count,
                    );
                }
            }
        }
    }

    let wrong: Vec<String> = rows
        .iter()
        .filter(|(_, declared, found)| declared != found)
        .map(|(what, declared, found)| {
            format!("{what}: declared {declared}, loaded puppet has {found}")
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "the loaded {} puppet does not reproduce what it declares:\n  {}",
        declared.name,
        wrong.join("\n  ")
    );
}

/// A PNG's IHDR, as the payload carries it.
///
/// A **header** read and not a decode, exactly as `src/load.rs` does it: the
/// format crate creates no GPU resource and decodes no image. What it is for
/// here is a figure that comes from the artifact instead of from the thing the
/// artifact is supposed to satisfy.
struct Header {
    width: u32,
    height: u32,
    bit_depth: u8,
    colour_type: u8,
}

fn ihdr(payload: &[u8]) -> Option<Header> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    /// A PNG's first chunk is always `IHDR`, and its data is always 13 bytes
    /// (PNG specification, 11.2.2).
    const IHDR_LENGTH: [u8; 4] = [0, 0, 0, 13];

    if !payload.starts_with(SIGNATURE) || payload.len() < SIGNATURE.len() + 8 + 13 {
        return None;
    }
    let chunk = &payload[SIGNATURE.len()..];
    if chunk[0..4] != IHDR_LENGTH || &chunk[4..8] != b"IHDR" {
        return None;
    }
    Some(Header {
        width: u32::from_be_bytes(chunk[8..12].try_into().ok()?),
        height: u32::from_be_bytes(chunk[12..16].try_into().ok()?),
        bit_depth: chunk[16],
        colour_type: chunk[17],
    })
}

/// What one pixel of this payload occupies once resident, from the header's
/// colour type and bit depth.
///
/// `None` for an interlaced-irrelevant but palette payload (colour type 3),
/// whose resident size is a property of the palette it expands through rather
/// than of the pixel data, and for any bit depth below eight for the same
/// reason. Either is a workload whose GPU-resident row cannot be read off its
/// artwork, which is a finding and not something to approximate.
fn resident_bytes_per_pixel(header: &Header) -> Option<u64> {
    let channels: u64 = match header.colour_type {
        0 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return None,
    };
    match header.bit_depth {
        8 | 16 => Some(channels * u64::from(header.bit_depth) / 8),
        _ => None,
    }
}

/// The distinct values a set holds, for a row whose found side should be one
/// figure and is a finding when it is several.
fn join(values: &BTreeSet<String>) -> String {
    if values.is_empty() {
        return String::from("no payload said");
    }
    values.iter().cloned().collect::<Vec<_>>().join(", ")
}

/// The time of the last keyframe anywhere in the animation, which is the span
/// the writer laid its keyframe times over.
fn span(animation: &rigel_format::Animation) -> f64 {
    animation
        .tracks
        .iter()
        .filter_map(|track| track.keyframes.last())
        .map(|keyframe| keyframe.time)
        .fold(0.0f64, f64::max)
}

/// How many nodes of each kind the loaded tree carries.
fn kind_counts(loaded: &Puppet) -> BTreeMap<&'static str, i128> {
    let mut counts = BTreeMap::new();
    for node in &loaded.nodes {
        let kind = match node.body {
            NodeBody::Part(_) => "part",
            NodeBody::Cage(_) => "cage",
            NodeBody::ChainDeformer(_) => "chain_deformer",
            NodeBody::Composite(_) => "composite",
            NodeBody::Physics(_) => "physics",
        };
        *counts.entry(kind).or_insert(0) += 1;
    }
    counts
}

/// Whether this node bends what sits beneath it: the two kinds
/// `docs/vocabulary.md` names a **deformer**, and no third.
///
/// Spelled out here rather than reached for in `rigel_format`, so that the
/// counter's idea of what a deformer is does not come from the code it is
/// checking.
fn is_deformer(node: &rigel_format::Node) -> bool {
    matches!(node.body, NodeBody::Cage(_) | NodeBody::ChainDeformer(_))
}

/// The most deformers standing on any one root-to-node path, the node itself
/// counted when it is a deformer.
///
/// Walked over the loaded tree's parent links. The walk is bounded by the node
/// count, which is what makes it terminate on a tree that is not one — a cycle
/// is the validator's to refuse, and this file's puppets have already passed
/// it.
fn deepest_deformer_nesting(loaded: &Puppet) -> i128 {
    let mut deepest = 0i128;
    for node in &loaded.nodes {
        let mut found = 0i128;
        let mut at = node.id;
        for _ in 0..loaded.nodes.len() {
            let Some(entry) = loaded.nodes.iter().find(|candidate| candidate.id == at) else {
                break;
            };
            if is_deformer(entry) {
                found += 1;
            }
            at = entry.parent;
            if at == Id::NONE {
                break;
            }
        }
        deepest = deepest.max(found);
    }
    deepest
}

/// The distinct grids the loaded cages carry, as `rows x columns`.
///
/// A set rather than a count, for the reason the bytes-per-pixel row above uses
/// one: the declaration states **one** resolution, so several is a finding and
/// the row should say which ones rather than merely disagree.
fn resolutions(loaded: &Puppet) -> BTreeSet<String> {
    loaded
        .nodes
        .iter()
        .filter_map(|node| match &node.body {
            NodeBody::Cage(cage) => Some(format!("{} x {}", cage.rows, cage.columns)),
            _ => None,
        })
        .collect()
}

/// The distinct joint counts the loaded chain deformers carry.
fn joint_counts(loaded: &Puppet) -> BTreeSet<String> {
    loaded
        .nodes
        .iter()
        .filter_map(|node| match &node.body {
            NodeBody::ChainDeformer(chain) => Some(chain.joints.len().to_string()),
            _ => None,
        })
        .collect()
}

/// The largest selector group the loaded puppet carries.
///
/// A **selector group** is options under one parent, all fully transparent but
/// the selected one, each visible at its own keypoint. Read back as: parts that
/// share a parent, each carrying an `opacity` binding on **one** parameter
/// whose values are zero at every keypoint but one — and with no two of them
/// claiming the same keypoint, which is what *each visible at its own keypoint*
/// means and the only clause that distinguishes a group from a pile of hidden
/// parts.
///
/// Zero where there is none, which is what `platform.md` declares for the
/// reference column.
fn largest_selector_group(loaded: &Puppet) -> i128 {
    // Each node's opacity bindings, as (parameter, the one keypoint it is
    // visible at) — only for the one-hot ones, which are the only shape this
    // row is about.
    let mut selected: BTreeMap<Id, Vec<(Id, usize)>> = BTreeMap::new();
    for binding in &loaded.bindings {
        let BindingValues::Opacity(values) = &binding.values else {
            continue;
        };
        let visible: Vec<usize> = values
            .iter()
            .enumerate()
            .filter(|(_, value)| **value > 0.0)
            .map(|(at, _)| at)
            .collect();
        if let [at] = visible.as_slice() {
            selected
                .entry(binding.target)
                .or_default()
                .push((binding.parameter, *at));
        }
    }

    let parents: BTreeMap<Id, Id> = loaded
        .nodes
        .iter()
        .map(|node| (node.id, node.parent))
        .collect();
    // (parent, parameter) -> the keypoints its options are visible at.
    let mut groups: BTreeMap<(Id, Id), BTreeSet<usize>> = BTreeMap::new();
    let mut members: BTreeMap<(Id, Id), i128> = BTreeMap::new();
    for (node, drives) in &selected {
        // One option is driven by one parameter: a part carrying two one-hot
        // opacity bindings is in no group this row describes.
        let [(parameter, at)] = drives.as_slice() else {
            continue;
        };
        let Some(parent) = parents.get(node) else {
            continue;
        };
        let key = (*parent, *parameter);
        groups.entry(key).or_default().insert(*at);
        *members.entry(key).or_default() += 1;
    }

    members
        .iter()
        // No two options visible at the same keypoint.
        .filter(|(key, count)| groups[key].len() as i128 == **count)
        .map(|(_, count)| *count)
        .max()
        .unwrap_or(0)
}

fn count_nodes(loaded: &Puppet, mut matching: impl FnMut(&NodeBody) -> bool) -> i128 {
    loaded
        .nodes
        .iter()
        .filter(|node| matching(&node.body))
        .count() as i128
}

/// Mesh vertices and triangles over the whole puppet, which is the unit both
/// rows are stated in. Every kind that carries a mesh is counted — which at
/// format major 2 is the part alone, since a cage holds no mesh.
fn geometry(loaded: &Puppet) -> (i128, i128) {
    let mut vertices = 0i128;
    let mut triangles = 0i128;
    for node in &loaded.nodes {
        let mesh = match &node.body {
            NodeBody::Part(part) => Some(&part.mesh),
            _ => None,
        };
        if let Some(mesh) = mesh {
            vertices += mesh.vertices.len() as i128;
            triangles += mesh.triangles.len() as i128;
        }
    }
    (vertices, triangles)
}

/// Twice the median of `counts`, which is an integer for an odd and an even
/// length alike.
fn doubled_median(counts: &[usize]) -> i128 {
    let mut sorted: Vec<usize> = counts.to_vec();
    sorted.sort_unstable();
    let middle = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[middle - 1] + sorted[middle]) as i128
    } else {
        2 * sorted[middle] as i128
    }
}
