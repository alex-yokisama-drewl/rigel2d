//! The render stage — `DRAW-`, `CNT-`, `WARM-`, `LOOP-`, `SURF-` and `CONV-`
//! in `docs/requirements/platform-acceptance.md`.
//!
//! Written from those criteria and from `docs/evaluation.md` *7. Render*,
//! `docs/runtime.md` and `docs/requirements/platform.md`, **without sight of
//! an implementation** — the rule, not a circumstance of the day
//! (`docs/testing.md`, *Who writes what*). When the first of these were
//! written every body in `crates/rigel-runtime/src/render` was
//! `unimplemented!()`, so every one of them failed, and that is what confirmed
//! them: a criterion is confirmed by a test that is written and fails for the
//! stated reason (`.claude/rules/testing.md`).
//!
//! **The stage is built now, and this module is green**, so a failure here is
//! a finding about the build rather than the expected reading. What does not
//! change with it is who may write and who may edit: a test added to this
//! module is still written blind, and an author who has read the stage is the
//! one person who must not be the one to change one.
//!
//! **An acceptance test that seems wrong is a finding, not an obstacle**
//! (`docs/testing.md`), and the implementer is the one person who must not be
//! the one to change it.
//!
//! # What this module does not carry
//!
//! **Gates.** `DRAW-5` (grouping changes the picture), `DRAW-12`'s seam half
//! and `CONV-6` (premultiplied alpha, measured at an output boundary) are for
//! a person to look at. They are named here so that reading this module tells
//! you what it does **not** assert.
//!
//! **Criteria whose fixtures did not exist.** The render corpus
//! `platform-acceptance.md` names was built after the first pass over this
//! module, and every criterion that had been waiting on one is written at the
//! end of the file, under *what the render corpus unblocked*. What is still
//! unbuilt is what that document's fixture table marks as unbuilt —
//! `blend-modes`, `late-blend` and `opacity-driven` — each with a row saying
//! which narrower assertion stands in for it and on which fixture, and each
//! standing in here: `WARM-2` and `WARM-3` on `rigged` and `one-part`,
//! `WARM-6` on `rigged:opacity-multi`.
//!
//! **The structural halves of `WARM-4`, `WARM-5` and `SURF-7` are not here
//! either**, and cannot be. That the runtime holds no `Backend` at all, and
//! that recording is reachable only through what beginning a frame returns,
//! are claims about what a caller *can write* rather than about what a run
//! does — and a test exercises the calls somebody wrote and is silent about
//! the ones they did not. They live in `scripts/no-backend-in-the-runtime.sh`
//! and `scripts/recording-only-through-begin-frame.sh`, with the other gate-5
//! lints. Each test says in its own comment what it can and cannot see
//! without them.
//!
//! # Two things every test here depends on
//!
//! **The expectation comes from the puppet, never from the stage.** The drawn
//! order is derived by walking `rigel_format`'s own tree in this module, not
//! read from `PreparedPuppet::draw_order`, because an expectation taken from
//! the thing under test establishes only that the build agrees with itself
//! (`DET-4`'s reason).
//!
//! **A frame is borrowed from the stage that recorded it.** `record` borrows
//! mutably and `frame()` immutably, so the shape throughout is record, then
//! copy out of the frame what the assertion needs.

use std::collections::HashMap;

use rigel_format::{BlendMode, Id, Puppet};
use rigel_runtime::counted::{
    Arrangement, Cadence, Condition, Counted, Dimension, Driver, Independence, Reading, Readings,
};
use rigel_runtime::render::{
    AlphaMode, Backend, BackendRefused, ColourSpace, Command, DeviceCounters, Extent,
    FrameCounters, Framing, FramingRefused, PreparedPuppet, RenderStage, SurfaceFormat,
    SurfaceRefused, SurfaceRequirements, SurfaceTransform, Target,
};
use rigel_runtime::{NodeHandle, Runtime, SceneEvent};

use crate::support;

// ------------------------------------------------------------- scaffolding

/// A framing with no flip, no pan and no zoom, for the criteria that are not
/// about the mapping.
///
/// **Written out rather than defaulted.** There is no `Default` on `Framing`
/// and there must not be (`CONV-9`): a default transform used when the
/// application supplies none is a camera with the question begged. Every test
/// here supplies one, which is the point.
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

/// A second framing, committed here: a two-times zoom, a pan, and a different
/// extent. `CONV-8` compares the emitted positions under this against the
/// hand-derived images of the same points.
fn second_framing() -> Framing {
    Framing {
        to_surface: SurfaceTransform {
            linear: [[2.0, 0.0], [0.0, 2.0]],
            translation: [100.0, -40.0],
        },
        extent: Extent {
            width: 1280,
            height: 720,
        },
    }
}

/// A runtime, its prepared puppet and a stage, for one fixture.
struct Rendering {
    runtime: Runtime,
    prepared: PreparedPuppet,
    stage: RenderStage,
}

fn rendering(name: &str) -> Rendering {
    let runtime = support::installed(name);
    let prepared = PreparedPuppet::of(&runtime);
    let mut stage = RenderStage::new();
    stage.reserve_for(&prepared);
    Rendering {
        runtime,
        prepared,
        stage,
    }
}

impl Rendering {
    /// One frame at a stated framing, with the pass advanced first.
    fn frame_at(&mut self, framing: Framing) {
        self.runtime.advance(support::frame());
        let mut recorder = self
            .stage
            .begin_frame(framing)
            .expect("a finite framing begins a frame");
        recorder.record(&self.prepared, self.runtime.pose().posed_tree());
    }

    /// The commands of the frame just recorded, copied out.
    fn commands(&self) -> Vec<Command> {
        self.stage.frame().commands().to_vec()
    }

    /// The nodes drawn, in stream order.
    fn drawn(&self) -> Vec<NodeHandle> {
        self.stage
            .frame()
            .commands()
            .iter()
            .filter_map(Command::as_draw)
            .map(|draw| draw.node)
            .collect()
    }

    /// The identifiers of the nodes drawn, in stream order.
    fn drawn_ids(&self) -> Vec<Id> {
        self.drawn()
            .into_iter()
            .map(|node| self.runtime.node_id(node))
            .collect()
    }
}

/// A generated workload, loaded and installed.
///
/// Moved to `support.rs` when a second module needed it, and left here as the
/// name this module's tests already call. Nothing about what it does changed.
fn workload(declared: rigel_workload::Dimensions, label: &str) -> (Runtime, support::Scratch) {
    support::workload(declared, label)
}

/// The same, as a [`Rendering`].
fn workload_rendering(
    declared: rigel_workload::Dimensions,
    label: &str,
) -> (Rendering, support::Scratch) {
    let (runtime, scratch) = workload(declared, label);
    let prepared = PreparedPuppet::of(&runtime);
    let mut stage = RenderStage::new();
    stage.reserve_for(&prepared);
    (
        Rendering {
            runtime,
            prepared,
            stage,
        },
        scratch,
    )
}

/// The tree's preorder walk, **derived from the stored puppet** — children in
/// their stored order, under the root the file names.
///
/// Not from `PreparedPuppet::draw_order`, which is the thing under test.
fn preorder(puppet: &Puppet) -> Vec<Id> {
    let mut children: HashMap<Id, Vec<Id>> = HashMap::new();
    for node in &puppet.nodes {
        children.entry(node.parent).or_default().push(node.id);
    }
    let mut out = Vec::new();
    let mut stack = vec![puppet.root];
    while let Some(id) = stack.pop() {
        out.push(id);
        if let Some(kids) = children.get(&id) {
            for kid in kids.iter().rev() {
                stack.push(*kid);
            }
        }
    }
    out
}

/// Every node named as some node's mask source — the parts a frame must not
/// draw (`DRAW-9`).
fn mask_sources(puppet: &Puppet) -> Vec<Id> {
    puppet
        .nodes
        .iter()
        .flat_map(|node| node.body.masks().iter().map(|mask| mask.source))
        .collect()
}

/// Every node that draws: a part, by the format's own per-kind declaration.
fn drawing_nodes(puppet: &Puppet) -> Vec<Id> {
    puppet
        .nodes
        .iter()
        .filter(|node| matches!(node.body, rigel_format::NodeBody::Part(_)))
        .map(|node| node.id)
        .collect()
}

/// What `DRAW-1`'s expectation is: the preorder walk, keeping the parts, minus
/// the parts a mask names.
fn expected_drawn(puppet: &Puppet) -> Vec<Id> {
    let draws = drawing_nodes(puppet);
    let masks = mask_sources(puppet);
    preorder(puppet)
        .into_iter()
        .filter(|id| draws.contains(id) && !masks.contains(id))
        .collect()
}

/// A backend that records what it was asked to do and does nothing.
///
/// **Implemented here, outside the crate**, which is the point of `Backend`
/// being a trait: an assertion about what a submission does is then not an
/// assertion about `rigel-runtime`'s own stub. It needs no device, which is
/// the condition *GPU resource creations* and *bytes uploaded* can meet and
/// *no backend at all* is not (`CNT-1`).
#[derive(Default)]
struct Recording {
    counters: DeviceCounters,
    submissions: u64,
}

impl Backend for Recording {
    fn configure(&mut self, offered: &SurfaceRequirements) -> Result<(), SurfaceRefused> {
        SurfaceRequirements::accept(offered)
    }

    fn prepare(
        &mut self,
        prepared: &PreparedPuppet,
        puppet: &Puppet,
    ) -> Result<(), BackendRefused> {
        self.counters.pipelines_prepared += prepared.prepared().len() as u64;
        self.counters.resource_creations += prepared.prepared().len() as u64;
        // **The payloads reach the device here**, which is what makes *bytes
        // uploaded* a quantity this stub can report at all. Added when
        // `CNT-1` became enumerated: the criterion asks for the figure under
        // *a backend and never a real GPU*, and a stub that uploads nothing
        // reports the zero the criterion's own wording calls wrong — *none
        // reading zero merely because nothing was submitted*.
        //
        // One upload per **texture**, not per part: parts sharing one texture
        // leave this unchanged (`docs/concerns/performance.md`, *Memory and
        // loading*), which a sum over the payloads gets right by construction.
        self.counters.bytes_uploaded += puppet
            .textures
            .iter()
            .map(|texture| texture.payload.len() as u64)
            .sum::<u64>();
        Ok(())
    }

    fn release(&mut self, _prepared: &PreparedPuppet) {}

    fn submit(&mut self, _frame: &rigel_runtime::render::Frame<'_>) -> Result<(), BackendRefused> {
        self.submissions += 1;
        Ok(())
    }

    fn present(&mut self) -> Result<(), BackendRefused> {
        Ok(())
    }

    fn counters(&self) -> DeviceCounters {
        self.counters
    }
}

// ------------------------------------------- A. what reaches the frame

/// `DRAW-1`: draw order is the tree's preorder walk, with the mask parts
/// removed.
///
/// The expectation is walked out of the stored puppet here, so a build that
/// sorted the drawn parts by identifier or grouped them by texture to save
/// binds fails — both invisible on a puppet whose parts do not overlap and
/// wrong on every puppet that does, which is every real one. `rigged` carries
/// a part acting as a mask, so the walk taken whole is the **wrong**
/// expectation and this row needs the subtraction.
#[test]
fn draw_1_draw_order_is_the_trees_walk_without_the_mask_parts() {
    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());
    let expected = expected_drawn(rendering.runtime.puppet());
    assert_eq!(
        rendering.drawn_ids(),
        expected,
        "the drawn sequence is the preorder walk minus the parts a mask names"
    );
    assert!(
        !expected.is_empty(),
        "the fixture draws something, or this row asserts nothing"
    );
}

/// `DRAW-1`, second half: reversing sibling order reverses the drawn order.
#[test]
fn draw_1_reversing_siblings_reverses_the_drawn_order() {
    let puppet = support::puppet("rigged");
    let mut reversed = puppet.clone();
    reversed.nodes.reverse();

    let mut first = rendering("rigged");
    first.frame_at(plain_framing());
    let before = first.drawn_ids();

    let runtime = Runtime::install(reversed.clone());
    let prepared = PreparedPuppet::of(&runtime);
    let mut stage = RenderStage::new();
    stage.reserve_for(&prepared);
    let mut recorder = stage
        .begin_frame(plain_framing())
        .expect("a finite framing begins a frame");
    recorder.record(&prepared, runtime.pose().posed_tree());
    let after: Vec<Id> = stage
        .frame()
        .commands()
        .iter()
        .filter_map(Command::as_draw)
        .map(|draw| runtime.node_id(draw.node))
        .collect();

    assert_eq!(
        after,
        expected_drawn(&reversed),
        "the drawn order follows the tree's new order"
    );
    assert_ne!(
        before, after,
        "the fixture's order is not its own reverse, or this row asserts nothing"
    );
}

/// `DRAW-2`: the drawn sequence **equals** the walk at every frame, whatever
/// is driving the puppet — because nothing is culled.
///
/// Equality and not a subsequence: a part outside the visible extent, a part
/// entirely covered by another and a part at **zero opacity** are all drawn
/// (`docs/evaluation.md`, *Nothing is culled*). The window drives every
/// parameter to both ends of its declared range, which takes the opacity
/// binding `rigged` carries through zero.
///
/// **Wrong build:** skips a part at zero opacity — the tempting case and the
/// worst of the three, since a fade passes *through* zero on every rig that
/// has one, so the draw-call counter would flicker frame to frame and its
/// ceiling would be a ceiling over whichever pose the baseline captured.
#[test]
fn draw_2_the_drawn_sequence_does_not_depend_on_the_pose() {
    let mut rendering = rendering("rigged");
    let expected = expected_drawn(rendering.runtime.puppet());
    let parameters: Vec<Id> = rendering
        .runtime
        .puppet()
        .parameters
        .iter()
        .map(|p| p.id)
        .collect();

    for end in [0.0f64, 1.0] {
        for parameter in &parameters {
            let puppet = rendering.runtime.puppet();
            let axes = puppet
                .parameters
                .iter()
                .find(|p| p.id == *parameter)
                .expect("the parameter is the puppet's")
                .axes
                .len();
            let Some(handle) = rendering.runtime.parameter(*parameter) else {
                continue;
            };
            let at: Vec<f64> = (0..axes).map(|_| end).collect();
            // A parameter with another base driver refuses, which is not this
            // row's subject: what it needs is that *some* parameter moves.
            let _ = rendering.runtime.drive_parameter(handle, &at);
        }
        rendering.frame_at(plain_framing());
        assert_eq!(
            rendering.drawn_ids(),
            expected,
            "nothing is culled: the drawn sequence is the same at every pose"
        );
    }
}

/// `DRAW-9`: a part serving as a mask is not itself drawn, at any frame.
#[test]
fn draw_9_a_mask_part_is_never_drawn() {
    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());
    let sources = mask_sources(rendering.runtime.puppet());
    assert!(
        !sources.is_empty(),
        "the fixture carries a mask, or this row asserts nothing"
    );
    for source in sources {
        assert!(
            !rendering.drawn_ids().contains(&source),
            "a part serving as a mask defines a region and does not draw: {source:?}"
        );
    }
}

/// `DRAW-4`: a composite's children target something other than the surface,
/// and exactly one composition of that target follows them.
///
/// `rigged`'s root composite carries an opacity below one, so it is not
/// flattened (`DRAW-16`) and the frame must open a pass for it.
///
/// **Wrong build:** draws the children straight to the surface, which is
/// indistinguishable from the requirement on any puppet whose parts do not
/// overlap.
#[test]
fn draw_4_a_composite_opens_a_pass_and_composites_it_back_once() {
    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());
    let commands = rendering.commands();

    let opened: Vec<_> = commands.iter().filter_map(Command::as_pass).collect();
    assert!(
        !opened.is_empty(),
        "`rigged`'s root composite carries an opacity below one, so it is not flattened"
    );
    for pass in opened {
        assert!(
            !pass.target.is_surface(),
            "a pass opens a buffer, never the surface"
        );
        assert!(
            commands
                .iter()
                .filter_map(Command::as_draw)
                .any(|draw| draw.target == pass.target),
            "the children draw into the buffer the pass opened"
        );
        let back = commands
            .iter()
            .filter_map(Command::as_compose)
            .filter(|compose| compose.source == pass.target && compose.target == pass.into)
            .count();
        assert_eq!(
            back, 1,
            "exactly one composition back, at the composite's own position"
        );
    }
}

/// `DRAW-16`: a composite is flattened at install, or never — and never per
/// frame.
///
/// `one-part`'s root composite can reach no mask, no blend mode but `normal`
/// and no opacity but fully opaque, so it has nothing for an offscreen pass to
/// do. `rigged`'s carries an opacity below one, so it does.
///
/// **The clause that matters is the third.** Driving `rigged`'s composite
/// opacity to exactly one must leave the pass in place: deciding per frame
/// makes the offscreen-pass counter pose-dependent, which is culling arriving
/// by a second route and past every criterion written against the first.
#[test]
fn draw_16_a_composite_is_flattened_at_install_or_never() {
    let mut flat = rendering("one-part");
    flat.frame_at(plain_framing());
    assert_eq!(
        FrameCounters::of(&flat.stage.frame()).offscreen_passes,
        0,
        "a composite that can reach nothing is flattened at install"
    );

    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());
    let with_pass = FrameCounters::of(&rendering.stage.frame()).offscreen_passes;
    assert!(
        with_pass > 0,
        "a composite carrying an opacity below one is not flattened"
    );

    // Drive every parameter to both ends. Whatever that does to the
    // composite's composed opacity — including landing it at exactly one —
    // the pass stays.
    let parameters: Vec<Id> = rendering
        .runtime
        .puppet()
        .parameters
        .iter()
        .map(|p| p.id)
        .collect();
    for end in [0.0f64, 1.0] {
        for parameter in &parameters {
            if let Some(handle) = rendering.runtime.parameter(*parameter) {
                let _ = rendering.runtime.drive_parameter(handle, &[end]);
            }
        }
        rendering.frame_at(plain_framing());
        assert_eq!(
            FrameCounters::of(&rendering.stage.frame()).offscreen_passes,
            with_pass,
            "flattening is decided from what the puppet can reach, never from what a frame holds"
        );
    }
}

/// `DRAW-13`: opacity and blend mode reach the frame from the node that
/// carries them, and a node carrying neither is opaque and `normal`.
///
/// `rigged` gives its root composite `screen` at an opacity below one and its
/// face part `multiply` at a different one, so no two nodes carry the same
/// pair and a build holding one of either per puppet has nowhere to put what
/// the file carries.
#[test]
fn draw_13_opacity_and_blend_mode_come_from_the_node_that_carries_them() {
    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());
    let commands = rendering.commands();

    for draw in commands.iter().filter_map(Command::as_draw) {
        let id = rendering.runtime.node_id(draw.node);
        let node = rendering
            .runtime
            .puppet()
            .nodes
            .iter()
            .find(|n| n.id == id)
            .expect("the drawn node is the puppet's");
        let stored = node.body.opacity().unwrap_or(rigel_format::DEFAULT_OPACITY);
        assert_eq!(
            draw.opacity, stored as f32,
            "the draw carries this node's own opacity; a node carrying none is fully opaque"
        );
        let state = rendering.prepared.render_state(draw.state);
        assert_eq!(
            &state.blend,
            node.body.blend_mode().unwrap_or(&BlendMode::Normal),
            "the draw is drawn with this node's own blend mode; absent is `normal`"
        );
    }
}

/// `DRAW-14`: an unfamiliar blend mode is drawn as `normal`.
///
/// Asserted as the **same prepared render state** as a part carrying no
/// `blend_mode` at all, which is what makes *as though the field were absent*
/// checkable rather than asserted. Not the guess the unfamiliar-value rule
/// forbids: it is behaving as though the field were absent, which is what
/// inert means for this field.
///
/// **Wrong build:** refuses the file, or drops the part — either of which
/// loses art on a stream where a shaded cheek drawn plainly would have done.
#[test]
fn draw_14_an_unfamiliar_blend_mode_is_drawn_as_normal() {
    let mut rendering = rendering("rigged:future-minor-blend-unfamiliar");
    rendering.frame_at(plain_framing());
    let commands = rendering.commands();

    // The sibling is a part whose **stored** mode is `normal`, which is the
    // form an absent field decodes to. Looking for `blend_mode() == None`
    // finds nothing and panics before asserting anything: that accessor
    // returns `Some` for every kind that draws and `None` only for the kinds
    // that never do, so no drawn node can satisfy it.
    let stored_mode = |draw: &rigel_runtime::render::Draw| {
        let id = rendering.runtime.node_id(draw.node);
        rendering
            .runtime
            .puppet()
            .nodes
            .iter()
            .find(|n| n.id == id)
            .and_then(|n| n.body.blend_mode().cloned())
            .expect("a drawn node carries a blend mode")
    };
    let plain = commands
        .iter()
        .filter_map(Command::as_draw)
        .find(|draw| stored_mode(draw) == BlendMode::Normal)
        .expect("a part whose stored mode is `normal`");
    let unfamiliar = commands
        .iter()
        .filter_map(Command::as_draw)
        .find(|draw| matches!(stored_mode(draw), BlendMode::Unfamiliar(_)))
        .expect("the part carrying the token this build does not recognise");
    assert_ne!(
        unfamiliar.node, plain.node,
        "the two are different parts, or the comparison asserts nothing"
    );

    assert_eq!(
        rendering.prepared.render_state(unfamiliar.state).blend,
        BlendMode::Normal,
        "the unfamiliar token is drawn as though the field were absent"
    );
    // **The blend component, not the whole handle.** A `RenderState` carries
    // the target and whether the node is masked as well as the mode, and no
    // two parts of `rigged` agree on those — the unfamiliar one is inside the
    // root composite's pass, the plain one is masked. Comparing handles
    // therefore compares three things and fails on two that have nothing to do
    // with this row. That no **second** state is prepared for the unrecognised
    // token is `WARM-3`'s claim and is asserted there.
    assert_eq!(
        rendering.prepared.render_state(unfamiliar.state).blend,
        rendering.prepared.render_state(plain.state).blend,
        "the unfamiliar token selects the mode a part whose stored mode is `normal` selects"
    );
}

/// `DRAW-8`: the stage places geometry from the guarded quantities only, and
/// every coordinate it emits is finite.
///
/// The narrowed pose is the structural half — `PosedTree` offers the
/// accumulated transform and the evaluated vertices and offers neither the
/// composed transform nor the raw deformation offsets, so a consumer cannot
/// read a pose value from before its guard. That half is checked by the
/// compiler in `render/shapes.rs`; this is the behavioural half.
#[test]
fn draw_8_every_emitted_coordinate_is_finite() {
    for name in ["rigged", "one-part", "rigged:opacity-multi"] {
        let mut rendering = rendering(name);
        rendering.frame_at(plain_framing());
        for vertex in rendering.stage.frame().all_geometry() {
            assert!(
                vertex[0].is_finite() && vertex[1].is_finite(),
                "{name}: every placed vertex is finite, on every path and for every file"
            );
        }
    }
}

/// `DRAW-10`, structural half: a node's masks reach the frame as entries, each
/// carrying its own source and its own inversion.
///
/// `rigged:masked-pair` carries two masks naming two different parts with one
/// inverted. **The sample-point half of `DRAW-10` and `DRAW-11` is not here**
/// — it needs the committed points `platform-acceptance.md`'s `masked:two` and
/// `masked:inverted` rows specify, and those fixtures are not built.
#[test]
fn draw_10_a_nodes_masks_reach_the_frame_as_entries_with_their_own_inversion() {
    let mut rendering = rendering("rigged:masked-pair");
    rendering.frame_at(plain_framing());
    let commands = rendering.commands();

    let masked = rendering
        .runtime
        .puppet()
        .nodes
        .iter()
        .find(|node| node.body.masks().len() > 1)
        .expect("the fixture carries a node with more than one mask");
    let draw = commands
        .iter()
        .filter_map(Command::as_draw)
        .find(|draw| rendering.runtime.node_id(draw.node) == masked.id)
        .expect("the masked node draws");

    let frame = rendering.stage.frame();
    let restriction = frame.restriction(draw.masks);
    let got: Vec<(Id, bool)> = restriction
        .masks()
        .iter()
        .map(|entry| (rendering.runtime.node_id(entry.source), entry.invert))
        .collect();
    let want: Vec<(Id, bool)> = masked
        .body
        .masks()
        .iter()
        .map(|mask| (mask.source, mask.invert))
        .collect();
    assert_eq!(
        got, want,
        "each entry carries its own source and its own inversion — inverting one inverts only that one"
    );
}

// ---------------------------------------------- B. the counters

/// Every quantity `platform.md`'s table names that is asserted under one
/// condition.
///
/// **Enumerated from [`Counted::ALL`], never from a list kept here**, which is
/// the whole of what `CNT-1` asks and the whole of what this module used to
/// get wrong: its assertions were four hand-written lines over the draw-side
/// quantities, and five rows the table grew had no counter anywhere with
/// nothing to say so.
fn under(condition: Condition) -> Vec<Counted> {
    Counted::ALL
        .iter()
        .copied()
        .filter(|quantity| quantity.condition() == condition)
        .collect()
}

/// Asserts one quantity is reported, by what its [`Reading`] says it is.
///
/// A quantity reading [`Reading::NoOperationYet`] is **not** passed over
/// quietly: `cnt_1_a_quantity_with_no_operation_is_recorded_as_not_written`
/// holds every one of them against the document that records the gap.
fn reported(quantity: Counted, readings: &Readings) {
    match quantity.read(readings) {
        Reading::Counted(value) => assert!(
            value > 0,
            "{} is absent, or reads zero merely because nothing was submitted",
            quantity.name()
        ),
        Reading::MustBeZero(value) => assert_eq!(
            value,
            0,
            "{} is non-zero, which is a defect rather than a regression",
            quantity.name()
        ),
        Reading::NoOperationYet { .. } => {}
    }
}

/// `CNT-1`: every per-frame quantity is reported, each under the condition it
/// can actually meet — and the two conditions are not the same claim.
///
/// The stream-derived group meets the stronger one: **no backend in the
/// process at all**, since counting is reading what the pass and the stream
/// already carry. This test constructs none.
///
/// **Table-driven, enumerated from the table rather than from a list kept
/// here** — [`Counted`] is `platform.md`'s *How this is verified* transcribed,
/// and a quantity added to it with no counter behind it does not compile. What
/// this test adds on top of the compiler is that each one is **reported**: a
/// counter wired to nothing reads zero and builds perfectly.
///
/// **Wrong build:** a stream-derived counter populated only once a backend has
/// run, so hosted CI reads zeros, every ceiling holds forever and the gate
/// that carries the entire budget asserts nothing.
#[test]
fn cnt_1_the_stream_derived_quantities_need_no_backend_at_all() {
    let (mut rendering, _scratch) =
        workload_rendering(rigel_workload::Dimensions::reference(), "cnt-1-reference");

    // The per-frame half, as a difference across one advance: the runtime's
    // counters are cumulative since install, and what a frame cost is what it
    // added.
    let before = rendering.runtime.counters();
    rendering.frame_at(plain_framing());
    let after = rendering.runtime.counters();

    // The per-operation half. A load and a save of a committed fixture, which
    // is a different operation from the frame above — and that is the point:
    // `CNT-6` asks for a load's work against **that load and against no
    // frame**.
    let scratch = support::Scratch::new("cnt-1-operations");
    let loaded = rigel_format::load(&support::fixture("rigged")).expect("rigged loads");
    let saved =
        rigel_format::save(&loaded.puppet, &scratch.join("rigged.rigel2d")).expect("rigged saves");

    let readings = Readings {
        frame: FrameCounters::of(&rendering.stage.frame()),
        advance: delta(before, after),
        load: loaded.counters,
        save: saved.counters,
        ..Readings::default()
    };

    for quantity in under(Condition::NoBackendAtAll) {
        reported(quantity, &readings);
    }

    // And reading the stream twice gives the same answer: nothing is consumed
    // by counting.
    assert_eq!(
        FrameCounters::of(&rendering.stage.frame()),
        readings.frame,
        "reading the stream twice gives the same answer; nothing is consumed by counting"
    );
}

/// What one advance added to the runtime's cumulative counters.
///
/// The per-frame figure, which is what the table's *Per frame* column means
/// for a quantity the pass accumulates. Written out field by field rather than
/// with a wildcard, so that a counter added to [`rigel_runtime::Counters`]
/// stops this compiling until somebody decides whether a frame's share of it
/// is what the table wants.
fn delta(
    before: rigel_runtime::Counters,
    after: rigel_runtime::Counters,
) -> rigel_runtime::Counters {
    let rigel_runtime::Counters {
        name_resolutions,
        influence_derivations,
        origin_derivations,
        points_outside_a_cage,
        joint_walks,
        joint_contributions,
        vertices_deformed,
        binding_evaluations,
    } = after;
    rigel_runtime::Counters {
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

/// `CNT-1`, the backend's half: *GPU resource creations* and *bytes uploaded*
/// are the backend's, so they are asserted against a backend with no real GPU
/// rather than against no backend at all.
///
/// Enumerated from the same table as its sibling. **Wrong test:** reading *no
/// GPU* as *no backend* for these two, which sends an implementer to put a
/// counter where the design says one must not be.
///
/// **What the backend reports here is the load's work**, not a frame's: a
/// prepared puppet is where the pipelines are compiled, and the figure a frame
/// is entitled to is zero (`WARM-1`). So *bytes uploaded* is read after a
/// submission, which is the moment a payload reaches the device.
#[test]
fn cnt_1_the_backends_quantities_need_a_backend_but_never_a_device() {
    let runtime = support::installed("rigged");
    let prepared = PreparedPuppet::of(&runtime);
    let mut backend = Recording::default();
    backend
        .configure(&SurfaceRequirements::REQUIRED)
        .expect("the required surface is accepted");
    backend
        .prepare(&prepared, runtime.puppet())
        .expect("preparing needs no device");

    let readings = Readings {
        device: backend.counters(),
        ..Readings::default()
    };
    for quantity in under(Condition::ABackendButNeverARealDevice) {
        reported(quantity, &readings);
    }
    assert!(
        readings.device.pipelines_prepared > 0,
        "the prepared set rises during load, with no real GPU anywhere"
    );
}

/// `CNT-1`, the allocator's half: *heap allocations* are the **test binary's**
/// global allocator's, so a row demanding the runtime report one would be
/// demanding a defect.
///
/// Zero across the frame loop is the figure (`CNT-5`), so what proves the
/// counter is wired cannot be the figure itself — it is the allocator's own
/// self-test, which runs in every binary that includes it precisely because a
/// peak of zero passes every bound vacuously when nobody registered one. This
/// test names that dependency and asserts the zero.
#[test]
fn cnt_1_the_allocators_quantities_are_the_binarys_and_not_the_runtimes() {
    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());

    let allocated = crate::counting::peak_bytes(|| {
        rendering.frame_at(plain_framing());
    });
    let readings = Readings {
        heap_allocations: allocated,
        ..Readings::default()
    };
    for quantity in under(Condition::TheTestBinarysGlobalAllocator) {
        reported(quantity, &readings);
    }
}

/// `CNT-1`, `CNT-6`: a quantity with **no operation to measure** is recorded
/// as a criterion not written, rather than left looking covered.
///
/// The two are *bytes retained per undo step* and *peak bytes during an
/// import*, and Studio exists in neither form. They are variants of
/// [`Counted`] like any other — leaving them out of the enumeration would be
/// the same defect one level down, an enumeration that is the table minus the
/// inconvenient rows — and each names the phrase under which
/// `platform-acceptance.md`'s *Criteria not written* carries it. **This test
/// is what makes that name a link rather than a note**: a future quantity
/// declared unmeasurable with nothing recorded against it fails here.
#[test]
fn cnt_1_a_quantity_with_no_operation_is_recorded_as_not_written() {
    let document = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("docs")
            .join("requirements")
            .join("platform-acceptance.md"),
    )
    .expect("platform-acceptance.md reads");
    let (_, not_written) = document
        .split_once("| What could not be written | What it needs |")
        .expect("the Criteria not written table");

    let readings = Readings::default();
    for quantity in Counted::ALL {
        let Reading::NoOperationYet { recorded_as } = quantity.read(&readings) else {
            continue;
        };
        assert!(
            not_written.contains(recorded_as),
            "{} has no counter and no row in Criteria not written: the table it is \
             in looks finished and is not. Expected a row naming {recorded_as:?}",
            quantity.name()
        );
    }
}

/// `CNT-2`: counting is exact, repeatable across runs and processes, and
/// cannot perturb what it counts — because there is nothing to turn on.
///
/// **There is deliberately no counting toggle.** The stream is the same stream
/// whether anything reads it, so *perturbs nothing* is a property of the
/// design rather than a comparison a test can make.
///
/// **Wrong test:** adding a toggle so that an enabled-versus-disabled
/// comparison has something to compare.
#[test]
fn cnt_2_counting_is_exact_and_repeatable() {
    let (mut first, _first_scratch) =
        workload_rendering(rigel_workload::Dimensions::reference(), "cnt-2-first");
    first.frame_at(plain_framing());
    let commands = first.commands();
    let geometry = first.stage.frame().all_geometry().to_vec();
    let counters = FrameCounters::of(&first.stage.frame());

    let (mut second, _second_scratch) =
        workload_rendering(rigel_workload::Dimensions::reference(), "cnt-2-second");
    second.frame_at(plain_framing());
    assert_eq!(
        second.commands(),
        commands,
        "the same puppet and the same framing give the same frame, command for command"
    );
    assert_eq!(
        second.stage.frame().all_geometry().to_vec(),
        geometry,
        "and the same placed geometry"
    );
    assert_eq!(
        FrameCounters::of(&second.stage.frame()),
        counters,
        "and the same counters, exactly"
    );
}

// ------------------------------- the driver mapping, and what reads a row

/// The figure a declaration gives one row of the dimension table.
///
/// **The one place a [`Dimension`] meets the generator.** `counted.rs` carries
/// the row's name and no figure, because `rigel_workload::Dimensions` is
/// already `platform.md`'s table transcribed and a second transcription is two
/// things to keep in step. The `match` is exhaustive, so a row added there
/// stops this compiling until it is read off a declaration.
fn declared(row: Dimension, of: &rigel_workload::Dimensions) -> u64 {
    match row {
        Dimension::Parts => of.parts as u64,
        Dimension::Parameters => of.parameters as u64,
        Dimension::Vertices => of.vertices as u64,
        Dimension::Bindings => of.bindings as u64,
        Dimension::MaskedComposites => of.masked_composites as u64,
        Dimension::SourceArtwork => of.textures.authored_pixels,
        Dimension::DeformerNesting => of.deformer_nesting as u64,
        Dimension::Textures => of.textures.count as u64,
    }
}

/// The base declaration `CNT-3` raises one row of at a time.
///
/// **Not `Dimensions::probe`, and the reason is a measurement.** `probe` is the
/// smallest complete declaration the generator commits to, and on it
/// *vertices deformed* is **zero on every frame**: its parts are not beneath a
/// deformer that any binding drives, so every independence claim over it would
/// be a comparison of zero with zero. This declaration is the same shape, large
/// enough that a deformer stands over art and moves it.
///
/// **It carries composites to spare**, which is what lets the *Masked
/// composites* row be raised without the *Masks and composites* row moving
/// beside it — see [`raising`], where that is the whole of how this test sees
/// the wrong build `CNT-3` names.
fn cnt_3_base() -> rigel_workload::Dimensions {
    let mut declaration = rigel_workload::Dimensions::probe();
    declaration.name = String::from("cnt-3-base");
    declaration.parts = 12;
    declaration.nodes = 30;
    declaration.composites = 6;
    declaration.mask_references = 3;
    declaration.masked_composites = 1;
    declaration.non_normal_blend_modes = 3;
    declaration.chain_deformers = 3;
    declaration.deformer_nesting = 2;
    declaration.vertices = 600;
    declaration.triangles = 800;
    declaration.parameters = 12;
    declaration.two_dimensional_parameters = 3;
    declaration.bindings = 36;
    declaration.opacity_bindings = 9;
    declaration.selector_group = 3;
    declaration.channel_mappings = 3;
    declaration.physics_nodes = 3;
    declaration.physics_outputs = 1;
    declaration.textures.count = 4;
    declaration.textures.authored_pixels = 160_000;
    declaration
}

/// The same declaration with one row raised — and with whatever else has to
/// move for that row to move at all, and nothing more.
///
/// Each arm says what else moves and why. **What a row cannot do is take its
/// increase out of another row**: raising *Parts* without raising *Nodes*
/// would take the parts out of the deformers, which is two rows moving in
/// opposite directions and an independence claim asserting neither.
fn raising(row: Dimension, from: &rigel_workload::Dimensions) -> rigel_workload::Dimensions {
    let mut raised = from.clone();
    raised.name = format!("{}-{}", from.name, row.row().replace(' ', "-"));
    match row {
        // *Nodes* with it, so the deformer count is untouched: that row is
        // what fixes how many deformers there are.
        Dimension::Parts => {
            raised.parts += 6;
            raised.nodes += 6;
        }
        Dimension::Parameters => raised.parameters += 12,
        Dimension::Vertices => raised.vertices *= 2,
        Dimension::Bindings => raised.bindings += 24,
        // **Not the composite count.** *Masked composites* is a share of
        // *Masks and composites* read as mask references, so that row moves
        // with it; the composites themselves do not, because the base declares
        // more than the unflattened ones need. A build counting composites in
        // the **tree** rather than passes in the **stream** therefore reports
        // no change here, which is the wrong build `CNT-3` names and the only
        // thing in this test that sees it.
        Dimension::MaskedComposites => {
            raised.masked_composites += 1;
            raised.mask_references += 1;
        }
        Dimension::SourceArtwork => raised.textures.authored_pixels *= 4,
        // The same artwork over more textures: *Source artwork* is held, so
        // what moves is the count alone.
        Dimension::Textures => raised.textures.count *= 2,
        Dimension::DeformerNesting => raised.deformer_nesting += 1,
    }
    raised
}

/// One frame of a generated workload, as every per-frame quantity the stream
/// and the pass carry.
///
/// No backend and no allocator: what this holds is the group `CNT-1` asserts
/// with neither, which is every quantity whose driver names a dimension.
fn one_frame_of(declaration: rigel_workload::Dimensions) -> Readings {
    let label = declaration.name.clone();
    let (mut rendering, _scratch) = workload_rendering(declaration, &label);
    let before = rendering.runtime.counters();
    rendering.frame_at(plain_framing());
    let after = rendering.runtime.counters();
    Readings {
        frame: FrameCounters::of(&rendering.stage.frame()),
        advance: delta(before, after),
        ..Readings::default()
    }
}

/// One quantity's figure, insisting it is one that has a figure.
///
/// A quantity reading any other way has a driver saying so, and the caller
/// matched on that driver before arriving here.
fn figure(quantity: Counted, from: &Readings) -> u64 {
    match quantity.read(from) {
        Reading::Counted(value) => value,
        other => panic!(
            "{} is driven by a dimension and reads {other:?}, so this test compares nothing",
            quantity.name()
        ),
    }
}

/// `CNT-3`: each counter moves with its own quantity and with nothing else.
///
/// **Table-driven, a row per counted quantity**, enumerated from
/// [`Counted::ALL`] and answered from [`Counted::driver`] — which is
/// `CNT-3`'s own list of pairs transcribed once and read by `CNT-8` as well.
/// This test was a hand-written run of three assertions carrying no mapping at
/// all, which is the defect `CNT-1` was rebuilt to remove one level up.
///
/// Each quantity whose driver names a dimension is asserted twice: the row it
/// grows with is raised and the counter must rise, and the row it is
/// independent of is raised and the counter must not follow. Every other
/// quantity is answered by the `match`, never passed over — a driver added
/// without an assertion behind it does not compile.
///
/// **The row this one exists for:** a counter wired to what the **file**
/// contains rather than to what the **frame** did. Raising *Masked
/// composites* leaves the composite count in the tree where it was, so a build
/// reporting composites rather than passes reports no change and fails here.
///
/// **This is the criterion a ceiling cannot replace**, and nothing else in the
/// project checks it.
#[test]
fn cnt_3_each_counter_moves_with_its_own_quantity() {
    let base = cnt_3_base();
    let baseline = one_frame_of(base.clone());

    // One workload per row raised, built once however many quantities name it.
    let mut raised: HashMap<Dimension, Readings> = HashMap::new();
    let reading_with = |row: Dimension, raised: &mut HashMap<Dimension, Readings>| {
        *raised
            .entry(row)
            .or_insert_with(|| one_frame_of(raising(row, &base)))
    };

    let criteria = acceptance_document();
    for quantity in Counted::ALL.iter().copied() {
        match quantity.driver() {
            Driver::Grows {
                with,
                independent_of,
            } => {
                let at_base = figure(quantity, &baseline);
                let driven = reading_with(with, &mut raised);
                assert!(
                    figure(quantity, &driven) > at_base,
                    "{} did not move when {} rose: {at_base} either way, so nothing here says \
                     the counter is wired to its own quantity",
                    quantity.name(),
                    with.row()
                );

                let row = independent_of.row();
                let other = reading_with(row, &mut raised);
                let apart = figure(quantity, &other);
                match independent_of {
                    Independence::Unchanged(_) => assert_eq!(
                        apart,
                        at_base,
                        "{} moved from {at_base} to {apart} when {} rose, and it must not move \
                         with that row at all",
                        quantity.name(),
                        row.row()
                    ),
                    // The weaker claim, and the reason it is the one asserted
                    // is on the variant. A build wired to the row would rise
                    // with it one for one; this one must rise strictly slower.
                    Independence::DoesNotScaleWith { because, .. } => {
                        let was = declared(row, &base);
                        let now = declared(row, &raising(row, &base));
                        assert!(
                            u128::from(apart) * u128::from(was)
                                < u128::from(at_base) * u128::from(now),
                            "{} rose from {at_base} to {apart} while {} rose from {was} to {now}, \
                             which is at least as fast as the row it must not be wired to. {because}",
                            quantity.name(),
                            row.row()
                        )
                    }
                }
            }
            // Neither half of these pairs is a row of the dimension table, so
            // each has an assertion of its own below. Matched on the
            // arrangement rather than on the quantity: a third arrangement
            // stops this compiling until it has one too.
            Driver::Arranged(arrangement) => match arrangement {
                Arrangement::TransitionsNotTheNumberOfDraws => {
                    transitions_and_not_the_number_of_draws(quantity)
                }
                Arrangement::ContentChangingNotFrameNumber => {
                    content_changing_and_not_frame_number(quantity)
                }
            },
            // A counter whose correct reading is zero moves with nothing by
            // definition, so what `CNT-3` can hold about it is that the zero
            // is somebody's criterion and not an excuse written here.
            Driver::ZeroOnEveryFrame { asserted_by } => assert!(
                criteria.contains(&format!("**{asserted_by}**")),
                "{} is excused from moving because {asserted_by} asserts its zero, and \
                 platform-acceptance.md carries no such criterion",
                quantity.name()
            ),
            // `CNT-6`'s, and asserted there against the operation that
            // produced each figure.
            Driver::PerOperation => {}
        }
    }
}

/// `platform-acceptance.md`, read for the rows a driver names.
fn acceptance_document() -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("docs")
            .join("requirements")
            .join("platform-acceptance.md"),
    )
    .expect("platform-acceptance.md reads")
}

/// `CNT-3` for *state changes*: it moves with **transitions between
/// consecutive draws** and not with the number of draws.
///
/// Two declarations differing in one row, each with a figure derived by hand
/// from the definition in `docs/runtime.md` rather than recorded from a run:
///
/// - **A run sharing a pipeline and a texture costs nothing.** One texture, no
///   non-normal blend mode, no mask and no composite install cannot flatten,
///   so every draw binds what the one before it bound: **three**, the first
///   draw's pipeline, texture and target, however many parts are added.
/// - **Interleaving costs one per draw.** The same declaration with a texture
///   per part, so no two consecutive draws share one: **the draws plus two**,
///   the first counting all three and each one after it counting its texture.
fn transitions_and_not_the_number_of_draws(quantity: Counted) {
    let uniform = {
        let mut declaration = cnt_3_base();
        declaration.name = String::from("cnt-3-one-texture");
        // Nothing that could make two draws differ: one texture, one
        // configuration, one target.
        declaration.textures.count = 1;
        declaration.non_normal_blend_modes = 0;
        declaration.mask_references = 0;
        declaration.masked_composites = 0;
        declaration.selector_group = 0;
        declaration.composites = 1;
        declaration.nodes = declaration.parts + 1 + 12;
        declaration
    };
    let few = one_frame_of(uniform.clone());
    assert_eq!(
        figure(quantity, &few),
        3,
        "a frame of draws all sharing one pipeline, one texture and one target costs the first \
         draw's three and nothing after it"
    );

    let mut many = uniform.clone();
    many.name = String::from("cnt-3-one-texture-more-parts");
    many.parts += 12;
    many.nodes += 12;
    let more_draws = one_frame_of(many);
    assert!(
        figure(Counted::DrawCalls, &more_draws) > figure(Counted::DrawCalls, &few),
        "the second declaration draws more, which is what makes the line below a claim"
    );
    assert_eq!(
        figure(quantity, &more_draws),
        3,
        "{} rose with the number of draws, and a run of draws sharing a pipeline and a texture \
         costs nothing however long it is",
        quantity.name()
    );

    let mut interleaved = uniform;
    interleaved.name = String::from("cnt-3-a-texture-each");
    interleaved.textures.count = interleaved.parts;
    let readings = one_frame_of(interleaved);
    assert_eq!(
        figure(quantity, &readings),
        figure(Counted::DrawCalls, &readings) + 2,
        "{} over draws no two of which share a texture is one per draw, and three for the first",
        quantity.name()
    );
}

/// `CNT-3` for *bytes uploaded*: it moves with **texture content reaching the
/// device** and not with frame number.
///
/// The backend is the suite's own stub, which uploads a puppet's payloads when
/// it prepares one — where a real backend does. What the criterion is about is
/// that a frame that changes no content uploads nothing however many frames
/// have gone before, which is what the window below asserts, and that a second
/// puppet's content is a second upload.
fn content_changing_and_not_frame_number(quantity: Counted) {
    let (runtime, _scratch) = workload(cnt_3_base(), "cnt-3-uploads");
    let prepared = PreparedPuppet::of(&runtime);
    let mut backend = Recording::default();
    backend
        .prepare(&prepared, runtime.puppet())
        .expect("preparing is load-path work");
    let after_load = Readings {
        device: backend.counters(),
        ..Readings::default()
    };
    let uploaded = figure(quantity, &after_load);
    assert!(
        uploaded > 0,
        "{} reads zero after a puppet's payloads reached the device",
        quantity.name()
    );

    let mut runtime = runtime;
    let mut stage = RenderStage::new();
    stage.reserve_for(&prepared);
    for at in 0..8 {
        runtime.advance(support::frame());
        let mut recorder = stage
            .begin_frame(plain_framing())
            .expect("a finite framing begins a frame");
        recorder.record(&prepared, runtime.pose().posed_tree());
        backend.submit(&stage.frame()).expect("submitting");
        backend.present().expect("presenting");
        let now = Readings {
            device: backend.counters(),
            ..Readings::default()
        };
        assert_eq!(
            figure(quantity, &now),
            uploaded,
            "{} moved on frame {at}, where nothing about the content changed",
            quantity.name()
        );
    }

    // And a second puppet's content is a second upload, which is the half that
    // keeps the window above from being a claim about a counter wired to
    // nothing.
    let (other, _other_scratch) = workload(
        raising(Dimension::SourceArtwork, &cnt_3_base()),
        "cnt-3-uploads-more",
    );
    let other_prepared = PreparedPuppet::of(&other);
    backend
        .prepare(&other_prepared, other.puppet())
        .expect("preparing is load-path work");
    let with_both = Readings {
        device: backend.counters(),
        ..Readings::default()
    };
    assert!(
        figure(quantity, &with_both) > uploaded,
        "{} did not move when a second puppet's payloads reached the device",
        quantity.name()
    );
}

/// Every quantity whose correct reading is **zero on every frame**, under the
/// condition a frame can be counted with no backend in the process.
///
/// Enumerated from [`Counted::ALL`] exactly as [`under`] is, so a must-be-zero
/// quantity added to `platform.md`'s table is carried across `CNT-4`'s window
/// without an edit here. The filter selects *name resolutions* today; what it
/// must never become is a line naming it.
fn zero_on_every_frame() -> Vec<Counted> {
    let nothing = Readings::default();
    Counted::ALL
        .iter()
        .copied()
        .filter(|quantity| {
            quantity.cadence() == Cadence::PerFrame
                && quantity.condition() == Condition::NoBackendAtAll
                && matches!(quantity.read(&nothing), Reading::MustBeZero(_))
        })
        .collect()
}

/// One frame of `CNT-4`'s window, asserted **on that frame**.
///
/// The reading is a difference across **the whole frame** — this frame's
/// input delivered and then the `advance` that evaluates it — and not across
/// the `advance` alone. That width is the point: the build `CNT-4` names as
/// wrong resolves a channel name *per packet*, and a packet is handed in
/// before a frame rather than during one, so a window measured across
/// `advance` alone would read zero under exactly the build the criterion is
/// about. The one act that may resolve is `connect_channel`, and the window
/// holds it outside this measurement and asserts it on its own.
///
/// Per frame rather than over the window, because a total read at the end
/// cannot say which frame resolved.
fn frame_reads_zero(
    before: rigel_runtime::Counters,
    after: rigel_runtime::Counters,
    quantities: &[Counted],
    puppet: &str,
    at: usize,
    during: &str,
) {
    let readings = Readings {
        advance: delta(before, after),
        ..Readings::default()
    };
    for quantity in quantities {
        match quantity.read(&readings) {
            Reading::MustBeZero(0) => {}
            Reading::MustBeZero(value) => panic!(
                "{} is {value} on frame {at} of {puppet}, {during}: the frame loop resolved a \
                 name, which is a defect rather than a regression",
                quantity.name()
            ),
            other => panic!(
                "{} no longer reads as a quantity whose value must be zero ({other:?}), so this \
                 window asserts nothing about it",
                quantity.name()
            ),
        }
    }
}

/// `CNT-4`: name resolutions are zero, and **zero is the assertion rather than
/// a ceiling**.
///
/// The window is `reference` advanced across every moment at which a name
/// could plausibly be resolved: a source connecting, channel values arriving
/// on every frame after it, a trigger firing, animations reaching all three
/// end behaviours, a second puppet loaded alongside and advanced beside the
/// first, and the source dropping. **Every frame of it is asserted**, not the
/// total: a window read only at its end cannot name the frame that resolved.
///
/// **Wrong build:** resolves a channel name per packet rather than once at
/// connect, which costs nothing on a fixture with one channel and grows with
/// the rig. The window therefore carries every channel the puppet maps and
/// sends a value on each of them on every frame, so that the per-packet build
/// and the per-connect build differ by thousands rather than by nothing.
///
/// **A zero asserted over a window where nothing happened is indistinguishable
/// from a test that did not run**, so the window's own content is asserted
/// too: that connecting resolved each name exactly once — which is the
/// counter being wired at all — that the trigger started the animation waiting
/// on it, and that an animation looped, one held and one released inside the
/// window.
#[test]
fn cnt_4_no_frame_of_a_full_window_resolves_a_name() {
    /// The frame the source connects on. Everything before it is the puppet
    /// running with no input at all.
    const CONNECT_AT: usize = 20;
    /// The frame the scene raises the event the puppet's trigger waits for.
    const TRIGGER_AT: usize = 30;
    /// The frame a second puppet is loaded alongside the first.
    const ALONGSIDE_AT: usize = 200;
    /// The frame the source drops. Late enough that every end behaviour in
    /// the workload has been reached first — the longest is a four-second
    /// clip released after its blend-out.
    const LOST_AT: usize = 320;
    /// The whole window, at the rate `platform.md` states its budgets at.
    const FRAMES: usize = 380;

    let quantities = zero_on_every_frame();
    assert!(
        !quantities.is_empty(),
        "no quantity in the counted set reads as one that must be zero, so this window \
         asserts nothing"
    );

    let (mut runtime, _scratch) = workload(
        rigel_workload::Dimensions::reference(),
        "cnt-4-reference-window",
    );

    // The names a source would supply, taken from the puppet's own channel
    // mappings rather than spelled here: a channel is named outward, and what
    // this test needs is *every* name this puppet would resolve.
    let names: Vec<String> = runtime
        .puppet()
        .channel_mappings
        .iter()
        .flat_map(|mapping| mapping.channel.iter().cloned())
        .collect();
    assert!(
        names.len() > 1,
        "a window with one channel cannot tell a per-connect build from a per-packet one"
    );

    // The animation waiting on an event, and the event it waits for — read
    // out of the file, because which event a generated workload carries is
    // the generator's choice and not this criterion's.
    let (triggered, event) = {
        let puppet = runtime.puppet();
        let animation = puppet
            .animations
            .iter()
            .find(|animation| !animation.triggers.is_empty())
            .expect("the workload carries an animation with a trigger");
        (animation.id, animation.triggers[0].event.clone())
    };
    let triggered = runtime
        .animation(triggered)
        .expect("the animation installs");
    let animations = runtime.animations();

    let mut channels = Vec::new();
    let mut alongside: Option<Runtime> = None;
    let mut packets = 0usize;
    let mut playheads: Vec<Vec<Option<f64>>> = Vec::new();

    for at in 0..FRAMES {
        let during = match at {
            _ if at < CONNECT_AT => "before any source had connected",
            _ if at < TRIGGER_AT => "with a source connected and sending",
            _ if at < LOST_AT => "with animations playing and a source sending",
            _ => "after the source dropped",
        };

        if at == CONNECT_AT {
            // **A source connects**, which is the one moment a name is
            // resolved after install — and the counter rising by exactly one
            // per name is what says the counter is wired at all. Held
            // deliberately outside the frame measured below: this is the
            // resolution the design sanctions, and the window's claim is that
            // there is no other.
            let before = runtime.counters().name_resolutions;
            channels = names
                .iter()
                .map(|name| {
                    runtime
                        .connect_channel(name)
                        .unwrap_or_else(|| panic!("the puppet maps {name:?}"))
                })
                .collect();
            assert_eq!(
                runtime.counters().name_resolutions,
                before + names.len() as u64,
                "connecting is where a name is resolved, once each"
            );
        }

        // The frame, which is this frame's input delivered and then the
        // advance that evaluates it. Everything from here to the assertion is
        // measured.
        let before = runtime.counters();
        if at == TRIGGER_AT {
            // **A trigger fires.** The animation that waits on the event is
            // not playing before it and is playing after, which is what makes
            // this the trigger's doing rather than a `play`.
            assert!(
                !runtime.is_playing(triggered),
                "the animation with a trigger waits for its event"
            );
            runtime.raise(&SceneEvent::named(&event));
            assert!(
                runtime.is_playing(triggered),
                "raising the event the trigger names starts the animation that owns it"
            );
            // And the rest, so that all three end behaviours are reached
            // inside the window rather than only the triggered one's.
            for animation in &animations {
                runtime.play(*animation);
            }
        }
        if at == ALONGSIDE_AT {
            // **A second puppet is loaded alongside**, and advanced beside
            // the first from here on: a load that happens while a puppet is
            // being performed must leave no name resolved in either one's
            // frames.
            alongside = Some(Runtime::install(support::puppet("rigged")));
        }
        if at == LOST_AT {
            // **The source drops**: the data stopping, and the scene saying
            // so. Two acts, deliberately separate.
            runtime.lose_sources();
            runtime.raise(&SceneEvent::source_lost());
        }

        // **Channel values arrive**, on every channel, on every frame the
        // source is up. This is the traffic a per-packet build would resolve
        // against.
        if (CONNECT_AT..LOST_AT).contains(&at) {
            for (index, channel) in channels.iter().enumerate() {
                let value = ((at + index) % 101) as f64 / 100.0;
                runtime
                    .set_channel(*channel, value)
                    .expect("a finite value on a connected channel is accepted");
                packets += 1;
            }
        }

        runtime.advance(support::frame());
        frame_reads_zero(
            before,
            runtime.counters(),
            &quantities,
            "reference",
            at,
            during,
        );
        if let Some(second) = alongside.as_mut() {
            let before = second.counters();
            second.advance(support::frame());
            frame_reads_zero(
                before,
                second.counters(),
                &quantities,
                "the puppet loaded alongside",
                at,
                during,
            );
        }
        playheads.push(
            animations
                .iter()
                .map(|animation| runtime.playhead(*animation))
                .collect(),
        );
    }

    assert!(
        packets > names.len() * 10,
        "the window sent {packets} values over {} channels, which is too little traffic for a \
         build resolving a name per packet to show",
        names.len()
    );
    assert!(
        alongside.is_some(),
        "the window never loaded a second puppet"
    );

    // All three end behaviours were reached, read off the recorded playheads:
    // a loop wraps backwards, a release stops playing, and a hold pins its
    // playhead at the animation's length while still playing.
    let mut looped = false;
    let mut released = false;
    let mut held = false;
    for index in 0..animations.len() {
        let seen: Vec<Option<f64>> = playheads.iter().map(|frame| frame[index]).collect();
        for pair in seen.windows(2) {
            match (pair[0], pair[1]) {
                (Some(first), Some(second)) if second < first => looped = true,
                (Some(first), Some(second)) if second == first => held = true,
                (Some(_), None) => released = true,
                _ => {}
            }
        }
    }
    assert!(looped, "no animation reached a looping end behaviour");
    assert!(held, "no animation reached a holding end behaviour");
    assert!(released, "no animation reached a releasing end behaviour");
}

/// Every quantity the table counts **per operation** — `CNT-6`'s column.
///
/// Enumerated from [`Counted::ALL`], never from a list here, for the reason
/// [`under`] carries: a row added to the table and not to the code fails.
fn per_operation() -> Vec<Counted> {
    Counted::ALL
        .iter()
        .copied()
        .filter(|quantity| quantity.cadence() == Cadence::PerOperation)
        .collect()
}

/// One frame's readings, for the quantities a frame can produce with no
/// backend in the process.
fn frame_readings(rendering: &mut Rendering) -> Readings {
    let before = rendering.runtime.counters();
    rendering.frame_at(plain_framing());
    Readings {
        frame: FrameCounters::of(&rendering.stage.frame()),
        advance: delta(before, rendering.runtime.counters()),
        ..Readings::default()
    }
}

/// `CNT-6`: the per-operation quantities are reported per operation and
/// attributed to it.
///
/// Table-driven over the per-operation column, enumerated from it as `CNT-1`
/// is. **The operation is named**: `reference` is loaded from the file the
/// generator wrote, and saved to a path holding nothing — an **ordinary**
/// save, so the figure is not a version upgrade's, which carries the backup's
/// bytes as well (`docs/runtime.md`).
///
/// The quantities with no operation to measure are skipped **by reading the
/// enumeration**, never by naming the rows;
/// `cnt_1_a_quantity_with_no_operation_is_recorded_as_not_written` is what
/// holds each of them against the document that records the gap.
#[test]
fn cnt_6_the_per_operation_quantities_are_attributed_to_their_operation() {
    let quantities = per_operation();
    assert!(
        !quantities.is_empty(),
        "no quantity in the counted set is counted per operation"
    );

    let (path, scratch) = support::workload_file(
        rigel_workload::Dimensions::reference(),
        "cnt-6-reference-operations",
    );
    let loaded = rigel_format::load(&path).expect("reference loads");
    let saved = rigel_format::save(&loaded.puppet, &scratch.join("reference-saved.rigel2d"))
        .expect("reference saves");
    assert!(
        saved.backup.is_none(),
        "the save this figure is attributed to is an ordinary one: an upgrade writes a backup \
         and its bytes are in the figure too"
    );

    // **Against that load, and against that save.** Each figure rides back on
    // the call that did the work; nothing is accumulated anywhere for a
    // caller to read at the wrong moment.
    let operations = Readings {
        load: loaded.counters,
        save: saved.counters,
        ..Readings::default()
    };
    let mut measured = 0;
    for quantity in &quantities {
        match quantity.read(&operations) {
            Reading::Counted(value) => {
                assert!(
                    value > 0,
                    "{} is absent, or reads zero although the operation it is counted per \
                     has just run",
                    quantity.name()
                );
                measured += 1;
            }
            Reading::MustBeZero(value) => assert_eq!(
                value,
                0,
                "{} is non-zero, which is a defect rather than a regression",
                quantity.name()
            ),
            Reading::NoOperationYet { .. } => {}
        }
    }
    assert!(
        measured > 0,
        "every per-operation quantity read as having no operation to measure, so a load and a \
         save were performed and nothing was counted"
    );

    // **And against no frame.** The same quantities read off a `Readings`
    // carrying a real frame and no operation at all: each must read zero,
    // because a per-operation figure comes from the call that did the work
    // and from nothing a frame produced. A build folding a load's work into a
    // frame's counters is what this half catches.
    let no_operation = frame_readings(&mut rendering("rigged"));
    for quantity in &quantities {
        if let Reading::Counted(value) = quantity.read(&no_operation) {
            assert_eq!(
                value,
                0,
                "{} reads {value} out of a frame that performed no load and no save, so the \
                 figure is not attributed to an operation at all",
                quantity.name()
            );
        }
    }
}

/// `CNT-6`, the other half: a load's and a save's work lands against **no
/// frame**.
///
/// Two runtimes over one fixture, advanced in lockstep. One of them loads and
/// saves `reference` between its frames and the other does nothing, and every
/// per-frame quantity must agree frame for frame — which it can only do if no
/// part of a load reaches a frame's counters. The comparison is sound because
/// the same puppet under the same framing gives the same frame exactly
/// (`CNT-2`).
///
/// **Wrong build:** folds a load's work into the first frame's counters,
/// which both hides the load cost and poisons the frame ceilings.
#[test]
fn cnt_6_a_load_and_a_save_land_on_no_frame() {
    let per_frame: Vec<Counted> = under(Condition::NoBackendAtAll)
        .into_iter()
        .filter(|quantity| quantity.cadence() == Cadence::PerFrame)
        .collect();
    assert!(
        !per_frame.is_empty(),
        "no quantity is counted per frame with no backend, so this comparison asserts nothing"
    );

    let mut undisturbed = rendering("rigged");
    let mut interrupted = rendering("rigged");
    let (path, scratch) = support::workload_file(
        rigel_workload::Dimensions::reference(),
        "cnt-6-reference-alongside",
    );

    for at in 0..3 {
        if at == 1 {
            let loaded = rigel_format::load(&path).expect("reference loads");
            let saved =
                rigel_format::save(&loaded.puppet, &scratch.join("reference-saved.rigel2d"))
                    .expect("reference saves");
            let operations = Readings {
                load: loaded.counters,
                save: saved.counters,
                ..Readings::default()
            };
            assert!(
                per_operation().iter().any(|quantity| matches!(
                    quantity.read(&operations),
                    Reading::Counted(value) if value > 0
                )),
                "the operation whose work must not reach the next frame did none"
            );
        }
        let plain = frame_readings(&mut undisturbed);
        let after = frame_readings(&mut interrupted);
        for quantity in &per_frame {
            assert_eq!(
                quantity.read(&after),
                quantity.read(&plain),
                "{} differs on frame {at} between two runtimes over one fixture, one of which \
                 loaded and saved a puppet between its frames: a frame's counters can tell \
                 that a load happened, so a load's work has landed on a frame",
                quantity.name()
            );
        }
    }
}

/// `CNT-7`: every counted quantity has a definition, and `one-part` pins each
/// by hand.
///
/// Derived from the definitions in `docs/runtime.md`, not recorded from a run:
/// `one-part` is one part, one texture and a root composite that can reach
/// nothing, so it is flattened at install.
///
/// - offscreen passes: **zero**;
/// - draw calls: **one**;
/// - state changes: **three** — the first draw of a frame counts its pipeline,
///   its bound texture and its target;
/// - estimated shaded pixels: that one draw's bounding-box area after the
///   placing transform.
#[test]
fn cnt_7_one_part_pins_every_per_frame_counter_by_hand() {
    let mut rendering = rendering("one-part");
    rendering.frame_at(plain_framing());
    let counters = FrameCounters::of(&rendering.stage.frame());

    assert_eq!(
        counters.offscreen_passes, 0,
        "its root composite is flattened at install"
    );
    assert_eq!(counters.draw_calls, 1, "one part, drawn once");
    assert_eq!(
        counters.state_changes, 3,
        "the first draw of a frame counts its pipeline, its texture and its target"
    );

    let commands = rendering.commands();
    let draw = commands
        .iter()
        .filter_map(Command::as_draw)
        .next()
        .expect("the one draw");
    assert_eq!(
        counters.estimated_shaded_pixels,
        draw.bounds.area() as u64,
        "shaded pixels is the bounding-box area after the placing transform"
    );
}

/// How many frames of each workload `CNT-8`'s statistic is taken over.
///
/// Two seconds at the rate `docs/requirements/platform.md` states its budgets
/// at. Long enough to hold the frame the physics transient sits on — measured
/// on `reference`, the largest *estimated shaded pixels* of a window is its
/// **first** frame — and long enough that the figure does not move again:
/// across two hundred and forty frames of either workload the whole spread of
/// that quantity is under a fifth of one per cent and every other per-frame
/// quantity is a constant.
const GROWTH_WINDOW: usize = 120;

/// The largest figure each per-frame quantity reaches over a window of one
/// workload.
///
/// # The statistic `CNT-8` is taken with, and why it is this one
///
/// *Its `reference` value* is undefined until somebody says over what window
/// and by what statistic, because **a per-frame counter is not the same on
/// every frame**: measured on `reference`, *estimated shaded pixels* moves on
/// every frame, because physics moves the bounding boxes it is the area of,
/// while draw calls, offscreen passes and vertices deformed hold still. A
/// ratio between two single frames is a ratio between two arbitrary moments,
/// and it is the moments that would decide whether a build passed.
///
/// **The maximum over a fixed window, on both sides.** These counters exist to
/// carry a budget, the next task commits a ceiling out of the same
/// measurement, and a ceiling is a maximum — so the figure that stands for a
/// workload is its worst frame, and a growth claim a bad frame can slip past
/// is the failure mode this row exists to catch. Taking the maximum on both
/// sides compares two figures of the same kind; a mean would let a spike on
/// `stress` hide among its neighbours, and a maximum against a mean would be
/// a ratio between two different statistics whose value drifts as the window
/// grows.
fn window_maxima(
    declaration: rigel_workload::Dimensions,
    label: &str,
    frames: usize,
) -> HashMap<Counted, u64> {
    let (mut rendering, _scratch) = workload_rendering(declaration, label);
    let mut maxima: HashMap<Counted, u64> = HashMap::new();
    for _ in 0..frames {
        let before = rendering.runtime.counters();
        rendering.frame_at(plain_framing());
        let after = rendering.runtime.counters();
        let readings = Readings {
            frame: FrameCounters::of(&rendering.stage.frame()),
            advance: delta(before, after),
            ..Readings::default()
        };
        for quantity in Counted::ALL.iter().copied() {
            if let Reading::Counted(value) = quantity.read(&readings) {
                let highest = maxima.entry(quantity).or_insert(value);
                *highest = (*highest).max(value);
            }
        }
    }
    maxima
}

/// `CNT-8`: cost grows no worse than linearly, **per dimension**.
///
/// Each per-frame counter on `stress` is no more than its `reference` figure
/// multiplied by the growth in the dimension that drives it, with the
/// dimension taken from [`Counted::driver`] — the same mapping `CNT-3` reads,
/// so a quantity with no driver behind it does not compile and a quantity
/// whose driver is wrong fails both rows rather than neither.
///
/// **One assertion per quantity, each naming its own dimension**, rather than
/// one figure over the lot: the dimension table does not scale uniformly, and
/// an aggregate hides which counter moved against which row.
///
/// The statistic is [`window_maxima`]'s, and the reason it is that one is
/// there.
///
/// **No ceiling is asserted anywhere here.** Every comparison is a ratio
/// between two workloads; the committed figures are the next task's.
///
/// **Wrong build:** accidental quadratic behaviour, which makes a tool
/// pleasant on small rigs and useless on real ones, and which every
/// steady-state test on a small fixture passes.
#[test]
fn cnt_8_cost_grows_no_worse_than_linearly_per_dimension() {
    let reference_declaration = rigel_workload::Dimensions::reference();
    let stress_declaration = rigel_workload::Dimensions::stress();
    let reference = window_maxima(
        reference_declaration.clone(),
        "cnt-8-reference",
        GROWTH_WINDOW,
    );
    let stress = window_maxima(stress_declaration.clone(), "cnt-8-stress", GROWTH_WINDOW);

    let mut compared = 0;
    for quantity in Counted::ALL.iter().copied() {
        let Driver::Grows { with, .. } = quantity.driver() else {
            // Every other driver is answered by what it says it is: a quantity
            // whose correct reading is zero cannot grow, a quantity counted
            // per operation has no per-frame figure to compare, and a quantity
            // driven by the stream's own arrangement has no dimension to take
            // a ratio from. `CNT-3` is where each of those is asserted, and
            // `Counted::driver` is where the reason for each sits.
            continue;
        };
        let small = reference
            .get(&quantity)
            .copied()
            .unwrap_or_else(|| panic!("{} was not read on any frame", quantity.name()));
        let large = stress
            .get(&quantity)
            .copied()
            .unwrap_or_else(|| panic!("{} was not read on any frame", quantity.name()));
        assert!(
            small > 0,
            "{} is zero on every frame of reference, so the ratio below is one no build can fail",
            quantity.name()
        );

        let was = declared(with, &reference_declaration);
        let now = declared(with, &stress_declaration);
        assert!(
            was > 0 && now > was,
            "{} is driven by {}, which does not grow from reference to stress: {was} and {now}",
            quantity.name(),
            with.row()
        );

        // Cross-multiplied rather than divided, so the comparison is exact and
        // carries no rounding anybody has to reason about.
        assert!(
            u128::from(large) * u128::from(was) <= u128::from(small) * u128::from(now),
            "{} grew from {small} to {large} — faster than {}, which grew from {was} to {now}. \
             Growth worse than the dimension that drives it is the quadratic behaviour this row \
             exists to catch, and it is a defect in the runtime rather than a figure to relax",
            quantity.name(),
            with.row()
        );
        compared += 1;
    }
    assert!(
        compared > 0,
        "no counted quantity named a dimension, so this row asserted nothing at all"
    );
}

/// `CNT-5`: recording a frame allocates nothing.
///
/// The narrower form, over `rigged` rather than over `render-variety`. The
/// buffers are sized at install and written over each frame, so no frame grows
/// a collection.
///
/// **This does not cover `LOOP-1`**, which it used to cite. That row claims
/// per-frame render work follows what *draws* — equal draw calls, offscreen
/// passes and bytes uploaded between `rigged` and a bulked variant — and it
/// names `rigged:inert-bulk`, which is not built. Allocation is a different
/// quantity, so nothing here fails if per-frame work starts following tree
/// entries. See `docs/wip/plan.md`.
#[test]
fn loop_1_recording_a_frame_allocates_nothing() {
    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());

    let allocated = crate::counting::peak_bytes(|| {
        for _ in 0..200 {
            rendering.runtime.advance(support::frame());
            let mut recorder = rendering
                .stage
                .begin_frame(plain_framing())
                .expect("a finite framing begins a frame");
            recorder.record(&rendering.prepared, rendering.runtime.pose().posed_tree());
        }
    });
    assert_eq!(
        allocated, 0,
        "no frame allocates, from the first presented frame onward"
    );
}

/// `LOOP-5`, `SURF-5`: a frame is produced when there is nothing to draw, and
/// the frame number still advances.
///
/// **Wrong build:** an early return on the nothing-to-draw path, which stops
/// the stream rather than showing an empty one — and which `SURF-1` would
/// otherwise read as compliant.
#[test]
fn loop_5_a_frame_with_nothing_to_draw_is_still_a_frame() {
    let mut stage = RenderStage::new();
    stage
        .begin_frame(plain_framing())
        .expect("a finite framing begins a frame");
    let first = stage.frame().number();
    assert_eq!(
        stage.frame().commands().len(),
        0,
        "no puppet was recorded, so the stream is empty"
    );

    stage
        .begin_frame(plain_framing())
        .expect("a finite framing begins a frame");
    assert_eq!(
        stage.frame().number(),
        first + 1,
        "the frame number advances for a frame carrying no commands at all"
    );
}

// --------------------------------- C. everything a frame can need

/// `WARM-1`: no resource is created and no pipeline prepared from the first
/// presented frame onward — including the first.
///
/// I5 as stated and as asserted. The window drives every parameter to both
/// ends of its declared range, opacity-driving ones included.
///
/// **Wrong build:** creates a render pass or a framebuffer on the first frame
/// that reaches a given configuration — cheap metadata rather than a shader
/// compile, and still a non-zero counter, and still the hitch.
#[test]
fn warm_1_nothing_is_created_from_the_first_presented_frame_onward() {
    let (runtime, _scratch) = workload(rigel_workload::Dimensions::reference(), "warm-1");
    let prepared = PreparedPuppet::of(&runtime);
    let mut backend = Recording::default();
    backend
        .prepare(&prepared, runtime.puppet())
        .expect("preparing is load-path work");
    let after_load = backend.counters();

    let mut runtime = runtime;
    let mut stage = RenderStage::new();
    stage.reserve_for(&prepared);
    let parameters: Vec<Id> = runtime.puppet().parameters.iter().map(|p| p.id).collect();
    for end in [0.0f64, 1.0] {
        for parameter in &parameters {
            if let Some(handle) = runtime.parameter(*parameter) {
                let _ = runtime.drive_parameter(handle, &[end]);
            }
        }
        for _ in 0..4 {
            runtime.advance(support::frame());
            let mut recorder = stage
                .begin_frame(plain_framing())
                .expect("a finite framing begins a frame");
            recorder.record(&prepared, runtime.pose().posed_tree());
            backend.submit(&stage.frame()).expect("submitting");
            backend.present().expect("presenting");
            let now = backend.counters();
            assert_eq!(
                now.resource_creations, after_load.resource_creations,
                "no GPU resource is created from the first presented frame onward"
            );
            assert_eq!(
                now.pipelines_prepared, after_load.pipelines_prepared,
                "no render state is prepared from the first presented frame onward"
            );
        }
    }
}

/// `WARM-2`: the prepared set is enumerated from the puppet's own data at
/// load, not discovered as frames reach it.
///
/// Read **after the load and before the first frame is presented**, which is
/// the one thing no frame-by-frame assertion can see.
#[test]
fn warm_2_the_prepared_set_is_enumerated_before_the_first_frame() {
    let runtime = support::installed("rigged");
    let prepared = PreparedPuppet::of(&runtime);
    let at_load = prepared.prepared().to_vec();
    assert!(
        !at_load.is_empty(),
        "a puppet that draws has render states, enumerated before any frame"
    );

    let mut runtime = runtime;
    let mut stage = RenderStage::new();
    stage.reserve_for(&prepared);
    for _ in 0..8 {
        runtime.advance(support::frame());
        let mut recorder = stage
            .begin_frame(plain_framing())
            .expect("a finite framing begins a frame");
        recorder.record(&prepared, runtime.pose().posed_tree());
        assert_eq!(
            prepared.prepared(),
            at_load.as_slice(),
            "the prepared set is a function of the puppet and of nothing about the frames"
        );
    }
}

/// `WARM-3`: the prepared set is bounded by the puppet, not by the format.
///
/// **Wrong build:** prepares every combination the format admits, which
/// satisfies `WARM-1` completely, blows the puppet-load budget, and is
/// invisible to every other criterion in this section — this is the one that
/// sees it.
#[test]
fn warm_3_the_prepared_set_is_bounded_by_the_puppet_not_the_format() {
    let small = PreparedPuppet::of(&support::installed("one-part"));
    let (stress, _scratch) = workload(rigel_workload::Dimensions::stress(), "warm-3-stress");
    let large = PreparedPuppet::of(&stress);
    assert!(
        small.prepared().len() < large.prepared().len(),
        "a puppet using one configuration prepares fewer than one using many"
    );

    let unfamiliar =
        PreparedPuppet::of(&support::installed("rigged:future-minor-blend-unfamiliar"));
    let familiar = PreparedPuppet::of(&support::installed("rigged"));
    // **No more than, and not equal to.** That variant replaces the puppet's
    // only use of `multiply` with a token resolving to `normal`, so a correct
    // build reaches one configuration fewer and a deduplicated set shrinks.
    // Equality is held only by keying on the stored token, which prepares a
    // duplicate `normal` pipeline for the unrecognised mode — the extra
    // preparation this row exists to forbid.
    assert!(
        unfamiliar.prepared().len() <= familiar.prepared().len(),
        "nothing **extra** is prepared for a mode this build does not recognise: {} against {}",
        unfamiliar.prepared().len(),
        familiar.prepared().len(),
    );
}

/// `WARM-6`: an opacity creates no render state, anywhere in its range.
///
/// An opacity is handed to a shader already compiled; a blend mode is compiled
/// state, and `docs/requirements/puppet.md` draws that line explicitly because
/// this is where it binds.
///
/// **Wrong build:** treats fully transparent or fully opaque as a distinct
/// pipeline — a plausible optimisation which turns every fade, the most
/// ordinary thing a rigger does, into a sequence of first-use stalls.
#[test]
fn warm_6_an_opacity_creates_no_render_state() {
    let mut runtime = support::installed("rigged:opacity-multi");
    let prepared = PreparedPuppet::of(&runtime);
    let at_load = prepared.prepared().to_vec();
    let mut stage = RenderStage::new();
    stage.reserve_for(&prepared);

    let parameters: Vec<Id> = runtime.puppet().parameters.iter().map(|p| p.id).collect();
    for step in 0..=10 {
        let at = f64::from(step) / 10.0;
        for parameter in &parameters {
            if let Some(handle) = runtime.parameter(*parameter) {
                let _ = runtime.drive_parameter(handle, &[at]);
            }
        }
        runtime.advance(support::frame());
        let mut recorder = stage
            .begin_frame(plain_framing())
            .expect("a finite framing begins a frame");
        recorder.record(&prepared, runtime.pose().posed_tree());
        assert_eq!(
            prepared.prepared(),
            at_load.as_slice(),
            "driving an opacity across its whole range, both ends included, prepares nothing"
        );
    }
}

// --------------------------------------------- E. the render surface

/// `SURF-1`, `SURF-2`: in every state, the frame carries puppet draws and
/// nothing else.
///
/// The structural half is that there is **no command** for anything that is
/// not loaded puppet content — no placeholder, no error texture, no outline,
/// no text, no checkerboard, no tint. `SURF-1` observes the states somebody
/// thought of; the absence of a command binds the states nobody did.
///
/// **Wrong build:** the magenta missing-texture fill that is the industry
/// habit, which an audience sees and which is worse than whatever caused it.
#[test]
fn surf_1_the_frame_carries_puppet_content_and_nothing_else() {
    // No puppet loaded.
    let mut stage = RenderStage::new();
    stage
        .begin_frame(plain_framing())
        .expect("a finite framing begins a frame");
    assert!(
        stage.frame().commands().is_empty(),
        "with no puppet recorded there is nothing to draw, and nothing stands in for it"
    );

    // A puppet whose every node draws, and a load that failed beside it.
    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());
    let recorded: Vec<Id> = rendering
        .runtime
        .puppet()
        .nodes
        .iter()
        .map(|n| n.id)
        .collect();
    for command in rendering.commands() {
        let node = match command {
            Command::Draw(draw) => draw.node,
            Command::Open(pass) => pass.node,
            Command::Compose(compose) => compose.node,
        };
        assert!(
            recorded.contains(&rendering.runtime.node_id(node)),
            "every command names a node of a loaded puppet"
        );
    }
}

/// `SURF-3`: a failed load leaves the frame identical, command for command.
///
/// Asserted on the emitted frame rather than on a rendered buffer, because no
/// test in this project requires a GPU — which is what I4's *Checked by* line
/// now says, and command for command is the stronger comparison of the two.
///
/// **Wrong build:** clears the surface, or swaps in a partially built puppet,
/// before the new one is complete.
#[test]
fn surf_3_a_failed_load_leaves_the_frame_identical() {
    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());
    let before = rendering.commands();
    let geometry_before = rendering.stage.frame().all_geometry().to_vec();

    for hostile in ["rigged:cycle", "rigged:no-root", "rigged:nan"] {
        let refused = rigel_format::load(&support::fixture(hostile));
        assert!(
            refused.is_err(),
            "{hostile} must be refused for this criterion"
        );

        rendering.frame_at(plain_framing());
        assert_eq!(
            rendering.commands(),
            before,
            "{hostile}: the displayed puppet's frame is unchanged, command for command"
        );
        assert_eq!(
            rendering.stage.frame().all_geometry().to_vec(),
            geometry_before,
            "{hostile}: and its placed geometry is unchanged"
        );
    }
}

/// `SURF-4`: loading an additional puppet displaces nothing.
///
/// Loading an additional puppet is additive and cannot displace anything, so
/// it is outside I4 entirely — which is exactly why a build can get it wrong
/// without failing `SURF-3`.
#[test]
fn surf_4_an_additional_puppet_is_additive() {
    let displayed = support::installed("rigged");
    let displayed_prepared = PreparedPuppet::of(&displayed);
    let alongside = support::installed("one-part");
    let alongside_prepared = PreparedPuppet::of(&alongside);

    let mut stage = RenderStage::new();
    stage.reserve_for(&displayed_prepared);
    stage.reserve_for(&alongside_prepared);

    let mut recorder = stage
        .begin_frame(plain_framing())
        .expect("a finite framing begins a frame");
    recorder.record(&displayed_prepared, displayed.pose().posed_tree());
    let alone: Vec<Command> = stage.frame().commands().to_vec();

    let mut recorder = stage
        .begin_frame(plain_framing())
        .expect("a finite framing begins a frame");
    let first = recorder.record(&displayed_prepared, displayed.pose().posed_tree());
    let second = recorder.record(&alongside_prepared, alongside.pose().posed_tree());
    let both: Vec<Command> = stage.frame().commands().to_vec();

    assert_ne!(first, second, "two recordings are two puppets in one frame");
    let firsts: Vec<Command> = both
        .iter()
        .filter(|command| match command {
            Command::Draw(draw) => draw.puppet == first,
            Command::Open(pass) => pass.puppet == first,
            Command::Compose(compose) => compose.puppet == first,
        })
        .copied()
        .collect();
    assert_eq!(
        firsts, alone,
        "the already-displayed puppet's commands are unchanged and still in their order"
    );
    assert!(
        both.len() > alone.len(),
        "the new puppet's draws are additional rather than substituted"
    );
}

/// The values `docs/runtime.md` means by *non-finite*. An infinity places a
/// vertex nowhere exactly as a NaN does, and only one of the three is the
/// case anyone thinks of.
const NOT_FINITE: [f32; 3] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

/// Every framing `SURF-6` hands the stage, each with the refusal it must name:
/// one non-finite component at a time, at each position of the linear part and
/// of the translation.
///
/// **One at a time, never two together.** A build that checked the determinant
/// — which is finite for a linear part of `[[∞, 0], [0, 0]]` — or that checked
/// the first component only, accepts a framing that places every vertex
/// nowhere, and a single all-NaN case would not see it.
///
/// What is deliberately absent is a framing non-finite in **both** parts:
/// which refusal is named then is not something `docs/runtime.md` settles, and
/// a test asserting one would be inventing the answer.
fn refused_framings() -> Vec<(String, Framing, FramingRefused)> {
    let mut out = Vec::new();
    for value in NOT_FINITE {
        for column in 0..2 {
            for row in 0..2 {
                let mut framing = plain_framing();
                framing.to_surface.linear[column][row] = value;
                out.push((
                    format!("linear[{column}][{row}] = {value}"),
                    framing,
                    FramingRefused::NonFiniteLinear,
                ));
            }
        }
        for component in 0..2 {
            let mut framing = plain_framing();
            framing.to_surface.translation[component] = value;
            out.push((
                format!("translation[{component}] = {value}"),
                framing,
                FramingRefused::NonFiniteTranslation,
            ));
        }
    }
    out
}

/// `SURF-6`, first half: a non-finite framing is refused and no frame is
/// begun, component by component.
///
/// The evaluation pass guarantees finite vertices, so the framing the
/// application supplies is the last remaining route by which a non-finite
/// value can reach a command (`docs/runtime.md`, *The render surface
/// boundary*).
///
/// **Wrong build:** substitutes an identity, which presents the puppet at a
/// framing nobody asked for, silently — a rule invented rather than a rule
/// followed, and the same objection that document makes to a fallback surface
/// format. **Also wrong:** a check over the transform taken whole, which lets
/// through every framing whose non-finite component the aggregate hides.
///
/// **The extent is not asserted here.** A zero dimension draws nothing and
/// poisons nothing, which `docs/runtime.md` says is a different question and
/// leaves unsettled.
#[test]
fn surf_6_a_non_finite_framing_is_refused_component_by_component() {
    let mut stage = RenderStage::new();
    assert_eq!(
        plain_framing().accept(),
        Ok(()),
        "a finite framing is accepted, or this table asserts nothing"
    );
    stage
        .begin_frame(plain_framing())
        .expect("a finite framing begins a frame");
    let begun = stage.frame().number();

    for (label, framing, expected) in refused_framings() {
        assert_eq!(
            framing.accept(),
            Err(expected),
            "{label}: refused, and the refusal names the part that disagreed"
        );
        assert_eq!(
            stage.begin_frame(framing).err(),
            Some(expected),
            "{label}: the stage refuses it rather than trusting it or substituting an identity"
        );
    }

    assert_eq!(
        stage.frame().number(),
        begun,
        "no refusal began a frame: the frame number is where the one accepted framing left it"
    );
}

/// `SURF-6`, second half: a refusal costs the application a frame, never the
/// one on screen.
///
/// Nothing is cleared and the frame number does not advance, so what was last
/// recorded stays whole and presentable. That is
/// [I4](../../../../docs/invariants.md)'s shape applied to a frame rather than
/// to a load, and for the same reason: what is already displayed is rendered
/// puppet content, and something that cannot be recorded correctly must not
/// replace it.
///
/// The pass is advanced across each refusal, so a build that kept a frame only
/// by not touching anything is not what passes this.
///
/// **Wrong build:** refuses, and clears the frame it had — which turns the
/// application's bad arithmetic into a blank stream, the failure
/// [I2](../../../../docs/invariants.md) and `SURF-3` are both about.
#[test]
fn surf_6_a_refusal_leaves_the_recorded_frame_whole_and_the_number_unmoved() {
    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());

    let commands = rendering.commands();
    let geometry = rendering.stage.frame().all_geometry().to_vec();
    let counters = FrameCounters::of(&rendering.stage.frame());
    let number = rendering.stage.frame().number();
    let framing = rendering.stage.frame().framing();
    assert!(
        !commands.is_empty(),
        "the fixture recorded something, or *unchanged* is a comparison between two empties"
    );

    for (label, refused, _) in refused_framings() {
        rendering.runtime.advance(support::frame());
        assert!(
            rendering.stage.begin_frame(refused).is_err(),
            "{label}: refused"
        );
        assert_eq!(
            rendering.commands(),
            commands,
            "{label}: the last recorded frame is still there, command for command"
        );
        assert_eq!(
            rendering.stage.frame().all_geometry().to_vec(),
            geometry,
            "{label}: and its placed geometry is untouched"
        );
        assert_eq!(
            FrameCounters::of(&rendering.stage.frame()),
            counters,
            "{label}: and its counters are the counters of the frame that was recorded"
        );
        assert_eq!(
            rendering.stage.frame().framing(),
            framing,
            "{label}: and the frame still reports the framing it was actually recorded at"
        );
        assert_eq!(
            rendering.stage.frame().number(),
            number,
            "{label}: the frame number does not advance for a frame that was never begun"
        );
    }

    rendering.frame_at(plain_framing());
    assert_eq!(
        rendering.stage.frame().number(),
        number + 1,
        "a refusal consumes no frame number: the next finite framing is the next frame"
    );
    assert_eq!(
        rendering.commands(),
        commands,
        "and the stage records the same puppet at the same framing as before the refusals"
    );
}

/// `SURF-6`, third half, and the one a refusal-only assertion misses: a
/// refused framing never reaches the counters.
///
/// *Estimated shaded pixels* is defined over a bounding box that accumulates
/// **placed** vertices, so a framing taken on trust makes that box non-finite
/// and the counter gate built to catch growth passes rather than fails
/// (`docs/runtime.md`, *The render surface boundary*). A poisoned counter is
/// worse than a visibly wrong frame, because nothing downstream can tell it
/// from a healthy one.
///
/// **The mechanism is saturation rather than the NaN comparison that document
/// names**, and that is a finding rather than a quibble: the counted quantity
/// is an integer, so a non-finite box reaches it through a float-to-integer
/// cast, which in Rust saturates. A NaN lands on **zero** — every ceiling
/// holds, and the figure reads to a reviewer as *nothing was shaded* rather
/// than as poison. An infinity lands on `u64::MAX`, which every ceiling
/// catches loudly. So the two non-finite cases are not symmetric, the NaN is
/// the dangerous one, and `> 0` below is the assertion that sees it.
///
/// **Wrong build:** records the frame and refuses afterwards, or refuses the
/// draw but lets the bounding box accumulate first — each of which leaves a
/// frame whose figure no ceiling can catch.
#[test]
fn surf_6_a_refused_framing_never_reaches_the_counters() {
    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());
    let before = FrameCounters::of(&rendering.stage.frame());
    assert!(
        before.estimated_shaded_pixels > 0,
        "the fixture shades something, or a poisoned figure and this one are the same number"
    );

    for (label, refused, _) in refused_framings() {
        rendering.runtime.advance(support::frame());
        assert!(
            rendering.stage.begin_frame(refused).is_err(),
            "{label}: refused"
        );
    }

    let after = FrameCounters::of(&rendering.stage.frame());
    assert_eq!(
        after, before,
        "the surviving frame's counters are the ones it was recorded with"
    );
    assert!(
        after.estimated_shaded_pixels > 0,
        "and the figure a ceiling is compared against is still a figure — a NaN box would \
         saturate to zero here, under every ceiling anyone could commit"
    );
    for vertex in rendering.stage.frame().all_geometry() {
        assert!(
            vertex[0].is_finite() && vertex[1].is_finite(),
            "every placed vertex of the surviving frame is finite"
        );
    }
    for draw in rendering.commands().iter().filter_map(Command::as_draw) {
        assert!(
            draw.bounds.area().is_finite(),
            "and every bounding box the shaded-pixel figure is summed from is finite"
        );
    }
}

// ----------------------------------------- F. the frame has one convention

/// `CONV-8`: a known puppet point lands on a known surface point, under the
/// transform the application supplied — and under a second one.
///
/// The mapping is **data rather than convention**, which is the whole of why
/// this row can exist: without it every structural assertion in this module
/// passes unchanged if the puppet renders upside down.
///
/// **Wrong build:** applies a flip of its own, or bakes an origin the
/// application did not give it — a runtime with an opinion about framing,
/// which puts one answer inside two applications that frame differently.
#[test]
fn conv_8_a_known_puppet_point_lands_on_a_known_surface_point() {
    let mut rendering = rendering("rigged");

    // Under an identity framing the emitted values are puppet space itself.
    rendering.frame_at(plain_framing());
    let commands = rendering.commands();
    let draw = *commands
        .iter()
        .filter_map(Command::as_draw)
        .next()
        .expect("a part draws");
    let node = draw.node;
    let placed_plain = rendering.stage.frame().geometry(draw.geometry).to_vec();
    let in_puppet_space = rendering
        .runtime
        .pose()
        .posed_tree()
        .vertices(node)
        .to_vec();
    assert_eq!(
        placed_plain, in_puppet_space,
        "under an identity transform the emitted values are puppet space"
    );

    // Under the second framing every point is the hand-derived image of the
    // same point: `linear[0] * x + linear[1] * y + translation`, column-major,
    // which is the convention `AccumulatedTransform` already uses.
    let second = second_framing();
    rendering.frame_at(second);
    let commands = rendering.commands();
    let draw = *commands
        .iter()
        .filter_map(Command::as_draw)
        .find(|draw| draw.node == node)
        .expect("the same part draws under the second framing");
    let placed_second = rendering.stage.frame().geometry(draw.geometry).to_vec();

    let t = second.to_surface;
    let by_hand: Vec<[f32; 2]> = in_puppet_space
        .iter()
        .map(|p| {
            [
                t.linear[0][0] * p[0] + t.linear[1][0] * p[1] + t.translation[0],
                t.linear[0][1] * p[0] + t.linear[1][1] * p[1] + t.translation[1],
            ]
        })
        .collect();
    assert_eq!(
        placed_second, by_hand,
        "every emitted point is the image of the same puppet point under the supplied transform"
    );

    // And the stage's own `place`, which exists so that a hand-derivation and
    // a placed vertex cannot disagree about the convention.
    let by_place: Vec<[f32; 2]> = in_puppet_space.iter().map(|p| t.place(*p)).collect();
    assert_eq!(
        placed_second, by_place,
        "and agrees with `SurfaceTransform::place`"
    );

    // `+y` is downward in puppet space and the stage adds no flip: a point at
    // greater puppet `y` lands further down the extent under a framing that
    // does not itself flip.
    let lowest = in_puppet_space
        .iter()
        .enumerate()
        .min_by(|a, b| a.1[1].total_cmp(&b.1[1]));
    let highest = in_puppet_space
        .iter()
        .enumerate()
        .max_by(|a, b| a.1[1].total_cmp(&b.1[1]));
    if let (Some(low), Some(high)) = (lowest, highest)
        && low.1[1] != high.1[1]
    {
        assert!(
            placed_second[low.0][1] < placed_second[high.0][1],
            "a greater puppet `y` lands further down; the stage introduces no flip of its own"
        );
    }
}

/// `CONV-9`: the runtime has no camera, and refuses to invent one.
///
/// The compiler carries most of this — there is no `Default` on `Framing` or
/// `SurfaceTransform` and no way to begin a frame without supplying one, which
/// `render/shapes.rs` checks. What is left is that two different framings give
/// two different frames: a stage that ignored what it was handed would pass
/// every other row here.
#[test]
fn conv_9_the_framing_is_the_applications_and_the_stage_uses_it() {
    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());
    let under_plain = rendering.stage.frame().all_geometry().to_vec();
    rendering.frame_at(second_framing());
    let under_second = rendering.stage.frame().all_geometry().to_vec();
    assert_ne!(
        under_plain, under_second,
        "the frame is placed by the transform the application supplied, not by one the stage chose"
    );
    assert_eq!(
        rendering.stage.frame().framing(),
        second_framing(),
        "the frame reports the framing it was given"
    );
}

/// `CONV-4`, structural half: one convention, never varied by platform.
///
/// One value and no `cfg`. A platform-conditional path here would put the
/// Studio-versus-Live divergence the shared runtime exists to prevent back
/// inside the frame loop, and each platform's own tests would pass.
#[test]
fn conv_4_the_required_surface_is_one_value_on_every_platform() {
    assert_eq!(
        SurfaceRequirements::REQUIRED,
        SurfaceRequirements {
            format: SurfaceFormat::Bgra8Unorm,
            colour_space: ColourSpace::Srgb,
            alpha: AlphaMode::Premultiplied,
        },
        "linear light, premultiplied alpha, a non-sRGB surface with its colour space pinned"
    );
}

/// `CONV-5`: the surface the runtime requires is not an sRGB surface, and its
/// colour space is pinned explicitly.
///
/// **A refusal and never a fallback**: a build that accepted an sRGB surface
/// and compensated would be a second colour convention, which is the thing
/// *The frame has one convention* forbids.
///
/// **Wrong build:** an sRGB surface format — the thing a newcomer "fixes" to.
#[test]
fn conv_5_an_srgb_surface_is_refused_and_so_is_an_unpinned_one() {
    SurfaceRequirements::accept(&SurfaceRequirements::REQUIRED)
        .expect("the required surface is accepted");

    assert_eq!(
        SurfaceRequirements::accept(&SurfaceRequirements {
            format: SurfaceFormat::Bgra8UnormSrgb,
            ..SurfaceRequirements::REQUIRED
        }),
        Err(SurfaceRefused::Format(SurfaceFormat::Bgra8UnormSrgb)),
        "an sRGB surface applies the transfer function a second time and is refused by name"
    );
    assert_eq!(
        SurfaceRequirements::accept(&SurfaceRequirements {
            colour_space: ColourSpace::Unspecified,
            ..SurfaceRequirements::REQUIRED
        }),
        Err(SurfaceRefused::ColourSpace(ColourSpace::Unspecified)),
        "a default is not a pin"
    );
    assert_eq!(
        SurfaceRequirements::accept(&SurfaceRequirements {
            alpha: AlphaMode::Opaque,
            ..SurfaceRequirements::REQUIRED
        }),
        Err(SurfaceRefused::Alpha(AlphaMode::Opaque)),
        "the frame is premultiplied, and a refusal names the field that disagreed"
    );
}

/// `DRAW-4`'s target half, stated once: nothing but a pass opens a target that
/// is not the surface.
#[test]
fn surf_2_no_command_targets_anything_but_the_surface_or_an_opened_pass() {
    let mut rendering = rendering("rigged");
    rendering.frame_at(plain_framing());
    let commands = rendering.commands();
    let opened: Vec<Target> = commands
        .iter()
        .filter_map(Command::as_pass)
        .map(|pass| pass.target)
        .collect();
    for draw in commands.iter().filter_map(Command::as_draw) {
        assert!(
            draw.target.is_surface() || opened.contains(&draw.target),
            "a draw targets the surface or a buffer some pass opened, and nothing else"
        );
    }
}

// ------------------------------- what the render corpus unblocked

/// A sample point out of a committed expectation.
fn sample_point(sample: &serde_json::Value) -> [f32; 2] {
    let at = sample["at"].as_array().expect("a sample names a point");
    [
        at[0].as_f64().expect("a coordinate") as f32,
        at[1].as_f64().expect("a coordinate") as f32,
    ]
}

/// Whether the frame's restriction on a stated node admits a stated point.
fn admits(rendering: &Rendering, node: Id, point: [f32; 2]) -> bool {
    let commands = rendering.commands();
    let draw = commands
        .iter()
        .filter_map(Command::as_draw)
        .find(|draw| rendering.runtime.node_id(draw.node) == node)
        .copied()
        .expect("the masked node draws");
    rendering
        .stage
        .frame()
        .restriction(draw.masks)
        .admits(point)
}

/// `DRAW-6`: a mask restricts the node that names it, by the mask part's
/// **evaluated** geometry.
///
/// `masked`'s veil covers `[0, 40]²` at the neutral keypoint and
/// `[60, 100] × [0, 40]` driven — disjoint in x, so the two readings disagree
/// at every committed point rather than at a few.
///
/// **Wrong build:** resolves the mask against **rest** geometry, which agrees
/// with the requirement at the neutral keypoint and disagrees everywhere the
/// rig is actually posed — the failure a rigger sees only in motion.
#[test]
fn draw_6_a_mask_restricts_by_the_mask_parts_evaluated_geometry() {
    let mut rendering = rendering("masked");
    let expected = support::expectations(rendering.runtime.puppet());
    let node = support::id(&expected, "masked");
    let control = support::id(&expected, "control");
    let parameter = support::id(&expected, "parameter");
    let samples = expected["samples"].as_array().expect("committed samples");

    rendering.frame_at(plain_framing());
    for sample in samples {
        assert_eq!(
            admits(&rendering, node, sample_point(sample)),
            sample["neutral"].as_bool().expect("a committed answer"),
            "at the neutral keypoint, {:?}",
            sample["at"]
        );
    }

    // The control part names no mask and is restricted by nothing, at either
    // end — so a build that restricted everything passes neither half.
    assert!(
        admits(&rendering, control, [10.0, 10.0]),
        "a part no mask names draws unrestricted"
    );

    let handle = support::parameter_handle(&rendering.runtime, parameter);
    rendering
        .runtime
        .drive_parameter(handle, &[1.0])
        .expect("the reveal parameter has no other base driver");
    rendering.frame_at(plain_framing());
    for sample in samples {
        assert_eq!(
            admits(&rendering, node, sample_point(sample)),
            sample["driven"].as_bool().expect("a committed answer"),
            "driven, {:?} — the restriction moved with the mask's evaluated geometry",
            sample["at"]
        );
    }
}

/// `DRAW-7`: a part no mask names is restricted by nothing, and the reference
/// is resolved by identifier.
#[test]
fn draw_7_a_part_no_mask_names_is_restricted_by_nothing() {
    let mut removed = rendering("masked:reference-removed");
    removed.frame_at(plain_framing());
    let expected = support::expectations(removed.runtime.puppet());
    let node = support::id(&expected, "masked");
    for point in [[10.0f32, 10.0], [30.0, 30.0], [80.0, 10.0], [99.0, 99.0]] {
        assert!(
            admits(&removed, node, point),
            "with its mask reference gone the part draws unrestricted at {point:?}"
        );
    }

    // The same part, renamed and reordered, is still restricted by the same
    // part: the frame uses the identifier, which the stored-form criteria
    // assert survives and this asserts is what the frame reads.
    let mut renamed = support::puppet("masked");
    for node in &mut renamed.nodes {
        node.name = format!("{}-renamed", node.name);
    }
    renamed.nodes.reverse();
    let runtime = Runtime::install(renamed);
    let prepared = PreparedPuppet::of(&runtime);
    let mut stage = RenderStage::new();
    stage.reserve_for(&prepared);
    let mut recorder = stage
        .begin_frame(plain_framing())
        .expect("a finite framing begins a frame");
    recorder.record(&prepared, runtime.pose().posed_tree());
    let rendering = Rendering {
        runtime,
        prepared,
        stage,
    };
    assert!(
        admits(&rendering, node, [10.0, 10.0]),
        "after a rename and a reorder the same part restricts the same part"
    );
}

/// `DRAW-10`: several masks on one node **union**.
///
/// The four committed points separate the union from the two candidates that
/// look right on a fixture carrying one mask: intersecting, and keeping only
/// the last entry read. Neither region contains the other, which is what stops
/// the third rule agreeing with the first.
#[test]
fn draw_10_several_masks_on_one_node_union() {
    let mut rendering = rendering("masked:two");
    rendering.frame_at(plain_framing());
    let expected = support::expectations(rendering.runtime.puppet());
    let node = support::id(&expected, "masked");

    for sample in expected["samples"].as_array().expect("committed samples") {
        assert_eq!(
            admits(&rendering, node, sample_point(sample)),
            sample["admitted"].as_bool().expect("a committed answer"),
            "{} — the entries union",
            sample["where"].as_str().unwrap_or("")
        );
    }
}

/// `DRAW-11`: a mask may be inverted, and inverting one inverts only that one.
///
/// `masked:inverted` is `masked:two` with one entry inverted and nothing else
/// changed, so the same four points answer the other way. The fixture also
/// commits what a build inverting the **composed** restriction would give,
/// which agrees with the rule at one point only.
///
/// **Wrong build:** inverts the composed restriction, which agrees whenever a
/// node carries exactly one mask and disagrees on every node carrying two.
#[test]
fn draw_11_inverting_one_mask_inverts_only_that_one() {
    let mut rendering = rendering("masked:inverted");
    rendering.frame_at(plain_framing());
    let expected = support::expectations(rendering.runtime.puppet());
    let node = support::id(&expected, "masked");
    let samples = expected["samples"].as_array().expect("committed samples");
    let composed = expected["composed_inversion"]
        .as_array()
        .expect("what the composed inversion would give");

    let got: Vec<bool> = samples
        .iter()
        .map(|sample| admits(&rendering, node, sample_point(sample)))
        .collect();
    let want: Vec<bool> = samples
        .iter()
        .map(|sample| sample["admitted"].as_bool().expect("a committed answer"))
        .collect();
    assert_eq!(
        got, want,
        "each entry's own inversion is applied before the union"
    );

    let wrong: Vec<bool> = composed
        .iter()
        .map(|v| v.as_bool().expect("a committed answer"))
        .collect();
    assert_ne!(
        got, wrong,
        "inverting the composed restriction is a different answer, and not this one"
    );
}

/// The affine image of a point under a column-major linear part and a
/// translation: `linear[0] * x + linear[1] * y + translation`.
fn place(linear: [[f32; 2]; 2], translation: [f32; 2], p: [f32; 2]) -> [f32; 2] {
    [
        linear[0][0] * p[0] + linear[1][0] * p[1] + translation[0],
        linear[0][1] * p[0] + linear[1][1] * p[1] + translation[1],
    ]
}

/// One node's own matrix from its stored components: **scale, then rotation,
/// then translation** (`docs/evaluation.md`).
fn own(rotation: f32, scale: [f32; 2], translation: [f32; 2]) -> ([[f32; 2]; 2], [f32; 2]) {
    // **Radians, as stored.** `docs/format.md` states that every angle in a
    // puppet file is in radians — a node transform's `rotation` and a joint's
    // `angle` alike — so there is nothing to convert here. This read the field
    // as degrees before that rule was written down, and no acceptance test
    // pinned either convention, which is how the two halves disagreed without
    // anything failing.
    let (sin, cos) = rotation.sin_cos();
    (
        [
            [scale[0] * cos, scale[0] * sin],
            [-scale[1] * sin, scale[1] * cos],
        ],
        translation,
    )
}

/// `above * own`: the ancestor's accumulated matrix applied to the node's own.
fn compose(
    above: ([[f32; 2]; 2], [f32; 2]),
    own: ([[f32; 2]; 2], [f32; 2]),
) -> ([[f32; 2]; 2], [f32; 2]) {
    let (a, at) = above;
    let (b, bt) = own;
    (
        [
            [
                a[0][0] * b[0][0] + a[1][0] * b[0][1],
                a[0][1] * b[0][0] + a[1][1] * b[0][1],
            ],
            [
                a[0][0] * b[1][0] + a[1][0] * b[1][1],
                a[0][1] * b[1][0] + a[1][1] * b[1][1],
            ],
        ],
        place(a, at, bt),
    )
}

/// `CONV-1`: a child's accumulated transform is `above * own`, with a
/// **column-major** linear part.
///
/// `transform-chain`'s parent is rotated **and** non-uniformly scaled, so the
/// other multiplication order disagrees; the composed linear part is
/// asymmetric, so a transposed one disagrees; and the pair produces a shear,
/// which a translation-rotation-scale triple cannot represent.
///
/// **The expectation is composed here from the rule, not read from a committed
/// vertex list.** A rotation's sine and cosine are not exact in `f32`, so a
/// committed list would be a committed rounding and a correct build would fail
/// against it — which is a correction to the fixture's row in
/// `platform-acceptance.md`, recorded there.
#[test]
fn conv_1_a_childs_transform_is_above_times_own_column_major() {
    let mut rendering = rendering("transform-chain");
    rendering.frame_at(plain_framing());
    let expected = support::expectations(rendering.runtime.puppet());
    let node = support::id(&expected, "node");

    let read = |key: &str| {
        let value = &expected[key];
        let scale = value["scale"].as_array().expect("a scale");
        let translation = value["translation"].as_array().expect("a translation");
        own(
            support::number(value, "rotation") as f32,
            [
                scale[0].as_f64().expect("a number") as f32,
                scale[1].as_f64().expect("a number") as f32,
            ],
            [
                translation[0].as_f64().expect("a number") as f32,
                translation[1].as_f64().expect("a number") as f32,
            ],
        )
    };
    let accumulated = compose(read("parent"), read("child"));

    let mesh: Vec<[f32; 2]> = expected["mesh"]
        .as_array()
        .expect("the committed mesh")
        .iter()
        .map(|p| {
            let p = p.as_array().expect("a vertex is a pair");
            [
                p[0].as_f64().expect("a number") as f32,
                p[1].as_f64().expect("a number") as f32,
            ]
        })
        .collect();
    let want: Vec<[f32; 2]> = mesh
        .iter()
        .map(|v| place(accumulated.0, accumulated.1, *v))
        .collect();

    let commands = rendering.commands();
    let draw = commands
        .iter()
        .filter_map(Command::as_draw)
        .find(|draw| rendering.runtime.node_id(draw.node) == node)
        .expect("the art draws");
    assert_eq!(
        rendering.stage.frame().geometry(draw.geometry).to_vec(),
        want,
        "the accumulated transform is `above * own` with a column-major linear part"
    );
}

/// `CONV-3`: the axis convention survives the render stage — `+y` is downward
/// in puppet space and the stage adds no flip of its own.
///
/// `y-pair`'s two parts are identical but for a positive `y` translation, so a
/// difference in the frame can only be that translation.
///
/// **Wrong build:** a flip inside the stage, under which every other
/// structural assertion in this module still passes and every rig renders
/// upside down.
#[test]
fn conv_3_the_axis_convention_survives_the_stage() {
    let mut rendering = rendering("y-pair");
    rendering.frame_at(plain_framing());
    let commands = rendering.commands();
    let drawn: Vec<&rigel_runtime::render::Draw> =
        commands.iter().filter_map(Command::as_draw).collect();
    assert_eq!(
        drawn.len(),
        2,
        "the fixture draws its pair and nothing else"
    );

    let frame = rendering.stage.frame();
    let upper = frame.geometry(drawn[0].geometry).to_vec();
    let lower = frame.geometry(drawn[1].geometry).to_vec();
    for (a, b) in upper.iter().zip(lower.iter()) {
        assert_eq!(a[0], b[0], "the pair differs in `y` alone");
        assert!(
            a[1] < b[1],
            "the part at the greater puppet `y` emits the greater `y`: {a:?} against {b:?}"
        );
    }

    // And the sign agrees with what the tree stage produced, so the stage
    // introduces nothing of its own on top of the convention.
    let posed = rendering.runtime.pose().posed_tree();
    let in_puppet_space = posed.vertices(drawn[1].node).to_vec();
    assert_eq!(
        lower, in_puppet_space,
        "under an identity framing the emitted values are puppet space itself"
    );
}

/// `LOOP-2`: resolving what a part draws with is a lookup, not a search.
///
/// `textures-many` against `textures-few`: equal parts, equal meshes, equal
/// tree, different distinct-texture counts. **Iterations, not evaluations** —
/// the distinction a per-frame-work assertion alone does not make.
///
/// **Wrong build:** scans the texture list or the prepared set per part, which
/// is free on a fixture and linear in the rig.
#[test]
fn loop_2_resolving_what_a_part_draws_with_is_a_lookup() {
    let spent = |name: &str| {
        let mut rendering = rendering(name);
        let before = rendering.stage.counters();
        rendering.frame_at(plain_framing());
        let after = rendering.stage.counters();
        after.lookup_iterations - before.lookup_iterations
    };
    assert_eq!(
        spent("textures-many"),
        spent("textures-few"),
        "the iterations spent finding each part's texture and prepared state do not grow with \
         how many distinct textures the puppet carries"
    );
}

/// `LOOP-3`: a mask costs no search.
///
/// `masked` against `masked:many-parts` — many more parts, the same single
/// masked node. A mask reference is resolved at install, so what remains per
/// frame is a lookup and must not become a search.
#[test]
fn loop_3_a_mask_costs_no_search() {
    let spent = |name: &str| {
        let mut rendering = rendering(name);
        let before = rendering.stage.counters();
        rendering.frame_at(plain_framing());
        let after = rendering.stage.counters();
        after.mask_lookup_iterations - before.mask_lookup_iterations
    };
    assert_eq!(
        spent("masked"),
        spent("masked:many-parts"),
        "the iterations spent finding a node's masks do not grow with the puppet's part count"
    );
}

/// `DRAW-16`, the clause `rigged` cannot reach: driving a composite's opacity
/// to **exactly one** leaves its offscreen pass in place.
///
/// **Why this needs `grouped` and why the test above is not enough.**
/// `rigged`'s root composite carries `screen` *and* an opacity below one, so it
/// is non-flattenable for two independent reasons, and nothing in `rigged`
/// drives that opacity — so driving every parameter there never moves it, and
/// would still see a pass if it did. `grouped`'s composite carries `normal`,
/// no mask, and an opacity that is the **only** reason it is not flattened,
/// driven to exactly one by a parameter whose far keypoint is `1.0`.
///
/// **Wrong build:** decides flattening per frame, which makes the
/// offscreen-pass counter pose-dependent — culling arriving by a second route,
/// and past every criterion written against the first.
#[test]
fn draw_16_a_composite_at_opacity_one_still_has_its_pass() {
    let mut rendering = rendering("grouped");
    rendering.frame_at(plain_framing());
    let at_neutral = FrameCounters::of(&rendering.stage.frame()).offscreen_passes;
    assert_eq!(
        at_neutral, 1,
        "the composite can reach an opacity below one, so it is not flattened"
    );

    let parameter = rendering.runtime.puppet().parameters[0].id;
    let handle = support::parameter_handle(&rendering.runtime, parameter);
    rendering
        .runtime
        .drive_parameter(handle, &[1.0])
        .expect("the fade parameter has no other base driver");
    rendering.frame_at(plain_framing());

    let group = rendering
        .runtime
        .puppet()
        .nodes
        .iter()
        .find(|node| node.body.opacity().is_some() && node.parent != Id(0))
        .expect("the group");
    let commands = rendering.commands();
    let composed = commands
        .iter()
        .filter_map(Command::as_compose)
        .find(|compose| rendering.runtime.node_id(compose.node) == group.id)
        .expect("the group is still composed back");
    assert_eq!(
        composed.opacity, 1.0,
        "the frame holds an opacity of exactly one, which is the case that tempts a build to \
         flatten"
    );
    assert_eq!(
        FrameCounters::of(&rendering.stage.frame()).offscreen_passes,
        at_neutral,
        "flattening is decided from what the puppet can reach, never from what a frame holds"
    );
}

/// `DRAW-5`, structural half: grouping changes what the frame does.
///
/// `grouped` and `grouped:flat` carry identical parts, identical geometry and
/// the same opacity in total — one on the group, one on each member —
/// differing only in whether a composite encloses the overlapping pair. The
/// picture half is a gate: whether the overlap reads differently, and whether
/// the grouped one shows a seam, is a claim about values and this project
/// asserts on structure.
#[test]
fn draw_5_grouping_changes_what_the_frame_does() {
    let mut grouped = rendering("grouped");
    grouped.frame_at(plain_framing());
    let grouped_commands = grouped.commands();

    let mut flat = rendering("grouped:flat");
    flat.frame_at(plain_framing());
    let flat_commands = flat.commands();

    // The same two parts draw in both.
    let drawn = |commands: &[Command]| commands.iter().filter_map(Command::as_draw).count();
    assert_eq!(
        drawn(&grouped_commands),
        drawn(&flat_commands),
        "the pair draws the same parts; only the grouping differs"
    );

    // Grouped: the members target a buffer, carry no opacity of their own, and
    // the group's opacity applies once, on the composition back.
    let pass = grouped_commands
        .iter()
        .filter_map(Command::as_pass)
        .next()
        .expect("the composite opens a pass");
    for draw in grouped_commands.iter().filter_map(Command::as_draw) {
        assert_eq!(
            draw.target, pass.target,
            "the members draw into the group's buffer"
        );
        assert_eq!(
            draw.opacity, 1.0,
            "the members are opaque; the group is not"
        );
    }
    let composed = grouped_commands
        .iter()
        .filter_map(Command::as_compose)
        .next()
        .expect("the group is composited back");
    assert!(
        composed.opacity < 1.0,
        "the group's opacity applies once, to the composed group"
    );

    // Flat: no pass at all, and the opacity is on each member instead — which
    // is the picture a build treating a composite as a plain container would
    // produce from `grouped`'s file.
    assert!(
        flat_commands
            .iter()
            .filter_map(Command::as_pass)
            .next()
            .is_none(),
        "with no composite there is no offscreen pass"
    );
    for draw in flat_commands.iter().filter_map(Command::as_draw) {
        assert!(
            draw.target.is_surface(),
            "the parts draw straight to the surface"
        );
        assert!(draw.opacity < 1.0, "each member carries the opacity itself");
    }
}

/// `DRAW-12`, structural half: masking a composite is not masking each of its
/// members.
///
/// `masked:composite` and `masked:members` carry the same mask part, the same
/// two overlapping opaque parts and the same geometry. The composite case
/// restricts the group **once, after its members have composed**; the member
/// case restricts each member's own draw.
///
/// **Wrong build:** expands a mask on a composite into a mask on each member,
/// which is the shortcut `docs/requirements/puppet.md` says is **not**
/// equivalent — with a soft-edged mask it applies the partial alpha twice and
/// leaves a seam at the overlap. The seam is a claim about values and is the
/// gate half.
#[test]
fn draw_12_masking_a_composite_is_not_masking_each_member() {
    let mut on_group = rendering("masked:composite");
    on_group.frame_at(plain_framing());
    let group_commands = on_group.commands();

    let composed = group_commands
        .iter()
        .filter_map(Command::as_compose)
        .next()
        .expect("the group is composited back");
    assert!(
        !composed.masks.is_empty(),
        "the composite's restriction is carried on the composition back, after its members \
         have composed"
    );
    for draw in group_commands.iter().filter_map(Command::as_draw) {
        if draw.target.is_surface() {
            continue; // the mask part itself is not drawn; nothing else is at the surface
        }
        assert!(
            draw.masks.is_empty(),
            "a member of a masked group carries no restriction of its own"
        );
    }

    let mut on_members = rendering("masked:members");
    on_members.frame_at(plain_framing());
    let member_commands = on_members.commands();

    let composed = member_commands
        .iter()
        .filter_map(Command::as_compose)
        .next()
        .expect("the group is still composited back");
    assert!(
        composed.masks.is_empty(),
        "with the mask on the members the composite carries none"
    );
    let restricted = member_commands
        .iter()
        .filter_map(Command::as_draw)
        .filter(|draw| !draw.masks.is_empty())
        .count();
    assert_eq!(
        restricted, 2,
        "each member carries the restriction itself — which is the shortcut that is not \
         equivalent, not a different file by accident"
    );
}

/// `CNT-5`, the whole-variety form: recording a frame allocates nothing over a
/// fixture exercising every **render** path at once.
///
/// **Not `LOOP-1`**, which it used to cite: that row is about per-frame work
/// following what draws, not about allocation. And the
/// `concerns/performance.md` entry about a fixture exercising every stage at
/// once asks for a Bézier track, a release blend, a blend-in, a physics chain,
/// a mapped channel and a clamp — `render-variety` carries none of them. This
/// is the render stage's version of that entry and does not close it. `render-variety` puts a composite inside a composite, a masked part
/// inside the inner one, every blend mode, a driven opacity, two parts sharing
/// a texture, an **inert** deformer and a node whose composed transform
/// overflows into one frame.
///
/// **Wrong build:** allocates on a path the narrow tests do not reach — a
/// collection per composite, a buffer grown for a mask, a fallback that builds
/// a vector when a transform is not finite.
#[test]
fn loop_1_recording_the_whole_variety_allocates_nothing() {
    let mut rendering = rendering("render-variety");
    rendering.frame_at(plain_framing());

    let parameter = rendering.runtime.puppet().parameters[0].id;
    let allocated = crate::counting::peak_bytes(|| {
        for step in 0..200 {
            if let Some(handle) = rendering.runtime.parameter(parameter) {
                let at = f64::from(step % 11) / 10.0;
                let _ = rendering.runtime.drive_parameter(handle, &[at]);
            }
            rendering.runtime.advance(support::frame());
            let mut recorder = rendering
                .stage
                .begin_frame(plain_framing())
                .expect("a finite framing begins a frame");
            recorder.record(&rendering.prepared, rendering.runtime.pose().posed_tree());
        }
    });
    assert_eq!(
        allocated, 0,
        "no frame allocates, on any path the stage can take"
    );
}

/// `DRAW-8`, over the variety: every emitted coordinate is finite even where a
/// composed transform is not.
///
/// `render-variety` nests finite scales that overflow when they compose, so the
/// tree stage's fallback fires — and the stage places geometry from the
/// **accumulated** transform and the **evaluated** vertices, which are the two
/// guarded quantities. A frame carrying a non-finite coordinate is
/// [I2](../../../../docs/invariants.md) breached on the path that reaches a
/// stream.
#[test]
fn draw_8_a_non_finite_composed_transform_still_emits_finite_geometry() {
    let mut rendering = rendering("render-variety");
    rendering.frame_at(plain_framing());
    for vertex in rendering.stage.frame().all_geometry() {
        assert!(
            vertex[0].is_finite() && vertex[1].is_finite(),
            "every placed vertex is finite, including beneath a transform that overflowed"
        );
    }
}

// ------------------- C, continued: what the backend boundary carries

/// One call a backend was asked to make, in the order it was asked.
///
/// `Recording` above answers *what was created*; `WARM-4` and `WARM-5` are
/// about **when**, and an ordering is the one thing a counter cannot show. A
/// puppet is named here by the address of the [`PreparedPuppet`] the call was
/// about, which tells two of them apart without this module knowing anything
/// about what one holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Call {
    Prepare(usize),
    Release(usize),
    Submit,
    Present,
}

/// Which prepared puppet a call was about.
fn addressed(prepared: &PreparedPuppet) -> usize {
    std::ptr::from_ref(prepared) as usize
}

/// A backend that records the order it was called in, and counts as
/// [`Recording`] does.
///
/// Implemented here, outside the crate, for the reason `Recording` is: an
/// assertion about what a submission does must not be an assertion about
/// `rigel-runtime`'s own stub. It needs no device and no graphics library.
#[derive(Default)]
struct Sequenced {
    calls: Vec<Call>,
    counters: DeviceCounters,
}

impl Sequenced {
    /// How many frames reached the device.
    fn presented(&self) -> usize {
        self.calls
            .iter()
            .filter(|call| **call == Call::Present)
            .count()
    }
}

impl Backend for Sequenced {
    fn configure(&mut self, offered: &SurfaceRequirements) -> Result<(), SurfaceRefused> {
        SurfaceRequirements::accept(offered)
    }

    fn prepare(
        &mut self,
        prepared: &PreparedPuppet,
        _puppet: &Puppet,
    ) -> Result<(), BackendRefused> {
        self.calls.push(Call::Prepare(addressed(prepared)));
        self.counters.pipelines_prepared += prepared.prepared().len() as u64;
        self.counters.resource_creations += prepared.prepared().len() as u64;
        Ok(())
    }

    fn release(&mut self, prepared: &PreparedPuppet) {
        self.calls.push(Call::Release(addressed(prepared)));
    }

    fn submit(&mut self, _frame: &rigel_runtime::render::Frame<'_>) -> Result<(), BackendRefused> {
        self.calls.push(Call::Submit);
        Ok(())
    }

    fn present(&mut self) -> Result<(), BackendRefused> {
        self.calls.push(Call::Present);
        Ok(())
    }

    fn counters(&self) -> DeviceCounters {
        self.counters
    }
}

/// One presented frame: the displayed puppet advanced, recorded, submitted and
/// presented, with a second puppet recorded alongside it when there is one.
///
/// Returns **the displayed puppet's own** commands — filtered by the recording
/// its `record` returned, the way `SURF-4` separates two puppets sharing one
/// frame — and the nodes it drew, in stream order.
fn present_frame(
    stage: &mut RenderStage,
    backend: &mut Sequenced,
    displayed: &mut Runtime,
    displayed_prepared: &PreparedPuppet,
    alongside: Option<(&mut Runtime, &PreparedPuppet)>,
) -> (Vec<Command>, Vec<Id>) {
    displayed.advance(support::frame());
    let mut recorder = stage
        .begin_frame(plain_framing())
        .expect("a finite framing begins a frame");
    let recorded = recorder.record(displayed_prepared, displayed.pose().posed_tree());
    if let Some((second, second_prepared)) = alongside {
        second.advance(support::frame());
        recorder.record(second_prepared, second.pose().posed_tree());
    }
    backend
        .submit(&stage.frame())
        .expect("a recorded frame is submitted");
    backend.present().expect("a submitted frame is presented");

    let commands: Vec<Command> = stage
        .frame()
        .commands()
        .iter()
        .filter(|command| match command {
            Command::Draw(draw) => draw.puppet == recorded,
            Command::Open(pass) => pass.puppet == recorded,
            Command::Compose(compose) => compose.puppet == recorded,
        })
        .copied()
        .collect();
    let drawn: Vec<Id> = commands
        .iter()
        .filter_map(Command::as_draw)
        .map(|draw| displayed.node_id(draw.node))
        .collect();
    (commands, drawn)
}

/// `WARM-4`: preparing a second puppet never runs on the frame thread of one
/// already displayed.
///
/// With `rigged` presenting, `stress` arrives alongside: loaded, installed,
/// its render states enumerated and the device asked to create what they need
/// — all of it **between** two of the displayed puppet's frames. The three
/// assertions the row names: no frame of `rigged` carries a non-zero
/// resource-creation counter, no frame is skipped, and `rigged`'s own draws
/// are unchanged throughout.
///
/// **Wrong build:** installs inline, so loading a large puppet from a stranger
/// is a visible stall on stream — and a hostile file must not be able to stall
/// the render loop while it is being refused.
///
/// **What a single-threaded test can and cannot see.** That no work happens
/// *on the frame thread* is an obligation on the host application's ordering,
/// which this surface cannot enforce; what is asserted here is the half that
/// is the runtime's — that nothing between `begin_frame` and `present` creates
/// a resource, that the frame number keeps its cadence across the arrival, and
/// that a second puppet appearing in the stage leaves the first's stream
/// untouched, command for command. **This test sequences the calls itself, so
/// it asserts over its own ordering**; that no *other* ordering is reachable
/// is the row's code half, `scripts/no-backend-in-the-runtime.sh`, which
/// refuses a `Backend` held anywhere in the crate a non-test path can reach.
#[test]
fn warm_4_preparing_a_second_puppet_never_runs_on_the_frame_thread() {
    let mut displayed = support::installed("rigged");
    let displayed_prepared = PreparedPuppet::of(&displayed);
    let mut backend = Sequenced::default();
    backend
        .prepare(&displayed_prepared, displayed.puppet())
        .expect("the displayed puppet is prepared on the load path");
    let mut stage = RenderStage::new();
    stage.reserve_for(&displayed_prepared);

    let expected = expected_drawn(displayed.puppet());
    assert!(
        !expected.is_empty(),
        "the displayed puppet draws something, or this row asserts nothing"
    );

    let mut streams: Vec<Vec<Command>> = Vec::new();
    let mut numbers = Vec::new();
    let mut created_in_frame = Vec::new();

    for _ in 0..3 {
        let before = backend.counters().resource_creations;
        let (commands, drawn) = present_frame(
            &mut stage,
            &mut backend,
            &mut displayed,
            &displayed_prepared,
            None,
        );
        created_in_frame.push(backend.counters().resource_creations - before);
        numbers.push(stage.frame().number());
        streams.push(commands);
        assert_eq!(
            drawn, expected,
            "before the second puppet arrives, the displayed puppet draws its own parts"
        );
    }

    // The second puppet's whole arrival, off the frame path: a file from
    // outside loaded, installed, its render states enumerated, and the device
    // asked to create them.
    let before_arrival = backend.counters().resource_creations;
    let (mut stress, _scratch) = workload(rigel_workload::Dimensions::stress(), "warm-4-stress");
    let stress_prepared = PreparedPuppet::of(&stress);
    stage.reserve_for(&stress_prepared);
    backend
        .prepare(&stress_prepared, stress.puppet())
        .expect("the second puppet is prepared on the loading path");
    assert!(
        backend.counters().resource_creations > before_arrival,
        "the second puppet's arrival creates something, or this row asserts nothing"
    );

    for _ in 0..3 {
        let before = backend.counters().resource_creations;
        let (commands, drawn) = present_frame(
            &mut stage,
            &mut backend,
            &mut displayed,
            &displayed_prepared,
            Some((&mut stress, &stress_prepared)),
        );
        created_in_frame.push(backend.counters().resource_creations - before);
        numbers.push(stage.frame().number());
        streams.push(commands);
        assert_eq!(
            drawn, expected,
            "with the second puppet alongside, the displayed puppet still draws its own parts"
        );
    }

    assert!(
        stage.frame().commands().len() > streams[0].len(),
        "the second puppet is genuinely alongside — the frame carries its commands too, or \
         this row asserts nothing"
    );
    assert!(
        created_in_frame.iter().all(|created| *created == 0),
        "no frame of the displayed puppet creates a GPU resource: {created_in_frame:?}"
    );
    assert!(
        numbers.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "no frame is skipped while a second puppet is loaded alongside: {numbers:?}"
    );
    for (index, stream) in streams.iter().enumerate() {
        assert_eq!(
            stream, &streams[0],
            "frame {index}: the already-displayed puppet's own draws are unchanged throughout"
        );
    }
    assert_eq!(
        backend.presented(),
        streams.len(),
        "every frame recorded reached the device — none was skipped at the boundary either"
    );
}

/// `WARM-5`: a replace prepares the new puppet before anything of the old one
/// is released.
///
/// **The changed file is `rigged:masked-pair`.** The catalogue's rule is that
/// a `rigged:<change>` fixture is `rigged` with *exactly one change*, which is
/// what *the same puppet, from a changed file* means; saving a modified
/// `rigged` into a scratch directory instead would put the write path inside a
/// criterion that is not about it. This one is chosen among them because its
/// change is visible in the **command stream**: a second mask names a second
/// part, and a part a mask names is not drawn (`DRAW-9`), so the old and new
/// draw sequences differ node for node rather than only in geometry — which is
/// what makes *every frame until the swap carries the old puppet's draws* an
/// assertion with two distinguishable answers.
///
/// The peak of two puppets resident is accepted and is the price of
/// [I4](../../../../docs/invariants.md) (`docs/runtime.md`, *Loading never
/// disturbs what is already there*).
///
/// **What a single-threaded test can and cannot see**, as in `WARM-4`: the
/// order of `prepare` and `release` is the host's to issue, and what is
/// asserted here is that the boundary records it in that order, that no frame
/// mixes the two puppets, that nothing is prepared or released inside a
/// frame's submission, and that no frame after the swap creates a resource.
/// That the runtime cannot take either call into the frame path is the row's
/// code half, `scripts/no-backend-in-the-runtime.sh`. **The peak of two
/// puppets resident is asserted by nothing**, here or anywhere: resident bytes
/// is a budget rather than a counted quantity, so the soak is the only thing
/// that could see it.
#[test]
fn warm_5_a_replace_prepares_the_new_puppet_before_releasing_the_old() {
    let mut old = support::installed("rigged");
    let old_prepared = PreparedPuppet::of(&old);
    let mut backend = Sequenced::default();
    backend
        .prepare(&old_prepared, old.puppet())
        .expect("the displayed puppet is prepared on the load path");
    let mut stage = RenderStage::new();
    stage.reserve_for(&old_prepared);

    let old_expected = expected_drawn(old.puppet());
    assert!(
        !old_expected.is_empty(),
        "the displayed puppet draws something, or this row asserts nothing"
    );
    let mut numbers = Vec::new();

    for _ in 0..3 {
        let (_, drawn) = present_frame(&mut stage, &mut backend, &mut old, &old_prepared, None);
        numbers.push(stage.frame().number());
        assert_eq!(
            drawn, old_expected,
            "every frame until the swap carries the old puppet's draws"
        );
    }

    // The replace, off the frame path: the changed file is loaded, installed
    // and prepared while the old puppet is still the one being presented.
    let mut new = support::installed("rigged:masked-pair");
    let new_prepared = PreparedPuppet::of(&new);
    let new_expected = expected_drawn(new.puppet());
    assert_ne!(
        new_expected, old_expected,
        "the reloaded file draws a different sequence, or this row asserts nothing"
    );
    stage.reserve_for(&new_prepared);
    backend
        .prepare(&new_prepared, new.puppet())
        .expect("the new puppet is prepared before the swap");

    // One more frame of the old puppet: the new one is complete and prepared,
    // nothing of the old one has been released, and the old one is still what
    // is displayed.
    let (_, drawn) = present_frame(&mut stage, &mut backend, &mut old, &old_prepared, None);
    numbers.push(stage.frame().number());
    assert_eq!(
        drawn, old_expected,
        "the old puppet is still the one presented until the swap"
    );

    // The swap, and only then the release.
    let at_swap = backend.counters().resource_creations;
    backend.release(&old_prepared);

    for _ in 0..3 {
        let (_, drawn) = present_frame(&mut stage, &mut backend, &mut new, &new_prepared, None);
        numbers.push(stage.frame().number());
        assert_eq!(
            drawn, new_expected,
            "every frame after the swap carries the new puppet's draws, and no frame mixes the two"
        );
        assert_eq!(
            backend.counters().resource_creations,
            at_swap,
            "no frame after the swap creates a resource"
        );
    }

    let prepared_new = backend
        .calls
        .iter()
        .position(|call| *call == Call::Prepare(addressed(&new_prepared)))
        .expect("the new puppet was prepared");
    let released_old = backend
        .calls
        .iter()
        .position(|call| *call == Call::Release(addressed(&old_prepared)))
        .expect("the old puppet was released");
    assert!(
        prepared_new < released_old,
        "the new puppet is prepared before anything of the old one is released: {:?}",
        backend.calls
    );
    assert!(
        backend
            .calls
            .windows(2)
            .all(|pair| pair[0] != Call::Submit || pair[1] == Call::Present),
        "nothing is prepared or released between a frame's submission and its presentation — \
         the swap falls between frames rather than within one: {:?}",
        backend.calls
    );
    assert!(
        numbers.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "no frame is skipped across the replace: {numbers:?}"
    );
}
