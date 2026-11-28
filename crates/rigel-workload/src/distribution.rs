//! Keyframes per track, drawn from the measured corpus distribution.
//!
//! **The median is not the shape.** `docs/requirements/platform.md` states the
//! reference figure as 3 and says in the row itself that a generator emitting a
//! flat 3 produces about half the keyframe data a real animation holds. The
//! distribution behind that figure is in
//! `docs/research/2026-11-28-animation-dimensions.md` under *The distribution
//! is the finding*, and is committed below.
//!
//! The histogram is bucketed as the research file publishes it. Within a bucket
//! the generator draws uniformly, which is an assumption the research does not
//! settle: it records bucket totals, not the shape inside one. The consequence
//! is visible — uniform-within-bucket gives a mean of about 4.98 against the
//! measured 4.70, roughly six per cent high — and it does not reach the output,
//! because the draw is repaired to the declared keyframes-per-animation total
//! afterwards. The histogram is here for its **shape**: a floor carrying most
//! of the tracks and a thin tail carrying the data.

use crate::rng::Rng;

/// The fewest keyframes a track in this corpus carries. A two-keyframe track is
/// a curve that holds one value and moves to another, and it is the single
/// commonest track there is.
pub const LEAST_KEYFRAMES: usize = 2;

/// Keyframes per track over every track in the Cubism corpus, 2026-11-28.
///
/// Each row is `(low, high, tracks)` — the bucket as the research file prints
/// it, and how many tracks fell in it. The topmost row is one track, Ren's
/// `ParamNoise`, at 67.
const HISTOGRAM: &[(usize, usize, u64)] = &[
    (2, 2, 1519),
    (3, 3, 1459),
    (4, 5, 520),
    (6, 9, 900),
    (10, 19, 417),
    (20, 39, 56),
    (40, 67, 1),
];

/// One draw from [`HISTOGRAM`]: a bucket by weight, then uniformly inside it.
fn draw(rng: &mut Rng) -> usize {
    let total: u64 = HISTOGRAM.iter().map(|(_, _, weight)| weight).sum();
    let mut pick = rng.below(total);
    for (low, high, weight) in HISTOGRAM {
        if pick < *weight {
            return rng.between(*low as u64, *high as u64) as usize;
        }
        pick -= weight;
    }
    HISTOGRAM[0].0
}

/// Keyframes for each of `tracks` tracks, summing to exactly `total`, with the
/// longest track carrying exactly `peak` and — where one is declared — the
/// median sitting exactly on `median`.
///
/// # Why a draw alone will not do
///
/// The histogram's own median is 3 and its mean near 5. An animation's declared
/// keyframes-per-animation total fixes a mean of its own, which the histogram
/// will not hit by itself: at the corpus's own figures the draw lands about a
/// tenth low. Scaling the draw would fix the mean and move the median, and the
/// median is the figure `platform.md` states for this row — so neither end can
/// be left to the draw.
///
/// # How all three are met at once
///
/// The three are independent: a median is a position, a total is a sum, and a
/// peak is one element. So the draw is sorted and each is pinned in a place the
/// others do not reach.
///
/// 1. draw one count per track from the histogram, and sort;
/// 2. clamp the lower half to at most the median and the upper half to at
///    least it, and set the middle element — or, for an even track count, both
///    middle elements — to it exactly. That **is** the median, by definition;
/// 3. set the largest to `peak`;
/// 4. settle the sum over the slots strictly between the median and the peak,
///    bounded by both, so neither moves.
///
/// Step four can run out of room on a declaration whose total is far from what
/// the shape wants. Rather than refuse a workload for the sake of a statistic,
/// the remainder then goes over every track and the median moves —
/// [`Drawn::median`] is what makes that visible rather than silent.
pub fn keyframes_per_track(
    rng: &mut Rng,
    tracks: usize,
    total: usize,
    peak: usize,
    median: Option<usize>,
) -> Drawn {
    assert!(tracks > 0, "an animation with no tracks draws nothing");
    let drawn: Vec<usize> = (0..tracks)
        .map(|_| draw(rng).clamp(LEAST_KEYFRAMES, peak))
        .collect();

    // Sorted, because every pin below is a statement about a position in the
    // sorted order. Which track ends up with which count does not matter —
    // tracks are interchangeable here — so the counts are handed back in rank
    // order at the end, which keeps the draw's own ordering visible.
    let mut rank: Vec<usize> = (0..tracks).collect();
    rank.sort_by_key(|index| (drawn[*index], *index));
    let mut sorted: Vec<usize> = rank.iter().map(|index| drawn[*index]).collect();

    let middle = tracks / 2;
    let (low_middle, high_middle) = if tracks.is_multiple_of(2) && tracks > 1 {
        (middle - 1, middle)
    } else {
        (middle, middle)
    };

    if let Some(median) = median {
        let median = median.clamp(LEAST_KEYFRAMES, peak);
        for count in sorted.iter_mut().take(low_middle) {
            *count = (*count).min(median);
        }
        for count in sorted.iter_mut().skip(high_middle + 1) {
            *count = (*count).max(median);
        }
        sorted[low_middle] = median;
        sorted[high_middle] = median;
    }
    sorted[tracks - 1] = peak;

    // The slots the remainder may use: above the median, below the peak.
    let settleable: Vec<usize> = (high_middle + 1..tracks.saturating_sub(1)).collect();
    let floor = median.unwrap_or(LEAST_KEYFRAMES).max(LEAST_KEYFRAMES);
    let mut sum: usize = sorted.iter().sum();
    settle(&mut sorted, &mut sum, total, &settleable, floor, peak);

    // Not enough room between the two pins. Everything takes a share, and the
    // median moves; `Drawn::median` reports where it landed.
    if sum != total {
        let every: Vec<usize> = (0..tracks).collect();
        settle(&mut sorted, &mut sum, total, &every, LEAST_KEYFRAMES, peak);
    }
    assert_eq!(
        sum, total,
        "the declared total is inside the reachable range, which Dimensions::problems checks"
    );

    let mut counts = vec![0usize; tracks];
    for (slot, index) in rank.iter().enumerate() {
        counts[*index] = sorted[slot];
    }
    let median = median_of(&counts);
    Drawn { counts, median }
}

/// Move `sum` toward `total` one keyframe at a time over `slots`, keeping every
/// one of them between `floor` and `ceiling`. Stops when it stalls.
fn settle(
    counts: &mut [usize],
    sum: &mut usize,
    total: usize,
    slots: &[usize],
    floor: usize,
    ceiling: usize,
) {
    let mut stalled = false;
    while *sum != total && !stalled {
        stalled = true;
        for slot in slots {
            if *sum == total {
                break;
            }
            if *sum < total && counts[*slot] < ceiling {
                counts[*slot] += 1;
                *sum += 1;
                stalled = false;
            } else if *sum > total && counts[*slot] > floor {
                counts[*slot] -= 1;
                *sum -= 1;
                stalled = false;
            }
        }
    }
}

/// What a draw came to.
pub struct Drawn {
    /// Keyframes for each track, in track order.
    pub counts: Vec<usize>,
    /// The median of [`Drawn::counts`]. **Reported even when it was declared**,
    /// because the settle above can be forced off it by a total the shape
    /// cannot otherwise reach. It is what `platform.md`'s *Keyframes per track*
    /// row states for the reference workload, and a caller asserting that row
    /// reads it from here rather than from the declaration.
    pub median: f64,
}

fn median_of(counts: &[usize]) -> f64 {
    let mut sorted: Vec<usize> = counts.to_vec();
    sorted.sort_unstable();
    let middle = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[middle - 1] + sorted[middle]) as f64 / 2.0
    } else {
        sorted[middle] as f64
    }
}
