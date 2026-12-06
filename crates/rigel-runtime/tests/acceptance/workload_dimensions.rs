//! The one row of `docs/requirements/platform.md`'s dimension table that no
//! structural check can see: **Offscreen passes per frame**.
//!
//! Every other row of that table is reproduced by `TOOL-1`, in
//! `crates/rigel-format/tests/acceptance/workload.rs`, by loading the generated
//! workload and counting what it holds. This one cannot be: a generator does
//! not emit an offscreen pass. It emits composites and the three things that
//! keep install from flattening one — a mask, a blend mode, an opacity below
//! one or drivable — and the pass count is what the runtime then produces
//! (`docs/evaluation.md`, *A composite is flattened at install, or never*).
//!
//! **This is the assertion whose absence let the row read as satisfied for as
//! long as it existed.** The row carried the mask-reference figure, the
//! generator read it as a composite count and emitted that many plain
//! composites, `TOOL-1` counted them in the tree and passed — while every one
//! of them flattened and both workloads produced **zero** passes, measured on
//! 2026-12-06. A dimension row named *per frame* wants an assertion that
//! records a frame, and this is it.
//!
//! # Why it lives in this crate
//!
//! `rigel-workload` depends on no crate in this workspace and must not, so it
//! can assert nothing about a loaded puppet; `rigel-format` can load one and
//! cannot render it. Recording a frame needs the runtime, so the row is checked
//! here, in a module of its own rather than in `render.rs` — that module is
//! written blind from the render criteria and this is a claim about the
//! workloads.
//!
//! # Where the expected figures come from
//!
//! `docs/requirements/platform.md`, the *Offscreen passes per frame* row,
//! written out here as the literals that row states. **Not from
//! `Dimensions::unflattened_composites`**, which is the generator's own
//! arithmetic over its own rows: an expectation taken from the thing under test
//! establishes only that it agrees with itself, which is exactly how this row
//! went wrong.

use rigel_runtime::render::{
    Extent, FrameCounters, Framing, PreparedPuppet, RenderStage, SurfaceTransform,
};

use crate::support;

/// A framing with no flip, no pan and no zoom. An offscreen pass is opened for
/// a composite and not for a region of the surface, so the framing is not what
/// this module is about — but there is no `Default` on `Framing` and there must
/// not be, so every test writes one out.
fn plain_framing() -> Framing {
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

/// Record one frame of a generated workload and read its counters.
fn counters_of(declared: rigel_workload::Dimensions, label: &str) -> FrameCounters {
    let (mut runtime, _scratch) = support::workload(declared, label);
    let prepared = PreparedPuppet::of(&runtime);
    let mut stage = RenderStage::new();
    stage.reserve_for(&prepared);
    runtime.advance(support::frame());
    let mut recorder = stage
        .begin_frame(plain_framing())
        .expect("a finite framing begins a frame");
    recorder.record(&prepared, runtime.pose().posed_tree());
    FrameCounters::of(&stage.frame())
}

/// `platform.md`'s reference column: **4** offscreen passes per frame.
#[test]
fn the_reference_workload_performs_the_offscreen_passes_the_table_declares() {
    let counters = counters_of(
        rigel_workload::Dimensions::reference(),
        "offscreen-reference",
    );
    assert_eq!(
        counters.offscreen_passes, 4,
        "the reference workload's offscreen passes, against the row \
         docs/requirements/platform.md declares"
    );
}

/// `platform.md`'s stress column: **40** offscreen passes per frame.
#[test]
fn the_stress_workload_performs_the_offscreen_passes_the_table_declares() {
    let counters = counters_of(rigel_workload::Dimensions::stress(), "offscreen-stress");
    assert_eq!(
        counters.offscreen_passes, 40,
        "the stress workload's offscreen passes, against the row \
         docs/requirements/platform.md declares"
    );
}
