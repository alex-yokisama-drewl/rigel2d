//! Getting a device and a queue, with the choices `docs/stack.md` pinned —
//! and [`CountingDevice`], which is the only thing in this crate that holds a
//! device once one has been got.
//!
//! Three of the spike's findings live here and nowhere else, because this is
//! the only module that talks to wgpu's instance:
//!
//! - **The backend set is pinned on Windows.** wgpu's default selection chose
//!   Vulkan on the machine the spike ran on, which crashes with an access
//!   violation — offscreen as well as windowed, so it is not a transparency
//!   fault. DX12 and OpenGL both render correctly, so those two are what is
//!   asked for there (`docs/stack.md`, *What the transparency spike settled*).
//! - **The noop backend is the device for headless runs.** It needs
//!   `Backends::NOOP` **and** [`wgpu::NoopBackendOptions`] enabled; neither
//!   alone is enough, because wgpu will not hand out a device that executes
//!   nothing unless it is asked twice. It executes no render or compute passes
//!   and its textures store no texels, which is *why* counting was designed to
//!   happen above the backend (`docs/runtime.md`, *What the stack settled*).
//!   What it gives is the load path and the resource-creation counter running
//!   real code with no GPU.
//! - **Nothing here is `async`.** wgpu's adapter and device futures are ready
//!   on the first poll on every native backend, which is the same assumption
//!   [`wgpu::Device::noop`] makes in wgpu's own source. Polling once rather
//!   than taking a dependency on an executor keeps the locked graph as small
//!   as the gate over it wants it (`scripts/locked-graph.sh`).
//!
//! # Why the device is wrapped
//!
//! `resource_creations` is what [I5](../../../docs/invariants.md) is asserted
//! on, and a committed baseline is about to rest on it. Until 2026-12-06 the
//! backend kept that figure by hand — a literal added beside each creation
//! site — so a creation added later without its increment was invisible to
//! the counter that exists to see it.
//!
//! [`CountingDevice`] removes the opportunity rather than adding a reviewer's
//! note about it. It owns the [`wgpu::Device`], keeps it private, and offers
//! the creation calls this backend makes; each counts as it creates, through
//! the one function [`CountingDevice::durable`]. Nothing else in the crate
//! holds a device, so an uncounted creation is not merely unobserved — it has
//! nowhere to be written. `scripts/every-creation-is-counted.sh` is the gate
//! that says it stays that way.

use core::future::Future;
use core::pin::pin;
use core::sync::atomic::{AtomicU64, Ordering};
use core::task::{Context, Poll, Waker};

use rigel_runtime::render::BackendRefused;

/// The backends this project asks wgpu for.
///
/// **Pinned, never `Backends::all()` and never the default.** The one platform
/// difference in this crate is here, in one expression, rather than spread
/// through the draw path — `CONV-4` binds the *convention a frame is produced
/// in*, which is identical everywhere, and says nothing about which driver
/// carries it.
pub fn pinned() -> wgpu::Backends {
    #[cfg(windows)]
    {
        // Vulkan is deliberately absent: it crashed on the machine measured,
        // offscreen as well as windowed. Both of these rendered correctly.
        wgpu::Backends::DX12 | wgpu::Backends::GL
    }
    #[cfg(not(windows))]
    {
        wgpu::Backends::PRIMARY | wgpu::Backends::GL
    }
}

/// An instance over the pinned backends, for a host that has a window to make
/// a surface from.
///
/// Public because the surface belongs to the application and not to the
/// runtime (`docs/runtime.md`, *The render surface boundary*): whoever owns
/// the window calls [`wgpu::Instance::create_surface`] on this and hands the
/// result back.
pub fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: pinned(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

/// An instance over the noop backend alone.
///
/// Both halves are required and the second is the one that is easy to miss:
/// `Backends::NOOP` says which backend may be chosen, and
/// [`wgpu::NoopBackendOptions::enabled`] says that it may be used at all.
pub fn noop_instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::NOOP,
        backend_options: wgpu::BackendOptions {
            noop: wgpu::NoopBackendOptions::enabled(),
            ..Default::default()
        },
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

/// A device and a queue from an instance, optionally compatible with a
/// surface.
///
/// Refuses rather than panics: a machine with no adapter wgpu will accept is
/// an ordinary thing for a beginner on weak hardware to have, and it is the
/// application's to report — nothing about it reaches the render surface
/// ([I2](../../../docs/invariants.md)).
pub fn acquire(
    instance: &wgpu::Instance,
    compatible: Option<&wgpu::Surface<'_>>,
) -> Result<(CountingDevice, wgpu::Queue), BackendRefused> {
    let adapter = ready(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        force_fallback_adapter: false,
        compatible_surface: compatible,
        ..Default::default()
    }))
    .ok_or(BackendRefused::NoDevice)?
    .map_err(|_| BackendRefused::NoDevice)?;

    let (device, queue) = ready(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("rigel2d"),
        // **Nothing optional.** A puppet is traded between strangers and runs
        // on a beginner's laptop; a feature asked for here is a machine the
        // toolkit refuses to start on.
        required_features: wgpu::Features::empty(),
        // **The floor is the downlevel set; the ceiling is what this adapter
        // actually offers.** wgpu reports back the limits that were *asked
        // for*, not the adapter's, so asking for the downlevel defaults and
        // nothing more pinned `max_texture_dimension_2d` at 2048 — and that
        // number is used for two things, both of which then broke on ordinary
        // files and ordinary windows. A surface wider than 2048 was clamped
        // and then refused on every frame, so a 2560×1440 or 4K window
        // rendered nothing at all; and a 4096-square artwork, which this
        // project's own format admits to 16384, became one transparent texel
        // on every machine, silently.
        //
        // Taking the adapter's own limits keeps the floor — an adapter cannot
        // offer less than it supports — while letting a machine that can do
        // more actually do it. Nothing optional is requested either way: a
        // *feature* asked for here is a machine the toolkit refuses to start
        // on, and that is what the paragraph above is about.
        required_limits: adapter.limits(),
        ..Default::default()
    }))
    .ok_or(BackendRefused::NoDevice)?
    .map_err(|_| BackendRefused::NoDevice)?;

    Ok((CountingDevice::of(device), queue))
}

/// The value of a future that is ready on its first poll, or `None`.
///
/// wgpu's own [`wgpu::Device::noop`] does exactly this and calls the
/// alternative unreachable. Here a future that is not ready is a refusal
/// rather than a panic, because the one thing a render path must not do is
/// take the process down ([I2](../../../docs/invariants.md)).
fn ready<F: Future>(future: F) -> Option<F::Output> {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => Some(value),
        Poll::Pending => None,
    }
}

/// A [`wgpu::Device`] that counts every durable object it is asked for.
///
/// **The only route to a creation in this crate.** The device inside is
/// private and no method hands out a borrow of it, so a creation call written
/// anywhere else has nothing to write it on — which is what makes an
/// uncounted creation unconstructible rather than merely unreviewed
/// (`docs/testing.md`, *Deterministic first*).
///
/// # What is counted, and what is not
///
/// `docs/runtime.md`'s counter definition table owns the test and this type
/// applies it rather than restating a second one: **does the object outlive
/// the submission that used it.** A texture, a view, a buffer, a sampler, a
/// bind group, a layout, a shader module and a pipeline all do, and are
/// counted. Two objects do not, and each is a method of its own carrying the
/// reason:
///
/// | Not counted | Why |
/// |---|---|
/// | [`CountingDevice::command_encoder`] | wgpu requires one per submission and no design avoids it, so a counter including it would make zero unreachable and the invariant unassertable. The table names this one |
/// | [`CountingDevice::view_of_acquired`] | The view of a swapchain image a frame has just acquired. It is dropped at the end of the submission that made it, so it fails the same test the encoder fails. **The table does not name it** — see `docs/wip/s6-counter-gate.md` |
///
/// # Counting is a shared-reference operation
///
/// An [`AtomicU64`] rather than a `Cell`, because every creation method takes
/// `&self` — a backend creating a bind group while holding a borrow of its
/// own layouts is the ordinary case — and because the wrapper must stay
/// `Sync`, as the [`wgpu::Device`] it replaces is.
pub struct CountingDevice {
    /// **Private, and borrowed out by nothing.** This field is the whole of
    /// the guarantee.
    device: wgpu::Device,
    creations: AtomicU64,
}

/// The creation calls this backend makes, each counted as it creates.
///
/// **A declaration rather than a body**, so that adding one is adding a line
/// to the invocation below and the increment arrives with it. A method whose
/// body somebody wrote is a method somebody can write without the increment.
///
/// **Each method is named for what it makes and not `create_…`**, which is
/// deliberate: it leaves `create_` meaning *a raw wgpu creation call* and
/// nothing else, anywhere in this crate's source. That is what lets
/// `scripts/every-creation-is-counted.sh` be an absolute rule — the token
/// appears in this file and nowhere else — instead of a rule about who the
/// receiver was, which a grep cannot settle.
macro_rules! counted {
    ( $( $made:ident = $call:ident ( $descriptor:ty ) -> $object:ty ; )* ) => {
        impl CountingDevice {
            $(
                #[doc = concat!(
                    "[`wgpu::Device::", stringify!($call), "`], counted."
                )]
                pub fn $made(&self, descriptor: $descriptor) -> $object {
                    self.durable(self.device.$call(descriptor))
                }
            )*
        }
    };
}

counted! {
    shader_module = create_shader_module(wgpu::ShaderModuleDescriptor<'_>) -> wgpu::ShaderModule;
    sampler = create_sampler(&wgpu::SamplerDescriptor<'_>) -> wgpu::Sampler;
    bind_group_layout =
        create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor<'_>) -> wgpu::BindGroupLayout;
    pipeline_layout =
        create_pipeline_layout(&wgpu::PipelineLayoutDescriptor<'_>) -> wgpu::PipelineLayout;
    render_pipeline =
        create_render_pipeline(&wgpu::RenderPipelineDescriptor<'_>) -> wgpu::RenderPipeline;
    buffer = create_buffer(&wgpu::BufferDescriptor<'_>) -> wgpu::Buffer;
    texture = create_texture(&wgpu::TextureDescriptor<'_>) -> wgpu::Texture;
    bind_group = create_bind_group(&wgpu::BindGroupDescriptor<'_>) -> wgpu::BindGroup;
}

impl CountingDevice {
    fn of(device: wgpu::Device) -> CountingDevice {
        CountingDevice {
            device,
            creations: AtomicU64::new(0),
        }
    }

    /// **The one place the count rises.** Every counted method is
    /// `self.durable(..)` around one wgpu call, on one line, which is the
    /// shape the gate reads.
    fn durable<T>(&self, made: T) -> T {
        self.creations.fetch_add(1, Ordering::Relaxed);
        made
    }

    /// How many durable objects this device has been asked for.
    ///
    /// What `resource_creations` reports. Cumulative since the device was
    /// acquired, and never reset — a counter read either side of a frame is
    /// how the invariant is asserted.
    pub fn creations(&self) -> u64 {
        self.creations.load(Ordering::Relaxed)
    }

    /// A view of one of this device's textures, counted.
    ///
    /// Hand-written rather than generated because the call is on the
    /// [`wgpu::Texture`] and not on the device — which is exactly why it has
    /// to be here. A texture handed back to a caller that viewed it for
    /// itself would be an uncounted creation with no device in front of it,
    /// and that is the one hole a wrapper over the device does not close on
    /// its own.
    pub fn view(&self, texture: &wgpu::Texture) -> wgpu::TextureView {
        self.durable(texture.create_view(&Default::default()))
    }

    /// A view of a swapchain image a frame has just acquired. **Not counted.**
    ///
    /// Not durable, by the test `docs/runtime.md` states: it is made inside a
    /// submission and dropped at the end of it, exactly as the command
    /// encoder beside it is. It is a separate method from
    /// [`CountingDevice::view`] so that the exemption is a call a
    /// reader can find rather than a silence.
    ///
    /// **The acquired texture cannot be created here**, which is the other
    /// half: it arrives from the surface, so this is a view of something this
    /// device never allocated.
    pub fn view_of_acquired(&self, texture: &wgpu::Texture) -> wgpu::TextureView {
        // not durable: dropped with the submission that made it.
        texture.create_view(&Default::default())
    }

    /// An encoder for one submission. **Not counted**, and the one exemption
    /// `docs/runtime.md`'s definition table names: wgpu requires one per
    /// submission and no design avoids it.
    // not durable
    pub fn command_encoder(&self, label: &str) -> wgpu::CommandEncoder {
        let descriptor = wgpu::CommandEncoderDescriptor { label: Some(label) };
        // not durable: finished and submitted within one submission.
        self.device.create_command_encoder(&descriptor)
    }

    /// What this device will actually hold, which is the adapter's own
    /// limits — see `acquire` for why that is not the downlevel floor.
    pub fn limits(&self) -> wgpu::Limits {
        self.device.limits()
    }

    /// Configure a surface on this device.
    ///
    /// Here because [`wgpu::Surface::configure`] takes the device, and the
    /// device does not leave this type. Configuring a surface allocates its
    /// images, which belong to the surface rather than to the device and are
    /// not objects this device was asked for.
    pub fn configure(&self, surface: &wgpu::Surface<'_>, config: &wgpu::SurfaceConfiguration) {
        surface.configure(&self.device, config);
    }

    /// Wait on submitted work, for a host reading a target back.
    ///
    /// Not a creation and not a frame-loop call: a capture route maps a
    /// buffer and has to wait for the copy.
    pub fn poll(&self, poll_type: wgpu::PollType) -> Result<wgpu::PollStatus, wgpu::PollError> {
        self.device.poll(poll_type)
    }
}
