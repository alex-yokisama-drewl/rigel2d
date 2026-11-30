//! The `docs/concerns/` entries tagged `test` that this feature is the
//! specification for.
//!
//! `docs/wip/s4-evaluation-pass.md` lists them as specifications for this
//! work rather than checks to run afterwards, which is why they are tests and
//! not a review note.
//!
//! # What is here, and what is owed elsewhere
//!
//! Four of *The frame loop*'s entries need counters that **S6 owns** — work
//! per frame counted by playing state, track evaluations per frame equal to
//! the playing tracks, a held animation's stated ceiling, and seeking's
//! logarithmic worst case. This feature owes exactly one counter, the
//! name-resolution one, because that is the enforcement of
//! [I3](../../../../docs/invariants.md) rather than a performance
//! measurement. The rest are not asserted here and must not be faked with a
//! timing.
//!
//! The soak half of *a looping playhead is wrapped, not accumulated* is also
//! S6's; the wrapping itself is asserted in `animation.rs` under `END-1`,
//! where a playhead ten thousand loops past the end is read back.

use rigel_format::{Id, NodeBody};
use rigel_runtime::{Runtime, SceneEvent};

use crate::support;

/// performance, *The frame loop* — **nothing in the frame loop resolves by
/// name**, and the name-resolution counter is zero across a frame.
///
/// Names resolve at install and when a source connects. A difference across
/// [`Runtime::advance`] is an I3 violation rather than a regression.
#[test]
fn concern_the_name_resolution_counter_is_zero_across_a_frame() {
    let puppet = support::puppet("rigged:layered");
    let expected = support::expectations(&puppet);
    let channel_name = expected["channel"].as_str().expect("a channel name");

    let mut runtime = Runtime::install(support::puppet("rigged:layered"));
    let channel = runtime.connect_channel(channel_name).expect("the channel");
    for animation in &puppet.animations {
        let handle = runtime.animation(animation.id).expect("the animation");
        runtime.play(handle);
    }
    runtime.set_channel(channel, 0.5).expect("accepted");

    // Everything that resolves a name has now happened.
    let before = runtime.counters().name_resolutions;
    for _ in 0..120 {
        runtime.advance(support::frame());
    }
    assert_eq!(
        runtime.counters().name_resolutions,
        before,
        "something in the frame loop resolved a name"
    );
}

/// performance, *The frame loop* — **issuing a playback command or firing a
/// trigger allocates nothing.**
///
/// Per-track playback state created lazily at play time is CPU allocation in
/// the frame loop at the exact moment a source drops, which is the moment it
/// can least be afforded.
#[test]
fn concern_a_playback_command_and_a_trigger_allocate_nothing() {
    let puppet = support::puppet("rigged:triggered");
    let animations: Vec<Id> = puppet.animations.iter().map(|a| a.id).collect();
    let mut runtime = Runtime::install(support::puppet("rigged:triggered"));
    let handles: Vec<_> = animations
        .iter()
        .map(|id| runtime.animation(*id).expect("the animation"))
        .collect();
    runtime.advance(support::frame());

    let allocated = crate::counting::peak_bytes(|| {
        for handle in &handles {
            runtime.play(*handle);
            runtime.stop(*handle);
        }
    });
    assert_eq!(
        allocated, 0,
        "a playback command allocated {allocated} bytes"
    );

    let on_load = SceneEvent::on_load();
    let source_lost = SceneEvent::source_lost();
    let allocated = crate::counting::peak_bytes(|| {
        runtime.raise(&on_load);
        runtime.raise(&source_lost);
    });
    assert_eq!(allocated, 0, "firing a trigger allocated {allocated} bytes");
}

/// performance, *Physics timing* — **previous-frame transform storage is
/// allocated at load**, and the frame loop allocates nothing.
///
/// A store created lazily on frame one is first-use work. Measured over a
/// deep chain, because a per-node allocation would be invisible on a single
/// pendulum.
#[test]
fn concern_the_frame_loop_allocates_nothing() {
    let mut runtime = Runtime::install(support::puppet("rigged:physics-chain"));
    // The first presented frame, which is where *from the first presented
    // frame onward* starts.
    runtime.advance(support::frame());

    let allocated = crate::counting::peak_bytes(|| {
        for _ in 0..120 {
            runtime.advance(support::frame());
        }
    });
    assert_eq!(
        allocated, 0,
        "120 frames over a deep physics chain allocated {allocated} bytes"
    );
}

/// security, *Physics, tracks and the limits they need* — **physics cannot
/// produce a non-finite or out-of-range value from a finite file.**
///
/// Extreme stiffness, no damping, a high-gain loop from output back to
/// anchor, and a stalled frame interval, over many frames. A non-finite state
/// resets that node to rest and never reaches geometry, which is the cliff
/// [I2](../../../../docs/invariants.md) guards, and the driven parameter
/// stays inside its declared range.
#[test]
fn concern_physics_cannot_produce_a_non_finite_or_out_of_range_value() {
    let mut puppet = support::puppet("rigged:physics-drives-ancestor");
    puppet.gravity = 1.0e6;
    for node in &mut puppet.nodes {
        if let NodeBody::Physics(physics) = &mut node.body {
            physics.frequency = 1.0e6;
            physics.angle_damping = 0.0;
            physics.length_damping = 0.0;
            physics.gravity = 1.0e3;
            for scale in &mut physics.output_scale {
                *scale = 1.0e6;
            }
        }
    }
    assert!(
        rigel_format::validate(&puppet).is_ok(),
        "the swept constants must stay inside what a file may declare, or this tests nothing"
    );

    // **Per axis.** Each axis declares its own range, so reading axis zero's
    // and comparing every axis against it would pass a value that left the
    // range its own axis declares — `body_lean` declares `[-1, 1]` on one
    // axis and `[0, 1]` on the other, and the concern entry says *inside its
    // declared range*.
    let ranges: Vec<(Id, Vec<[f64; 2]>)> = puppet
        .parameters
        .iter()
        .map(|parameter| {
            (
                parameter.id,
                parameter.axes.iter().map(|axis| axis.range).collect(),
            )
        })
        .collect();
    let mut runtime = Runtime::install(puppet);

    // A stalled frame among ordinary ones: the catch-up is capped and the
    // excess discarded, so a two-second stall is not two seconds of motion.
    for frame in 0..600u32 {
        runtime.advance(if frame == 300 {
            support::step(2.0)
        } else {
            support::frame()
        });
        for &node in runtime.nodes() {
            // The accumulated transform is an affine matrix: its components
            // are the two linear columns and the translation one, and every
            // one of them must be finite.
            let transform = runtime.pose().transform(node);
            assert!(
                transform.translation[0].is_finite()
                    && transform.translation[1].is_finite()
                    && transform.linear[0][0].is_finite()
                    && transform.linear[0][1].is_finite()
                    && transform.linear[1][0].is_finite()
                    && transform.linear[1][1].is_finite(),
                "frame {frame}: a node's transform is not finite"
            );
            for vertex in runtime.pose().vertices(node) {
                assert!(
                    vertex[0].is_finite() && vertex[1].is_finite(),
                    "frame {frame}: a non-finite value reached geometry"
                );
            }
        }
        for (parameter, per_axis) in &ranges {
            let handle = support::parameter_handle(&runtime, *parameter);
            for (axis, value) in runtime.pose().parameter(handle).iter().enumerate() {
                let [low, high] = per_axis[axis];
                assert!(
                    value.is_finite() && (low as f32..=high as f32).contains(value),
                    "frame {frame}: {parameter:?} axis {axis} left its declared range at {value}"
                );
            }
        }
    }
}

/// security — **animation evaluation is finite for every finite file**,
/// including at the representable extremes and for a zero-duration loop.
///
/// The zero-duration loop is reachable from a valid file: a track's keyframe
/// times must be strictly ordered, so two at one time is refused, but **one**
/// keyframe is a track whose length is zero. A looping animation of length
/// zero is what wraps a playhead by a modulus of nothing.
#[test]
fn concern_animation_evaluation_is_finite_for_every_finite_file() {
    // The representable extremes, over the fixture whose range reaches the
    // float limit and whose contributions overflow.
    let puppet = support::puppet("rigged:float-range");
    let expected = support::expectations(&puppet);
    let mut runtime = Runtime::install(support::puppet("rigged:float-range"));
    for animation in support::ids(&expected, "cancelling") {
        let handle = runtime.animation(animation).expect("the animation");
        runtime.play(handle);
    }
    for _ in 0..60 {
        runtime.advance(support::frame());
        for &node in runtime.nodes() {
            for vertex in runtime.pose().vertices(node) {
                assert!(
                    vertex[0].is_finite() && vertex[1].is_finite(),
                    "a sum at the representable extremes reached geometry"
                );
            }
        }
    }

    // A zero-duration loop.
    let mut zero = support::puppet("rigged");
    for animation in &mut zero.animations {
        animation.end_behaviour = rigel_format::EndBehaviour::Loop;
        for track in &mut animation.tracks {
            track.keyframes.truncate(1);
        }
    }
    assert!(
        rigel_format::validate(&zero).is_ok(),
        "a track of one keyframe must be a file a reader accepts, or this tests nothing"
    );
    let animations: Vec<Id> = zero.animations.iter().map(|a| a.id).collect();
    let mut runtime = Runtime::install(zero);
    for animation in animations {
        let handle = runtime.animation(animation).expect("the animation");
        runtime.play(handle);
        runtime.seek(handle, 97.5);
    }
    for _ in 0..120 {
        runtime.advance(support::frame());
        for &node in runtime.nodes() {
            for vertex in runtime.pose().vertices(node) {
                assert!(
                    vertex[0].is_finite() && vertex[1].is_finite(),
                    "a zero-duration loop produced a non-finite vertex"
                );
            }
        }
    }
}
