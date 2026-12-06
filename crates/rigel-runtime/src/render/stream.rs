//! The command stream: what a frame is, as something that can be read without
//! a graphics device.
//!
//! **The runtime must be able to produce and count a frame without a GPU
//! present**, and the design that delivers it is that the render stage emits an
//! explicit command stream which a backend then submits — so counting is
//! *reading the stream* and CI needs no device (`docs/runtime.md`, *Counters
//! are the requirement*). Counting through the graphics API was ruled out
//! before this subsystem opened: wgpu's noop backend executes no render or
//! compute passes and its textures store no texels, so draw calls, offscreen
//! passes and shaded pixels cannot be recovered from it
//! (`docs/runtime.md`, *What the stack settled*).
//!
//! # Nothing here is a function of the pose
//!
//! Which commands a frame carries, in what order, with which node, target,
//! texture and render state, is fixed by the **puppet**: nothing is culled, and
//! a composite is flattened at install or never (`docs/evaluation.md`,
//! *7. Render*). What a frame supplies is the pose-dependent half — placed
//! geometry, composed opacity, bounds. `DRAW-15` is the counter form of that
//! and is what makes a committed ceiling mean anything, since a ceiling over a
//! pose-dependent quantity is a ceiling over whichever pose the baseline
//! happened to capture.
//!
//! # Why spans rather than borrowed slices
//!
//! A frame's geometry and its mask entries live in buffers sized at install and
//! written over each frame — no frame grows a collection and no frame allocates
//! (`CNT-5`). A [`Command`] therefore carries a [`Span`] into those buffers
//! rather than a slice of them, which keeps the command plain data: `Copy`,
//! `PartialEq` and cheap to capture. `SURF-3` compares two frames **command for
//! command** across a window in which the stage was borrowed mutably again, so
//! the comparison has to survive the frame it was taken from — `commands()` and
//! `geometry()` both hand back slices a test can copy.

use crate::handle::{NodeHandle, TextureHandle};

use super::state::RenderStateHandle;
use super::surface::Extent;

/// A run of entries in one of a frame's buffers.
///
/// Opaque: the only thing to do with one is hand it back to the frame it came
/// from ([`Frame::geometry`], [`Frame::restriction`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Span {
    pub(crate) start: u32,
    pub(crate) len: u32,
}

impl Span {
    /// The empty run, which is what a node carrying no mask and a node with no
    /// mesh both emit.
    pub(crate) const EMPTY: Span = Span { start: 0, len: 0 };

    /// A run from a start and an end in one of the stage's buffers.
    pub(crate) fn between(start: usize, end: usize) -> Span {
        Span {
            start: start as u32,
            len: (end - start) as u32,
        }
    }

    /// This run, as a range into the buffer it indexes.
    pub(crate) fn range(&self) -> std::ops::Range<usize> {
        let start = self.start as usize;
        start..start + self.len as usize
    }

    /// How many entries the run holds.
    pub fn len(&self) -> usize {
        self.len as usize
    }

    /// Whether the run is empty — a draw whose node carries no mask, or a node
    /// with no mesh.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// The axis-aligned bounding box of some placed geometry, in target pixels.
///
/// What *estimated shaded pixels* is measured from: per draw, the area in
/// target pixels of the bounding box of the geometry it submits, **after the
/// transform that places it** (`docs/runtime.md`, *Counters are the
/// requirement*). It is an estimate and says so — an exact per-triangle area
/// would cost more to compute than the draw it describes, and the figure's job
/// is to move with the work rather than to be true.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

impl Bounds {
    /// A box holding nothing: the accumulator a pass starts from, and what a
    /// node with no mesh emits once [`Bounds::settled`] has read it.
    pub(crate) const EMPTY: Bounds = Bounds {
        min: [f32::INFINITY; 2],
        max: [f32::NEG_INFINITY; 2],
    };

    /// Grows this box to hold a point.
    pub(crate) fn hold(&mut self, point: [f32; 2]) {
        self.min = [self.min[0].min(point[0]), self.min[1].min(point[1])];
        self.max = [self.max[0].max(point[0]), self.max[1].max(point[1])];
    }

    /// Grows this box to hold another.
    ///
    /// **An empty box is held by doing nothing**, and the obvious
    /// implementation gets this exactly backwards. An empty box is the
    /// infinities — `min` at `+∞`, `max` at `−∞` — so holding its two corners
    /// sets the accumulator to `min = −∞, max = +∞`: the whole plane, from a
    /// box that contained not one point. `settled` cannot rescue it, because
    /// the result is no longer the empty sentinel it tests for.
    ///
    /// Reachable from an ordinary file: a composite that can reach no opacity
    /// of one is not flattened, so a pass is opened for it, and if nothing
    /// beneath it draws, the pass is composed back with an empty box. The
    /// enclosing target then claims the plane, a `Compose` command carries
    /// infinities where this module states none ever can, and *estimated
    /// shaded pixels* saturates to the integer's maximum — a counter S6 is
    /// about to commit a ceiling over, reporting a figure no ceiling can hold.
    pub(crate) fn merge(&mut self, other: Bounds) {
        if other.min[0] > other.max[0] || other.min[1] > other.max[1] {
            return;
        }
        self.hold(other.min);
        self.hold(other.max);
    }

    /// This box as a command carries it: zeroed where nothing was held, so
    /// that an emitted value is a rectangle rather than a pair of infinities.
    pub(crate) fn settled(self) -> Bounds {
        if self.min[0] > self.max[0] || self.min[1] > self.max[1] {
            Bounds {
                min: [0.0, 0.0],
                max: [0.0, 0.0],
            }
        } else {
            self
        }
    }

    /// This box's area in target pixels.
    ///
    /// Zero for a box with no extent — a node with no mesh, or geometry
    /// collapsed by a deformer driven to zero — which is a draw that shades
    /// nothing and is still a draw (`DRAW-15`).
    pub fn area(&self) -> f32 {
        let width = (self.max[0] - self.min[0]).max(0.0);
        let height = (self.max[1] - self.min[1]).max(0.0);
        width * height
    }
}

/// Which installed puppet a command came from: its position in the frame's
/// record order.
///
/// **A frame may carry several puppets.** Loading an additional puppet is
/// additive and displaces nothing ([I4](../../../../docs/invariants.md)), and
/// `SURF-4` asserts that in one frame — the new puppet's draws are *additional*
/// rather than substituted, which is a claim only a single frame holding both
/// can carry.
///
/// Deliberately **not** in [`crate::handle`]: every handle there is what a
/// stored identifier resolves to at install, and this resolves nothing. It is
/// issued by [`crate::render::RenderStage::record`] and is valid for the frame
/// being recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PuppetHandle(pub(crate) u16);

/// Where a command's output goes.
///
/// [`Target::SURFACE`] is the surface the frame is presented on; every other
/// value is an offscreen buffer opened by a [`Pass`]. `DRAW-4` is written
/// directly against this distinction: a composite's children must target
/// something **other** than the surface the frame presents, which is
/// indistinguishable from the requirement on any puppet whose parts do not
/// overlap.
///
/// Opaque, so that *the surface* is a comparison against a named constant
/// rather than against a number somebody chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Target(pub(crate) u16);

impl Target {
    /// The surface the frame is presented on.
    pub const SURFACE: Target = Target(0);

    /// One offscreen buffer of a frame, numbered from one.
    pub(crate) fn offscreen(at: u16) -> Target {
        Target(at)
    }

    /// This target as an index into the stage's per-target accumulators.
    pub(crate) fn index(&self) -> usize {
        self.0 as usize
    }

    /// Whether this is the frame's surface.
    pub fn is_surface(&self) -> bool {
        self.0 == Target::SURFACE.0
    }
}

/// One entry of a draw's restriction: a mask, resolved.
///
/// A mask is a **reference** held by the node that is masked, to the **part**
/// whose evaluated geometry restricts it (`docs/vocabulary.md`;
/// `docs/requirements/puppet.md`, *A mask restricts a node by another part's
/// evaluated geometry*). The reference is resolved to a handle at install —
/// `LOOP-3`'s identifier half, which must be a lookup and must not become a
/// search — and `DRAW-7` asserts the frame uses it after a rename and a
/// reorder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MaskEntry {
    /// The part that restricts. Never a composite, never a deformer, never the
    /// masked node itself (`MASK-4`).
    pub source: NodeHandle,
    /// Whether this one entry's restriction is inverted.
    ///
    /// **Per entry, not per restriction** (`DRAW-11`): inverting one mask
    /// inverts only that one, where inverting the composed restriction agrees
    /// whenever a node carries exactly one mask and disagrees on every node
    /// carrying two.
    pub invert: bool,
    /// The mask part's **evaluated** geometry, placed in target pixels.
    ///
    /// Evaluated and not rest (`DRAW-6`): the two agree at the neutral keypoint
    /// and nowhere else, which is the failure a rigger sees only in motion.
    pub geometry: Span,
    /// The mask part's triangles, as [`Restriction::admits`] needs them.
    ///
    /// Vertices alone do not say what a mesh covers, and a bounding box is not
    /// the same region: it agrees with the four square fixtures and
    /// over-admits on every mesh that is not a rectangle. Copied into the
    /// frame beside the placed vertices, which costs a mask part's index count
    /// and nothing per drawn part.
    pub triangles: Span,
}

/// Whether a point in target pixels lies within a mesh.
///
/// The half-plane test over each triangle, with no orientation assumed: a
/// mirrored part's triangles wind the other way and a rule reading one winding
/// would admit nothing there. A point on an edge is inside, which no committed
/// sample sits on.
fn covers(point: [f32; 2], vertices: &[[f32; 2]], triangles: &[[u32; 3]]) -> bool {
    triangles.iter().any(|triangle| {
        let corners = triangle.map(|at| vertices.get(at as usize).copied().unwrap_or([0.0, 0.0]));
        let side = |a: [f32; 2], b: [f32; 2]| {
            (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0])
        };
        // **A triangle with no area covers nothing**, and the sign test below
        // says the opposite: with all three corners coincident every side is
        // `0` for *every* point, no side is negative and none is positive, so
        // the test admits the whole plane. A mask part scaled to zero — by its
        // own transform or by an ordinary scale binding — would then admit
        // everything where the rule says it restricts to nothing, and the GPU
        // would disagree completely, because a zero-area triangle rasterises
        // as no fragments at all. `Restriction::admits` is the oracle
        // `DRAW-10` and `DRAW-11` are asserted through, so the two must agree.
        let ab = [corners[1][0] - corners[0][0], corners[1][1] - corners[0][1]];
        let ac = [corners[2][0] - corners[0][0], corners[2][1] - corners[0][1]];
        if ab[0] * ac[1] - ab[1] * ac[0] == 0.0 {
            return false;
        }
        let sides = [
            side(corners[0], corners[1]),
            side(corners[1], corners[2]),
            side(corners[2], corners[0]),
        ];
        !(sides.iter().any(|&s| s < 0.0) && sides.iter().any(|&s| s > 0.0))
    })
}

/// Where a node draws, as the frame emitted it.
///
/// Several masks on one node **union** (`DRAW-10`): a point inside either alone
/// is admitted, and intersecting is the other obvious reading, which looks
/// correct on every fixture carrying one mask.
#[derive(Clone, Copy)]
pub struct Restriction<'frame> {
    masks: &'frame [MaskEntry],
    /// The frame's whole geometry buffer, which each entry's own span indexes.
    geometry: &'frame [[f32; 2]],
    /// The frame's whole mask-triangle buffer, likewise.
    triangles: &'frame [[u32; 3]],
}

impl<'frame> Restriction<'frame> {
    /// The masks that compose this restriction, in the order the node stores
    /// them. Empty for a node no mask names, which draws unrestricted
    /// (`DRAW-7`).
    pub fn masks(&self) -> &'frame [MaskEntry] {
        self.masks
    }

    /// Whether a point in **target pixels** is admitted.
    ///
    /// The union of the entries, each entry's own inversion applied first, and
    /// `true` for an empty restriction. What `DRAW-10` and `DRAW-11` assert
    /// against their committed sample points.
    ///
    /// **A coverage question answered yes or no**, which is what the
    /// hard-edged fixtures ask. The soft-edged case — a mask whose partial
    /// alpha matters — is a claim about values, and this project asserts on
    /// structure and never on pixels: `DRAW-12`'s half that needs a person is a
    /// gate for exactly that reason.
    pub fn admits(&self, point: [f32; 2]) -> bool {
        if self.masks.is_empty() {
            return true;
        }
        self.masks.iter().any(|entry| {
            let covers = covers(
                point,
                &self.geometry[entry.geometry.range()],
                &self.triangles[entry.triangles.range()],
            );
            // Each entry's **own** inversion, applied before the union.
            // Inverting the composed restriction instead agrees whenever a
            // node carries exactly one mask and disagrees on every node
            // carrying two (`DRAW-11`).
            covers != entry.invert
        })
    }
}

/// One part drawn.
///
/// The parts a frame draws are the tree's preorder walk **minus the ones a
/// stated rule removes**, and the masking rule is the only such rule today: a
/// part serving as a mask is not itself drawn (`DRAW-1`, `DRAW-9`). Nothing
/// else removes one — a part outside the visible extent, a part entirely
/// covered by another and a part at **zero opacity** are all drawn
/// (`docs/evaluation.md`, *Nothing is culled*).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draw {
    /// Which recorded puppet this came from.
    pub puppet: PuppetHandle,
    /// The node that drew. Its position in this frame's draws is its position
    /// in that puppet's preorder walk, mask parts removed (`DRAW-1`).
    pub node: NodeHandle,
    /// Where the output goes: the surface, or the offscreen target of the
    /// enclosing [`Pass`] (`DRAW-4`).
    pub target: Target,
    /// The texture the part references.
    ///
    /// Two parts sharing one drawing yield the same handle, which is what makes
    /// *one bind per distinct texture* a measurable claim: a run of draws
    /// sharing a pipeline and a texture costs no state change, and interleaving
    /// two textures costs one per draw (`docs/runtime.md`, *Counters are the
    /// requirement*; `CNT-3`).
    pub texture: TextureHandle,
    /// The prepared render state this draw is drawn with, in the puppet's own
    /// prepared set ([`crate::render::PreparedPuppet::render_state`]).
    ///
    /// `DRAW-14` compares this between a part carrying a blend mode this build
    /// has never heard of and a sibling carrying no `blend_mode` at all, which
    /// is what makes *as though the field were absent* checkable rather than
    /// asserted.
    pub state: RenderStateHandle,
    /// The node's composed opacity, in `[0, 1]`.
    ///
    /// **A value, never render state** (`WARM-6`): it is handed to a shader
    /// already compiled, so driving it across its whole range creates nothing
    /// and changes no prepared set. `1` for a node carrying none.
    pub opacity: f32,
    /// Where the node's masks are, in this frame's mask buffer. Empty for a
    /// node no mask names.
    pub masks: Span,
    /// The node's evaluated geometry, placed in target pixels by the framing
    /// transform.
    ///
    /// **Placed, and that is what makes `CONV-8` assertable**: a known puppet
    /// point lands on a known surface point under the transform the application
    /// supplied, and under a second committed transform the emitted positions
    /// are the hand-derived images of the same points. Handed an identity
    /// transform the values are puppet space, which is the space `CONV-3`
    /// asserts the axis relation in.
    ///
    /// Every coordinate is finite, on every path and for every file, because it
    /// is built from the two guarded quantities and from nothing else
    /// ([`crate::PosedTree`], `DRAW-8`,
    /// [I2](../../../../docs/invariants.md)).
    pub geometry: Span,
    /// The bounding box of that geometry, in target pixels.
    pub bounds: Bounds,
}

/// An offscreen pass opening.
///
/// A composite renders its children to a buffer so that blending and masking
/// apply to the group (`docs/vocabulary.md`). Every draw between this and its
/// [`Compose`] targets [`Pass::target`]; `DRAW-4` asserts that and that exactly
/// one composition follows them.
///
/// **A composite that reaches this is one that was not flattened at install.**
/// One that can reach no mask, no blend mode but `normal` and no opacity but
/// fully opaque has nothing for an offscreen pass to do and emits neither this
/// nor a `Compose` — decided from what the puppet *can reach* and never from
/// what a frame holds, because a composite's opacity is drivable and a
/// per-frame test would make the offscreen-pass counter pose-dependent
/// (`DRAW-16`, `docs/evaluation.md`, *A composite is flattened at install, or
/// never*).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pass {
    /// Which recorded puppet this came from.
    pub puppet: PuppetHandle,
    /// The composite node whose children this pass holds.
    pub node: NodeHandle,
    /// The buffer opened. Never [`Target::SURFACE`].
    pub target: Target,
    /// The target the pass will be composited back into: the enclosing
    /// composite's buffer, or the surface.
    pub into: Target,
    /// The buffer's size in pixels.
    pub extent: Extent,
}

/// An offscreen pass composited back into the target that encloses it.
///
/// This is where a composite's own opacity, blend mode and masks apply, **to
/// the composed group rather than to each member** — which is what makes fading
/// a group different from fading each of its members (`DRAW-13`), and masking
/// one different from masking each of them (`DRAW-12`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Compose {
    /// Which recorded puppet this came from.
    pub puppet: PuppetHandle,
    /// The composite node. The same node as its [`Pass`]'s.
    pub node: NodeHandle,
    /// The buffer being composited.
    pub source: Target,
    /// Where it goes.
    pub target: Target,
    /// The prepared render state the composition is drawn with.
    pub state: RenderStateHandle,
    /// The composite's composed opacity, in `[0, 1]`.
    pub opacity: f32,
    /// The composite's own masks. Empty for one no mask names.
    pub masks: Span,
    /// The **used region** of the source buffer, in target pixels.
    ///
    /// Counted once, here, towards estimated shaded pixels: an offscreen
    /// target's area contributes when the pass is composited back, because
    /// offscreen passes are the dominant cost on the reference machine's
    /// integrated graphics and an estimate counting only the draws inside a
    /// pass would *fall* as a rig moved work into composites
    /// (`docs/runtime.md`, *Why an offscreen pass contributes its target's
    /// area*).
    pub bounds: Bounds,
}

/// One command of a frame's stream.
///
/// Plain data: `Copy` and `PartialEq`, so a test can capture a frame's commands
/// and compare them against another frame's — which is what `SURF-3` means by
/// *identical, command for command*, and `CNT-2` by *the emitted frame is
/// identical*.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    /// An offscreen pass opens.
    Open(Pass),
    /// A part is drawn.
    Draw(Draw),
    /// An offscreen pass is composited back into the target enclosing it.
    Compose(Compose),
}

impl Command {
    /// This command as a draw, for a walk over the drawn sequence alone.
    ///
    /// The walk and the drawn sequence are different sequences and every
    /// ordering criterion depends on the difference (`DRAW-1`).
    pub fn as_draw(&self) -> Option<&Draw> {
        match self {
            Command::Draw(draw) => Some(draw),
            Command::Open(_) | Command::Compose(_) => None,
        }
    }

    /// This command as an opening pass.
    pub fn as_pass(&self) -> Option<&Pass> {
        match self {
            Command::Open(pass) => Some(pass),
            Command::Draw(_) | Command::Compose(_) => None,
        }
    }

    /// This command as a composition back into an enclosing target.
    pub fn as_compose(&self) -> Option<&Compose> {
        match self {
            Command::Compose(compose) => Some(compose),
            Command::Open(_) | Command::Draw(_) => None,
        }
    }
}

/// One frame's command stream, and the buffers its commands point into.
///
/// Borrowed from the [`crate::render::RenderStage`] that recorded it and valid
/// until the next [`crate::render::RenderStage::begin_frame`].
///
/// **This is the whole of what reaches the render surface.** There is no
/// command for anything that is not loaded puppet content — no placeholder, no
/// error texture, no outline, no text, no checkerboard, no tint — which is
/// `SURF-2`'s structural half: `SURF-1` observes the states somebody thought
/// of, and the absence of a command binds the states nobody did
/// ([I2](../../../../docs/invariants.md)).
pub struct Frame<'stage> {
    pub(crate) stage: &'stage super::RenderStage,
}

impl<'stage> Frame<'stage> {
    /// Which frame this is, counted from the stage's first.
    ///
    /// Advances for a frame carrying no commands at all, which is `LOOP-5`: a
    /// frame is produced even when there is nothing to draw, because an early
    /// return on that path stops the stream rather than showing an empty one.
    pub fn number(&self) -> u64 {
        self.stage.frames
    }

    /// What the application supplied for this frame.
    pub fn framing(&self) -> super::Framing {
        self.stage
            .framing
            .expect("a frame has been begun, which is the only way to reach one")
    }

    /// The stream, in order.
    ///
    /// Empty when no puppet was recorded. Order is the order the commands were
    /// emitted in and is the only order there is: a build that sorted the drawn
    /// parts by identifier, or grouped them by texture to save binds, is
    /// invisible on a puppet whose parts do not overlap and wrong on every
    /// puppet that does (`DRAW-1`).
    pub fn commands(&self) -> &'stage [Command] {
        &self.stage.commands
    }

    /// One run of placed geometry.
    pub fn geometry(&self, span: Span) -> &'stage [[f32; 2]] {
        &self.stage.geometry[span.range()]
    }

    /// One run of a mask part's triangles, as a [`MaskEntry`] names it.
    ///
    /// The mirror of [`Frame::geometry`], and needed for the same reason: an
    /// entry carries a [`Span`] rather than a slice so that a command stays
    /// plain data, and a span is only ever handed back to the frame it came
    /// from.
    pub fn triangles(&self, span: Span) -> &'stage [[u32; 3]] {
        &self.stage.triangles[span.range()]
    }

    /// Every placed vertex this frame emitted, in one run.
    ///
    /// What `DRAW-8` asserts finiteness over, and the second half of the
    /// comparison `SURF-3` and `CONV-4` make — two frames agree when their
    /// commands agree and this agrees.
    pub fn all_geometry(&self) -> &'stage [[f32; 2]] {
        &self.stage.geometry
    }

    /// The restriction a [`Draw`] or a [`Compose`] carries.
    pub fn restriction(&self, span: Span) -> Restriction<'stage> {
        Restriction {
            masks: &self.stage.masks[span.range()],
            geometry: &self.stage.geometry,
            triangles: &self.stage.triangles,
        }
    }

    /// Every mask entry this frame emitted, in one run.
    pub fn all_masks(&self) -> &'stage [MaskEntry] {
        &self.stage.masks
    }

    /// Which installed puppet one of this frame's [`PuppetHandle`]s stands
    /// for, as [`PreparedPuppet::installed`] numbers it.
    ///
    /// **A handle here is a position in the record order and resolves
    /// nothing**, so a consumer holding per-puppet state — a backend holding
    /// one puppet's textures and another's — has no other way to tell whose
    /// draws these are. Two puppets in one frame is the case that needs it
    /// (`SURF-4`), and a frame submitted for a puppet that was never prepared
    /// is the case a backend answers with
    /// [`BackendRefused::NotPrepared`](super::BackendRefused::NotPrepared).
    ///
    /// `None` for a handle this frame never issued.
    ///
    /// [`PreparedPuppet::installed`]: super::PreparedPuppet::installed
    pub fn installed(&self, puppet: PuppetHandle) -> Option<u64> {
        self.stage.installed.get(puppet.0 as usize).copied()
    }
}
