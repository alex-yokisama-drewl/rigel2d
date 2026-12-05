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

**Current task:** 2 — the render surface is declared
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

### 2. The render surface is declared — `todo`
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

### 3. The acceptance tests, written apart and committed failing — `todo`
Commission the tests from an agent that has not seen an implementation, against task 2's declared
surface, and **commit them failing, on their own, before any implementer runs.** This is the
lesson S4e recorded and could not claim honestly: its separation was real but unverifiable,
because the tests landed in the same commit as the code.
**Done when:** the tests exist, the suite is red for exactly those criteria and nothing else,
each failing at an `unimplemented!()` rather than at compilation, and **the commit carries no
production code**. No user gate — the commit is the evidence.

### 4. The command stream, and the counters read from it — `todo`
A render stage that turns a posed tree into an explicit command stream: draw order is the tree's
order, a composite renders its children to an offscreen buffer, a mask restricts where a node
draws, opacity and blend mode reach the draw. The counters are computed by reading the stream,
with no device. Reads only the accumulated transform and the evaluated vertices.
**Done when:** the counters are produced headlessly on `reference` and `stress`, the `DRAW-`,
`CNT-` and `LOOP-` criteria pass, and `scripts/test-record.sh` records it. No user gate.

### 5. The warm-up pass — `todo`
Enumerate from puppet data, at load, every blend, mask and composite configuration the loaded
puppet can reach, and prepare each. **`late-blend` is the fixture that makes this bite** — its
only `screen` and only mask sit at opacity zero at every neutral keypoint.
**Done when:** the `WARM-` criteria pass, including that the prepared set is bounded by the puppet
and not by the format. No user gate.

### 6. The wgpu backend submits the stream — `todo`
Device and queue, the backend pinned on Windows, the noop device used headlessly, `Bgra8Unorm` and
the colour space pinned explicitly, textures uploaded at load with one bind per distinct texture,
pipelines compiled during warm-up, the stream submitted to an offscreen target. Presentation
through `Queue::present`.
**Done when:** a frame submits on both workloads with zero GPU resource creations from the first
presented frame onward, asserted; the suite passes and is recorded. No user gate — nothing is
visible yet.

### 7. The throwaway viewer — `todo`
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

**Decisions made:**

**Contradicts docs:**

**Traps:**

**Assumptions:**

**Deferred:**
