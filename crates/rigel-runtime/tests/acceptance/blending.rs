//! Section R, the blend rows — `BLEND-2` … `BLEND-6` — and the half of
//! `VER-7` that needs a pass to have run.
//!
//! Written from `docs/requirements/puppet-acceptance.md`,
//! `docs/requirements/performing.md` and `docs/evaluation.md` by
//! `acceptance-planner`, **without sight of `driving.rs`, `resolve.rs`,
//! `runtime.rs`, `pose.rs` or any of `rigel-format`'s reading, writing or
//! validating code.** These assert what the requirement asks for, not what the
//! implementation happens to do.
//!
//! `BLEND-1` is the stored half and is in
//! `crates/rigel-format/tests/acceptance/animation_shape.rs`.
//!
//! # The ramp's shape is deliberately not asserted
//!
//! No document says along what curve a track blends — `performing.md` and
//! `format.md` both say *over its duration* and name no curve — so the
//! fixture commits no ramp value and nothing here asserts one.
//! `BLEND-2` is written to the strongest shape-independent form available:
//! the two endpoints, monotonicity between them, and a **strict** interior at
//! the midpoint, which every continuous monotone ramp satisfies and which a
//! build that jumps to full strength on the frame after entry does not.
//! `docs/requirements/puppet-acceptance.md`, *Criteria not written*, carries
//! what it would take to say more.
//!
//! # How a factor is read without knowing the ramp
//!
//! A track's contribution is the curve's value less the neutral keypoint,
//! scaled by the factor (`docs/evaluation.md`). Every parameter of
//! `rigged:blending` carries exactly one track and no other driver, so three
//! runs pin the factor at every sample without any arithmetic about the curve:
//!
//! | Run | What it gives |
//! |---|---|
//! | the animation never starts | the parameter with no contribution at all |
//! | every blend-in absent | the parameter at full strength, curve and all |
//! | the animation played as the file asks | what is under test |
//!
//! [`factor_at`] is the one over the other two. It is undefined exactly where
//! the curve crosses its neutral keypoint, which is a real sample on the
//! sign-changing track and is skipped there rather than fudged.

use rigel_format::{Id, Puppet};
use rigel_runtime::{Runtime, SceneEvent};

use crate::support;

/// The fixture every row but `BLEND-4`'s leaving half is written against.
const FIXTURE: &str = "rigged:blending";

// ------------------------------------------------------------- the plan

/// The fixture's committed plan: the timestep, the two animations, and each
/// track's own pair of durations.
fn plan() -> serde_json::Value {
    support::expectations(&support::puppet(FIXTURE))
}

/// One track of the plan.
struct TrackPlan {
    role: String,
    track: Id,
    parameter: Id,
    blend_in: f64,
    blend_out: f64,
}

fn track_plans(section: &serde_json::Value) -> Vec<TrackPlan> {
    section["tracks"]
        .as_array()
        .expect("the plan names this animation's tracks")
        .iter()
        .map(|track| TrackPlan {
            role: track["role"].as_str().expect("a role").to_owned(),
            track: support::id(track, "track"),
            parameter: support::id(track, "parameter"),
            blend_in: support::number(track, "blend_in_duration"),
            blend_out: support::number(track, "blend_out_duration"),
        })
        .collect()
}

/// The track of a stated role, which is how a row names the one it means
/// rather than by position.
fn by_role<'a>(tracks: &'a [TrackPlan], role: &str) -> &'a TrackPlan {
    tracks
        .iter()
        .find(|track| track.role == role)
        .unwrap_or_else(|| panic!("the plan carries no track in the {role:?} role"))
}

// --------------------------------------------------------------- running

/// What one run produced: one sample per timestep, over the bits.
///
/// **Sample zero is the moment of entry.** The first advance is of a zero
/// timestep, so sample `k` is at exactly `k × dt` of elapsed time since
/// whatever the run started, and *the entry frame* is a sample rather than an
/// interval. Every comparison here is over `to_bits`, because *bit-identical*
/// is what the rows ask for and `==` passes two `NaN`s it should not.
struct Samples {
    parameters: Vec<Id>,
    /// Sample, then parameter, then axis.
    values: Vec<Vec<Vec<u32>>>,
    dt: f64,
}

impl Samples {
    fn time(&self, sample: usize) -> f64 {
        sample as f64 * self.dt
    }

    /// The sample at or after a stated elapsed time.
    fn sample_at_or_after(&self, seconds: f64) -> usize {
        (seconds / self.dt).ceil() as usize
    }

    fn index(&self, parameter: Id) -> usize {
        self.parameters
            .iter()
            .position(|id| *id == parameter)
            .unwrap_or_else(|| panic!("the run has no parameter {parameter:?}"))
    }

    fn bits(&self, parameter: Id, sample: usize) -> &[u32] {
        &self.values[sample][self.index(parameter)]
    }

    /// One parameter's first coordinate, at the precision the pass evaluates
    /// in. Every parameter of `rigged:blending` declares one axis.
    fn value(&self, parameter: Id, sample: usize) -> f32 {
        f32::from_bits(self.bits(parameter, sample)[0])
    }
}

/// Installs a puppet and records one sample per timestep.
///
/// `before` runs ahead of each advance, which is where a run issues its
/// playback commands: a command issued before a frame is one that frame
/// evaluates.
fn run(
    puppet: Puppet,
    samples: usize,
    dt: f64,
    mut before: impl FnMut(&mut Runtime, usize),
) -> Samples {
    let mut runtime = Runtime::install(puppet);
    let parameters: Vec<Id> = runtime.puppet().parameters.iter().map(|p| p.id).collect();
    let mut values = Vec::with_capacity(samples);
    for sample in 0..samples {
        before(&mut runtime, sample);
        runtime.advance(support::step(if sample == 0 { 0.0 } else { dt }));
        let pose = runtime.pose();
        values.push(
            parameters
                .iter()
                .map(|id| {
                    pose.parameter(support::parameter_handle(&runtime, *id))
                        .iter()
                        .map(|value| value.to_bits())
                        .collect::<Vec<u32>>()
                })
                .collect::<Vec<_>>(),
        );
    }
    Samples {
        parameters,
        values,
        dt,
    }
}

/// Starts one animation on the first sample and does nothing after.
fn plays(animation: Id) -> impl FnMut(&mut Runtime, usize) {
    move |runtime: &mut Runtime, sample: usize| {
        if sample == 0 {
            let handle = runtime
                .animation(animation)
                .unwrap_or_else(|| panic!("the fixture carries no animation {animation:?}"));
            runtime.play(handle);
        }
    }
}

/// The control puppet: this one with **every blend-in absent**.
///
/// The thing the fixture's committed samples are of, and what *from entry plus
/// the blend-in duration onward* is compared against. Built by removing the
/// durations rather than by a second committed file, so the two cannot drift:
/// a fixture edited in one and not the other would make every comparison here
/// a comparison of two different puppets.
fn without_blend_ins(mut puppet: Puppet) -> Puppet {
    for animation in &mut puppet.animations {
        for track in &mut animation.tracks {
            track.blend_in_duration = 0.0;
        }
    }
    puppet
}

/// The blend factor at one sample, read off the three runs.
///
/// `None` where the control's contribution is exactly zero — the curve is at
/// its neutral keypoint there and the factor leaves no trace, which happens
/// on the sign-changing track by construction.
fn factor_at(blended: f32, absent: f32, full: f32) -> Option<f64> {
    let span = f64::from(full) - f64::from(absent);
    if span == 0.0 {
        return None;
    }
    Some((f64::from(blended) - f64::from(absent)) / span)
}

// ------------------------------------------------------------- premises

/// **Not a criterion.** The fixture and its committed plan say the same thing.
///
/// Every row below reads durations out of the plan and asserts against them;
/// if the plan and the file disagree, each of those rows asserts something
/// about a number the puppet does not carry, and passes or fails for a reason
/// that has nothing to do with blending.
#[test]
fn the_committed_plan_and_the_fixture_agree() {
    let puppet = support::puppet(FIXTURE);
    let plan = plan();
    let mut seen = 0;
    for section in ["looping", "releasing"] {
        let animation = support::id(&plan[section], "animation");
        let carried = puppet
            .animations
            .iter()
            .find(|a| a.id == animation)
            .unwrap_or_else(|| panic!("the fixture carries no {section} animation"));
        for planned in track_plans(&plan[section]) {
            let track = carried
                .tracks
                .iter()
                .find(|t| t.id == planned.track)
                .unwrap_or_else(|| panic!("the fixture carries no track {:?}", planned.track));
            assert_eq!(track.parameter, planned.parameter, "{}", planned.role);
            assert_eq!(
                (track.blend_in_duration, track.blend_out_duration),
                (planned.blend_in, planned.blend_out),
                "{} does not carry the pair the plan commits",
                planned.role
            );
            seen += 1;
        }
        assert_eq!(
            carried.tracks.len(),
            track_plans(&plan[section]).len(),
            "the {section} animation carries a track the plan does not name"
        );
    }
    assert_eq!(seen, 5, "the plan names the fixture's five tracks");

    // Every track owns its parameter, which is what makes a parameter's value
    // one track's contribution and not a sum.
    let mut driven: Vec<Id> = puppet
        .animations
        .iter()
        .flat_map(|a| a.tracks.iter().map(|t| t.parameter))
        .collect();
    let before = driven.len();
    driven.sort_unstable();
    driven.dedup();
    assert_eq!(
        driven.len(),
        before,
        "two tracks share a parameter, so a parameter's samples are a sum and no row here \
         is about one factor"
    );

    // The two animations drive **disjoint** parameters, which is what makes
    // BLEND-5's last clause a question about blending rather than about
    // floating-point addition.
    let looping: Vec<Id> = track_plans(&plan["looping"])
        .iter()
        .map(|t| t.parameter)
        .collect();
    for releasing in track_plans(&plan["releasing"]) {
        assert!(
            !looping.contains(&releasing.parameter),
            "the two animations share {:?}",
            releasing.parameter
        );
    }

    // The loop is shorter than the longest blend-in, so a ramp spans a wrap.
    let length = support::number(&plan["looping"], "length");
    let longest = track_plans(&plan["looping"])
        .iter()
        .map(|t| t.blend_in)
        .fold(0.0, f64::max);
    assert!(
        longest > length,
        "the loop is not shorter than the longest blend-in, so no ramp spans a wrap"
    );

    // The releasing animation is long enough that its blend-ins complete
    // before its last keyframe.
    let release_length = support::number(&plan["releasing"], "length");
    for track in track_plans(&plan["releasing"]) {
        assert!(
            track.blend_in < release_length,
            "{}'s blend-in does not complete before the release",
            track.role
        );
    }

    // Every blend boundary falls between two samples, so no row below turns on
    // a last-bit tie about which sample a ramp ended on.
    let dt = support::number(&plan, "timestep");
    for section in ["looping", "releasing"] {
        let length = support::number(&plan[section], "length");
        for track in track_plans(&plan[section]) {
            for boundary in [track.blend_in, length + track.blend_out] {
                let fraction = (boundary / dt).fract();
                assert!(
                    track.blend_in == 0.0 || (0.1..0.9).contains(&fraction),
                    "{}'s boundary at {boundary}s lands on a sample boundary",
                    track.role
                );
            }
        }
    }
}

/// **Not a criterion.** The committed control samples are what the control
/// run gives.
///
/// `docs/requirements/puppet-acceptance.md` requires a hand-derived
/// expectation to be committed with the fixture rather than taken from an
/// implementation (`DET-4`). The control is the puppet with every blend-in
/// absent, so each sample is the track's curve: a parameter here has no other
/// driver, and a track's contribution is the curve's value less the neutral
/// keypoint.
#[test]
fn the_control_run_gives_the_samples_the_fixture_commits() {
    let plan = plan();
    let dt = support::number(&plan, "timestep");
    for section in ["looping", "releasing"] {
        let animation = support::id(&plan[section], "animation");
        let rows: Vec<&serde_json::Value> = plan["control_samples"]
            .as_array()
            .expect("the fixture commits its control samples")
            .iter()
            .filter(|row| support::id(row, "animation") == animation)
            .collect();
        assert!(
            !rows.is_empty(),
            "the {section} animation has committed samples"
        );

        let longest = rows
            .iter()
            .map(|row| support::number(row, "time"))
            .fold(0.0, f64::max);
        let control = run(
            without_blend_ins(support::puppet(FIXTURE)),
            (longest / dt).ceil() as usize + 2,
            dt,
            plays(animation),
        );
        for row in rows {
            let time = support::number(row, "time");
            let sample = (time / dt).round() as usize;
            assert!(
                (control.time(sample) - time).abs() < dt / 4.0,
                "the committed time {time} is not a sample time"
            );
            let parameter = support::id(row, "parameter");
            assert_eq!(
                control.value(parameter, sample),
                support::number(row, "value") as f32,
                "the control run disagrees with the committed sample for {parameter:?} at \
                 {time}s"
            );
        }
    }
}

// ----------------------------------------------------------- the entering end

/// BLEND-2 — **a track enters the sum over its own blend-in duration,
/// measured from the moment it enters.**
///
/// Both routes in, on one fixed timestep sequence from a fresh load: the
/// source-lost event the looping animation's trigger names, and the play
/// command. Entry is one moment and not two mechanisms, so the two must give
/// bit-identical sequences over **every** parameter — the one a build moves
/// by mistake is the one nobody listed.
///
/// Then, per track and against **its own** duration, which the fixture makes
/// distinct: nothing at the entry sample, everything from entry plus the
/// duration onward, and between the two a monotone factor that is strictly
/// inside at the midpoint. The track declaring no blend-in is `BLEND-4`'s and
/// is excluded here **by name** rather than by silence.
#[test]
fn blend_2_a_track_enters_over_its_own_blend_in_duration() {
    let plan = plan();
    let dt = support::number(&plan, "timestep");
    let animation = support::id(&plan["looping"], "animation");
    let tracks = track_plans(&plan["looping"]);
    let samples = 200;

    // One moment, two routes in.
    let event = SceneEvent::named(
        plan["trigger_event"]
            .as_str()
            .expect("the plan names the event the trigger waits for"),
    );
    let by_event = run(support::puppet(FIXTURE), samples, dt, |runtime, sample| {
        if sample == 0 {
            runtime.raise(&event);
        }
    });
    let by_command = run(support::puppet(FIXTURE), samples, dt, plays(animation));
    for parameter in &by_command.parameters {
        for sample in 0..samples {
            assert_eq!(
                by_event.bits(*parameter, sample),
                by_command.bits(*parameter, sample),
                "{parameter:?} differs at sample {sample} between the event route and the \
                 play command, so entry is two mechanisms rather than one moment"
            );
        }
    }

    // The two controls.
    let absent = run(support::puppet(FIXTURE), samples, dt, |_, _| {});
    let full = run(
        without_blend_ins(support::puppet(FIXTURE)),
        samples,
        dt,
        plays(animation),
    );

    let declares_none = by_role(&tracks, "no_blend_in");
    assert_eq!(
        declares_none.blend_in, 0.0,
        "the excluded track is the one declaring no blend-in"
    );

    for track in &tracks {
        if track.track == declares_none.track {
            continue;
        }
        let parameter = track.parameter;
        let role = &track.role;

        // The premise: at the entry sample the track has something to
        // contribute, or *no step* is a claim about nothing.
        assert_ne!(
            full.bits(parameter, 0),
            absent.bits(parameter, 0),
            "{role} contributes nothing at full strength on the entry sample"
        );

        // The entry is continuous: nothing, bit for bit.
        assert_eq!(
            by_command.bits(parameter, 0),
            absent.bits(parameter, 0),
            "{role} is at {} on the entry sample and {} with the animation absent, so \
             entering is a step — the pop at the moment a streamer is least able to do \
             anything about it. Its blend-in is {}s",
            by_command.value(parameter, 0),
            absent.value(parameter, 0),
            track.blend_in
        );

        // From entry plus this track's own duration onward: everything.
        let complete = full.sample_at_or_after(track.blend_in);
        for sample in complete..samples {
            assert_eq!(
                by_command.bits(parameter, sample),
                full.bits(parameter, sample),
                "{role} is not at full strength at sample {sample} ({}s), which is past its \
                 own blend-in of {}s",
                by_command.time(sample),
                track.blend_in
            );
        }

        // Between: monotone, and strictly inside at the midpoint.
        let mut previous = 0.0f64;
        let mut strict_interior = false;
        for sample in 0..=complete.min(samples - 1) {
            let Some(factor) = factor_at(
                by_command.value(parameter, sample),
                absent.value(parameter, sample),
                full.value(parameter, sample),
            ) else {
                continue;
            };
            assert!(
                factor >= previous,
                "{role}'s ramp went back down at sample {sample} ({}s): {previous} then \
                 {factor}",
                by_command.time(sample)
            );
            previous = factor;
            let elapsed = by_command.time(sample);
            if (elapsed - track.blend_in / 2.0).abs() < dt && elapsed > 0.0 {
                assert!(
                    factor > 0.0 && factor < 1.0,
                    "{role} is at {factor} halfway through its blend-in, so the ramp is a \
                     jump to full strength on the frame after entry rather than a ramp"
                );
                strict_interior = true;
            }
        }
        assert!(
            strict_interior,
            "{role}'s midpoint was never sampled, so the strict-interior clause asserted \
             nothing"
        );
    }
}

/// BLEND-3 — **the factor is a weight on the contribution, and it never moves
/// the curve.**
///
/// Sampled at the committed time, which is inside the first track's blend-in
/// interval and **after** its curve crosses its neutral keypoint. A build that
/// implements the fade as a delayed playhead arrives at a smaller number by
/// the wrong route and reads back the pre-crossing *sign*, which no track
/// whose curve keeps its sign through the fade could show.
///
/// The entry-sample clause is taken on a parameter whose neutral keypoint is
/// **not zero**: a build weighting the keyframe value rather than the keyframe
/// value less the neutral keypoint contributes `−neutral` at a factor of zero,
/// and fails there while passing every assertion taken at full strength.
#[test]
fn blend_3_the_factor_weights_the_contribution_and_never_moves_the_curve() {
    let plan = plan();
    let dt = support::number(&plan, "timestep");
    let animation = support::id(&plan["looping"], "animation");
    let track = {
        let tracks = track_plans(&plan["looping"]);
        let found = by_role(&tracks, "sign_change");
        (found.parameter, found.blend_in, found.role.clone())
    };
    let (parameter, blend_in, role) = track;
    let samples = 200;

    let sample_plan = &plan["sign_change_sample"];
    assert_eq!(
        support::id(sample_plan, "parameter"),
        parameter,
        "the committed sample is of the first track's parameter"
    );
    let time = support::number(sample_plan, "time");
    assert!(
        time < blend_in,
        "the committed sample at {time}s is not inside the blend-in interval of {blend_in}s"
    );
    let at = (time / dt).round() as usize;

    let played = run(support::puppet(FIXTURE), samples, dt, plays(animation));
    let absent = run(support::puppet(FIXTURE), samples, dt, |_, _| {});
    let full = run(
        without_blend_ins(support::puppet(FIXTURE)),
        samples,
        dt,
        plays(animation),
    );

    assert_eq!(
        full.value(parameter, at),
        support::number(sample_plan, "control_value") as f32,
        "the control does not give the committed value at {time}s"
    );

    let neutral = support::number(&plan, "neutral");
    assert_ne!(
        neutral, 0.0,
        "the parameter's neutral keypoint is not zero, or this row cannot see a build \
         weighting the keyframe value itself"
    );
    assert_eq!(
        f64::from(absent.value(parameter, at)),
        neutral as f32 as f64,
        "with nothing playing the parameter rests at its neutral keypoint"
    );

    // The sign, and a strictly smaller magnitude.
    let rest = absent.value(parameter, at);
    let control = full.value(parameter, at) - rest;
    let weighted = played.value(parameter, at) - rest;
    assert_ne!(
        control, 0.0,
        "the control contributes nothing at the committed time, so there is no sign to carry"
    );
    assert_eq!(
        weighted.signum(),
        control.signum(),
        "{role} carries the wrong sign at {time}s: {weighted} against the control's \
         {control}. A fade implemented as a delayed playhead reads back the value from \
         before the curve crossed"
    );
    assert!(
        weighted.abs() < control.abs(),
        "{role} is not weighted at {time}s: {weighted} against the control's {control}"
    );

    // Nothing of the timeline was delayed, repeated or skipped.
    let complete = played.sample_at_or_after(blend_in);
    for sample in complete..samples {
        assert_eq!(
            played.bits(parameter, sample),
            full.bits(parameter, sample),
            "{role} differs from the control at sample {sample}, past its blend-in, so part \
             of the timeline was delayed, repeated or skipped"
        );
    }

    // At the entry sample, exactly the value with the animation absent.
    assert_eq!(
        played.bits(parameter, 0),
        absent.bits(parameter, 0),
        "{role} is at {} on the entry sample and at rest it is {}: a factor of zero that \
         contributes −neutral shoves the puppet off-pose for the length of every fade, and \
         a factor that is not zero at entry is a step",
        played.value(parameter, 0),
        absent.value(parameter, 0)
    );
}

/// BLEND-4 — **absent is zero, at both ends.**
///
/// The entering half is on `rigged:blending`'s third track, which declares no
/// blend-in and must be at full strength on the entry sample **while the other
/// two are ramping in the same run** — so a build that ramps nothing cannot
/// satisfy it.
///
/// The leaving half is on `rigged:endings`' releasing animation, which carries
/// a track declaring no blend-out beside one that blends. It is played forward
/// rather than sought, because that track declares a blend-in which completes
/// a second before the release: a seek-and-sample taken the instant the
/// animation started would read nothing for a reason that has nothing to do
/// with the leaving end.
#[test]
fn blend_4_absent_is_zero_at_both_ends() {
    let plan = plan();
    let dt = support::number(&plan, "timestep");
    let animation = support::id(&plan["looping"], "animation");
    let tracks = track_plans(&plan["looping"]);

    let played = run(support::puppet(FIXTURE), 4, dt, plays(animation));
    let absent = run(support::puppet(FIXTURE), 4, dt, |_, _| {});
    let full = run(
        without_blend_ins(support::puppet(FIXTURE)),
        4,
        dt,
        plays(animation),
    );

    let declares_none = by_role(&tracks, "no_blend_in");
    assert_ne!(
        full.bits(declares_none.parameter, 0),
        absent.bits(declares_none.parameter, 0),
        "the track declaring no blend-in contributes nothing even at full strength"
    );
    assert_eq!(
        played.bits(declares_none.parameter, 0),
        full.bits(declares_none.parameter, 0),
        "a track that declares no blend-in did not enter at full strength: a puppet that \
         asked for nothing fades anyway, and a rigger has no way to say *now*"
    );

    let mut ramping = 0;
    for track in &tracks {
        if track.blend_in == 0.0 {
            continue;
        }
        assert_eq!(
            played.bits(track.parameter, 0),
            absent.bits(track.parameter, 0),
            "{} declares a blend-in of {}s and is at {} on the entry sample, where it \
             should be at its resting {}: nothing is ramping, so *absent is zero* would \
             hold of a build that ramps nothing",
            track.role,
            track.blend_in,
            played.value(track.parameter, 0),
            absent.value(track.parameter, 0)
        );
        assert_ne!(
            full.bits(track.parameter, 0),
            absent.bits(track.parameter, 0),
            "{} contributes nothing at full strength on the entry sample",
            track.role
        );
        ramping += 1;
    }
    assert_eq!(
        ramping, 2,
        "two tracks must be ramping while the third enters at full strength"
    );

    // ----------------------------------------------------- the leaving end

    let endings = support::puppet("rigged:endings");
    let releasing = endings
        .animations
        .iter()
        .find(|a| a.end_behaviour == rigel_format::EndBehaviour::Release)
        .expect("rigged:endings carries a releasing animation");
    let no_blend_out = releasing
        .tracks
        .iter()
        .find(|t| t.blend_out_duration == 0.0)
        .expect("rigged:endings' releasing animation carries a track declaring no blend-out");
    let sibling = releasing
        .tracks
        .iter()
        .find(|t| t.blend_out_duration > 0.0)
        .expect("beside one that blends out");
    let length = releasing
        .tracks
        .iter()
        .filter_map(|t| t.keyframes.last().map(|k| k.time))
        .fold(0.0, f64::max);
    assert!(
        no_blend_out.blend_in_duration < length,
        "the track's blend-in must complete before the release, or *gone at the release* \
         cannot be told from *not yet arrived*"
    );

    let samples = (length / dt).ceil() as usize + 120;
    let release_animation = releasing.id;
    let playing = run(
        support::puppet("rigged:endings"),
        samples,
        dt,
        plays(release_animation),
    );
    let resting = run(support::puppet("rigged:endings"), samples, dt, |_, _| {});
    let release = playing.sample_at_or_after(length);
    assert!(
        (playing.time(release) - length).abs() < dt / 4.0,
        "the release lands on a sample, so *the frame the release begins* is one sample"
    );

    assert_ne!(
        playing.bits(no_blend_out.parameter, release - 1),
        resting.bits(no_blend_out.parameter, release - 1),
        "the track contributed nothing before the release, so this asserts nothing about \
         the leaving end"
    );
    for sample in release..samples {
        assert_eq!(
            playing.bits(no_blend_out.parameter, sample),
            resting.bits(no_blend_out.parameter, sample),
            "a track declaring no blend-out still contributed at sample {sample}, {}s after \
             the release began: an absent duration defaulted to a non-zero one",
            playing.time(sample) - length
        );
    }
    assert_ne!(
        playing.bits(sibling.parameter, release),
        resting.bits(sibling.parameter, release),
        "its sibling was not still falling at the release, so *with no tail* would hold of \
         a build that cuts every track off at once"
    );
}

/// BLEND-5 — **neither a wrap nor a seek is an entry, and nothing else
/// re-blends a track already in the sum.**
///
/// Four clauses, on the fixture whose loop is shorter than its longest
/// blend-in. The ramp continues across the wrap; a completed ramp is not
/// disturbed by a later one; a seek forward, backward and to before the first
/// keyframe changes nothing; and starting the second animation partway through
/// the first's ramp leaves the first alone — which is what the two animations
/// driving **disjoint** parameters is for, since a shared one would make the
/// last clause a question about floating-point addition.
#[test]
fn blend_5_neither_a_wrap_nor_a_seek_re_enters_a_track() {
    let plan = plan();
    let dt = support::number(&plan, "timestep");
    let animation = support::id(&plan["looping"], "animation");
    let length = support::number(&plan["looping"], "length");
    let tracks = track_plans(&plan["looping"]);
    let flat = by_role(&tracks, "flat");
    let samples = 200;

    let played = run(support::puppet(FIXTURE), samples, dt, plays(animation));
    let full = run(
        without_blend_ins(support::puppet(FIXTURE)),
        samples,
        dt,
        plays(animation),
    );

    // The ramp continues across every wrap it spans. Read on the flat track,
    // whose curve does not move, so a sample that moved is the factor moving
    // and nothing else.
    let complete = played.sample_at_or_after(flat.blend_in);
    let entry = played.value(flat.parameter, 0);
    let mut wraps = 0;
    for sample in 1..complete {
        let previous = played.value(flat.parameter, sample - 1);
        let now = played.value(flat.parameter, sample);
        assert!(
            now >= previous,
            "{}'s ramp went back down at sample {sample} ({}s)",
            flat.role,
            played.time(sample)
        );
        let wrapped =
            (played.time(sample) / length).floor() > (played.time(sample - 1) / length).floor();
        if wrapped {
            assert!(
                now > previous,
                "{}'s ramp stopped across the wrap at {}s: {previous} then {now}",
                flat.role,
                played.time(sample)
            );
            wraps += 1;
        }
        if wraps > 0 {
            assert!(
                now > entry,
                "{}'s ramp returned to its entry value of {entry} at sample {sample} \
                 ({}s), which is a looping idle fading up again on a wrap — a pulsing that \
                 reads as a physics fault",
                flat.role,
                played.time(sample)
            );
        }
    }
    assert!(
        wraps >= 2,
        "the ramp must span a wrap, or this clause asserts nothing: it spanned {wraps}"
    );

    // Once the ramp has completed, no later wrap moves anything.
    for track in &tracks {
        let complete = played.sample_at_or_after(track.blend_in);
        for sample in complete..samples {
            assert_eq!(
                played.bits(track.parameter, sample),
                full.bits(track.parameter, sample),
                "a wrap at {}s moved {} off the control after its ramp had completed",
                played.time(sample),
                track.role
            );
        }
    }

    // A seek is not an entry. Both runtimes are run past the longest ramp and
    // then sought identically; a build keying the factor to the playhead
    // restarts the fade in the middle of a performance.
    //
    // Both animations, because **a looping playhead wraps a negative seek**
    // and *before the first keyframe* is then unobservable on the looping one:
    // seeking it to `−0.25` leaves the playhead at `0.25`. The releasing
    // animation does not wrap, so the third sought time is a real one there.
    // Reported as a gap in the row, which names only `rigged:blending` and
    // whose looping animation cannot carry that clause.
    for section in ["looping", "releasing"] {
        let animation = support::id(&plan[section], "animation");
        let section_tracks = track_plans(&plan[section]);
        let length = support::number(&plan[section], "length");
        let longest = section_tracks
            .iter()
            .map(|t| t.blend_in)
            .fold(0.0, f64::max);

        let mut subject = Runtime::install(support::puppet(FIXTURE));
        let mut control = Runtime::install(without_blend_ins(support::puppet(FIXTURE)));
        for runtime in [&mut subject, &mut control] {
            let handle = runtime.animation(animation).expect("the animation");
            runtime.play(handle);
            // Past the longest ramp, and — on the releasing animation — short
            // of its last keyframe, so that what is sought is a playing
            // animation rather than a releasing one.
            for _ in 0..((longest / dt).ceil() as usize + 10) {
                runtime.advance(support::step(dt));
            }
        }
        for sought in [length * 0.75, length * 0.25, -length / 2.0] {
            let read = |runtime: &mut Runtime| {
                let handle = runtime.animation(animation).expect("the animation");
                runtime.seek(handle, sought);
                runtime.advance(support::step(0.0));
                section_tracks
                    .iter()
                    .map(|track| {
                        runtime
                            .pose()
                            .parameter(support::parameter_handle(runtime, track.parameter))
                            .iter()
                            .map(|value| value.to_bits())
                            .collect::<Vec<u32>>()
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                read(&mut subject),
                read(&mut control),
                "seeking the {section} animation to {sought}s moved the puppet off the \
                 control, so a seek re-entered a track that never left the sum"
            );
        }
    }
    let longest = tracks.iter().map(|t| t.blend_in).fold(0.0, f64::max);

    // Starting the second animation partway through the first's ramp.
    let second = support::id(&plan["releasing"], "animation");
    let partway = (longest / dt / 4.0).ceil() as usize;
    assert!(
        partway > 0 && played.time(partway) < longest,
        "the second animation must start inside the first's ramp"
    );
    let mut start_both = plays(animation);
    let alongside = run(support::puppet(FIXTURE), samples, dt, |runtime, sample| {
        start_both(runtime, sample);
        if sample == partway {
            let handle = runtime.animation(second).expect("the second animation");
            runtime.play(handle);
        }
    });
    for track in &tracks {
        for sample in 0..samples {
            assert_eq!(
                alongside.bits(track.parameter, sample),
                played.bits(track.parameter, sample),
                "starting a second animation at {}s moved {} at sample {sample}, so \
                 something other than entering and leaving re-blends a track",
                played.time(partway),
                track.role
            );
        }
    }
}

// ------------------------------------------------------- the two ends apart

/// BLEND-6 — **the two ends are separate clocks on separate numbers.**
///
/// On the releasing animation, which is long enough that its blend-ins
/// complete first, so what is read at the leaving end is the leaving end. Each
/// track's fall is measured from the release — the playhead reaching the last
/// keyframe, which is the one release this phase can raise — and against its
/// **own** blend-out, which is the transpose of its sibling's. A build reading
/// one field at both ends gives a different answer here and the same answer on
/// any fixture whose two durations agree, which is the live failure of a
/// rename: a build that renamed the field in one place and not the other still
/// compiles.
#[test]
fn blend_6_each_end_is_measured_from_its_own_moment_on_its_own_number() {
    let plan = plan();
    let dt = support::number(&plan, "timestep");
    let animation = support::id(&plan["releasing"], "animation");
    let length = support::number(&plan["releasing"], "length");
    let tracks = track_plans(&plan["releasing"]);

    let longest = tracks.iter().map(|t| t.blend_out).fold(0.0, f64::max);
    let samples = ((length + longest) / dt).ceil() as usize + 20;
    let played = run(support::puppet(FIXTURE), samples, dt, plays(animation));
    let resting = run(support::puppet(FIXTURE), samples, dt, |_, _| {});
    let release = played.sample_at_or_after(length);

    let mut gone_at = Vec::new();
    for track in &tracks {
        let parameter = track.parameter;
        let role = &track.role;

        // At the release the track is at full strength: its blend-in completed
        // long before. Searching for *gone* from the release onward is what
        // keeps the entering end out of this row — during the blend-in the
        // contribution is zero too, and for an entirely different reason.
        assert_ne!(
            played.bits(parameter, release),
            resting.bits(parameter, release),
            "{role} contributes nothing at the release, so its blend-in did not complete \
             first and nothing below is about the leaving end"
        );

        let gone = (release..samples)
            .find(|sample| played.bits(parameter, *sample) == resting.bits(parameter, *sample))
            .unwrap_or_else(|| {
                panic!(
                    "{role} never stopped contributing: it declares a blend-out of {}s and \
                     the run covers {}s past the release",
                    track.blend_out,
                    played.time(samples - 1) - length
                )
            });
        let expected = played.sample_at_or_after(length + track.blend_out);
        assert_eq!(
            gone,
            expected,
            "{role} fell to nothing at {}s past the release, and its own blend-out is {}s \
             — the sibling's is {}s, which is the number a build reading one field at both \
             ends would have used",
            played.time(gone) - length,
            track.blend_out,
            track.blend_in
        );
        assert_ne!(
            played.bits(parameter, gone - 1),
            resting.bits(parameter, gone - 1),
            "{role} was already gone at the sample before its own blend-out completed"
        );
        for sample in gone..samples {
            assert_eq!(
                played.bits(parameter, sample),
                resting.bits(parameter, sample),
                "{role} came back at sample {sample}, after its blend-out had completed"
            );
        }
        gone_at.push(gone);
    }

    assert_eq!(
        gone_at.len(),
        2,
        "the releasing animation carries two tracks"
    );
    assert_ne!(
        gone_at[0], gone_at[1],
        "the two tracks fell to nothing on the same sample, so this run cannot tell one \
         number per track from one per animation"
    );
}

// ---------------------------------------------------------------- I4's half

/// VER-7 — **a puppet already displayed still renders unchanged** when a file
/// at the superseded major is refused.
///
/// [I4](../../../../docs/invariants.md). The rest of the row — the refusal
/// naming both versions, nothing opening partially, the file's bytes and
/// modification time — is `rigel-format`'s acceptance suite's. What is here is
/// the half that needs a pass to have run: the failed load happens between two
/// frames of a puppet that is already being evaluated, and every frame after
/// it agrees, pose for pose, with a run in which the load was never attempted.
#[test]
fn ver_7_a_refused_superseded_file_leaves_what_is_displayed_unchanged() {
    const FRAMES: usize = 40;

    let mut displayed = Runtime::install(support::puppet("rigged"));
    let mut control = Runtime::install(support::puppet("rigged"));
    let path = support::fixture("superseded-blend-duration");

    for frame in 0..FRAMES {
        if frame == FRAMES / 2 {
            let refused = rigel_format::load(&path);
            assert!(
                refused.is_err(),
                "the fixture is at a superseded major and must be refused"
            );
        }
        displayed.advance(support::frame());
        control.advance(support::frame());
        assert_eq!(
            support::digest(&displayed, displayed.pose()),
            support::digest(&control, control.pose()),
            "frame {frame}: a refused load changed what is on the render surface"
        );
    }
}
