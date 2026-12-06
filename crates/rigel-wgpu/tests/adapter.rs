//! What only a real adapter can say, on a machine that has one.
//!
//! **Read what this does and does not claim before trusting it.** Everything
//! in `frames.rs` runs on wgpu's noop device, which runs wgpu-core's whole
//! validation layer — descriptors, bind group compatibility, buffer sizes —
//! and then executes nothing. So what is unasserted there is not *whether the
//! calls are well formed* but whether a driver turns them into texels.
//!
//! This file closes the half it can: on a host with an adapter, a frame is
//! submitted and the target is read back, and the assertions are about
//! **coverage** rather than about colour. Colour is a person's, at the
//! viewer's gate, because this project asserts on structure and never on
//! pixels (`docs/testing.md`).
//!
//! **On a host with no adapter it asserts nothing, and says so out loud.**
//! That is the shape a hosted runner needs — hosted CI has no GPU, which is
//! the whole reason the counters are read off the command stream — and it is
//! the reason this file is separate from `frames.rs` rather than mixed into
//! it: one file is unconditional and one is not, and a reader should not have
//! to work out which assertions ran.

use rigel_runtime::render::{
    Backend, Extent, Framing, PreparedPuppet, RenderStage, SurfaceTransform,
};
use rigel_runtime::{Runtime, Timestep};
use rigel_wgpu::WgpuBackend;

mod support;

const SIDE: u32 = 64;
const EXTENT: Extent = Extent {
    width: SIDE,
    height: SIDE,
};

/// A framing that puts a fixture's unit-ish geometry inside the target: the
/// fixtures are authored around the origin, so this scales and centres.
fn framing() -> Framing {
    Framing {
        to_surface: SurfaceTransform {
            linear: [[16.0, 0.0], [0.0, 16.0]],
            translation: [SIDE as f32 / 2.0, SIDE as f32 / 2.0],
        },
        extent: EXTENT,
    }
}

/// A frame of one fixture, drawn and read back: how many texels carry any
/// alpha at all, and the largest alpha among them.
fn drawn(backend: &mut WgpuBackend, name: &str) -> (usize, u8) {
    let mut runtime = Runtime::install(support::puppet(name));
    let prepared = PreparedPuppet::of(&runtime);
    let mut stage = RenderStage::new();
    stage.reserve_for(&prepared);
    backend
        .prepare(&prepared, runtime.puppet())
        .unwrap_or_else(|refused| panic!("{name} does not prepare: {refused:?}"));
    backend.size_for(EXTENT);
    runtime.advance(Timestep::seconds(1.0 / 60.0).expect("a sixtieth of a second"));

    {
        let mut recorder = stage.begin_frame(framing()).expect("a finite framing");
        recorder.record(&prepared, runtime.pose().posed_tree());
    }
    backend
        .submit(&stage.frame())
        .unwrap_or_else(|refused| panic!("{name} does not submit: {refused:?}"));
    backend
        .present()
        .unwrap_or_else(|refused| panic!("{name} does not present: {refused:?}"));

    let texels = read_back(backend);
    let covered = texels.chunks_exact(4).filter(|texel| texel[3] != 0).count();
    let strongest = texels
        .chunks_exact(4)
        .map(|texel| texel[3])
        .max()
        .unwrap_or(0);
    (covered, strongest)
}

/// The offscreen target, copied to the host.
///
/// `bytes_per_row` is padded to 256 because that is what
/// `copy_texture_to_buffer` requires, which at four bytes a texel makes 64 the
/// convenient side here.
///
/// **The staging buffer is created through the counted device**, which is all
/// a host gets since 2026-12-06 — there is no raw [`wgpu::Device`] to be had
/// from a backend. So this read-back raises `resource_creations` by one, like
/// any other durable object, and a counter assertion either side of a frame
/// must not straddle a call to it. Nothing in this file reads the counters;
/// `frames.rs` does, and it never reads a target back.
fn read_back(backend: &WgpuBackend) -> Vec<u8> {
    let (device, queue) = backend.device();
    let texture = backend
        .offscreen_target()
        .expect("an offscreen backend has a target")
        .clone();
    let buffer = device.buffer(&wgpu::BufferDescriptor {
        label: Some("read back"),
        size: u64::from(SIDE * SIDE * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.command_encoder("read back");
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIDE * 4),
                rows_per_image: Some(SIDE),
            },
        },
        wgpu::Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the copy completes");
    let read = buffer
        .slice(..)
        .get_mapped_range()
        .expect("mapped")
        .to_vec();
    buffer.unmap();
    read
}

/// A frame reaches texels, and a restriction restricts.
///
/// **The inverted pair is the assertion that is worth something.** A mask that
/// admits everything and a backend with no masking at all look identical, so
/// what is asserted is that `masked` and `masked:inverted` — the same geometry
/// with one flag changed — do not agree, and that each is at one end of the
/// range. A build that ignored the restriction would draw both the same
/// (`DRAW-11`).
#[test]
fn a_real_adapter_draws_and_restricts() {
    let Ok(mut backend) = WgpuBackend::offscreen() else {
        println!(
            "no adapter on this host: this file asserted nothing. Every structural claim is \
             in frames.rs, which runs on the noop device."
        );
        return;
    };

    let (covered, strongest) = drawn(&mut backend, "one-part");
    assert!(
        covered > 0 && strongest > 0,
        "one part over the whole target reaches texels; nothing drawn is the failure this \
         catches and the noop device cannot"
    );

    let (restricted, _) = drawn(&mut backend, "masked");
    let (inverted, inverted_alpha) = drawn(&mut backend, "masked:inverted");
    assert_ne!(
        restricted, inverted,
        "inverting an entry inverts what it admits; a build ignoring the restriction draws \
         both the same"
    );
    assert_eq!(
        (inverted, inverted_alpha),
        (0, 0),
        "the fixture's mask covers the masked part, so inverting it admits nothing"
    );
    assert!(
        restricted > 0,
        "and not inverting it admits the part, so the pair is not two ways of drawing nothing"
    );

    // A composite that is not flattened goes through an offscreen target and
    // is composed back; a build that lost the composition draws nothing here.
    let (grouped, _) = drawn(&mut backend, "grouped");
    assert!(
        grouped > 0,
        "an offscreen pass is opened, drawn into and composed back"
    );
}
