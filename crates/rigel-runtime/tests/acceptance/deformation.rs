//! Section P — the deformation model. `CHAIN-1` … `CHAIN-4`.
//!
//! **`CHAIN-4` has no test here and cannot have one.** *The deformation model
//! offers no weight-painted vertex skinning and no general bone primitive* is
//! a negative over the design, tagged `judgment`: a test can only assert what
//! a build does, never that a primitive is absent from one. It is read at
//! review, against `docs/format.md`'s node-kind table and this crate's
//! surface.

use crate::support;

/// The joint a test moves, and how far.
///
/// The last joint of the chain, so that *the geometry along the chain changes*
/// is a claim about the end of it rather than about a joint that barely moves,
/// and far enough that a build rounding the offset to nothing would still
/// fail.
const JOINT_OFFSET: [f64; 2] = [9.0, -4.0];

/// The joints of the one chain deformer `rigged` carries.
fn chain_of(puppet: &mut rigel_format::Puppet) -> &mut rigel_format::ChainDeformer {
    puppet
        .nodes
        .iter_mut()
        .find_map(|node| match &mut node.body {
            rigel_format::NodeBody::Part(part) => part.chain_deformer.as_mut(),
            _ => None,
        })
        .expect("rigged carries a chain deformer")
}

/// The part the chain deformer is on.
fn chained_part(puppet: &rigel_format::Puppet) -> rigel_format::Id {
    puppet
        .nodes
        .iter()
        .find(|node| {
            matches!(&node.body, rigel_format::NodeBody::Part(part)
                if part.chain_deformer.is_some())
        })
        .expect("rigged carries a chain deformer")
        .id
}

/// CHAIN-1 — the chain deformer survives save and load, and **evaluation
/// after reload is bit-identical**.
///
/// The surviving half — joints and their identifiers intact — is
/// `crates/rigel-format/tests/acceptance/`'s. This is the clause that needs a
/// pass to have run.
#[test]
fn chain_1_evaluation_after_a_reload_is_bit_identical() {
    let before = {
        let mut runtime = support::installed("rigged");
        runtime.advance(support::frame());
        support::digest(&runtime, runtime.pose())
    };

    let scratch = support::Scratch::new("chain-1");
    let path = scratch.join("saved.rigel2d");
    rigel_format::save(&support::puppet("rigged"), &path).expect("the puppet saves");
    let reloaded = rigel_format::load(&path)
        .expect("what we wrote loads")
        .puppet;
    let mut runtime = rigel_runtime::Runtime::install(reloaded);
    runtime.advance(support::frame());

    assert_eq!(
        before,
        support::digest(&runtime, runtime.pose()),
        "the chain deformer evaluates differently after a round trip"
    );
}

/// CHAIN-2 — a chain deformer is a permanent structure, and **evaluating one
/// bakes nothing**.
///
/// The move-it-and-move-it-back half over a file alone is
/// `crates/rigel-format/tests/acceptance/`'s. What this adds is the pass:
/// after a chain has been evaluated, the puppet it was evaluated from is the
/// puppet that was installed, byte for byte. A build that cached the chain's
/// contribution back into per-vertex offsets is the bulk-edit-tool behaviour
/// the requirement rejects, and it would show here and nowhere in the format
/// suite.
#[test]
fn chain_2_evaluating_a_chain_deformer_bakes_nothing_into_the_file() {
    let scratch = support::Scratch::new("chain-2");
    let original = support::saved_bytes(&support::puppet("rigged"), &scratch, "original.rigel2d");

    let mut moved = support::puppet("rigged");
    let joint = chain_of(&mut moved).joints.last_mut().expect("a joint");
    let was = joint.position;
    joint.position = [was[0] + JOINT_OFFSET[0], was[1] + JOINT_OFFSET[1]];

    let mut runtime = rigel_runtime::Runtime::install(moved);
    for _ in 0..4 {
        runtime.advance(support::frame());
    }

    let mut back = runtime.puppet().clone();
    chain_of(&mut back)
        .joints
        .last_mut()
        .expect("a joint")
        .position = was;
    assert_eq!(
        original,
        support::saved_bytes(&back, &scratch, "back.rigel2d"),
        "evaluating the chain left something behind in the file"
    );
}

/// CHAIN-3 — moving one joint changes the evaluated geometry along the chain.
/// Adjusting it later adjusts the rig.
#[test]
fn chain_3_moving_a_joint_changes_the_evaluated_geometry() {
    let part = chained_part(&support::puppet("rigged"));

    let geometry_with = |moved: bool| {
        let mut puppet = support::puppet("rigged");
        if moved {
            let joint = chain_of(&mut puppet).joints.last_mut().expect("a joint");
            joint.position = [
                joint.position[0] + JOINT_OFFSET[0],
                joint.position[1] + JOINT_OFFSET[1],
            ];
        }
        let mut runtime = rigel_runtime::Runtime::install(puppet);
        runtime.advance(support::frame());
        let node = support::node_handle(&runtime, part);
        runtime.pose().vertices(node).to_vec()
    };

    assert_ne!(
        geometry_with(false),
        geometry_with(true),
        "moving a joint of the chain deformer changed no geometry, so the chain is inert"
    );
}
