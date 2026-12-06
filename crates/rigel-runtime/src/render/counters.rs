//! The counters the render stage owes, and where each is read from.
//!
//! **The counters are the requirement.** There is no reference machine for
//! routine testing, so wall-clock figures are targets nothing checks day to day
//! and the per-frame counters carry the whole of the frame budget
//! (`docs/requirements/platform.md`, *How this is verified*;
//! `docs/runtime.md`, *Counters are the requirement*). A counter wired to the
//! wrong quantity gates nothing and nothing else in the project would catch it,
//! which is what `CNT-3` exists for.
//!
//! **The ceilings are not here.** The committed baseline file, the CI gate over
//! it and the soak run are S6's (`docs/wip/plan.md`); this subsystem produces
//! the quantities, commits no ceiling and fails no build on one.
//!
//! # The per-frame quantities, and which of these structs carries each
//!
//! `docs/requirements/platform.md` names the counted set. It splits three ways
//! by where the number can honestly come from, and the split is the reason
//! there is more than one struct here:
//!
//! | Quantity | Read from |
//! |---|---|
//! | Draw calls, state changes, offscreen passes, estimated shaded pixels | The command stream — [`FrameCounters`], no device |
//! | GPU resource creations, bytes uploaded | The backend — [`DeviceCounters`] |
//! | Name resolutions, vertices deformed, binding evaluations | The evaluation pass — [`crate::Counters`] |
//! | Heap allocations | The **binary's** counting global allocator, not the library — see below |
//!
//! **Heap allocations are deliberately absent from every struct here.** A
//! `#[global_allocator]` is a property of a binary, and `rigel-runtime` does not
//! know one exists and must not: a library that depended on one would impose it
//! on both applications. `CNT-5` counts with the allocator the test binary
//! registers, which is how `rigel-format`'s suite and `rigel-runtime`'s already
//! count. This is a note rather than a gap — the quantity is counted exactly,
//! just not by this crate.

/// The per-frame quantities read from a [`Frame`](super::Frame), with no
/// graphics device present.
///
/// **Reading, not instrumenting.** There is no counting mode to turn on: the
/// stream is the same stream whether anything counts it, so `CNT-2`'s *advance
/// with counting enabled and disabled and assert the emitted frame is
/// identical* holds by construction, and *exact, repeatable* follows from the
/// stream being plain data rather than a sample or a timing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FrameCounters {
    /// How many [`Draw`](super::Draw) commands the frame carries.
    ///
    /// A function of the puppet and not of the pose: nothing is culled, so
    /// driving every parameter to both ends of its range leaves this unchanged
    /// (`DRAW-15`).
    pub draw_calls: u64,
    /// Taking the frame's draws in stream order, each of the **pipeline**, the
    /// **bound texture** and the **render target** that differs from the
    /// preceding draw's; the first draw of a frame counts all three.
    ///
    /// A run of draws sharing a pipeline and a texture therefore costs nothing,
    /// and interleaving two textures costs one per draw — which is what makes
    /// *one bind per distinct texture* a measurable claim rather than a hope
    /// (`docs/runtime.md`, *Counters are the requirement*; `CNT-3`). On
    /// `one-part`: one draw, **three** state changes (`CNT-7`).
    pub state_changes: u64,
    /// How many offscreen passes the frame carries.
    ///
    /// An offscreen pass is a draw targeting something other than its enclosing
    /// target, so this follows from the stream rather than from what the
    /// *file* contains — a build that renders a composite straight to the
    /// surface must not report the pass it never performed (`CNT-3`).
    ///
    /// Zero on `one-part`, whose root composite can reach nothing and is
    /// flattened at install (`DRAW-16`, `CNT-7`).
    pub offscreen_passes: u64,
    /// Summed over the frame's draws, the area in target pixels of each draw's
    /// bounding box after the placing transform — **plus the area of an
    /// offscreen target's used region, once, when that pass is composited
    /// back**.
    ///
    /// An estimate and it says so: an exact per-triangle area would cost more
    /// to compute than the draw it describes, and the figure's job is to move
    /// with the work rather than to be true. It moves with drawn **area** and
    /// not with vertex count, which is what `CNT-3` asserts it against.
    pub estimated_shaded_pixels: u64,
}

impl FrameCounters {
    /// Read a frame's stream.
    ///
    /// Every quantity is reported for every frame, including a frame carrying
    /// no commands: `CNT-1`'s *none is absent, and none reads zero merely
    /// because nothing was submitted* is the difference between a counter that
    /// gates and one that holds forever because hosted CI has no GPU.
    pub fn of(frame: &super::Frame<'_>) -> FrameCounters {
        use super::Command;

        let mut counters = FrameCounters::default();
        let mut shaded = 0.0f64;
        // What the preceding **draw** bound. A composition back is a draw, so
        // it joins this run rather than sitting outside it
        // (`docs/runtime.md`, *Counters are the requirement*).
        let mut previous: Option<Bound> = None;

        for command in frame.commands() {
            let bound = match command {
                Command::Open(_) => {
                    counters.offscreen_passes += 1;
                    continue;
                }
                Command::Draw(draw) => {
                    shaded += f64::from(draw.bounds.area());
                    Bound {
                        pipeline: (draw.puppet, draw.state.0 as u64),
                        // A part's texture, tagged apart from a pass's target
                        // so that the two can never be read as the same bind.
                        texture: (0, draw.puppet, draw.texture.0 as u64),
                        target: draw.target,
                    }
                }
                Command::Compose(compose) => {
                    shaded += f64::from(compose.bounds.area());
                    Bound {
                        pipeline: (compose.puppet, compose.state.0 as u64),
                        // What a composition binds is the buffer it reads.
                        texture: (1, compose.puppet, u64::from(compose.source.0)),
                        target: compose.target,
                    }
                }
            };

            counters.draw_calls += 1;
            counters.state_changes += match previous {
                // The first draw of a frame counts all three.
                None => 3,
                Some(before) => {
                    u64::from(bound.pipeline != before.pipeline)
                        + u64::from(bound.texture != before.texture)
                        + u64::from(bound.target != before.target)
                }
            };
            previous = Some(bound);
        }

        counters.estimated_shaded_pixels = shaded as u64;
        counters
    }
}

/// What one draw of a frame binds, for the state-change count.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Bound {
    pipeline: (super::PuppetHandle, u64),
    texture: (u8, super::PuppetHandle, u64),
    target: super::Target,
}

/// What the backend has done since it was made.
///
/// Cumulative, and read either side of a frame, which is the shape
/// [`crate::Counters`] already takes: what is asserted is the **difference**
/// across [`Backend::submit`](super::backend::Backend::submit), and for the
/// first field that difference must be zero from the first presented frame
/// onward.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DeviceCounters {
    /// How many **durable** GPU resources have been created: a texture, a
    /// buffer, a sampler, a bind group, a pipeline, an offscreen target.
    ///
    /// **`docs/runtime.md`'s definition table owns what this counts**, and this
    /// comment defers to it rather than restating a second test. The test there
    /// is whether the object outlives the submission that used it. A command
    /// encoder and its command buffer therefore are **not** counted — a backend
    /// must make one per submission and no design avoids it, so a counter
    /// including them would make zero unreachable and the invariant
    /// unassertable. This comment used to say *every object the device
    /// allocates* and to name render passes and framebuffers, which that test
    /// excludes; where lazily-created passes show instead is
    /// [`Self::pipelines_prepared`].
    ///
    /// **Zero from the first presented frame onward**, which is
    /// [I5](../../../../docs/invariants.md) as stated and `WARM-1` as
    /// asserted — on the offscreen path. See `docs/concerns/performance.md`
    /// for what that leaves unasserted on the presenting one.
    pub resource_creations: u64,
    /// How many render states have been prepared: pipelines compiled, and the
    /// attachment-and-load-op configurations begun.
    ///
    /// Rises during load, by one per member of the puppet's prepared set, and
    /// is **zero from the first presented frame onward**. `WARM-2` asserts the
    /// rise happens after the load and **before** the first frame is presented,
    /// which is the one thing no frame-by-frame assertion can see.
    pub pipelines_prepared: u64,
    /// How many bytes of texture payload have reached the device.
    ///
    /// Parts sharing one texture leave this unchanged, and a texture nothing
    /// draws is never uploaded at all
    /// (`docs/concerns/performance.md`, *Memory and loading*). Per frame it
    /// moves with texture content changing and **not** with frame number, and
    /// not at all with opacity (`CNT-3`).
    pub bytes_uploaded: u64,
}

/// What recording frames has cost the stage, beyond what the stream shows.
///
/// Cumulative since the stage was made, read either side of a frame as
/// [`crate::Counters`] is. These are not budget quantities with ceilings: they
/// are the enforcement of *nothing in the frame loop resolves by name or scans
/// linearly* (`docs/concerns/performance.md`, *The frame loop*), and the
/// assertion is an **equality between two fixtures** rather than a number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct StageCounters {
    /// Iterations spent finding each drawn part's texture and its prepared
    /// render state.
    ///
    /// `LOOP-2` asserts this is **equal** between `textures-many` and
    /// `textures-few` — equal parts, equal meshes, different distinct-texture
    /// counts. Iterations and not evaluations, which is the distinction a
    /// per-frame-work assertion alone does not make: a build that scans the
    /// texture list or the prepared set per part is free on a fixture and
    /// linear in the rig.
    pub lookup_iterations: u64,
    /// Iterations spent finding the masks restricting a node.
    ///
    /// Apart from [`Self::lookup_iterations`] because `LOOP-3` is a separate
    /// claim over a separate pair of fixtures — `masked` against a variant with
    /// many more parts and the same single masked part — and one number would
    /// hide which of them moved. A mask reference is resolved at install, so
    /// what remains per frame is a lookup and must not become a search.
    pub mask_lookup_iterations: u64,
}
