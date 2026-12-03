//! Declared dimensions in, a valid puppet archive out.
//!
//! Encoded against `docs/format.md` and nothing else. Every key here is the
//! term `docs/vocabulary.md` sanctions for the thing, in `snake_case`; a
//! disagreement between this file and that document is a defect in this file.

use serde_json::{Map, Value, json};

use crate::archive::{self, Entry};
use crate::dimensions::{AnimationShape, Dimensions, KeyframeShape, Problem};
use crate::distribution;
use crate::mesh;
use crate::rng::Rng;

/// The format version this generator writes.
///
/// It must be the current one: a workload declaring anything else would be
/// opened under the rules for another version, and the budgets would be stated
/// against a file no build writes.
///
/// **A third copy of the version, and nothing asserts the three agree.**
/// `rigel-format` owns it, `rigel-fixtures` repeats it and the acceptance suite
/// asserts those two match; this one is repeated again because this generator
/// deliberately shares no code with the project, so that a workload is not
/// validated by the thing that wrote it. The cost is that a major bump leaves
/// this stale, and the failure arrives as *the workload does not validate*
/// rather than as *the generator's version is stale*.
const VERSION_MAJOR: u64 = 3;
const VERSION_MINOR: u64 = 1;

/// The scene event the first animation waits for. One of the two
/// `docs/format.md` names a use for, carried so that a generated workload
/// exercises a trigger rather than leaving the field untested.
const EVENT_ON_LOAD: &str = "on_load";

/// The extent every generated cage carries, in its own node space.
///
/// **Fixed here rather than declared**, unlike the resolution beside it: an
/// extent is where a cage sits rather than how much work it is, and
/// `docs/requirements/platform.md` states no row that it would satisfy. Its
/// resolution — [`Dimensions::cage_rows`](crate::Dimensions::cage_rows) and the
/// column figure beside it — is a declared dimension, because a cage's grid
/// points are what a deformation binding is sized against and what the install
/// charge counts.
const CAGE_EXTENT: [f64; 2] = [400.0, 400.0];

/// How far apart two adjacent joints of a generated chain sit.
///
/// **Not a dimension either.** `docs/format.md` requires only that a link be
/// above the floor — long enough that its length is a normal positive number
/// in the evaluation precision — and 24 units is far above it. How many joints
/// a chain carries *is* a dimension, and is declared.
const JOINT_SPACING: f64 = 24.0;

/// A built workload: the archive bytes, and what the declaration actually came
/// to.
pub struct Workload {
    /// The puppet's name, which is also the file stem.
    pub name: String,
    /// The `.rigel2d` archive.
    pub bytes: Vec<u8>,
    /// What was emitted, dimension by dimension.
    pub achieved: Achieved,
}

impl Workload {
    /// Write the archive to `directory/<name>.rigel2d` and return the path.
    pub fn write_into(&self, directory: &std::path::Path) -> std::io::Result<std::path::PathBuf> {
        std::fs::create_dir_all(directory)?;
        let path = directory.join(format!("{}.rigel2d", self.name));
        std::fs::write(&path, &self.bytes)?;
        Ok(path)
    }
}

/// What the generator emitted, **counted out of what it emitted**.
///
/// Every field is taken from the structure that was built — the node tree, the
/// parameter list, the texture sizes — and none is copied back off the
/// declaration. A figure copied back would print the declared value whatever
/// the builder did with it, so a regression in [`crate::mesh::disc`] or
/// [`crate::image::texture_sizes`] would leave this report unchanged. The one
/// declared quantity still read here is
/// [`Textures::bytes_per_pixel`](crate::Textures::bytes_per_pixel), which this
/// writer's RGBA8 encoding makes true rather than measures.
///
/// **This is still the generator's own account, not the test.** `TOOL-1` asks
/// that the *loaded* puppet reproduce every declared dimension, on the far side
/// of the archive and the decoder; nothing counted on this side can stand in
/// for that. What this is for is the figures a declaration does not fix — the
/// keyframe median, which falls out of the draw — and a look at a declaration
/// before it is committed.
#[derive(Clone, Debug, PartialEq)]
pub struct Achieved {
    pub parts: usize,
    /// Tree entries of every kind except physics.
    pub nodes: usize,
    /// Tree entries in total: the row above **plus** physics.
    pub tree_entries: usize,
    pub composites: usize,
    pub cages: usize,
    pub chain_deformers: usize,
    /// The most deformers standing on any one root-to-node path, the node
    /// itself counted when it is a deformer. **Walked out of the emitted
    /// tree's parent links**, not read off the declaration, so a layout that
    /// did not reach the declared depth reports the depth it did reach.
    pub deformer_nesting: usize,
    pub mask_references: usize,
    pub physics_nodes: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub parameters: usize,
    pub bindings: usize,
    pub channel_mappings: usize,
    pub textures: usize,
    pub authored_pixels: u64,
    pub resident_bytes: u64,
    /// One entry per animation.
    pub animations: Vec<AchievedAnimation>,
}

/// What one animation came to.
#[derive(Clone, Debug, PartialEq)]
pub struct AchievedAnimation {
    pub tracks: usize,
    pub keyframes: usize,
    /// The median keyframes per track, which is the figure
    /// `docs/requirements/platform.md` states for the reference workload.
    pub keyframe_median: f64,
    /// The longest track.
    pub keyframe_peak: usize,
}

/// Build the workload `dimensions` declares.
///
/// Every reason it cannot be built is returned together, as arithmetic over the
/// declared rows, before a byte is written.
pub fn build(dimensions: &Dimensions) -> Result<Workload, Vec<Problem>> {
    let problems = dimensions.problems();
    if !problems.is_empty() {
        return Err(problems);
    }
    Ok(Builder::new(dimensions).build())
}

/// Identifiers are integers, allocated from one counter that never goes
/// backwards. The puppet's high-water mark is where it stopped, which is what
/// makes an identifier never reused — see `docs/format.md`.
struct Ids(u64);

impl Ids {
    fn next(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

struct PlannedNode {
    id: u64,
    kind: &'static str,
    parent: u64,
    children: Vec<usize>,
}

/// Whether this kind bends what sits beneath it.
///
/// The two kinds `docs/vocabulary.md` names a **deformer**, and no third.
fn is_deformer(kind: &str) -> bool {
    matches!(kind, "cage" | "chain_deformer")
}

/// The most deformers standing on any one root-to-node path, the node itself
/// counted when it is a deformer.
///
/// Walked down the planned tree rather than derived from the declaration: the
/// figure reported is the one the layout actually reached, so a layout that
/// stopped short says so instead of repeating what it was asked for.
fn deepest_deformer_nesting(planned: &[PlannedNode]) -> usize {
    if planned.is_empty() {
        return 0;
    }
    let mut deepest = 0usize;
    let mut stack = vec![(0usize, 0usize)];
    while let Some((slot, above)) = stack.pop() {
        let here = above + usize::from(is_deformer(planned[slot].kind));
        deepest = deepest.max(here);
        for child in &planned[slot].children {
            stack.push((*child, here));
        }
    }
    deepest
}

/// The built node tree, and what the rest of the build reaches into it for.
struct Tree {
    /// The nodes, in depth-first preorder with siblings in draw order.
    nodes: Vec<Value>,
    /// Each part's identifier and vertex count — a deformation binding carries
    /// one offset per vertex of the mesh it applies to.
    parts: Vec<(u64, usize)>,
    /// The identifiers of the kinds that contain, the first of which is the
    /// root.
    containers: Vec<u64>,
    /// How many of [`Tree::nodes`] are physics: the figure that separates
    /// `platform.md`'s *Nodes* row from the tree's actual size.
    physics: usize,
    /// Everything below is **counted out of [`Tree::nodes`] after it is
    /// built**, never copied from the declaration. A figure taken from the
    /// declaration and reported as a result says only that the declaration
    /// equals itself, and would print unchanged through a regression in the
    /// mesh builder or the tree walk.
    composites: usize,
    cages: usize,
    chain_deformers: usize,
    deformer_nesting: usize,
    mask_references: usize,
    vertices: usize,
    triangles: usize,
}

/// What the rest of the build needs to know about one parameter: what to refer
/// to it by, how many values a binding on it carries, and the range each of its
/// axes declares — which is what a keyframe's values have to sit inside.
struct ParameterPlan {
    id: u64,
    keypoints: usize,
    ranges: Vec<(f64, f64)>,
}

struct Builder<'a> {
    dimensions: &'a Dimensions,
    rng: Rng,
    ids: Ids,
}

impl<'a> Builder<'a> {
    fn new(dimensions: &'a Dimensions) -> Self {
        Builder {
            dimensions,
            rng: Rng::new(dimensions.seed),
            ids: Ids(0),
        }
    }

    fn build(mut self) -> Workload {
        let d = self.dimensions;
        let puppet_id = self.ids.next();

        // --- textures ------------------------------------------------------
        let sizes = crate::image::texture_sizes(d.textures.count, d.textures.authored_pixels)
            .expect("Dimensions::problems refused an untileable artwork total");
        let texture_ids: Vec<u64> = (0..d.textures.count).map(|_| self.ids.next()).collect();
        let textures: Vec<Value> = texture_ids
            .iter()
            .zip(&sizes)
            .enumerate()
            .map(|(index, (id, size))| {
                json!({
                    // Nothing is cropped: the content is the authored rectangle.
                    "authored_size": [size[0], size[1]],
                    "crop": [0, 0, size[0], size[1]],
                    "id": id,
                    "name": format!("texture_{index}"),
                })
            })
            .collect();

        // --- parameters ----------------------------------------------------
        let (parameters, plans) = self.parameters();

        // --- the node tree -------------------------------------------------
        let tree = self.tree(&texture_ids, &sizes, &plans);

        // --- bindings ------------------------------------------------------
        let bindings = self.bindings(&tree.parts, &tree.containers, &plans);

        // --- animations ----------------------------------------------------
        let animations = self.animations(&plans);

        // --- channel mappings ----------------------------------------------
        let channel_mappings = self.channel_mappings(&plans);

        let authored_pixels: u64 = sizes
            .iter()
            .map(|size| u64::from(size[0]) * u64::from(size[1]))
            .sum();
        let achieved = Achieved {
            parts: tree.parts.len(),
            nodes: tree.nodes.len() - tree.physics,
            tree_entries: tree.nodes.len(),
            composites: tree.composites,
            cages: tree.cages,
            chain_deformers: tree.chain_deformers,
            deformer_nesting: tree.deformer_nesting,
            mask_references: tree.mask_references,
            physics_nodes: tree.physics,
            vertices: tree.vertices,
            triangles: tree.triangles,
            parameters: parameters.len(),
            bindings: bindings.len(),
            channel_mappings: channel_mappings.len(),
            textures: textures.len(),
            authored_pixels,
            // The sizes are the emitted ones; the factor is this writer's own
            // RGBA8 choice and the one thing here a declaration states.
            resident_bytes: authored_pixels * d.textures.bytes_per_pixel,
            animations: animations.1,
        };

        let mut root = Map::new();
        root.insert("animations".into(), Value::Array(animations.0));
        root.insert("bindings".into(), Value::Array(bindings));
        root.insert("channel_mappings".into(), Value::Array(channel_mappings));
        root.insert("composition_mode".into(), json!("sum"));
        root.insert("high_water_mark".into(), json!(self.ids.0));
        root.insert("id".into(), json!(puppet_id));
        root.insert("name".into(), json!(d.name.clone()));
        root.insert("nodes".into(), Value::Array(tree.nodes));
        root.insert("parameters".into(), Value::Array(parameters));
        root.insert("root".into(), json!(tree.containers[0]));
        root.insert("textures".into(), Value::Array(textures));

        let structure = serde_json::to_string(&Value::Object(root))
            .expect("the puppet structure is serialisable");

        let mut entries = vec![
            Entry::new("rigel2d.json", manifest().into_bytes()),
            Entry::new("puppet.json", structure.into_bytes()),
        ];
        for (index, (id, size)) in texture_ids.iter().zip(&sizes).enumerate() {
            entries.push(Entry::new(
                format!("textures/{id}.png"),
                crate::image::payload(size[0], size[1], d.seed ^ (index as u64 + 1)),
            ));
        }

        Workload {
            name: d.name.clone(),
            bytes: archive::write(entries),
            achieved,
        }
    }

    /// Parameters, and the plan the rest of the build reads them through.
    fn parameters(&mut self) -> (Vec<Value>, Vec<ParameterPlan>) {
        let d = self.dimensions;
        let mut values = Vec::with_capacity(d.parameters);
        let mut plans = Vec::with_capacity(d.parameters);

        for index in 0..d.parameters {
            let id = self.ids.next();
            let two_dimensional = index < d.two_dimensional_parameters;
            let (axes, positions, ranges) = if two_dimensional {
                (
                    json!([
                        {"polarity": "bilateral", "range": [-1.0, 1.0]},
                        {"polarity": "unipolar", "range": [0.0, 1.0]},
                    ]),
                    vec![
                        vec![-1.0, 0.0],
                        vec![-1.0, 1.0],
                        vec![0.0, 0.0],
                        vec![0.0, 1.0],
                        vec![1.0, 0.0],
                        vec![1.0, 1.0],
                    ],
                    vec![(-1.0, 1.0), (0.0, 1.0)],
                )
            } else if index % 2 == 0 {
                (
                    json!([{"polarity": "bilateral", "range": [-1.0, 1.0]}]),
                    vec![vec![-1.0], vec![0.0], vec![1.0]],
                    vec![(-1.0, 1.0)],
                )
            } else {
                (
                    json!([{"polarity": "unipolar", "range": [0.0, 1.0]}]),
                    vec![vec![0.0], vec![1.0]],
                    vec![(0.0, 1.0)],
                )
            };

            // Exactly one neutral keypoint, at the resting value: the origin
            // for a bilateral axis, the floor for a unipolar one.
            let neutral = if two_dimensional {
                2
            } else if index % 2 == 0 {
                1
            } else {
                0
            };
            plans.push(ParameterPlan {
                id,
                keypoints: positions.len(),
                ranges,
            });
            let keypoints: Vec<Value> = positions
                .into_iter()
                .enumerate()
                .map(|(at, position)| {
                    let mut keypoint = Map::new();
                    keypoint.insert("id".into(), json!(self.ids.next()));
                    if at == neutral {
                        keypoint.insert("neutral".into(), json!(true));
                    }
                    keypoint.insert("position".into(), json!(position));
                    Value::Object(keypoint)
                })
                .collect();

            values.push(json!({
                "axes": axes,
                "id": id,
                "keypoints": keypoints,
                "name": format!("parameter_{index}"),
            }));
        }
        (values, plans)
    }

    /// The node tree, in depth-first preorder with siblings in draw order.
    fn tree(&mut self, texture_ids: &[u64], sizes: &[[u32; 2]], plans: &[ParameterPlan]) -> Tree {
        let d = self.dimensions;
        let deformers = d.deformers();
        let container_count = d.composites + deformers;

        // Composites first, as a four-way tree rather than one fan: a tree of
        // real depth is what a rigger builds, and tree depth is a load limit of
        // its own. Slot zero is a composite, which is what the root has to be.
        let mut planned: Vec<PlannedNode> = Vec::new();
        for index in 0..d.composites {
            let parent_slot = if index == 0 {
                None
            } else {
                Some((index - 1) / 4)
            };
            planned.push(PlannedNode {
                id: 0,
                kind: "composite",
                parent: 0,
                children: Vec::new(),
            });
            if let Some(parent) = parent_slot {
                planned[parent].children.push(index);
            }
        }

        // **Deformers are laid out as columns exactly as deep as the declared
        // nesting**, each column hanging off a composite. A four-way tree would
        // make the nesting a consequence of the deformer count rather than a
        // figure a declaration states, and nesting depth is what multiplies the
        // install charge and the per-frame point-passes alike — so it is
        // declared and built to, not discovered afterwards.
        //
        // The last column is short where the deformers do not divide, which
        // leaves the deepest column at the declared depth and no column past
        // it.
        let nesting = d.deformer_nesting.max(1);
        let column_length = |column: usize| nesting.min(deformers.saturating_sub(column * nesting));
        // Which of them are chain deformers: **the feet of the columns first**,
        // then the next rank up. A chain rigs one long thin thing hanging off
        // a region a cage covers, so a chain beneath a cage is the arrangement
        // `docs/format.md`'s own *a cage over a region and a chain beneath it*
        // describes, and taking the feet first is what produces it.
        let mut by_distance_from_the_foot: Vec<(usize, usize, usize)> = (0..deformers)
            .map(|index| {
                let column = index / nesting;
                let depth = index % nesting;
                (column_length(column) - 1 - depth, column, index)
            })
            .collect();
        by_distance_from_the_foot.sort_unstable();
        let mut is_chain = vec![false; deformers];
        for (_, _, index) in by_distance_from_the_foot
            .iter()
            .take(d.chain_deformers.min(deformers))
        {
            is_chain[*index] = true;
        }

        for (index, chain) in is_chain.iter().enumerate() {
            let slot = planned.len();
            let depth = index % nesting;
            let parent = if depth == 0 {
                // The column heads are spread over the composites, so that the
                // composite tree carries them rather than one composite
                // carrying every column.
                (index / nesting) % d.composites
            } else {
                slot - 1
            };
            planned.push(PlannedNode {
                id: 0,
                kind: if *chain { "chain_deformer" } else { "cage" },
                parent: 0,
                children: Vec::new(),
            });
            planned[parent].children.push(slot);
        }

        // Parts, then physics chains, spread over the containers.
        let part_slots: Vec<usize> = (0..d.parts)
            .map(|index| {
                let slot = planned.len();
                let parent = index % container_count;
                planned.push(PlannedNode {
                    id: 0,
                    kind: "part",
                    parent: 0,
                    children: Vec::new(),
                });
                planned[parent].children.push(slot);
                slot
            })
            .collect();

        // A chain is nesting, so physics is laid out as chains of up to four
        // links rather than as a fan: that is what a pendulum is, and tree
        // depth through a chain is a thing the format bounds.
        let mut physics_slots: Vec<usize> = Vec::with_capacity(d.physics_nodes);
        let mut chain_at = 0usize;
        for index in 0..d.physics_nodes {
            let slot = planned.len();
            let parent = if chain_at == 0 {
                index % container_count
            } else {
                physics_slots[index - 1]
            };
            planned.push(PlannedNode {
                id: 0,
                kind: "physics",
                parent: 0,
                children: Vec::new(),
            });
            planned[parent].children.push(slot);
            physics_slots.push(slot);
            chain_at = (chain_at + 1) % 4;
        }

        // Preorder, allocating identifiers as the walk reaches each node, so
        // that the collection is in preorder and its identifiers ascend with
        // it.
        let mut order = Vec::with_capacity(planned.len());
        let mut stack = vec![0usize];
        while let Some(slot) = stack.pop() {
            order.push(slot);
            for child in planned[slot].children.iter().rev() {
                stack.push(*child);
            }
        }
        for slot in &order {
            planned[*slot].id = self.ids.next();
        }
        for slot in 0..planned.len() {
            let children: Vec<usize> = planned[slot].children.clone();
            let id = planned[slot].id;
            for child in children {
                planned[child].parent = id;
            }
        }

        // Meshes. The vertex and triangle rows are totals over the puppet, so
        // they are shared out and each mesh is built to its share exactly.
        let vertex_share = mesh::share(d.vertices, d.parts);
        let triangle_share = mesh::share(d.triangles, d.parts);

        let mut parts: Vec<(u64, usize)> = Vec::with_capacity(d.parts);
        let mut meshes: Vec<Option<Value>> = vec![None; planned.len()];
        let mut masks: Vec<Option<u64>> = vec![None; planned.len()];
        // Which part a slot is, so the walk below reaches a part's texture
        // without searching for it.
        let mut part_at: Vec<Option<usize>> = vec![None; planned.len()];
        for (index, slot) in part_slots.iter().enumerate() {
            part_at[*slot] = Some(index);
        }
        for (index, slot) in part_slots.iter().enumerate() {
            let size = sizes[index % sizes.len()];
            let built = mesh::disc(
                vertex_share[index],
                triangle_share[index],
                f64::from(size[0]),
                f64::from(size[1]),
            );
            parts.push((planned[*slot].id, built.vertices.len()));
            meshes[*slot] = Some(json!({
                "triangles": built.triangles,
                // `uvs` are in the texture's authored pixel space, not the
                // cropped bitmap's — and nothing here is cropped, so the two
                // coincide and the mesh positions serve as both.
                "uvs": built.vertices,
                "vertices": built.vertices,
            }));
        }
        // A mask is a part restricting where another part draws. The reference
        // is held by the part that is masked, so the offset keeps a part from
        // masking itself.
        for index in 0..d.mask_references {
            let masked = part_slots[index];
            let mask = part_slots[(index + d.parts / 2) % d.parts];
            masks[masked] = Some(planned[mask].id);
        }

        // Physics outputs. They take parameters from the end of the list and
        // channel mappings from the start, so that no parameter carries two
        // base drivers.
        let driven_from = plans.len() - d.physics_outputs.min(plans.len());
        let mut driven = plans[driven_from..].iter().map(|plan| plan.id);

        let nodes: Vec<Value> = order
            .iter()
            .map(|slot| {
                let node = &planned[*slot];
                let mut object = Map::new();
                object.insert("id".into(), json!(node.id));
                object.insert("kind".into(), json!(node.kind));
                object.insert("name".into(), json!(format!("{}_{}", node.kind, node.id)));
                object.insert("parent".into(), json!(node.parent));
                object.insert(
                    "transform".into(),
                    transform(
                        self.rng.real(-200.0, 200.0),
                        self.rng.real(-200.0, 200.0),
                        self.rng.real(-0.4, 0.4),
                        1.0,
                        1.0,
                    ),
                );
                match node.kind {
                    "part" => {
                        let index = part_at[*slot].expect("a part");
                        if let Some(mask) = masks[*slot] {
                            object.insert("mask".into(), json!(mask));
                        }
                        object.insert("mesh".into(), meshes[*slot].clone().expect("a mesh"));
                        object.insert(
                            "texture".into(),
                            json!(texture_ids[index % texture_ids.len()]),
                        );
                    }
                    "cage" => {
                        // A resolution and an extent, and **no rest points**:
                        // they are regular by construction, derived from these
                        // three numbers and the node's own transform.
                        object.insert("rows".into(), json!(d.cage_rows));
                        object.insert("columns".into(), json!(d.cage_columns));
                        object.insert("extent".into(), json!(CAGE_EXTENT));
                    }
                    "chain_deformer" => {
                        // `joints` and nothing else — a chain deformer stores
                        // no length and no influence. The order is the
                        // polyline, and it is written as authored.
                        let joints: Vec<Value> = (0..d.joints_per_chain)
                            .map(|along| {
                                json!({
                                    "id": self.ids.next(),
                                    "position": [0.0, along as f64 * JOINT_SPACING],
                                })
                            })
                            .collect();
                        object.insert("joints".into(), Value::Array(joints));
                    }
                    "physics" => {
                        object.insert("angle_damping".into(), json!(self.rng.real(0.2, 0.8)));
                        object.insert("frequency".into(), json!(self.rng.real(0.5, 3.0)));
                        object.insert("gravity".into(), json!(self.rng.real(0.2, 1.5)));
                        object.insert("length".into(), json!(self.rng.real(20.0, 160.0)));
                        object.insert("length_damping".into(), json!(self.rng.real(0.2, 0.8)));
                        if let Some(parameter) = driven.next() {
                            object.insert("output".into(), json!(parameter));
                            object.insert("output_source".into(), json!(["angle"]));
                            object.insert("output_scale".into(), json!([self.rng.real(0.2, 1.5)]));
                        }
                    }
                    _ => {}
                }
                Value::Object(object)
            })
            .collect();

        let containers: Vec<u64> = (0..container_count).map(|slot| planned[slot].id).collect();

        // Counted out of the emitted tree rather than read back off the
        // declaration, so that a tree which does not hold what was asked for
        // reports what it actually holds.
        let mut composites = 0usize;
        let mut cages = 0usize;
        let mut chain_deformers = 0usize;
        let mut physics = 0usize;
        let mut mask_references = 0usize;
        let mut vertices = 0usize;
        let mut triangles = 0usize;
        for node in &nodes {
            match node.get("kind").and_then(Value::as_str) {
                Some("composite") => composites += 1,
                Some("cage") => cages += 1,
                Some("chain_deformer") => chain_deformers += 1,
                Some("physics") => physics += 1,
                _ => {}
            }
            if node.get("mask").is_some() {
                mask_references += 1;
            }
            if let Some(mesh) = node.get("mesh") {
                vertices += mesh
                    .get("vertices")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
                triangles += mesh
                    .get("triangles")
                    .and_then(Value::as_array)
                    .map_or(0, Vec::len);
            }
        }

        let deformer_nesting = deepest_deformer_nesting(&planned);

        Tree {
            nodes,
            parts,
            containers,
            physics,
            composites,
            cages,
            chain_deformers,
            deformer_nesting,
            mask_references,
            vertices,
            triangles,
        }
    }

    /// Bindings: one value per keypoint of the parameter, and for a deformation
    /// one offset per vertex of the mesh it applies to.
    fn bindings(
        &mut self,
        parts: &[(u64, usize)],
        containers: &[u64],
        plans: &[ParameterPlan],
    ) -> Vec<Value> {
        let d = self.dimensions;
        let mut bindings = Vec::with_capacity(d.bindings);
        for index in 0..d.bindings {
            let id = self.ids.next();
            let parameter_at = index % plans.len();
            let keypoints = plans[parameter_at].keypoints;
            // Deformations and transforms alternate. A deformation needs a
            // mesh to apply to, so it targets a part; a transform moves a whole
            // node and targets either.
            let deformation = index % 2 == 0 && !parts.is_empty();
            let (target, values) = if deformation {
                let (node, vertices) = parts[index % parts.len()];
                let values: Vec<Value> = (0..keypoints)
                    .map(|_| {
                        let offsets: Vec<[f64; 2]> = (0..vertices)
                            .map(|_| [self.rng.real(-8.0, 8.0), self.rng.real(-8.0, 8.0)])
                            .collect();
                        json!(offsets)
                    })
                    .collect();
                (node, values)
            } else {
                let targets: Vec<u64> = parts
                    .iter()
                    .map(|(id, _)| *id)
                    .chain(containers.iter().copied())
                    .collect();
                let node = targets[index % targets.len()];
                let values: Vec<Value> = (0..keypoints)
                    .map(|_| {
                        transform(
                            self.rng.real(-20.0, 20.0),
                            self.rng.real(-20.0, 20.0),
                            self.rng.real(-0.3, 0.3),
                            1.0,
                            1.0,
                        )
                    })
                    .collect();
                (node, values)
            };

            bindings.push(json!({
                "id": id,
                "kind": if deformation { "deformation" } else { "transform" },
                "parameter": plans[parameter_at].id,
                "target": target,
                "values": values,
            }));
        }
        bindings
    }

    fn animations(&mut self, plans: &[ParameterPlan]) -> (Vec<Value>, Vec<AchievedAnimation>) {
        let shapes = self.dimensions.animations.clone();
        let mut animations = Vec::with_capacity(shapes.len());
        let mut achieved = Vec::with_capacity(shapes.len());
        for (index, shape) in shapes.iter().enumerate() {
            let (value, summary) = self.animation(index, shape, plans);
            animations.push(value);
            achieved.push(summary);
        }
        (animations, achieved)
    }

    fn animation(
        &mut self,
        index: usize,
        shape: &AnimationShape,
        plans: &[ParameterPlan],
    ) -> (Value, AchievedAnimation) {
        let id = self.ids.next();
        let (counts, median) = match shape.keyframes {
            KeyframeShape::Corpus {
                total,
                peak,
                median,
            } => {
                let drawn = distribution::keyframes_per_track(
                    &mut self.rng,
                    shape.tracks,
                    total,
                    peak,
                    median,
                );
                (drawn.counts, drawn.median)
            }
            KeyframeShape::Flat { per_track } => (
                vec![per_track; shape.tracks],
                if shape.tracks == 0 {
                    0.0
                } else {
                    per_track as f64
                },
            ),
        };

        let tracks: Vec<Value> = counts
            .iter()
            .enumerate()
            .map(|(at, keyframes)| {
                // One track drives one parameter, and an animation carries at
                // most one track per parameter — so the tracks take distinct
                // parameters, which is what caps a track count at the
                // parameter count.
                let plan = &plans[at];
                json!({
                    "blend_in_duration": 0.0,
                    "blend_out_duration": self.rng.real(0.0, 0.5),
                    "id": self.ids.next(),
                    "keyframes": self.keyframes(*keyframes, shape.seconds, &plan.ranges),
                    "parameter": plan.id,
                })
            })
            .collect();

        let mut object = Map::new();
        object.insert("end_behaviour".into(), json!(shape.end_behaviour.token()));
        object.insert("id".into(), json!(id));
        object.insert("name".into(), json!(format!("animation_{index}")));
        object.insert("tracks".into(), Value::Array(tracks));
        if index == 0 {
            object.insert("triggers".into(), json!([{"event": EVENT_ON_LOAD}]));
        }

        let summary = AchievedAnimation {
            tracks: counts.len(),
            keyframes: counts.iter().sum(),
            keyframe_median: median,
            keyframe_peak: counts.iter().copied().max().unwrap_or(0),
        };
        (Value::Object(object), summary)
    }

    /// One track's keyframes: ordered in time, values inside the parameter's
    /// range, one coordinate per axis.
    ///
    /// **One coordinate per axis because `docs/format.md` *Validation* now
    /// requires it**, settled 2026-11-29. It was already what this writer
    /// emitted while the question was `[open]`, so the rule cost the generated
    /// workloads no change — but it is a rule now rather than a convention,
    /// and a file at another arity is refused at load.
    fn keyframes(&mut self, count: usize, seconds: f64, ranges: &[(f64, f64)]) -> Value {
        let last = count.saturating_sub(1).max(1);
        let step = seconds / last as f64;
        debug_assert!(
            step > 2e-6,
            "{count} keyframes over {seconds}s round onto the same time"
        );
        let mut frames = Vec::with_capacity(count);
        for at in 0..count {
            let time = round(at as f64 * step);
            let value: Vec<f64> = ranges
                .iter()
                .map(|(low, high)| self.rng.real(*low, *high))
                .collect();
            let mut frame = Map::new();
            // Linear is the absent form, and the last keyframe of a track
            // opens no segment so it carries no mode at all.
            if at + 1 < count {
                match at % 11 {
                    3 => {
                        frame.insert("interpolation".into(), json!("stepped"));
                    }
                    7 => {
                        frame.insert("interpolation".into(), json!("inverse_stepped"));
                    }
                    5 => {
                        // A Bézier segment stores its two control points on the
                        // keyframe that opens it, their times inside the
                        // segment, endpoints included.
                        let next = round((at + 1) as f64 * step);
                        let span = next - time;
                        let first = round(time + span / 3.0);
                        let second = round(time + span * 2.0 / 3.0);
                        frame.insert("interpolation".into(), json!("bezier"));
                        frame.insert(
                            "control_points".into(),
                            json!([
                                {"time": first.clamp(time, next), "value": self.coordinates(ranges)},
                                {"time": second.clamp(time, next), "value": self.coordinates(ranges)},
                            ]),
                        );
                    }
                    _ => {}
                }
            }
            frame.insert("time".into(), json!(time));
            frame.insert("value".into(), json!(value));
            frames.push(Value::Object(frame));
        }
        Value::Array(frames)
    }

    /// One coordinate per axis, each inside that axis's declared range.
    fn coordinates(&mut self, ranges: &[(f64, f64)]) -> Vec<f64> {
        ranges
            .iter()
            .map(|(low, high)| self.rng.real(*low, *high))
            .collect()
    }

    /// One mapping per declared channel mapping, each carrying a channel and
    /// a response curve **per axis** of the parameter it feeds.
    ///
    /// The per-axis lists are what `one-entry-per-axis` counts, and the
    /// generated corpus reaches the two-axis case on its own: the parameters a
    /// mapping lands on are the first ones built, which are the
    /// two-dimensional ones.
    fn channel_mappings(&mut self, plans: &[ParameterPlan]) -> Vec<Value> {
        (0..self.dimensions.channel_mappings)
            .map(|index| {
                let axes = plans[index].ranges.len();
                let channels: Vec<Value> = (0..axes)
                    // A channel is named outward, never identified: it is
                    // supplied by a source the puppet has never met. The names
                    // a source actually supplies belong to
                    // docs/requirements/performing.md, and a generated workload
                    // has no business inventing one.
                    .map(|axis| json!(format!("channel_{index}_{axis}")))
                    .collect();
                let curves: Vec<Value> = (0..axes)
                    .map(|_| {
                        // Three points ascending strictly by input, which
                        // `response-curve-points-ordered` and
                        // `response-curve-at-least-two-points` both require.
                        json!({"points": [
                            [0.0, 0.0],
                            [0.5, self.rng.real(0.2, 0.8)],
                            [1.0, 1.0],
                        ]})
                    })
                    .collect();
                json!({
                    "channel": channels,
                    "id": self.ids.next(),
                    "parameter": plans[index].id,
                    "response_curve": curves,
                    "source": "",
                })
            })
            .collect()
    }
}

/// `rigel2d.json`: the format name and version, and nothing else.
fn manifest() -> String {
    serde_json::to_string(&json!({
        "format": "rigel2d-puppet",
        "version": {"major": VERSION_MAJOR, "minor": VERSION_MINOR},
    }))
    .expect("the manifest is serialisable")
}

/// A node's local transform. Written whole: `docs/format.md` gives it no
/// default, and a field with no stated default is always written even where its
/// value looks like one.
fn transform(tx: f64, ty: f64, rotation: f64, sx: f64, sy: f64) -> Value {
    json!({"rotation": rotation, "scale": [sx, sy], "translation": [tx, ty]})
}

fn round(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}
