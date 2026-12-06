//! The soak: counters and resident bytes **flat** over four hours of stream.
//!
//! `docs/requirements/platform.md`: *A soak run at accelerated time, headless,
//! with synthetic input, shows counters and resident bytes flat over a
//! stream's length. This is what catches the leak that only matters after
//! three hours, which is exactly when it is most expensive to discover.*
//!
//! # What this catches that nothing else does
//!
//! Every other check in this repository reads a moment. Gate 3 reads the worst
//! of a hundred and twenty frames; `CNT-5` reads one frame's allocations;
//! `WARM-1` reads the frames after the first. All three are satisfied by a
//! build that is perfect at every moment and wrong over hours:
//!
//! | The failure | What it looks like at any one moment |
//! |---|---|
//! | A looping playhead accumulated rather than wrapped | Correct, until the float stops having the precision — hours in |
//! | Held animations accumulating with nothing stopping them | One more playing animation than last frame |
//! | Resident bytes growing | A few bytes, against a hundred megabytes resident |
//!
//! # Flat, not bounded
//!
//! The assertion is equality between segments of the stream and not a ceiling
//! over them, and the reason is in [`series`]: a ceiling passes a sawtooth and
//! passes a ramp that stays under it, and both are accumulation. Gate 3 is
//! where a ceiling lives; this is where the shape does.
//!
//! # Its own job, ignored by default
//!
//! `docs/testing.md`: the soak *is marked ignored by default and run on its
//! own schedule — nightly, and before a release.* At sixty frames a second
//! four hours is 864,000 advances, which is about a minute of real time in a
//! release build and twenty in a debug one — so `scripts/soak.sh` builds it
//! release, and `cargo test --workspace` pays for compiling it and nothing
//! else.
//!
//! **What stays in the ordinary suite** is everything that needs no
//! measurement: that the flatness rule can be seen to fail, that the stated
//! length is the length the requirement names, that a segment holds a whole
//! number of stimulus rounds, and that every per-frame quantity the counted
//! set carries is watched or excluded for the one reason that excludes any.
//!
//! # This file exists so cargo runs the directory
//!
//! Cargo auto-discovers `tests/*.rs` and `tests/<dir>/main.rs` and nothing
//! else. A `tests/soak/` holding only modules is **silently skipped**, and a
//! test directory nothing runs is worse than no test directory
//! (`docs/testing.md`).

use rigel_runtime::counted::{Cadence, Condition, Counted};

mod series;
mod stream;

/// Scaffolding, shared with the acceptance suite rather than copied — the same
/// route `tests/counters/` reaches it by, and for the same reason.
#[path = "../acceptance/support.rs"]
mod support;

/// The counting allocator, shared with `rigel-format`'s acceptance suite.
///
/// Included rather than copied. A `#[global_allocator]` is a property of a
/// **binary**, and `docs/requirements/platform.md` is explicit that *the
/// runtime must not know one exists* — so the file is written to be registered
/// by each binary that wants one, and this is one of them. The soak needs it
/// for both halves of its subject: `heap_allocations` per frame, and
/// `live_bytes` for the resident figure that is the whole point.
#[path = "../../../rigel-format/tests/shared/counting_allocator.rs"]
mod counting;

#[global_allocator]
static ALLOCATOR: counting::Counting = counting::Counting;

/// The frames the soak advances are the seconds the requirement states.
///
/// **The arithmetic that does not need a runtime is the compiler's**, in
/// [`stream`]'s own `const` block: four hours in seconds, the rate, the frame
/// count, and a segment being a whole number of stimulus rounds are all
/// constants, and `.claude/rules/testing.md` ranks a thing that will not build
/// above a thing that fails a test. A segment count that did not divide stops
/// the build rather than failing here.
///
/// What is left for a test is the one join the compiler cannot see: that the
/// timestep [`support::frame`] actually steps by is the rate those constants
/// were derived from. The two are written down in different crates, and a
/// soak that advanced 864,000 frames of a thirtieth of a second each would be
/// eight hours of stream calling itself four.
#[test]
fn the_stream_advances_the_length_it_claims() {
    let stepped = support::frame().as_seconds() * stream::FRAMES as f64;
    assert!(
        (stepped - stream::SECONDS as f64).abs() < 1.0,
        "the soak advances {} frames at {} seconds each, which is {stepped} seconds of stream \
         and not the {} it claims",
        stream::FRAMES,
        support::frame().as_seconds(),
        stream::SECONDS
    );
}

/// Every per-frame quantity is watched, or is left out for the one reason that
/// leaves any out.
///
/// **The defence against the soak quietly covering one row fewer than it looks
/// to.** It is gate 3's
/// `every_ceiling_is_read_under_a_condition_this_gate_establishes` asked the
/// other way round: that gate refuses a ceiling it cannot observe, and this
/// refuses an *omission* it has no reason for. The soak holds no backend, so a
/// backend quantity would read a flat zero *because nothing was submitted* —
/// the reading `CNT-1` names as wrong, and a row that would pass forever. It
/// does register a global allocator, so the allocator's quantities are watched
/// rather than excused.
#[test]
fn the_soak_watches_every_per_frame_quantity_whose_condition_it_establishes() {
    let watched = stream::watched();
    for quantity in Counted::ALL.iter().copied() {
        if quantity.cadence() != Cadence::PerFrame {
            continue;
        }
        let present = watched.contains(&quantity);
        match quantity.condition() {
            Condition::ABackendButNeverARealDevice => assert!(
                !present,
                "{} needs a backend in the process and the soak holds none, so its series \
                 would be a flat zero meaning nothing was submitted",
                quantity.name()
            ),
            Condition::NoBackendAtAll | Condition::TheTestBinarysGlobalAllocator => assert!(
                present,
                "{} is counted per frame under a condition this soak establishes and is not \
                 watched — add it to stream::watched, or give the exclusion a reason here",
                quantity.name()
            ),
        }
    }
    assert!(
        watched.len() >= 6,
        "the soak watches {} quantities, which is fewer than the counted set has ever carried \
         per frame",
        watched.len()
    );
}

/// **The soak.** Four simulated hours, and every series flat across it.
///
/// Four claims, in the order a failure is easiest to read in:
///
/// 1. the stream ran its stated length;
/// 2. it was not measuring a frozen puppet — animations looped, and they
///    looped as often as four hours of their own lengths says they should;
/// 3. every looping playhead stayed inside its own length, which is *wrapped,
///    not accumulated*;
/// 4. every series is flat.
///
/// **The bound is checked before the wrap count**, although the wrap count is
/// the cheaper claim: a playhead that accumulates also stops wrapping, so both
/// fire together and the bound is the one that names the defect rather than
/// its symptom.
///
/// **Wrong build:** anything that keeps something. A playhead that adds
/// elapsed time instead of wrapping; playback state allocated per start and
/// never released; a held animation that nothing stops; a buffer that grows
/// with the frame number. Each passes gate 3, `CNT-5` and `WARM-1`, because
/// each is correct at every single moment.
#[test]
#[ignore = "the soak: four simulated hours over the reference workload; run by scripts/soak.sh"]
fn the_stream_leaves_every_series_flat_over_four_simulated_hours() {
    let soak = stream::run();

    assert_eq!(
        soak.frames,
        stream::FRAMES,
        "the soak advanced {} frames and claims {}",
        soak.frames,
        stream::FRAMES
    );

    // Wrapped, not accumulated. docs/concerns/performance.md.
    let mut past: Vec<String> = Vec::new();
    for playhead in &soak.playheads {
        if !playhead.held() {
            past.push(format!(
                "animation {:?} ({:?}): its playhead reached {} and its end behaviour allows {}",
                playhead.id,
                playhead.end_behaviour,
                playhead.highest,
                playhead.allowed()
            ));
        }
    }
    assert!(
        past.is_empty(),
        "a playhead ran past what its end behaviour allows, which is a playhead accumulating \
         elapsed time rather than being wrapped by its own length:\n  {}",
        past.join("\n  ")
    );

    // Not a frozen puppet. Four hours of a six-second loop is 2,400 wraps of
    // the longest one alone, and the figure is derived from the stream's
    // length and the animations' own lengths rather than from what the run
    // produced.
    let longest = soak
        .playheads
        .iter()
        .map(|playhead| playhead.bound)
        .fold(0.0f64, f64::max);
    let least = (stream::SECONDS as f64 / longest) as u64;
    assert!(
        soak.wraps >= least,
        "the playheads wrapped {} times over four hours, and the longest animation is {longest} \
         seconds, so a stream that was actually playing would have wrapped at least {least} \
         times. A soak over a puppet that is not moving is flat for the wrong reason",
        soak.wraps
    );

    let found = series::findings(&soak.series);
    assert!(
        found.is_empty(),
        "{}\nEvery figure above is compared against the first measured segment of this same \
         run, so a difference is accumulation and not noise. The stream is {} frames in {} \
         segments of {}, over the reference workload.",
        series::report(&found),
        stream::FRAMES,
        stream::SEGMENTS,
        stream::SEGMENT
    );

    // What the stream actually produced, for the log of a run that passed.
    //
    // **Not an assertion and deliberately not one.** The figures a soak is
    // read for are the ones it compares against itself; an absolute figure
    // here would be a second baseline beside gate 3's, measured over a
    // different window under a different stimulus, and the two would be
    // compared by somebody who did not know that. It is printed because a
    // nightly job that says only *ok* tells the next person nothing about
    // what four hours of this puppet costs — and because these are the
    // figures that say whether an animation-driven workload reaches higher
    // than the physics-only window gate 3's ceilings were taken over.
    println!(
        "soak: {} frames in {} segments of {}, reference workload, animations playing",
        stream::FRAMES,
        stream::SEGMENTS,
        stream::SEGMENT
    );
    for one in &soak.series {
        let steady = one.measured[0];
        println!("  {:28} {} … {}", one.name, steady.low, steady.high);
    }
    println!("  {:28} {}", "playhead wraps", soak.wraps);
}
