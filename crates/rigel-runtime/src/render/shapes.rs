//! The call shapes the acceptance criteria need, type-checked.
//!
//! **Nothing here is a `#[test]`, and that is deliberate.** Every body in
//! [`crate::render`] is `unimplemented!()`, so a function here that ran would
//! panic and say nothing. What these functions assert is checked by the
//! compiler instead: that each criterion in
//! `docs/requirements/platform-acceptance.md` can be *written* against the
//! declared surface — in order, without reaching into private state, and with
//! borrows that survive the window the criterion measures over.
//!
//! This is what a declared surface can honestly be verified by before anything
//! implements it. The behaviour is the acceptance suite's, written apart
//! (`docs/wip/s5-render-stage.md`, task 3), and these are deleted or absorbed
//! when it lands.
//!
//! Each function names the criterion whose shape it stands for.

#![allow(dead_code, unused_variables)]

use rigel_format::{BlendMode, Puppet};

use crate::handle::NodeHandle;
use crate::render::{
    AlphaMode, Backend, BackendRefused, ColourSpace, Command, DeviceCounters, Draw, Extent,
    FrameCounters, Framing, PreparedPuppet, PuppetHandle, RenderStage, RenderState,
    RenderStateHandle, SurfaceFormat, SurfaceRefused, SurfaceRequirements, SurfaceTransform,
};
use crate::runtime::Runtime;

/// `DRAW-1`, `DRAW-2`, `DRAW-9`: the drawn sequence, in order, with the node
/// each draw came from.
fn drawn_sequence(stage: &RenderStage) -> Vec<NodeHandle> {
    stage
        .frame()
        .commands()
        .iter()
        .filter_map(Command::as_draw)
        .map(|draw| draw.node)
        .collect()
}

/// `DRAW-4`: a composite's children target something other than the surface,
/// and exactly one composition of that target follows them, at the composite's
/// own position in the walk.
fn offscreen_pass_opens_and_composites_back(stage: &RenderStage) -> bool {
    let frame = stage.frame();
    let commands = frame.commands();
    let Some(opened) = commands.iter().find_map(Command::as_pass) else {
        return false;
    };
    let inside_targets_the_buffer = commands
        .iter()
        .filter_map(Command::as_draw)
        .any(|draw| draw.target == opened.target && !draw.target.is_surface());
    let composed_back_once = commands
        .iter()
        .filter_map(Command::as_compose)
        .filter(|compose| compose.source == opened.target && compose.target == opened.into)
        .count()
        == 1;
    inside_targets_the_buffer && composed_back_once
}

/// `DRAW-6`, `DRAW-10`, `DRAW-11`: the emitted restriction, asked about a
/// committed sample point, with each mask's own inversion.
fn restriction_admits(stage: &RenderStage, draw: &Draw, sample: [f32; 2]) -> bool {
    let frame = stage.frame();
    let restriction = frame.restriction(draw.masks);
    let _entries: Vec<(NodeHandle, bool)> = restriction
        .masks()
        .iter()
        .map(|entry| (entry.source, entry.invert))
        .collect();
    restriction.admits(sample)
}

/// `DRAW-13`, `DRAW-14`: the opacity and the blend mode a draw carries, and the
/// comparison that makes *as though the field were absent* checkable.
fn blend_mode_of(prepared: &PreparedPuppet, draw: &Draw) -> (f32, BlendMode) {
    let state: &RenderState = prepared.render_state(draw.state);
    (draw.opacity, state.blend.clone())
}

fn unfamiliar_mode_draws_as_normal(prepared: &PreparedPuppet, unfamiliar: &Draw, plain: &Draw) {
    assert_eq!(unfamiliar.state, plain.state);
}

/// `CONV-8`: a known puppet point lands on a known surface point, under the
/// transform the application supplied — and under a second one.
fn placed_under_two_framings(
    stage: &mut RenderStage,
    prepared: &PreparedPuppet,
    runtime: &Runtime,
    first: Framing,
    second: Framing,
    node: NodeHandle,
) -> (Vec<[f32; 2]>, Vec<[f32; 2]>) {
    let under_first = geometry_of(stage, prepared, runtime, first, node);
    let under_second = geometry_of(stage, prepared, runtime, second, node);
    (under_first, under_second)
}

fn geometry_of(
    stage: &mut RenderStage,
    prepared: &PreparedPuppet,
    runtime: &Runtime,
    framing: Framing,
    node: NodeHandle,
) -> Vec<[f32; 2]> {
    stage
        .begin_frame(framing)
        .expect("a finite framing begins a frame");
    stage.record(prepared, runtime.pose().posed_tree());
    let frame = stage.frame();
    let draw = frame
        .commands()
        .iter()
        .filter_map(Command::as_draw)
        .find(|draw| draw.node == node)
        .expect("the node draws");
    frame.geometry(draw.geometry).to_vec()
}

/// `SURF-3`, `CNT-2`, `CONV-4`: two frames compared **command for command**,
/// across a window in which the stage was borrowed mutably again.
///
/// The shape this function exists to check: a capture must outlive the frame it
/// was taken from, which is why a [`Command`] carries spans rather than
/// borrowed slices.
fn identical_command_for_command(
    stage: &mut RenderStage,
    prepared: &PreparedPuppet,
    runtime: &Runtime,
    framing: Framing,
) -> bool {
    stage
        .begin_frame(framing)
        .expect("a finite framing begins a frame");
    stage.record(prepared, runtime.pose().posed_tree());
    let before = {
        let frame = stage.frame();
        (frame.commands().to_vec(), frame.all_geometry().to_vec())
    };

    stage
        .begin_frame(framing)
        .expect("a finite framing begins a frame");
    stage.record(prepared, runtime.pose().posed_tree());
    let after = {
        let frame = stage.frame();
        (frame.commands().to_vec(), frame.all_geometry().to_vec())
    };

    before == after
}

/// `SURF-4`: one frame carrying two puppets, the second's draws additional
/// rather than substituted.
fn two_puppets_in_one_frame(
    stage: &mut RenderStage,
    displayed: (&PreparedPuppet, &Runtime),
    alongside: (&PreparedPuppet, &Runtime),
    framing: Framing,
) -> (PuppetHandle, PuppetHandle, usize) {
    stage
        .begin_frame(framing)
        .expect("a finite framing begins a frame");
    let first = stage.record(displayed.0, displayed.1.pose().posed_tree());
    let second = stage.record(alongside.0, alongside.1.pose().posed_tree());
    let frame = stage.frame();
    let first_draws = frame
        .commands()
        .iter()
        .filter_map(Command::as_draw)
        .filter(|draw| draw.puppet == first)
        .count();
    (first, second, first_draws)
}

/// `LOOP-5`, `SURF-5`: a frame is produced when there is nothing to draw, and
/// the frame number still advances.
fn empty_frame_still_a_frame(stage: &mut RenderStage, framing: Framing) -> (usize, u64) {
    stage
        .begin_frame(framing)
        .expect("a finite framing begins a frame");
    let frame = stage.frame();
    (frame.commands().len(), frame.number())
}

/// `CNT-1`, `CNT-7`: every per-frame quantity the stream carries, read with no
/// device in the process.
fn counted_with_no_device(stage: &RenderStage) -> FrameCounters {
    FrameCounters::of(&stage.frame())
}

/// `LOOP-2`, `LOOP-3`: iteration counts read either side of a frame.
fn lookup_iterations_across_a_frame(
    stage: &mut RenderStage,
    prepared: &PreparedPuppet,
    runtime: &Runtime,
    framing: Framing,
) -> (u64, u64) {
    let before = stage.counters();
    stage
        .begin_frame(framing)
        .expect("a finite framing begins a frame");
    stage.record(prepared, runtime.pose().posed_tree());
    let after = stage.counters();
    (
        after.lookup_iterations - before.lookup_iterations,
        after.mask_lookup_iterations - before.mask_lookup_iterations,
    )
}

/// `WARM-2`, `WARM-3`, `WARM-6`: the prepared set, enumerated at load and read
/// before any frame is recorded.
fn prepared_set(runtime: &Runtime) -> Vec<RenderState> {
    let prepared = PreparedPuppet::of(runtime);
    prepared.prepared().to_vec()
}

/// `CONV-5`: what the runtime asks of a surface, and that it refuses rather
/// than accepting one that would apply the transfer function a second time.
fn srgb_surface_is_refused() -> Result<(), SurfaceRefused> {
    let _required = SurfaceRequirements::REQUIRED;
    SurfaceRequirements::accept(&SurfaceRequirements {
        format: SurfaceFormat::Bgra8UnormSrgb,
        colour_space: ColourSpace::Srgb,
        alpha: AlphaMode::Premultiplied,
    })
}

/// `CONV-9`: there is no way to begin a frame without supplying a framing.
fn framing_is_always_supplied(to_surface: SurfaceTransform, extent: Extent) -> Framing {
    Framing { to_surface, extent }
}

/// `WARM-1`, `CNT-1`: a backend is implementable outside this crate, so an
/// assertion about what a submission does is not an assertion about this
/// crate's own stub.
struct Observing {
    counters: DeviceCounters,
}

impl Backend for Observing {
    fn configure(&mut self, offered: &SurfaceRequirements) -> Result<(), SurfaceRefused> {
        SurfaceRequirements::accept(offered)
    }

    fn prepare(
        &mut self,
        prepared: &PreparedPuppet,
        puppet: &Puppet,
    ) -> Result<(), BackendRefused> {
        self.counters.pipelines_prepared += prepared.prepared().len() as u64;
        Ok(())
    }

    fn release(&mut self, prepared: &PreparedPuppet) {}

    fn submit(&mut self, frame: &crate::render::Frame<'_>) -> Result<(), BackendRefused> {
        Ok(())
    }

    fn present(&mut self) -> Result<(), BackendRefused> {
        Ok(())
    }

    fn counters(&self) -> DeviceCounters {
        self.counters
    }
}

/// `WARM-4`, `WARM-5`: preparing a second puppet is load-path work, off the
/// frame thread of the one already displayed, and the buffers are reserved
/// before any frame records it.
fn prepare_alongside(stage: &mut RenderStage, backend: &mut dyn Backend, runtime: &Runtime) {
    let prepared = PreparedPuppet::of(runtime);
    backend
        .prepare(&prepared, runtime.puppet())
        .expect("prepared");
    stage.reserve_for(&prepared);
}

/// `DRAW-8`: the stage is handed the narrowed pose and the unguarded values are
/// not reachable through it.
fn only_the_guarded_quantities(runtime: &Runtime, node: NodeHandle) {
    let posed = runtime.pose().posed_tree();
    let _transform = posed.transform(node);
    let _vertices = posed.vertices(node);
    let _opacity = posed.opacity(node);
    let _blend = posed.blend_mode(node);
    // `posed.composed_transform(node)` and `posed.deformation(node)` do not
    // exist, and that is the assertion.
}

/// Every handle a draw carries resolves without a search.
fn draw_fields(prepared: &PreparedPuppet, draw: &Draw) {
    let _state: RenderStateHandle = draw.state;
    let _texture = prepared.texture_id(draw.texture);
    let _order: &[NodeHandle] = prepared.draw_order();
    let _textures = prepared.textures();
}
