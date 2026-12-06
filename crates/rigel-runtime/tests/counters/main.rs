//! Gate 3: every counter against its committed baseline.
//!
//! `docs/stack.md`'s gate 3 — *the per-frame counters against their committed
//! baseline, on the reference and stress puppets* — and
//! `docs/requirements/platform.md`'s *Each counter has a ceiling in a
//! committed baseline file. CI fails on any counter above its baseline unless
//! the baseline changes in the same commit with a stated reason. This is the
//! primary gate, and it is exact.*
//!
//! # What this directory is, and what it is not
//!
//! Not acceptance tests. `CNT-1` through `CNT-8` are in
//! `tests/acceptance/render.rs`, written blind from the criteria, and they
//! assert what a counter *means*: that it is reported, that it is exact, that
//! it moves with its own dimension and not with another, that growth from
//! `reference` to `stress` is no worse than linear. **Not one of them asserts
//! an absolute figure**, which is deliberate — a criterion that carried one
//! would be a criterion nobody could re-measure.
//!
//! This is where the absolute figures live, and the one claim here is a
//! comparison against a committed file.
//!
//! # A tripwire, not a budget
//!
//! The figures have **no margin**: each is the measurement, exactly, and three
//! of them sit at or within half a per cent of what `CNT-8` allows
//! (`docs/requirements/platform.md`, *Cost grows no worse than linearly*). That
//! is the intended shape. The mechanism the requirement states is *CI fails on
//! any counter above its baseline unless the baseline changes in the same
//! commit with a stated reason* — which is designed for exactly zero headroom:
//! any increase stops and asks a person to say why. Margin would be a number
//! with no basis, and a real regression would hide beneath it.
//!
//! # Its own job, and ignored by default
//!
//! The two tests that measure are `#[ignore]`d, so `cargo test --workspace`
//! does not pay for two generated workloads, and so a counter above its
//! ceiling fails **gate 3 and nothing else** — a gate whose failure is
//! indistinguishable from the suite's is a gate nobody can read.
//! `docs/testing.md` is where that is stated: *the counter gate runs as its own
//! job*. `scripts/counter-baseline.sh` is what runs them, by name.
//!
//! What stays in the ordinary suite is everything that needs no measurement:
//! that the file carries every counted quantity, that every ceiling is read
//! under a condition this gate actually establishes, and that the file's own
//! reader and writer agree. A quantity added to the counted set therefore
//! fails gate 2 as well, which is where somebody will be looking.
//!
//! # This file exists so cargo runs the directory
//!
//! Cargo auto-discovers `tests/*.rs` and `tests/<dir>/main.rs` and nothing
//! else. A `tests/counters/` holding only modules is **silently skipped**, and
//! a test directory nothing runs is worse than no test directory
//! (`docs/testing.md`).

use std::collections::BTreeMap;
use std::fs;

use rigel_runtime::counted::{Condition, Counted};

mod baseline;
mod measure;

/// Scaffolding, shared with the acceptance suite rather than copied.
///
/// `support::workload_file` and `support::frame` are what a generated workload
/// is reached through, and a second copy would be a second thing to keep in
/// step — the reason the counting allocator is included rather than copied
/// one directory over.
#[path = "../acceptance/support.rs"]
mod support;

use baseline::{Baseline, Row, Standing};
use measure::{Figures, Workload};

/// The committed file, read.
fn committed() -> Baseline {
    let path = baseline::path();
    let text = fs::read_to_string(&path).unwrap_or_else(|problem| {
        panic!(
            "{} is not readable: {problem}. Gate 3 has no subject without it — record one \
             with scripts/counter-baseline.sh --record \"<reason>\"",
            path.display()
        )
    });
    baseline::parse(&text).unwrap_or_else(|problem| panic!("{}: {problem}", path.display()))
}

/// Every counted quantity is in the file, with a figure or with a reason.
///
/// **The check that makes the file an enumeration rather than a list.** A
/// quantity added to `Counted` arrives here with its standing already decided
/// by `Counted::driver`, so what this holds is that the file was re-recorded
/// after it was added — and the failure names the quantity rather than leaving
/// the gate quietly covering one row fewer than it looks to.
#[test]
fn the_baseline_carries_every_counted_quantity() {
    let committed = committed();
    // The window is part of every per-frame figure, and until 2026-12-06 the
    // file stated it and nothing read it back. A shorter one finds a smaller
    // maximum, so cutting it moves no row, demands no reason under gate 3's
    // second rule, and silently shrinks what the first rule covers.
    assert_eq!(
        committed.window,
        measure::WINDOW,
        "the committed baseline was taken over {} frames and the measurement now \
         uses {} — the figures mean different things, so re-record with a reason",
        committed.window,
        measure::WINDOW,
    );
    for quantity in Counted::ALL.iter().copied() {
        match baseline::standing(quantity) {
            Standing::Ceiling => {
                for workload in Workload::ALL.iter().copied() {
                    assert!(
                        committed.ceiling(quantity, workload).is_some(),
                        "{} has no committed ceiling on {} — re-record the baseline",
                        quantity.name(),
                        workload.name()
                    );
                }
                assert!(
                    committed.absence(quantity).is_none(),
                    "{} carries both a ceiling and an absence",
                    quantity.name()
                );
            }
            Standing::NoCeiling(reason) => {
                let stated = committed.absence(quantity).unwrap_or_else(|| {
                    panic!(
                        "{} has no ceiling and the file does not say why — an absence that \
                         does not explain itself is indistinguishable from one nobody got \
                         round to",
                        quantity.name()
                    )
                });
                assert_eq!(
                    stated,
                    reason,
                    "{}'s stated reason is not the one the counted set gives. The reasons are \
                     generated; edit the counted set or this suite, not the file",
                    quantity.name()
                );
                for workload in Workload::ALL.iter().copied() {
                    assert!(
                        committed.ceiling(quantity, workload).is_none(),
                        "{} is absent and carries a ceiling on {}",
                        quantity.name(),
                        workload.name()
                    );
                }
            }
        }
    }
}

/// The file names no quantity the counted set does not, and repeats none.
#[test]
fn the_baseline_carries_nothing_twice_and_nothing_extra() {
    let committed = committed();
    let mut seen: Vec<(Counted, Option<Workload>)> = Vec::new();
    for row in &committed.rows {
        let key = match row {
            Row::Ceiling {
                quantity, workload, ..
            } => (*quantity, Some(*workload)),
            Row::Absent { quantity, .. } => (*quantity, None),
        };
        assert!(
            !seen.contains(&key),
            "{} appears twice for the same workload",
            key.0.name()
        );
        seen.push(key);
    }
    assert!(
        !committed.reason.is_empty(),
        "the baseline carries no reason line, so nothing records why these figures are these \
         figures"
    );
    assert!(
        !committed.recorded.is_empty(),
        "the baseline does not say when it was recorded, and it is provisional until a \
         reference machine exists"
    );
}

/// Every committed ceiling is a figure this gate can actually observe.
///
/// **The defence against a ceiling of zero that means nothing was submitted.**
/// Gate 3 runs with no backend in the process and no global allocator, so a
/// quantity needing either would read its figure off a default `Readings` —
/// which is the reading `CNT-1` names as wrong, and which would commit a
/// ceiling no build could ever exceed. A quantity whose condition is not
/// `NoBackendAtAll` therefore must not have a ceiling, and if one ever should,
/// this gate has to establish its condition first.
#[test]
fn every_ceiling_is_read_under_a_condition_this_gate_establishes() {
    for quantity in Counted::ALL.iter().copied() {
        if baseline::standing(quantity) != Standing::Ceiling {
            continue;
        }
        assert_eq!(
            quantity.condition(),
            Condition::NoBackendAtAll,
            "{} is given a ceiling and needs {:?} to be counted — gate 3 establishes neither, \
             so the figure would be a zero meaning nothing was submitted",
            quantity.name(),
            quantity.condition()
        );
    }
}

/// The file's writer and its reader agree.
///
/// Over invented figures rather than measured ones, so it costs nothing and
/// runs in the ordinary suite: what it holds is the format, which is the half
/// a committed file silently loses when one side of it is edited.
#[test]
fn a_rendered_baseline_reads_back_as_the_rows_it_was_written_from() {
    let mut measured: BTreeMap<Workload, Figures> = BTreeMap::new();
    for (step, workload) in Workload::ALL.iter().copied().enumerate() {
        let mut figures = Figures::new();
        for (n, quantity) in Counted::ALL.iter().copied().enumerate() {
            figures.insert(quantity, (n as u64 + 1) * (step as u64 + 1));
        }
        measured.insert(workload, figures);
    }
    let text = baseline::render(&measured, "a round trip, not a measurement", "1980-01-01");
    let read = baseline::parse(&text).expect("the file this suite wrote parses");

    assert_eq!(read.reason, "a round trip, not a measurement");
    assert_eq!(read.recorded, "1980-01-01");
    for quantity in Counted::ALL.iter().copied() {
        match baseline::standing(quantity) {
            Standing::Ceiling => {
                for workload in Workload::ALL.iter().copied() {
                    let expected = measured[&workload][&quantity];
                    assert_eq!(
                        read.ceiling(quantity, workload),
                        Some(expected),
                        "{} on {} did not survive the round trip",
                        quantity.name(),
                        workload.name()
                    );
                }
            }
            Standing::NoCeiling(reason) => assert_eq!(
                read.absence(quantity),
                Some(reason.as_str()),
                "{}'s reason did not survive the round trip",
                quantity.name()
            ),
        }
    }
}

/// **Gate 3.** No counter is above its committed ceiling.
///
/// Both workloads, every quantity the file commits a figure for, measured the
/// way the figure was recorded — one program, one measurement, so the ceiling
/// and the check cannot drift apart.
///
/// A failure names the quantity, the workload and both figures, because the
/// person reading it has to decide which of two things happened: the change is
/// a regression, or it is justified and the baseline is re-recorded **in the
/// same commit, with a stated reason**. Nothing here can tell those apart, and
/// nothing here should try.
///
/// **Wrong build:** any per-frame work that grows — a draw added per
/// composite, a deformation evaluated twice, a binding read per frame instead
/// of per change. Every one of them passes a steady-state test on a small
/// fixture and shows up here as a figure that moved.
#[test]
#[ignore = "gate 3: generates the reference and stress workloads; run by scripts/counter-baseline.sh"]
fn gate_3_every_counter_is_within_its_committed_baseline() {
    let committed = committed();
    // The structural half first, so a missing row fails as a missing row
    // rather than as a quantity nobody compared.
    the_baseline_carries_every_counted_quantity();

    let mut above = Vec::new();
    for workload in Workload::ALL.iter().copied() {
        let measured = measure::measure(workload);
        for quantity in Counted::ALL.iter().copied() {
            let Some(ceiling) = committed.ceiling(quantity, workload) else {
                continue;
            };
            let found = measured.get(&quantity).copied().unwrap_or_else(|| {
                panic!(
                    "{} has a committed ceiling on {} and was not measured there at all",
                    quantity.name(),
                    workload.name()
                )
            });
            if found > ceiling {
                above.push(format!(
                    "{} on {}: {found}, above its committed ceiling of {ceiling}",
                    quantity.name(),
                    workload.name()
                ));
            }
        }
    }

    assert!(
        above.is_empty(),
        "a counter is above its committed baseline:\n  {}\n\nThere is no margin in these \
         figures and that is deliberate: a baseline is a tripwire, not a budget. Either the \
         increase is a defect, or it is justified — and then the baseline is re-recorded in \
         the same commit with a stated reason:\n  \
         scripts/counter-baseline.sh --record \"<why the cost went up>\"",
        above.join("\n  ")
    );
}

/// Re-measure both workloads and rewrite the committed file.
///
/// **Not a test, and `#[ignore]`d so it cannot run as one.** It is here rather
/// than in a binary of its own because the writer and the reader of a
/// committed file have to agree about its format, and one program is how they
/// stay agreed — the reason `scripts/workloads-check.sh` carries `--record`
/// instead of having a sibling.
///
/// The reason and the date arrive in the environment because
/// `scripts/counter-baseline.sh` is the interface and libtest takes no
/// arguments of its own. **It panics when they are absent rather than
/// defaulting**, so somebody running `cargo test -- --ignored` by hand
/// rewrites nothing: a recorder that quietly rewrote its own expectation would
/// make every ceiling in this file a figure the last person to run the suite
/// happened to produce.
#[test]
#[ignore = "not a test: rewrites the committed baseline. Use scripts/counter-baseline.sh --record"]
fn record_the_baseline() {
    let reason = std::env::var("RIGEL_BASELINE_REASON").unwrap_or_else(|_| {
        panic!(
            "a baseline is recorded with a reason or not at all. \
             Use scripts/counter-baseline.sh --record \"<reason>\""
        )
    });
    let recorded = std::env::var("RIGEL_BASELINE_RECORDED").unwrap_or_else(|_| {
        panic!(
            "a baseline records when it was taken, because it is provisional until a \
             reference machine exists. Use scripts/counter-baseline.sh --record"
        )
    });

    let mut measured: BTreeMap<Workload, Figures> = BTreeMap::new();
    for workload in Workload::ALL.iter().copied() {
        measured.insert(workload, measure::measure(workload));
    }
    let text = baseline::render(&measured, &reason, &recorded);
    let path = baseline::path();
    fs::write(&path, text).unwrap_or_else(|problem| {
        panic!("{} is not written: {problem}", path.display());
    });
    println!("wrote {}", path.display());
}
