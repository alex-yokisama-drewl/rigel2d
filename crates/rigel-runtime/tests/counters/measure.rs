//! What the gate measures, and under what conditions.
//!
//! One pass per workload. Nothing here asserts anything: it produces the
//! figures [`crate::baseline`] compares, and it is the same program that
//! records them, so the measurement a ceiling came from and the measurement a
//! ceiling is checked against cannot drift apart.
//!
//! # No backend, and no global allocator
//!
//! Every quantity this module reads is one `Counted::condition` answers
//! [`Condition::NoBackendAtAll`], and [`crate::baseline::has_a_ceiling`] is
//! what holds it to that. The gate therefore needs no device, no stub backend
//! and no `#[global_allocator]` — which is why `docs/stack.md` can say gate 3
//! runs without a GPU and mean something stronger than *without a real one*.
//!
//! A quantity needing either condition would read its figure off a default
//! [`Readings`], which is a zero *because nothing was submitted* — the reading
//! `CNT-1` names as wrong. The assertion that keeps that unwritable is in
//! [`crate::baseline`], not here.

use std::collections::HashMap;

use rigel_runtime::counted::{Cadence, Counted, Reading, Readings};
use rigel_runtime::render::{
    Extent, FrameCounters, Framing, PreparedPuppet, RenderStage, SurfaceTransform,
};
use rigel_runtime::{Counters, Runtime};

use crate::support;

/// The workloads a ceiling is committed on.
///
/// `docs/stack.md`: gate 3 is *the per-frame counters against their committed
/// baseline, on the reference and stress puppets*. Both, because a ceiling on
/// the reference puppet alone says nothing about the rig the budget is most
/// afraid of, and a ceiling on the stress puppet alone is satisfied by a build
/// that has become slow on small ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Workload {
    Reference,
    Stress,
}

impl Workload {
    /// Both, in the order the baseline file carries them.
    pub const ALL: &'static [Workload] = &[Workload::Reference, Workload::Stress];

    /// What the baseline file calls this workload — and what
    /// `docs/vocabulary.md` calls it.
    pub fn name(self) -> &'static str {
        match self {
            Workload::Reference => "reference",
            Workload::Stress => "stress",
        }
    }

    /// Its declaration, out of the generator.
    ///
    /// **The declaration and not a copy of it.** `rigel_workload::Dimensions`
    /// is `platform.md`'s dimension table transcribed, and a figure typed in
    /// here would be a second transcription to keep in step.
    pub fn declaration(self) -> rigel_workload::Dimensions {
        match self {
            Workload::Reference => rigel_workload::Dimensions::reference(),
            Workload::Stress => rigel_workload::Dimensions::stress(),
        }
    }
}

/// How many frames a per-frame figure is the maximum over.
///
/// **The same window `CNT-8` takes its growth ratio over**, and for the same
/// reason: a per-frame counter is not the same on every frame — physics moves
/// the bounding boxes *estimated shaded pixels* is the area of — so a figure
/// taken off one frame is a figure taken at an arbitrary moment.
///
/// A ceiling is a maximum, so the statistic that stands for a workload is its
/// **worst frame over a fixed window**. The window is part of the figure: a
/// longer one can only ever find a larger maximum, so changing this constant
/// changes what every row means and is a baseline change like any other.
pub const WINDOW: usize = 120;

/// A framing with no flip, no pan and no zoom.
///
/// Written out rather than defaulted, because there is no `Default` on
/// `Framing` and there must not be (`CONV-9`). The extent is part of what the
/// figures mean: *estimated shaded pixels* is an area in the target's pixels,
/// so a ceiling is a ceiling at this extent.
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
/// compiling until somebody has decided whether a frame's share of it is
/// wanted — which is the same guard `render.rs` keeps for the same reason.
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

/// Every figure one workload produces, keyed by quantity.
///
/// Per-frame quantities are the maximum over [`WINDOW`] frames; per-operation
/// quantities are the one figure the operation returned.
pub type Figures = HashMap<Counted, u64>;

/// Generate one workload, load it, save it, and advance it.
///
/// **The load and the save are read off the calls that did them**, never out
/// of a frame: `CNT-6`'s whole claim is that a load's work lands against that
/// load and against no frame, and a measurement that folded the two together
/// would commit a ceiling that says neither thing.
///
/// The save is an **ordinary** save, asserted by its own outcome. An upgrade
/// writes the backup's bytes as well (`docs/runtime.md`), so an upgrade's
/// figure is not an ordinary save's and a ceiling has to be set against the
/// operation it means.
pub fn measure(workload: Workload) -> Figures {
    let label = format!("gate-3-{}", workload.name());
    let (path, scratch) = support::workload_file(workload.declaration(), &label);

    let loaded = match rigel_format::load(&path) {
        Ok(loaded) => loaded,
        Err(rejection) => panic!("{} does not load: {rejection}", workload.name()),
    };
    let load = loaded.counters;

    let saved = rigel_format::save(&loaded.puppet, &scratch.join("saved.rigel2d"))
        .expect("the workload saves");
    assert!(
        saved.backup.is_none(),
        "{} was saved as an upgrade, whose figure carries the backup's bytes as well",
        workload.name()
    );
    let save = saved.counters;

    let mut figures = Figures::new();
    let operation = Readings {
        load,
        save,
        ..Readings::default()
    };
    for quantity in Counted::ALL.iter().copied() {
        if quantity.cadence() != Cadence::PerOperation {
            continue;
        }
        if let Reading::Counted(value) = quantity.read(&operation) {
            figures.insert(quantity, value);
        }
    }

    let mut runtime = Runtime::install(loaded.puppet);
    let prepared = PreparedPuppet::of(&runtime);
    let mut stage = RenderStage::new();
    stage.reserve_for(&prepared);
    for _ in 0..WINDOW {
        let before = runtime.counters();
        runtime.advance(support::frame());
        let after = runtime.counters();
        {
            let mut recorder = stage
                .begin_frame(framing())
                .expect("a finite framing begins a frame");
            recorder.record(&prepared, runtime.pose().posed_tree());
        }
        let readings = Readings {
            frame: FrameCounters::of(&stage.frame()),
            advance: delta(before, after),
            ..Readings::default()
        };
        for quantity in Counted::ALL.iter().copied() {
            if quantity.cadence() != Cadence::PerFrame {
                continue;
            }
            if let Reading::Counted(value) = quantity.read(&readings) {
                let highest = figures.entry(quantity).or_insert(value);
                *highest = (*highest).max(value);
            }
        }
    }

    drop(scratch);
    figures
}
