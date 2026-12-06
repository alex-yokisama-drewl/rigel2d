//! Four hours of stream, at accelerated time, headless, on synthetic input.
//!
//! `docs/requirements/platform.md`: *A soak run at accelerated time, headless,
//! with synthetic input, shows counters and resident bytes flat over a
//! stream's length. … The stream length it targets is four hours.*
//!
//! **Accelerated means the timestep is simulated and the wall clock is not.**
//! Every advance takes the same fixed sixtieth of a second the budgets are
//! stated at ([`support::frame`]), so four hours of stream is [`FRAMES`]
//! advances and takes about a minute to run — which is the whole reason the
//! length is affordable at all.
//!
//! # The stimulus is periodic, and that is what makes zero tolerance possible
//!
//! [`series`](crate::series) compares each segment against the first measured
//! one with no tolerance. That is only a sound comparison if every segment
//! sees the same stream, so the synthetic input repeats exactly every
//! [`ROUND`] frames and a segment is a whole number of rounds. The runtime is
//! deterministic under a fixed timestep, so a periodic stimulus into a correct
//! build produces a periodic answer, and the measured difference between two
//! segments is the accumulation and nothing else.
//!
//! What is *not* exactly periodic is the physics state, which starts at rest
//! and converges on its limit cycle rather than entering it. That is what the
//! warm-up segment is for; see [`Series::warm_up`](crate::series::Series).
//!
//! # What one round contains
//!
//! | At | What happens |
//! |---|---|
//! | Every frame of the first three quarters of a cycle | A value on every channel the puppet maps, on a sine of its own phase |
//! | Three quarters of the way through a cycle | The source drops: the channel data stops and the scene raises `source_lost` |
//! | The start of each cycle | The scene raises `on_load`, which the generated workload's first animation carries a trigger for; and one animation is stopped and started again, round-robin |
//!
//! A cycle is [`CYCLE`] frames and a round is eight of them, so every
//! animation is restarted exactly once per round and the whole stimulus
//! repeats. The two events are raised from values held outside the loop,
//! because building a [`SceneEvent`] allocates and the loop asserts it
//! allocates nothing.
//!
//! # What is *not* in the stimulus, and why
//!
//! **A source connecting more than once.** `Runtime::connect_channel` is the
//! one call in this crate that resolves a name, and the soak asserts name
//! resolutions are zero on every frame. Connecting happens once, before the
//! first frame, which is where `docs/runtime.md` sanctions it; a reconnect
//! mid-stream is a real event, it legitimately resolves, and it belongs to
//! `CNT-4`'s window rather than here.
//!
//! **A second puppet, a replace, a save.** Each is an operation rather than a
//! frame, and the soak's subject is what a frame leaves behind.

use rigel_format::EndBehaviour;
use rigel_runtime::counted::{Cadence, Condition, Counted, Reading, Readings};
use rigel_runtime::render::{
    Extent, FrameCounters, Framing, PreparedPuppet, RenderStage, SurfaceTransform,
};
use rigel_runtime::{AnimationHandle, Counters, Runtime, SceneEvent};

use crate::counting;
use crate::series::{Expected, Extremes, Series};
use crate::support;

/// Frames in one second of stream, which is the rate
/// `docs/requirements/platform.md` states its budgets at and the rate
/// [`support::frame`] steps by.
pub const RATE: u64 = 60;

/// The stream length the requirement names, in seconds.
///
/// `docs/requirements/platform.md`: *The stream length it targets is four
/// hours — long enough to cover the tail of real streams, and past the point
/// where the leak above would appear.*
pub const SECONDS: u64 = 4 * 60 * 60;

/// Four hours of stream, in frames. Upward of eight hundred thousand, which is
/// the figure that document gives for exactly this arithmetic.
pub const FRAMES: u64 = SECONDS * RATE;

/// One cycle of the synthetic input, in frames.
///
/// Twelve seconds: the least common multiple of the lengths the generated
/// workload's looping animations carry, so a cycle contains a whole number of
/// loops of each. `rigel_workload`'s clip lengths are two, three, four and six
/// seconds.
pub const CYCLE: u64 = 12 * RATE;

/// One round of the stimulus, in frames — the period after which the whole
/// stream repeats.
///
/// Eight cycles, because the restart is round-robin over the eight animations
/// the reference workload declares. A round is ninety-six seconds.
pub const ROUND: u64 = CYCLE * 8;

/// How many segments the stream is cut into, the warm-up included.
///
/// Twenty-five: one warm-up and twenty-four measured, each nine and a half
/// minutes of stream. The number is a trade — a segment has to be long enough
/// to hold several rounds, and there have to be enough of them that a drift
/// too slow to show between two neighbours shows between the first and the
/// last.
pub const SEGMENTS: usize = 25;

/// Frames in one segment. A whole number of [`ROUND`]s, which
/// `the_segment_is_a_whole_number_of_stimulus_rounds` holds.
pub const SEGMENT: u64 = FRAMES / SEGMENTS as u64;

/// Everything about the length and the segmentation that is arithmetic over
/// the constants above, held by the compiler.
///
/// A test would be the weaker form: `.claude/rules/testing.md` puts *make the
/// wrong call impossible to write* above every rung that reports one, and all
/// of this is constant. A segment count that does not divide the stream, or a
/// segment that is not a whole number of stimulus rounds, stops the build.
///
/// **The division is not a tidiness rule.** [`crate::series`] compares each
/// segment against the first measured one with no tolerance at all, which is
/// only a comparison between like things if every segment saw the same
/// stimulus. A segment that cut a round in half would leave each one starting
/// at a different phase, and the soak would be reporting the phase difference
/// as accumulation — a failure that looks exactly like the one it is for.
const _: () = {
    assert!(
        SECONDS == 4 * 60 * 60,
        "docs/requirements/platform.md: the stream length it targets is four hours"
    );
    assert!(
        RATE == 60,
        "docs/requirements/platform.md states its budgets at sixty frames a second"
    );
    assert!(
        FRAMES > 800_000,
        "platform.md calls four hours at sixty frames a second 'upward of eight hundred \
         thousand frames'"
    );
    assert!(
        SEGMENTS >= 3,
        "one warm-up segment and at least two measured ones, or flatness is a comparison with \
         nothing to compare against"
    );
    assert!(
        FRAMES.is_multiple_of(SEGMENTS as u64) && SEGMENT * SEGMENTS as u64 == FRAMES,
        "the stream does not divide into whole segments"
    );
    assert!(
        ROUND.is_multiple_of(CYCLE),
        "a round is a whole number of cycles"
    );
    assert!(
        SEGMENT.is_multiple_of(ROUND),
        "a segment is not a whole number of stimulus rounds, so no two segments see the same \
         stream and comparing them with no tolerance is comparing two different things"
    );
};

/// The extent the soak records at.
///
/// Written out rather than defaulted, as gate 3's is and for the same reason:
/// there is no `Default` on `Framing` and there must not be (`CONV-9`).
/// *Estimated shaded pixels* is an area in the target's pixels, so the figures
/// are figures at this extent — which matters not at all to a comparison
/// within one run, and would matter a great deal to one against a file.
fn framing() -> Framing {
    Framing {
        to_surface: SurfaceTransform {
            linear: [[1.0, 0.0], [0.0, 1.0]],
            translation: [0.0, 0.0],
        },
        extent: Extent {
            width: 1920,
            height: 1080,
        },
    }
}

/// What one advance added to the runtime's cumulative counters.
///
/// Destructured with no `..`, so a counter added to `Counters` stops this
/// compiling until somebody has decided whether a frame's share of it belongs
/// in the soak — the same guard `tests/counters/measure.rs` keeps.
fn delta(before: Counters, after: Counters) -> Counters {
    let Counters {
        name_resolutions,
        influence_derivations,
        origin_derivations,
        points_outside_a_cage,
        joint_walks,
        joint_contributions,
        vertices_deformed,
        binding_evaluations,
    } = after;
    Counters {
        name_resolutions: name_resolutions - before.name_resolutions,
        influence_derivations: influence_derivations - before.influence_derivations,
        origin_derivations: origin_derivations - before.origin_derivations,
        points_outside_a_cage: points_outside_a_cage - before.points_outside_a_cage,
        joint_walks: joint_walks - before.joint_walks,
        joint_contributions: joint_contributions - before.joint_contributions,
        vertices_deformed: vertices_deformed - before.vertices_deformed,
        binding_evaluations: binding_evaluations - before.binding_evaluations,
    }
}

/// The per-frame quantities the soak watches, enumerated from the counted set.
///
/// **Everything per frame whose condition this binary establishes.** The soak
/// registers a `#[global_allocator]` and holds no backend, so the quantities
/// it leaves out are exactly the ones needing one — and leaving them in would
/// record a flat zero *because nothing was submitted*, which is the reading
/// `CNT-1` names as wrong and which would make two rows of this soak pass
/// vacuously forever.
///
/// `the_soak_watches_every_per_frame_quantity_whose_condition_it_establishes`
/// is what holds the rule, so a quantity added to the counted set is watched
/// or is excluded for that one stated reason.
pub fn watched() -> Vec<Counted> {
    Counted::ALL
        .iter()
        .copied()
        .filter(|quantity| {
            quantity.cadence() == Cadence::PerFrame
                && quantity.condition() != Condition::ABackendButNeverARealDevice
        })
        .collect()
}

/// What the soak found, beyond the series.
pub struct Soak {
    /// One per watched quantity, then resident bytes and the playing set.
    pub series: Vec<Series>,
    /// Per animation, the furthest its playhead ever reached, and the bound
    /// its own stored end behaviour puts on it.
    pub playheads: Vec<Playhead>,
    /// How many times a looping playhead was seen to wrap, over every
    /// animation and the whole stream.
    pub wraps: u64,
    /// Frames advanced. The soak's own evidence that it ran the length it
    /// claims.
    pub frames: u64,
}

/// One animation's playhead over the stream, against the bound its stored end
/// behaviour puts on it.
///
/// **This is where *wrapped, not accumulated* is asserted**
/// (`docs/concerns/performance.md`). A looping playhead that added elapsed
/// time instead of wrapping by its own length is past its bound within two
/// seconds of stream and climbs for four hours; a figure, not a flatness.
pub struct Playhead {
    /// The animation's stored identifier, which is how a finding names it —
    /// never a position, and never its name ([I3]).
    ///
    /// [I3]: ../../../../docs/invariants.md
    pub id: rigel_format::Id,
    pub end_behaviour: EndBehaviour,
    /// Whether it was ever playing at all. A playhead reads `None` when it is
    /// not, which is not a bound failure — and a stream where that is true of
    /// everything is refused by `the_soak_is_not_measuring_a_frozen_puppet`
    /// rather than passing here.
    pub ever_playing: bool,
    /// The furthest it reached, and the lowest.
    pub highest: f64,
    pub lowest: f64,
    /// What it may reach, **derived from the stored animation** rather than
    /// from the runtime: the last keyframe's time, plus the longest blend-out
    /// a release has to run through.
    pub bound: f64,
    /// Whether the bound is reachable or only approachable. A loop wraps
    /// *before* its length; a hold stops exactly at it.
    pub inclusive: bool,
}

impl Playhead {
    /// Whether this playhead stayed inside what its end behaviour allows.
    pub fn held(&self) -> bool {
        if !self.ever_playing {
            return true;
        }
        self.lowest >= 0.0
            && if self.inclusive {
                self.highest <= self.bound
            } else {
                self.highest < self.bound
            }
    }

    /// How the bound reads in a failure.
    pub fn allowed(&self) -> String {
        format!(
            "{} {}",
            if self.inclusive { "at most" } else { "below" },
            self.bound
        )
    }

    fn saw(&mut self, where_it_is: f64) {
        if self.ever_playing {
            self.highest = self.highest.max(where_it_is);
            self.lowest = self.lowest.min(where_it_is);
        } else {
            self.ever_playing = true;
            self.highest = where_it_is;
            self.lowest = where_it_is;
        }
    }
}

/// Advance the reference workload over four simulated hours and report what
/// the stream did.
///
/// **The reference workload and not the stress one.** The soak's subject is
/// elapsed time; scale is gate 3's and `CNT-8`'s, and both already measure the
/// stress puppet. Running it here would triple what the soak costs to assert
/// the same shape over the same code.
///
/// # Nothing in the loop allocates, including this function
///
/// Every container the loop writes into is sized before the first frame, and
/// the two scene events are built before it. The soak measures resident bytes
/// off the same thread-local counter the loop runs on, so a harness that grew
/// a map per segment would report its own growth as the runtime's — which is
/// what the first draft of this did, at five hundred and seventy-six bytes a
/// segment.
pub fn run() -> Soak {
    let (mut runtime, scratch) =
        support::workload(rigel_workload::Dimensions::reference(), "soak-reference");

    // A source connecting: every channel the puppet maps, resolved once,
    // before the measurement. Nothing after this resolves a name.
    let names: Vec<String> = runtime
        .puppet()
        .channel_mappings
        .iter()
        .flat_map(|mapping| mapping.channel.iter().cloned())
        .collect::<std::collections::BTreeSet<String>>()
        .into_iter()
        .collect();
    let channels: Vec<_> = names
        .iter()
        .filter_map(|name| runtime.connect_channel(name.as_str()))
        .collect();
    assert!(
        !channels.is_empty(),
        "the reference workload maps no channel this runtime resolved, so the stream carries \
         no input at all"
    );

    let animations: Vec<AnimationHandle> = runtime.animations();
    let mut playheads = playhead_bounds(&runtime, &animations);

    let prepared = PreparedPuppet::of(&runtime);
    let mut stage = RenderStage::new();
    stage.reserve_for(&prepared);
    for animation in &animations {
        runtime.play(*animation);
    }

    let watched = watched();
    let rows = watched.len() + 2;
    let resident_at = watched.len();
    let playing_at = watched.len() + 1;
    let mut segments: Vec<Vec<Extremes>> = vec![vec![Extremes::nothing_yet(); rows]; SEGMENTS];

    let on_load = SceneEvent {
        name: SceneEvent::ON_LOAD.to_owned(),
    };
    let source_lost = SceneEvent {
        name: SceneEvent::SOURCE_LOST.to_owned(),
    };
    let mut last_playhead = vec![0.0f64; animations.len()];
    let mut wraps = 0u64;

    let mut frames = 0u64;
    for segment in segments.iter_mut() {
        for _ in 0..SEGMENT {
            stimulate(
                &mut runtime,
                frames,
                &channels,
                &animations,
                &on_load,
                &source_lost,
            );

            let before = runtime.counters();
            // **The whole frame is inside the measurement, advance and
            // recording both.** Until 2026-12-06 only the advance was, which
            // left this series blind to exactly the defect the soak exists to
            // outgrow: a collection grown and dropped inside `record` on every
            // frame allocates and frees, so resident bytes never move and the
            // allocation figure never saw it — zero on all 864,000 frames, and
            // the soak green. `loop_1_recording_a_frame_allocates_nothing`
            // measures both halves and is what caught the shape, over `rigged`
            // for 200 frames rather than this workload for four hours.
            let allocated = counting::peak_bytes(|| {
                runtime.advance(support::frame());
                let mut recorder = stage
                    .begin_frame(framing())
                    .expect("a finite framing begins a frame");
                recorder.record(&prepared, runtime.pose().posed_tree());
            });
            let after = runtime.counters();
            let resident = counting::live_bytes();

            let readings = Readings {
                frame: FrameCounters::of(&stage.frame()),
                advance: delta(before, after),
                heap_allocations: allocated,
                ..Readings::default()
            };
            for (row, quantity) in watched.iter().copied().enumerate() {
                let value = match quantity.read(&readings) {
                    Reading::Counted(value) | Reading::MustBeZero(value) => value,
                    Reading::NoOperationYet { .. } => continue,
                };
                segment[row].saw(value as i64);
            }
            segment[resident_at].saw(resident);

            let mut playing = 0i64;
            for (at, animation) in animations.iter().copied().enumerate() {
                let Some(where_it_is) = runtime.playhead(animation) else {
                    last_playhead[at] = 0.0;
                    continue;
                };
                playing += 1;
                playheads[at].saw(where_it_is);
                if where_it_is < last_playhead[at] {
                    wraps += 1;
                }
                last_playhead[at] = where_it_is;
            }
            segment[playing_at].saw(playing);

            frames += 1;
        }
    }

    drop(scratch);

    let mut series = Vec::with_capacity(rows);
    for (row, quantity) in watched.iter().copied().enumerate() {
        // The expectation comes off `Counted::read`, not off a list here: a
        // quantity whose correct value is zero says so in the counted set, and
        // this is that answer applied rather than restated.
        let expected = match quantity.read(&Readings::default()) {
            Reading::MustBeZero(_) => Expected::ZeroOnEveryFrame,
            _ => Expected::FlatAndNotZero,
        };
        series.push(one(quantity.name(), expected, &segments, row));
    }
    series.push(one(
        "resident bytes",
        Expected::FlatAndNotZero,
        &segments,
        resident_at,
    ));
    series.push(one(
        "playing animations",
        Expected::FlatAndNotZero,
        &segments,
        playing_at,
    ));

    Soak {
        series,
        playheads,
        wraps,
        frames,
    }
}

/// One row of the collected segments, as a series with its warm-up split off.
fn one(name: &str, expected: Expected, segments: &[Vec<Extremes>], row: usize) -> Series {
    Series {
        name: String::from(name),
        expected,
        warm_up: segments[0][row],
        measured: segments[1..].iter().map(|segment| segment[row]).collect(),
    }
}

/// One frame's worth of synthetic input, periodic in [`ROUND`].
fn stimulate(
    runtime: &mut Runtime,
    frame: u64,
    channels: &[rigel_runtime::ChannelHandle],
    animations: &[AnimationHandle],
    on_load: &SceneEvent,
    source_lost: &SceneEvent,
) {
    let within = frame % CYCLE;
    let sending = CYCLE * 3 / 4;
    if within < sending {
        let phase = within as f64 / sending as f64;
        for (at, channel) in channels.iter().copied().enumerate() {
            // A channel of its own phase, so no two move together and the
            // parameters they feed sweep their ranges rather than one value.
            let offset = at as f64 / channels.len() as f64;
            let value = ((phase + offset) * std::f64::consts::TAU).sin();
            let _ = runtime.set_channel(channel, value);
        }
    } else if within == sending {
        // The source drops: the data stops, and the scene says so. Two acts,
        // deliberately separate (`docs/runtime.md`).
        runtime.lose_sources();
        runtime.raise(source_lost);
    }
    if within == 0 {
        runtime.raise(on_load);
        let cycle = frame / CYCLE;
        let which = (cycle % animations.len() as u64) as usize;
        // Stopped and started again, so that `play` does real work every
        // cycle rather than being a no-op on an animation already playing —
        // which is what a build accumulating state per start would need in
        // order to accumulate any.
        runtime.stop(animations[which]);
        runtime.play(animations[which]);
    }
}

/// What each animation's playhead may reach, read off the **stored** puppet.
///
/// Derived from the file rather than from the runtime, for the reason
/// `.claude/rules/testing.md` gives about a gate: an expectation taken from
/// the thing it is checking asserts nothing. The length is the last keyframe's
/// time across the animation's tracks, and a release runs on past it through
/// the longest blend-out any of its tracks declares — both of which the stored
/// animation carries.
fn playhead_bounds(runtime: &Runtime, animations: &[AnimationHandle]) -> Vec<Playhead> {
    animations
        .iter()
        .copied()
        .map(|handle| {
            let id = runtime.animation_id(handle);
            let stored = runtime
                .puppet()
                .animations
                .iter()
                .find(|animation| animation.id == id)
                .expect("every handle resolved from a stored animation");
            let length = stored
                .tracks
                .iter()
                .filter_map(|track| track.keyframes.last().map(|keyframe| keyframe.time))
                .fold(0.0f64, f64::max);
            let tail = stored
                .tracks
                .iter()
                .map(|track| track.blend_out_duration)
                .fold(0.0f64, f64::max);
            let (bound, inclusive) = match stored.end_behaviour {
                // Wrapped by its own length, so it reaches every value below
                // it and never the length itself.
                EndBehaviour::Loop => (length, false),
                // Clamped to the last keyframe, which it does reach.
                EndBehaviour::Hold => (length, true),
                // Runs on past the last keyframe for as long as the longest
                // blend-out, then stops there.
                EndBehaviour::Release => (length + tail, true),
                // Never starts, so its playhead never moves (`UNF-1`).
                EndBehaviour::Unfamiliar(_) => (0.0, true),
            };
            Playhead {
                id,
                end_behaviour: stored.end_behaviour.clone(),
                ever_playing: false,
                highest: 0.0,
                lowest: 0.0,
                bound,
                inclusive,
            }
        })
        .collect()
}
