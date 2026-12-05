# Feature: the render stage — command stream and backend

**Branch:** `feature/s5-render-stage`
**Phase subsystem:** S5 in [plan.md](plan.md)

Evaluation output becomes an explicit command stream that can be counted with no GPU present, a
wgpu backend submits it, and every render configuration the loaded puppet can reach is prepared
before the first presented frame. Done means the criteria in
[platform-acceptance.md](../requirements/platform-acceptance.md) pass, GPU resource creations are
zero from the first presented frame onward on `reference` and `stress`, and a throwaway viewer
draws a loaded puppet in a window.

> This file lives only on its branch and is deleted in the last commit before merge. It exists
> so a session that has never seen this work can pick it up from this file alone — and so an
> implementer with no other context can be briefed from it. Strip anything that stops serving
> either. Git holds the history.

## Status

**Current task:** 5 — the command stream, and the counters read from it
**Blocked on:** nothing.

---

## Assignment

### Goal

Turn a posed tree into an explicit, countable command stream, submit it through wgpu, and prepare
every render state the puppet can reach at load rather than in the frame loop.

### Out of scope

- **Live's real output route** — the bare alpha-carrying winit surface Live will present, and the
  OBS plugin. The viewer in the last task is scaffolding that Studio and Live delete.
- **Studio's viewport, its gizmos, and any egui.** No UI toolkit enters the draw path.
- **The counter baseline file and the CI gate over it**, and **the soak run**. Both are S6. This
  subsystem produces the counters; it commits no ceilings and fails no build on them.
- **The compositor conversion**, which is Studio's.
- **macOS**, unreachable since S0.

### Doc set

The implementer reads these and no others:

- `CLAUDE.md`, `docs/vocabulary.md`, `docs/invariants.md` — **[I2](../invariants.md) and
  [I5](../invariants.md) are this subsystem's own**
- `docs/evaluation.md` — *7. Render*, what the posed tree carries, *5–6* for the matrix and axis
  conventions the renderer must not guess, *What the frame loop may not do*
- `docs/runtime.md` — *Counters are the requirement*, *Textures reach the GPU however the counters
  say*, *The render surface boundary*, *The frame has one convention*, *What the stack settled*
- `docs/stack.md` — the S0 spike's pinned findings. **Read before touching wgpu**: the surface
  format, the Windows backend pin, and the presentation call that moved
- `docs/requirements/platform.md` — *How this is verified*
- `docs/requirements/platform-acceptance.md` — the criteria, written design-blind before any of
  this existed
- `docs/concerns/performance.md` — *The frame loop*, and the resource-creation entry
- `docs/concerns/security.md` — what is and is not guarded in the pose

### Acceptance criteria

[platform-acceptance.md](../requirements/platform-acceptance.md) — `DRAW-`, `CNT-`, `WARM-`,
`LOOP-`, `SURF-`, `CONV-`. Written design-blind and **not** the implementer's to edit.

### Concern criteria

From [concerns/performance.md](../concerns/performance.md): resource creations and pipeline
preparation zero from the first presented frame onward, for every blend, mask and composite
combination the puppet uses; the frame loop allocating nothing; nothing resolving by name or
scanning; every per-frame loop over the playing set; parts sharing one texture leaving upload
count unchanged; a texture nothing draws neither decoded nor uploaded.

From [concerns/security.md](../concerns/security.md): a hostile fixture loaded while a good puppet
renders leaves the emitted frame unchanged ([I4](../invariants.md)); and **only the accumulated
transform and the evaluated vertices are safe to place geometry with** — a node's composed
transform and its raw deformation offsets are not guarded, and this is the first subsystem that
could violate [I2](../invariants.md) there.

### Already ruled out

- **Counting through the graphics API.** wgpu's noop backend executes no render or compute passes
  and its textures store no texels, so draw calls, offscreen passes and shaded pixels cannot be
  recovered from it. The command stream above the backend is the only place these come from; the
  noop backend stays useful as the **device** for headless runs.
- **Letting wgpu choose a backend on Windows** — it chose Vulkan on the machine tested, which
  crashes with an access violation, offscreen as well as windowed.
- **An sRGB surface format.** It applies the transfer function a second time. `Bgra8Unorm` and the
  colour space are both pinned explicitly, on every platform.
- **Compiling a pipeline when a parameter first reveals a part that uses it** — the hitch
  [I5](../invariants.md) exists to prevent, arriving minutes into a stream.
- **A transparent editor preview on Windows** — no wgpu backend there offers an alpha-capable
  swapchain.

---

## Decisions

Made for this feature. Anything meeting [decisions.md](../decisions.md)'s admission test moves
there immediately. This list is everything else, and it survives every task cleanup.

- **The runtime is handed a target extent and a transform, and owns no camera.** Settled with the
  owner on 2026-12-05 and **never recorded until task 1** — it lived only in a conversation, which
  is the failure this list exists to prevent. It matches the boundary
  [runtime.md](../runtime.md) already draws, and leaves framing to Studio and Live, where
  [scene.md](../scene.md) already puts *where each puppet sits*. It also makes a vertical flip
  assertable, because the mapping becomes data rather than convention.
- **No culling.** A draw is a function of the puppet, not of the pose — a part outside the visible
  extent, fully covered, or at zero opacity is still drawn. **Because a ceiling over a
  pose-dependent quantity is a ceiling over the pose the baseline captured**, and S6 commits those
  ceilings. Opacity-zero skipping is the tempting one and the worst of the three: a fade passes
  through zero on every rig, so the counter would flicker with the performance. Revisit on
  measurement, not on instinct.
- **A composite is flattened at install or never.** A composite that can reach no mask, no blend
  mode but `normal`, and no opacity other than fully opaque needs no offscreen pass, and skipping
  it saves the dominant cost on the reference machine. **The decision is taken from what the
  puppet can reach, never from what a frame holds** — a composite's opacity is drivable, so a
  per-frame test would make the offscreen-pass counter pose-dependent, which is the same mistake
  as culling wearing different clothes.

## Tried and rejected

- *(nothing yet)*

## Caught at gate

- *(nothing yet)*

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. The definitions land in the design documents — `todo`
Six things the criteria record as unanswered, each blocking a criterion that currently asserts
less than it should. **Settle them in the design documents, not in code:** how puppet space
reaches the surface and who supplies it; no culling; flattening at install; what *state changes*
counts; what *estimated shaded pixels* estimates, and whether an offscreen pass contributes its
target's area; what a *puppet load step* is. Then strike the rows they answer from
*Criteria not written*, saying where each went.
**Done when:** `scripts/docs-check.sh` is clean, every definition is one a counter can be
hand-derived from, and no criterion still defers to a gap that is closed. No user gate — these are
technical decisions, announced rather than submitted.

### 2. The render surface is declared — `done`
Types, signatures and doc comments for the command stream, the counters read from it, and the
backend boundary. **Bodies are `unimplemented!()`; no behaviour.** The declared surface is the
precedent `tests/acceptance/main.rs` records for S4.

**Why this is a task and not part of writing the tests.** [plan.md](plan.md)'s *The tests, and
why they are not written yet* settles that a test author inventing a crate's public API is doing
the design and the implementation both, and destroys the independence the tests exist for. S4e's
evaluation tests could be written first because `Pose` already existed; **no render API exists at
all**, so somebody has to name one before a test can call it. The split keeps what matters: the
surface is the implementer's, the **behaviour** under test is not.
**Done when:** the workspace compiles, every public item the criteria need is reachable, and no
body does anything. No user gate.

**Done.** `crates/rigel-runtime/src/render/` — `stream`, `state`, `surface`, `counters`,
`backend` — with [`PosedTree`](../../crates/rigel-runtime/src/pose.rs) and `TextureHandle` added
beside the pose and the handles they belong with. `render/shapes.rs` is a `#[cfg(test)]` module
of **non-`#[test]`** functions, one per criterion, which the compiler checks the call shape of:
a function that ran would only panic at an `unimplemented!()`, so what a declared surface can
honestly be verified by is that each criterion is *writable* against it. It is deleted or
absorbed when task 3's suite lands.

### 3. The acceptance tests, written apart and committed failing — `done`
Commission the tests from an agent that has not seen an implementation, against task 2's declared
surface, and **commit them failing, on their own, before any implementer runs.** This is the
lesson S4e recorded and could not claim honestly: its separation was real but unverifiable,
because the tests landed in the same commit as the code.
**Done when:** the tests exist, the suite is red for exactly those criteria and nothing else,
each failing at an `unimplemented!()` rather than at compilation, and **the commit carries no
production code**. No user gate — the commit is the evidence.

**Done.** `crates/rigel-runtime/tests/acceptance/render.rs`, written against task 2's declared
surface by an agent that had not seen an implementation, committed on its own with no production
code. Twenty-eight of its twenty-nine tests fail, every one inside a declared body —
`PreparedPuppet::of`, `RenderStage::begin_frame`, `SurfaceRequirements::accept` — and none at
compilation, for a missing type or for a missing fixture. The twenty-ninth,
`conv_4_the_required_surface_is_one_value_on_every_platform`, passes because `CONV-4`'s
structural half **is** `SurfaceRequirements::REQUIRED`, which task 2 declared; it is not vacuous
and would fail on a `cfg` or a changed value.

**The suite is red for exactly these and nothing else**: 88 of the acceptance binary's tests
still pass.

**What task 4 must not do:** edit that file. `docs/testing.md`'s *Who writes what* makes the
implementer the one person who must not change an acceptance test, and this task exists to make
that claim checkable rather than asserted. An acceptance test that seems wrong is a finding —
raise it, and have someone who has not read the implementation make the change.

**Owed, and named in the module comment rather than hidden:** the criteria resting on fixtures
nobody has built — `grouped`, `grouped:flat`, `masked` and its variants, `blend-modes`,
`late-blend`, `opacity-driven`, `textures-many`, `textures-few`, `transform-chain`, `y-pair`,
`render-variety`, `rigged:inert-bulk`. `DRAW-5`, `DRAW-6`, `DRAW-7`, `DRAW-11`, `DRAW-12`,
`CONV-1`, `CONV-3`, `LOOP-2` and `LOOP-3` wait on them, and `DRAW-10` has its structural half
only. They are listed rather than written against a fixture that would panic in the catalogue
lookup, which is a failure for the wrong reason and reads like a real one.

### 4. The render fixture corpus, and the tests it unblocks — `done`
Ten criteria could not be written because the fixtures they name do not exist: `grouped`,
`grouped:flat`, `masked` and its variants, `textures-many`, `textures-few`, `transform-chain`,
`y-pair`, `render-variety`. Build them in `crates/rigel-fixtures` with hand-derived expectations
where a row calls for one, then write the tests they unblock — `DRAW-5`, `DRAW-6`, `DRAW-7`,
`DRAW-10`'s sample-point half, `DRAW-11`, `DRAW-12`, `CONV-1`, `CONV-3`, `LOOP-2`, `LOOP-3`.

**Same separation as task 3**, and it still holds for a reason that will stop holding later: no
render implementation exists, so the agent building the fixtures is blind to it by circumstance
rather than by discipline. **This is the last task where that is free.**
**Done when:** the fixtures reproduce byte for byte under `scripts/fixtures-check.sh`, the new
tests fail inside a declared body, and they are committed with no production code beside them.
No user gate.

**Done.** Nine fixtures, each a small standalone puppet rather than a `rigged` variant —
`y-pair`, `transform-chain`, `textures-few`, `textures-many`, `masked`,
`masked:reference-removed`, `masked:two`, `masked:inverted`, `masked:many-parts`. All reproduce
byte for byte, all validate, and the criteria they unblocked — `DRAW-6`, `DRAW-7`, `DRAW-10`,
`DRAW-11`, `CONV-1`, `CONV-3`, `LOOP-2`, `LOOP-3` — each fail inside a declared body.

**Standalone rather than variants, deliberately.** `rigged` is the control every other fixture is
read against, and bending it to carry a mask pair, a rotated chain and three distinct textures
would make every criterion that reads it depend on all three — the shape that cost S4e a broken
variant when an opacity binding met a parameter's third keypoint.

**`scripts/docs-check.sh`'s fixture-catalogue walk now reads `platform-acceptance.md` too.** It
read only the puppet and deformation documents, so every fixture introduced for the render stage
was invisible to it. Recorded as a gap two rounds ago, closed here in the change that first
generates one.

**Three rows of `platform-acceptance.md`'s fixture table were wrong and are corrected**, each
because building the fixture showed it — the detail is in those rows.

**Finished in a second pass**, because blindness to the render stage is free until task 5 ships
and is only discipline afterwards — and discipline is what this feature has already failed once.
`grouped`, `grouped:flat`, `masked:composite`, `masked:members` and `render-variety` are built,
carrying `DRAW-5`'s and `DRAW-12`'s structural halves, `LOOP-1`'s whole-variety form and
`DRAW-8` beneath an overflowing transform.

**`grouped` paid for itself in a finding.** `DRAW-16`'s clause that drives a composite's opacity
to exactly one could not be exercised on `rigged`: that composite carries `screen` **and** an
opacity below one, so it is non-flattenable for two independent reasons, and nothing in `rigged`
drives its opacity. The test written before the fixture existed read as though it covered the
clause and did not. `grouped`'s composite carries `normal`, no mask, and an opacity that is the
only reason it is not flattened, driven to exactly `1.0`.

**`blend-modes`, `late-blend` and `opacity-driven` are deliberately not built**, and each row in
[platform-acceptance.md](../requirements/platform-acceptance.md) now says where its criterion is
asserted instead and in what narrower form — so a later reader neither builds one speculatively
nor reads the row as fully covered. The gate halves of `DRAW-5`, `DRAW-12` and `CONV-6` are a
person's either way.

### 5. The command stream, and the counters read from it — `todo`
A render stage that turns a posed tree into an explicit command stream: draw order is the tree's
order, a composite renders its children to an offscreen buffer, a mask restricts where a node
draws, opacity and blend mode reach the draw. The counters are computed by reading the stream,
with no device. Reads only the accumulated transform and the evaluated vertices.
**Done when:** the counters are produced headlessly on `reference` and `stress`, the `DRAW-`,
`CNT-` and `LOOP-` criteria pass, and `scripts/test-record.sh` records it. No user gate.

### 6. The warm-up pass — `todo`
Enumerate from puppet data, at load, every blend, mask and composite configuration the loaded
puppet can reach, and prepare each. **`late-blend` is the fixture that makes this bite** — its
only `screen` and only mask sit at opacity zero at every neutral keypoint.
**Done when:** the `WARM-` criteria pass, including that the prepared set is bounded by the puppet
and not by the format. No user gate.

### 7. The wgpu backend submits the stream — `todo`
Device and queue, the backend pinned on Windows, the noop device used headlessly, `Bgra8Unorm` and
the colour space pinned explicitly, textures uploaded at load with one bind per distinct texture,
pipelines compiled during warm-up, the stream submitted to an offscreen target. Presentation
through `Queue::present`.
**Done when:** a frame submits on both workloads with zero GPU resource creations from the first
presented frame onward, asserted; the suite passes and is recorded. No user gate — nothing is
visible yet.

### 8. The throwaway viewer — `todo`
An example binary opening a decoration-free winit window that loads a puppet and draws it, the
runtime handed the surface rather than owning it.
**Done when:** the owner has looked at a puppet drawn in the window and said it is right.
**This is the gate.** What to look at: parts in the tree's order with nothing drawn over something
it should sit behind; the masked part restricted to its mask; the composite's group blending as a
group rather than per-part; a `multiply` part darkening what is beneath it rather than sitting on
it as a smear; alpha edges clean rather than haloed, which is what a premultiplication error looks
like; colours matching the source artwork rather than washed out or over-dark, which is what a
double transfer function looks like. Wrong is any of those, or anything on the surface that is not
puppet content ([I2](../invariants.md)).

---

## Handoff

Filled as work proceeds; routed to the project documentation at finish. Leave a slot empty rather
than deleting it.

**Built:**

*Task 2 — the declared render surface.* `crates/rigel-runtime/src/render/`, every body
`unimplemented!()`:

| Module | Carries |
|---|---|
| `render/mod.rs` | `PreparedPuppet` — what one puppet's load derived: the prepared set, the draw order, the distinct textures. `RenderStage` — records frames, one per surface and not one per puppet |
| `render/stream.rs` | `Frame`, `Command` (`Open` / `Draw` / `Compose`), `Pass`, `Draw`, `Compose`, `Target`, `MaskEntry`, `Restriction`, `Span`, `Bounds`, `PuppetHandle` |
| `render/state.rs` | `RenderState`, `RenderStateHandle`, `TargetKind` — compiled render state, with **no opacity field** |
| `render/surface.rs` | `Framing`, `SurfaceTransform`, `Extent`, `SurfaceRequirements` and its refusal |
| `render/counters.rs` | `FrameCounters` (read from the stream, no device), `DeviceCounters` (the backend's), `StageCounters` (lookup iterations) |
| `render/backend.rs` | `Backend`, `BackendRefused` — configure, prepare, release, submit, present, counters |
| `render/shapes.rs` | `#[cfg(test)]`, no `#[test]`: one function per criterion, compiled rather than run |

Beside them: `Pose::posed_tree` and `PosedTree` in `pose.rs`, `TextureHandle` in `handle.rs`.

**Decisions made:**

- **The render stage is handed a `PosedTree` and never a `Pose`.** The unguarded quantities —
  a node's composed transform and its raw deformation offsets — are not reachable from the
  stage at all, rather than reachable and declined. `DRAW-8`'s script half becomes *the stage
  names `PosedTree`*, which is a grep rather than a judgement.
- **A frame holds several puppets; a `PreparedPuppet` holds one.** `SURF-4` asserts that the
  additional puppet's draws are *additional rather than substituted*, which is a claim only one
  frame carrying both can make. So `RenderStage` is per surface and `record` is called once per
  puppet, in the order the application wants them drawn — the runtime neither keeps that order
  nor decides it.
- **Commands carry spans into the frame's buffers, not borrowed slices.** `SURF-3` compares two
  frames command for command across a window in which the stage was borrowed mutably again, so
  a capture has to outlive the frame it came from. Spans keep `Command` `Copy` and `PartialEq`,
  and a test captures with `commands().to_vec()` and `all_geometry().to_vec()` — no second,
  owned mirror of the command types.
- **A draw's geometry is placed, in target pixels.** The stage already has to touch every vertex
  to produce the bounding box *estimated shaded pixels* is defined over, so storing the placed
  value costs the same traversal and makes `CONV-8` a direct assertion rather than one the test
  derives itself. Handed an identity transform the values are puppet space, which is the space
  `CONV-3` asserts its axis relation in.
- **A blend mode reaches a draw through its `RenderStateHandle`, not as a field.** `RenderState`
  is the prepared thing, so `DRAW-14`'s *the same emitted state as a sibling carrying no
  `blend_mode` at all* is a handle equality, and `WARM-6`'s *an opacity creates no render state*
  is a property of the type rather than of a loop somebody remembered to write.
- **`RenderStage::reserve_for` is a separate, load-path call.** `CNT-5` counts allocations from
  the **first** presented frame, so a buffer grown by the first `record` of a puppet is a
  failure rather than a warm-up. Sizing it beside `Backend::prepare` is the only place left.
- **`Framing` has no `Default`, and neither does anything in `render/surface.rs`.** `CONV-9`'s
  negative, made structural: `begin_frame` takes one by value and there is no other way to start
  a frame.
- **`Backend::prepare` takes the `Puppet` as a second argument.** Texture payload bytes live in
  the loaded file and nowhere else. It is the one widening of the backend boundary and it is
  still only loaded puppet content, so `SURF-2` is unaffected.
- **`PuppetHandle` lives in `render/stream.rs`, not `handle.rs`.** Every handle in that module
  is what a stored identifier resolves to at install; this resolves nothing — it is a position
  in the frame's record order.
- **Heap allocations are in none of the counter structs.** A `#[global_allocator]` is a property
  of a binary and `rigel-runtime` must not know one exists; see *Contradicts docs*.

**Contradicts docs:**

- **`docs/requirements/platform.md`, *How this is verified*, lists heap allocations among the
  counters "the runtime exposes per-frame, headlessly".** The runtime structurally cannot: a
  `#[global_allocator]` is a property of a **binary**, and
  `crates/rigel-runtime/tests/acceptance/main.rs` already says `rigel-runtime` does not know one
  exists and must not, because a library depending on one would impose it on both applications.
  The quantity *is* counted exactly, by the allocator each test binary registers — the document
  attributes it to the wrong component. `CNT-1` is table-driven over that table, so a test
  enumerating it will look for a counter the runtime does not have.
- **`CNT-2` asks for the frame to be compared with "counting enabled and disabled".** On this
  surface there is no enable: `FrameCounters::of` reads a stream that is the same stream whether
  anything reads it. The criterion is still writable and passes trivially, which is the right
  outcome — but it reads as though an instrumentation toggle were expected, and a later reader
  may add one to satisfy it.
- **`CNT-1` says the per-frame quantities are reported "with no graphics device present", and
  two of them cannot be.** GPU resource creations and bytes uploaded are the backend's, not the
  stream's. *No real GPU* and *no backend in the process* are different conditions, and the
  criterion's own wording slides between them; the noop device is what closes the gap
  (`docs/runtime.md`, *What the stack settled*), so the test needs a backend, just not a GPU.
- **`docs/runtime.md`'s state-change definition does not say whether a composition back from an
  offscreen pass counts as a draw.** It defines the counter over "a frame's **draws**", and a
  composition is a draw of the offscreen target. `CNT-7` hand-derives `one-part`, which has no
  offscreen pass, so nothing in the criteria disambiguates it — and the same gap applies to the
  draw-call counter. Task 4 cannot derive `grouped`'s expected counters by hand until it is
  settled. The surface does not depend on the answer: `Command` distinguishes the two.
- **`docs/requirements/platform-acceptance.md`'s *Criteria not written* already records that
  `docs/runtime.md`'s *What the stack settled* describes a failure its own rules now foreclose.**
  Confirmed while reading it for this task; still unrepaired.

**Traps:**

- **A `Frame` that borrows both the stage and the pose cannot be captured.** The first shape
  tried had `Draw` holding `&[[f32; 2]]` from the pose and `BlendMode` from the pose's buffer,
  which makes the stage's own command buffer self-referential and makes every cross-frame
  comparison criterion — `SURF-3`, `CNT-2`, `CONV-4` — unwritable. Spans into the stage's
  buffers are what make the stream plain data.
- **`#[derive(Clone)]` does not count as a read for dead-code analysis**, so a view type whose
  accessors are all `unimplemented!()` warns on its one private field. Each such field carries an
  `#[allow(dead_code)]` with the task that removes it named in the comment beside it.

**Assumptions:**

- **A composition back from an offscreen pass is a draw call and contributes a state change**,
  since it binds a pipeline, a texture and a target like any other. Recorded as an assumption
  because no document says so — see *Contradicts docs*.
- **`Restriction::admits` answers a coverage question yes or no**, which is what the hard-edged
  fixtures ask. A soft-edged mask's partial alpha is a claim about values, which this project
  gates rather than asserts (`DRAW-12`).
- **One framing transform places every target in a frame**, offscreen buffers included. No
  criterion needs a per-target transform and `Pass` carries its own extent, so a later divergence
  is additive.

**Deferred:**

- **The wgpu implementation of `Backend`, and the noop device**, which are task 6. Nothing in
  this crate names a graphics library yet.
- **`tests/counters/`**, which `platform-acceptance.md` says does not exist yet. Task 3's, with
  the rest of the suite.
- **A headless `Backend` for tests.** `render/shapes.rs` shows one is implementable from outside
  the crate, which is the property that matters; shipping one is task 6's call once the noop
  device is in.
