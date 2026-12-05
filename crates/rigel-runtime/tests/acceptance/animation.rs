//! Section R, the evaluation half — `TRACK-1`, `TRACK-2`, `ADD-*`,
//! `CLAMP-1` … `CLAMP-6`, `INTERP-1` … `INTERP-5`, `END-1` … `END-3`,
//! `LONG-1`, `LONG-2`, `UNF-1`.
//!
//! Several criteria in this section have no test here:
//!
//! - **`CLAMP-7`** is a `gate`. A person authors a layer that exceeds a
//!   parameter's range in Studio, and *wrong looks like* nothing marking that
//!   the layer is being clamped until it is seen on stream. Studio does not
//!   exist, so the gate is owed when its interface does.
//! - **`INTERP-6`** is `judgment`: *no loop whose exit depends on the
//!   arithmetic*, read at review. `INTERP-5` is the behavioural half and is
//!   here.
//! - **`END-4`** is `judgment`, and its reading is already
//!   `crates/rigel-format/tests/acceptance/`'s: the puppet carries no
//!   animation kind beside the end behaviour.
//! - **`LONG-3`** is `judgment`: the active keyframe is found by a cursor or a
//!   binary search and never a scan. `LONG-2` is the correctness half.
//! - **`LONG-4`** is met by S3 and is not this feature's.
//! - **`INTERP-3`** is not this feature's either, and the reason is worth
//!   stating because its identifier is inside the `INTERP-*` range this task
//!   was given. It is about **editing**: *for every operation that inserts or
//!   deletes a keyframe … and undo restores the bytes exactly*. No such
//!   operation exists in any crate — the evaluation pass reads a puppet and
//!   never edits one — and the half that can be asserted without them, that
//!   each mode is paired with its own segment in the stored form, is already
//!   in `crates/rigel-format/tests/acceptance/`. It is owed by whatever builds
//!   Studio's timeline.

use rigel_format::{BindingKind, Id, Interpolation, Puppet};
use rigel_runtime::{ClampState, Runtime, predicted_clamps};

use crate::support;

/// Installs a fixture and plays a list of animations.
fn playing(fixture: &str, animations: &[Id]) -> Runtime {
    let mut runtime = support::installed(fixture);
    for animation in animations {
        let handle = runtime
            .animation(*animation)
            .unwrap_or_else(|| panic!("the fixture carries no animation {animation:?}"));
        runtime.play(handle);
    }
    runtime
}

/// A parameter's evaluated value, after one frame.
fn value_of(runtime: &Runtime, parameter: Id) -> Vec<f32> {
    runtime
        .pose()
        .parameter(support::parameter_handle(runtime, parameter))
        .to_vec()
}

/// Runs one of a fixture's committed cases and returns what the parameter
/// evaluated to.
///
/// A case names the channel value to feed, the animations to play and the
/// parameter to read. All three come out of the fixture, because the
/// expectation beside them was derived by hand against exactly those.
fn evaluate_case(fixture: &str, channel: Option<&str>, case: &serde_json::Value) -> Vec<f32> {
    let play = support::ids(case, "play");
    let mut runtime = playing(fixture, &play);
    if let (Some(channel), Some(value)) = (channel, case["channel_value"].as_f64()) {
        let handle = runtime
            .connect_channel(channel)
            .unwrap_or_else(|| panic!("the fixture carries no mapping for {channel:?}"));
        runtime
            .set_channel(handle, value)
            .expect("the fixture's own channel value is accepted");
    }
    runtime.advance(support::frame());
    value_of(&runtime, support::id(case, "parameter"))
}

/// The committed cases of a fixture, by name.
fn case<'a>(expected: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    expected["cases"]
        .as_array()
        .expect("the fixture carries its cases")
        .iter()
        .find(|c| c["name"].as_str() == Some(name))
        .unwrap_or_else(|| panic!("the fixture carries no case named {name:?}"))
}

/// A parameter's neutral keypoint, over the bits, at the precision the pass
/// evaluates in.
fn neutral_bits(puppet: &Puppet, parameter: Id) -> Vec<u32> {
    puppet
        .parameters
        .iter()
        .find(|p| p.id == parameter)
        .expect("the fixture carries the parameter")
        .keypoints
        .iter()
        .find(|keypoint| keypoint.neutral)
        .expect("exactly one keypoint is the neutral one")
        .position
        .iter()
        .map(|coordinate| (*coordinate as f32).to_bits())
        .collect()
}

/// Whether a binding on this parameter reaches a physics node's
/// [anchor](../../../docs/vocabulary.md) — the one route by which driving a
/// parameter may legitimately reach a parameter no track names.
///
/// Read out of the tree rather than written down here, because the answer is
/// a property of the fixture and a fixture is regenerated.
///
/// # Three routes, because an anchor is built out of two halves
///
/// An anchor is *the ancestors' accumulated transform composed with the
/// node's own composed transform, including any deformer displacement of its
/// origin and excluding its own physics displacement*
/// ([evaluation.md](../../../docs/evaluation.md), *Physics reads backwards,
/// once*), and the binding kinds reach different parts of it:
///
/// | Kind | Reaches an anchor when its target is |
/// |---|---|
/// | `transform` | the physics node itself, or a node above it — it moves that node's own composed transform, or an ancestor's accumulated one |
/// | `deformation` | a **deformer enclosing the physics node**, which displaces that node's own origin and so moves the point it hangs from (S4c tasks 4b and 8b) |
/// | `joint` | a **joint**, never a node, so the chain deformer owning that joint is what the tree is walked from — under the same rule as a deformation binding |
///
/// **Until S4c this was *any* binding whose target is at or above a physics
/// node**, which [plan.md](../../../docs/wip/plan.md) recorded as knowingly
/// wrong: before a deformer displaced descendant origins, a deformation
/// binding moved no anchor at all, and a `joint` binding's target is a joint
/// identifier that `is_at_or_above` can never match against a node's, so it
/// read every driven chain as reaching nothing.
///
/// **The deformer rows said *the physics node's parent* until task 8b**, and
/// said it because `physics::anchors` rebuilt the anchor from the parent's
/// transform alone — so a deformer that was the physics node's **direct
/// parent** displaced that node's own origin and left the anchor where it
/// was. That was the gap task 8b closed, and the row now says what the model
/// says: a deformer anywhere above the node moves the point it hangs from.
fn moves_a_physics_anchor(puppet: &Puppet, parameter: Id) -> bool {
    let physics = support::physics_nodes(puppet);
    puppet
        .bindings
        .iter()
        .filter(|binding| binding.parameter == parameter)
        .any(|binding| match binding.kind {
            BindingKind::Transform => physics
                .iter()
                .any(|node| is_at_or_above(puppet, binding.target, *node)),
            BindingKind::Deformation => physics
                .iter()
                .any(|node| is_above(puppet, binding.target, *node)),
            // An `opacity` binding moves no anchor: it changes how a node is
            // drawn and never where it is.
            BindingKind::Opacity => false,
            // A `joint` binding names a joint, which is not a node and never
            // appears in the tree as an entry of its own
            // (`docs/vocabulary.md`). What bends is the chain that owns it.
            BindingKind::Joint => chain_owning(puppet, binding.target)
                .is_some_and(|chain| physics.iter().any(|node| is_above(puppet, chain, *node))),
        })
}

/// The chain deformer carrying a joint of this identifier, if any.
fn chain_owning(puppet: &Puppet, joint: Id) -> Option<Id> {
    puppet
        .nodes
        .iter()
        .find(|node| match &node.body {
            rigel_format::NodeBody::ChainDeformer(chain) => {
                chain.joints.iter().any(|carried| carried.id == joint)
            }
            _ => false,
        })
        .map(|node| node.id)
}

/// Whether `ancestor` is `node` itself or sits above it in the tree.
fn is_at_or_above(puppet: &Puppet, ancestor: Id, node: Id) -> bool {
    let mut walk = Some(node);
    while let Some(id) = walk {
        if id == ancestor {
            return true;
        }
        walk = puppet
            .nodes
            .iter()
            .find(|candidate| candidate.id == id)
            .map(|candidate| candidate.parent)
            .filter(|parent| *parent != Id::NONE);
    }
    false
}

/// Whether `ancestor` sits **strictly** above `node`. A deformer does not
/// deform itself, so this is the relation the two deformer rows take.
fn is_above(puppet: &Puppet, ancestor: Id, node: Id) -> bool {
    ancestor != node && is_at_or_above(puppet, ancestor, node)
}

/// Whether driving this parameter away from its neutral keypoint changes any
/// physics node's **simulation**, which is the thing an anchor that moved
/// changes and the thing one that did not leaves alone.
///
/// Read off [`rigel_runtime::Pose::composed_transform`], which is the node's
/// own composed transform with its simulated displacement added — so a
/// parameter reaching the anchor shows up in it, and a parameter reaching the
/// node's evaluated origin without reaching its anchor does not.
fn a_physics_simulation_moves(puppet: &Puppet, parameter: Id, away: &[f64]) -> bool {
    let physics = support::physics_nodes(puppet);
    let neutral: Vec<f64> = neutral_bits(puppet, parameter)
        .iter()
        .map(|bits| f64::from(f32::from_bits(*bits)))
        .collect();
    let run = |at: &[f64]| -> Vec<[u32; 3]> {
        let mut runtime = Runtime::install(puppet.clone());
        let handle = support::parameter_handle(&runtime, parameter);
        runtime
            .drive_parameter(handle, at)
            .expect("the parameter takes a base driver");
        // Several frames, because the one backward read makes a physics node
        // lag by a frame and a chain of them by no more than one.
        for _ in 0..8 {
            runtime.advance(support::frame());
        }
        let pose = runtime.pose();
        physics
            .iter()
            .map(|node| {
                let placed = pose.composed_transform(support::node_handle(&runtime, *node));
                [
                    placed.rotation.to_bits(),
                    placed.translation[0].to_bits(),
                    placed.translation[1].to_bits(),
                ]
            })
            .collect()
    };
    run(&neutral) != run(away)
}

/// **Not a criterion.** The implementer's check of `moves_a_physics_anchor`
/// above, which `docs/wip/plan.md` carried as knowingly wrong from S4b until a
/// deformer displaced descendant origins.
///
/// It is here rather than beside the implementation because the predicate is,
/// and because what it has to be checked against is the pass: for each case
/// the predicate's answer must be the one the runtime gives when the parameter
/// is actually driven.
///
/// Four shapes, each one binding kind on `body_lean` with the others removed
/// so that no row can pass on another's route:
///
/// | Shape | Why it is here |
/// |---|---|
/// | the cage's `transform` binding | the route the old reading got right |
/// | the cage's `deformation` binding | the route that became real at task 4b |
/// | the chain's `joint` bindings, with a physics subtree moved under the chain | **the row the old reading fails**: a joint binding's target is a joint identifier, which a walk up the node tree can never match |
/// | the chain's `joint` bindings, with the tree left alone | the converse, so that *true* is not what the predicate says about every joint binding |
/// | the cage's `deformation` binding, with the **second** physics node moved out from under the cage | **the row the parent-based reading fails**: the only physics node left beneath the cage is its direct child, whose own origin displacement the anchor did not carry until task 8b |
#[test]
fn the_physics_anchor_predicate_agrees_with_the_pass() {
    let subject = support::puppet("rigged");
    let lean = support::parameter_named(&subject, "body_lean");
    let cage = support::node_named(&subject, "body");
    let chain = support::node_named(&subject, "hair_chain");
    let hanging = support::node_named(&subject, "hair_physics");

    // One binding kind on `body_lean` at a time. Bindings on other parameters
    // stay: nothing drives those, so they sit at their neutral keypoint and
    // contribute the same thing in both runs.
    let only = |kind: BindingKind| -> Puppet {
        let mut thinned = subject.clone();
        thinned.animations.clear();
        thinned
            .bindings
            .retain(|binding| binding.parameter != lean || binding.kind == kind);
        thinned
    };
    // The physics subtree moved under the chain deformer, which may contain
    // any kind. Its *parent* is then the chain, and the anchor of the node
    // beneath it is the one the chain's bend reaches.
    let under_the_chain = |mut puppet: Puppet| -> Puppet {
        for node in &mut puppet.nodes {
            if node.id == hanging {
                node.parent = chain;
            }
        }
        puppet
    };
    // The second physics node hung from the root instead, so the only one
    // left beneath the cage is the cage's **direct child** — the shape
    // `rigged` does not isolate, and the one a predicate reading the
    // *parent's* enclosing deformers answers *no* for.
    let one_beneath_the_cage = |mut puppet: Puppet| -> Puppet {
        let root = puppet.root;
        for node in &mut puppet.nodes {
            if node.parent == hanging {
                node.parent = root;
            }
        }
        puppet
    };

    let away = [1.0, 1.0];
    for (label, puppet) in [
        ("the cage's transform binding", only(BindingKind::Transform)),
        (
            "the cage's deformation binding",
            only(BindingKind::Deformation),
        ),
        (
            "the chain's joint bindings, over a physics subtree beneath it",
            under_the_chain(only(BindingKind::Joint)),
        ),
        (
            "the chain's joint bindings, over the tree as it stands",
            only(BindingKind::Joint),
        ),
        (
            "the cage's deformation binding, over one physics node hanging \
             straight from the cage",
            one_beneath_the_cage(only(BindingKind::Deformation)),
        ),
    ] {
        assert!(
            puppet.bindings.iter().any(|b| b.parameter == lean),
            "{label}: the shape kept no binding on the parameter at all"
        );
        assert_eq!(
            moves_a_physics_anchor(&puppet, lean),
            a_physics_simulation_moves(&puppet, lean, &away),
            "{label}: the predicate disagrees with what driving the parameter \
             does to the simulation"
        );
    }

    // And the two joint shapes are not one answer, or the agreement above
    // would hold for a predicate that returned a constant — and the row the
    // old reading fails would be indistinguishable from the row it passes.
    assert_ne!(cage, chain, "the two deformers are distinct nodes");
    assert!(
        moves_a_physics_anchor(&under_the_chain(only(BindingKind::Joint)), lean),
        "a joint binding on a chain enclosing a physics node's parent reaches \
         its anchor, and the reading this task replaced said it reached nothing"
    );
    assert!(
        !moves_a_physics_anchor(&only(BindingKind::Joint), lean),
        "the same bindings over a tree whose physics nodes hang elsewhere \
         reach no anchor"
    );
}

// ------------------------------------------------------------------ tracks

/// TRACK-1 — **a track drives exactly one parameter.**
///
/// The round-trip half, and the rejection of two tracks naming one parameter,
/// are `crates/rigel-format/tests/acceptance/`'s. What is here is that the
/// tracks are distinguishable in the pass: removing one stops exactly its own
/// parameter being driven and leaves the other's alone.
#[test]
fn track_1_a_track_drives_exactly_one_parameter() {
    let puppet = support::puppet("rigged");
    let idle = support::animation_named(&puppet, "idle");
    let tracks: Vec<(Id, Id)> = puppet
        .animations
        .iter()
        .find(|a| a.id == idle)
        .expect("the animation")
        .tracks
        .iter()
        .map(|track| (track.id, track.parameter))
        .collect();
    assert_eq!(
        tracks.len(),
        2,
        "rigged's animation must carry one track for each of two parameters"
    );

    let evaluate = |without: Option<Id>| {
        let mut puppet = support::puppet("rigged");
        if let Some(dropped) = without {
            let animation = puppet
                .animations
                .iter_mut()
                .find(|a| a.id == idle)
                .expect("the animation");
            animation.tracks.retain(|track| track.id != dropped);
        }
        let mut runtime = Runtime::install(puppet);
        let handle = runtime.animation(idle).expect("the animation");
        runtime.play(handle);
        runtime.seek(handle, 0.5);
        runtime.advance(support::step(0.0));
        tracks
            .iter()
            .map(|(_, parameter)| value_of(&runtime, *parameter))
            .collect::<Vec<_>>()
    };

    let whole = evaluate(None);
    for (dropped, parameter) in &tracks {
        let without = evaluate(Some(*dropped));
        for (index, (_, other)) in tracks.iter().enumerate() {
            if other == parameter {
                assert_ne!(
                    without[index], whole[index],
                    "removing a track changed nothing about the parameter it names"
                );
            } else {
                assert_eq!(
                    without[index], whole[index],
                    "removing one track changed a parameter it does not name"
                );
            }
        }
    }
}

/// TRACK-2 — **an animation contributes to exactly the parameters its tracks
/// name, and reaches any other only through the puppet's own structure.**
///
/// # Why this is not a constancy assertion
///
/// The row this implements was restated on 2026-11-30. It used to say that
/// over the animation's length *every other parameter holds the value it
/// had*, and no correct build can do that on `rigged`: the lean binding moves
/// the node the physics node hangs under, that node drives `hair_sway`, and
/// `hair_sway` is a parameter no track names. `PHYS-3` requires a step at the
/// anchor to produce a response; the old wording required it not to. The
/// pendulum also sags out of its rest pose under the puppet's gravity, so
/// `hair_sway` moves even with nothing playing.
///
/// So the criterion compares against a **control** instead: the same puppet,
/// same start, same timesteps, no animation playing, with the two parameters
/// the tracks name driven directly at stage 2 — the rigger's-drag path of
/// `docs/evaluation.md` — to the bit patterns the first run recorded for
/// them. The control concedes the *route* a value may take to another
/// parameter and never the *fact* that it moved: everything is still
/// asserted, `hair_sway` included. An exclusion would have removed
/// `hair_sway` from the comparison and left `mouth_open` as the only witness
/// in the fixture.
///
/// Replaying the recorded values rather than re-deriving them from the
/// keyframes is what keeps this a bit-identity: `neutral + (value - neutral)`
/// need not round back to `value` (`ADD-2`), and the control never computes
/// it. All it asks of the clamp is that an in-range finite value pass through
/// unchanged, which `ADD-2`'s own bit-for-bit claim already requires.
#[test]
fn track_2_an_animation_contributes_only_to_the_parameters_its_tracks_name() {
    const FRAMES: usize = 90;

    let puppet = support::puppet("rigged");
    let idle = support::animation_named(&puppet, "idle");
    let tracks: Vec<(Id, Id)> = puppet
        .animations
        .iter()
        .find(|a| a.id == idle)
        .expect("the animation")
        .tracks
        .iter()
        .map(|track| (track.id, track.parameter))
        .collect();
    let named: Vec<Id> = tracks.iter().map(|(_, parameter)| *parameter).collect();
    let mouth = support::parameter_named(&puppet, "mouth_open");
    let sway = support::parameter_named(&puppet, "hair_sway");
    assert!(
        !named.contains(&mouth) && !named.contains(&sway),
        "the fixture's animation must name neither the mapped parameter nor the physics one"
    );

    // The animated run.
    let mut animated = support::installed("rigged");
    let handle = animated.animation(idle).expect("the animation");
    animated.play(handle);
    let played = support::trace(&mut animated, FRAMES, |_, _| {});

    // The parameters the tracks name are driven. Which track drove which is
    // the removal half below, and the values themselves are `ADD-1`'s.
    for parameter in &named {
        assert!(
            !played.holds_still(*parameter),
            "a parameter the animation carries a track for never moved"
        );
    }

    // `mouth_open` has no track and a base driver with no source, so it rests
    // at its neutral keypoint for the whole run — the untracked parameter
    // nothing in the puppet's structure connects to the animation.
    let neutral = neutral_bits(&puppet, mouth);
    for frame in 0..played.frames() {
        assert_eq!(
            played.bits_at(mouth, frame),
            neutral.as_slice(),
            "frame {frame}: an untracked parameter nothing drives left its neutral keypoint"
        );
    }

    // `hair_sway` does not hold its first sample: the lean moves the anchor
    // of the physics node that drives it, and that node sags under the
    // puppet's gravity. A build that satisfied the control comparison by
    // suspending physics while an animation plays fails here.
    assert!(
        !played.holds_still(sway),
        "the physics-driven parameter never moved, so this criterion would pass on a build \
         that does not simulate at all"
    );

    // The control: no animation, the two named parameters replayed.
    let mut control = support::installed("rigged");
    let controlled = support::trace(&mut control, FRAMES, |runtime, frame| {
        for parameter in &named {
            let handle = support::parameter_handle(runtime, *parameter);
            runtime
                .drive_parameter(handle, &played.values_at(*parameter, frame))
                .expect("a parameter a track names has no other base driver");
        }
    });
    for parameter in played.parameters() {
        assert_eq!(
            controlled.bits(*parameter),
            played.bits(*parameter),
            "the animation reached {parameter:?} by a route the puppet's structure does not \
             carry"
        );
    }

    // Removing a track: its own parameter changes, the other track's does
    // not, and the physics-driven parameter changes exactly when the removed
    // track's bindings sit above a physics node's anchor.
    for (dropped, parameter) in &tracks {
        let mut thinned = support::puppet("rigged");
        thinned
            .animations
            .iter_mut()
            .find(|a| a.id == idle)
            .expect("the animation")
            .tracks
            .retain(|track| track.id != *dropped);
        let mut runtime = Runtime::install(thinned);
        let handle = runtime.animation(idle).expect("the animation");
        runtime.play(handle);
        let without = support::trace(&mut runtime, FRAMES, |_, _| {});

        assert_ne!(
            without.bits(*parameter),
            played.bits(*parameter),
            "removing a track changed nothing about the parameter it names"
        );
        for (_, other) in &tracks {
            if other != parameter {
                assert_eq!(
                    without.bits(*other),
                    played.bits(*other),
                    "removing one track changed a parameter it does not name"
                );
            }
        }
        if moves_a_physics_anchor(&puppet, *parameter) {
            assert_ne!(
                without.bits(sway),
                played.bits(sway),
                "a track whose binding moves a physics node's anchor left the parameter that \
                 node drives untouched"
            );
        } else {
            assert_eq!(
                without.bits(sway),
                played.bits(sway),
                "a track whose bindings sit above no physics anchor still changed the \
                 parameter a physics node drives"
            );
        }
    }
}

// --------------------------------------------------------------- additions

/// ADD-1 — **tracks add, and none is discarded.**
#[test]
fn add_1_every_playing_track_adds_and_none_is_discarded() {
    let puppet = support::puppet("rigged:layered");
    let expected = support::expectations(&puppet);
    let channel = expected["channel"].as_str().expect("a channel name");
    let plan = case(&expected, "add_1");

    let found = evaluate_case("rigged:layered", Some(channel), plan);
    assert_eq!(
        found,
        vec![support::number(plan, "expected") as f32],
        "the layered sum is not the base driver plus each track's value less the neutral \
         keypoint"
    );

    // Changing any one track's keyframes changes the result, so nothing is
    // being ignored.
    for animation in support::ids(plan, "play") {
        let mut nudged = support::puppet("rigged:layered");
        for track in &mut nudged
            .animations
            .iter_mut()
            .find(|a| a.id == animation)
            .expect("the animation")
            .tracks
        {
            for keyframe in &mut track.keyframes {
                for coordinate in &mut keyframe.value {
                    *coordinate += 0.0625;
                }
            }
        }
        let mut runtime = Runtime::install(nudged);
        for playing in support::ids(plan, "play") {
            let handle = runtime.animation(playing).expect("the animation");
            runtime.play(handle);
        }
        let handle = runtime.connect_channel(channel).expect("the channel");
        runtime
            .set_channel(handle, support::number(plan, "channel_value"))
            .expect("the channel value is accepted");
        runtime.advance(support::frame());
        assert_ne!(
            value_of(&runtime, support::id(plan, "parameter")),
            found,
            "changing {animation:?}'s keyframes changed nothing, so its contribution is \
             being discarded"
        );
    }

    // Started in the opposite order, bit for bit.
    let mut reversed = support::ids(plan, "play");
    reversed.reverse();
    let mut runtime = playing("rigged:layered", &reversed);
    let handle = runtime.connect_channel(channel).expect("the channel");
    runtime
        .set_channel(handle, support::number(plan, "channel_value"))
        .expect("the channel value is accepted");
    runtime.advance(support::frame());
    assert_eq!(
        value_of(&runtime, support::id(plan, "parameter")),
        found,
        "the order the animations were started in reached the result"
    );
}

/// ADD-2 — **a keyframe holds a pose.**
///
/// Two halves, and the second is deliberately weaker than the first: a track
/// resting at the neutral keypoint changes the result **bit for bit**, while a
/// lone track on a parameter with no base driver reproduces its authored value
/// only to within one rounding. `neutral + (value - neutral)` does not
/// generally round back to `value`, and requiring it would mean special-casing
/// a lone track.
#[test]
fn add_2_a_keyframe_holds_a_pose() {
    let puppet = support::puppet("rigged:layered");
    let expected = support::expectations(&puppet);
    let channel = expected["channel"].as_str().expect("a channel name");

    let plan = case(&expected, "add_2_a_track_at_neutral_contributes_nothing");
    let with = evaluate_case("rigged:layered", Some(channel), plan);
    assert_eq!(
        with,
        vec![support::number(plan, "expected") as f32],
        "a track resting at the neutral keypoint moved the parameter"
    );
    // The same case with that animation absent, which is the control.
    let mut absent = plan.clone();
    absent["play"] = serde_json::json!([]);
    assert_eq!(
        with,
        evaluate_case("rigged:layered", Some(channel), &absent),
        "a track at the neutral keypoint is not bit-identical to that track being absent"
    );

    let lone = case(&expected, "add_2_a_lone_track_on_an_undriven_parameter");
    let authored = support::number(lone, "expected") as f32;
    let found = evaluate_case("rigged:layered", Some(channel), lone);
    let slack = (authored.abs() * f32::EPSILON).max(f32::MIN_POSITIVE);
    assert!(
        (found[0] - authored).abs() <= slack,
        "a lone track evaluated to {found:?}, which is further than one rounding from its \
         authored value {authored}"
    );
}

/// ADD-3 — **a track cannot force a value.**
///
/// *Head roll exactly centred regardless of tracking* is inexpressible, and
/// that is deliberate: the two results below differ by exactly the difference
/// of the two base values, and neither is the track's keyframe value.
#[test]
fn add_3_a_track_pushes_a_parameter_and_cannot_force_it() {
    let puppet = support::puppet("rigged:layered");
    let expected = support::expectations(&puppet);
    let channel = expected["channel"].as_str().expect("a channel name");
    let low = case(&expected, "add_3_base_low");
    let high = case(&expected, "add_3_base_high");

    let found_low = evaluate_case("rigged:layered", Some(channel), low)[0];
    let found_high = evaluate_case("rigged:layered", Some(channel), high)[0];
    assert_eq!(
        (found_low, found_high),
        (
            support::number(low, "expected") as f32,
            support::number(high, "expected") as f32
        ),
        "a fixed track over two different base values did not give the committed results"
    );
    assert_eq!(
        found_high - found_low,
        (support::number(high, "channel_value") - support::number(low, "channel_value")) as f32,
        "the two results do not differ by the difference of the two bases"
    );

    // Neither equals the track's own keyframe value.
    let keyframe = support::puppet("rigged:layered")
        .animations
        .iter()
        .find(|a| a.id == support::ids(low, "play")[0])
        .expect("the animation")
        .tracks[0]
        .keyframes[0]
        .value[0] as f32;
    assert!(
        found_low != keyframe && found_high != keyframe,
        "the track forced the parameter to its own keyframe value"
    );
}

/// ADD-4 — **the order of the sum is the specified one**: the base driver,
/// then tracks by animation identifier, then by track identifier.
///
/// The fixture's three contributions are a large value, a small one and the
/// large value's negation, so the sum differs in its last bits by grouping.
/// The committed `expected` is the specified order and `regrouped` is what any
/// order pairing the two large values first produces — a build summing in
/// start order or in collection order agrees with the specification on small
/// numbers and differs here.
#[test]
fn add_4_the_order_of_the_sum_is_the_specified_one() {
    let puppet = support::puppet("rigged:order-sensitive");
    let expected = support::expectations(&puppet);
    let channel = expected["channel"].as_str().expect("a channel name");
    let parameter = support::id(&expected, "parameter");
    let play = support::ids(&expected, "play");

    let evaluate = |puppet: Puppet, order: &[Id]| {
        let mut runtime = Runtime::install(puppet);
        for animation in order {
            let handle = runtime.animation(*animation).expect("the animation");
            runtime.play(handle);
        }
        let handle = runtime.connect_channel(channel).expect("the channel");
        runtime
            .set_channel(handle, support::number(&expected, "channel_value"))
            .expect("the channel value is accepted");
        runtime.advance(support::frame());
        value_of(&runtime, parameter)[0]
    };

    let specified = support::number(&expected, "expected") as f32;
    let found = evaluate(support::puppet("rigged:order-sensitive"), &play);
    assert_eq!(
        found,
        specified,
        "the sum was not taken in the specified order; {} is what pairing the two large \
         values first gives",
        support::number(&expected, "regrouped")
    );

    let mut reversed = play.clone();
    reversed.reverse();
    assert_eq!(
        found,
        evaluate(support::puppet("rigged:order-sensitive"), &reversed),
        "the order the animations were started in reached the sum"
    );

    let mut shuffled = support::puppet("rigged:order-sensitive");
    shuffled.animations.reverse();
    for animation in &mut shuffled.animations {
        animation.tracks.reverse();
    }
    assert_eq!(
        found,
        evaluate(shuffled, &play),
        "the order the animations and their tracks appear in the file reached the sum"
    );

    assert_eq!(
        found,
        evaluate(support::puppet("rigged:order-sensitive"), &play),
        "two identical runs disagreed"
    );
}

/// ADD-5 — **the one-driver rule binds parameters, not nodes.**
///
/// A node receiving several bindings sums them and is **not** clamped; a
/// parameter receiving several contributions is. And a base driver alongside
/// tracks is valid, which is the pairing the rule is most often misread as
/// forbidding.
///
/// # The fixture is not the one the criterion names
///
/// `ADD-5` says *in `rigged`*, and `rigged` has no node carrying several
/// bindings of one kind: the face part carries one transform binding and one
/// deformation binding, which do not sum with each other. The node with three
/// is `rigged:three-deform`. Reported as a finding.
#[test]
fn add_5_the_one_driver_rule_binds_parameters_and_not_nodes() {
    let puppet = support::puppet("rigged:three-deform");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let summed = support::offsets(&expected, "deformation");

    // Every parameter feeding that node declares a range no wider than
    // [-1, 1], and the node's accumulated offset is far outside it.
    let widest = puppet
        .parameters
        .iter()
        .flat_map(|parameter| parameter.axes.iter())
        .map(|axis| axis.range[1] - axis.range[0])
        .fold(0.0f64, f64::max);
    let largest = summed
        .iter()
        .map(|offset| offset[0].abs() as f64)
        .fold(0.0, f64::max);
    assert!(
        largest > widest,
        "the fixture's composed offset is inside every parameter's range, so a build that \
         clamped nodes would pass this"
    );

    let mut runtime = Runtime::install(puppet);
    for driven in expected["drive"].as_array().expect("a drive list") {
        let handle = support::parameter_handle(&runtime, support::id(driven, "parameter"));
        let value: Vec<f64> = driven["value"]
            .as_array()
            .expect("a value")
            .iter()
            .map(|v| v.as_f64().expect("a number"))
            .collect();
        runtime
            .drive_parameter(handle, &value)
            .expect("the fixture's own drive list is accepted");
    }
    runtime.advance(support::frame());
    assert_eq!(
        runtime
            .pose()
            .deformation(support::node_handle(&runtime, node))
            .to_vec(),
        summed,
        "the bindings on one node were not summed, or the node was clamped"
    );

    // A parameter a physics node drives already has its one base driver, and
    // Studio's drive is refused rather than becoming a second one.
    let physics_driven = support::puppet("rigged")
        .nodes
        .iter()
        .find_map(|node| match &node.body {
            rigel_format::NodeBody::Physics(physics) if physics.output != Id::NONE => {
                Some(physics.output)
            }
            _ => None,
        })
        .expect("rigged carries a physics node that drives a parameter");
    let mut rigged = support::installed("rigged");
    let handle = support::parameter_handle(&rigged, physics_driven);
    assert_eq!(
        rigged.drive_parameter(handle, &[0.5]),
        Err(rigel_runtime::InputRefused::AlreadyDriven {
            parameter: physics_driven
        }),
        "a second base driver was accepted on a parameter a physics node drives"
    );

    // A base driver alongside tracks is valid: the layered fixture is exactly
    // that, and `ADD-1` reads a number out of it.
    let layered = support::puppet("rigged:layered");
    let expected = support::expectations(&layered);
    let channel = expected["channel"].as_str().expect("a channel name");
    let plan = case(&expected, "add_1");
    assert_eq!(
        evaluate_case("rigged:layered", Some(channel), plan),
        vec![support::number(plan, "expected") as f32],
        "a parameter carrying a base driver and tracks did not evaluate"
    );
}

// ----------------------------------------------------------------- clamping

/// CLAMP-1 — **a parameter clamps to its declared range**, and a binding on it
/// evaluates at that edge.
#[test]
fn clamp_1_a_parameter_clamps_to_its_declared_range() {
    let puppet = support::puppet("rigged:saturating");
    let expected = support::expectations(&puppet);
    let channel = expected["channel"].as_str().expect("a channel name");
    let parameter = support::id(&expected, "parameter");
    let plan = &expected["clamping"];
    let binding = support::id(&expected, "binding");
    let target = puppet
        .bindings
        .iter()
        .find(|b| b.id == binding)
        .expect("the binding")
        .target;

    let mut runtime = playing("rigged:saturating", &support::ids(plan, "play"));
    let handle = runtime.connect_channel(channel).expect("the channel");
    runtime
        .set_channel(handle, support::number(plan, "channel_value"))
        .expect("the channel value is accepted");
    runtime.advance(support::frame());

    assert_eq!(
        value_of(&runtime, parameter),
        vec![support::number(plan, "expected") as f32],
        "the parameter did not clamp to the edge of its declared range"
    );
    let translation: Vec<f32> = expected["translation_at_edge"]
        .as_array()
        .expect("the committed translation")
        .iter()
        .map(|v| v.as_f64().expect("a number") as f32)
        .collect();
    let composed = runtime
        .pose()
        .composed_transform(support::node_handle(&runtime, target));
    assert_eq!(
        composed.translation.to_vec(),
        translation,
        "the binding on the clamped parameter did not evaluate at the edge"
    );
}

/// CLAMP-2 — **the clamp is the last step.**
///
/// A base value at a range edge with two contributions that net to zero. The
/// whole-sum clamp gives the edge; clamping each contribution as it is added
/// gives something else, and is invisible wherever contributions do not
/// overshoot.
#[test]
fn clamp_2_the_clamp_comes_after_the_whole_sum() {
    let puppet = support::puppet("rigged:layered");
    let expected = support::expectations(&puppet);
    let channel = expected["channel"].as_str().expect("a channel name");
    let plan = case(&expected, "clamp_2_the_clamp_is_the_last_step");
    assert_eq!(
        evaluate_case("rigged:layered", Some(channel), plan),
        vec![support::number(plan, "expected") as f32],
        "the clamp was applied to a contribution rather than to the sum"
    );
}

/// CLAMP-3 — **a non-finite sum rests at neutral, and reaches nothing.**
///
/// Both of the fixture's cases: the one that overflows to infinity, and the
/// one a build that regroups the sum turns into `inf - inf`. The parameter
/// rests at its neutral keypoint exactly and not at a range edge — an edge is
/// a value somebody might have meant — no evaluated vertex is non-finite,
/// which is the cliff [I2](../../../../docs/invariants.md) guards, and the
/// non-finite value reaches nothing else.
///
/// # What the last clause used to say, and why it passed
///
/// It said *the other parameters are unchanged*, and the test advanced
/// **one** frame in both its runs. On the first frame a physics node reads
/// its rest transform, so nothing had sagged yet and `hair_sway` — which this
/// `rigged:` variant carries, driven by a physics node — had not had a frame
/// in which to move. The clause was passing for an accidental reason: over
/// any longer run it is false on a correct build, for the reason `TRACK-2`
/// was restated for. Restoring the old shape would not be stricter.
///
/// What replaces it is `TRACK-2`'s construction: a control run of the same
/// fixture, from the same start on the same timesteps, in which those tracks
/// do not play and the parameter under test is instead driven directly at
/// stage 2 to its neutral keypoint. Every parameter and the whole pose must
/// agree with it, bit for bit. The control **holds that parameter at
/// neutral** rather than leaving it to rest there, so that anything a binding
/// on it moves — a physics anchor included — agrees by construction and the
/// comparison does not depend on where the fixture's bindings happen to sit.
#[test]
fn clamp_3_a_non_finite_sum_rests_the_parameter_at_neutral() {
    const FRAMES: usize = 90;

    let puppet = support::puppet("rigged:float-range");
    let expected = support::expectations(&puppet);
    let parameter = support::id(&expected, "parameter");
    let neutral = support::number(&expected, "neutral");
    let edges = puppet
        .parameters
        .iter()
        .find(|p| p.id == parameter)
        .expect("the wide parameter")
        .axes[0]
        .range;

    for key in ["overflow", "cancelling"] {
        let mut runtime = support::installed("rigged:float-range");
        for animation in support::ids(&expected, key) {
            let handle = runtime
                .animation(animation)
                .unwrap_or_else(|| panic!("the fixture carries no animation {animation:?}"));
            runtime.play(handle);
        }
        let played = support::trace(&mut runtime, FRAMES, |_, _| {});

        for frame in 0..played.frames() {
            let value = played.values_at(parameter, frame);
            assert_eq!(
                value,
                vec![neutral],
                "frame {frame}: the {key} case did not rest the parameter at its neutral \
                 keypoint"
            );
            assert!(
                value[0] != edges[0] && value[0] != edges[1],
                "frame {frame}: the {key} case rested the parameter at a range edge"
            );
        }
        assert_eq!(
            played.first_non_finite(),
            None,
            "the {key} case reached geometry with a non-finite vertex"
        );

        let mut control = support::installed("rigged:float-range");
        let controlled = support::trace(&mut control, FRAMES, |runtime, _| {
            let handle = support::parameter_handle(runtime, parameter);
            runtime
                .drive_parameter(handle, &[neutral])
                .expect("the wide parameter has no base driver");
        });
        for other in played.parameters() {
            assert_eq!(
                controlled.bits(*other),
                played.bits(*other),
                "the {key} case reached {other:?}, which the non-finite sum must not"
            );
        }
        assert_eq!(
            controlled.geometry(),
            played.geometry(),
            "the {key} case reached the evaluated geometry"
        );
    }
}

/// CLAMP-4 — **the clamp is never stored.**
#[test]
fn clamp_4_a_clamp_reaches_no_field_of_the_file() {
    let puppet = support::puppet("rigged:saturating");
    let expected = support::expectations(&puppet);
    let channel = expected["channel"].as_str().expect("a channel name");
    let scratch = support::Scratch::new("clamp-4");

    let saved = |plan: &serde_json::Value, file: &str| {
        let mut runtime = playing("rigged:saturating", &support::ids(plan, "play"));
        let handle = runtime.connect_channel(channel).expect("the channel");
        runtime
            .set_channel(handle, support::number(plan, "channel_value"))
            .expect("the channel value is accepted");
        runtime.advance(support::frame());
        support::saved_bytes(runtime.puppet(), &scratch, file)
    };

    assert_eq!(
        saved(&expected["clamping"], "clamping.rigel2d"),
        saved(&expected["free"], "free.rigel2d"),
        "a save made while a parameter was clamping differs from one made while it was not"
    );
}

/// CLAMP-5 — **reporting is edge-triggered, coalesced and by identifier**, and
/// costs no allocation.
#[test]
fn clamp_5_clamp_reporting_is_edge_triggered_coalesced_and_by_identifier() {
    const HOSTILE: &str = "x usr bin sh -c rm; $(whoami)";

    let base = support::puppet("rigged:saturating");
    let expected = support::expectations(&base);
    let channel = expected["channel"].as_str().expect("a channel name");
    let parameter = support::id(&expected, "parameter");

    // The parameter renamed to a string shaped like a path and a command, so
    // that *by identifier, never by name* is assertable rather than asserted
    // by reading the code.
    let mut puppet = support::puppet("rigged:saturating");
    puppet
        .parameters
        .iter_mut()
        .find(|p| p.id == parameter)
        .expect("the parameter")
        .name = HOSTILE.to_owned();

    let mut runtime = Runtime::install(puppet);
    for animation in support::ids(&expected["clamping"], "play") {
        let handle = runtime.animation(animation).expect("the animation");
        runtime.play(handle);
    }
    let handle = runtime.connect_channel(channel).expect("the channel");

    let mut reports = Vec::new();

    // Out of the clamp.
    runtime
        .set_channel(handle, support::number(&expected["free"], "channel_value"))
        .expect("the channel value is accepted");
    for _ in 0..5 {
        runtime.advance(support::frame());
        reports.extend_from_slice(runtime.clamp_reports());
    }
    assert!(
        reports.is_empty(),
        "a parameter that is not clamping reported something"
    );

    // Into it, and held there.
    runtime
        .set_channel(
            handle,
            support::number(&expected["clamping"], "channel_value"),
        )
        .expect("the channel value is accepted");
    let allocated = crate::counting::peak_bytes(|| {
        for _ in 0..40 {
            runtime.advance(support::frame());
        }
    });
    assert_eq!(
        allocated, 0,
        "forty clamped frames allocated {allocated} bytes in the frame loop"
    );

    // The reports those frames produced, and then the other edge.
    let mut after = Vec::new();
    runtime
        .set_channel(handle, support::number(&expected["free"], "channel_value"))
        .expect("the channel value is accepted");
    for _ in 0..5 {
        runtime.advance(support::frame());
        after.extend_from_slice(runtime.clamp_reports());
    }

    let starts = after
        .iter()
        .filter(|report| report.state == ClampState::Started)
        .count();
    let stops = after
        .iter()
        .filter(|report| report.state == ClampState::Stopped)
        .count();
    assert_eq!(
        (starts, stops),
        (0, 1),
        "the trailing edge was not reported exactly once"
    );
    for report in &after {
        assert_eq!(
            report.parameter, parameter,
            "a report named a parameter that was not clamping"
        );
        assert!(
            !report.to_string().contains(HOSTILE),
            "a report carried the parameter's name, which is puppet content"
        );
    }
}

/// CLAMP-6 — **Studio predicts what the file alone determines**, by
/// identifier, with no tracking input, and the prediction is a pure function
/// of the file.
#[test]
fn clamp_6_the_static_prediction_reads_the_file_and_nothing_else() {
    let saturating = support::puppet("rigged:saturating");
    let parameter = support::id(&support::expectations(&saturating), "parameter");

    let predicted = predicted_clamps(&saturating);
    assert!(
        predicted.iter().any(|p| p.parameter == parameter),
        "the parameter whose layers exceed its range was not predicted: {predicted:?}"
    );
    assert_eq!(
        predicted,
        predicted_clamps(&support::puppet("rigged:saturating")),
        "the prediction is not a pure function of the file"
    );
    assert!(
        predicted_clamps(&support::puppet("rigged")).is_empty(),
        "a puppet whose contributions cannot reach an edge was predicted to clamp"
    );
}

// ----------------------------------------------------------- interpolation

/// A fixture with one animation **holding** at its last keyframe instead of
/// restarting there.
///
/// `rigged:mixed-interpolation` inherits `rigged`'s looping animation, and its
/// head-turn track's last segment — the degenerate Bézier — closes on the last
/// keyframe of the whole animation. `docs/format.md` *How an animation ends*
/// says a looping animation restarts **at its last keyframe**, so the closing
/// endpoint of that segment is the one time a looping playhead can never show:
/// seeking there reads the opening keyframe instead. The wrap is correct and
/// `END-1` asserts it; what cannot be read through it is the endpoint
/// `INTERP-1` and `INTERP-5` both ask for.
///
/// Holding makes the endpoint observable and changes nothing else: an end
/// behaviour decides what happens at and after the last keyframe, and every
/// other sample either of those two takes is inside the track. The generated
/// `long-animation` settles the same question the same way, and
/// `rigel-workload`'s declaration says why in as many words — *a loop would
/// restart before the last of them*.
fn holding(fixture: &str, animation: Id) -> Puppet {
    let mut puppet = support::puppet(fixture);
    puppet
        .animations
        .iter_mut()
        .find(|a| a.id == animation)
        .expect("the animation")
        .end_behaviour = rigel_format::EndBehaviour::Hold;
    puppet
}

/// The track a fixture's committed samples belong to, and its parameter.
fn sampled_track(puppet: &Puppet, animation: Id, track: Id) -> Id {
    puppet
        .animations
        .iter()
        .find(|a| a.id == animation)
        .expect("the animation")
        .tracks
        .iter()
        .find(|t| t.id == track)
        .expect("the track")
        .parameter
}

/// INTERP-1 — **each interpolation mode behaves as stated between
/// keyframes**, at the times the fixture commits.
///
/// The parameter the sampled track drives has no base driver, so it rests at
/// its neutral keypoint of zero and a contribution of `value - 0` is the
/// value: the committed sample is the parameter.
///
/// # What was wrong before
///
/// The samples were taken over the fixture as it ships, which loops. The last
/// of them is the degenerate Bézier's **closing** endpoint at the last
/// keyframe of the animation, which is exactly where a looping animation
/// restarts — so the assertion compared the opening keyframe's value against
/// the committed closing one and no build could satisfy it. The committed
/// expectation is right and the fixture is right; reading it through a loop
/// was not. The animation is held instead, by [`holding`], which leaves every
/// other sample untouched.
#[test]
fn interp_1_every_mode_behaves_as_stated_between_keyframes() {
    let puppet = support::puppet("rigged:mixed-interpolation");
    let animation = support::animation_named(&puppet, "idle");
    let expected = support::expectations_of(&puppet, animation);
    let track = support::id(&expected, "track");
    let parameter = sampled_track(&puppet, animation, track);

    let mut runtime = Runtime::install(holding("rigged:mixed-interpolation", animation));
    let handle = runtime.animation(animation).expect("the animation");
    runtime.play(handle);

    for sample in expected["samples"].as_array().expect("the samples") {
        let time = support::number(sample, "time");
        let want = support::number(sample, "value") as f32;
        runtime.seek(handle, time);
        runtime.advance(support::step(0.0));
        assert_eq!(
            value_of(&runtime, parameter),
            vec![want],
            "the {} segment at {time} is not the committed value",
            sample["segment"].as_str().unwrap_or("?")
        );
    }
}

/// INTERP-2 — **a mode belongs to a segment, not a track.**
///
/// The stored half — the modes round-trip per segment, and an all-linear track
/// stores none — is `crates/rigel-format/tests/acceptance/`'s. What is here is
/// that two segments of **one** track evaluate under different rules, which a
/// build with one mode per track cannot do: the stepped segment holds its
/// earlier keyframe across its whole span and the inverse-stepped one takes
/// its later keyframe immediately.
#[test]
fn interp_2_two_segments_of_one_track_evaluate_under_their_own_modes() {
    let puppet = support::puppet("rigged:mixed-interpolation");
    let animation = support::animation_named(&puppet, "idle");
    let expected = support::expectations_of(&puppet, animation);
    let track_id = support::id(&expected, "track");
    let parameter = sampled_track(&puppet, animation, track_id);
    let keyframes = puppet
        .animations
        .iter()
        .find(|a| a.id == animation)
        .expect("the animation")
        .tracks
        .iter()
        .find(|t| t.id == track_id)
        .expect("the track")
        .keyframes
        .clone();

    let mut runtime = Runtime::install(support::puppet("rigged:mixed-interpolation"));
    let handle = runtime.animation(animation).expect("the animation");
    runtime.play(handle);

    let mut seen = 0;
    for pair in keyframes.windows(2) {
        let (from, to) = (&pair[0], &pair[1]);
        let want = match from.interpolation {
            Interpolation::Stepped => from.value[0] as f32,
            Interpolation::InverseStepped => to.value[0] as f32,
            _ => continue,
        };
        seen += 1;
        for fraction in [0.125, 0.5, 0.875] {
            let time = from.time + (to.time - from.time) * fraction;
            runtime.seek(handle, time);
            runtime.advance(support::step(0.0));
            assert_eq!(
                value_of(&runtime, parameter),
                vec![want],
                "at {time}, a {:?} segment did not hold the value its own mode names",
                from.interpolation
            );
        }
    }
    assert_eq!(
        seen, 2,
        "the fixture must carry one stepped and one inverse-stepped segment in one track"
    );
}

/// INTERP-4 — **interpolation between a parameter's keypoints is linear
/// only**, and no track's mode reaches it.
///
/// Driven at the midpoint between two keypoints, a binding evaluates to the
/// midpoint of their two stored values. The same assertion runs over the
/// fixture whose track carries every mode, which is where a build leaking a
/// track's mode into keypoint interpolation would show.
#[test]
fn interp_4_keypoint_interpolation_is_linear_and_no_track_mode_reaches_it() {
    for fixture in ["rigged", "rigged:mixed-interpolation"] {
        let puppet = support::puppet(fixture);
        let parameter_id = support::parameter_named(&puppet, "head_turn");
        let binding = puppet
            .bindings
            .iter()
            .find(|b| {
                b.parameter == parameter_id
                    && matches!(b.values, rigel_format::BindingValues::Deformation(_))
            })
            .expect("a deformation binding on the head-turn parameter")
            .clone();
        let parameter = puppet
            .parameters
            .iter()
            .find(|p| p.id == parameter_id)
            .expect("the parameter")
            .clone();
        let rigel_format::BindingValues::Deformation(values) = &binding.values else {
            unreachable!("filtered above")
        };

        // Halfway between the last two keypoints, where linear interpolation
        // is the mean of their two stored offsets.
        let lower = parameter.keypoints[parameter.keypoints.len() - 2].position[0];
        let upper = parameter.keypoints[parameter.keypoints.len() - 1].position[0];
        let at = (lower + upper) / 2.0;
        let want: Vec<[f32; 2]> = values[values.len() - 2]
            .iter()
            .zip(&values[values.len() - 1])
            .map(|(low, high)| {
                [
                    ((low[0] + high[0]) / 2.0) as f32,
                    ((low[1] + high[1]) / 2.0) as f32,
                ]
            })
            .collect();

        let mut runtime = Runtime::install(support::puppet(fixture));
        let handle = support::parameter_handle(&runtime, parameter_id);
        runtime
            .drive_parameter(handle, &[at])
            .expect("the head-turn parameter has no other base driver");
        runtime.advance(support::frame());
        assert_eq!(
            runtime
                .pose()
                .deformation(support::node_handle(&runtime, binding.target))
                .to_vec(),
            want,
            "{fixture}: interpolation between keypoints is not linear"
        );
    }
}

/// INTERP-5 — **a Bézier segment evaluates to a finite value inside the
/// segment for every input**, degenerate control points included.
///
/// Swept at fine resolution across the degenerate segment, endpoints
/// included. A build dividing by a zero derivative returns `NaN` here, and one
/// whose iteration leaves the segment returns a value outside the two
/// keyframes it runs between.
///
/// # What was wrong before
///
/// The sweep ran over the fixture as it ships, which loops, and the segment's
/// closing endpoint is the animation's last keyframe — the restart point. The
/// final sample therefore read the opening keyframe, which lies outside this
/// segment, and the *left its segment* assertion fired on a correct build.
/// *Including both endpoints* is what the criterion asks for, so the endpoint
/// is kept and the animation is held instead ([`holding`]).
#[test]
fn interp_5_a_degenerate_bezier_is_finite_inside_its_segment() {
    let puppet = support::puppet("rigged:mixed-interpolation");
    let animation = support::animation_named(&puppet, "idle");
    let expected = support::expectations_of(&puppet, animation);
    let track_id = support::id(&expected, "track");
    let parameter = sampled_track(&puppet, animation, track_id);
    let keyframes = puppet
        .animations
        .iter()
        .find(|a| a.id == animation)
        .expect("the animation")
        .tracks
        .iter()
        .find(|t| t.id == track_id)
        .expect("the track")
        .keyframes
        .clone();

    let degenerate = keyframes
        .windows(2)
        .find(|pair| {
            pair[0].interpolation == Interpolation::Bezier
                && pair[0].control_points.as_ref().is_some_and(|controls| {
                    controls
                        .iter()
                        .all(|point| point.time == pair[0].time && point.value == pair[0].value)
                })
        })
        .expect("the fixture carries a degenerate Bézier segment");
    let (from, to) = (&degenerate[0], &degenerate[1]);
    let low = (from.value[0].min(to.value[0])) as f32;
    let high = (from.value[0].max(to.value[0])) as f32;

    let sweep = |()| {
        let mut runtime = Runtime::install(holding("rigged:mixed-interpolation", animation));
        let handle = runtime.animation(animation).expect("the animation");
        runtime.play(handle);
        let mut values = Vec::new();
        for step in 0..=256u32 {
            let time = from.time + (to.time - from.time) * f64::from(step) / 256.0;
            runtime.seek(handle, time);
            runtime.advance(support::step(0.0));
            values.push(value_of(&runtime, parameter)[0]);
        }
        values
    };

    let values = sweep(());
    for (step, value) in values.iter().enumerate() {
        assert!(
            value.is_finite(),
            "the degenerate Bézier is not finite at sample {step}"
        );
        assert!(
            (low..=high).contains(value),
            "the degenerate Bézier left its segment at sample {step}: {value}"
        );
    }
    assert_eq!(values, sweep(()), "the Bézier solve is not reproducible");
}

// --------------------------------------------------------------- endings

/// The animation of `rigged:endings` with a stated end behaviour.
fn ending(puppet: &Puppet, behaviour: rigel_format::EndBehaviour) -> Id {
    puppet
        .animations
        .iter()
        .find(|a| a.end_behaviour == behaviour)
        .unwrap_or_else(|| panic!("rigged:endings carries no {behaviour:?} animation"))
        .id
}

/// The last keyframe time of an animation, over all its tracks.
fn length_of(puppet: &Puppet, animation: Id) -> f64 {
    puppet
        .animations
        .iter()
        .find(|a| a.id == animation)
        .expect("the animation")
        .tracks
        .iter()
        .filter_map(|track| track.keyframes.last().map(|k| k.time))
        .fold(0.0, f64::max)
}

/// END-1 — **loop restarts**, and the playhead is wrapped rather than
/// accumulated.
#[test]
fn end_1_a_looping_animation_restarts_indefinitely() {
    let puppet = support::puppet("rigged:endings");
    let animation = ending(&puppet, rigel_format::EndBehaviour::Loop);
    let parameter = puppet
        .animations
        .iter()
        .find(|a| a.id == animation)
        .expect("the animation")
        .tracks[0]
        .parameter;
    let length = length_of(&puppet, animation);

    let mut runtime = Runtime::install(support::puppet("rigged:endings"));
    let handle = runtime.animation(animation).expect("the animation");
    runtime.play(handle);

    let inside = length * 0.25;
    runtime.seek(handle, inside);
    runtime.advance(support::step(0.0));
    let want = value_of(&runtime, parameter);

    for loops in [1.0, 10.0, 10_000.0] {
        runtime.seek(handle, inside + length * loops);
        runtime.advance(support::step(0.0));
        assert_eq!(
            value_of(&runtime, parameter),
            want,
            "after {loops} loops the contribution at the same point differs"
        );
        assert_eq!(
            runtime.playhead(handle),
            Some(inside),
            "the playhead accumulated instead of wrapping"
        );
    }
}

/// END-2 — **hold keeps contributing until stopped.**
#[test]
fn end_2_a_holding_animation_contributes_until_it_is_stopped() {
    let puppet = support::puppet("rigged:endings");
    let animation = ending(&puppet, rigel_format::EndBehaviour::Hold);
    let track = puppet
        .animations
        .iter()
        .find(|a| a.id == animation)
        .expect("the animation")
        .tracks[0]
        .clone();
    let length = length_of(&puppet, animation);

    let mut runtime = Runtime::install(support::puppet("rigged:endings"));
    let handle = runtime.animation(animation).expect("the animation");
    runtime.play(handle);
    runtime.seek(handle, length);
    runtime.advance(support::step(0.0));
    let at_the_end = value_of(&runtime, track.parameter);

    for past in [1.0, 60.0, 3600.0] {
        runtime.seek(handle, length + past);
        runtime.advance(support::step(0.0));
        assert_eq!(
            value_of(&runtime, track.parameter),
            at_the_end,
            "{past}s past its end, the held animation no longer contributes its final values"
        );
    }

    let resting = {
        let mut other = Runtime::install(support::puppet("rigged:endings"));
        other.advance(support::frame());
        value_of(&other, track.parameter)
    };
    assert_ne!(
        at_the_end, resting,
        "the held animation contributes nothing even while playing"
    );

    runtime.stop(handle);
    let blend_frames = (track.blend_out_duration * 60.0).ceil() as u32 + 2;
    for _ in 0..blend_frames {
        runtime.advance(support::frame());
    }
    assert_eq!(
        value_of(&runtime, track.parameter),
        resting,
        "a stopped animation still contributes after its blend has completed"
    );
}

/// END-3 — **release blends out**, over each track's own `blend_out_duration`,
/// and stays there.
///
/// The two tracks of the releasing animation declare different durations
/// deliberately: the duration is the track's, so tracks in one animation may
/// release at different rates. A build cutting off at the last keyframe fails
/// at the midpoint of the blend, where the contribution must still be there,
/// and one ramping down over `blend_in_duration` cuts the head-turn track off
/// at its last keyframe, because that track's blend-in is zero and its
/// blend-out is not.
///
/// # The track declaring no blend-out is not asserted here
///
/// `rigged:endings` carries one, since the catalogue row restated
/// 2026-12-03 requires it, and *falls to nothing over its own
/// `blend_out_duration`* is instant for a duration of zero: there is no
/// midpoint to sample and no interval over which to be non-increasing. That
/// track is [`blend_4_absent_is_zero_at_both_ends`]'s, which asserts the thing
/// this row cannot — gone on the frame the release begins, with no tail, while
/// its sibling is still falling. Skipping it here is the fixture gaining a
/// track this loop was never written for, not a weakened assertion.
#[test]
fn end_3_a_releasing_animation_blends_out_over_each_tracks_own_duration() {
    let puppet = support::puppet("rigged:endings");
    let animation = ending(&puppet, rigel_format::EndBehaviour::Release);
    let tracks = puppet
        .animations
        .iter()
        .find(|a| a.id == animation)
        .expect("the animation")
        .tracks
        .clone();
    assert!(
        tracks.len() >= 2 && tracks[0].blend_out_duration != tracks[1].blend_out_duration,
        "the releasing animation must carry two tracks with different blend durations"
    );
    let length = length_of(&puppet, animation);

    let resting: Vec<Vec<f32>> = {
        let mut other = Runtime::install(support::puppet("rigged:endings"));
        other.advance(support::frame());
        tracks
            .iter()
            .map(|track| value_of(&other, track.parameter))
            .collect()
    };

    let sample_at = |seconds: f64| {
        let mut runtime = Runtime::install(support::puppet("rigged:endings"));
        let handle = runtime.animation(animation).expect("the animation");
        runtime.play(handle);
        runtime.seek(handle, seconds);
        runtime.advance(support::step(0.0));
        tracks
            .iter()
            .map(|track| value_of(&runtime, track.parameter))
            .collect::<Vec<_>>()
    };

    assert!(
        tracks.iter().any(|track| track.blend_out_duration == 0.0),
        "the releasing animation must carry a track declaring no blend-out, which is \
         BLEND-4's leaving half"
    );

    let at_the_end = sample_at(length);
    for (index, track) in tracks.iter().enumerate() {
        if track.blend_out_duration == 0.0 {
            continue;
        }
        assert_ne!(
            at_the_end[index], resting[index],
            "the releasing animation contributes nothing at its last keyframe"
        );

        // Non-increasing in distance from rest, non-zero at the midpoint of
        // this track's own blend, and nothing at all once it has completed.
        let distance = |value: &Vec<f32>| {
            value
                .iter()
                .zip(&resting[index])
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f32, f32::max)
        };
        let mut previous = distance(&at_the_end[index]);
        for step in 1..=16 {
            let at = length + track.blend_out_duration * f64::from(step) / 16.0;
            let now = distance(&sample_at(at)[index]);
            assert!(
                now <= previous,
                "the blend went back up between {} and {at}",
                at - track.blend_out_duration / 16.0
            );
            if step == 8 {
                assert!(
                    now > 0.0,
                    "the contribution was gone halfway through the blend, which is a cut-off \
                     rather than a blend"
                );
            }
            previous = now;
        }
        assert_eq!(
            sample_at(length + track.blend_out_duration)[index],
            resting[index],
            "the track still contributed after its own blend duration"
        );
        assert_eq!(
            sample_at(length + track.blend_out_duration * 4.0)[index],
            resting[index],
            "the track came back after its blend had completed"
        );
    }
}

// ------------------------------------------------------- long animations

/// A track's value at a time, by a reference scan written here.
///
/// Linear segments and exact keyframe times only — see
/// [`long_animation_samples`] for why, which is a finding against `LONG-2`
/// rather than a choice.
fn scanned(track: &rigel_format::Track, time: f64) -> Option<Vec<f64>> {
    let first = track.keyframes.first()?;
    let last = track.keyframes.last()?;
    if time <= first.time {
        return Some(first.value.clone());
    }
    if time >= last.time {
        return Some(last.value.clone());
    }
    for pair in track.keyframes.windows(2) {
        let (from, to) = (&pair[0], &pair[1]);
        if time == from.time {
            return Some(from.value.clone());
        }
        if time > from.time && time < to.time {
            if from.interpolation != Interpolation::Linear {
                return None;
            }
            let t = (time - from.time) / (to.time - from.time);
            return Some(
                from.value
                    .iter()
                    .zip(&to.value)
                    .map(|(a, b)| a + (b - a) * t)
                    .collect(),
            );
        }
    }
    Some(last.value.clone())
}

/// The sample times `LONG-1` and `LONG-2` run over, for one track.
///
/// **`LONG-2` asks for a reference *linear* scan, and `long-animation` is not
/// a linear track**: the generator puts a stepped, an inverse-stepped and a
/// Bézier segment into every eleven. So the times below are every keyframe
/// time — where the value is that keyframe's whatever mode opens or closes
/// there — plus the interior of linear segments only, plus before the first
/// and after the last. The interiors of the other three modes are
/// `INTERP-1`'s and `INTERP-5`'s, over the fixture built for them. Reported as
/// a finding.
fn long_animation_samples(track: &rigel_format::Track) -> Vec<f64> {
    let mut times = vec![track.keyframes[0].time - 0.5];
    let stride = (track.keyframes.len() / 32).max(1);
    for (index, pair) in track.keyframes.windows(2).enumerate() {
        if index % stride != 0 {
            continue;
        }
        times.push(pair[0].time);
        if pair[0].interpolation == Interpolation::Linear {
            times.push((pair[0].time + pair[1].time) / 2.0);
        }
    }
    times.push(track.keyframes.last().expect("a keyframe").time);
    times
}

/// Generates `long-animation`, loads it, and runs `f` over the installed
/// runtime.
///
/// The workload is generated rather than committed — it is a minute of
/// keyframes — and the generator shares no code with this crate, which is what
/// makes it a file from outside rather than a file of ours.
fn with_long_animation(f: impl FnOnce(Runtime, Puppet)) {
    let declared = rigel_workload::Dimensions::long_animation();
    let built = rigel_workload::build(&declared).expect("the declaration builds");
    let scratch = support::Scratch::new("long-animation");
    let path = built
        .write_into(scratch.path())
        .expect("the workload is written");
    let puppet = match rigel_format::load(&path) {
        Ok(loaded) => loaded.puppet,
        Err(rejection) => panic!("long-animation does not load: {rejection}"),
    };
    f(Runtime::install(puppet.clone()), puppet);
}

/// The value a set of playing tracks puts on one parameter, **per axis**,
/// summed in the specified order: base driver first — which is the neutral
/// keypoint here, since no channel is connected — then tracks by animation
/// identifier and then by track identifier, and clamped last.
///
/// # What was wrong before
///
/// It returned one coordinate and the tests compared it against the whole
/// parameter, which `long-animation`'s first parameter declares two axes of:
/// the assertion was `[-0.367, 1.0] == [-0.367]` and no build could satisfy
/// it. It also summed **every** animation carrying a track on the parameter
/// rather than the ones playing — harmless in `LONG-1`, which plays both, and
/// wrong in `LONG-2`, which plays one, because the generator gives each of
/// `long-animation`'s two animations a track on every parameter. So `playing`
/// is now passed rather than assumed.
fn expected_parameter(
    puppet: &Puppet,
    playing: &[Id],
    parameter: Id,
    time: f64,
) -> Option<Vec<f32>> {
    let declared = puppet
        .parameters
        .iter()
        .find(|p| p.id == parameter)
        .expect("the parameter");
    let neutral: Vec<f32> = declared
        .keypoints
        .iter()
        .find(|keypoint| keypoint.neutral)
        .expect("a neutral keypoint")
        .position
        .iter()
        .map(|coordinate| *coordinate as f32)
        .collect();

    let mut animations: Vec<&rigel_format::Animation> = puppet
        .animations
        .iter()
        .filter(|animation| playing.contains(&animation.id))
        .collect();
    animations.sort_by_key(|animation| animation.id.0);
    let mut sum = neutral.clone();
    for animation in animations {
        let mut tracks: Vec<&rigel_format::Track> = animation
            .tracks
            .iter()
            .filter(|track| track.parameter == parameter)
            .collect();
        tracks.sort_by_key(|track| track.id.0);
        for track in tracks {
            let value = scanned(track, time)?;
            for (axis, coordinate) in sum.iter_mut().enumerate() {
                *coordinate += value[axis] as f32 - neutral[axis];
            }
        }
    }
    for (axis, coordinate) in sum.iter_mut().enumerate() {
        let [low, high] = declared.axes[axis].range;
        *coordinate = coordinate.clamp(low as f32, high as f32);
    }
    Some(sum)
}

/// LONG-1 — **long animations load and play**, both the one holding two
/// keyframes and the one holding a keyframe per frame.
#[test]
fn long_1_a_minute_long_animation_loads_and_plays() {
    with_long_animation(|mut runtime, puppet| {
        let mut handles = Vec::new();
        for animation in &puppet.animations {
            let handle = runtime.animation(animation.id).expect("the animation");
            runtime.play(handle);
            handles.push((animation.id, handle));
            assert!(
                runtime.is_playing(handle),
                "{:?} did not start",
                animation.id
            );
        }

        let length = puppet
            .animations
            .iter()
            .flat_map(|a| a.tracks.iter())
            .filter_map(|t| t.keyframes.last().map(|k| k.time))
            .fold(0.0f64, f64::max);
        assert!(length >= 60.0, "long-animation is {length}s, not a minute");

        // One parameter, driven by a track in each animation, sampled from end
        // to end. Both animations are sought together, because both contribute.
        let parameter = puppet.animations[0].tracks[0].parameter;
        let playing: Vec<Id> = handles.iter().map(|(id, _)| *id).collect();
        let mut sampled = 0;
        for fraction in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let time = length * fraction;
            let Some(want) = expected_parameter(&puppet, &playing, parameter, time) else {
                continue;
            };
            for (_, handle) in &handles {
                runtime.seek(*handle, time);
            }
            runtime.advance(support::step(0.0));
            assert_eq!(
                value_of(&runtime, parameter),
                want,
                "at {time}s the parameter is not what the file's own keyframes give"
            );
            sampled += 1;
        }
        // A reference scan has no closed form inside a stepped, inverse-
        // stepped or Bézier segment, so a sample landing in one is skipped —
        // the same rule `long_animation_samples` states for `LONG-2`. All
        // five have a reference value as the workload is generated today; the
        // floor is what stops a criterion that skipped every sample from
        // passing while asserting nothing, without pinning the generator.
        assert!(
            sampled >= 3,
            "only {sampled} of the five sampled times had a reference value"
        );
    });
}

/// LONG-2 — **lookup seeks, and agrees with a scan**, including before the
/// first keyframe, on each keyframe and after the last.
///
/// # *Before the first keyframe* is settled, and this comment used to say it
/// was not
///
/// It was an open assumption when this test was written. `docs/evaluation.md`
/// *A track's value at a time* settled it on 2026-11-29, naming `LONG-2` as
/// the reason: **before its first keyframe a track contributes that
/// keyframe's value**, because contributing nothing would put a step at the
/// first keyframe. That is what the reference scan does, so the assertion now
/// rests on the document rather than on an incumbent's habit.
#[test]
fn long_2_a_seek_agrees_with_a_reference_scan() {
    with_long_animation(|mut runtime, puppet| {
        // The keyframe-per-frame animation: the one whose tracks carry most.
        let dense = puppet
            .animations
            .iter()
            .max_by_key(|a| a.tracks.iter().map(|t| t.keyframes.len()).sum::<usize>())
            .expect("an animation");
        assert!(
            dense.tracks.iter().any(|t| t.keyframes.len() > 1000),
            "the dense animation must carry a keyframe per frame"
        );
        let handle = runtime.animation(dense.id).expect("the animation");
        runtime.play(handle);

        // Only this animation plays, so the parameter is the neutral keypoint
        // plus this one track's contribution.
        let track = &dense.tracks[0];
        let mut sampled = 0;
        for time in long_animation_samples(track) {
            let Some(want) = expected_parameter(&puppet, &[dense.id], track.parameter, time) else {
                continue;
            };
            runtime.seek(handle, time);
            runtime.advance(support::step(0.0));
            assert_eq!(
                value_of(&runtime, track.parameter),
                want,
                "the seek to {time}s disagrees with a scan of the same track"
            );
            sampled += 1;
        }
        assert!(sampled > 16, "only {sampled} times were sampled");
    });
}

// ------------------------------------------------------ unfamiliar values

/// UNF-1 — **an unfamiliar value in a later-version file is inert, per
/// field**, and absence is the control.
///
/// The loads-and-is-written-back-verbatim half is
/// `crates/rigel-format/tests/acceptance/`'s. What is here is what *inert*
/// means for each of the two fields, which `docs/format.md` states per field
/// because the answer is not the same: the **track** contributes nothing, not
/// the segment alone, because a track that vanished across part of its
/// timeline would pop; and the animation **never starts**, not even when its
/// trigger fires.
#[test]
fn unf_1_an_unfamiliar_mode_or_ending_is_inert_against_its_own_control() {
    // An unfamiliar interpolation mode: the whole track contributes nothing,
    // at every sampled time — before, within and after the segment.
    let fixture = "rigged:future-minor-interpolation-unfamiliar";
    let puppet = support::puppet(fixture);
    let (animation, track) = puppet
        .animations
        .iter()
        .find_map(|animation| {
            animation
                .tracks
                .iter()
                .find(|track| {
                    track
                        .keyframes
                        .iter()
                        .any(|k| matches!(k.interpolation, Interpolation::Unfamiliar(_)))
                })
                .map(|track| (animation.id, track.clone()))
        })
        .expect("the fixture carries a track with an unfamiliar mode");

    let mut control = support::puppet(fixture);
    control
        .animations
        .iter_mut()
        .find(|a| a.id == animation)
        .expect("the animation")
        .tracks
        .retain(|t| t.id != track.id);

    let with = Runtime::install(support::puppet(fixture));
    let without = Runtime::install(control);
    let mut with = with;
    let mut without = without;
    let handle_with = with.animation(animation).expect("the animation");
    let handle_without = without.animation(animation).expect("the animation");
    with.play(handle_with);
    without.play(handle_without);

    let span = track.keyframes.last().expect("a keyframe").time;
    for fraction in [-0.5, 0.0, 0.25, 0.5, 0.75, 1.0, 1.5] {
        let time = span * fraction;
        with.seek(handle_with, time);
        without.seek(handle_without, time);
        with.advance(support::step(0.0));
        without.advance(support::step(0.0));
        assert_eq!(
            value_of(&with, track.parameter),
            value_of(&without, track.parameter),
            "at {time}s the track with an unfamiliar mode is not inert"
        );
    }

    // An unfamiliar end behaviour: the animation never starts, even when its
    // trigger fires.
    let fixture = "rigged:future-minor-end-behaviour-unfamiliar";
    let puppet = support::puppet(fixture);
    let unfamiliar = puppet
        .animations
        .iter()
        .find(|a| matches!(a.end_behaviour, rigel_format::EndBehaviour::Unfamiliar(_)))
        .expect("the fixture carries an animation with an unfamiliar end behaviour")
        .id;

    let mut runtime = Runtime::install(support::puppet(fixture));
    let handle = runtime.animation(unfamiliar).expect("the animation");
    runtime.play(handle);
    assert!(
        !runtime.is_playing(handle),
        "an animation whose end behaviour this build does not understand started"
    );
    for event in [
        rigel_runtime::SceneEvent::on_load(),
        rigel_runtime::SceneEvent::source_lost(),
    ] {
        runtime.raise(&event);
        assert!(
            !runtime.is_playing(handle),
            "{event} started an animation whose end behaviour is unfamiliar"
        );
    }

    let mut control = support::puppet(fixture);
    control.animations.retain(|a| a.id != unfamiliar);
    let mut control = Runtime::install(control);
    for _ in 0..30 {
        runtime.advance(support::frame());
        control.advance(support::frame());
    }
    assert_eq!(
        support::digest(&control, control.pose()),
        support::digest(&runtime, runtime.pose()),
        "the puppet with the unfamiliar end behaviour differs from the control with it absent"
    );
}
