//! The throwaway viewer: a puppet, drawn in a window the runtime does not own.
//!
//! **Scaffolding.** Studio and Live delete this file (`docs/wip/s5-render-stage.md`,
//! task 10). It exists so that a person can look at a frame the render stage
//! produced, which no counter and no structural assertion can do for them, and
//! it is an example rather than a binary so that nothing this crate ships
//! names a windowing library.
//!
//! ```text
//! cargo run -p rigel-wgpu --example viewer -- [<puppet file>]
//! ```
//!
//! With no argument it opens `rigged`, the reference rig. Escape closes it.
//!
//! **`render-variety` is the one fixture this cannot show.** Nothing is culled
//! (`docs/evaluation.md`, *7. Render*), and its overflowed part is 2.4e31
//! units across once its three nested scales have composed, so that part
//! covers the surface under every framing there is and the rest of the puppet
//! is sub-pixel beneath it. That is the fixture being what it was built to be
//! — a frame carrying every hard case at once — rather than anything wrong
//! here, and it is why the default is `rigged`.
//!
//! # The window is the application's, and so is the framing
//!
//! The runtime is **handed** a surface: this file makes the window, makes the
//! surface from [`rigel_wgpu::instance`] so that the pinned backend set is
//! preserved, and hands it to [`WgpuBackend::presenting`]
//! (`docs/runtime.md`, *The render surface boundary*). It also decides the
//! framing, because the runtime owns no camera — [`fit`] below is the whole of
//! that decision, and it is this viewer's, not the library's (`CONV-9`).
//!
//! **A resize goes through [`WgpuBackend::size_for`], from the event, outside
//! the frame.** Reallocating a target inside `submit` is a texture creation in
//! the frame loop, which is [I5](../../../docs/invariants.md); so a frame at an
//! extent the backend was not sized for is refused instead, and this file is
//! what keeps that refusal from happening — `Resized` sizes, and nothing else
//! does.
//!
//! # The window will look dark, and that is correct
//!
//! The frame is linear light with premultiplied alpha, and an X11 compositor
//! reads encoded values: `docs/runtime.md`'s *The frame has one convention*
//! states that the desktop compositor is the one consumer the conversion
//! cannot reach, and gives the figures — white at half alpha arrives at the
//! desktop as 128 where the capture route gets 188.
//!
//! **So this viewer converts nothing.** It presents the frame exactly as the
//! runtime produced it, because a viewer that encoded for the desktop would be
//! showing something Live does not emit, and looking at what Live emits is the
//! only reason this window exists. `docs/decisions.md` names the colour
//! convention as precisely the thing a newcomer would come here and "fix".
//!
//! # Nothing but puppet content
//!
//! The window is decoration-free and carries alpha, which is Live's render
//! surface as the transparency spike settled it (`docs/stack.md`). Nothing is
//! drawn into the surface but what the backend submits: a refusal — a framing
//! the stage would not accept, a surface the device lost — goes to stderr and
//! the last frame stays on screen. No message, no placeholder and no clear
//! colour of anyone's choosing ever reaches it
//! ([I2](../../../docs/invariants.md)).

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use rigel_format::Puppet;
use rigel_runtime::render::{
    Backend, BackendRefused, Extent, Framing, FramingRefused, PreparedPuppet, RenderStage,
    SurfaceTransform,
};
use rigel_runtime::{Runtime, Timestep};
use rigel_wgpu::WgpuBackend;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowAttributes, WindowId};

/// How much of the shorter side of the window the puppet is fitted into.
///
/// Less than one so that a rig whose edges matter is not flush against the
/// window's, which is a thing a person looking at the frame needs to see.
const MARGIN: f32 = 0.9;

/// The window the viewer opens, before a desktop has had an opinion about it.
const SIDE: u32 = 720;

/// The smallest side the fit will treat a puppet's content box as having.
///
/// A puppet that draws a point or a horizontal line has a box with a zero
/// side, and dividing the extent by it gives an infinite scale — which
/// [`RenderStage::begin_frame`] then refuses, correctly, leaving a window with
/// nothing in it and no reason given. Flooring the side is what turns that
/// into a very large zoom, which is what a person asked to look at a point
/// wants to see.
const SMALLEST_SIDE: f32 = 1.0e-6;

/// The longest step the viewer hands the evaluation pass.
///
/// A window dragged, or a process stopped at a breakpoint, produces an elapsed
/// time no rig was authored against; clamping it is the viewer's own business
/// and nothing the runtime is asked to rule on.
const LONGEST_STEP: f64 = 1.0 / 10.0;

fn main() -> ExitCode {
    let path = match std::env::args_os().nth(1) {
        Some(given) => PathBuf::from(given),
        None => default_puppet(),
    };
    let puppet = match rigel_format::load(&path) {
        Ok(loaded) => loaded.puppet,
        Err(rejection) => {
            eprintln!("viewer: {} does not load: {rejection}", path.display());
            return ExitCode::FAILURE;
        }
    };

    let event_loop = match EventLoop::new() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            eprintln!("viewer: no event loop: {error}");
            return ExitCode::FAILURE;
        }
    };
    // Poll rather than Wait: the puppet is being performed, so a frame is due
    // whether or not the window system has anything to say.
    event_loop.set_control_flow(ControlFlow::Poll);

    let mut application = Application {
        puppet: Some(puppet),
        window: None,
        viewer: None,
        last: Instant::now(),
        failed: false,
    };
    if let Err(error) = event_loop.run_app(&mut application) {
        eprintln!("viewer: the event loop stopped: {error}");
        return ExitCode::FAILURE;
    }
    if application.failed {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// The fixture opened when the command line names nothing.
///
/// `rigged` is the corpus's reference rig and the control every other fixture
/// is read against: a composite root carrying an opacity and a blend mode, a
/// cage over two parts, a chain deformer and a physics subtree. It is the one
/// to look at first, and the one that moves.
fn default_puppet() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("rigel-format")
        .join("tests")
        .join("fixtures")
        .join("rigged.rigel2d")
}

/// What the viewer asks the window system for.
///
/// **Decoration-free and carrying alpha**, which is Live's render surface as
/// the transparency spike settled it (`docs/stack.md`, *The render surface is
/// a window the toolkit does not own*). A title bar is a thing the window
/// system draws over the surface, and the surface shows what the stream shows
/// ([I2](../../../docs/invariants.md)).
fn window_attributes() -> WindowAttributes {
    Window::default_attributes()
        // Read by the window list a capture host builds, and by nothing that
        // is drawn: an undecorated window has nowhere to put it.
        .with_title("rigel2d viewer")
        .with_decorations(false)
        .with_transparent(true)
        .with_inner_size(PhysicalSize::new(SIDE, SIDE))
}

/// The puppet-space box the viewer fits into the window.
///
/// Taken once, from the rest pose, rather than per frame: a box recomputed
/// every frame is a zoom that breathes with the animation, and the thing being
/// looked at here is the puppet rather than the viewer.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Content {
    min: [f32; 2],
    max: [f32; 2],
}

impl Content {
    /// A box around everything a puppet draws, in puppet space.
    ///
    /// A puppet that draws nothing, or whose drawn geometry is a single point,
    /// still has to produce a framing a frame can be begun with, so the fit
    /// below floors each side rather than dividing by zero.
    fn of(prepared: &PreparedPuppet, runtime: &Runtime) -> Content {
        let posed = runtime.pose().posed_tree();
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for node in prepared.draw_order() {
            for vertex in posed.vertices(*node) {
                if !vertex[0].is_finite() || !vertex[1].is_finite() {
                    continue;
                }
                for axis in 0..2 {
                    min[axis] = min[axis].min(vertex[axis]);
                    max[axis] = max[axis].max(vertex[axis]);
                }
            }
        }
        if min[0] > max[0] || min[1] > max[1] {
            return Content {
                min: [-1.0, -1.0],
                max: [1.0, 1.0],
            };
        }
        Content { min, max }
    }
}

/// The framing this viewer supplies for one frame.
///
/// **The whole of the viewer's camera, and it is the viewer's.** The runtime
/// decides nothing about where the origin sits or what is visible
/// (`docs/runtime.md`, *The render surface boundary*; `CONV-9`).
///
/// One scale on both axes, so a rig is not stretched by the window's shape,
/// and **no flip**: puppet space has `+y` downward and so do a surface's
/// pixels, so a part below another in the puppet is below it on the surface.
/// A flip here would be a viewer with an opinion, and would read as the stage
/// having one.
fn fit(content: Content, extent: Extent) -> Framing {
    // Floored rather than guarded: a degenerate box is a puppet that draws a
    // line or a point, which is a thing to look at rather than an error.
    //
    // **Nothing here invents a framing a frame can survive.** The floor keeps
    // an ordinary puppet's fit finite; a puppet extreme enough to overflow it
    // anyway produces a framing `begin_frame` refuses, which the viewer
    // reports and the surface ignores — a substituted identity would be this
    // file deciding what the runtime deliberately will not.
    let width = (content.max[0] - content.min[0]).max(SMALLEST_SIDE);
    let height = (content.max[1] - content.min[1]).max(SMALLEST_SIDE);
    let across = extent.width as f32 / width;
    let down = extent.height as f32 / height;
    let scale = across.min(down) * MARGIN;

    let centre = [
        (content.min[0] + content.max[0]) / 2.0,
        (content.min[1] + content.max[1]) / 2.0,
    ];
    Framing {
        to_surface: SurfaceTransform {
            linear: [[scale, 0.0], [0.0, scale]],
            translation: [
                extent.width as f32 / 2.0 - scale * centre[0],
                extent.height as f32 / 2.0 - scale * centre[1],
            ],
        },
        extent,
    }
}

/// Why a frame did not reach the surface.
///
/// Both halves go to stderr and neither reaches the window: what was last
/// presented stays presented, which is the shape every refusal in this
/// subsystem takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Missed {
    Framing(FramingRefused),
    Backend(BackendRefused),
}

impl From<FramingRefused> for Missed {
    fn from(refused: FramingRefused) -> Missed {
        Missed::Framing(refused)
    }
}

impl From<BackendRefused> for Missed {
    fn from(refused: BackendRefused) -> Missed {
        Missed::Backend(refused)
    }
}

/// One puppet, performed into whatever surface the backend was built on.
///
/// **It holds no window.** Everything here runs with the headless backend
/// beside a real one, which is what lets the tests at the foot of this file
/// drive a resize and a frame with no display present.
struct Viewer {
    runtime: Runtime,
    prepared: PreparedPuppet,
    stage: RenderStage,
    backend: WgpuBackend,
    content: Content,
    /// The extent [`Viewer::resized`] last sized the backend for, and the one
    /// every frame is recorded at. `None` until a size has arrived, and again
    /// whenever the window has no area to draw into.
    extent: Option<Extent>,
}

impl Viewer {
    /// Install a puppet, prepare it on the backend, and size the stage's
    /// buffers — all of it before any frame.
    fn new(puppet: Puppet, mut backend: WgpuBackend) -> Result<Viewer, BackendRefused> {
        let mut runtime = Runtime::install(puppet);
        // Stage 1 onward, at rest, so that the box the framing is fitted to is
        // the puppet rather than whatever the pose buffers happened to hold.
        runtime.advance(Timestep::seconds(0.0).expect("zero is a legal timestep"));

        let prepared = PreparedPuppet::of(&runtime);
        backend.prepare(&prepared, runtime.puppet())?;

        let mut stage = RenderStage::new();
        stage.reserve_for(&prepared);

        let content = Content::of(&prepared, &runtime);
        Ok(Viewer {
            runtime,
            prepared,
            stage,
            backend,
            content,
            extent: None,
        })
    }

    /// The window changed size.
    ///
    /// **This is the only thing that sizes the backend**, and it is an event
    /// rather than something a frame does for itself: every target, bind group
    /// and frame buffer is replaced here, and doing that inside `submit` would
    /// be a texture creation in the frame loop
    /// ([I5](../../../docs/invariants.md)).
    ///
    /// A window with no area is not sized for and not drawn. Nothing is wrong
    /// with it — it is minimised — and configuring a surface at zero is a
    /// validation failure rather than an empty frame.
    fn resized(&mut self, extent: Extent) {
        if extent.width == 0 || extent.height == 0 {
            self.extent = None;
            return;
        }
        self.backend.size_for(extent);
        self.extent = Some(extent);
    }

    /// Advance the puppet by one step and present a frame of it.
    ///
    /// Returns `Ok(())` having drawn nothing when there is no extent to draw
    /// into, which is a minimised window rather than a failure.
    fn draw(&mut self, step: Timestep) -> Result<(), Missed> {
        let Some(extent) = self.extent else {
            return Ok(());
        };
        self.runtime.advance(step);

        {
            let mut recorder = self.stage.begin_frame(fit(self.content, extent))?;
            recorder.record(&self.prepared, self.runtime.pose().posed_tree());
        }
        self.backend.submit(&self.stage.frame())?;
        self.backend.present()?;
        Ok(())
    }
}

/// The winit side: a window, the surface made from it, and the viewer behind
/// it.
///
/// Split from [`Viewer`] so that everything above this point is testable with
/// no window system present, which is most of what this file can honestly
/// assert about itself.
struct Application {
    /// Taken when the window arrives. winit asks for the graphics context to
    /// be built on the first `resumed`, not before it.
    puppet: Option<Puppet>,
    window: Option<Arc<Window>>,
    viewer: Option<Viewer>,
    last: Instant,
    failed: bool,
}

impl Application {
    /// Report, and stop. Nothing about a failure reaches the surface.
    fn give_up(&mut self, event_loop: &ActiveEventLoop, what: &str) {
        eprintln!("viewer: {what}");
        self.failed = true;
        event_loop.exit();
    }
}

impl ApplicationHandler for Application {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let Some(puppet) = self.puppet.take() else {
            return;
        };

        let window = match event_loop.create_window(window_attributes()) {
            Ok(window) => Arc::new(window),
            Err(error) => return self.give_up(event_loop, &format!("no window: {error}")),
        };

        // **The instance is the crate's**, so the backend set stays pinned —
        // Windows away from Vulkan, which crashed on the machine the spike
        // measured (`docs/stack.md`). The surface is made here, from the
        // application's own window, and handed over.
        let instance = rigel_wgpu::instance();
        let surface = match instance.create_surface(Arc::clone(&window)) {
            Ok(surface) => surface,
            Err(error) => return self.give_up(event_loop, &format!("no surface: {error}")),
        };
        let backend = match WgpuBackend::presenting(&instance, surface) {
            Ok(backend) => backend,
            Err(refused) => return self.give_up(event_loop, &format!("no backend: {refused:?}")),
        };
        let mut viewer = match Viewer::new(puppet, backend) {
            Ok(viewer) => viewer,
            Err(refused) => {
                return self.give_up(
                    event_loop,
                    &format!("the puppet does not prepare: {refused:?}"),
                );
            }
        };

        let size = window.inner_size();
        viewer.resized(Extent {
            width: size.width,
            height: size.height,
        });
        self.viewer = Some(viewer);
        self.window = Some(window);
        self.last = Instant::now();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. }
                if event.state.is_pressed()
                    && event.logical_key == Key::Named(NamedKey::Escape) =>
            {
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                if let Some(viewer) = &mut self.viewer {
                    viewer.resized(Extent {
                        width: size.width,
                        height: size.height,
                    });
                }
            }
            WindowEvent::RedrawRequested => {
                let elapsed = self.last.elapsed().as_secs_f64().min(LONGEST_STEP);
                self.last = Instant::now();
                let step =
                    Timestep::seconds(elapsed).expect("an elapsed time is finite and rising");
                if let Some(viewer) = &mut self.viewer
                    && let Err(missed) = viewer.draw(step)
                {
                    // Reported here and nowhere else. The surface keeps the
                    // last frame it was given.
                    eprintln!("viewer: no frame this time: {missed:?}");
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        // The puppet is being performed, so the next frame is always due.
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

#[cfg(test)]
mod tests {
    //! What this file can honestly say about itself with no window open.
    //!
    //! **There is no DOM here**, so `scripts/ui-assertions.md`'s patterns do
    //! not apply; what transfers is the principle they rest on — assert on
    //! structure, never on pixels (`.claude/rules/testing.md`). Three things
    //! turn out to be structural: what the viewer asks the window system for,
    //! what its framing does to a known point, and that its resize path is
    //! what keeps a frame from being refused.
    //!
    //! **What is deliberately left to the gate:** whether the frame looks
    //! right. Draw order, a mask's restriction, a group blending as a group
    //! and a `multiply` darkening what is beneath it are claims about pixels,
    //! and this project gates those rather than parsing a screenshot with a
    //! model (`docs/testing.md`).

    use super::*;

    const EXTENT: Extent = Extent {
        width: 400,
        height: 200,
    };

    fn square() -> Content {
        Content {
            min: [-10.0, -10.0],
            max: [10.0, 10.0],
        }
    }

    /// The window carries no decoration and no opacity of its own.
    ///
    /// Live's render surface is a bare, alpha-carrying window and the toolkit
    /// has no access to it, which is what makes
    /// [I2](../../../docs/invariants.md) structural rather than remembered
    /// (`docs/stack.md`). A title bar would be the window system drawing over
    /// the thing the stream shows.
    #[test]
    fn the_window_is_decoration_free_and_carries_alpha() {
        let attributes = window_attributes();
        assert!(!attributes.decorations, "a decorated render surface");
        assert!(attributes.transparent, "a render surface without alpha");
        assert!(!attributes.blur, "a blur is the compositor drawing into it");
    }

    /// The fit centres the content and scales both axes alike.
    #[test]
    fn the_fit_centres_the_content_in_the_extent() {
        let framing = fit(square(), EXTENT);
        framing.accept().expect("a finite framing");

        let centre = framing.to_surface.place([0.0, 0.0]);
        assert_eq!(centre, [200.0, 100.0]);

        let [[x_scale, shear_x], [shear_y, y_scale]] = framing.to_surface.linear;
        assert_eq!(x_scale, y_scale, "an aspect the window's shape decided");
        assert_eq!([shear_x, shear_y], [0.0, 0.0], "a shear nobody asked for");
    }

    /// The content lands inside the extent, with the margin around it.
    #[test]
    fn the_fit_puts_the_content_inside_the_extent() {
        let framing = fit(square(), EXTENT);
        let top_left = framing.to_surface.place([-10.0, -10.0]);
        let bottom_right = framing.to_surface.place([10.0, 10.0]);

        // The shorter side is what a uniform scale is taken from: 200 pixels
        // over 20 units of content, less the margin.
        assert_eq!(bottom_right[1] - top_left[1], 200.0 * MARGIN);
        assert_eq!(bottom_right[0] - top_left[0], 200.0 * MARGIN);
        for near in top_left {
            assert!(near >= 0.0, "content off the near edge");
        }
        assert!(bottom_right[0] <= EXTENT.width as f32);
        assert!(bottom_right[1] <= EXTENT.height as f32);
    }

    /// The viewer introduces no flip.
    ///
    /// Puppet space has `+y` downward and so do a surface's pixels (`CONV-3`,
    /// `CONV-8`). Every other assertion in this file passes unchanged against
    /// a viewer that renders the puppet upside down, which is the reason this
    /// one is written separately.
    #[test]
    fn the_fit_introduces_no_flip() {
        let framing = fit(square(), EXTENT);
        let above = framing.to_surface.place([0.0, -5.0]);
        let below = framing.to_surface.place([0.0, 5.0]);
        assert!(below[1] > above[1], "the viewer flipped the puppet");

        let left = framing.to_surface.place([-5.0, 0.0]);
        let right = framing.to_surface.place([5.0, 0.0]);
        assert!(right[0] > left[0], "the viewer mirrored the puppet");
    }

    /// A degenerate box still produces a framing a frame can be begun with.
    #[test]
    fn a_puppet_that_draws_a_point_still_frames() {
        let point = Content {
            min: [3.0, 3.0],
            max: [3.0, 3.0],
        };
        fit(point, EXTENT).accept().expect("a finite framing");
    }

    /// A puppet, on the noop device, with no window anywhere.
    fn headless(name: &str) -> Viewer {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("rigel-format")
            .join("tests")
            .join("fixtures")
            .join(name);
        let puppet = rigel_format::load(&path)
            .unwrap_or_else(|rejection| panic!("{name} does not load: {rejection}"))
            .puppet;
        let backend = WgpuBackend::headless().expect("the noop device");
        Viewer::new(puppet, backend).expect("the puppet prepares")
    }

    fn step() -> Timestep {
        Timestep::seconds(1.0 / 60.0).expect("a sixtieth of a second")
    }

    /// **The resize path is what keeps a frame from being refused.**
    ///
    /// A frame at an extent the backend was not sized for is refused rather
    /// than reallocated for, because reallocating inside `submit` is a texture
    /// creation in the frame loop ([I5](../../../docs/invariants.md)). So the
    /// viewer's `Resized` handling is load-bearing, and the control below says
    /// the assertion is not vacuous: the same frame, at an extent nothing
    /// sized for, **is** refused.
    #[test]
    fn a_frame_after_a_resize_still_submits() {
        let mut viewer = headless("render-variety.rigel2d");
        viewer.resized(Extent {
            width: 320,
            height: 240,
        });
        viewer.draw(step()).expect("a frame at the first extent");

        viewer.resized(Extent {
            width: 800,
            height: 600,
        });
        viewer.draw(step()).expect("a frame at the second extent");
    }

    /// The control for the test above: the extent is what is load-bearing.
    #[test]
    fn a_frame_at_an_extent_nothing_sized_for_is_refused() {
        let mut viewer = headless("render-variety.rigel2d");
        viewer.resized(Extent {
            width: 320,
            height: 240,
        });
        viewer.draw(step()).expect("a frame at the sized extent");

        // What the viewer would be doing if `Resized` reached the framing and
        // not the backend — the one mistake this file exists to not make.
        viewer.extent = Some(Extent {
            width: 800,
            height: 600,
        });
        assert_eq!(
            viewer.draw(step()),
            Err(Missed::Backend(BackendRefused::OutOfResources)),
        );
    }

    /// A window with no area is not sized for and not drawn.
    #[test]
    fn a_window_with_no_area_is_not_drawn() {
        let mut viewer = headless("one-part.rigel2d");
        viewer.resized(Extent {
            width: 640,
            height: 480,
        });
        viewer.resized(Extent {
            width: 0,
            height: 480,
        });
        assert_eq!(viewer.extent, None);
        viewer
            .draw(step())
            .expect("a minimised window is not a fault");
    }

    /// The fit is taken from what the puppet draws.
    #[test]
    fn the_content_box_covers_what_is_drawn() {
        let viewer = headless("y-pair.rigel2d");
        let content = viewer.content;
        assert!(content.min[0] < content.max[0]);
        assert!(content.min[1] < content.max[1]);
        for axis in 0..2 {
            assert!(content.min[axis].is_finite());
            assert!(content.max[axis].is_finite());
        }
    }
}
