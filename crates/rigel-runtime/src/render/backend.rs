//! The backend boundary: what submits a recorded frame to a device.
//!
//! **Deliberately narrow, and the narrowness is what makes CI possible.** The
//! command stream above the backend is the only place draw calls, offscreen
//! passes and shaded pixels can come from — wgpu's noop backend executes no
//! render or compute passes and its textures store no texels, so counting
//! *through* a graphics API was ruled out before this subsystem opened
//! (`docs/runtime.md`, *What the stack settled*). Everything a counter needs is
//! therefore reachable with no implementation of this trait in the process at
//! all; what an implementation adds is pixels.
//!
//! `rigel-runtime` names no graphics library here. The wgpu implementation is
//! `rigel-wgpu`, kept out of this crate by
//! `scripts/no-backend-in-the-runtime.sh`, and the noop device is what it uses
//! headlessly, so the load path and the resource-creation counter exercise real
//! code without a GPU.
//!
//! # What a backend is not given
//!
//! A frame, a prepared puppet, and nothing else. There is no entry point by
//! which anything that is not loaded puppet content could reach the surface,
//! which is this module's share of
//! [I2](../../../../docs/invariants.md) being structural rather than observed
//! (`SURF-2`).

use rigel_format::Puppet;

use super::counters::DeviceCounters;
use super::surface::{SurfaceRefused, SurfaceRequirements};
use super::{Frame, PreparedPuppet};

/// What submits a frame's command stream to a device.
///
/// Implemented once for wgpu, and implementable by a test that wants to observe
/// what a submission was handed. It is public for that second reason as much as
/// the first: `WARM-1` and `CNT-1` are assertions about what a submission does,
/// and a trait only this crate could implement would make them assertions about
/// this crate's own stub.
pub trait Backend {
    /// Accept the surface the host offered, or refuse it.
    ///
    /// A refusal and never a fallback (`CONV-5`): an sRGB surface applies the
    /// transfer function a second time over a frame already produced in linear
    /// light, and a build that accepted one and compensated would be a second
    /// colour convention — which is what `docs/runtime.md`'s *The frame has one
    /// convention* forbids.
    fn configure(&mut self, offered: &SurfaceRequirements) -> Result<(), SurfaceRefused>;

    /// Create every GPU resource one installed puppet can need, and prepare
    /// every render state it can reach.
    ///
    /// **All of it, before the first frame is presented** — textures uploaded,
    /// pipelines compiled, and every attachment-and-load-op configuration in
    /// [`PreparedPuppet::prepared`] begun
    /// ([I5](../../../../docs/invariants.md), `WARM-1`, `WARM-2`).
    ///
    /// Called on the loading path and **never on the frame thread of a puppet
    /// already being displayed** (`WARM-4`): a hostile file must not be able to
    /// stall the render loop while it is being refused, and loading a large
    /// puppet from a stranger must not be a visible stall on stream.
    /// The [`Puppet`] is the second argument because the payload bytes an
    /// upload reads live in the loaded file and nowhere else; everything else a
    /// backend needs is on the [`PreparedPuppet`]. It is still only loaded
    /// puppet content, which is the whole of what this boundary admits.
    fn prepare(&mut self, prepared: &PreparedPuppet, puppet: &Puppet)
    -> Result<(), BackendRefused>;

    /// Release what [`Backend::prepare`] created for one puppet.
    ///
    /// Called after a replace has swapped, never before: the new puppet is
    /// complete and prepared before anything of the old one is released, and
    /// the peak of two puppets resident is accepted and is the price of
    /// [I4](../../../../docs/invariants.md) (`WARM-5`,
    /// `docs/runtime.md`, *Loading never disturbs what is already there*).
    fn release(&mut self, prepared: &PreparedPuppet);

    /// Submit one recorded frame.
    ///
    /// Creates nothing: every resource and every render state the frame can
    /// reach already exists, so the difference in
    /// [`DeviceCounters::resource_creations`] across this call is zero from the
    /// first presented frame onward.
    fn submit(&mut self, frame: &Frame<'_>) -> Result<(), BackendRefused>;

    /// Present what was submitted.
    ///
    /// Separate from [`Backend::submit`] because a frame that is merely dropped
    /// is *discarded* rather than shown, and the call that shows it moved in
    /// wgpu 30 — the failure `docs/stack.md` records as the one that fails
    /// silently.
    fn present(&mut self) -> Result<(), BackendRefused>;

    /// What this backend has created, prepared and uploaded since it was made.
    fn counters(&self) -> DeviceCounters;
}

/// Why a backend could not do what it was asked.
///
/// Carries no message built from file content and no path: what reaches a
/// person about a bad puppet is the loader's refusal
/// (`docs/requirements/puppet.md`), and whatever this says, **nothing about it
/// reaches the render surface** ([I2](../../../../docs/invariants.md),
/// `SURF-1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BackendRefused {
    /// The device was lost, or was never acquired.
    NoDevice,
    /// A resource could not be created — out of device memory, or past a device
    /// limit.
    OutOfResources,
    /// A frame was submitted for a puppet this backend was never asked to
    /// prepare.
    NotPrepared,
    /// The surface could not be acquired for presentation this frame.
    SurfaceLost,
}
