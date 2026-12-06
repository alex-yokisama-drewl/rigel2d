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

use rigel_format::{BindingValues, Id, NodeBody, Puppet};
use rigel_runtime::{Runtime, SceneEvent};

use crate::support;

/// Which binding kinds a puppet carries, as a slot per kind.
///
/// **The `match` below has no wildcard arm, and that is the whole point.** A
/// binding kind added to the format stops this compiling, which sends whoever
/// added it to the allocation fixture — rather than letting the new kind be a
/// new allocation path that the one fixture meant to combine every path does
/// not reach (`docs/concerns/performance.md`, *The allocation fixture carries
/// one binding of every kind, and a new kind breaks the build*).
///
/// `opacity` is why the entry exists: it landed at S4e, after the fixture the
/// frame-loop assertion advances was described, and nothing would have said
/// that the measured path had a hole in it.
#[derive(Default)]
struct KindsCarried {
    transform: bool,
    deformation: bool,
    opacity: bool,
    joint: bool,
}

impl KindsCarried {
    fn of(puppet: &Puppet) -> KindsCarried {
        let mut carried = KindsCarried::default();
        for binding in &puppet.bindings {
            match &binding.values {
                BindingValues::Transform(_) => carried.transform = true,
                BindingValues::Deformation(_) => carried.deformation = true,
                BindingValues::Opacity(_) => carried.opacity = true,
                BindingValues::Joint(_) => carried.joint = true,
            }
        }
        carried
    }

    /// The kinds this puppet does **not** carry, by the token a rejection and
    /// a document both name them with.
    fn missing(&self) -> Vec<&'static str> {
        [
            (self.transform, "transform"),
            (self.deformation, "deformation"),
            (self.opacity, "opacity"),
            (self.joint, "joint"),
        ]
        .into_iter()
        .filter(|(carried, _)| !carried)
        .map(|(_, name)| name)
        .collect()
    }
}

/// Asserts that the puppet an allocation measurement advances exercises every
/// binding kind, naming the ones it does not.
fn assert_every_binding_kind_is_measured(name: &str, puppet: &Puppet) {
    let missing = KindsCarried::of(puppet).missing();
    assert!(
        missing.is_empty(),
        "{name} carries no {missing:?} binding, so the frame-loop allocation \
         measurement never runs that kind's path"
    );
}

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
    // Everything a sanctioned resolution does has now happened: install, and
    // the connect. **Channel traffic is deliberately inside the window below**
    // and not here. Until 2026-12-06 one value was set at this point and none
    // after, so a build resolving a channel name **per packet** — the one
    // `CNT-4` names as wrong — delivered no packet inside the measurement and
    // this test passed under it. Verified by planting that build: this test
    // stayed green and `CNT-4`'s window failed at 22 against 0.
    let before = runtime.counters().name_resolutions;
    for step in 0..120 {
        // A packet every frame, which is what a source does.
        runtime
            .set_channel(channel, 0.5 + f64::from(step % 2) * 0.1)
            .expect("accepted");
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

/// performance, *The frame loop* — **the frame loop allocates nothing while a
/// track is blending in.**
///
/// The entry clock is **per-frame state that did not exist before** the blend
/// fields, and the combined-fixture entry this checklist carries names a
/// released animation mid-blend-*out* and nothing at the other end. The
/// narrow assertion is here so that the new state is covered now rather than
/// when that fixture is built.
///
/// The animation is started **inside** the measured window, so the measurement
/// covers the entry itself and not only the frames after it.
#[test]
fn concern_the_frame_loop_allocates_nothing_while_a_track_blends_in() {
    let puppet = support::puppet("rigged:blending");
    // The same coverage the broader measurement asserts: this one stands in
    // for the combined fixture meanwhile, so a binding kind outside it is
    // outside both.
    assert_every_binding_kind_is_measured("rigged:blending", &puppet);
    let longest = puppet
        .animations
        .iter()
        .flat_map(|animation| animation.tracks.iter())
        .map(|track| track.blend_in_duration)
        .fold(0.0f64, f64::max);
    assert!(
        longest > 0.0,
        "rigged:blending must declare a blend-in, or this asserts nothing"
    );
    let animations: Vec<Id> = puppet.animations.iter().map(|a| a.id).collect();

    let mut runtime = Runtime::install(support::puppet("rigged:blending"));
    let handles: Vec<_> = animations
        .iter()
        .map(|id| runtime.animation(*id).expect("the animation"))
        .collect();
    // The first presented frame, which is where *from the first presented
    // frame onward* starts.
    runtime.advance(support::frame());

    // Enough frames to carry every ramp from its start past its end, so the
    // measurement spans entering, ramping and running at full strength.
    // `support::frame()` is a sixtieth of a second.
    let frames = (longest * 60.0).ceil() as usize + 240;
    let allocated = crate::counting::peak_bytes(|| {
        for handle in &handles {
            runtime.play(*handle);
        }
        for _ in 0..frames {
            runtime.advance(support::frame());
        }
    });
    assert_eq!(
        allocated, 0,
        "{frames} frames across a blend-in allocated {allocated} bytes"
    );
}

/// security, *Animation evaluation is finite for every finite file* — **a
/// blend duration of hostile magnitude never reaches geometry as a
/// non-finite value.**
///
/// Both durations are stored f64 values that go straight into a **division**
/// in the frame loop. Validation refuses negative and non-finite, which
/// leaves every positive magnitude legal: a subnormal, whose reciprocal
/// overflows, and `f64::MAX`, which makes a ramp that never visibly moves.
///
/// **The guard that holds today is a `clamp` and nothing names it**, so a
/// later edit could remove it and no fixture would notice — the same shape as
/// the link floor, which this project has already had to fix twice.
///
/// # Finiteness alone does not catch it, and this test was wrong once for
/// that reason
///
/// Removing the clamp sends a subnormal duration's `t` to infinity, the
/// weight to `-inf`, and the summed contribution to a non-finite value — at
/// which point **`CLAMP-3` rests the parameter at its neutral keypoint**,
/// exactly as it should, and the pose is finite again. A test asserting only
/// finiteness passes against a build with no clamp at all, because the
/// invariant downstream cleans up after it.
///
/// So this asserts the **contribution survives**: at a duration this small the
/// ramp completes inside one frame, so the animation must be driving its
/// parameters away from rest. A build that loses the weight to infinity gets
/// rested at neutral and fails here. Proven by removing the entering clamp,
/// which this catches.
///
/// # What it does not prove
///
/// **Removing the *leaving* clamp is not observable here**, and that is a fact
/// about the build rather than a gap in the fixture: `advance_playheads` stops
/// a release at `length + release_tail`, and `release_tail` is the longest
/// blend-out, so a subnormal duration stops the animation before the playhead
/// can run far enough past the last keyframe for the quotient to overflow.
/// That divisor has two guards and this reaches only the second. A test for
/// the first would have to drive `blend_weight` directly, which is a unit
/// test's job and is where the existing ones live.
#[test]
fn concern_a_blend_duration_of_hostile_magnitude_stays_finite() {
    // **Not all of these are storable, deliberately.** A validated file cannot
    // carry anything above the blend-duration ceiling, and `1e300` and
    // `f64::MAX` were never storable at all — `numbers-finite` judges
    // finiteness at single precision and has always refused them. What this
    // defends is the runtime against a puppet that did not come from a
    // validated file, which an install cannot refuse ([I4]). The subnormals
    // are the real content: those are storable, and their reciprocals
    // overflow.
    let magnitudes = [f64::MIN_POSITIVE, 5.0e-324, 1.0e-300, 1.0e300, f64::MAX];

    for magnitude in magnitudes {
        for entering in [true, false] {
            let mut puppet = support::puppet("rigged:blending");
            let animations: Vec<Id> = puppet.animations.iter().map(|a| a.id).collect();
            for animation in &mut puppet.animations {
                for track in &mut animation.tracks {
                    if entering {
                        track.blend_in_duration = magnitude;
                    } else {
                        track.blend_out_duration = magnitude;
                    }
                }
            }

            let end = if entering { "entering" } else { "leaving" };
            // Only the parameters these tracks drive. `rigged`'s physics node
            // and its mapped channel move on their own, so a check over every
            // parameter is answered by them and says nothing about the blend.
            let driven: Vec<Id> = puppet
                .animations
                .iter()
                .flat_map(|animation| animation.tracks.iter())
                .map(|track| track.parameter)
                .collect();
            let mut runtime = Runtime::install(puppet);
            let handles: Vec<_> = animations
                .iter()
                .map(|id| runtime.animation(*id).expect("the animation"))
                .collect();

            // Rest, before anything plays: what the parameters read when no
            // animation contributes, which is also where `CLAMP-3` puts them
            // when a sum goes non-finite. The two being the same value is the
            // whole reason finiteness alone proves nothing here.
            runtime.advance(support::frame());
            let parameters = runtime.parameters();
            let resting: Vec<Vec<f32>> = parameters
                .iter()
                .map(|handle| runtime.pose().parameter(*handle).to_vec())
                .collect();
            let watched: Vec<usize> = driven
                .iter()
                .filter_map(|id| runtime.parameter(*id))
                .map(|handle| {
                    parameters
                        .iter()
                        .position(|other| *other == handle)
                        .expect("a driven parameter is one of the puppet's")
                })
                .collect();
            assert!(
                !watched.is_empty(),
                "no parameter is driven by a track, so this asserts nothing"
            );

            for handle in &handles {
                runtime.play(*handle);
            }

            let mut moved = vec![false; watched.len()];
            for frame in 0..600 {
                let pose = runtime.advance(support::frame());
                for (at, handle) in parameters.iter().enumerate() {
                    for (axis, value) in pose.parameter(*handle).iter().enumerate() {
                        assert!(
                            value.is_finite(),
                            "a blend duration of {magnitude:e} on the {end} end put \
                             {value} on axis {axis} at frame {frame}"
                        );
                        if let Some(index) = watched.iter().position(|w| *w == at) {
                            moved[index] |= *value != resting[at][axis];
                        }
                    }
                }
            }

            // A ramp this short completes inside one frame, so every track
            // must be contributing at full strength. `1e300` and `f64::MAX`
            // are the opposite case — a ramp that never visibly moves — and a
            // track still at zero strength is what that file asked for.
            if magnitude < 1.0 {
                assert!(
                    moved.iter().all(|m| *m),
                    "a blend duration of {magnitude:e} on the {end} end left a driven \
                     parameter at rest: the contribution was lost, not ramped"
                );
            }
        }
    }
}

/// performance, *Physics timing* — **previous-frame transform storage is
/// allocated at load**, and the frame loop allocates nothing.
///
/// A store created lazily on frame one is first-use work. Measured over a
/// deep chain, because a per-node allocation would be invisible on a single
/// pendulum.
///
/// **And over one binding of every kind**, which is asserted rather than
/// assumed: the fixture was described before the `opacity` kind existed, and a
/// kind outside the measured path is a kind whose allocations nothing counts
/// (`docs/concerns/performance.md`). [`KindsCarried`] is where a kind added
/// later breaks the build.
#[test]
fn concern_the_frame_loop_allocates_nothing() {
    let name = "rigged:physics-chain";
    assert_every_binding_kind_is_measured(name, &support::puppet(name));
    let mut runtime = Runtime::install(support::puppet(name));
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
