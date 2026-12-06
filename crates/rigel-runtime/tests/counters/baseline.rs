//! The committed baseline file: what a row means, how one is written, and how
//! one is read back.
//!
//! **One program is both the reader and the writer**, for the reason
//! `scripts/workloads-check.sh` carries `--record` instead of having a sibling
//! script: the two halves of a committed file have to agree about its format,
//! and one program is how they stay agreed.
//!
//! # Every quantity is in the file, and the ones with no figure say why
//!
//! The rows are enumerated from `Counted::ALL`, so a quantity added to the
//! counted set is in the file or the suite fails. A quantity that gets no
//! ceiling is an `absent` row carrying its reason — **not a quantity left
//! out**, because an absence that does not explain itself is
//! indistinguishable from one nobody got round to, which is the whole reason
//! the owner's ruling on state changes was recorded rather than acted on
//! silently.
//!
//! [`standing`] decides which a quantity gets, and it decides it from
//! `Counted::driver` and `Counted::read` rather than from a list kept here. A
//! quantity arrives with its answer already given.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use rigel_runtime::counted::{Arrangement, Counted, Driver, Reading, Readings};

use crate::measure::{Figures, WINDOW, Workload};

/// Where the committed file lives.
pub fn path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("counters")
        .join("baseline.txt")
}

/// Whether a quantity gets a committed ceiling, and if not, why not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// A figure per workload, measured, which CI fails above.
    Ceiling,
    /// No figure, and the reason — which is the row the file carries.
    NoCeiling(String),
}

/// What a quantity's standing is, **read off the counted set rather than
/// listed here**.
///
/// Three shapes of absence, each already stated in `counted.rs` at the variant
/// a reader meets it on. Nothing in this function is a judgement about a
/// particular quantity: it maps an answer the type already gives onto the row
/// the file carries, so a quantity added to the counted set is classified
/// before anybody writes a line of this file.
pub fn standing(quantity: Counted) -> Standing {
    // 1. Nothing performs the operation. There is no counter and no figure,
    //    and the row recording that is in the acceptance document.
    if let Reading::NoOperationYet { recorded_as } = quantity.read(&Readings::default()) {
        return Standing::NoCeiling(format!(
            "nothing performs the operation — recorded in \
             docs/requirements/platform-acceptance.md's Criteria not written as \
             \"{recorded_as}\""
        ));
    }
    match quantity.driver() {
        // 2. Zero on every frame. A ceiling is the weaker rule: it is a figure
        //    a stated reason may raise, and there is no reason that makes a
        //    non-zero correct. The named criterion asserts the zero outright.
        Driver::ZeroOnEveryFrame { asserted_by } => Standing::NoCeiling(format!(
            "its correct value on every frame is zero, asserted outright by {asserted_by} — \
             a non-zero figure is a defect rather than a regression, so a ceiling here would \
             be the weaker rule: a figure a stated reason may raise"
        )),
        // 3. Driven by the stream's own arrangement rather than by a row of
        //    the dimension table. The reason is per variant, exhaustively, so
        //    an arrangement added there arrives here without a wildcard arm to
        //    hide it.
        Driver::Arranged(arrangement) => Standing::NoCeiling(no_ceiling_because(arrangement)),
        Driver::Grows { .. } | Driver::PerOperation => Standing::Ceiling,
    }
}

/// Why an arrangement-driven quantity gets no ceiling.
///
/// Exhaustive and with no wildcard arm, which is what keeps this from becoming
/// a list that falls behind `counted.rs`. The reasons are the ones the
/// variants already carry; what is added here is the consequence for a
/// *committed figure*, which is this file's subject and not that module's.
fn no_ceiling_because(arrangement: Arrangement) -> String {
    match arrangement {
        // The owner's ruling, 2026-12-06. The property and the ruling are the
        // same sentence: a transition belongs to two adjacent draws rather
        // than to a row of the dimension table, so two puppets agreeing on
        // every row can disagree on the count.
        Arrangement::TransitionsNotTheNumberOfDraws => String::from(
            "deliberately absent, by the owner's ruling of 2026-12-06 — state changes are \
             counted in stream order, so a parameter-driven draw order (wanted, and open in \
             docs/requirements/puppet.md) makes the quantity pose-dependent, and a ceiling \
             over a pose-dependent quantity is a ceiling over the pose this baseline \
             captured. CNT-3 asserts the direction; nothing asserts a scale",
        ),
        Arrangement::ContentChangingNotFrameNumber => String::from(
            "what drives it is texture content changing, which is no row of the dimension \
             table — that table describes a puppet and this follows a stream — so there is \
             no workload figure a ceiling could be set from. It is the backend's quantity \
             besides, and this gate runs with no backend in the process at all",
        ),
    }
}

/// One line of the committed file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// `ceiling | <quantity> | <workload> | <figure>`
    Ceiling {
        quantity: Counted,
        workload: Workload,
        figure: u64,
    },
    /// `absent | <quantity> | <reason>`
    Absent { quantity: Counted, reason: String },
}

/// The committed file, parsed.
#[derive(Clone, Debug, Default)]
pub struct Baseline {
    /// Why the figures are what they are. Rewritten on every change that moves
    /// one, which `scripts/counter-baseline.sh` is what holds the file to.
    pub reason: String,
    /// When the figures were taken.
    pub recorded: String,
    /// The window the per-frame figures were taken over, read back off the
    /// file.
    ///
    /// **Written and never read until 2026-12-06**, which left the one line
    /// that says what every per-frame row *means* unchecked. A shorter window
    /// can only find a smaller maximum, so cutting it moves no row, demands no
    /// reason, passes the gate, and quietly drops the gate's coverage — worst
    /// on `estimated shaded pixels`, whose maximum on `reference` is its first
    /// frame. Held against [`crate::measure::WINDOW`] by the ordinary suite.
    pub window: usize,
    pub rows: Vec<Row>,
}

impl Baseline {
    /// The ceiling committed for one quantity on one workload, if any.
    pub fn ceiling(&self, quantity: Counted, workload: Workload) -> Option<u64> {
        self.rows.iter().find_map(|row| match row {
            Row::Ceiling {
                quantity: q,
                workload: w,
                figure,
            } if *q == quantity && *w == workload => Some(*figure),
            _ => None,
        })
    }

    /// The stated reason this quantity has no ceiling, if it is absent.
    pub fn absence(&self, quantity: Counted) -> Option<&str> {
        self.rows.iter().find_map(|row| match row {
            Row::Absent {
                quantity: q,
                reason,
            } if *q == quantity => Some(reason.as_str()),
            _ => None,
        })
    }
}

/// The header the file carries, which says what a row means.
///
/// Written out on every record, so the explanation cannot drift from the
/// format: there is one place the file's prose lives and it is beside the code
/// that writes the rows.
fn header(reason: &str, recorded: &str) -> String {
    let mut out = String::new();
    let lines = [
        "The committed counter ceilings. Gate 3 is what reads them.",
        "",
        "Written and read by crates/rigel-runtime/tests/counters, through",
        "scripts/counter-baseline.sh. Do not edit by hand: a figure edited to match a",
        "changed runtime records nothing, and the script will refuse a change that",
        "moves a figure without moving the reason below.",
        "",
        "  scripts/counter-baseline.sh                   check every counter against its row",
        "  scripts/counter-baseline.sh --record REASON   re-measure and rewrite, with a reason",
        "",
        "WHAT A ROW SAYS",
        "",
        "  ceiling | <quantity> | <workload> | <figure>",
        "",
        "The largest figure that quantity reached, measured. CI fails on any counter",
        "above it. A per-frame quantity's figure is its maximum over a fixed window of",
        "frames; a per-operation quantity's is what one load or one ordinary save of",
        "that workload returned.",
        "",
        "  absent | <quantity> | <why there is no ceiling>",
        "",
        "Every counted quantity is in this file. One with no figure carries the reason",
        "instead of being left out, because an absence that does not explain itself is",
        "indistinguishable from one nobody got round to. The reasons are generated from",
        "the counted set, not written here, and a test fails if one is edited.",
        "",
        "THERE IS DELIBERATELY NO MARGIN",
        "",
        "Each figure is the measurement, exactly. A baseline is a tripwire and not a",
        "budget: any increase stops and asks a person to say why, which is the mechanism",
        "docs/requirements/platform.md states. Margin added here would be a number with",
        "no basis, and a real regression would hide beneath it.",
        "",
        "PROVISIONAL, AND WHY",
        "",
        "docs/requirements/platform.md: the first baselines are set from a development",
        "machine and are provisional, because no reference machine is available. What a",
        "sitting on real hardware buys is not these figures but the relationship between",
        "a counter and milliseconds — which is what stops the ceilings being arbitrary.",
        "Until then these rows catch a change in work done and say nothing about time.",
    ];
    for line in lines {
        if line.is_empty() {
            out.push_str("#\n");
        } else {
            let _ = writeln!(out, "# {line}");
        }
    }
    let _ = writeln!(out, "#");
    let _ = writeln!(out, "# recorded: {recorded}");
    let _ = writeln!(out, "# window: {WINDOW} frames");
    let _ = writeln!(out, "# reason: {reason}");
    let _ = writeln!(out, "#");
    out
}

/// The whole file, as text, from one measurement per workload.
pub fn render(measured: &BTreeMap<Workload, Figures>, reason: &str, recorded: &str) -> String {
    assert!(
        !reason.trim().is_empty(),
        "a baseline is recorded with a reason or not at all"
    );
    assert!(
        !reason.contains('\n'),
        "the reason is one line, because the file is read line by line"
    );

    let mut out = header(reason.trim(), recorded.trim());
    let width = Counted::ALL
        .iter()
        .map(|q| q.name().len())
        .max()
        .unwrap_or_default();

    for quantity in Counted::ALL.iter().copied() {
        match standing(quantity) {
            Standing::Ceiling => {
                for workload in Workload::ALL.iter().copied() {
                    let figure = measured
                        .get(&workload)
                        .and_then(|figures| figures.get(&quantity))
                        .unwrap_or_else(|| {
                            panic!(
                                "{} was not measured on {}, and it is a quantity this file \
                                 commits a ceiling for",
                                quantity.name(),
                                workload.name()
                            )
                        });
                    let _ = writeln!(
                        out,
                        "ceiling | {:width$} | {:9} | {figure}",
                        quantity.name(),
                        workload.name()
                    );
                }
            }
            Standing::NoCeiling(reason) => {
                assert!(
                    !reason.contains('|'),
                    "{}'s reason carries the field separator",
                    quantity.name()
                );
                let _ = writeln!(out, "absent  | {:width$} | {reason}", quantity.name());
            }
        }
    }
    out
}

/// The committed file, read back.
///
/// Every failure here names the line, because a malformed baseline is a file
/// nobody can tell from a baseline covering fewer quantities than it looks to.
pub fn parse(text: &str) -> Result<Baseline, String> {
    let mut out = Baseline::default();
    for (number, line) in text.lines().enumerate() {
        let number = number + 1;
        let line = line.trim_end();
        if let Some(rest) = line.strip_prefix("# reason:") {
            out.reason = rest.trim().to_owned();
            continue;
        }
        if let Some(rest) = line.strip_prefix("# recorded:") {
            out.recorded = rest.trim().to_owned();
            continue;
        }
        if let Some(rest) = line.strip_prefix("# window:") {
            out.window = rest
                .trim()
                .trim_end_matches(" frames")
                .parse()
                .unwrap_or_else(|_| panic!("line {number}: '{rest}' is not a frame count"));
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.splitn(4, '|').map(str::trim).collect();
        match fields.as_slice() {
            ["ceiling", quantity, workload, figure] => out.rows.push(Row::Ceiling {
                quantity: quantity_named(quantity).ok_or_else(|| {
                    format!("line {number}: no counted quantity is named {quantity:?}")
                })?,
                workload: workload_named(workload)
                    .ok_or_else(|| format!("line {number}: no workload is named {workload:?}"))?,
                figure: figure
                    .parse()
                    .map_err(|_| format!("line {number}: {figure:?} is not a figure"))?,
            }),
            ["absent", quantity, reason] => out.rows.push(Row::Absent {
                quantity: quantity_named(quantity).ok_or_else(|| {
                    format!("line {number}: no counted quantity is named {quantity:?}")
                })?,
                reason: (*reason).to_owned(),
            }),
            _ => return Err(format!("line {number}: not a row of this file: {line}")),
        }
    }
    Ok(out)
}

/// The quantity the table calls this, if any.
fn quantity_named(name: &str) -> Option<Counted> {
    Counted::ALL.iter().copied().find(|q| q.name() == name)
}

/// The workload of this name, if any.
fn workload_named(name: &str) -> Option<Workload> {
    Workload::ALL.iter().copied().find(|w| w.name() == name)
}
