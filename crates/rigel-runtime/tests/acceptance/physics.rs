//! Section Q — physics and tracks. `PHYS-1` … `PHYS-10`, `TRACK-1`,
//! `TRACK-2`.
//!
//! `TRACK-1` and `TRACK-2` are in `animation.rs`, with the rest of what a
//! track does.
//!
//! **`PHYS-5` has no test and cannot have one.** *A physics node drives at
//! most one parameter* is read at review against the format specification,
//! because a file cannot express a second reference where the format defines
//! one optional slot — there is nothing for a fixture to carry. `PHYS-4` is
//! the behavioural half, for the slot being empty.
//!
//! # What these tests do not assert about scale
//!
//! Translation and rotation only, and by choice rather than because the
//! question is open. `docs/evaluation.md` section 4 settles it: translation
//! and rotation **sum** onto the authored transform and scale **multiplies**
//! into it, which `composing.rs` implements — so `1.0` in a transform
//! binding's scale slot is the identity it reads as, and three such bindings
//! leave a node where it was. Nothing here depends on it; the physics
//! displacement these tests read is a translation and a rotation.

use rigel_format::{Id, NodeBody, Puppet, Transform};
use rigel_runtime::{Pose, Runtime};

use crate::support;

/// How many frames a pendulum is given to move.
const SETTLE: u32 = 30;

/// A node's authored local transform.
fn authored(puppet: &Puppet, node: Id) -> Transform {
    puppet
        .nodes
        .iter()
        .find(|n| n.id == node)
        .expect("the node is there")
        .transform
}

/// How far a node's own composed transform has moved from what was authored.
///
/// A physics node's displacement, in the two components whose contribution
/// identity the documents actually fix.
fn displacement(runtime: &Runtime, pose: &Pose, node: Id) -> [f32; 3] {
    let was = authored(runtime.puppet(), node);
    let now = pose.composed_transform(support::node_handle(runtime, node));
    [
        now.translation[0] - was.translation[0] as f32,
        now.translation[1] - was.translation[1] as f32,
        now.rotation - was.rotation as f32,
    ]
}

/// Installs a puppet and runs it until the pendulums have moved.
fn settled(puppet: Puppet) -> Runtime {
    let mut runtime = Runtime::install(puppet);
    for _ in 0..SETTLE {
        runtime.advance(support::frame());
    }
    runtime
}

/// Every physics node's displacement after [`SETTLE`] frames.
fn displacements(puppet: Puppet) -> Vec<(Id, [f32; 3])> {
    let nodes = support::physics_nodes(&puppet);
    let runtime = settled(puppet);
    nodes
        .into_iter()
        .map(|node| (node, displacement(&runtime, runtime.pose(), node)))
        .collect()
}

/// Sets every physics node's own gravity multiplier.
fn set_node_gravity(puppet: &mut Puppet, scale: impl Fn(f64) -> f64) {
    for node in &mut puppet.nodes {
        if let NodeBody::Physics(physics) = &mut node.body {
            physics.gravity = scale(physics.gravity);
        }
    }
}

/// PHYS-1 — a physics node's anchor is **its own origin, after its ancestors'
/// transforms**, and it finds it with no stored reference to anything.
///
/// The in-the-tree half — an identifier, a parent, a place among its siblings,
/// all surviving a round trip — is
/// `crates/rigel-format/tests/acceptance/`'s. This is the clause that needs a
/// pass: move an ancestor and the point the simulation hangs from moves with
/// it.
///
/// The *no stored reference* half is structural and is asserted by
/// destructuring [`rigel_format::PhysicsNode`] with no `..`: a field added to
/// it later stops this test compiling, which is the only way a reference could
/// arrive.
#[test]
fn phys_1_the_anchor_is_the_nodes_own_origin_and_moves_with_its_ancestors() {
    let puppet = support::puppet("rigged");
    let physics = *support::physics_nodes(&puppet)
        .first()
        .expect("rigged carries a physics subtree");
    let parent = puppet
        .nodes
        .iter()
        .find(|n| n.id == physics)
        .expect("the node is there")
        .parent;

    // Nothing in a physics node names another node. The reserved zero and a
    // parameter identifier are what `output` may hold, and that is a
    // parameter rather than a node.
    for node in &puppet.nodes {
        if let NodeBody::Physics(body) = &node.body {
            let rigel_format::PhysicsNode {
                length: _,
                gravity: _,
                frequency: _,
                angle_damping: _,
                length_damping: _,
                output: _,
                output_source: _,
                output_scale: _,
            } = body;
        }
    }

    let anchor_with_ancestor_at = |offset: f64| {
        let mut puppet = support::puppet("rigged");
        let ancestor = puppet
            .nodes
            .iter_mut()
            .find(|n| n.id == parent)
            .expect("the parent is there");
        ancestor.transform.translation[0] += offset;
        let mut runtime = Runtime::install(puppet);
        runtime.advance(support::frame());
        runtime
            .pose()
            .transform(support::node_handle(&runtime, physics))
            .translation
    };

    let [x_before, y_before] = anchor_with_ancestor_at(0.0);
    let [x_after, y_after] = anchor_with_ancestor_at(40.0);
    assert_eq!(
        (x_after - x_before, y_after),
        (40.0, y_before),
        "the point the simulation hangs from did not move with its ancestor"
    );
}

/// PHYS-2 — a physics node displaces **its own** node's transform, its
/// descendants move with it, and nothing authored is rewritten.
#[test]
fn phys_2_a_physics_node_displaces_its_own_transform_and_stores_nothing() {
    let puppet = support::puppet("rigged");
    let physics = support::physics_nodes(&puppet);
    let (anchor, tip) = (physics[0], physics[1]);

    let scratch = support::Scratch::new("phys-2");
    let before = support::saved_bytes(&puppet, &scratch, "before.rigel2d");

    let runtime = settled(puppet);
    let moved = displacement(&runtime, runtime.pose(), anchor);
    assert_ne!(
        [moved[0], moved[1], moved[2]],
        [0.0, 0.0, 0.0],
        "the bob never left the anchor, so this criterion asserts nothing"
    );

    // Transforms accumulate root-down, so a descendant carries its ancestor's
    // displacement as well as its own.
    let accumulated_tip = runtime
        .pose()
        .transform(support::node_handle(&runtime, tip));
    let accumulated_anchor = runtime
        .pose()
        .transform(support::node_handle(&runtime, anchor));
    let composed_tip = runtime
        .pose()
        .composed_transform(support::node_handle(&runtime, tip));
    // **Composed, not added.** Stage 5 carries a child's own translation
    // through its parent's linear part before adding the parent's own, so a
    // rotated or scaled anchor carries its descendant around with it. Plain
    // addition agrees only where that linear part is the identity, which is
    // where `rigged` happens to sit — so the arithmetic is written out here,
    // by hand off the public `linear` field, rather than asserting a
    // coincidence.
    let carried = [
        accumulated_anchor.linear[0][0] * composed_tip.translation[0]
            + accumulated_anchor.linear[1][0] * composed_tip.translation[1],
        accumulated_anchor.linear[0][1] * composed_tip.translation[0]
            + accumulated_anchor.linear[1][1] * composed_tip.translation[1],
    ];
    assert_eq!(
        accumulated_tip.translation,
        [
            accumulated_anchor.translation[0] + carried[0],
            accumulated_anchor.translation[1] + carried[1],
        ],
        "the descendant of a displaced physics node did not move with it"
    );

    assert_eq!(
        before,
        support::saved_bytes(runtime.puppet(), &scratch, "after.rigel2d"),
        "the simulation wrote itself into the puppet"
    );
}

/// PHYS-3 — **a chain lags by one frame however long it is.**
///
/// With the puppet's gravity at zero every pendulum rests exactly where it
/// was authored, so the only motion in the run is the step input: without
/// that, every link moves on every frame and *first responds* means nothing.
///
/// The response is read off each link's **own** composed transform. A link's
/// accumulated transform moves on the same frame its ancestor does, because
/// transforms accumulate root-down — which is the measurement that makes the
/// accumulating-lag build look correct.
#[test]
fn phys_3_a_chain_lags_by_one_frame_whatever_its_depth() {
    let responds_on = |name: &str| -> u64 {
        let mut puppet = support::puppet(name);
        puppet.gravity = 0.0;
        let last = *support::physics_nodes(&puppet).last().expect("a link");
        let lean = support::parameter_named(&puppet, "body_lean");

        let mut runtime = Runtime::install(puppet);
        for _ in 0..4 {
            runtime.advance(support::frame());
        }
        let at_rest = displacement(&runtime, runtime.pose(), last);

        // The frame the anchor moves on.
        let handle = support::parameter_handle(&runtime, lean);
        runtime
            .drive_parameter(handle, &[0.9, 0.5])
            .expect("body lean has no other base driver");
        runtime.advance(support::frame());
        let moved_on = runtime.pose().frame();
        assert_eq!(
            displacement(&runtime, runtime.pose(), last),
            at_rest,
            "{name}: the last link responded on the same frame as its anchor"
        );

        for _ in 0..8 {
            runtime.advance(support::frame());
            if displacement(&runtime, runtime.pose(), last) != at_rest {
                return runtime.pose().frame() - moved_on;
            }
        }
        panic!("{name}: the last link never responded to the anchor moving");
    };

    assert_eq!(
        (responds_on("rigged"), responds_on("rigged:physics-chain")),
        (1, 1),
        "the lag is not one frame, or it grows with the length of the chain"
    );
}

/// PHYS-4 — driving a parameter is optional, and a node that drives none
/// still displaces its own transform and still carries the chain below it.
///
/// The validates-loads-saves half is
/// `crates/rigel-format/tests/acceptance/`'s.
#[test]
fn phys_4_a_physics_node_driving_nothing_still_simulates() {
    let puppet = support::puppet("rigged");
    let driverless: Vec<Id> = puppet
        .nodes
        .iter()
        .filter(|node| matches!(&node.body, NodeBody::Physics(p) if p.output == Id::NONE))
        .map(|node| node.id)
        .collect();
    assert!(
        !driverless.is_empty(),
        "rigged must carry a physics node that drives nothing, or this asserts nothing"
    );

    let runtime = settled(puppet);
    for node in driverless {
        let moved = displacement(&runtime, runtime.pose(), node);
        assert_ne!(
            moved,
            [0.0, 0.0, 0.0],
            "the physics node that drives no parameter did not simulate"
        );
    }
}

/// PHYS-6 — **one gravity for the puppet, scaled per node.**
///
/// Three assertions, and the first is the one that does not need the
/// integrator's closed form: only the **product** of the puppet's gravity and
/// a node's own multiplier can enter the simulation, so halving one and
/// doubling the other must leave every displacement bit-identical. A build
/// storing gravity per node, or ignoring the multiplier, fails it.
#[test]
fn phys_6_one_gravity_for_the_puppet_scaled_per_node() {
    let baseline = displacements(support::puppet("rigged"));

    let mut scaled = support::puppet("rigged");
    scaled.gravity *= 4.0;
    set_node_gravity(&mut scaled, |g| g / 4.0);
    assert_eq!(
        baseline,
        displacements(scaled),
        "the product of the puppet's gravity and a node's multiplier is not what the \
         simulation reads"
    );

    let mut stronger = support::puppet("rigged");
    stronger.gravity *= 4.0;
    for (node, moved) in displacements(stronger) {
        let was = baseline
            .iter()
            .find(|(id, _)| *id == node)
            .expect("the same node")
            .1;
        assert_ne!(
            moved, was,
            "changing the puppet's gravity left a physics node unchanged"
        );
    }

    // One node's own multiplier, and that node alone.
    let mut one = support::puppet("rigged");
    let changed = *support::physics_nodes(&one)
        .first()
        .expect("a physics node");
    for node in &mut one.nodes {
        if node.id == changed
            && let NodeBody::Physics(physics) = &mut node.body
        {
            physics.gravity *= 4.0;
        }
    }
    let after = displacements(one);
    let moved_at = |nodes: &[(Id, [f32; 3])], id: Id| {
        nodes.iter().find(|(n, _)| *n == id).expect("the node").1
    };
    assert_ne!(
        moved_at(&after, changed),
        moved_at(&baseline, changed),
        "a node's own gravity multiplier changed nothing"
    );
    // Its descendant hangs from it, so its *accumulated* transform must move;
    // what must not is any other node's own displacement — read here off the
    // nodes that are not below the one changed.
    for (node, moved) in &after {
        let below = support::puppet("rigged")
            .nodes
            .iter()
            .find(|n| n.id == *node)
            .expect("the node")
            .parent
            == changed;
        if *node != changed && !below {
            assert_eq!(
                *moved,
                moved_at(&baseline, *node),
                "changing one node's multiplier moved another node"
            );
        }
    }
}

/// PHYS-7 — **physics is the only thing that reads gravity.**
#[test]
fn phys_7_nothing_but_physics_reads_gravity() {
    // A puppet with no physics node: the geometry cannot depend on gravity.
    let geometry_of = |gravity: f64| {
        let mut puppet = support::puppet("one-part");
        puppet.gravity = gravity;
        let mut runtime = Runtime::install(puppet);
        for _ in 0..SETTLE {
            runtime.advance(support::frame());
        }
        support::all_vertices(&runtime, runtime.pose())
    };
    assert_eq!(
        geometry_of(1.0),
        geometry_of(9.0),
        "gravity reached the geometry of a puppet with no physics in it"
    );

    // And in a puppet that does have physics, nothing authored moves.
    let original = support::puppet("rigged");
    let mut changed = support::puppet("rigged");
    changed.gravity = 9.0;
    let mut runtime = Runtime::install(changed);
    for _ in 0..SETTLE {
        runtime.advance(support::frame());
    }
    let mut back = runtime.puppet().clone();
    back.gravity = original.gravity;
    assert_eq!(
        original, back,
        "changing the puppet's gravity changed something other than the puppet's gravity"
    );
}

/// PHYS-8 — **simulation state is never stored.**
///
/// Three claims: a save mid-simulation equals a save at rest; two loads give
/// an identical first frame; and a **failed** load leaves nothing behind, so
/// what is displayed is unchanged ([I4](../../../../docs/invariants.md)).
#[test]
fn phys_8_simulation_state_is_never_stored() {
    let scratch = support::Scratch::new("phys-8");
    let at_rest = support::saved_bytes(&support::puppet("rigged"), &scratch, "rest.rigel2d");

    let runtime = settled(support::puppet("rigged"));
    assert_eq!(
        at_rest,
        support::saved_bytes(runtime.puppet(), &scratch, "mid.rigel2d"),
        "a save mid-simulation differs from a save at rest"
    );

    let first_frame = |()| {
        let mut runtime = Runtime::install(support::puppet("rigged"));
        runtime.advance(support::frame());
        support::digest(&runtime, runtime.pose())
    };
    assert_eq!(
        first_frame(()),
        first_frame(()),
        "two loads of one puppet produced different first frames"
    );

    // A load that fails while a puppet is running changes nothing about it.
    let displayed = support::digest(&runtime, runtime.pose());
    assert!(
        rigel_format::load(&support::fixture("rigged:cycle")).is_err(),
        "the hostile fixture must be refused, or this asserts nothing"
    );
    assert_eq!(
        displayed,
        support::digest(&runtime, runtime.pose()),
        "a failed load disturbed the puppet that was already running"
    );
}

/// PHYS-9 — a physics node driving a parameter that a binding on its own
/// ancestor reads is valid, and **evaluates deterministically**.
///
/// The dataflow cycle is deliberate and is broken in time by the
/// previous-frame read. The validates-loads-saves half is
/// `crates/rigel-format/tests/acceptance/`'s; what is here is that the loop
/// settles rather than diverging, and gives the same bits twice.
#[test]
fn phys_9_a_physics_node_driving_its_own_ancestors_binding_evaluates() {
    let run = || {
        let runtime = settled(support::puppet("rigged:physics-drives-ancestor"));
        support::digest(&runtime, runtime.pose())
    };
    assert_eq!(
        run(),
        run(),
        "the feedback loop did not evaluate the same way twice"
    );

    let runtime = settled(support::puppet("rigged:physics-drives-ancestor"));
    for &node in runtime.nodes() {
        for vertex in runtime.pose().vertices(node) {
            assert!(
                vertex[0].is_finite() && vertex[1].is_finite(),
                "the feedback loop produced a non-finite vertex"
            );
        }
    }
}

/// PHYS-10 — a puppet carrying no gravity is valid and **the default stands**,
/// which is the same figure the per-node multiplier defaults to, so that one
/// field at zero stops every pendulum.
///
/// The stored half — it validates, it loads, a save writes no gravity back —
/// is `crates/rigel-format/tests/acceptance/`'s.
#[test]
fn phys_10_the_default_gravity_stands_and_zero_stops_every_pendulum() {
    let defaulted = support::puppet("rigged:no-gravity");
    let default = defaulted.gravity;

    let mut explicit = support::puppet("rigged");
    explicit.gravity = default;
    assert_eq!(
        displacements(defaulted),
        displacements(explicit),
        "a puppet carrying no gravity simulates differently from one carrying the default"
    );

    let mut stopped = support::puppet("rigged");
    stopped.gravity = 0.0;
    let nodes = support::physics_nodes(&stopped);
    let runtime = settled(stopped);
    for node in nodes {
        assert_eq!(
            displacement(&runtime, runtime.pose(), node),
            [0.0, 0.0, 0.0],
            "a pendulum moved although the puppet's gravity is zero"
        );
    }
}
