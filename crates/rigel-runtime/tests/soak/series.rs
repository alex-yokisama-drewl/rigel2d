//! What the soak asserts, and the shape it asserts it over.
//!
//! Nothing here runs a runtime. [`stream`](crate::stream) advances one and
//! hands back the series this module judges, which is what lets the judgement
//! be tested in the ordinary suite over series nobody measured — a check that
//! cannot be seen to fail is a check nobody has tested
//! (`.claude/rules/testing.md`).
//!
//! # The shape, and why this one
//!
//! A soak that compares the last frame with the first asserts almost nothing.
//! It passes a sawtooth, it passes a ramp that happens to come back down, and
//! it passes an excursion in the third hour. The series here is therefore not
//! two frames but **one pair of extremes per segment of the stream**: the
//! highest and the lowest value that quantity reached anywhere in that
//! segment.
//!
//! The rule over them is **equality, with no tolerance at all**: every
//! measured segment's high and low equal the first measured segment's. That is
//! *flat*, which is what [platform.md] asks for, rather than *bounded*, which
//! is what a ceiling asks for and what gate 3 already checks.
//!
//! **Zero tolerance is affordable because the comparison is within one run.**
//! Every figure here is compared against another figure from the same process,
//! the same build and the same machine, so nothing in it depends on floating
//! point agreeing across platforms the way a committed ceiling does. What it
//! depends on instead is the stimulus being periodic and each segment holding
//! a whole number of its periods — [`stream`](crate::stream) owns that, and
//! `the_segment_is_a_whole_number_of_stimulus_rounds` holds it.
//!
//! # What each rule catches
//!
//! | Rule | Catches |
//! |---|---|
//! | Every segment's high equals the first's | A ramp, a sawtooth whose peaks climb, and a one-segment excursion. |
//! | Every segment's low equals the first's | The same downward — content that quietly stops being drawn, animations that stop and never restart. |
//! | A `MustBeZero` quantity is zero on every frame, warm-up included | A per-frame allocation or a name resolution that is *flat* and non-zero, which every rule above passes. |
//! | A `Counted` quantity is above zero | The vacuous pass: a build that draws nothing is perfectly flat. |
//!
//! [platform.md]: ../../../../docs/requirements/platform.md

#![allow(dead_code)]

use std::fmt::Write as _;

/// The highest and lowest a quantity reached inside one segment.
///
/// Signed, because resident bytes is a difference against where the measuring
/// thread started and a segment may legitimately sit below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extremes {
    pub low: i64,
    pub high: i64,
}

impl Extremes {
    /// The pair a segment starts from: nothing seen yet.
    pub fn nothing_yet() -> Extremes {
        Extremes {
            low: i64::MAX,
            high: i64::MIN,
        }
    }

    pub fn saw(&mut self, value: i64) {
        self.low = self.low.min(value);
        self.high = self.high.max(value);
    }

    /// Whether anything was ever recorded into this pair.
    ///
    /// A segment nothing was recorded into would compare equal to another
    /// empty one and pass, which is the vacuous shape
    /// [`findings`] refuses outright.
    pub fn is_empty(self) -> bool {
        self.low > self.high
    }
}

/// What a quantity must be true of across the stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expected {
    /// Flat across the measured segments, and **above zero**: a series that is
    /// flat at zero is a build that did none of the work, and it passes every
    /// flatness rule there is.
    FlatAndNotZero,
    /// Zero on every frame, the warm-up included. Flatness is the weaker claim
    /// here and would pass a build that allocated the same amount every frame
    /// forever.
    ZeroOnEveryFrame,
}

/// One quantity, measured segment by segment.
#[derive(Clone, Debug)]
pub struct Series {
    /// What to call it in a failure. A counted quantity's own
    /// `Counted::name`, or a phrase for the two series that are not counted
    /// quantities — resident bytes and the playing set.
    pub name: String,
    pub expected: Expected,
    /// The warm-up segment, which is **not** compared against anything.
    ///
    /// The stream starts from rest: physics has not reached its limit cycle,
    /// every animation's blend-in runs once, and the animations the stimulus
    /// does not restart have not yet reached their end behaviour. A series
    /// that included it would take its reference figures from the one segment
    /// that is not steady state, and the comparison would be against the
    /// transient rather than against the stream.
    pub warm_up: Extremes,
    /// The measured segments, in order. The first is what the rest are
    /// compared against.
    pub measured: Vec<Extremes>,
}

/// Every way the series departs from flat, one line each.
///
/// Returns the lines rather than asserting, so that the rule can be exercised
/// over series nobody measured — which is how it is known to fail.
///
/// A failure names the series, the segment, and both figures, because the
/// person reading it has to decide which hour of the stream to look at.
pub fn findings(series: &[Series]) -> Vec<String> {
    let mut found = Vec::new();
    if series.is_empty() {
        found.push(String::from(
            "the soak measured no series at all, which is a soak asserting nothing",
        ));
        return found;
    }
    for one in series {
        if one.measured.len() < 2 {
            found.push(format!(
                "{}: {} measured segment(s). Flatness is a comparison between segments and \
                 there is nothing here to compare",
                one.name,
                one.measured.len()
            ));
            continue;
        }
        if one.warm_up.is_empty() || one.measured.iter().copied().any(Extremes::is_empty) {
            found.push(format!(
                "{}: a segment recorded no value at all, so its comparison is between two \
                 empty pairs",
                one.name
            ));
            continue;
        }

        match one.expected {
            Expected::ZeroOnEveryFrame => {
                for (at, segment) in std::iter::once(&one.warm_up)
                    .chain(&one.measured)
                    .enumerate()
                {
                    if segment.low != 0 || segment.high != 0 {
                        found.push(format!(
                            "{}: segment {} reached {} and its correct value on every frame is \
                             zero. Flat is not the claim here — a build that did this every \
                             frame of the stream would be flat and wrong",
                            one.name,
                            label(at),
                            segment.high.max(segment.low.abs()),
                        ));
                        break;
                    }
                }
            }
            Expected::FlatAndNotZero => {
                let first = one.measured[0];
                if first.high <= 0 {
                    found.push(format!(
                        "{}: flat at {} across the whole stream. A quantity that is zero on \
                         every frame did none of the work the soak exists to watch, and it \
                         passes every flatness rule there is",
                        one.name, first.high
                    ));
                    continue;
                }
                for (at, segment) in one.measured.iter().enumerate().skip(1) {
                    if segment.high != first.high {
                        found.push(format!(
                            "{}: the highest value moved — {} in the first measured segment, \
                             {} in segment {}. Counters are flat across a stream's length or \
                             something is accumulating",
                            one.name,
                            first.high,
                            segment.high,
                            label(at + 1)
                        ));
                    }
                    if segment.low != first.low {
                        found.push(format!(
                            "{}: the lowest value moved — {} in the first measured segment, \
                             {} in segment {}",
                            one.name,
                            first.low,
                            segment.low,
                            label(at + 1)
                        ));
                    }
                }
            }
        }
    }
    found
}

/// A segment's position in the stream, counting the warm-up as segment 0.
fn label(at: usize) -> String {
    if at == 0 {
        String::from("0 (the warm-up)")
    } else {
        at.to_string()
    }
}

/// The findings, as the body of a failure message.
pub fn report(found: &[String]) -> String {
    let mut text = String::from("the stream is not flat:\n");
    for one in found {
        let _ = writeln!(text, "  {one}");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEGMENTS: usize = 6;

    fn flat(name: &str, low: i64, high: i64) -> Series {
        Series {
            name: String::from(name),
            expected: Expected::FlatAndNotZero,
            warm_up: Extremes { low, high },
            measured: vec![Extremes { low, high }; SEGMENTS],
        }
    }

    fn names(found: &[String]) -> String {
        found.join("\n")
    }

    #[test]
    fn a_flat_series_is_no_finding() {
        assert!(findings(&[flat("draw calls", 78, 78)]).is_empty());
    }

    /// A warm-up unlike every measured segment is **not** a finding: the
    /// stream starts from rest and the first segment is excluded for exactly
    /// that reason.
    #[test]
    fn a_warm_up_unlike_the_rest_is_not_a_finding() {
        let mut series = flat("playing animations", 6, 7);
        series.warm_up = Extremes { low: 0, high: 8 };
        assert!(findings(&[series]).is_empty());
    }

    /// The failure the soak exists for: a quantity that climbs.
    #[test]
    fn a_ramp_is_caught_and_named() {
        let mut series = flat("resident bytes", 101_603_018, 101_603_018);
        for (at, segment) in series.measured.iter_mut().enumerate() {
            segment.low += at as i64 * 4096;
            segment.high += at as i64 * 4096;
        }
        let found = findings(&[series]);
        assert!(!found.is_empty(), "a ramp passed");
        assert!(
            names(&found).contains("resident bytes"),
            "the finding does not name the series that moved: {}",
            names(&found)
        );
    }

    /// **The failure first-against-last misses.** Every segment but the
    /// middle ones matches, and the last frame is exactly the first.
    #[test]
    fn a_sawtooth_that_returns_is_caught() {
        let mut series = flat("estimated shaded pixels", 27_612_233, 28_906_845);
        series.measured[2].high += 11_000;
        series.measured[3].high += 11_000;
        let found = findings(&[series]);
        assert!(
            !found.is_empty(),
            "an excursion that returned to where it started passed"
        );
        assert!(names(&found).contains("segment 3"), "{}", names(&found));
    }

    /// A single segment's low dropping is a finding too. Flat is both
    /// directions: content that quietly stops being drawn is not flat.
    #[test]
    fn a_floor_that_drops_is_caught() {
        let mut series = flat("draw calls", 78, 78);
        series.measured[4].low = 60;
        let found = findings(&[series]);
        assert!(!found.is_empty(), "a dropping floor passed");
        assert!(names(&found).contains("lowest"), "{}", names(&found));
    }

    /// The vacuous pass: a build that drew nothing is perfectly flat.
    #[test]
    fn a_series_flat_at_zero_is_a_finding_rather_than_a_pass() {
        let found = findings(&[flat("draw calls", 0, 0)]);
        assert!(!found.is_empty(), "a series flat at zero passed");
        assert!(
            names(&found).contains("did none of the work"),
            "{}",
            names(&found)
        );
    }

    /// A quantity whose correct value is zero is held to zero and not to flat.
    #[test]
    fn a_flat_non_zero_must_be_zero_quantity_is_caught() {
        let series = Series {
            name: String::from("heap allocations"),
            expected: Expected::ZeroOnEveryFrame,
            warm_up: Extremes { low: 0, high: 0 },
            measured: vec![Extremes { low: 48, high: 48 }; SEGMENTS],
        };
        let found = findings(&[series]);
        assert!(!found.is_empty(), "a flat non-zero allocation passed");
        assert!(
            names(&found).contains("heap allocations"),
            "{}",
            names(&found)
        );
    }

    #[test]
    fn a_zero_quantity_at_zero_is_no_finding() {
        let series = Series {
            name: String::from("name resolutions"),
            expected: Expected::ZeroOnEveryFrame,
            warm_up: Extremes { low: 0, high: 0 },
            measured: vec![Extremes { low: 0, high: 0 }; SEGMENTS],
        };
        assert!(findings(&[series]).is_empty());
    }

    /// One segment is no comparison, and no series at all is no soak. Both
    /// are the shapes a refactor produces and neither may read as a pass.
    #[test]
    fn a_series_with_nothing_to_compare_is_a_finding() {
        let mut one = flat("draw calls", 78, 78);
        one.measured.truncate(1);
        assert!(!findings(&[one]).is_empty(), "one segment passed");
        assert!(!findings(&[]).is_empty(), "no series at all passed");
    }

    #[test]
    fn an_empty_segment_is_a_finding() {
        let mut one = flat("draw calls", 78, 78);
        one.measured[2] = Extremes::nothing_yet();
        let found = findings(&[one]);
        assert!(
            !found.is_empty(),
            "a segment nothing was recorded into passed"
        );
        assert!(
            names(&found).contains("no value at all"),
            "{}",
            names(&found)
        );
    }
}
