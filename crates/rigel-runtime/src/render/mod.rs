//! Stage 7: the posed tree becomes an explicit command stream.
//!
//! `docs/evaluation.md`, *7. Render*, is what this module implements. Draw
//! order is the tree's order; a composite renders its children to an offscreen
//! buffer so that blending and masking apply to the group; a mask restricts
//! where a node draws; and an opacity and a blend mode reach the draw from the
//! node that carries them.
//!
//! # The surface was declared before it was implemented
//!
//! Every body in this module and its children was `unimplemented!()` when the
//! surface was declared, and none is now. That order is why the shape is what
//! it is: the types and signatures were derived from
//! `docs/requirements/platform-acceptance.md` — the `DRAW-`, `CNT-`, `WARM-`,
//! `LOOP-`, `SURF-` and `CONV-` criteria, written design-blind before any of
//! this existed — and the acceptance suite is written against this surface by
//! an agent that has not seen an implementation. `docs/wip/plan.md`, *The
//! tests, and why they are not written yet*, says why the order is that way
//! round: a test author inventing a crate's public API is doing the design and
//! the implementation both, and destroys the independence the tests exist for.
//! `crates/rigel-runtime/tests/acceptance/main.rs` records the same shape for
//! S4.
//!
//! **It is a contract**, and the later tasks of `docs/wip/s5-render-stage.md`
//! fill it in rather than inventing one.
//!
//! # The three things this module is shaped by
//!
//! **A frame is countable with no device.** The stream is plain data, so
//! reading it is the whole of counting and hosted CI, which has no real GPU,
//! asserts the things that cause the timing problems
//! ([`counters`], `docs/runtime.md`, *Counters are the requirement*).
//!
//! **A draw is a function of the puppet, not of the pose.** Nothing is culled
//! and a composite is flattened at install or never, so which commands a frame
//! carries is fixed before any parameter moves (`DRAW-15`, `DRAW-16`). The
//! frame supplies placed geometry, composed opacity and bounds, and nothing
//! else.
//!
//! **The runtime owns no camera.** Puppet space reaches the surface through a
//! [`Framing`] the application supplies, and there is no default anywhere in
//! this module (`CONV-9`, [`surface`]).
//!
//! # What it may read, and what it may not
//!
//! A node's composed transform and its raw deformation offsets are **not**
//! guarded; only the accumulated transform and the evaluated vertices are safe
//! to place geometry with (`docs/concerns/security.md`). This stage is the
//! first consumer that could break that, so it is handed a
//! [`PosedTree`] and never a [`crate::Pose`] — the
//! unguarded values are unreachable from here rather than merely unused, which
//! is `DRAW-8`'s script half.

pub mod backend;
pub mod counters;
#[cfg(test)]
mod shapes;
pub mod state;
pub mod stream;
pub mod surface;

use rigel_format::{BindingKind, BlendMode, Id, NodeBody};

use crate::handle::{NodeHandle, TextureHandle};
use crate::pose::PosedTree;
use crate::runtime::Runtime;

pub use backend::{Backend, BackendRefused};
pub use counters::{DeviceCounters, FrameCounters, StageCounters};
pub use state::{RenderState, RenderStateHandle, TargetKind};
pub use stream::{
    Bounds, Command, Compose, Draw, Frame, MaskEntry, Pass, PuppetHandle, Restriction, Span, Target,
};
pub use surface::{
    AlphaMode, ColourSpace, Extent, Framing, FramingRefused, SurfaceFormat, SurfaceRefused,
    SurfaceRequirements, SurfaceTransform,
};

/// What one installed puppet's load derived for the render stage.
///
/// **Everything here is enumerated from the puppet's own data, at load.** The
/// draw plan — which nodes draw, in what order, into which target, with which
/// texture and which render state — and the prepared set are both functions of
/// the puppet alone, which is what lets a frame be a function of the puppet
/// too. A build that discovered either as frames reached it would satisfy every
/// frame-by-frame assertion and fail `WARM-2`, which is written for exactly
/// that gap.
///
/// Owned rather than borrowing its [`Runtime`], so that building one does not
/// hold the runtime still while it advances. Building it is **load-path work**
/// and never runs on the frame thread of a puppet already being displayed
/// (`WARM-4`).
///
/// # What install decides here
///
/// - **Which composites are flattened.** One that can reach no mask, no blend
///   mode but `normal` and no opacity but fully opaque has nothing for an
///   offscreen pass to do. *Can reach* is read from the puppet, never from what
///   a frame holds — a composite's opacity is drivable, so a per-frame test
///   would make the offscreen-pass counter pose-dependent, which is culling
///   arriving by a second route and past every criterion written against the
///   first (`DRAW-16`).
/// - **Which parts are mask parts.** A part serving as a mask is not itself
///   drawn, so it is in the walk and in no draw (`DRAW-9`).
/// - **Every mask reference, resolved.** By identifier, once, so that what
///   remains per frame is a lookup (`DRAW-7`, `LOOP-3`).
/// - **Every blend mode, resolved.** A token this build has never heard of
///   became `normal` at install, which keeps a string comparison out of the
///   frame loop and adds nothing to the prepared set (`DRAW-14`, `WARM-3`).
#[derive(Debug)]
pub struct PreparedPuppet {
    /// The frame, as the puppet alone fixes it: every command in order, with
    /// everything on it that a pose cannot change.
    ///
    /// **This is where *a draw is a function of the puppet* is paid for.**
    /// Recording a frame walks this and fills in the pose-dependent half, so a
    /// build cannot make a per-frame decision about what to emit without first
    /// abandoning this structure (`DRAW-15`, `DRAW-16`).
    plan: Vec<Planned>,
    /// The render configurations this puppet can reach, each once.
    prepared: Vec<RenderState>,
    /// The same list as handles, so that
    /// [`PreparedPuppet::prepared_handles`] can hand back a slice rather than
    /// build one — the shape [`PreparedPuppet::texture_handles`] already
    /// takes.
    prepared_handles: Vec<RenderStateHandle>,
    /// The distinct textures its drawn parts and its mask parts reference.
    textures: Vec<Id>,
    /// The same list as handles, so that [`PreparedPuppet::textures`] can hand
    /// back a slice rather than build one.
    texture_handles: Vec<TextureHandle>,
    /// Every planned mask entry, flat; a planned draw or composition names a
    /// run.
    masks: Vec<PlannedMask>,
    /// Every mask part's triangles, flat, so that recording one is a copy
    /// rather than a reach back into the puppet.
    triangles: Vec<[u32; 3]>,
    /// The nodes this puppet draws, in draw order.
    draw_order: Vec<NodeHandle>,
    /// How many placed vertices one frame of this puppet writes: its drawn
    /// parts' meshes, plus a mask part's mesh once per entry naming it.
    vertices: usize,
    /// How many offscreen buffers one frame of this puppet opens.
    offscreen: u16,
    /// How many triangles one frame of this puppet submits, counted as
    /// [`PreparedPuppet::vertices`] is.
    drawn_triangles: usize,
    /// What a backend samples and indexes one node's placed vertices with,
    /// one entry per node of the tree.
    sampling: Vec<Sampling>,
    /// Every node's sampling coordinates, flat; [`Sampling`] names a run.
    uvs: Vec<[f32; 2]>,
    /// Every node's own triangles, flat, likewise. Apart from
    /// [`PreparedPuppet::triangles`], which holds a copy **per mask entry** so
    /// that recording one is a copy rather than a reach back into the puppet.
    mesh_triangles: Vec<[u32; 3]>,
    /// Which installed puppet this is. See [`PreparedPuppet::installed`].
    installed: u64,
}

/// Where one node's sampling coordinates and triangles are.
///
/// Empty for a node with no mesh, which is every kind but a part.
#[derive(Clone, Copy, Debug)]
struct Sampling {
    uvs: Span,
    triangles: Span,
}

impl Sampling {
    const EMPTY: Sampling = Sampling {
        uvs: Span::EMPTY,
        triangles: Span::EMPTY,
    };
}

/// One planned mask entry: the reference, resolved, and the geometry it will
/// restrict by.
#[derive(Clone, Copy, Debug)]
struct PlannedMask {
    source: NodeHandle,
    invert: bool,
    triangles: Span,
}

/// One planned command. The same three shapes as [`Command`], carrying what
/// install knew and leaving out what only a frame can supply.
#[derive(Clone, Copy, Debug)]
enum Planned {
    Open {
        node: NodeHandle,
        target: u16,
        into: u16,
    },
    Draw {
        node: NodeHandle,
        target: u16,
        texture: TextureHandle,
        state: RenderStateHandle,
        masks: Span,
    },
    Compose {
        node: NodeHandle,
        source: u16,
        target: u16,
        state: RenderStateHandle,
        masks: Span,
    },
}

/// What a node kind does to a frame.
///
/// **Exhaustive, with no wildcard arm**, so that a node kind added to the
/// format fails to compile here rather than quietly drawing nothing. A kind
/// that draws and is silently skipped loses art on a stream and is invisible to
/// every criterion written against the kinds that exist.
enum Role {
    /// Draws a mesh with a texture: a part.
    Draws,
    /// Renders its children to a buffer, unless install flattened it.
    Groups,
    /// Contributes nothing of its own to the frame, and is transparent to draw
    /// order (`DRAW-1`).
    Nothing,
}

fn role(body: &NodeBody) -> Role {
    match body {
        NodeBody::Part(_) => Role::Draws,
        NodeBody::Composite(_) => Role::Groups,
        NodeBody::Cage(_) | NodeBody::ChainDeformer(_) | NodeBody::Physics(_) => Role::Nothing,
    }
}

/// The mesh a node owns, for the kinds that own one a frame reads.
///
/// Exhaustive for the reason [`role`] is. A cage owns points, but they are a
/// deformer's control grid rather than anything drawn or masked with.
fn drawn_mesh(body: &NodeBody) -> Option<&rigel_format::Mesh> {
    match body {
        NodeBody::Part(part) => Some(&part.mesh),
        NodeBody::Cage(_)
        | NodeBody::ChainDeformer(_)
        | NodeBody::Composite(_)
        | NodeBody::Physics(_) => None,
    }
}

/// One step of the install-time walk.
enum Step {
    Enter {
        node: NodeHandle,
        target: u16,
    },
    Close {
        node: NodeHandle,
        buffer: u16,
        into: u16,
    },
}

impl PreparedPuppet {
    /// Read an installed puppet and derive everything the render stage needs.
    ///
    /// Takes the [`Runtime`] rather than the [`rigel_format::Puppet`] because
    /// the plan is
    /// built on handles: every reference a frame carries was resolved once,
    /// here, and nothing in the frame loop resolves anything
    /// ([I3](../../../docs/invariants.md), `CNT-4`).
    pub fn of(runtime: &Runtime) -> PreparedPuppet {
        let resolved = runtime.resolved();
        let puppet = runtime.puppet();
        let count = resolved.nodes.len();

        // The parts some node names as a mask. A part that defines a region is
        // not itself drawn (`DRAW-9`), so this is read before the walk rather
        // than discovered during it.
        let mut is_mask_source = vec![false; count];
        for node in &puppet.nodes {
            for mask in node.body.masks() {
                if let Some(source) = runtime.node(mask.source) {
                    is_mask_source[source.0] = true;
                }
            }
        }

        // Children in the tree's **stored order**, which is draw order
        // (`DRAW-1`). The resolved nodes are in the file's own order, so an
        // index walk gives the stored order without sorting anything.
        let mut children: Vec<Vec<NodeHandle>> = vec![Vec::new(); count];
        let mut roots: Vec<NodeHandle> = Vec::new();
        for at in 0..count {
            match resolved.nodes[at].parent {
                Some(parent) => children[parent.0].push(NodeHandle(at)),
                None => roots.push(NodeHandle(at)),
            }
        }

        let mut prepared = PreparedPuppet {
            plan: Vec::new(),
            prepared: Vec::new(),
            prepared_handles: Vec::new(),
            textures: Vec::new(),
            texture_handles: Vec::new(),
            masks: Vec::new(),
            triangles: Vec::new(),
            draw_order: Vec::new(),
            vertices: 0,
            offscreen: 0,
            drawn_triangles: 0,
            sampling: vec![Sampling::EMPTY; count],
            uvs: Vec::new(),
            mesh_triangles: Vec::new(),
            installed: next_installed(),
        };
        prepared.derive_sampling(puppet);

        let mut stack: Vec<Step> = roots
            .iter()
            .rev()
            .map(|node| Step::Enter {
                node: *node,
                target: SURFACE,
            })
            .collect();

        while let Some(step) = stack.pop() {
            match step {
                Step::Enter { node, target } => {
                    let body = &puppet.nodes[node.0].body;
                    let part = matches!(role(body), Role::Draws);
                    let open =
                        matches!(role(body), Role::Groups) && !prepared.flattened(runtime, node);
                    let inner = if open {
                        prepared.offscreen += 1;
                        let buffer = prepared.offscreen;
                        prepared.plan.push(Planned::Open {
                            node,
                            target: buffer,
                            into: target,
                        });
                        // Pushed before the children, so it pops after them.
                        stack.push(Step::Close {
                            node,
                            buffer,
                            into: target,
                        });
                        buffer
                    } else {
                        // A part that defines a region is not itself drawn
                        // (`DRAW-9`).
                        if part && !is_mask_source[node.0] {
                            // **Masks first.** The render state records
                            // whether this draw is masked, and that has to be
                            // what the plan actually carries rather than what
                            // the file asked for — see `state_for`.
                            let masks = prepared.plan_masks(runtime, node);
                            let state = prepared.state_for(runtime, node, target, masks.len > 0);
                            let texture = prepared.texture_for(runtime, node);
                            prepared.plan.push(Planned::Draw {
                                node,
                                target,
                                texture,
                                state,
                                masks,
                            });
                            prepared.draw_order.push(node);
                            prepared.vertices += resolved.nodes[node.0].vertices;
                            prepared.drawn_triangles += match drawn_mesh(body) {
                                Some(mesh) => mesh.triangles.len(),
                                None => 0,
                            };
                        }
                        target
                    };
                    for child in children[node.0].iter().rev() {
                        stack.push(Step::Enter {
                            node: *child,
                            target: inner,
                        });
                    }
                }
                Step::Close { node, buffer, into } => {
                    let masks = prepared.plan_masks(runtime, node);
                    let state = prepared.state_for(runtime, node, into, masks.len > 0);
                    prepared.plan.push(Planned::Compose {
                        node,
                        source: buffer,
                        target: into,
                        state,
                        masks,
                    });
                }
            }
        }

        prepared
    }

    /// Read every part's mesh once, at install, into the form a backend
    /// samples and indexes with.
    ///
    /// **Both halves are puppet data and neither belongs in a frame.** The
    /// stored coordinates are in the texture's *authored* pixel space, which
    /// is what makes cropping move nothing (`TEX-4`); what a backend needs is
    /// a position in the payload it uploaded, so the crop and the authored
    /// size are read here and the result is in `[0, 1]`. A **texture flip** is
    /// stored state on the part's reference to the texture rather than an
    /// operation — it creates nothing (`docs/vocabulary.md`) — so it is folded
    /// in here too, where it costs one pass over the mesh at load instead of
    /// a branch per vertex per frame.
    fn derive_sampling(&mut self, puppet: &rigel_format::Puppet) {
        for (at, node) in puppet.nodes.iter().enumerate() {
            let NodeBody::Part(part) = &node.body else {
                continue;
            };
            // A reference naming no texture leaves the coordinates as the
            // mesh stores them: there is no payload to be in the space of,
            // and the loader has already refused a part that draws with one
            // that is not there.
            let record = puppet
                .textures
                .iter()
                .find(|texture| texture.id == part.texture);
            let uvs = self.uvs.len();
            for uv in &part.mesh.uvs {
                self.uvs.push(sampled(*uv, part.texture_flip, record));
            }
            let triangles = self.mesh_triangles.len();
            self.mesh_triangles.extend_from_slice(&part.mesh.triangles);
            self.sampling[at] = Sampling {
                uvs: Span::between(uvs, self.uvs.len()),
                triangles: Span::between(triangles, self.mesh_triangles.len()),
            };
        }
    }

    /// Whether a composite has nothing for an offscreen pass to do.
    ///
    /// *Can reach* is read from the puppet and never from what a frame holds:
    /// an opacity is drivable, so a composite carrying an `opacity` binding can
    /// reach a value below one whatever this frame's is, and one carrying none
    /// and storing exactly one can never leave it
    /// (`docs/evaluation.md`, *A composite is flattened at install, or never*;
    /// `DRAW-16`).
    fn flattened(&self, runtime: &Runtime, node: NodeHandle) -> bool {
        let resolved = runtime.resolved();
        let stored = &runtime.puppet().nodes[node.0];
        let drivable = resolved.nodes[node.0]
            .bindings
            .iter()
            .any(|at| resolved.bindings[*at].kind == BindingKind::Opacity);
        stored.body.masks().is_empty()
            && resolved.blend_modes[node.0] == BlendMode::Normal
            && resolved.rest_opacity[node.0] == 1.0
            && !drivable
    }

    /// The handle for one node's render configuration, adding it to the
    /// prepared set the first time that configuration is reached.
    /// `masked` is **what the plan carries, not what the file declares**, and
    /// the two differ. A mask entry naming nothing at all is a loadable,
    /// savable file — the validator leaves an unresolvable reference to the
    /// reference pass, which skips the reserved identifier — and
    /// [`PreparedPuppet::plan_masks`] drops such an entry, leaving the node
    /// unmasked. Taking `masked` from the stored list instead produced a draw
    /// declaring a masked configuration with **no** mask entries behind it:
    /// the backend then bound a pipeline expecting a restriction's bind group
    /// and never set one, and wgpu refused the submission — a file traded
    /// between strangers taking the player's process down mid-frame, which is
    /// what [I2](../../../docs/invariants.md) binds every failure path
    /// against. It also kept a redundant state in the prepared set, which
    /// `WARM-3`'s *no larger* forbids.
    fn state_for(
        &mut self,
        runtime: &Runtime,
        node: NodeHandle,
        target: u16,
        masked: bool,
    ) -> RenderStateHandle {
        let state = RenderState {
            blend: runtime.resolved().blend_modes[node.0].clone(),
            masked,
            target: if target == SURFACE {
                TargetKind::Surface
            } else {
                TargetKind::Offscreen
            },
        };
        match self.prepared.iter().position(|held| *held == state) {
            Some(at) => RenderStateHandle(at),
            None => {
                self.prepared.push(state);
                let handle = RenderStateHandle(self.prepared.len() - 1);
                self.prepared_handles.push(handle);
                handle
            }
        }
    }

    /// The handle for the texture a part references, adding it to the distinct
    /// list the first time it is referenced.
    fn texture_for(&mut self, runtime: &Runtime, node: NodeHandle) -> TextureHandle {
        let id = match &runtime.puppet().nodes[node.0].body {
            NodeBody::Part(part) => part.texture,
            // A kind that draws no mesh references no texture. Exhaustive for
            // the reason [`role`] is.
            NodeBody::Cage(_)
            | NodeBody::ChainDeformer(_)
            | NodeBody::Composite(_)
            | NodeBody::Physics(_) => Id::NONE,
        };
        match self.textures.iter().position(|held| *held == id) {
            Some(at) => TextureHandle(at),
            None => {
                self.textures.push(id);
                self.texture_handles
                    .push(TextureHandle(self.textures.len() - 1));
                TextureHandle(self.textures.len() - 1)
            }
        }
    }

    /// One node's masks, resolved and planned.
    fn plan_masks(&mut self, runtime: &Runtime, node: NodeHandle) -> Span {
        let start = self.masks.len();
        let stored: Vec<rigel_format::Mask> = runtime.puppet().nodes[node.0].body.masks().to_vec();
        for mask in stored {
            // Resolved by identifier, once, here: what remains per frame is a
            // lookup (`DRAW-7`, `LOOP-3`). A reference that names nothing is
            // the incidental-reference case and leaves the node unmasked.
            let Some(source) = runtime.node(mask.source) else {
                continue;
            };
            // A mask names a **part** and never a composite or a deformer
            // (`MASK-4`), so a source of any other kind restricts nothing —
            // which is the incidental case rather than a refusal.
            let triangles = match drawn_mesh(&runtime.puppet().nodes[source.0].body) {
                Some(mesh) => {
                    let at = self.triangles.len();
                    self.triangles.extend_from_slice(&mesh.triangles);
                    Span::between(at, self.triangles.len())
                }
                None => Span::EMPTY,
            };
            self.masks.push(PlannedMask {
                source,
                invert: mask.invert,
                triangles,
            });
            self.vertices += runtime.resolved().nodes[source.0].vertices;
            self.drawn_triangles += triangles.len();
            // A mask part's own artwork reaches the device too: its alpha is
            // what a soft-edged mask restricts by.
            self.texture_for(runtime, source);
        }
        Span::between(start, self.masks.len())
    }

    /// Every render configuration this puppet can reach, each once.
    ///
    /// **Bounded by the puppet and not by the format** (`WARM-3`): the modes,
    /// masks and composite configurations this puppet *uses*, never the product
    /// of every combination the format admits — which would satisfy `WARM-1`
    /// completely, blow the puppet-load budget, and be invisible to every other
    /// criterion in that section.
    pub fn prepared(&self) -> &[RenderState] {
        &self.prepared
    }

    /// The handle each member of the prepared set is named by, in the same
    /// order [`PreparedPuppet::prepared`] lists them.
    ///
    /// **What lets a consumer key its own work on the handle a command
    /// carries.** A [`Draw`] names its configuration by handle and the handle
    /// is opaque, so a backend compiling one pipeline per configuration has
    /// no way to put the two together without this — and resolving it per
    /// draw instead would be the search `LOOP-2` exists to forbid.
    pub fn prepared_handles(&self) -> &[RenderStateHandle] {
        &self.prepared_handles
    }

    /// One prepared configuration, as a [`Draw`] or a [`Compose`] names it.
    pub fn render_state(&self, state: RenderStateHandle) -> &RenderState {
        &self.prepared[state.0]
    }

    /// The distinct textures this puppet's drawn parts reference.
    ///
    /// Each once, however many parts reference it, which is what makes *parts
    /// sharing one texture leave resident bytes and upload count unchanged*
    /// assertable. A texture nothing draws is **not** here, and so is neither
    /// decoded nor uploaded (`docs/concerns/performance.md`, *Memory and
    /// loading*).
    pub fn textures(&self) -> &[TextureHandle] {
        &self.texture_handles
    }

    /// The identifier of the texture a handle resolves to, so that a backend
    /// can find its payload in the puppet it was loaded from.
    ///
    /// The one place this crate goes back from a handle to an identifier on
    /// the render path, and it is load-path work: a backend asks once, while
    /// uploading, never per frame ([I3](../../../docs/invariants.md)).
    pub fn texture_id(&self, texture: TextureHandle) -> Id {
        self.textures[texture.0]
    }

    /// Which nodes this puppet draws, in draw order.
    ///
    /// The tree's preorder with the kinds that draw nothing contributing
    /// nothing of their own, **and mask parts removed** — the walk and the
    /// drawn sequence are different sequences, and `DRAW-1` fails against a
    /// correct build if the walk is taken whole.
    pub fn draw_order(&self) -> &[NodeHandle] {
        &self.draw_order
    }

    /// Where one node's placed vertices sample its texture, in `[0, 1]` of the
    /// payload the backend uploaded.
    ///
    /// Parallel to the vertices a [`Draw`] carries — the *n*th coordinate
    /// belongs to the *n*th placed vertex — because both come from the same
    /// mesh and nothing reorders either. Empty for a kind that owns no mesh.
    ///
    /// **Load-path work for a backend to read once.** It is here rather than
    /// on a command because it cannot change with the pose: a frame carrying
    /// it would copy a rig's whole texture-coordinate set every frame to say
    /// what install already knew (`DRAW-15`).
    pub fn uvs(&self, node: NodeHandle) -> &[[f32; 2]] {
        &self.uvs[self.sampling[node.0].uvs.range()]
    }

    /// How one node's placed vertices are assembled into triangles.
    ///
    /// Indices into that node's own run, as [`PreparedPuppet::uvs`] is.
    /// Apart from the copy a [`MaskEntry`] carries, which is per **entry** and
    /// is in the frame because a restriction is answered from the frame.
    pub fn triangles(&self, node: NodeHandle) -> &[[u32; 3]] {
        &self.mesh_triangles[self.sampling[node.0].triangles.range()]
    }

    /// How many offscreen buffers one frame of this puppet opens.
    ///
    /// What a backend sizes its offscreen targets by before the first frame is
    /// presented, rather than counting the passes a frame turned out to carry
    /// and allocating inside it
    /// ([I5](../../../docs/invariants.md), `WARM-1`).
    pub fn offscreen_targets(&self) -> u16 {
        self.offscreen
    }

    /// How many placed vertices one frame of this puppet writes.
    ///
    /// Its drawn parts' meshes, plus a mask part's mesh **once per entry
    /// naming it** — the same figure [`RenderStage::reserve_for`] sizes the
    /// stage's own buffers with, and for the same reason: a backend that grew
    /// a vertex buffer on the frame that first needed it would create a
    /// resource inside the window `WARM-1` measures, and `CNT-5` counts
    /// allocations from the **first** presented frame rather than after it.
    pub fn vertices_per_frame(&self) -> usize {
        self.vertices
    }

    /// How many triangles one frame of this puppet submits, counted the same
    /// way: its drawn parts', plus a mask part's once per entry naming it.
    ///
    /// A composition back from a pass is not here. It carries no mesh of the
    /// puppet's — what it submits is a quad over its target — so a backend
    /// derives it from [`PreparedPuppet::offscreen_targets`], which is the
    /// number of them.
    pub fn triangles_per_frame(&self) -> usize {
        self.drawn_triangles
    }

    /// Which installed puppet this is.
    ///
    /// Unique among the `PreparedPuppet`s one process has built, and the only
    /// thing that says **which** puppet a frame's [`PuppetHandle`] stands for:
    /// that handle is a position in the frame's record order and resolves
    /// nothing, so a backend holding resources for two puppets has no other
    /// way to tell one frame's draws from the other's
    /// ([`Frame::installed`], `SURF-4`). It is also what lets a backend answer
    /// [`BackendRefused::NotPrepared`] rather than draw with the wrong
    /// puppet's textures.
    ///
    /// **Never written to a file**, for the reason a
    /// [handle](crate::handle) is not: it is a position in this process and
    /// means nothing in the next one.
    pub fn installed(&self) -> u64 {
        self.installed
    }
}

/// The next installed puppet's number.
///
/// A counter rather than an address, because an address is reused the moment a
/// `PreparedPuppet` is dropped and a backend keyed on one would hand the new
/// puppet the old one's textures. It never wraps in a run that could reach it:
/// at one install per nanosecond it lasts some hundreds of years.
fn next_installed() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// One stored texture coordinate, in the space the payload was uploaded in.
///
/// The stored value is in the texture's **authored** pixel space and the
/// payload is the **crop** of it, so the crop's origin and size are what take
/// one to the other. A flip reverses the coordinate within the payload, which
/// is what *the texture is sampled reversed along that axis* means.
fn sampled(
    uv: [f64; 2],
    flip: rigel_format::TextureFlip,
    record: Option<&rigel_format::TextureRecord>,
) -> [f32; 2] {
    let Some(record) = record else {
        return [uv[0] as f32, uv[1] as f32];
    };
    let [x, y, width, height] = record.crop;
    // A zero dimension would divide by zero and place every vertex nowhere,
    // which is the one thing this must not do ([I2](../../../docs/invariants.md)).
    // The loader refuses a crop outside the authored size, so this is the
    // degenerate rather than the hostile case.
    let across = |value: f64, origin: u32, extent: u32| -> f32 {
        if extent == 0 {
            return 0.0;
        }
        ((value - f64::from(origin)) / f64::from(extent)) as f32
    };
    let placed = [across(uv[0], x, width), across(uv[1], y, height)];
    [
        if flip.left_right {
            1.0 - placed[0]
        } else {
            placed[0]
        },
        if flip.top_bottom {
            1.0 - placed[1]
        } else {
            placed[1]
        },
    ]
}

/// Records frames. One per render surface, and not one per puppet.
///
/// **A frame may hold several puppets**, which is why this is not part of
/// [`PreparedPuppet`]: loading an additional puppet is additive and displaces
/// nothing, and `SURF-4` asserts that inside a single frame — the new puppet's
/// draws are *additional* rather than substituted, a claim two separate frames
/// cannot carry.
///
/// # Recording a frame
///
/// ```text
/// stage.begin_frame(framing)?;         // the application's, and refused if
///                                      // it is not finite
/// stage.record(&prepared, pose.posed_tree());   // once per puppet on screen
/// backend.submit(&stage.frame())?;
/// backend.present()?;
/// ```
///
/// [`RenderStage::begin_frame`] with no [`RenderStage::record`] after it is a
/// frame carrying no commands, which is a frame and not an absence: a frame is
/// produced even when there is nothing to draw, because an early return on that
/// path stops the stream rather than showing an empty one (`LOOP-5`,
/// `SURF-5`).
///
/// A failed load never reaches this type at all — there is no partially built
/// [`PreparedPuppet`] to record, so the frame is the previous frame's commands
/// recorded again ([I4](../../../docs/invariants.md), `SURF-3`).
///
/// # The frame loop allocates nothing
///
/// The buffers a frame is written into are sized by
/// [`RenderStage::reserve_for`] on the load path and written over each frame,
/// which is the shape [`Pose`](crate::Pose) already takes. `CNT-5` counts
/// allocations from the **first** presented frame, so a buffer grown on frame
/// one is a failure and not a warm-up.
pub struct RenderStage {
    /// The frame being recorded, in order.
    pub(crate) commands: Vec<Command>,
    /// Placed geometry, which a [`Draw`]'s and a [`MaskEntry`]'s spans index.
    pub(crate) geometry: Vec<[f32; 2]>,
    /// Resolved masks, which a [`Draw`]'s and a [`Compose`]'s spans index.
    pub(crate) masks: Vec<MaskEntry>,
    /// What the application supplied for the frame being recorded.
    ///
    /// `Option` because a stage that has recorded no frame has no framing, and
    /// **not** so that one can be defaulted: there is no value here the runtime
    /// chose (`CONV-9`).
    pub(crate) framing: Option<Framing>,
    /// How many frames have been begun.
    pub(crate) frames: u64,
    counters: StageCounters,
    /// Every mask part's triangles, copied in beside its placed vertices.
    pub(crate) triangles: Vec<[u32; 3]>,
    /// One bounding-box accumulator per target of the frame being recorded,
    /// index zero being the surface.
    ///
    /// What an offscreen pass contributes to *estimated shaded pixels* is the
    /// **used region** of its target — the box of what was drawn into it — so
    /// the box has to be accumulated while the draws inside the pass are
    /// recorded and read when it is composited back.
    target_bounds: Vec<Bounds>,
    /// How many puppets have been recorded into the frame being recorded.
    recorded: u16,
    /// Which installed puppet each of them is, in record order, so that a
    /// frame's [`PuppetHandle`] can be resolved back to the
    /// [`PreparedPuppet`] a backend prepared ([`PreparedPuppet::installed`]).
    installed: Vec<u64>,
    /// The next offscreen buffer number this frame, so that two puppets'
    /// passes never collide.
    next_target: u16,
    /// What [`RenderStage::reserve_for`] has been told to hold.
    required: Required,
    /// The installed numbers already counted into `required`, so that
    /// reserving twice for one puppet is the no-op this type promises.
    reserved: std::collections::BTreeSet<u64>,
}

/// What the buffers must hold for every puppet the stage has been reserved
/// for, so that no frame grows one (`CNT-5`).
#[derive(Clone, Copy, Debug, Default)]
struct Required {
    commands: usize,
    geometry: usize,
    masks: usize,
    triangles: usize,
    targets: usize,
    puppets: usize,
}

impl RenderStage {
    /// A stage with no frame recorded and nothing reserved.
    pub fn new() -> RenderStage {
        RenderStage {
            commands: Vec::new(),
            geometry: Vec::new(),
            masks: Vec::new(),
            framing: None,
            frames: 0,
            counters: StageCounters::default(),
            triangles: Vec::new(),
            target_bounds: vec![Bounds::EMPTY],
            recorded: 0,
            installed: Vec::new(),
            next_target: 1,
            required: Required {
                targets: 1,
                ..Required::default()
            },
            reserved: std::collections::BTreeSet::new(),
        }
    }

    /// Size the frame buffers so that recording this puppet allocates nothing.
    ///
    /// **Load-path work**, called beside [`Backend::prepare`] and never on the
    /// frame thread of a puppet already being displayed (`WARM-4`). It is a
    /// separate call rather than part of [`RenderStage::record`] because the
    /// first record of a puppet would otherwise grow a buffer *inside* the
    /// measured window, and `CNT-5` measures from the first presented frame.
    ///
    /// **Reserving for a puppet twice reserves nothing further**, which is
    /// checked against the puppet's installed number rather than promised:
    /// before this was checked, the sentence above was in this comment and the
    /// code added the puppet's requirement again on every call, so a host that
    /// re-reserved on each replace grew the buffers by the sum of everything
    /// it had ever loaded. A doc comment is not a mechanism.
    ///
    /// **Capacity is never given back**, so a replace that reserves for the
    /// new puppet before releasing the old one allocates once at most — and
    /// over a long stream the buffers settle at the largest *set* of puppets
    /// resident at once, rather than at the largest single one. Releasing it
    /// is S6's, with the soak that would show the difference.
    pub fn reserve_for(&mut self, prepared: &PreparedPuppet) {
        // A puppet already counted contributes nothing a second time.
        if !self.reserved.insert(prepared.installed()) {
            return;
        }
        self.required.commands += prepared.plan.len();
        self.required.geometry += prepared.vertices;
        self.required.masks += prepared.masks.len();
        self.required.triangles += prepared.triangles.len();
        self.required.targets += prepared.offscreen as usize;
        self.required.puppets += 1;

        reserve(&mut self.commands, self.required.commands);
        reserve(&mut self.geometry, self.required.geometry);
        reserve(&mut self.masks, self.required.masks);
        reserve(&mut self.triangles, self.required.triangles);
        reserve(&mut self.installed, self.required.puppets);
        // Length rather than capacity: the accumulators are indexed by target
        // number, so they have to exist before the first pass writes one.
        self.target_bounds
            .resize(self.required.targets, Bounds::EMPTY);
    }

    /// Begin a frame: the stream is emptied and the framing fixed.
    ///
    /// The [`Framing`] is required and is the application's
    /// (`docs/runtime.md`, *The render surface boundary*). There is no
    /// overload that omits it and no remembered value from last frame — a
    /// default transform used when the application supplies none is a camera
    /// with the question begged (`CONV-9`).
    ///
    /// **A non-finite framing is refused, and refused before anything is
    /// touched** ([`Framing::accept`] carries why). The frame already recorded
    /// is left whole and the frame number does not advance, so a refusal costs
    /// the application a frame and never the one on screen — the same shape as
    /// [I4](../../../docs/invariants.md), for the same reason: what is already
    /// displayed is rendered puppet content, and a frame that cannot be
    /// recorded correctly must not replace it.
    pub fn begin_frame(&mut self, framing: Framing) -> Result<FrameRecorder<'_>, FramingRefused> {
        // Before any mutation. A stream half-cleared by a refused framing
        // would leave `frame()` returning something that is neither the last
        // frame nor this one.
        framing.accept()?;
        self.commands.clear();
        self.geometry.clear();
        self.masks.clear();
        self.triangles.clear();
        self.installed.clear();
        self.target_bounds.fill(Bounds::EMPTY);
        self.framing = Some(framing);
        self.recorded = 0;
        self.next_target = 1;
        self.frames += 1;
        Ok(FrameRecorder { stage: self })
    }

    /// Record one installed puppet's commands into the frame being recorded.
    ///
    /// Reads the [`PosedTree`] for the pose-dependent half — placed geometry
    /// and composed opacity — and the [`PreparedPuppet`] for everything else.
    /// The returned handle is what the frame's commands name this puppet by.
    ///
    /// Call it once per puppet on screen, in the order they are to be drawn.
    /// `rigel-runtime` neither keeps that order nor decides it: which puppets
    /// are on screen and where each sits is the scene's, which is Live's
    /// (`docs/scene.md`), and Studio's viewport is its own.
    ///
    /// **Nothing else can be recorded.** The two arguments are the whole of
    /// what reaches a frame, and both originate in a loaded puppet — which is
    /// how [I2](../../../docs/invariants.md) is structural here rather than
    /// observed in the states somebody thought of (`SURF-2`).
    fn record(&mut self, prepared: &PreparedPuppet, posed: PosedTree<'_>) -> PuppetHandle {
        let framing = self
            .framing
            .expect("a frame was begun; `FrameRecorder` is the only route here");
        let puppet = PuppetHandle(self.recorded);
        self.recorded += 1;
        self.installed.push(prepared.installed);
        // Each puppet's planned buffer numbers are its own, counted from one.
        // Shifting them by what the frame has already opened is what lets two
        // puppets share a frame without their passes colliding (`SURF-4`).
        let shift = self.next_target - 1;
        self.next_target += prepared.offscreen;
        // A caller that skipped [`RenderStage::reserve_for`] gets its buffers
        // grown here rather than a panic mid-frame: an allocation is a slope
        // and a frame that does not render is a cliff
        // ([I2](../../../docs/invariants.md)). `CNT-5` is what keeps the
        // reserved path the one that runs.
        if self.target_bounds.len() < self.next_target as usize {
            self.target_bounds
                .resize(self.next_target as usize, Bounds::EMPTY);
        }

        for planned in &prepared.plan {
            match *planned {
                Planned::Open { node, target, into } => {
                    let target = Target::offscreen(target + shift);
                    self.target_bounds[target.index()] = Bounds::EMPTY;
                    self.commands.push(Command::Open(Pass {
                        puppet,
                        node,
                        target,
                        into: shifted(into, shift),
                        extent: framing.extent,
                    }));
                }
                Planned::Draw {
                    node,
                    target,
                    texture,
                    state,
                    masks,
                } => {
                    let target = shifted(target, shift);
                    let (geometry, bounds) = self.place(&framing, &posed, node);
                    let masks = self.record_masks(&framing, &posed, prepared, masks);
                    self.target_bounds[target.index()].merge(bounds);
                    // One indexed read per drawn part, never a scan of the
                    // texture list or of the prepared set (`LOOP-2`).
                    self.counters.lookup_iterations += 1;
                    self.commands.push(Command::Draw(Draw {
                        puppet,
                        node,
                        target,
                        texture,
                        state,
                        opacity: posed.opacity(node),
                        masks,
                        geometry,
                        bounds: bounds.settled(),
                    }));
                }
                Planned::Compose {
                    node,
                    source,
                    target,
                    state,
                    masks,
                } => {
                    let source = Target::offscreen(source + shift);
                    let target = shifted(target, shift);
                    let masks = self.record_masks(&framing, &posed, prepared, masks);
                    let used = self.target_bounds[source.index()];
                    self.target_bounds[target.index()].merge(used);
                    self.commands.push(Command::Compose(Compose {
                        puppet,
                        node,
                        source,
                        target,
                        state,
                        opacity: posed.opacity(node),
                        masks,
                        bounds: used.settled(),
                    }));
                }
            }
        }
        puppet
    }

    /// One node's evaluated geometry, placed into the frame's buffer.
    ///
    /// The two quantities a consumer may place geometry with are the
    /// accumulated transform and the evaluated vertices, and this reads the
    /// second of them: [`PosedTree`] offers no other
    /// (`docs/concerns/security.md`, `DRAW-8`).
    fn place(
        &mut self,
        framing: &Framing,
        posed: &PosedTree<'_>,
        node: NodeHandle,
    ) -> (Span, Bounds) {
        let start = self.geometry.len();
        let mut bounds = Bounds::EMPTY;
        for vertex in posed.vertices(node) {
            let placed = framing.to_surface.place(*vertex);
            bounds.hold(placed);
            self.geometry.push(placed);
        }
        (Span::between(start, self.geometry.len()), bounds)
    }

    /// One node's planned masks, with this frame's evaluated geometry.
    fn record_masks(
        &mut self,
        framing: &Framing,
        posed: &PosedTree<'_>,
        prepared: &PreparedPuppet,
        planned: Span,
    ) -> Span {
        let start = self.masks.len();
        for at in planned.range() {
            let entry = prepared.masks[at];
            let (geometry, _) = self.place(framing, posed, entry.source);
            let triangles = self.triangles.len();
            self.triangles
                .extend_from_slice(&prepared.triangles[entry.triangles.range()]);
            // One indexed read per entry, whatever the puppet's part count
            // (`LOOP-3`).
            self.counters.mask_lookup_iterations += 1;
            self.masks.push(MaskEntry {
                source: entry.source,
                invert: entry.invert,
                geometry,
                triangles: Span::between(triangles, self.triangles.len()),
            });
        }
        Span::between(start, self.masks.len())
    }

    /// The frame recorded so far.
    ///
    /// Borrowed from this stage and valid until the next
    /// [`RenderStage::begin_frame`].
    pub fn frame(&self) -> Frame<'_> {
        Frame { stage: self }
    }

    /// What recording has cost beyond what the stream shows.
    pub fn counters(&self) -> StageCounters {
        self.counters
    }
}

/// A frame that has been begun, and the only route to recording into one.
///
/// Returned by a successful [`RenderStage::begin_frame`] and constructible
/// nowhere else, so **recording without an accepted framing does not compile**
/// (`SURF-7`). A refused framing yields no recorder, and the borrow is what
/// makes that binding rather than advisory: beginning another frame needs the
/// stage back, so a recorder cannot outlive the frame it belongs to and cannot
/// be kept across a refusal.
///
/// **Why a borrow and not a plain token.** A token the caller holds could be
/// stashed and used again after a later `begin_frame` was refused, which is
/// the hole this type exists to close rather than to document. Taking the
/// stage is what makes a stale one unconstructible — the same device as the
/// script behind `WARM-4`, applied where the compiler can carry it.
///
/// It owns no `Drop`, so the borrow ends at this value's last use and
/// [`RenderStage::frame`] is reachable immediately afterwards.
pub struct FrameRecorder<'a> {
    stage: &'a mut RenderStage,
}

impl FrameRecorder<'_> {
    /// Record one installed puppet's commands into the frame being recorded.
    ///
    /// Reads the [`PosedTree`] for the pose-dependent half — placed geometry
    /// and composed opacity — and the [`PreparedPuppet`] for everything else.
    /// The returned handle is what the frame's commands name this puppet by.
    ///
    /// Call it once per puppet on screen, in the order they are to be drawn.
    /// `rigel-runtime` neither keeps that order nor decides it: which puppets
    /// are on screen and where each sits is the scene's, which is Live's
    /// (`docs/scene.md`), and Studio's viewport is its own.
    ///
    /// **Nothing else can be recorded.** The two arguments are the whole of
    /// what reaches a frame, and both originate in a loaded puppet — which is
    /// how [I2](../../../docs/invariants.md) is structural here rather than
    /// observed in the states somebody thought of (`SURF-2`).
    pub fn record(&mut self, prepared: &PreparedPuppet, posed: PosedTree<'_>) -> PuppetHandle {
        self.stage.record(prepared, posed)
    }

    /// The frame recorded so far, for a caller that wants it before the
    /// recorder is done with.
    pub fn frame(&self) -> Frame<'_> {
        self.stage.frame()
    }
}

impl Default for RenderStage {
    fn default() -> RenderStage {
        RenderStage::new()
    }
}

/// A planned buffer number as this frame's target: zero stays the surface.
fn shifted(target: u16, shift: u16) -> Target {
    if target == SURFACE {
        Target::SURFACE
    } else {
        Target::offscreen(target + shift)
    }
}

/// Grows a buffer's capacity to hold what has been reserved, without touching
/// what is in it.
fn reserve<T>(buffer: &mut Vec<T>, required: usize) {
    if buffer.capacity() < required {
        buffer.reserve_exact(required - buffer.len());
    }
}

/// The planned buffer number of the frame's surface.
const SURFACE: u16 = 0;
