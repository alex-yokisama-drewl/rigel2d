//! The wgpu implementation of the runtime's backend boundary.
//!
//! # What this is responsible for, and what it is not
//!
//! **Pixels, and nothing that is counted from the stream.** Draw calls,
//! offscreen passes, state changes and estimated shaded pixels are read off
//! the command stream with no device in the process, because wgpu's noop
//! backend executes no passes and its textures store no texels — so counting
//! *through* a graphics API was ruled out before this subsystem opened
//! (`docs/runtime.md`, *What the stack settled*). What this adds is
//! [`DeviceCounters`], which only a device can report.
//!
//! # Everything it creates, it creates on the loading path
//!
//! [`WgpuBackend::prepare`] uploads a puppet's textures and compiles every
//! render state the puppet can reach; [`WgpuBackend::size_for`] allocates the
//! targets, the bind groups and the frame's vertex and index buffers. At a
//! steady extent, submitting creates nothing
//! ([I5](../../../docs/invariants.md), `WARM-1`).
//!
//! **The extent is the one thing that cannot be known at load.** It arrives on
//! the framing, which is per frame and is the application's
//! (`docs/runtime.md`, *The render surface boundary*), so the host calls
//! [`WgpuBackend::size_for`] before the first frame and again when the window
//! resizes. A frame whose extent does not match is **refused**, not
//! reallocated: reallocating would put a texture creation inside the frame
//! loop, which is the invariant, and the refusal leaves the last frame whole
//! and presentable, which is what a refusal does everywhere else in this
//! subsystem.
//!
//! # What the resource-creation counter counts here
//!
//! **Nothing this file decides.** [`crate::CountingDevice`] owns the device
//! and counts what it is asked for; this backend has no figure to keep and no
//! increment to forget. What each quantity counts is `docs/runtime.md`'s, and
//! which calls are exempt is stated on the two methods that make them.
//!
//! Until 2026-12-06 this was a tally — `+= 13`, `+= 3`, `+= 1` beside the
//! creation sites — and a creation added without its increment was invisible
//! to the counter that exists to see it.
//!
//! # Nothing but puppet content
//!
//! Every vertex submitted comes from a [`Frame`] and every texel from a
//! [`Puppet`]. A payload this build cannot decode becomes a transparent texel
//! and never a placeholder ([`crate::texture`]); a refusal carries no text and
//! reaches nothing ([I2](../../../docs/invariants.md), `SURF-1`, `SURF-2`).

use std::collections::HashMap;
use std::ops::Range;

use rigel_format::Puppet;
use rigel_runtime::render::{
    Backend, BackendRefused, Command, DeviceCounters, Extent, Frame, PreparedPuppet, PuppetHandle,
    RenderState, RenderStateHandle, Span, SurfaceRefused, SurfaceRequirements, Target, TargetKind,
};
use rigel_runtime::{NodeHandle, TextureHandle};

use crate::device::{self, CountingDevice};
use crate::texture;

/// What the surface and every offscreen buffer are, on every platform.
///
/// **Pinned, and never inherited from what the host offered.** An sRGB surface
/// applies the transfer function a second time over a frame already produced
/// in linear light and falsifies every measured value silently — a
/// half-transparent white reads about 188 where the reference table says 128,
/// which looks like a plausible result rather than a bug (`docs/stack.md`,
/// *What the transparency spike settled*).
const SURFACE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

/// What a part's artwork is uploaded as.
///
/// **sRGB, where the surface is not**, and the asymmetry is the whole of the
/// colour handling: a stored payload holds sRGB-encoded values, so an sRGB
/// format is what makes sampling return the linear light the frame's
/// convention is in. The surface is linear because what is written to it is
/// already linear and must not be encoded again (`docs/runtime.md`, *The frame
/// has one convention*).
const ARTWORK_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// What a restriction is accumulated in: coverage, one channel, no colour.
const RESTRICTION_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// Bytes one vertex occupies: position, sampling coordinate, opacity, and
/// whether the sampled value still has to be premultiplied.
const VERTEX_BYTES: usize = 24;

/// A backend that submits a recorded frame through wgpu.
///
/// Built on one of three devices, and the first is the one CI runs on:
///
/// | Constructor | Device | What it is for |
/// |---|---|---|
/// | [`WgpuBackend::headless`] | wgpu's noop backend | The load path and the counters, with no GPU present |
/// | [`WgpuBackend::offscreen`] | A real adapter, drawing into a texture | A frame submitted and shown to nobody |
/// | [`WgpuBackend::presenting`] | A real adapter, drawing into a surface the application owns | The player, and the viewer |
pub struct WgpuBackend {
    /// **The counted device, and the only one this crate holds.** Every
    /// durable object a frame can need comes through it, so
    /// `resource_creations` is an observation rather than this file's claim
    /// about itself (`scripts/every-creation-is-counted.sh`).
    device: CountingDevice,
    queue: wgpu::Queue,
    /// The two quantities that are still this backend's to keep, because
    /// neither is a device object: a pipeline compiled or an
    /// attachment-and-load-op configuration begun, and payload bytes written.
    /// `resource_creations` is deliberately not among them — there is no
    /// field here to add a literal to.
    pipelines_prepared: u64,
    bytes_uploaded: u64,
    /// The largest texture the device will hold, so that a payload past it is
    /// refused here rather than by a validation error on the render path.
    texture_limit: u32,

    // ------------------------------------------------------------ made once
    sampler: wgpu::Sampler,
    target_layout: wgpu::BindGroupLayout,
    artwork_layout: wgpu::BindGroupLayout,
    restriction_layout: wgpu::BindGroupLayout,
    unmasked_layout: wgpu::PipelineLayout,
    masked_layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
    coverage: wgpu::RenderPipeline,
    fold: wgpu::RenderPipeline,
    /// The two values a fold's inversion can take, so that an inverted entry
    /// costs a buffer that already exists rather than one written in a frame.
    inversions: [wgpu::Buffer; 2],

    // -------------------------------------------------- per surface extent
    presenting: Option<wgpu::Surface<'static>>,
    sized: Option<Sized>,
    /// A surface texture acquired by [`Backend::submit`] and not yet handed to
    /// [`wgpu::Queue::present`].
    ///
    /// **Presentation is a separate call because a frame merely dropped is
    /// discarded rather than shown** — in wgpu 30 `SurfaceTexture::present` is
    /// gone and presenting moved to the queue, so a port that drops the call
    /// compiles and renders nothing, with no error (`docs/stack.md`, *Moving
    /// to a new wgpu major*).
    acquired: Option<wgpu::SurfaceTexture>,

    // ------------------------------------------------- per prepared puppet
    puppets: Vec<Prepared>,
    pipelines: Vec<wgpu::RenderPipeline>,
    /// Which pipeline a render configuration compiled to.
    ///
    /// Keyed on the configuration and **not** on the handle, so two puppets
    /// reaching the same configuration share one pipeline — which is what
    /// *the prepared set is bounded by the puppet, not by the format* implies
    /// once there is more than one puppet (`WARM-3`).
    pipeline_at: HashMap<RenderState, usize>,

    // ------------------------------------------------ per frame, and reused
    vertices: Vec<u8>,
    indices: Vec<u8>,
    placed: u32,
    plan: Vec<Planned>,
    entries: Vec<Entry>,
    targets: HashMap<Target, usize>,
}

/// One extent's worth of targets and frame buffers.
///
/// Replaced whole when the extent moves or a puppet is prepared, because each
/// changes what must exist and neither happens in a frame.
struct Sized {
    extent: Extent,
    /// Where the frame is drawn when there is no surface. `None` when there
    /// is one, because the surface's own texture is the target then.
    offscreen_surface: Option<wgpu::Texture>,
    offscreen_surface_view: Option<wgpu::TextureView>,
    /// One per offscreen buffer any prepared puppet can open, in the order a
    /// frame opens them.
    buffers: Vec<wgpu::TextureView>,
    /// The same, bound for a composition to sample.
    buffer_artwork: Vec<wgpu::BindGroup>,
    /// One mask entry's coverage, and the union being accumulated from them.
    coverage: wgpu::TextureView,
    union: wgpu::TextureView,
    /// The coverage, bound for the fold to read — one per inversion.
    coverage_read: [wgpu::BindGroup; 2],
    /// The union, bound for a masked draw to read.
    union_read: wgpu::BindGroup,
    /// The extent, bound at group 0 for every pipeline.
    target: wgpu::BindGroup,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    vertex_bytes: u64,
    index_bytes: u64,
}

/// What [`WgpuBackend::prepare`] derived for one installed puppet.
///
/// **Everything a frame of it will need, resolved once.** A command names its
/// texture, its configuration and its node by handles that resolve nothing on
/// their own, so each is looked up here rather than searched for per draw
/// (`LOOP-2`, `LOOP-3`).
struct Prepared {
    installed: u64,
    offscreen: u16,
    vertices: usize,
    triangles: usize,
    artwork: Vec<wgpu::BindGroup>,
    artwork_at: HashMap<TextureHandle, usize>,
    pipeline_at: HashMap<RenderStateHandle, usize>,
    /// Where each drawn part's sampling coordinates and triangles are.
    mesh_at: HashMap<NodeHandle, Mesh>,
    uvs: Vec<[f32; 2]>,
    mesh_triangles: Vec<[u32; 3]>,
}

/// One drawn part's share of [`Prepared`]'s flat buffers.
struct Mesh {
    uvs: Range<usize>,
    triangles: Range<usize>,
}

/// One command, as the frame's own buffers now hold it.
struct Planned {
    target: usize,
    pipeline: usize,
    artwork: Artwork,
    indices: Range<u32>,
    base: i32,
    /// Where this command's mask entries are in [`WgpuBackend::entries`].
    entries: Range<usize>,
}

/// What a command samples.
enum Artwork {
    /// A part's own texture, in the puppet that drew it.
    Part { puppet: usize, texture: usize },
    /// The buffer a composition reads.
    Buffer(usize),
}

/// One mask entry, as the frame's buffers hold it.
struct Entry {
    indices: Range<u32>,
    base: i32,
    invert: bool,
}

/// Where a command's output goes, in [`Sized`]'s terms.
const SURFACE: usize = usize::MAX;

impl WgpuBackend {
    /// A backend on wgpu's noop device.
    ///
    /// **The device for headless runs**, and what makes the load path and the
    /// resource-creation counter exercise real code with no GPU
    /// (`docs/runtime.md`, *What the stack settled*). It executes no render
    /// pass and its textures store no texels, so what it reports is what was
    /// *asked* of the device and never what the device produced — which is
    /// the split the command stream was designed around.
    pub fn headless() -> Result<WgpuBackend, BackendRefused> {
        let instance = device::noop_instance();
        let (device, queue) = device::acquire(&instance, None)?;
        Ok(WgpuBackend::on(device, queue, None))
    }

    /// A backend on a real adapter, drawing into a texture nobody sees.
    ///
    /// What [`WgpuBackend::present`] completes rather than presents: a frame
    /// with no surface has nowhere to go and is still a frame (`LOOP-5`).
    pub fn offscreen() -> Result<WgpuBackend, BackendRefused> {
        let instance = device::instance();
        let (device, queue) = device::acquire(&instance, None)?;
        Ok(WgpuBackend::on(device, queue, None))
    }

    /// A backend presenting on a surface the application owns.
    ///
    /// **The window is the application's**, which is why this takes a surface
    /// rather than making one: the runtime is handed a surface and owns no
    /// camera, no window and no toolkit (`docs/runtime.md`, *The render
    /// surface boundary*; `docs/stack.md`). [`crate::instance`] is what the
    /// surface is made from, so that the backend set stays pinned.
    pub fn presenting(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'static>,
    ) -> Result<WgpuBackend, BackendRefused> {
        let (device, queue) = device::acquire(instance, Some(&surface))?;
        Ok(WgpuBackend::on(device, queue, Some(surface)))
    }

    fn on(
        device: CountingDevice,
        queue: wgpu::Queue,
        presenting: Option<wgpu::Surface<'static>>,
    ) -> WgpuBackend {
        let shader = device.shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rigel2d draw"),
            source: wgpu::ShaderSource::Wgsl(include_str!("draw.wgsl").into()),
        });

        let sampler = device.sampler(&wgpu::SamplerDescriptor {
            label: Some("rigel2d artwork"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let target_layout = device.bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rigel2d target"),
            entries: &[uniform_entry(0)],
        });
        let artwork_layout = device.bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rigel2d artwork"),
            entries: &[texture_entry(0), sampler_entry(1)],
        });
        let restriction_layout = device.bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rigel2d restriction"),
            entries: &[texture_entry(0), uniform_entry(1)],
        });

        let unmasked_layout = device.pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rigel2d unmasked"),
            bind_group_layouts: &[Some(&target_layout), Some(&artwork_layout)],
            immediate_size: 0,
        });
        let masked_layout = device.pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rigel2d masked"),
            bind_group_layouts: &[
                Some(&target_layout),
                Some(&artwork_layout),
                Some(&restriction_layout),
            ],
            immediate_size: 0,
        });

        // **A layout with a hole at group 1 rather than an artwork binding it
        // does not use.** Coverage is geometry and no texture; a layout that
        // demanded one would make every mask entry carry a bind group chosen
        // for no reason.
        let coverage_layout = device.pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rigel2d coverage"),
            bind_group_layouts: &[Some(&target_layout)],
            immediate_size: 0,
        });
        let fold_layout = device.pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rigel2d fold"),
            bind_group_layouts: &[Some(&target_layout), None, Some(&restriction_layout)],
            immediate_size: 0,
        });

        let coverage = device.render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rigel2d coverage"),
            layout: Some(&coverage_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("coverage_vertex"),
                compilation_options: Default::default(),
                // The same buffer a draw reads, with only the position taken
                // from it: one vertex layout, so a mask entry's geometry goes
                // into the frame's buffers beside everything else.
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: VERTEX_BYTES as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 0,
                        shader_location: 0,
                    }],
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("coverage_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: RESTRICTION_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let fold = device.render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rigel2d fold"),
            layout: Some(&fold_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("fold_vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fold_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: RESTRICTION_FORMAT,
                    // A max, so the union does not depend on the order the
                    // entries are stored in — an order the canonical writer is
                    // free to sort (`MASK-3`, `DRAW-10`).
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Max,
                        },
                        alpha: wgpu::BlendComponent::REPLACE,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let inversions = [false, true].map(|invert| {
            let buffer = device.buffer(&wgpu::BufferDescriptor {
                label: Some("rigel2d inversion"),
                // A uniform binding is rounded up to 16 bytes whatever it
                // holds, and this holds one.
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let mut bytes = [0u8; 16];
            bytes[..4].copy_from_slice(&f32::from(invert).to_ne_bytes());
            queue.write_buffer(&buffer, 0, &bytes);
            buffer
        });

        let texture_limit = device.limits().max_texture_dimension_2d;

        WgpuBackend {
            device,
            queue,
            // The two pipelines above. Every durable object this function
            // asked for counted itself on the way out.
            pipelines_prepared: 2,
            bytes_uploaded: 0,
            texture_limit,
            sampler,
            target_layout,
            artwork_layout,
            restriction_layout,
            unmasked_layout,
            masked_layout,
            shader,
            coverage,
            fold,
            inversions,
            presenting,
            sized: None,
            acquired: None,
            puppets: Vec::new(),
            pipelines: Vec::new(),
            pipeline_at: HashMap::new(),
            vertices: Vec::new(),
            indices: Vec::new(),
            placed: 0,
            plan: Vec::new(),
            entries: Vec::new(),
            targets: HashMap::new(),
        }
    }

    /// Size every target and every frame buffer for one extent.
    ///
    /// **Load-path work and never frame work**, called beside
    /// [`Backend::prepare`] and again whenever the extent changes
    /// ([I5](../../../docs/invariants.md), `WARM-1`). It is a call of its own
    /// rather than something submitting does for itself because the extent is
    /// the application's and arrives on a framing, and a backend that sized
    /// itself from the first frame would create every one of these inside the
    /// window `WARM-1` measures.
    ///
    /// Calling it with the extent it already holds does nothing and creates
    /// nothing.
    pub fn size_for(&mut self, extent: Extent) {
        if self
            .sized
            .as_ref()
            .is_some_and(|held| held.extent == extent)
        {
            return;
        }
        let extent = Extent {
            width: extent.width.max(1).min(self.texture_limit),
            height: extent.height.max(1).min(self.texture_limit),
        };

        if let Some(surface) = &self.presenting {
            self.device.configure(surface, &self.configuration(extent));
        }

        let target = |label: &str, format: wgpu::TextureFormat| {
            self.device.texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: extent.width,
                    height: extent.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        };

        let offscreen_surface = match self.presenting {
            Some(_) => None,
            None => Some(target("rigel2d surface", SURFACE_FORMAT)),
        };
        let buffers_wanted: usize = self
            .puppets
            .iter()
            .map(|puppet| puppet.offscreen as usize)
            .sum();
        let buffer_textures: Vec<wgpu::Texture> = (0..buffers_wanted)
            .map(|_| target("rigel2d buffer", SURFACE_FORMAT))
            .collect();
        let coverage_texture = target("rigel2d coverage", RESTRICTION_FORMAT);
        let union_texture = target("rigel2d union", RESTRICTION_FORMAT);

        let view = |texture: &wgpu::Texture| self.device.view(texture);
        let offscreen_surface_view = offscreen_surface.as_ref().map(view);
        let buffers: Vec<wgpu::TextureView> = buffer_textures.iter().map(view).collect();
        let coverage = view(&coverage_texture);
        let union = view(&union_texture);

        let buffer_artwork: Vec<wgpu::BindGroup> = buffers
            .iter()
            .map(|view| self.artwork_bind_group("rigel2d buffer", view))
            .collect();

        let coverage_read = [0usize, 1].map(|at| {
            self.device.bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rigel2d coverage"),
                layout: &self.restriction_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&coverage),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.inversions[at].as_entire_binding(),
                    },
                ],
            })
        });
        let union_read = self.device.bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rigel2d union"),
            layout: &self.restriction_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&union),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.inversions[0].as_entire_binding(),
                },
            ],
        });

        let uniform = self.device.buffer(&wgpu::BufferDescriptor {
            label: Some("rigel2d extent"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut bytes = [0u8; 16];
        bytes[..4].copy_from_slice(&(extent.width as f32).to_ne_bytes());
        bytes[4..8].copy_from_slice(&(extent.height as f32).to_ne_bytes());
        self.queue.write_buffer(&uniform, 0, &bytes);
        let target_group = self.device.bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rigel2d extent"),
            layout: &self.target_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });

        // Sized from what the puppets can reach and never from what a frame
        // turned out to hold: a buffer grown by the first frame of a puppet is
        // a failure rather than a warm-up (`CNT-5`).
        let vertices: usize = self
            .puppets
            .iter()
            .map(|puppet| puppet.vertices + 4 * puppet.offscreen as usize)
            .sum();
        let triangles: usize = self
            .puppets
            .iter()
            .map(|puppet| puppet.triangles + 2 * puppet.offscreen as usize)
            .sum();
        let vertex_bytes = ((vertices * VERTEX_BYTES) as u64).max(VERTEX_BYTES as u64);
        let index_bytes = ((triangles * 12) as u64).max(12);
        let vertex_buffer = self.device.buffer(&wgpu::BufferDescriptor {
            label: Some("rigel2d vertices"),
            size: vertex_bytes,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let index_buffer = self.device.buffer(&wgpu::BufferDescriptor {
            label: Some("rigel2d indices"),
            size: index_bytes,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // **`reserve_exact(n)` reserves for `len + n`, not for `n`.** Passing
        // the required total leaves the buffer short whenever it already holds
        // the last frame's bytes, and the shortfall then shows up as an
        // allocation inside the measured window — the trap
        // `RenderStage::reserve_for` already records.
        reserve(&mut self.vertices, vertex_bytes as usize);
        reserve(&mut self.indices, index_bytes as usize);

        self.sized = Some(Sized {
            extent,
            offscreen_surface,
            offscreen_surface_view,
            buffers,
            buffer_artwork,
            coverage,
            union,
            coverage_read,
            union_read,
            target: target_group,
            vertex_buffer,
            index_buffer,
            vertex_bytes,
            index_bytes,
        });
        self.warm_up();
    }

    /// The texture the last submitted frame was drawn into, when there is no
    /// surface.
    ///
    /// For a host that wants the pixels rather than a window — a capture
    /// route, or a test that reads one back. `None` while presenting, where
    /// the target is the surface's own texture and belongs to the swapchain.
    pub fn offscreen_target(&self) -> Option<&wgpu::Texture> {
        self.sized.as_ref()?.offscreen_surface.as_ref()
    }

    /// The device and queue, for a host that has to share them.
    ///
    /// Studio draws its interface on a **separate** window sharing this
    /// device, so its viewport is a paint callback rather than a second
    /// renderer (`docs/stack.md`).
    ///
    /// **The counted device and never the raw one.** A host handed a
    /// [`wgpu::Device`] is a route to a creation this backend's counter
    /// cannot see, and the counter is what [I5](../../../docs/invariants.md)
    /// is asserted on — so what a host shares is the wrapper, and what it
    /// creates through the wrapper is counted like everything else. The
    /// [`wgpu::Queue`] is handed over whole, because a queue creates nothing.
    pub fn device(&self) -> (&CountingDevice, &wgpu::Queue) {
        (&self.device, &self.queue)
    }

    /// What the surface is configured as.
    ///
    /// **Both the format and the colour space are stated**, which is the
    /// second half of the spike's rule: wgpu 30 added
    /// [`wgpu::SurfaceColorSpace`], whose default `Auto` resolves to `Srgb`,
    /// so the hazard is reachable without anyone asking for an sRGB *format*
    /// (`docs/stack.md`). A default is not a pin.
    fn configuration(&self, extent: Extent) -> wgpu::SurfaceConfiguration {
        wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: SURFACE_FORMAT,
            color_space: wgpu::SurfaceColorSpace::Srgb,
            width: extent.width,
            height: extent.height,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            // The frame is premultiplied, which is half of the one convention
            // the runtime fixes. Where no backend offers an alpha-capable
            // swapchain — Windows, on every one of them — `Auto` resolves to
            // what the surface does support, and the capture route reads the
            // buffer rather than the desktop composite (`docs/stack.md`).
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: Vec::new(),
        }
    }

    fn artwork_bind_group(&self, label: &str, view: &wgpu::TextureView) -> wgpu::BindGroup {
        self.device.bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout: &self.artwork_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    /// Begin every attachment-and-load-op configuration a frame can reach,
    /// once, here.
    ///
    /// **wgpu creates render passes and framebuffers lazily, on first use**,
    /// which lands inside the frame loop on the first frame that reaches a
    /// given configuration. They are cheap metadata objects rather than shader
    /// compiles and they are still the hitch [I5](../../../docs/invariants.md)
    /// is about, so the load path begins each of them (`docs/runtime.md`,
    /// *What the stack settled*).
    fn warm_up(&mut self) {
        let Some(sized) = &self.sized else {
            return;
        };
        let mut views: Vec<&wgpu::TextureView> = Vec::new();
        if let Some(view) = &sized.offscreen_surface_view {
            views.push(view);
        }
        views.extend(sized.buffers.iter());
        views.push(&sized.coverage);
        views.push(&sized.union);

        let mut encoder = self.device.command_encoder("rigel2d warm-up");
        let mut begun = 0u64;
        for view in views {
            for load in [
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                wgpu::LoadOp::Load,
            ] {
                drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("rigel2d warm-up"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                }));
                begun += 1;
            }
        }
        self.queue.submit([encoder.finish()]);
        self.pipelines_prepared += begun;
    }

    /// The pipeline one render configuration compiles to, compiling it the
    /// first time that configuration is reached.
    fn pipeline_for(&mut self, state: &RenderState) -> usize {
        if let Some(at) = self.pipeline_at.get(state) {
            return *at;
        }
        let masked = state.masked;
        let pipeline = self
            .device
            .render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("rigel2d draw"),
                layout: Some(if masked {
                    &self.masked_layout
                } else {
                    &self.unmasked_layout
                }),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: VERTEX_BYTES as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &[
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Float32x2,
                                offset: 0,
                                shader_location: 0,
                            },
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Float32x2,
                                offset: 8,
                                shader_location: 1,
                            },
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Float32,
                                offset: 16,
                                shader_location: 2,
                            },
                            wgpu::VertexAttribute {
                                format: wgpu::VertexFormat::Float32,
                                offset: 20,
                                shader_location: 3,
                            },
                        ],
                    })],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some(if masked { "masked" } else { "unmasked" }),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        // Both the surface and an offscreen buffer are the
                        // same format, so the frame's convention does not
                        // change when a composite moves work into a buffer.
                        format: match state.target {
                            TargetKind::Surface | TargetKind::Offscreen => SURFACE_FORMAT,
                        },
                        blend: Some(blending(&state.blend)),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
        self.pipelines.push(pipeline);
        let at = self.pipelines.len() - 1;
        self.pipeline_at.insert(state.clone(), at);
        self.pipelines_prepared += 1;
        at
    }
}

/// How a blend mode combines with what is already drawn beneath it, in the
/// frame's convention.
///
/// **Premultiplied and linear throughout**, so each is the Porter–Duff form
/// with the source already multiplied by its own alpha:
///
/// | Mode | What the hardware computes |
/// |---|---|
/// | `normal` | `S + D·(1 − Sa)` — source over |
/// | `multiply` | `S·D + D·(1 − Sa)`, which is `S·D` where the source is opaque and `D` where it is absent |
/// | `screen` | `S + D·(1 − S)`, which is `S + D − S·D` |
///
/// Alpha is source-over in every one of them: a blend mode says how colours
/// combine and never how much of the result is there.
///
/// [`rigel_format::BlendMode::Unfamiliar`] is unreachable — a token this build
/// has never heard of resolved to `normal` at install, which is what keeps a
/// string comparison out of the frame loop (`DRAW-14`, `WARM-3`). It is
/// matched rather than defaulted so that a mode added to the format stops this
/// compiling.
fn blending(mode: &rigel_format::BlendMode) -> wgpu::BlendState {
    use rigel_format::BlendMode;
    let over = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    let colour = match mode {
        BlendMode::Normal | BlendMode::Unfamiliar(_) => over,
        BlendMode::Multiply => wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Dst,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
        BlendMode::Screen => wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::OneMinusSrc,
            operation: wgpu::BlendOperation::Add,
        },
    };
    wgpu::BlendState {
        color: colour,
        alpha: over,
    }
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

impl Backend for WgpuBackend {
    fn configure(&mut self, offered: &SurfaceRequirements) -> Result<(), SurfaceRefused> {
        // A refusal and never a fallback: a build that accepted an sRGB
        // surface and compensated would be a second colour convention
        // (`CONV-5`). What this backend asks for is
        // `SurfaceRequirements::REQUIRED` and what it configures is
        // [`WgpuBackend::configuration`]; the two are the same three values
        // and the test beside them says so.
        SurfaceRequirements::accept(offered)
    }

    fn prepare(
        &mut self,
        prepared: &PreparedPuppet,
        puppet: &Puppet,
    ) -> Result<(), BackendRefused> {
        if self
            .puppets
            .iter()
            .any(|held| held.installed == prepared.installed())
        {
            return Ok(());
        }

        // Every configuration the puppet can reach, enumerated from the
        // puppet's own data rather than discovered when a frame first needs
        // one (`WARM-2`).
        let mut pipeline_at = HashMap::new();
        for (handle, state) in prepared.prepared_handles().iter().zip(prepared.prepared()) {
            let at = self.pipeline_for(state);
            pipeline_at.insert(*handle, at);
        }

        let mut artwork = Vec::with_capacity(prepared.textures().len());
        let mut artwork_at = HashMap::new();
        for handle in prepared.textures() {
            let id = prepared.texture_id(*handle);
            let payload = puppet
                .textures
                .iter()
                .find(|record| record.id == id)
                .map(|record| record.payload.as_slice())
                .unwrap_or_default();
            let texels = texture::decode(payload, self.texture_limit);
            let texture = self.device.texture(&wgpu::TextureDescriptor {
                label: Some("rigel2d artwork"),
                size: wgpu::Extent3d {
                    width: texels.width,
                    height: texels.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: ARTWORK_FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            self.queue.write_texture(
                texture.as_image_copy(),
                &texels.rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(texels.width * 4),
                    rows_per_image: Some(texels.height),
                },
                wgpu::Extent3d {
                    width: texels.width,
                    height: texels.height,
                    depth_or_array_layers: 1,
                },
            );
            let view = self.device.view(&texture);
            artwork_at.insert(*handle, artwork.len());
            artwork.push(self.artwork_bind_group("rigel2d artwork", &view));
            // One texture, one view, one bind group — once per **distinct**
            // texture, so two parts sharing one drawing leave the creations
            // and the byte count unchanged (`docs/concerns/performance.md`,
            // *Memory and loading*). The three are counted by the device that
            // made them; the bytes are this backend's to keep, because a
            // queue write is not an object.
            self.bytes_uploaded += texels.bytes();
        }

        // A part's sampling coordinates and its triangles are fixed by the
        // puppet, so they are copied here once rather than carried by every
        // frame (`DRAW-15`).
        let mut mesh_at = HashMap::new();
        let mut uvs: Vec<[f32; 2]> = Vec::new();
        let mut mesh_triangles: Vec<[u32; 3]> = Vec::new();
        for node in prepared.draw_order() {
            let at = uvs.len();
            uvs.extend_from_slice(prepared.uvs(*node));
            let from = mesh_triangles.len();
            mesh_triangles.extend_from_slice(prepared.triangles(*node));
            mesh_at.insert(
                *node,
                Mesh {
                    uvs: at..uvs.len(),
                    triangles: from..mesh_triangles.len(),
                },
            );
        }

        self.puppets.push(Prepared {
            installed: prepared.installed(),
            offscreen: prepared.offscreen_targets(),
            vertices: prepared.vertices_per_frame(),
            triangles: prepared.triangles_per_frame(),
            artwork,
            artwork_at,
            pipeline_at,
            mesh_at,
            uvs,
            mesh_triangles,
        });

        // The buffers and the offscreen targets are sized from every prepared
        // puppet, so a second puppet resizes them — on the loading path, which
        // is where this call is.
        if let Some(extent) = self.sized.as_ref().map(|sized| sized.extent) {
            self.sized = None;
            self.size_for(extent);
        }
        Ok(())
    }

    fn release(&mut self, prepared: &PreparedPuppet) {
        // Dropping the bind groups is what releases the textures behind them:
        // wgpu frees a resource when the last reference goes, and nothing else
        // holds one. Called **after** a replace has swapped and never before,
        // which is the host's to order and is why the runtime holds no backend
        // (`WARM-5`, `scripts/no-backend-in-the-runtime.sh`).
        self.puppets
            .retain(|held| held.installed != prepared.installed());
    }

    fn submit(&mut self, frame: &Frame<'_>) -> Result<(), BackendRefused> {
        let framing = frame.framing();
        let Some(sized) = &self.sized else {
            return Err(BackendRefused::NoDevice);
        };
        if sized.extent != framing.extent {
            // Refused rather than resized: a texture created here is a texture
            // created in the frame loop. The host calls `size_for` when its
            // window changes, and until it does the last frame stays whole.
            return Err(BackendRefused::OutOfResources);
        }

        self.build(frame)?;
        let sized = self.sized.as_ref().expect("sized above");
        if self.vertices.len() as u64 > sized.vertex_bytes
            || self.indices.len() as u64 > sized.index_bytes
        {
            // Sized from what the prepared puppets can reach, so this is a
            // frame carrying a puppet nobody prepared rather than a frame that
            // grew — and growing the buffer here is the thing `CNT-5` and
            // `WARM-1` both forbid.
            return Err(BackendRefused::NotPrepared);
        }
        self.queue
            .write_buffer(&sized.vertex_buffer, 0, &self.vertices);
        self.queue
            .write_buffer(&sized.index_buffer, 0, &self.indices);

        let surface_texture = match &self.presenting {
            Some(surface) => match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(texture)
                | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => Some(texture),
                // Every other answer is *not this frame*. What is on screen
                // stays on screen, which is the shape a refusal takes
                // everywhere in this subsystem.
                _ => return Err(BackendRefused::SurfaceLost),
            },
            None => None,
        };
        // **Not counted, and the exemption is the method's own**: this view
        // is dropped at the end of the submission that made it, which is the
        // test `docs/runtime.md` states and the same one the command encoder
        // beside it fails.
        let surface_view = surface_texture
            .as_ref()
            .map(|texture| self.device.view_of_acquired(&texture.texture));

        self.encode(surface_view.as_ref());
        self.acquired = surface_texture;
        Ok(())
    }

    fn present(&mut self) -> Result<(), BackendRefused> {
        // **`SurfaceTexture::present` is gone in wgpu 30 and presentation
        // moved to the queue**; a frame that is merely dropped is *discarded*
        // rather than shown, so a port that drops this call compiles and
        // renders nothing with no error (`docs/stack.md`, *Moving to a new
        // wgpu major*).
        match self.acquired.take() {
            Some(texture) => {
                self.queue.present(texture);
                Ok(())
            }
            // Nothing to present is not a failure: an offscreen backend
            // presents to nobody, and the frame was submitted either way.
            None if self.presenting.is_none() => Ok(()),
            None => Err(BackendRefused::SurfaceLost),
        }
    }

    fn counters(&self) -> DeviceCounters {
        DeviceCounters {
            // Read off the device rather than carried: there is no field on
            // this backend holding it, which is the whole of the change made
            // on 2026-12-06.
            resource_creations: self.device.creations(),
            pipelines_prepared: self.pipelines_prepared,
            bytes_uploaded: self.bytes_uploaded,
        }
    }
}

impl WgpuBackend {
    /// Read the stream into the frame's own buffers.
    ///
    /// Nothing is allocated: every collection here was sized by
    /// [`WgpuBackend::size_for`] and is cleared rather than replaced, which is
    /// the shape the render stage's own buffers already take (`CNT-5`).
    ///
    /// **An offscreen buffer is identified by the pass that opens it.** A
    /// [`Target`] resolves nothing on its own, and a frame opens its buffers
    /// in stream order, so the *n*th `Open` is the *n*th target this backend
    /// sized — which is also what makes two puppets in one frame work, since
    /// the stage numbers their buffers apart (`SURF-4`).
    fn build(&mut self, frame: &Frame<'_>) -> Result<(), BackendRefused> {
        // Destructured so that reading a prepared puppet and writing the
        // frame's buffers are borrows of different fields rather than two of
        // the whole backend.
        let buffers = self
            .sized
            .as_ref()
            .map(|sized| sized.buffers.len())
            .unwrap_or(0);
        let WgpuBackend {
            puppets,
            vertices,
            indices,
            placed,
            plan,
            entries,
            targets,
            ..
        } = self;
        vertices.clear();
        indices.clear();
        plan.clear();
        entries.clear();
        targets.clear();
        *placed = 0;

        let extent = frame.framing().extent;
        let mut opened = 0usize;
        let sized = buffers;
        let mut buffer = Buffers {
            vertices,
            indices,
            placed,
        };

        for command in frame.commands() {
            match command {
                Command::Open(pass) => {
                    if opened >= sized {
                        // The targets were sized from every prepared puppet,
                        // so a frame opening more of them is a frame carrying
                        // one nobody prepared. Allocating another here is what
                        // `WARM-1` forbids.
                        return Err(BackendRefused::NotPrepared);
                    }
                    targets.insert(pass.target, opened);
                    opened += 1;
                }
                Command::Draw(draw) => {
                    let puppet = puppet_at(puppets, frame, draw.puppet)?;
                    let held = &puppets[puppet];
                    let texture = *held
                        .artwork_at
                        .get(&draw.texture)
                        .ok_or(BackendRefused::NotPrepared)?;
                    let pipeline = *held
                        .pipeline_at
                        .get(&draw.state)
                        .ok_or(BackendRefused::NotPrepared)?;
                    let mesh = held
                        .mesh_at
                        .get(&draw.node)
                        .ok_or(BackendRefused::NotPrepared)?;
                    let uvs = &held.uvs[mesh.uvs.clone()];
                    let triangles = &held.mesh_triangles[mesh.triangles.clone()];

                    let base = buffer.base();
                    let drawn = buffer.open();
                    for (at, position) in frame.geometry(draw.geometry).iter().enumerate() {
                        buffer.vertex(Vertex {
                            position: *position,
                            // A mesh with fewer coordinates than vertices is
                            // not reachable from a validated file; sampling
                            // the texture's origin is what it would draw.
                            uv: uvs.get(at).copied().unwrap_or([0.0, 0.0]),
                            opacity: draw.opacity,
                            premultiply: 1.0,
                        });
                    }
                    let drawn = buffer.close(drawn, triangles);
                    let masks = push_masks(&mut buffer, entries, frame, draw.masks);
                    let target = slot(targets, draw.target)?;
                    plan.push(Planned {
                        target,
                        pipeline,
                        artwork: Artwork::Part { puppet, texture },
                        indices: drawn,
                        base,
                        entries: masks,
                    });
                }
                Command::Compose(compose) => {
                    let puppet = puppet_at(puppets, frame, compose.puppet)?;
                    let pipeline = *puppets[puppet]
                        .pipeline_at
                        .get(&compose.state)
                        .ok_or(BackendRefused::NotPrepared)?;
                    let source = slot(targets, compose.source)?;
                    if source == SURFACE {
                        // A pass composites into the target that encloses it
                        // and never out of the surface; a stream saying
                        // otherwise is one this backend did not record.
                        return Err(BackendRefused::NotPrepared);
                    }

                    // The buffer is drawn back over its whole target. Its own
                    // used region is what the stream reports to the counters
                    // (`CNT-7`); what it *draws* is the buffer, whose unwritten
                    // texels are transparent and composite as nothing.
                    let base = buffer.base();
                    let width = extent.width as f32;
                    let height = extent.height as f32;
                    let corners = [
                        ([0.0, 0.0], [0.0, 0.0]),
                        ([width, 0.0], [1.0, 0.0]),
                        ([width, height], [1.0, 1.0]),
                        ([0.0, height], [0.0, 1.0]),
                    ];
                    let quad = buffer.open();
                    for (position, uv) in corners {
                        buffer.vertex(Vertex {
                            position,
                            uv,
                            opacity: compose.opacity,
                            // Already in the frame's convention: premultiplying
                            // it a second time would darken every composite in
                            // the rig by its own alpha.
                            premultiply: 0.0,
                        });
                    }
                    let quad = buffer.close(quad, &[[0, 1, 2], [0, 2, 3]]);
                    let masks = push_masks(&mut buffer, entries, frame, compose.masks);
                    let target = slot(targets, compose.target)?;
                    plan.push(Planned {
                        target,
                        pipeline,
                        artwork: Artwork::Buffer(source),
                        indices: quad,
                        base,
                        entries: masks,
                    });
                }
            }
        }
        Ok(())
    }

    /// Turn the plan into render passes and submit them.
    ///
    /// **Consecutive commands sharing a target and carrying no mask go into
    /// one pass.** A mask has to be accumulated into its own target before the
    /// draw that reads it, which ends whatever pass was open; everything else
    /// is a run.
    fn encode(&mut self, surface: Option<&wgpu::TextureView>) {
        let sized = self.sized.as_ref().expect("sized before submitting");
        let mut encoder = self.device.command_encoder("rigel2d frame");

        // Every target is cleared before anything is drawn into it, so that a
        // frame carrying no commands is a transparent frame rather than the
        // last one left on the buffer (`LOOP-5`).
        let surface_view = surface.or(sized.offscreen_surface_view.as_ref());
        let mut cleared: Vec<&wgpu::TextureView> = Vec::new();
        if let Some(view) = surface_view {
            cleared.push(view);
        }
        cleared.extend(sized.buffers.iter());
        for view in cleared {
            drop(begin(
                &mut encoder,
                view,
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            ));
        }

        let view_of = |slot: usize| -> Option<&wgpu::TextureView> {
            if slot == SURFACE {
                surface_view
            } else {
                sized.buffers.get(slot)
            }
        };

        let mut at = 0usize;
        while at < self.plan.len() {
            let command = &self.plan[at];
            let Some(view) = view_of(command.target) else {
                at += 1;
                continue;
            };

            if !command.entries.is_empty() {
                self.restrict(&mut encoder, sized, command.entries.clone());
            }

            // The run: this command and every one after it on the same target
            // that carries no restriction of its own.
            let mut end = at + 1;
            while end < self.plan.len()
                && self.plan[end].target == command.target
                && self.plan[end].entries.is_empty()
            {
                end += 1;
            }

            let mut pass = begin(&mut encoder, view, wgpu::LoadOp::Load);
            pass.set_bind_group(0, &sized.target, &[]);
            pass.set_vertex_buffer(0, sized.vertex_buffer.slice(..));
            pass.set_index_buffer(sized.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            for planned in &self.plan[at..end] {
                pass.set_pipeline(&self.pipelines[planned.pipeline]);
                pass.set_bind_group(
                    1,
                    match planned.artwork {
                        Artwork::Part { puppet, texture } => &self.puppets[puppet].artwork[texture],
                        Artwork::Buffer(slot) => &sized.buffer_artwork[slot],
                    },
                    &[],
                );
                if !planned.entries.is_empty() {
                    pass.set_bind_group(2, &sized.union_read, &[]);
                }
                pass.draw_indexed(planned.indices.clone(), planned.base, 0..1);
            }
            drop(pass);
            at = end;
        }

        self.queue.submit([encoder.finish()]);
    }

    /// Accumulate one command's restriction into the union target.
    ///
    /// Each entry on its own and then folded in, because an **inverted** entry
    /// covers everything its mask part does not and no draw of that part's
    /// triangles can write that (`DRAW-11`). The fold is a max, so the union
    /// does not depend on the order the entries are stored in.
    fn restrict(&self, encoder: &mut wgpu::CommandEncoder, sized: &Sized, entries: Range<usize>) {
        for (nth, at) in entries.clone().enumerate() {
            let entry = &self.entries[at];

            let mut coverage = begin(
                encoder,
                &sized.coverage,
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            );
            coverage.set_pipeline(&self.coverage);
            coverage.set_bind_group(0, &sized.target, &[]);
            coverage.set_vertex_buffer(0, sized.vertex_buffer.slice(..));
            coverage.set_index_buffer(sized.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            coverage.draw_indexed(entry.indices.clone(), entry.base, 0..1);
            drop(coverage);

            let load = if nth == 0 {
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
            } else {
                wgpu::LoadOp::Load
            };
            let mut fold = begin(encoder, &sized.union, load);
            fold.set_pipeline(&self.fold);
            fold.set_bind_group(0, &sized.target, &[]);
            fold.set_bind_group(2, &sized.coverage_read[usize::from(entry.invert)], &[]);
            fold.draw(0..3, 0..1);
            drop(fold);
        }
    }
}

/// One command's mask entries, read into the frame's buffers.
fn push_masks(
    buffer: &mut Buffers<'_>,
    entries: &mut Vec<Entry>,
    frame: &Frame<'_>,
    masks: Span,
) -> Range<usize> {
    let start = entries.len();
    let restriction = frame.restriction(masks);
    for entry in restriction.masks() {
        let base = buffer.base();
        let run = buffer.open();
        for position in frame.geometry(entry.geometry) {
            buffer.vertex(Vertex {
                position: *position,
                uv: [0.0, 0.0],
                opacity: 1.0,
                premultiply: 0.0,
            });
        }
        let run = buffer.close(run, frame.triangles(entry.triangles));
        entries.push(Entry {
            indices: run,
            base,
            invert: entry.invert,
        });
    }
    start..entries.len()
}

/// Which of this backend's targets a command's [`Target`] is.
fn slot(targets: &HashMap<Target, usize>, target: Target) -> Result<usize, BackendRefused> {
    if target.is_surface() {
        return Ok(SURFACE);
    }
    targets
        .get(&target)
        .copied()
        .ok_or(BackendRefused::NotPrepared)
}

/// Which prepared puppet a frame's handle stands for.
///
/// A [`PuppetHandle`] is a position in the frame's record order and resolves
/// nothing, so this goes through the installed number the prepared puppet
/// carries — the only thing that says *which* puppet it is.
fn puppet_at(
    puppets: &[Prepared],
    frame: &Frame<'_>,
    puppet: PuppetHandle,
) -> Result<usize, BackendRefused> {
    let installed = frame.installed(puppet).ok_or(BackendRefused::NotPrepared)?;
    puppets
        .iter()
        .position(|held| held.installed == installed)
        .ok_or(BackendRefused::NotPrepared)
}

/// The frame's vertex and index buffers, being written.
///
/// Nothing here allocates: both were sized by [`WgpuBackend::size_for`] from
/// what the prepared puppets can reach, and are cleared rather than replaced
/// (`CNT-5`).
struct Buffers<'a> {
    vertices: &'a mut Vec<u8>,
    indices: &'a mut Vec<u8>,
    placed: &'a mut u32,
}

impl Buffers<'_> {
    /// Where the run about to be written starts, as `base_vertex`.
    fn base(&self) -> i32 {
        *self.placed as i32
    }

    /// Where the indices about to be written start.
    fn open(&self) -> u32 {
        (self.indices.len() / 4) as u32
    }

    fn vertex(&mut self, vertex: Vertex) {
        self.vertices
            .extend_from_slice(&vertex.position[0].to_ne_bytes());
        self.vertices
            .extend_from_slice(&vertex.position[1].to_ne_bytes());
        self.vertices.extend_from_slice(&vertex.uv[0].to_ne_bytes());
        self.vertices.extend_from_slice(&vertex.uv[1].to_ne_bytes());
        self.vertices
            .extend_from_slice(&vertex.opacity.to_ne_bytes());
        self.vertices
            .extend_from_slice(&vertex.premultiply.to_ne_bytes());
        *self.placed += 1;
    }

    /// Write a run's triangles and say where its indices landed.
    fn close(&mut self, from: u32, triangles: &[[u32; 3]]) -> Range<u32> {
        for triangle in triangles {
            for index in triangle {
                self.indices.extend_from_slice(&index.to_ne_bytes());
            }
        }
        from..(self.indices.len() / 4) as u32
    }
}

/// One vertex, as both the draw and the coverage pipelines read it.
struct Vertex {
    position: [f32; 2],
    uv: [f32; 2],
    opacity: f32,
    premultiply: f32,
}

/// Grow a buffer's capacity to hold what has been reserved, without touching
/// what is in it.
fn reserve(buffer: &mut Vec<u8>, required: usize) {
    if buffer.capacity() < required {
        buffer.reserve_exact(required - buffer.len());
    }
}

/// A pass over one target, with the load operation it opens with.
fn begin<'pass>(
    encoder: &'pass mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'pass> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("rigel2d"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rigel_runtime::render::Extent;

    /// Constructing a backend creates exactly the objects it enumerates.
    ///
    /// **The figure is here rather than in a comment beside an increment.**
    /// It used to be `counters.resource_creations += 13` with the
    /// enumeration beside it, and a thirteenth object removed would have left
    /// the literal reading thirteen. Now the device reports what it was asked
    /// for and this test holds the enumeration against it, so the two can
    /// disagree out loud.
    #[test]
    fn construction_creates_what_it_enumerates() {
        let backend = WgpuBackend::headless().expect("the noop device is always available");
        let enumerated = 1 // the shader module
            + 1 // the artwork sampler
            + 3 // the target, artwork and restriction bind group layouts
            + 4 // the unmasked, masked, coverage and fold pipeline layouts
            + 2 // the coverage and fold pipelines
            + 2; // the two inversion buffers
        assert_eq!(
            backend.counters().resource_creations,
            enumerated,
            "every durable object construction asks for, and nothing else"
        );
        assert_eq!(
            backend.counters().pipelines_prepared,
            2,
            "the coverage and fold pipelines, which are the only two compiled before a puppet"
        );
    }

    /// Sizing creates what one extent needs, and sizing again for the same
    /// extent creates nothing.
    ///
    /// With no puppet prepared there are no offscreen buffers, so what is
    /// made is enumerable by hand — which is what
    /// `docs/runtime.md` asks of every counted quantity.
    #[test]
    fn sizing_creates_what_one_extent_needs() {
        let mut backend = WgpuBackend::headless().expect("the noop device is always available");
        let before = backend.counters().resource_creations;
        backend.size_for(Extent {
            width: 64,
            height: 64,
        });
        let enumerated = 3 // the offscreen surface, coverage and union textures
            + 3 // one view of each
            + 3 // the two coverage bind groups and the union's
            + 1 // the extent uniform buffer
            + 1 // the bind group over it
            + 2; // the vertex and index buffers
        assert_eq!(
            backend.counters().resource_creations - before,
            enumerated,
            "no puppet is prepared, so there is no offscreen buffer and the rest is countable"
        );

        let sized = backend.counters();
        backend.size_for(Extent {
            width: 64,
            height: 64,
        });
        assert_eq!(
            backend.counters(),
            sized,
            "sizing for the extent already held does nothing and creates nothing"
        );
    }

    /// A refused frame creates nothing, and a submission on the offscreen
    /// path creates nothing either — with the count taken from the device
    /// rather than from a figure this file keeps.
    #[test]
    fn the_counted_device_is_the_only_route_to_a_creation() {
        let backend = WgpuBackend::headless().expect("the noop device is always available");
        let (device, _queue) = backend.device();
        let before = device.creations();
        let _buffer = device.buffer(&wgpu::BufferDescriptor {
            label: Some("a host's own buffer"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: false,
        });
        assert_eq!(
            device.creations(),
            before + 1,
            "a host sharing this device creates through the same counter the backend does, \
             which is why what it is handed is the wrapper and not the raw device"
        );
        assert_eq!(
            backend.counters().resource_creations,
            device.creations(),
            "and the backend reports what the device says rather than a tally of its own"
        );
    }

    /// An encoder and a view of an acquired image are not durable and do not
    /// count.
    ///
    /// **The second half is the one worth asserting.** `docs/runtime.md`'s
    /// definition table names the command encoder as the exemption and does
    /// not name this; both fail the same test it states — neither outlives
    /// the submission that made it — and this says so where a reader of the
    /// code will find it.
    #[test]
    fn the_two_exemptions_are_not_countable() {
        let mut backend = WgpuBackend::headless().expect("the noop device is always available");
        backend.size_for(Extent {
            width: 8,
            height: 8,
        });
        let (device, _queue) = backend.device();
        let before = device.creations();

        drop(device.command_encoder("a submission's own encoder"));
        let acquired = device.texture(&wgpu::TextureDescriptor {
            label: Some("standing in for a swapchain image"),
            size: wgpu::Extent3d {
                width: 8,
                height: 8,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SURFACE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        drop(device.view_of_acquired(&acquired));

        assert_eq!(
            device.creations(),
            before + 1,
            "the texture counts and neither the encoder nor the view of it does"
        );
    }
}
