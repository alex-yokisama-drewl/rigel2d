//! What this backend owes, asserted on the device CI actually has.
//!
//! **These are unit tests of the backend and not acceptance criteria.** The
//! `DRAW-`, `CNT-`, `LOOP-`, `SURF-` and `CONV-` rows are asserted over the
//! command stream in `rigel-runtime`'s acceptance suite with no device in the
//! process at all, which is the whole reason the stream exists. What is left
//! for this crate is what only a device can say: that a frame submits, that
//! presenting is a call rather than a drop, and that nothing is created from
//! the first presented frame onward ([I5](../../../docs/invariants.md)).
//!
//! **Everything here runs on wgpu's noop device**, so nothing is rasterised
//! and no texel is stored. That is not a weakness of the assertions below —
//! every one of them is about what was *asked* of the device, which is the
//! half a hosted runner can carry. The half it cannot is the picture, and that
//! is a person's at the viewer's gate.

use rigel_format::Puppet;
use rigel_runtime::render::{
    Backend, Extent, Framing, PreparedPuppet, RenderStage, SurfaceRequirements, SurfaceTransform,
};
use rigel_runtime::{Runtime, Timestep};
use rigel_wgpu::WgpuBackend;

mod support;

/// A framing an application might supply: no flip, no pan, no zoom.
fn framing(extent: Extent) -> Framing {
    Framing {
        to_surface: SurfaceTransform {
            linear: [[1.0, 0.0], [0.0, 1.0]],
            translation: [0.0, 0.0],
        },
        extent,
    }
}

const TARGET: Extent = Extent {
    width: 256,
    height: 256,
};

/// One puppet, installed, prepared and ready to be submitted.
struct Showing {
    runtime: Runtime,
    prepared: PreparedPuppet,
    stage: RenderStage,
}

impl Showing {
    fn of(puppet: Puppet) -> Showing {
        let runtime = Runtime::install(puppet);
        let prepared = PreparedPuppet::of(&runtime);
        let mut stage = RenderStage::new();
        stage.reserve_for(&prepared);
        Showing {
            runtime,
            prepared,
            stage,
        }
    }

    /// Advance, record and submit one frame.
    fn frame(&mut self, backend: &mut WgpuBackend) {
        self.runtime
            .advance(Timestep::seconds(1.0 / 60.0).expect("a sixtieth of a second"));
        {
            // The recorder borrows the stage, so the frame is readable only
            // once it is done with — which is what makes a stale one
            // unconstructible (`SURF-7`).
            let mut recorder = self
                .stage
                .begin_frame(framing(TARGET))
                .expect("a finite framing begins a frame");
            recorder.record(&self.prepared, self.runtime.pose().posed_tree());
        }
        backend
            .submit(&self.stage.frame())
            .expect("the frame submits");
        backend.present().expect("the frame presents");
    }
}

fn headless() -> WgpuBackend {
    WgpuBackend::headless().expect("the noop device is always available")
}

/// The surface the backend asks for is the one the runtime requires, and an
/// sRGB surface is refused rather than compensated for (`CONV-5`).
#[test]
fn an_srgb_surface_is_refused() {
    let mut backend = headless();
    backend
        .configure(&SurfaceRequirements::REQUIRED)
        .expect("the required surface is accepted");

    let srgb = SurfaceRequirements {
        format: rigel_runtime::render::SurfaceFormat::Bgra8UnormSrgb,
        ..SurfaceRequirements::REQUIRED
    };
    assert!(
        backend.configure(&srgb).is_err(),
        "an sRGB surface applies the transfer function a second time, and is the thing a \
         newcomer fixes to"
    );
}

/// Preparing a puppet uploads every distinct texture and prepares every
/// configuration it can reach, before any frame.
#[test]
fn preparing_uploads_and_compiles_before_any_frame() {
    let mut backend = headless();
    let runtime = Runtime::install(support::puppet("rigged"));
    let prepared = PreparedPuppet::of(&runtime);

    let before = backend.counters();
    backend
        .prepare(&prepared, runtime.puppet())
        .expect("preparing needs no real device");
    let after = backend.counters();

    assert!(
        after.pipelines_prepared >= before.pipelines_prepared + prepared.prepared().len() as u64,
        "every configuration the puppet can reach is prepared at load"
    );
    assert!(
        after.bytes_uploaded > before.bytes_uploaded,
        "a puppet whose parts draw has artwork, and it reaches the device at load"
    );
    assert!(
        after.resource_creations > before.resource_creations,
        "the textures and the pipelines are resources, and they are created here"
    );
}

/// Two parts sharing one drawing cost one upload, which is what *one bind per
/// distinct texture* means (`docs/concerns/performance.md`, *Memory and
/// loading*).
#[test]
fn parts_sharing_one_texture_upload_once() {
    let bytes = |name: &str| {
        let mut backend = headless();
        let runtime = Runtime::install(support::puppet(name));
        let prepared = PreparedPuppet::of(&runtime);
        backend
            .prepare(&prepared, runtime.puppet())
            .expect("preparing needs no real device");
        (prepared.textures().len(), backend.counters().bytes_uploaded)
    };

    let (few_textures, few_bytes) = bytes("textures-few");
    let (many_textures, many_bytes) = bytes("textures-many");
    assert!(
        many_textures > few_textures,
        "the fixtures differ in distinct textures, which is what they are for"
    );
    assert!(
        many_bytes > few_bytes,
        "uploads follow the distinct textures and not the parts, which are equal in both"
    );
}

/// **The invariant this task exists for.** Nothing is created from the first
/// presented frame onward, on the reference and the stress workloads
/// ([I5](../../../docs/invariants.md), `WARM-1`).
///
/// **On the offscreen path, and the name says so.** This runs on
/// [`WgpuBackend::headless`], which holds no surface, so `submit` never
/// acquires a swapchain image. The presenting path differs in exactly one
/// object — the view of an acquired image — which `docs/runtime.md` exempts by
/// name as not durable, for the reason it exempts a command encoder. What is
/// still unasserted is the zero on a backend that actually presents, which
/// needs a window; `docs/concerns/performance.md` carries that as owed. The
/// name used to read as the general claim, which is the half-truth this
/// paragraph exists to stop.
#[test]
fn nothing_is_created_from_the_first_frame_onward_on_the_offscreen_path() {
    for dimensions in [
        rigel_workload::Dimensions::reference(),
        rigel_workload::Dimensions::stress(),
    ] {
        let (puppet, _scratch) = support::workload(&dimensions);
        let mut backend = headless();
        let mut showing = Showing::of(puppet);

        backend
            .prepare(&showing.prepared, showing.runtime.puppet())
            .expect("preparing needs no real device");
        backend.size_for(TARGET);

        let at_load = backend.counters();
        let mut created = Vec::new();
        let mut compiled = Vec::new();
        for _ in 0..8 {
            let before = backend.counters();
            showing.frame(&mut backend);
            let after = backend.counters();
            created.push(after.resource_creations - before.resource_creations);
            compiled.push(after.pipelines_prepared - before.pipelines_prepared);
        }

        assert!(
            at_load.pipelines_prepared > 0,
            "the preparation happened, so a zero below is not a backend that did nothing"
        );
        assert_eq!(
            created,
            vec![0; 8],
            "including the first: frame one is on stream like every other, which is what I5 \
             was tightened to on 2026-12-05"
        );
        assert_eq!(
            compiled,
            vec![0; 8],
            "and no pipeline is compiled on a frame either, which is the other half of the \
             row and the half a resource count alone would miss"
        );
        assert_eq!(
            backend.counters().bytes_uploaded,
            at_load.bytes_uploaded,
            "a texture's content does not change with the frame number (`CNT-3`)"
        );
    }
}

/// A frame holding two puppets draws both, and a backend that prepared only
/// one refuses rather than drawing the other's textures (`SURF-4`).
#[test]
fn a_frame_may_hold_two_puppets() {
    let mut backend = headless();
    let first = Runtime::install(support::puppet("rigged"));
    let second = Runtime::install(support::puppet("one-part"));
    let first_prepared = PreparedPuppet::of(&first);
    let second_prepared = PreparedPuppet::of(&second);

    let mut stage = RenderStage::new();
    stage.reserve_for(&first_prepared);
    stage.reserve_for(&second_prepared);
    backend
        .prepare(&first_prepared, first.puppet())
        .expect("the first puppet prepares");
    backend.size_for(TARGET);

    {
        let mut recorder = stage
            .begin_frame(framing(TARGET))
            .expect("a finite framing");
        recorder.record(&first_prepared, first.pose().posed_tree());
        recorder.record(&second_prepared, second.pose().posed_tree());
    }
    assert_eq!(
        backend.submit(&stage.frame()),
        Err(rigel_runtime::render::BackendRefused::NotPrepared),
        "a frame naming a puppet this backend never prepared is refused, rather than drawn \
         with whatever textures happen to be resident"
    );

    backend
        .prepare(&second_prepared, second.puppet())
        .expect("the second puppet prepares");
    {
        let mut recorder = stage
            .begin_frame(framing(TARGET))
            .expect("a finite framing");
        recorder.record(&first_prepared, first.pose().posed_tree());
        recorder.record(&second_prepared, second.pose().posed_tree());
    }
    backend
        .submit(&stage.frame())
        .expect("both puppets are prepared, so the frame submits");
}

/// A frame at an extent the backend was not sized for is refused, and what was
/// last submitted is left alone. Reallocating instead would create a texture
/// inside the frame loop, which is the invariant.
#[test]
fn a_frame_at_an_unsized_extent_is_refused() {
    let mut backend = headless();
    let mut showing = Showing::of(support::puppet("rigged"));
    backend
        .prepare(&showing.prepared, showing.runtime.puppet())
        .expect("preparing needs no real device");
    backend.size_for(Extent {
        width: 64,
        height: 64,
    });

    {
        let mut recorder = showing
            .stage
            .begin_frame(framing(TARGET))
            .expect("a finite framing");
        recorder.record(&showing.prepared, showing.runtime.pose().posed_tree());
    }

    let before = backend.counters();
    assert!(
        backend.submit(&showing.stage.frame()).is_err(),
        "the extent moved and nothing was sized for it"
    );
    assert_eq!(
        backend.counters(),
        before,
        "a refusal creates nothing, which is the point of refusing"
    );

    backend.size_for(TARGET);
    showing.frame(&mut backend);
}

/// A frame carrying no commands is still a frame: it submits and it presents
/// (`LOOP-5`).
#[test]
fn a_frame_with_nothing_to_draw_still_submits() {
    let mut backend = headless();
    let mut stage = RenderStage::new();
    backend.size_for(TARGET);
    // Beginning a frame and recording nothing into it: the recorder is
    // finished with on the same line it is made.
    stage
        .begin_frame(framing(TARGET))
        .expect("a finite framing");
    backend
        .submit(&stage.frame())
        .expect("a frame carrying nothing is a frame");
    backend.present().expect("and it presents");
}

/// Releasing a puppet gives back what preparing it took, and preparing it
/// again is not an error.
#[test]
fn releasing_and_preparing_again_is_not_an_error() {
    let mut backend = headless();
    let runtime = Runtime::install(support::puppet("rigged"));
    let prepared = PreparedPuppet::of(&runtime);
    backend
        .prepare(&prepared, runtime.puppet())
        .expect("preparing needs no real device");
    let after_first = backend.counters();
    backend
        .prepare(&prepared, runtime.puppet())
        .expect("preparing a puppet already prepared is not an error");
    assert_eq!(
        backend.counters(),
        after_first,
        "and it creates nothing the second time"
    );

    backend.release(&prepared);
    backend
        .prepare(&prepared, runtime.puppet())
        .expect("a released puppet can be prepared again");
}

/// Every fixture of the corpus that renders at all submits without the device
/// refusing it — the broad sweep that catches a draw shape no single fixture
/// exercises.
#[test]
fn every_rendering_fixture_submits() {
    for name in support::rendering_fixtures() {
        let mut backend = headless();
        let mut showing = Showing::of(support::puppet(&name));
        backend
            .prepare(&showing.prepared, showing.runtime.puppet())
            .unwrap_or_else(|refused| panic!("{name} does not prepare: {refused:?}"));
        backend.size_for(TARGET);
        showing.frame(&mut backend);
        showing.frame(&mut backend);
    }
}
