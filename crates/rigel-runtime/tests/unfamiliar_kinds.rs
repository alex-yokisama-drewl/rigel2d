//! `UNK-1` and `UNK-4`, the **evaluated-geometry** halves, over the committed
//! corpus.
//!
//! **Not acceptance tests, and deliberately not in `tests/acceptance/`.**
//! Written by the implementer of the rule they judge, which is why they are
//! not (`docs/testing.md`): tests written by the author of the code encode the
//! code's assumptions. `crates/rigel-format/tests/acceptance/deformation.rs`
//! carries the stored halves of both criteria, written design-blind; the
//! evaluated halves were left to S4c and section L is still owed its rows in
//! `rigel-runtime`'s acceptance suite.
//!
//! **What `UNK-1` turned out to mean.** *The recognised cage enclosing it
//! still acts on it* is the clause that decides the shape: an entry of a kind
//! this build cannot read is **transparent**, not a wall. The subtree beneath
//! it hangs from whatever the entry hangs from, takes every deformer above it,
//! and takes nothing from the entry itself — no transform, no displacement, no
//! containment of its own, because nothing in it may be interpreted
//! ([I1](../../../docs/invariants.md)). `rigel_format::install_work` already
//! prices such a file that way, and says so.

use rigel_format::{Id, Puppet};
use rigel_runtime::Runtime;

#[path = "acceptance/support.rs"]
mod support;

/// The one entry of a kind this build does not know, as the loader kept it.
fn opaque_entry(puppet: &Puppet) -> (Id, Id) {
    let entries = &puppet.preserved.opaque_nodes;
    assert_eq!(
        entries.len(),
        1,
        "the fixture carries one unrecognised node kind, or these tests are \
         about the wrong subject"
    );
    (entries[0].id, entries[0].parent)
}

/// The same puppet with the unrecognised entry **gone**, its children
/// reparented onto whatever it hung from.
///
/// The control `UNK-1` is read against: a build in which the entry contributes
/// nothing has to produce exactly this, because an identity link in a chain of
/// transforms is the link that is not there.
fn without_the_entry(puppet: &Puppet) -> Puppet {
    let (entry, above) = opaque_entry(puppet);
    let mut control = puppet.clone();
    for node in &mut control.nodes {
        if node.parent == entry {
            node.parent = above;
        }
    }
    control.preserved.opaque_nodes.clear();
    control
}

/// Every node's evaluated vertices after one frame, with the named parameter
/// driven to the given position.
fn vertices_at(puppet: Puppet, parameter: &str, at: &[f64]) -> Vec<(Id, Vec<[f32; 2]>)> {
    let id = support::parameter_named(&puppet, parameter);
    let mut runtime = Runtime::install(puppet);
    let handle = support::parameter_handle(&runtime, id);
    runtime
        .drive_parameter(handle, at)
        .expect("the parameter takes a base driver");
    runtime.advance(support::frame());
    let pose = runtime.pose();
    support::all_vertices(&runtime, pose)
}

/// One node's evaluated vertices out of such a run.
fn of(all: &[(Id, Vec<[f32; 2]>)], node: Id) -> &[[f32; 2]] {
    all.iter()
        .find(|(id, _)| *id == node)
        .map(|(_, vertices)| vertices.as_slice())
        .unwrap_or_else(|| panic!("the pass evaluated no node {node:?}"))
}

/// The parameter the cage above the unrecognised entry is bound to, and a
/// position on it well away from its neutral keypoint.
const DRIVEN: &str = "body_lean";
const NEUTRAL: [f64; 2] = [0.0, 0.0];
const AWAY: [f64; 2] = [1.0, 1.0];

// --------------------------------------------------------------------- UNK-1

/// `UNK-1` — **the part beneath the unknown kind draws.**
///
/// The wrong build drops the subtree, so on a stream the hair is missing
/// rather than stiff. Asserted over the evaluated pose rather than over the
/// file, which is the half `rigel-format`'s suite cannot reach.
#[test]
fn unk_1_the_part_beneath_an_unrecognised_kind_draws() {
    let puppet = support::puppet("rigged:future-minor-deformer-kind");
    let (entry, _) = opaque_entry(&puppet);
    let beneath: Vec<Id> = puppet
        .nodes
        .iter()
        .filter(|node| node.parent == entry)
        .map(|node| node.id)
        .collect();
    assert!(
        !beneath.is_empty(),
        "the fixture carries nodes beneath the unrecognised entry"
    );

    let evaluated = vertices_at(puppet, DRIVEN, &AWAY);
    let drawn: Vec<&Id> = beneath
        .iter()
        .filter(|node| !of(&evaluated, **node).is_empty())
        .collect();
    assert!(
        !drawn.is_empty(),
        "nothing beneath the unrecognised entry has any evaluated geometry at \
         all, which is the subtree dropped"
    );
    for node in beneath {
        for vertex in of(&evaluated, node) {
            assert!(
                vertex[0].is_finite() && vertex[1].is_finite(),
                "{node:?} beneath the unrecognised entry evaluated to {vertex:?}"
            );
        }
    }
}

/// `UNK-1` — **the recognised cage enclosing it still acts on it**, and the
/// entry itself displaces nothing.
///
/// One comparison carries both halves, and it is the one that fails against a
/// build reading the entry as a wall: the subtree must evaluate **exactly** as
/// it does with the entry removed and its children hung from the cage. Equal
/// means the entry contributed nothing; the cage's own contribution is still
/// in both sides, which is what the next test holds up on its own.
#[test]
fn unk_1_an_unrecognised_entry_is_an_identity_link_rather_than_a_wall() {
    let puppet = support::puppet("rigged:future-minor-deformer-kind");
    let control = without_the_entry(&puppet);

    let subject = vertices_at(puppet, DRIVEN, &AWAY);
    let flattened = vertices_at(control, DRIVEN, &AWAY);
    for (node, vertices) in &flattened {
        assert_eq!(
            of(&subject, *node),
            vertices.as_slice(),
            "{node:?} does not evaluate as it does with the unrecognised entry \
             removed — the entry is being read as a wall, or interpreted"
        );
    }
}

/// `UNK-1` — the clause the test above cannot carry on its own: that *acts on
/// it* is not vacuous.
///
/// Driving the parameter the enclosing cage is bound to has to move the part
/// beneath the unrecognised entry. A build detaching the subtree leaves it
/// standing at its own rest position whatever the cage does, and the
/// comparison above would still hold if the control were detached too.
#[test]
fn unk_1_driving_the_enclosing_cage_moves_the_subtree_beneath_the_entry() {
    let puppet = support::puppet("rigged:future-minor-deformer-kind");
    let (entry, _) = opaque_entry(&puppet);
    let art = support::node_named(&puppet, "warp_art");
    assert_eq!(
        puppet
            .nodes
            .iter()
            .find(|node| node.id == art)
            .expect("the part is in the tree")
            .parent,
        entry,
        "the part this asserts over sits beneath the unrecognised entry"
    );

    let at_rest = vertices_at(puppet.clone(), DRIVEN, &NEUTRAL);
    let driven = vertices_at(puppet, DRIVEN, &AWAY);
    assert_ne!(
        of(&at_rest, art),
        of(&driven, art),
        "the cage enclosing the unrecognised entry does not reach the part \
         beneath it, so the subtree has been taken out of the deformer above"
    );
}

/// `UNK-1` — and it is the cage's **deformation** that reaches it, not only
/// the transform binding on the same node.
///
/// A build that cascaded the cage's node transform but stopped stage 6 at the
/// unrecognised entry passes the test above and fails this one.
#[test]
fn unk_1_the_cages_deformation_reaches_the_subtree_and_not_only_its_transform() {
    let puppet = support::puppet("rigged:future-minor-deformer-kind");
    let art = support::node_named(&puppet, "warp_art");
    let cage = support::node_named(&puppet, "body");

    let mut without_deformation = puppet.clone();
    let dropped = without_deformation.bindings.len();
    without_deformation.bindings.retain(|binding| {
        !(binding.target == cage && binding.kind == rigel_format::BindingKind::Deformation)
    });
    assert_eq!(
        dropped - without_deformation.bindings.len(),
        1,
        "the cage carries exactly one deformation binding, or this control \
         removes the wrong thing"
    );

    let with = vertices_at(puppet, DRIVEN, &AWAY);
    let out = vertices_at(without_deformation, DRIVEN, &AWAY);
    assert_ne!(
        of(&with, art),
        of(&out, art),
        "removing the cage's deformation binding left the part beneath the \
         unrecognised entry where it was, so only the node transform is \
         cascading and stage 6 stops at the entry"
    );
}

// --------------------------------------------------------------------- UNK-4

/// `UNK-4` — **an unrecognised binding kind contributes nothing, with no
/// default and no guess.**
///
/// The evaluated half: the pose is identical, over the bits, to the same
/// puppet with that binding absent — at the neutral keypoint and away from it,
/// because a build that guessed the nearest known kind would agree at neutral
/// and disagree everywhere else.
#[test]
fn unk_4_an_unrecognised_binding_kind_moves_no_geometry() {
    let puppet = support::puppet("rigged:future-minor-binding-kind");
    assert_eq!(
        puppet.preserved.opaque_bindings.len(),
        1,
        "the fixture carries one unrecognised binding kind"
    );
    let mut absent = puppet.clone();
    absent.preserved.opaque_bindings.clear();

    for at in [NEUTRAL, AWAY] {
        let with = vertices_at(puppet.clone(), DRIVEN, &at);
        let without = vertices_at(absent.clone(), DRIVEN, &at);
        for (node, vertices) in &without {
            assert_eq!(
                of(&with, *node).iter().map(bits).collect::<Vec<_>>(),
                vertices.iter().map(bits).collect::<Vec<_>>(),
                "at {at:?}, {node:?} evaluates differently with the \
                 unrecognised binding present, so something was read off it"
            );
        }
    }
}

/// Over the bits, so that a sign of zero and a `NaN` are differences rather
/// than equalities — the comparison `DET-1` establishes for this suite.
fn bits(vertex: &[f32; 2]) -> [u32; 2] {
    [vertex[0].to_bits(), vertex[1].to_bits()]
}
