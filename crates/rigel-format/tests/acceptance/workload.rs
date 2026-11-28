//! `TOOL-1` — the generated workloads validate, load, and reproduce what they
//! declare.
//!
//! Criterion: *`reference` and `stress`, written by the committed generator
//! with no project code, validate and load, and **the loaded puppet reproduces
//! every dimension declared for that workload**.*
//!
//! # The last clause is the whole test
//!
//! A generator emitting a valid puppet of the wrong shape passes validation and
//! fails the budget it exists to define — and every frame budget in
//! `docs/requirements/platform.md` is stated against these two files. So the
//! comparison below is exhaustive by construction: one row per field of
//! [`rigel_workload::Dimensions`], read back out of the **loaded** puppet, and
//! every row reported at once so a drifted generator is diagnosed in one run
//! rather than one dimension per run.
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

use std::collections::BTreeMap;

use rigel_format::{Id, NodeBody, Puppet};
use rigel_workload::{Dimensions, KeyframeShape};

use crate::support;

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
/// **The criterion names `reference` and `stress` and not this fixture** — it
/// was written before the generator produced a third, and the fixture table of
/// the same document lists `long-animation` as another file the committed
/// generator writes with no project code. The claim is the same claim, the
/// comparison below is already general, and the fixture generates in
/// milliseconds, so running it here costs nothing and leaves nothing produced
/// by this generator unasserted until `LONG-1` is written. Whether the
/// criterion's own text should say so is `docs/requirements/puppet-acceptance.md`'s
/// and is reported for routing rather than decided here.
///
/// `LONG-1` is the criterion this fixture exists for, and it belongs to the
/// evaluation pass. Nothing here plays an animation.
#[test]
fn the_long_animation_fixture_validates_loads_and_reproduces_its_dimensions() {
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
    let directory = support::scratch(&declared.name);
    let path = built
        .write_into(&directory)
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

    // The archive is hundreds of megabytes and the suite runs the two workloads
    // beside each other. Nothing below reads it again.
    let _ = std::fs::remove_dir_all(&directory);
}

/// Every declared dimension against what the loaded puppet carries.
///
/// Collected and reported together rather than asserted one at a time: a
/// generator that has drifted has usually drifted on several rows, and finding
/// them one `cargo test` at a time costs a full regeneration each.
fn compare(declared: &Dimensions, loaded: &Puppet) {
    let mut rows: Vec<(String, i128, i128)> = Vec::new();
    let mut row =
        |what: &str, declared: i128, found: i128| rows.push((what.into(), declared, found));

    let kinds = kind_counts(loaded);
    let parts = *kinds.get("part").unwrap_or(&0);
    let composites = *kinds.get("composite").unwrap_or(&0);
    let mesh_groups = *kinds.get("mesh_group").unwrap_or(&0);
    let physics = *kinds.get("physics").unwrap_or(&0);

    row("parts", declared.parts as i128, parts);
    // `platform.md`'s Nodes row excludes physics, and the trap it states in the
    // row itself is that the tree is this figure *plus* the physics row. Both
    // halves are asserted, so a generator honouring one and not the other
    // fails here rather than in a counter six months later.
    row(
        "nodes (excluding physics)",
        declared.nodes as i128,
        parts + composites + mesh_groups,
    );
    row(
        "tree entries (nodes + physics)",
        declared.tree_entries() as i128,
        loaded.nodes.len() as i128,
    );
    row("composites", declared.composites as i128, composites);
    row("mesh groups", declared.mesh_groups() as i128, mesh_groups);
    row("physics nodes", declared.physics_nodes as i128, physics);

    row(
        "mask references",
        declared.mask_references as i128,
        count_nodes(loaded, |body| match body {
            NodeBody::Part(part) => part.mask != Id::NONE,
            _ => false,
        }),
    );
    row(
        "physics outputs",
        declared.physics_outputs as i128,
        count_nodes(loaded, |body| match body {
            NodeBody::Physics(physics) => physics.output != Id::NONE,
            _ => false,
        }),
    );

    let (vertices, triangles) = geometry(loaded);
    row("vertices", declared.vertices as i128, vertices);
    row("triangles", declared.triangles as i128, triangles);

    row(
        "parameters",
        declared.parameters as i128,
        loaded.parameters.len() as i128,
    );
    row(
        "two-dimensional parameters",
        declared.two_dimensional_parameters as i128,
        loaded
            .parameters
            .iter()
            .filter(|parameter| parameter.axes.len() == 2)
            .count() as i128,
    );
    row(
        "bindings",
        declared.bindings as i128,
        loaded.bindings.len() as i128,
    );
    row(
        "channel mappings",
        declared.channel_mappings as i128,
        loaded.channel_mappings.len() as i128,
    );

    row(
        "textures",
        declared.textures.count as i128,
        loaded.textures.len() as i128,
    );
    // *Source artwork*, in pixels. Read from each texture's **authored** size,
    // which is the space the row is measured in; nothing here is cropped, and
    // the next row is what holds the two texture rows to each other.
    let authored: i128 = loaded
        .textures
        .iter()
        .map(|texture| i128::from(texture.authored_size[0]) * i128::from(texture.authored_size[1]))
        .sum();
    row(
        "authored pixels",
        declared.textures.authored_pixels as i128,
        authored,
    );
    let resident: i128 = loaded
        .textures
        .iter()
        .map(|texture| {
            let [x, y, width, height] = texture.crop;
            let _ = (x, y);
            i128::from(width) * i128::from(height) * declared.textures.bytes_per_pixel as i128
        })
        .sum();
    row(
        "GPU-resident texture bytes",
        declared.textures.resident_bytes() as i128,
        resident,
    );

    row(
        "animations",
        declared.animations.len() as i128,
        loaded.animations.len() as i128,
    );

    for (at, shape) in declared.animations.iter().enumerate() {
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
            shape.tracks as i128,
            counts.len() as i128,
        );
        match shape.keyframes {
            KeyframeShape::Corpus {
                total,
                peak,
                median,
            } => {
                row(
                    &format!("animation {at}: keyframes"),
                    total as i128,
                    counts.iter().sum::<usize>() as i128,
                );
                row(
                    &format!("animation {at}: longest track"),
                    peak as i128,
                    counts.iter().copied().max().unwrap_or(0) as i128,
                );
                if let Some(median) = median {
                    // Doubled, so an even track count's half-integer median is
                    // compared exactly rather than through a float.
                    row(
                        &format!("animation {at}: median keyframes per track (doubled)"),
                        2 * median as i128,
                        doubled_median(&counts),
                    );
                }
            }
            KeyframeShape::Flat { per_track } => {
                for (track, count) in counts.iter().enumerate() {
                    row(
                        &format!("animation {at}: keyframes on track {track}"),
                        per_track as i128,
                        *count as i128,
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

/// How many nodes of each kind the loaded tree carries.
fn kind_counts(loaded: &Puppet) -> BTreeMap<&'static str, i128> {
    let mut counts = BTreeMap::new();
    for node in &loaded.nodes {
        let kind = match node.body {
            NodeBody::Part(_) => "part",
            NodeBody::MeshGroup(_) => "mesh_group",
            NodeBody::Composite => "composite",
            NodeBody::Physics(_) => "physics",
        };
        *counts.entry(kind).or_insert(0) += 1;
    }
    counts
}

fn count_nodes(loaded: &Puppet, mut matching: impl FnMut(&NodeBody) -> bool) -> i128 {
    loaded
        .nodes
        .iter()
        .filter(|node| matching(&node.body))
        .count() as i128
}

/// Mesh vertices and triangles over the whole puppet, which is the unit both
/// rows are stated in. Every kind that carries a mesh is counted, not only
/// parts.
fn geometry(loaded: &Puppet) -> (i128, i128) {
    let mut vertices = 0i128;
    let mut triangles = 0i128;
    for node in &loaded.nodes {
        let mesh = match &node.body {
            NodeBody::Part(part) => Some(&part.mesh),
            NodeBody::MeshGroup(group) => Some(&group.mesh),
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
