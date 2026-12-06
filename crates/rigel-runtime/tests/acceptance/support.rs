//! Scaffolding the acceptance suite shares — **and, since gate 3 was wired,
//! the counters suite beside it**, which reaches this file by `#[path]` rather
//! than copying it. A second copy would be a second thing to keep in step, for
//! the reason the counting allocator is included rather than copied one crate
//! over. Nothing here asserts anything, so sharing it carries nothing across.
//!
//! Nothing here asserts anything. Two rules it follows, both taken from
//! `crates/rigel-format/tests/acceptance/support.rs`, which is the suite this
//! one sits beside:
//!
//! - **a fixture is reached by catalogue name, never by path.** `rigged:deep`
//!   is `rigged.deep.rigel2d` on disk because `:` is not a filename on
//!   Windows, and a renamed file then moves in one place;
//! - **an entity is reached by what it is, never by a hard-coded
//!   identifier.** The corpus is regenerated, and a test naming `Id(31)` stops
//!   finding the mouth-open parameter silently. Where a committed expectation
//!   carries identifiers — which it does, because that is the shape
//!   `rigged:mixed-interpolation` established — they are read out of the
//!   fixture rather than repeated here.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

use rigel_format::{Id, Puppet};
use rigel_runtime::{Embedding, NodeHandle, ParameterHandle, Pose, Runtime, Timestep};

/// Where the committed corpus lives.
///
/// `rigel-fixtures` writes it into `rigel-format`'s test tree, because that is
/// the crate the corpus was built to test first. This suite reads the same
/// files: a second copy would be a second corpus to keep in step.
pub fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("rigel-format")
        .join("tests")
        .join("fixtures")
}

/// One row of `catalogue.json`.
pub struct Fixture {
    pub name: String,
    pub file: String,
    pub accepted: bool,
}

/// The committed corpus, read once per test binary.
pub fn catalogue() -> &'static Vec<Fixture> {
    static CATALOGUE: OnceLock<Vec<Fixture>> = OnceLock::new();
    CATALOGUE.get_or_init(|| {
        let raw = fs::read(fixture_dir().join("catalogue.json")).expect("catalogue.json is read");
        let doc: serde_json::Value = serde_json::from_slice(&raw).expect("catalogue.json is JSON");
        doc["fixtures"]
            .as_array()
            .expect("a fixtures array")
            .iter()
            .map(|f| Fixture {
                name: f["name"].as_str().expect("a name").to_owned(),
                file: f["file"].as_str().expect("a file").to_owned(),
                accepted: f["expect"].as_str() == Some("accepted"),
            })
            .collect()
    })
}

/// The path to a fixture, by catalogue name.
pub fn fixture(name: &str) -> PathBuf {
    let row = catalogue()
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no fixture named {name:?} in catalogue.json"));
    let path = fixture_dir().join(&row.file);
    assert!(path.is_file(), "catalogue names a missing file: {path:?}");
    path
}

/// A fixture, loaded. Panics naming the fixture if it does not load, because a
/// criterion asserted over a file that did not open asserts nothing.
pub fn puppet(name: &str) -> Puppet {
    match rigel_format::load(&fixture(name)) {
        Ok(loaded) => loaded.puppet,
        Err(rejection) => panic!("{name} must load for this criterion: {rejection}"),
    }
}

/// A fixture, loaded and installed.
pub fn installed(name: &str) -> Runtime {
    Runtime::install(puppet(name))
}

/// A fixture, loaded and installed for a stated embedding (`DET-3`).
pub fn installed_for(embedding: Embedding, name: &str) -> Runtime {
    Runtime::install_for(embedding, puppet(name))
}

/// One frame at the rate `docs/requirements/platform.md` states its budgets
/// at. Fixed, because determinism is claimed under a fixed timestep and not
/// under a variable frame interval.
pub fn frame() -> Timestep {
    Timestep::seconds(1.0 / 60.0).expect("a sixtieth of a second is a timestep")
}

/// A timestep of a stated length, for the cases that need an unusual one — a
/// zero step to sample exactly where a seek left the playhead, or a stalled
/// frame.
pub fn step(seconds: f64) -> Timestep {
    Timestep::seconds(seconds).expect("a finite, non-negative timestep")
}

// ------------------------------------------------------- finding entities

/// The parameter of a stated name.
pub fn parameter_named(puppet: &Puppet, name: &str) -> Id {
    puppet
        .parameters
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("the fixture carries no parameter named {name:?}"))
        .id
}

/// The node of a stated name.
pub fn node_named(puppet: &Puppet, name: &str) -> Id {
    puppet
        .nodes
        .iter()
        .find(|n| n.name == name)
        .unwrap_or_else(|| panic!("the fixture carries no node named {name:?}"))
        .id
}

/// The animation of a stated name.
pub fn animation_named(puppet: &Puppet, name: &str) -> Id {
    puppet
        .animations
        .iter()
        .find(|a| a.name == name)
        .unwrap_or_else(|| panic!("the fixture carries no animation named {name:?}"))
        .id
}

/// Every physics node in the tree, in the tree's own order.
pub fn physics_nodes(puppet: &Puppet) -> Vec<Id> {
    puppet
        .nodes
        .iter()
        .filter(|n| matches!(n.body, rigel_format::NodeBody::Physics(_)))
        .map(|n| n.id)
        .collect()
}

/// The handle for a node named in a fixture.
pub fn node_handle(runtime: &Runtime, id: Id) -> NodeHandle {
    runtime
        .node(id)
        .unwrap_or_else(|| panic!("the installed puppet has no node {id:?}"))
}

/// The handle for a parameter named in a fixture.
pub fn parameter_handle(runtime: &Runtime, id: Id) -> ParameterHandle {
    runtime
        .parameter(id)
        .unwrap_or_else(|| panic!("the installed puppet has no parameter {id:?}"))
}

// -------------------------------------------------- committed expectations

/// The namespace a fixture's committed expectations ride in.
///
/// Marked extension data, so they are inert, valid and carried through a save
/// untouched — `rigged:mixed-interpolation` established the shape and
/// `docs/requirements/puppet-acceptance.md` requires every hand-derived
/// expectation to be committed with the fixture rather than taken from an
/// implementation.
pub const EXPECTATIONS: &str = "com.rigel2d.fixture-expectations";

/// A fixture's committed expectation, parsed.
///
/// Panics when it is absent: a criterion whose expectation went missing must
/// fail loudly rather than quietly assert nothing.
pub fn expectations(puppet: &Puppet) -> serde_json::Value {
    let entry = puppet
        .extensions
        .entries
        .iter()
        .find(|e| e.namespace == EXPECTATIONS)
        .expect("the fixture carries its committed expectations");
    serde_json::from_slice(&entry.data).expect("the expectations are JSON")
}

/// A committed expectation held on one **entity** rather than on the puppet.
///
/// `rigged:mixed-interpolation` carries its samples on the animation they
/// belong to, and the loader keeps extension data on an entity that has no
/// typed slot for it in [`rigel_format::Preserved`] — owner, path, and the
/// members it could not place. So this is the route to it, and
/// [`expectations`] is the route to the ones carried on the puppet itself.
pub fn expectations_of(puppet: &Puppet, owner: Id) -> serde_json::Value {
    let held = puppet
        .preserved
        .members
        .iter()
        .find(|held| held.owner == owner && held.path.is_empty())
        .expect("the entity carries preserved material");
    let (_, bytes) = held
        .members
        .iter()
        .find(|(key, _)| key == "x")
        .expect("the preserved material is an `x` block");
    let block: serde_json::Value =
        serde_json::from_slice(bytes).expect("the extension block is JSON");
    block[EXPECTATIONS]["data"].clone()
}

/// A number out of an expectation.
pub fn number(value: &serde_json::Value, key: &str) -> f64 {
    value[key]
        .as_f64()
        .unwrap_or_else(|| panic!("the expectation carries no number at {key:?}"))
}

/// An identifier out of an expectation.
pub fn id(value: &serde_json::Value, key: &str) -> Id {
    Id(value[key]
        .as_u64()
        .unwrap_or_else(|| panic!("the expectation carries no identifier at {key:?}")))
}

/// A list of identifiers out of an expectation.
pub fn ids(value: &serde_json::Value, key: &str) -> Vec<Id> {
    value[key]
        .as_array()
        .unwrap_or_else(|| panic!("the expectation carries no list at {key:?}"))
        .iter()
        .map(|v| Id(v.as_u64().expect("an identifier")))
        .collect()
}

/// A list of two-dimensional offsets out of an expectation, at the precision
/// the pass evaluates in.
pub fn offsets(value: &serde_json::Value, key: &str) -> Vec<[f32; 2]> {
    value[key]
        .as_array()
        .unwrap_or_else(|| panic!("the expectation carries no offsets at {key:?}"))
        .iter()
        .map(|pair| {
            let pair = pair.as_array().expect("an offset is a pair");
            [
                pair[0].as_f64().expect("a number") as f32,
                pair[1].as_f64().expect("a number") as f32,
            ]
        })
        .collect()
}

// --------------------------------------------------------------- digesting

/// A digest of everything one pass produced, over every node.
///
/// **Over the bits, not over the values.** `DET-1` is a bit-exactness claim,
/// so the comparison has to be one that two `NaN`s fail and `0.0` and `-0.0`
/// fail: `to_bits` gives that and `==` does not.
pub fn digest(runtime: &Runtime, pose: &Pose) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |bits: u32| {
        for byte in bits.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x1000_0000_01b3);
        }
    };
    for &node in runtime.nodes() {
        // The accumulated transform is an affine matrix, so its components
        // are the two linear columns and the translation one. Hashing a
        // matrix is the same claim as hashing the triple it replaced — every
        // component, over its bits.
        let transform = pose.transform(node);
        for value in [
            transform.translation[0],
            transform.translation[1],
            transform.linear[0][0],
            transform.linear[0][1],
            transform.linear[1][0],
            transform.linear[1][1],
        ] {
            eat(value.to_bits());
        }
        for vertex in pose.vertices(node) {
            eat(vertex[0].to_bits());
            eat(vertex[1].to_bits());
        }
        for offset in pose.deformation(node) {
            eat(offset[0].to_bits());
            eat(offset[1].to_bits());
        }
    }
    hash
}

/// Every evaluated vertex of every node, for an assertion that wants to name
/// the node that differs rather than report a digest that does not match.
pub fn all_vertices(runtime: &Runtime, pose: &Pose) -> Vec<(Id, Vec<[f32; 2]>)> {
    runtime
        .nodes()
        .iter()
        .copied()
        .map(|node| (runtime.node_id(node), pose.vertices(node).to_vec()))
        .collect()
}

// ------------------------------------------------------------ tracing a run

/// What one run produced, frame by frame, **over the bits**.
///
/// The construction `TRACK-2` and `CLAMP-3` share, and the reason it is here
/// rather than in either test: *record a run's stage 2 values, replay them
/// into a control run that differs in exactly the thing under test, and
/// compare bit patterns.* Both rows ask for a comparison that a `NaN` and a
/// sign of zero fail, which is the same reason [`digest`] hashes `to_bits`
/// and not the values.
///
/// A trace holds every parameter, not a chosen few: a criterion that says
/// *and nothing else moved* has to look at everything, and the parameter a
/// build moves by mistake is the one nobody listed.
pub struct Trace {
    parameters: Vec<Id>,
    /// Frame, then parameter, then axis.
    values: Vec<Vec<Vec<u32>>>,
    /// One digest of the whole pose per frame — every node's transform,
    /// vertices and deformation, over their bits.
    geometry: Vec<u64>,
    /// Whether every evaluated vertex of that frame was finite.
    finite: Vec<bool>,
}

impl Trace {
    pub fn frames(&self) -> usize {
        self.values.len()
    }

    pub fn parameters(&self) -> &[Id] {
        &self.parameters
    }

    fn index(&self, parameter: Id) -> usize {
        self.parameters
            .iter()
            .position(|id| *id == parameter)
            .unwrap_or_else(|| panic!("the traced run has no parameter {parameter:?}"))
    }

    /// One parameter's sampled sequence, over the bits.
    pub fn bits(&self, parameter: Id) -> Vec<Vec<u32>> {
        let index = self.index(parameter);
        self.values
            .iter()
            .map(|frame| frame[index].clone())
            .collect()
    }

    /// One parameter at one frame, over the bits.
    pub fn bits_at(&self, parameter: Id, frame: usize) -> &[u32] {
        &self.values[frame][self.index(parameter)]
    }

    /// One parameter at one frame, as a value per axis, for a control run to
    /// be driven with.
    ///
    /// `f32` widens to `f64` exactly and narrows back exactly, so a replay
    /// carries the first run's rounding rather than redoing it — which is
    /// what makes the comparison a bit-identity rather than a tolerance
    /// (`TRACK-2`, and `ADD-2` for the rounding a re-derivation would meet).
    pub fn values_at(&self, parameter: Id, frame: usize) -> Vec<f64> {
        self.bits_at(parameter, frame)
            .iter()
            .map(|bits| f64::from(f32::from_bits(*bits)))
            .collect()
    }

    /// Whether a parameter held its first sample for the whole run.
    pub fn holds_still(&self, parameter: Id) -> bool {
        let index = self.index(parameter);
        self.values
            .iter()
            .all(|frame| frame[index] == self.values[0][index])
    }

    /// The per-frame pose digests, for a criterion asserting that geometry
    /// agreed too.
    pub fn geometry(&self) -> &[u64] {
        &self.geometry
    }

    /// The first frame at which any evaluated vertex was not finite.
    pub fn first_non_finite(&self) -> Option<usize> {
        self.finite.iter().position(|finite| !finite)
    }
}

/// Advances a runtime for a number of frames at [`frame`], recording a
/// [`Trace`].
///
/// `before_frame` runs **before** each `advance`, which is where a control
/// run drives the parameters it is replaying: a value driven before a frame
/// is the value that frame evaluates, so the two runs' frame indices line up.
pub fn trace(
    runtime: &mut Runtime,
    frames: usize,
    mut before_frame: impl FnMut(&mut Runtime, usize),
) -> Trace {
    let parameters: Vec<Id> = runtime.puppet().parameters.iter().map(|p| p.id).collect();
    let mut values = Vec::with_capacity(frames);
    let mut geometry = Vec::with_capacity(frames);
    let mut finite = Vec::with_capacity(frames);
    for index in 0..frames {
        before_frame(runtime, index);
        runtime.advance(frame());
        let pose = runtime.pose();
        values.push(
            parameters
                .iter()
                .map(|id| {
                    pose.parameter(parameter_handle(runtime, *id))
                        .iter()
                        .map(|value| value.to_bits())
                        .collect::<Vec<u32>>()
                })
                .collect::<Vec<_>>(),
        );
        geometry.push(digest(runtime, pose));
        finite.push(runtime.nodes().iter().copied().all(|node| {
            pose.vertices(node)
                .iter()
                .all(|vertex| vertex[0].is_finite() && vertex[1].is_finite())
        }));
    }
    Trace {
        parameters,
        values,
        geometry,
        finite,
    }
}

// ---------------------------------------------------------- child processes

/// The variable that tells a test it is the child half of an across-processes
/// assertion.
pub const CHILD: &str = "RIGEL_ACCEPTANCE_CHILD";

/// Whether this process is that child.
pub fn is_child() -> bool {
    std::env::var_os(CHILD).is_some()
}

/// Runs one test of this binary again, in a fresh process, and returns the
/// digest it printed.
///
/// `DET-1` claims bit-exactness **across processes**, which no amount of
/// re-running inside one establishes: address-space layout, allocation order
/// and anything seeded from the environment differ between two processes and
/// not between two calls.
///
/// The caller computes its own digest **first**. A child that panicked prints
/// no digest, and the parent's failure would then be about the child rather
/// than about the criterion.
pub fn digest_from_child(test_name: &str) -> u64 {
    let exe = std::env::current_exe().expect("the test binary has a path");
    let output = process::Command::new(exe)
        .args(["--exact", test_name, "--nocapture", "--test-threads=1"])
        .env(CHILD, "1")
        .output()
        .expect("the child process runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    // The marker is found **anywhere in a line**, not at its start. Under
    // `--nocapture` libtest writes `test <name> ... ` without a newline and the
    // test's own output lands on that same line, so the digest arrives as
    // `test determinism::det_1_... ... DIGEST 1745…`. Anchoring at the start
    // reads as *the child printed no digest* while the child printed one.
    let digest = stdout
        .lines()
        .find_map(|line| line.split("DIGEST ").nth(1))
        .unwrap_or_else(|| {
            panic!("the child running {test_name} printed no digest:\n{stdout}");
        });
    digest
        .split_whitespace()
        .next()
        .expect("the marker is followed by the digest")
        .parse()
        .expect("the digest is a number")
}

/// Prints a digest for the parent half of [`digest_from_child`] to read.
pub fn print_digest(digest: u64) {
    println!("DIGEST {digest}");
}

// ------------------------------------------------------------------ scratch

/// A fresh, empty directory outside the repository, removed however the test
/// leaves.
///
/// The corpus is read-only, so a test that saves saves here. The guard is not
/// optional: `docs/concerns/performance.md` carries what a suite that removed
/// its directories only on the success path cost once.
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new(label: &str) -> Scratch {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "rigel2d-runtime-acceptance-{}-{}-{}",
            process::id(),
            n,
            label.replace(['/', ':'], "-")
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch directory");
        Scratch(dir)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// A path inside the directory, for a file a test is about to write.
    pub fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A generated workload, written into a scratch directory and **not loaded**.
///
/// The half [`workload`] is built on, split out for `CNT-6`: the quantities
/// that criterion is about are a *load's*, so the test has to be the one that
/// performs the load and takes the counters off the call that did the work.
/// Everything else wants the puppet and reaches it through [`workload`].
pub fn workload_file(declared: rigel_workload::Dimensions, label: &str) -> (PathBuf, Scratch) {
    let built = rigel_workload::build(&declared).unwrap_or_else(|problems| {
        let reasons: Vec<String> = problems.iter().map(|problem| problem.to_string()).collect();
        panic!(
            "the {label} declaration cannot be built:\n  {}",
            reasons.join("\n  ")
        )
    });
    let scratch = Scratch::new(label);
    let path = built
        .write_into(scratch.path())
        .expect("the workload is written");
    (path, scratch)
}

/// A generated workload, written into a scratch directory, loaded and
/// installed.
///
/// `reference` and `stress` are generated rather than committed — three
/// hundred megabytes is why a generator is committed instead — so a criterion
/// naming one reaches it this way. The generator shares no code with this
/// crate, which is what makes the file one from outside rather than one of
/// ours.
///
/// **Scaffolding, here rather than in a criteria module**, because two of them
/// need it: `render.rs` for the counter criteria and `workload_dimensions.rs`
/// for the dimension-table row that only a recorded frame can check.
pub fn workload(declared: rigel_workload::Dimensions, label: &str) -> (Runtime, Scratch) {
    let (path, scratch) = workload_file(declared, label);
    let puppet = match rigel_format::load(&path) {
        Ok(loaded) => loaded.puppet,
        Err(rejection) => panic!("{label} does not load: {rejection}"),
    };
    (Runtime::install(puppet), scratch)
}

/// Saves a puppet into a scratch directory and returns its bytes.
pub fn saved_bytes(puppet: &Puppet, scratch: &Scratch, name: &str) -> Vec<u8> {
    let path = scratch.join(name);
    rigel_format::save(puppet, &path).expect("the puppet saves");
    fs::read(&path).expect("the saved file reads")
}

// ------------------------------------------------------ the opacity seams

/// A node's evaluated opacity after a frame.
///
/// **A seam, not an assertion.** It was written while nothing evaluated an
/// opacity, so that the `OPA-` tests could be written against the criteria
/// before there was an implementation to read — a criterion is confirmed by a
/// test that is written and fails for the stated reason
/// (`.claude/rules/testing.md`), and the alternative — tests naming a method
/// which does not exist — is a suite that does not compile and so runs none of
/// its other criteria.
///
/// **Wired by task 4**, to the accessor the seam named: one line, in this
/// file, and nothing in `opacity.rs` touched.
pub fn opacity_of(pose: &Pose, node: NodeHandle) -> f32 {
    pose.opacity(node)
}

/// The rule of `docs/evaluation.md` stage 4, as a function: a node's stored
/// opacity and the factors its bindings contributed, composed.
///
/// **A seam for the one criterion no file can reach.** `OPA-9` asserts that a
/// **non-finite** factor resolves to `1`, and no lawful file is known to
/// produce one — the completion is finite arithmetic over values the
/// validator has already bounded. So the criterion is an injection test
/// permanently, and this is what it injects into.
///
/// **Wired by task 4** to `rigel_runtime::compose_opacity`, which is the
/// composition stage's own arithmetic rather than a copy of it: it folds
/// `rigel_runtime::opacity_factor`, and that function is the single place the
/// clamp and the non-finite fallback are written — the pass multiplies each
/// contribution into the pose through the same one. So what this exercises is
/// shipped code, and the two cannot disagree about a factor without the whole
/// pass disagreeing with itself.
pub fn opacity_from_factors(stored: f32, factors: &[f32]) -> f32 {
    rigel_runtime::compose_opacity(stored, factors)
}
