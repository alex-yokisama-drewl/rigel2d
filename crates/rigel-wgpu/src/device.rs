//! Getting a device and a queue, with the choices `docs/stack.md` pinned.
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

use core::future::Future;
use core::pin::pin;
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
) -> Result<(wgpu::Device, wgpu::Queue), BackendRefused> {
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

    Ok((device, queue))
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
