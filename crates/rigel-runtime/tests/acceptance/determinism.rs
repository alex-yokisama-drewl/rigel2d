//! Section O — composition is deterministic. `DET-1` … `DET-6`.
//!
//! The scope of the bit-exact claim is **one build, one platform**
//! (`docs/requirements/puppet.md`, which states three distinct claims and is
//! precise about which is promised). The cross-platform tolerance is `[open]`,
//! so nothing here compares two platforms and nothing here invents a figure.

use rigel_format::{CompositionMode, Id};
use rigel_runtime::Embedding;

use crate::support;

/// How many frames a determinism digest covers.
///
/// More than one, because physics is the stage with state: a single frame
/// would be bit-identical in a build whose previous-frame store was broken.
const FRAMES: u32 = 8;

/// Drives every parameter a fixture has that something can drive, to a fixed
/// set of values.
///
/// **Fixed**, which is what the criterion asks for, and chosen in eighths so
/// that nothing here depends on how a decimal rounds. A parameter a physics
/// node drives is skipped: its base driver is the simulation, and *every
/// parameter has at most one base driver* — Studio's drive is refused there,
/// which is [`rigel_runtime::InputRefused::AlreadyDriven`] and is asserted in
/// `animation.rs` under `ADD-5`.
fn drive_fixed_set(runtime: &mut rigel_runtime::Runtime) {
    let driven: Vec<(Id, Vec<f64>)> = runtime
        .puppet()
        .parameters
        .iter()
        .filter(|parameter| {
            !runtime.puppet().nodes.iter().any(|node| match &node.body {
                rigel_format::NodeBody::Physics(physics) => physics.output == parameter.id,
                _ => false,
            })
        })
        .map(|parameter| {
            // One coordinate per axis, each a quarter of the way up its own
            // declared range from its midpoint — inside every range the corpus
            // declares, and not at a keypoint, so interpolation is doing work.
            let value = parameter
                .axes
                .iter()
                .map(|axis| {
                    let [low, high] = axis.range;
                    low + (high - low) * 0.625
                })
                .collect();
            (parameter.id, value)
        })
        .collect();

    for (parameter, value) in driven {
        let handle = support::parameter_handle(runtime, parameter);
        runtime
            .drive_parameter(handle, &value)
            .unwrap_or_else(|refused| panic!("driving {parameter:?} was refused: {refused}"));
    }
}

/// Installs a fixture, drives it and digests what [`FRAMES`] frames produced.
fn digest_of(name: &str) -> u64 {
    let mut runtime = support::installed(name);
    drive_fixed_set(&mut runtime);
    for _ in 0..FRAMES {
        runtime.advance(support::frame());
    }
    support::digest(&runtime, runtime.pose())
}

/// DET-1 — the same build on the same platform is bit-exact: across repeated
/// evaluations, across processes, and across a save-and-reload.
///
/// # The fixture is not the one the criterion names
///
/// `DET-1` says *evaluate `rigged`, with three bindings touching one node*.
/// `rigged` carries **two** bindings on one node — a transform and a
/// deformation on the face part — and its catalogue row says so. Nothing in
/// the corpus carried three until `rigged:three-deform`, which this task
/// added for `DET-4`. Both are evaluated here: `rigged` because the criterion
/// names it, and `rigged:three-deform` because it is the fixture that
/// satisfies the clause. Reported as a finding rather than resolved by
/// quietly dropping the clause.
#[test]
fn det_1_evaluation_is_bit_exact_across_runs_processes_and_a_reload() {
    let digests: Vec<(&str, u64)> = ["rigged", "rigged:three-deform"]
        .into_iter()
        .map(|name| (name, digest_of(name)))
        .collect();

    // The child half of the across-processes assertion runs the same test and
    // prints what it got. Computed above first, so that a build failing at an
    // unimplemented body fails here rather than inside a child.
    if support::is_child() {
        support::print_digest(digests.iter().map(|(_, d)| *d).fold(0, u64::wrapping_add));
        return;
    }

    for (name, digest) in &digests {
        assert_eq!(
            *digest,
            digest_of(name),
            "{name} evaluated differently the second time in one process"
        );

        let scratch = support::Scratch::new(name);
        let path = scratch.join("saved.rigel2d");
        rigel_format::save(&support::puppet(name), &path).expect("the puppet saves");
        let reloaded = rigel_format::load(&path)
            .expect("what we wrote loads")
            .puppet;
        let mut runtime = rigel_runtime::Runtime::install(reloaded);
        drive_fixed_set(&mut runtime);
        for _ in 0..FRAMES {
            runtime.advance(support::frame());
        }
        assert_eq!(
            *digest,
            support::digest(&runtime, runtime.pose()),
            "{name} evaluated differently after a save and a reload"
        );
    }

    let here = digests.iter().map(|(_, d)| *d).fold(0, u64::wrapping_add);
    assert_eq!(
        here,
        // libtest's `--exact` matches the **full** test path, module included.
        // The bare function name filters every test out, so the child runs
        // nothing and prints no digest — which reads as the criterion failing
        // rather than as the filter missing.
        support::digest_from_child(
            "determinism::det_1_evaluation_is_bit_exact_across_runs_processes_and_a_reload"
        ),
        "the same puppet evaluated differently in another process"
    );
}

/// DET-2 — the order parameter values arrive in is not the order deformations
/// apply in.
#[test]
fn det_2_the_order_values_are_assigned_in_changes_nothing() {
    let forwards = {
        let mut runtime = support::installed("rigged:three-deform");
        drive_fixed_set(&mut runtime);
        runtime.advance(support::frame());
        support::all_vertices(&runtime, runtime.pose())
    };

    let backwards = {
        let mut runtime = support::installed("rigged:three-deform");
        let mut parameters: Vec<Id> = runtime
            .puppet()
            .parameters
            .iter()
            .map(|parameter| parameter.id)
            .collect();
        parameters.reverse();
        // The same values as `drive_fixed_set`, assigned last to first.
        for parameter in parameters {
            let declared = runtime
                .puppet()
                .parameters
                .iter()
                .find(|p| p.id == parameter)
                .expect("the parameter is there")
                .clone();
            let driven_by_physics = runtime.puppet().nodes.iter().any(|node| match &node.body {
                rigel_format::NodeBody::Physics(physics) => physics.output == parameter,
                _ => false,
            });
            if driven_by_physics {
                continue;
            }
            let value: Vec<f64> = declared
                .axes
                .iter()
                .map(|axis| {
                    let [low, high] = axis.range;
                    low + (high - low) * 0.625
                })
                .collect();
            let handle = support::parameter_handle(&runtime, parameter);
            runtime
                .drive_parameter(handle, &value)
                .expect("the same values are accepted in the other order");
        }
        runtime.advance(support::frame());
        support::all_vertices(&runtime, runtime.pose())
    };

    assert_eq!(
        forwards, backwards,
        "the geometry depends on the order the values were assigned in"
    );
}

/// DET-3 — the runtime as embedded in Studio and as embedded in Live reach
/// bit-identical geometry from the same puppet and inputs.
///
/// This is the disagreement the shared runtime exists to prevent: a rig that
/// looks right while being authored and wrong while being performed.
#[test]
fn det_3_studio_and_live_evaluate_identically() {
    let digest_for = |embedding| {
        let mut runtime = support::installed_for(embedding, "rigged:three-deform");
        drive_fixed_set(&mut runtime);
        for _ in 0..FRAMES {
            runtime.advance(support::frame());
        }
        support::digest(&runtime, runtime.pose())
    };
    assert_eq!(
        digest_for(Embedding::Studio),
        digest_for(Embedding::Live),
        "the editor and the player disagree about the same puppet"
    );
}

/// DET-4 — the composed deformation equals an expectation derived **by hand
/// from the specified order**, not from the implementation.
///
/// Without this, `DET-1` establishes only that the build repeats itself.
///
/// The fixture's three deformations sit on three parameters whose identifiers
/// run the other way from the bindings', and the offsets on its first vertex
/// are a large value, a small one and the large value's negation. So summing
/// in ascending **binding** identifier — which is what
/// `docs/evaluation.md` specifies — and summing in any order that pairs the
/// two large values first give different answers at the precision the pass
/// evaluates in, and both are committed: `deformation` is the specified one
/// and `regrouped` is what a build that reordered would produce.
#[test]
fn det_4_the_composed_deformation_equals_the_hand_derived_expectation() {
    let puppet = support::puppet("rigged:three-deform");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let mut runtime = rigel_runtime::Runtime::install(puppet);

    for driven in expected["drive"].as_array().expect("a drive list") {
        let parameter = support::id(driven, "parameter");
        let value: Vec<f64> = driven["value"]
            .as_array()
            .expect("a value per axis")
            .iter()
            .map(|v| v.as_f64().expect("a number"))
            .collect();
        let handle = support::parameter_handle(&runtime, parameter);
        runtime
            .drive_parameter(handle, &value)
            .expect("the fixture's own drive list is accepted");
    }
    runtime.advance(support::frame());

    let node = support::node_handle(&runtime, node);
    let found = runtime.pose().deformation(node).to_vec();
    assert_eq!(
        found,
        support::offsets(&expected, "deformation"),
        "the composed deformation is not the hand-derived one"
    );
    assert_ne!(
        found,
        support::offsets(&expected, "regrouped"),
        "the sum was taken in an order the specification does not fix"
    );
}

/// DET-5 — physics is bit-identical across runs under a fixed sequence of
/// injected timesteps.
///
/// Nothing here asserts physics under a **variable** frame interval, because
/// the requirement does not claim it: determinism is claimed given a fixed
/// timestep, and that is a property of time-stepped simulation rather than a
/// defect. The sequence below is irregular and *fixed*, which is the
/// difference — the same irregular sequence twice must give the same bits.
#[test]
fn det_5_physics_is_bit_identical_under_a_fixed_sequence_of_timesteps() {
    const SEQUENCE: [f64; 10] = [
        1.0 / 60.0,
        1.0 / 60.0,
        1.0 / 30.0,
        1.0 / 60.0,
        0.5,
        1.0 / 60.0,
        1.0 / 120.0,
        1.0 / 60.0,
        0.0,
        1.0 / 60.0,
    ];

    let run = || {
        let mut runtime = support::installed("rigged:physics-chain");
        let head = support::parameter_named(runtime.puppet(), "head_turn");
        let handle = support::parameter_handle(&runtime, head);
        // A step input at the anchor, so the chain has something to follow.
        runtime
            .drive_parameter(handle, &[0.75])
            .expect("head turn has no other base driver");
        for seconds in SEQUENCE {
            runtime.advance(support::step(seconds));
        }
        support::digest(&runtime, runtime.pose())
    };

    assert_eq!(run(), run(), "physics differed between two identical runs");
}

/// DET-6 — the stored form carries a composition mode from the first version,
/// its value is the one meaning the fixed order specified now, and `DET-4`'s
/// hand-derived expectation holds for that value.
///
/// The round-trip half is `crates/rigel-format/tests/acceptance/`'s. What is
/// here is the clause that ties the field to the behaviour: a mode added later
/// is a new value and cannot alter a puppet authored before it, which is only
/// true if *this* value is what produced the expectation.
#[test]
fn det_6_the_composition_mode_is_the_one_the_expectation_was_derived_under() {
    let puppet = support::puppet("rigged:three-deform");
    assert_eq!(
        puppet.composition_mode,
        CompositionMode::Sum,
        "the fixture the expectation was derived from declares another mode"
    );
    det_4_the_composed_deformation_equals_the_hand_derived_expectation();
}
