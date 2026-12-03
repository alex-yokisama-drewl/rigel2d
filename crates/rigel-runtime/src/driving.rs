//! Stages 1 and 2: input, and driving.
//!
//! `docs/evaluation.md` fixes both. **Stage 1** takes a channel value through
//! four steps in one order — finite check, normalisation, response curve,
//! clamp — of which normalisation is Live's configuration and never puppet
//! data, so what is here is the curve and the clamp, the finite check having
//! happened at the boundary ([`crate::Runtime::set_channel`],
//! `docs/runtime.md`). **Stage 2** gives every parameter one value: the base
//! driver, every playing track's contribution added, then **one** clamp.
//!
//! # Nothing here allocates, resolves a name, or searches by identifier
//!
//! Every list a frame walks is built at install ([`Resolved`]) and every
//! buffer a frame writes is sized there ([`Pose`]). The order of the sum is
//! the data's: [`Resolved::parameter_tracks`] is already grouped by parameter
//! and ordered by animation identifier and then track identifier, so stage 2
//! sorts nothing (`ADD-4`).
//!
//! # Where the precision changes
//!
//! The stored form is `f64` and the pass evaluates in `f32`. The narrowing
//! happens **where a stored number becomes an evaluated one** — a curve's
//! output, a keyframe's interpolated value — and every sum after it is `f32`.
//! Interpolating in the stored precision and narrowing the result is what
//! `docs/requirements/puppet-acceptance.md`'s own reference scan under
//! `LONG-2` does, and the two have to agree.

use rigel_format::{EndBehaviour, Keyframe, Puppet, Track};

use crate::clamp::{ClampReport, ClampState};
use crate::handle::ParameterHandle;
use crate::pose::Pose;
use crate::resolve::{Resolved, ResolvedAnimation};

/// Where one animation's playhead is, and whether it is running.
///
/// One per animation, allocated at install, so that
/// [`crate::Runtime::play`] writes two fields and allocates nothing — a
/// playback command is issued at the moment a source drops, which is the
/// moment it can least be afforded (`docs/concerns/performance.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Playback {
    pub(crate) playing: bool,
    /// Seconds from the animation's start. **Wrapped rather than
    /// accumulated** where the animation loops, so that it does not drift
    /// with elapsed time (`docs/concerns/performance.md`).
    pub(crate) playhead: f64,
}

/// Moves every playing playhead on by one frame, and applies what the
/// animation says happens at its last keyframe.
///
/// Before the stages, so that a seek followed by a zero timestep samples
/// exactly where the seek left the playhead.
///
/// **A released animation goes on being played while it blends out.** The
/// playhead runs past the last keyframe for
/// [`ResolvedAnimation::release_tail`] — the longest of its tracks' blend
/// durations — and the animation stops only once the slowest track has
/// reached nothing. Stopping it at the last keyframe is the pop `END-3` names
/// as the wrong build, and it is what this did before task 8b.
///
/// **The blend is therefore a function of the playhead and of nothing else**,
/// which is what lets a seek past the end evaluate the ramp without a frame
/// having to be stepped through it — and what keeps the pass deterministic,
/// since no stage carries a clock of its own. [`blend_weight`] is the
/// function.
///
/// Where no track of a released animation declares a blend the tail is zero
/// and this pins and stops exactly as before.
pub(crate) fn advance_playheads(resolved: &Resolved, playback: &mut [Playback], seconds: f64) {
    for (at, state) in playback.iter_mut().enumerate() {
        if !state.playing {
            continue;
        }
        let animation = &resolved.animations[at];
        state.playhead += seconds;
        if !state.playhead.is_finite() {
            state.playhead = 0.0;
        }
        match animation.end_behaviour {
            // A zero-duration loop is reachable from a valid file — a track
            // of one keyframe is a track of length nothing — and is what
            // wraps a playhead by a modulus of nothing
            // (`docs/concerns/security.md`).
            EndBehaviour::Loop => {
                state.playhead = if animation.length > 0.0 {
                    state.playhead.rem_euclid(animation.length)
                } else {
                    0.0
                };
            }
            EndBehaviour::Hold => state.playhead = state.playhead.min(animation.length),
            EndBehaviour::Release => {
                // The playhead runs on into the blend, so that every track
                // reads its own ramp off it; the animation stops when the
                // slowest of them has finished. Past that point it
                // contributes nothing, so leaving it playing would be work
                // per frame that no playing state accounts for
                // (`docs/concerns/performance.md`, *The frame loop*).
                let last = animation.length + animation.release_tail;
                if state.playhead >= last {
                    state.playhead = last;
                    state.playing = false;
                }
            }
            // Unreachable: an animation whose end behaviour this build has
            // never heard of never starts (`UNF-1`).
            EndBehaviour::Unfamiliar(_) => state.playing = false,
        }
    }
}

/// How much of a track's contribution the parameter takes, at a playhead.
///
/// `1.0` everywhere but across a **released** animation's blend-out, so a
/// looping or holding animation, and a released one before its last keyframe,
/// multiply by an exact one and are bit-identical to a build with no ramp at
/// all. That exactness is load-bearing: every `DET` criterion and every
/// committed fixture expectation is read off a track at full weight.
///
/// **The shape is the cubic smoothstep's complement, `1 − (3t² − 2t³)`.**
/// `docs/evaluation.md` requires only that the transition be continuous and
/// says nothing about the shape, so this is a decision rather than a reading
/// — see `docs/wip/s4-evaluation-pass.md`. Linear satisfies the letter of it:
/// the contribution has no step. It kinks twice, though, once where the
/// animation ends and once where the blend completes, and a kink in a pose's
/// path is a visible change of speed at exactly the moment the rigger asked
/// for a graceful exit. Smoothstep's derivative vanishes at both ends, so the
/// pose leaves the animation's last keyframe at the speed the animation left
/// it and arrives at nothing with none.
///
/// **It is the same function `docs/evaluation.md` names for a chain
/// deformer's within-link blend, and that is a coincidence of shape rather
/// than a rule carried over.** That one blends a point's influence across two
/// joints in space; this one blends a track's contribution across time, and
/// nothing about the first implies the second. What does carry is the reason
/// the document gives for choosing it there — *smoothstep's derivative
/// vanishes at each end of a link, so the blend is smooth across a joint* —
/// which is the same property wanted here, at the animation's end and at the
/// blend's completion.
pub(crate) fn blend_weight(animation: &ResolvedAnimation, playhead: f64, blend: f64) -> f32 {
    if !matches!(animation.end_behaviour, EndBehaviour::Release) {
        return 1.0;
    }
    let past = playhead - animation.length;
    if !past.is_finite() || past <= 0.0 {
        // Before the last keyframe, and at it. A non-finite playhead is
        // already zeroed by [`advance_playheads`], so the guard is for a
        // caller that reached this with one anyway; full weight is what every
        // playhead got before this ramp existed.
        return 1.0;
    }
    if blend <= 0.0 {
        // A track declaring no blend cuts off at the last keyframe, which is
        // what its file asks for.
        //
        // **Unreachable while [`advance_playheads`] stops a release at
        // `length + release_tail`**, which for a zero blend is the last
        // keyframe itself — so the animation has already stopped playing and
        // nothing asks this function for a weight. Kept because the two
        // readings of *what happens at the last keyframe* live in different
        // functions, and the one that is currently dead is the one that
        // would silently disagree if the stop ever moved.
        return 0.0;
    }
    let t = (past / blend).clamp(0.0, 1.0);
    // Exactly `1.0` at `t == 0` and exactly `0.0` at `t == 1`, in f64 and
    // after the narrowing, so neither end of the blend leaves a residue.
    (1.0 - t * t * (3.0 - 2.0 * t)) as f32
}

/// Stage 1: every parameter with a base driver takes its value, **per axis**.
///
/// A channel mapping carries one channel and one response curve per axis of
/// the parameter it feeds, so one mapping drives a two-dimensional parameter
/// whole (`MAP-5`).
///
/// An axis whose base driver has **no data** is left where the frame's reset
/// put it, which is its neutral coordinate — not whatever a channel value of
/// zero maps to, because a response curve need not be centred on zero
/// (`LOST-1`).
///
/// The clamp at the end of this stage bounds a **mapped channel**; the one at
/// the end of stage 2 bounds the total, and they are not the same clamp
/// (`docs/evaluation.md`).
///
/// **The other base driver the format defines is a physics output**, and it
/// fills this same slot from [`crate::physics::drive`], which has already run
/// and has already clamped to the parameter's range — that clamp being one of
/// the bounds that stop a simulation running away. A parameter a physics node
/// drives therefore reaches neither branch here and is left as physics wrote
/// it.
pub(crate) fn input(
    resolved: &Resolved,
    channels: &[Option<f64>],
    drive: &[f32],
    driven: &[bool],
    pose: &mut Pose,
) {
    for (at, parameter) in resolved.parameters.iter().enumerate() {
        if parameter.axes == 0 {
            continue;
        }
        let handle = ParameterHandle(at);
        if driven[at] {
            // Studio's drive occupies the base-driver slot, which is why it
            // is refused when that slot has data
            // ([`crate::InputRefused::AlreadyDriven`]).
            let span = resolved.parameter_spans[at]..resolved.parameter_spans[at + 1];
            pose.parameter_mut(handle).copy_from_slice(&drive[span]);
        } else if let Some(mapping) = parameter.mapping {
            let mapping = &resolved.mappings[mapping];
            // **One channel and one curve per axis**, so a two-dimensional
            // parameter is driven on both from the one mapping *at most one
            // base driver per parameter* allows it. An axis whose channel is
            // sending nothing is left where the frame's reset put it, which
            // is its neutral coordinate — the per-axis reading of *a
            // parameter whose base driver has no data rests at its neutral
            // keypoint*, and the same per-axis treatment the clamp, the clamp
            // report and the non-finite rest already take.
            let run = pose.parameter_mut(handle);
            for (axis, held) in run.iter_mut().enumerate() {
                let Some(channel) = mapping.channels.get(axis) else {
                    continue;
                };
                let Some(curve) = mapping.curves.get(axis) else {
                    continue;
                };
                let Some(value) = channels[channel.0] else {
                    continue;
                };
                let Some(curved) = curve_at(curve, value) else {
                    continue;
                };
                *held = curved as f32;
            }
        } else {
            continue;
        }

        let run = pose.parameter_mut(handle);
        for (axis, value) in run.iter_mut().enumerate() {
            let [low, high] = parameter.ranges[axis];
            *value = value.clamp(low, high);
        }
    }
}

/// Stage 2: one value per parameter — the base driver, every playing track's
/// contribution added, then one clamp.
///
/// The base driver is already in the pose, stage 1 having written it over the
/// reset. **A track's contribution is its curve's value less the parameter's
/// neutral keypoint**, because a keyframe stores a pose and not a
/// contribution, which is what makes a track resting at neutral contribute a
/// true zero (`ADD-2`).
pub(crate) fn driving(
    puppet: &Puppet,
    resolved: &Resolved,
    playback: &[Playback],
    pose: &mut Pose,
    clamping: &mut [bool],
    reports: &mut Vec<ClampReport>,
) {
    for (at, parameter) in resolved.parameters.iter().enumerate() {
        if parameter.axes == 0 {
            continue;
        }
        let handle = ParameterHandle(at);
        let start = resolved.parameter_spans[at];

        for index in resolved.parameter_track_spans[at]..resolved.parameter_track_spans[at + 1] {
            let (animation_at, track_at) = resolved.parameter_tracks[index];
            let (animation_at, track_at) = (animation_at as usize, track_at as usize);
            if !playback[animation_at].playing {
                continue;
            }
            let resolved_track = &resolved.animations[animation_at].tracks[track_at];
            // A segment whose interpolation mode this build has never heard
            // of makes the **whole track** contribute nothing, because a
            // track that vanished across part of its timeline would pop at
            // the boundary (`UNF-1`).
            if resolved_track.inert {
                continue;
            }
            let track = &puppet.animations[animation_at].tracks[resolved_track.stored];
            let Some(sampled) = sample(track, playback[animation_at].playhead) else {
                continue;
            };
            // **The weight multiplies the contribution and never the
            // value**, so a track at its neutral pose still contributes a
            // true zero at every point of its blend and a blend that has
            // completed leaves the parameter exactly where no animation
            // would (`ADD-2`, `END-3`).
            let weight = blend_weight(
                &resolved.animations[animation_at],
                playback[animation_at].playhead,
                resolved_track.blend,
            );
            let run = pose.parameter_mut(handle);
            for (axis, value) in run.iter_mut().enumerate() {
                let neutral = resolved.rest_parameters[start + axis];
                *value += (coordinate(track, &sampled, axis) as f32 - neutral) * weight;
            }
        }

        let run = pose.parameter_mut(handle);
        for (axis, value) in run.iter_mut().enumerate() {
            let [low, high] = parameter.ranges[axis];
            // **A non-finite sum rests the parameter at its neutral keypoint**
            // and never at a range edge: an edge is a value somebody might
            // have meant, and `f32::clamp` passes a NaN straight through to
            // geometry, which [I2](../../../docs/invariants.md) forbids on
            // every failure path (`CLAMP-3`). Per axis, as the clamp and the
            // clamp report already are.
            let clamped = if value.is_finite() {
                let inside = value.clamp(low, high);
                let clamped = inside != *value;
                *value = inside;
                clamped
            } else {
                *value = resolved.rest_parameters[start + axis];
                false
            };

            // Edge-triggered and coalesced: once when an axis starts
            // clamping, once when it stops, never per frame (`CLAMP-5`).
            let was = &mut clamping[start + axis];
            if clamped != *was {
                *was = clamped;
                reports.push(ClampReport {
                    parameter: parameter.id,
                    axis,
                    state: if clamped {
                        ClampState::Started
                    } else {
                        ClampState::Stopped
                    },
                });
            }
        }
    }
}

/// A response curve's value at a normalised channel value.
///
/// **Linear between its stored points**, as a parameter's keypoints are, and
/// holding its first and last value outside them — the same rule a track's
/// keyframes follow. Settled 2026-11-29: nothing stated it, and the format
/// defines no other mode between stored points anywhere else
/// (`docs/evaluation.md`).
///
/// `None` for a curve with no points at all, which produces nothing and
/// leaves that axis resting at its neutral coordinate.
/// `response-curve-at-least-two-points` makes an empty curve unreachable from
/// a file that came through a load; the branch stays because install cannot
/// fail ([I4](../../../docs/invariants.md)) and takes a puppet a caller may
/// have built.
pub(crate) fn curve_at(points: &[[f64; 2]], input: f64) -> Option<f64> {
    let first = *points.first()?;
    let last = *points.last()?;
    if input <= first[0] {
        return Some(first[1]);
    }
    if input >= last[0] {
        return Some(last[1]);
    }
    let at = points.partition_point(|point| point[0] <= input) - 1;
    let (from, to) = (points[at], points[at + 1]);
    let span = to[0] - from[0];
    if span <= 0.0 {
        return Some(from[1]);
    }
    Some(from[1] + (to[1] - from[1]) * ((input - from[0]) / span))
}

/// Where a time falls on a track.
///
/// Resolved once per track per frame and then read per axis, because the time
/// half of the question is the same for every axis and a Bézier solve is not
/// something to run twice.
enum Sampled {
    /// Exactly one keyframe's value: at a keyframe, outside the track's
    /// extent, or across a stepped segment.
    At(usize),
    /// Between two keyframes, at a fraction of the segment.
    Linear(usize, usize, f64),
    /// Between two keyframes, at a solved curve parameter.
    Bezier(usize, usize, f64),
}

/// How many bisections a Bézier segment's time is solved in.
///
/// **Fixed, never convergence-based**, because the bit-exact claim would
/// otherwise depend on the arithmetic, and bisection rather than Newton
/// because a Newton step divides by a derivative that can be zero
/// (`docs/evaluation.md`). Forty halvings take the interval below `2^-40`,
/// which is far inside what the `f32` the value is narrowed to can tell
/// apart.
const BISECTIONS: u32 = 40;

/// Where a time falls on a track, or `None` for a track with no keyframes.
///
/// **Before its first keyframe a track contributes that keyframe's value, and
/// after its last it contributes that one** (`docs/evaluation.md`). The
/// bracketing pair is found by binary search, never by a scan.
fn sample(track: &Track, time: f64) -> Option<Sampled> {
    if !time.is_finite() {
        return None;
    }
    let last = track.keyframes.len().checked_sub(1)?;
    if time <= track.keyframes[0].time {
        return Some(Sampled::At(0));
    }
    if time >= track.keyframes[last].time {
        return Some(Sampled::At(last));
    }
    let at = track.keyframes.partition_point(|k| k.time <= time) - 1;
    let (from, to) = (&track.keyframes[at], &track.keyframes[at + 1]);
    if time == from.time {
        return Some(Sampled::At(at));
    }
    let span = to.time - from.time;
    if span <= 0.0 {
        return Some(Sampled::At(at));
    }
    let fraction = (time - from.time) / span;
    Some(match &from.interpolation {
        rigel_format::Interpolation::Linear => Sampled::Linear(at, at + 1, fraction),
        rigel_format::Interpolation::Stepped => Sampled::At(at),
        rigel_format::Interpolation::InverseStepped => Sampled::At(at + 1),
        rigel_format::Interpolation::Bezier => match &from.control_points {
            Some([one, two]) => Sampled::Bezier(
                at,
                at + 1,
                solve(from.time, one.time, two.time, to.time, time),
            ),
            // A Bézier segment with no control points has no curve. Refused
            // by the validator (`bezier-control-points-present`), so this is
            // reachable only through an install of a puppet nothing
            // validated, and holding the earlier value is the answer that
            // invents no curve.
            None => Sampled::At(at),
        },
        // Unreachable: a track carrying one is inert and never sampled.
        rigel_format::Interpolation::Unfamiliar(_) => return None,
    })
}

/// The curve parameter at which a Bézier segment reaches a time.
///
/// The control times lie in the closed interval of their segment, which the
/// validator checks, so the cubic in time is monotonic over `[0, 1]` and
/// bisection has exactly one root to find.
fn solve(from: f64, one: f64, two: f64, to: f64, time: f64) -> f64 {
    let (mut low, mut high) = (0.0f64, 1.0f64);
    for _ in 0..BISECTIONS {
        let middle = 0.5 * (low + high);
        if cubic(from, one, two, to, middle) < time {
            low = middle;
        } else {
            high = middle;
        }
    }
    0.5 * (low + high)
}

/// A cubic Bézier through four scalars, at a curve parameter.
fn cubic(zero: f64, one: f64, two: f64, three: f64, s: f64) -> f64 {
    let u = 1.0 - s;
    u * u * u * zero + 3.0 * u * u * s * one + 3.0 * u * s * s * two + s * s * s * three
}

/// One coordinate of a keyframe, or zero where the value is short of one.
///
/// Short is unreachable for a validated file — `one-coordinate-per-axis` is a
/// validation rule — and zero rather than a panic because install cannot
/// fail.
fn at(keyframe: &Keyframe, axis: usize) -> f64 {
    keyframe.value.get(axis).copied().unwrap_or(0.0)
}

/// A track's value on one axis, at a sampled time.
fn coordinate(track: &Track, sampled: &Sampled, axis: usize) -> f64 {
    match *sampled {
        Sampled::At(index) => at(&track.keyframes[index], axis),
        Sampled::Linear(from, to, fraction) => {
            let (from, to) = (
                at(&track.keyframes[from], axis),
                at(&track.keyframes[to], axis),
            );
            from + (to - from) * fraction
        }
        Sampled::Bezier(from, to, s) => {
            let value = at(&track.keyframes[from], axis);
            let Some([one, two]) = &track.keyframes[from].control_points else {
                return value;
            };
            cubic(
                value,
                one.value.get(axis).copied().unwrap_or(0.0),
                two.value.get(axis).copied().unwrap_or(0.0),
                at(&track.keyframes[to], axis),
                s,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use rigel_format::{ControlPoint, Id, Interpolation};

    use super::*;

    fn keyframe(time: f64, value: f64, interpolation: Interpolation) -> Keyframe {
        Keyframe {
            time,
            value: vec![value],
            interpolation,
            control_points: None,
        }
    }

    fn track(keyframes: Vec<Keyframe>) -> Track {
        Track {
            id: Id(1),
            parameter: Id(2),
            blend_in_duration: 0.0,
            blend_out_duration: 0.0,
            keyframes,
        }
    }

    fn value(track: &Track, time: f64) -> Option<f64> {
        sample(track, time).map(|sampled| coordinate(track, &sampled, 0))
    }

    /// An animation with no tracks of its own, for reading the ramp off.
    ///
    /// [`blend_weight`] reads only the end behaviour and the length; a
    /// track's blend duration arrives as its own argument, which is the whole
    /// of why two tracks of one animation release at different rates.
    fn ending(end_behaviour: EndBehaviour, length: f64) -> ResolvedAnimation {
        ResolvedAnimation {
            id: Id(1),
            tracks: Vec::new(),
            startable: true,
            end_behaviour,
            length,
            release_tail: 0.0,
        }
    }

    /// Nothing but a released animation past its last keyframe is ever
    /// weighted, and the weight there is an **exact** one — so a build with
    /// the ramp and a build without it agree bit for bit everywhere else,
    /// which is what every `DET` criterion and every committed fixture
    /// expectation depends on.
    #[test]
    fn only_a_released_animation_past_its_end_is_weighted() {
        for behaviour in [EndBehaviour::Loop, EndBehaviour::Hold] {
            let animation = ending(behaviour.clone(), 1.5);
            for playhead in [-9.0, 0.0, 0.75, 1.5, 3.0, 1.0e9] {
                assert_eq!(
                    blend_weight(&animation, playhead, 0.75),
                    1.0,
                    "{behaviour:?} was weighted at {playhead}"
                );
            }
        }
        let released = ending(EndBehaviour::Release, 1.5);
        for playhead in [-9.0, 0.0, 0.75, 1.5] {
            assert_eq!(
                blend_weight(&released, playhead, 0.75),
                1.0,
                "a release was weighted at {playhead}, before its last keyframe"
            );
        }
    }

    /// The ramp runs from an exact one at the last keyframe to an exact zero
    /// a blend duration later, monotonically and with no residue at either
    /// end.
    #[test]
    fn a_released_track_falls_to_nothing_over_its_own_blend_out_duration() {
        let animation = ending(EndBehaviour::Release, 1.5);
        let blend = 0.75;
        assert_eq!(blend_weight(&animation, 1.5, blend), 1.0);
        assert_eq!(blend_weight(&animation, 1.5 + blend, blend), 0.0);
        assert_eq!(blend_weight(&animation, 1.5 + blend * 9.0, blend), 0.0);

        // The cubic smoothstep's complement, by hand: `1 - (3t^2 - 2t^3)`.
        for (fraction, want) in [(0.25, 0.843_75f32), (0.5, 0.5), (0.75, 0.156_25)] {
            assert_eq!(
                blend_weight(&animation, 1.5 + blend * fraction, blend),
                want,
                "the ramp is not the cubic smoothstep's complement at {fraction}"
            );
        }

        let mut previous = 1.0;
        for step in 0..=64 {
            let now = blend_weight(&animation, 1.5 + blend * f64::from(step) / 64.0, blend);
            assert!(now <= previous, "the ramp rose at step {step}");
            previous = now;
        }
    }

    /// Two tracks of one animation release at different rates, because
    /// `blend_out_duration` is the **track's** and the format defines no other
    /// (`docs/format.md`, *How an animation ends*).
    #[test]
    fn two_tracks_of_one_animation_blend_out_at_their_own_rates() {
        let animation = ending(EndBehaviour::Release, 1.5);
        let (slow, quick) = (0.75, 0.2);
        let at = 1.5 + quick;
        assert_eq!(
            blend_weight(&animation, at, quick),
            0.0,
            "the quick track had not finished at its own blend duration"
        );
        assert!(
            blend_weight(&animation, at, slow) > 0.0,
            "the slow track finished at the quick one's blend duration"
        );
    }

    /// A track declaring no blend cuts off at the last keyframe, which is
    /// what its file asks for — and is the behaviour every fixture carrying a
    /// `blend_out_duration` of zero had before the ramp existed.
    #[test]
    fn a_track_declaring_no_blend_cuts_off_at_the_last_keyframe() {
        let animation = ending(EndBehaviour::Release, 1.5);
        assert_eq!(blend_weight(&animation, 1.5, 0.0), 1.0);
        assert_eq!(blend_weight(&animation, 1.5 + f64::EPSILON, 0.0), 0.0);
        assert_eq!(blend_weight(&animation, 90.0, 0.0), 0.0);
    }

    #[test]
    fn a_curve_is_linear_between_its_points_and_holds_outside_them() {
        let curve = [[0.0, 0.4], [0.5, 0.7], [1.0, 1.0]];
        assert_eq!(curve_at(&curve, -3.0), Some(0.4));
        assert_eq!(curve_at(&curve, 0.0), Some(0.4));
        assert_eq!(curve_at(&curve, 0.25), Some(0.55));
        assert_eq!(curve_at(&curve, 0.5), Some(0.7));
        assert_eq!(curve_at(&curve, 3.0), Some(1.0));
        assert_eq!(
            curve_at(&[], 0.5),
            None,
            "a curve with no points maps nothing"
        );
        assert_eq!(curve_at(&[[2.0, 9.0]], 0.5), Some(9.0));
    }

    #[test]
    fn a_track_holds_its_first_value_before_it_and_its_last_after() {
        let subject = track(vec![
            keyframe(1.0, 10.0, Interpolation::Linear),
            keyframe(2.0, 20.0, Interpolation::Linear),
        ]);
        assert_eq!(value(&subject, -5.0), Some(10.0));
        assert_eq!(value(&subject, 1.0), Some(10.0));
        assert_eq!(value(&subject, 1.25), Some(12.5));
        assert_eq!(value(&subject, 2.0), Some(20.0));
        assert_eq!(value(&subject, 90.0), Some(20.0));
        assert_eq!(value(&track(Vec::new()), 0.0), None);
        assert_eq!(value(&subject, f64::NAN), None, "a clock nobody checked");
    }

    #[test]
    fn a_stepped_segment_holds_and_an_inverse_stepped_one_jumps() {
        let subject = track(vec![
            keyframe(0.0, 1.0, Interpolation::Stepped),
            keyframe(1.0, 2.0, Interpolation::InverseStepped),
            keyframe(2.0, 3.0, Interpolation::Linear),
        ]);
        assert_eq!(
            value(&subject, 0.75),
            Some(1.0),
            "stepped holds the earlier"
        );
        assert_eq!(
            value(&subject, 1.0),
            Some(2.0),
            "a keyframe is its own value"
        );
        assert_eq!(
            value(&subject, 1.25),
            Some(3.0),
            "inverse stepped takes the later value immediately"
        );
    }

    /// The mode belongs to the segment its **earlier** keyframe opens, so two
    /// segments of one track evaluate under their own modes.
    #[test]
    fn the_mode_is_the_earlier_keyframes_and_not_the_tracks() {
        let subject = track(vec![
            keyframe(0.0, 0.0, Interpolation::Stepped),
            keyframe(1.0, 10.0, Interpolation::Linear),
            keyframe(2.0, 20.0, Interpolation::Linear),
        ]);
        assert_eq!(value(&subject, 0.5), Some(0.0));
        assert_eq!(value(&subject, 1.5), Some(15.0));
    }

    #[test]
    fn a_degenerate_bezier_is_finite_everywhere_inside_its_segment() {
        let mut opening = keyframe(0.0, 0.0, Interpolation::Bezier);
        // Both control points on the segment's endpoints, which is the
        // degenerate curve the closed interval makes legal and the one a
        // Newton step divides by zero on.
        opening.control_points = Some([
            ControlPoint {
                time: 0.0,
                value: vec![0.0],
            },
            ControlPoint {
                time: 1.0,
                value: vec![1.0],
            },
        ]);
        let subject = track(vec![opening, keyframe(1.0, 1.0, Interpolation::Linear)]);
        for step in 0..=100 {
            let found = value(&subject, f64::from(step) / 100.0).expect("a value");
            assert!(found.is_finite(), "the solve left the segment at {step}");
            assert!(
                (-f64::EPSILON..=1.0 + f64::EPSILON).contains(&found),
                "the solve left the segment's value range at {step}: {found}"
            );
        }
    }

    #[test]
    fn a_bezier_segment_reaches_its_endpoints() {
        let mut opening = keyframe(0.0, 0.0, Interpolation::Bezier);
        opening.control_points = Some([
            ControlPoint {
                time: 0.25,
                value: vec![0.9],
            },
            ControlPoint {
                time: 0.75,
                value: vec![0.1],
            },
        ]);
        let subject = track(vec![opening, keyframe(1.0, 1.0, Interpolation::Linear)]);
        assert_eq!(value(&subject, 0.0), Some(0.0));
        assert_eq!(value(&subject, 1.0), Some(1.0));
        let middle = value(&subject, 0.5).expect("a value");
        assert!(
            (middle - 0.5).abs() < 1.0e-9,
            "a curve symmetric about its midpoint did not pass through it: {middle}"
        );
    }

    /// A Bézier keyframe with no control points is refused by the validator,
    /// so this is the branch an install of a puppet nothing validated reaches.
    #[test]
    fn a_bezier_without_control_points_holds_rather_than_inventing_a_curve() {
        let subject = track(vec![
            keyframe(0.0, 0.0, Interpolation::Bezier),
            keyframe(1.0, 1.0, Interpolation::Linear),
        ]);
        assert_eq!(value(&subject, 0.5), Some(0.0));
    }
}
