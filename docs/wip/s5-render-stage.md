# Feature: the render stage — command stream and backend

**Branch:** `feature/s5-render-stage`
**Phase subsystem:** S5 in [plan.md](plan.md)

Evaluation output becomes an explicit command stream that can be counted with no GPU present, a
wgpu backend submits that stream, and every render configuration the loaded puppet can reach is
prepared before the first presented frame. Done means the counters [platform.md](../requirements/platform.md)
names are produced headlessly on the `reference` and `stress` workloads, GPU resource creations
after the first presented frame are zero on both, and a throwaway viewer draws a loaded puppet in
a window.

> This file lives only on its branch and is deleted in the last commit before merge. It exists
> so a session that has never seen this work can pick it up from this file alone — and so an
> implementer with no other context can be briefed from it. Strip anything that stops serving
> either. Git holds the history.

## Status

**Current task:** 3 — the command stream, and the counters read from it
**Blocked on:** nothing for task 3. **Task 4 cannot be finished, and task 6's gate is weakened,**
until the owner answers the requirement gaps the criteria surfaced — chiefly whether a part and a
composite carry a blend mode and an opacity, which decides whether the warm-up pass has anything
to enumerate at all. The gaps, and what each one needs, are in *Criteria not written* in
[platform-acceptance.md](../requirements/platform-acceptance.md). They are not restated here.

---

## Assignment

### Goal

Turn a posed tree into an explicit, countable command stream, submit it through wgpu, and prepare
every render state the puppet can reach at load rather than in the frame loop.

### Out of scope

- **Live's real output route.** The bare alpha-carrying winit render surface Live will present,
  and the OBS plugin, are not built here. The viewer in the last task is scaffolding that Studio
  and Live delete.
- **Studio's viewport, gizmos, and any egui.** No UI toolkit enters the draw path.
- **The counter baseline file and the CI gate over it.** That is S6. This subsystem produces the
  counters; it does not commit ceilings or fail a build on them.
- **The soak run.** Also S6.
- **The compositor conversion.** Settled as Studio's problem — see *Decisions*.
- **macOS.** Unreachable, as it has been since S0.

### Doc set

The implementer reads these and no others:

- `CLAUDE.md` — current state and invariants
- `docs/vocabulary.md` — the terms. Load-bearing
- `docs/invariants.md` — what must never break. **[I2](../invariants.md) and [I5](../invariants.md)
  are this subsystem's own**
- `docs/evaluation.md` — *7. Render* for draw order, composites and masks; *5–6* for the matrix
  and axis conventions the renderer must not guess; *What the frame loop may not do*
- `docs/runtime.md` — *Counters are the requirement*, *Textures reach the GPU however the counters
  say*, *The render surface boundary*, *What the stack settled*
- `docs/stack.md` — the S0 spike's pinned findings. **Read before touching wgpu**; it carries the
  surface format, the Windows backend pin, and the presentation call that moved
- `docs/requirements/platform.md` — *How this is verified* for what is counted and why
- `docs/requirements/platform-acceptance.md` — the criteria, written design-blind in task 2
- `docs/concerns/performance.md` — *The frame loop*, and the resource-creation entry
- `docs/concerns/security.md` — the entry on what is and is not guarded in the pose

### Acceptance criteria

Commissioned design-blind in task 2 into `docs/requirements/platform-acceptance.md`, covering the
counter half of [platform.md](../requirements/platform.md)'s *How this is verified*, stage 7 of
[evaluation.md](../evaluation.md), and the warm-up obligation in [runtime.md](../runtime.md).
They do not exist when this document is written, and the implementer must not write them.

### Concern criteria

From [concerns/performance.md](../concerns/performance.md):

- resource creations and pipeline preparation after frame one are zero, **for every blend, mask
  and composite combination the puppet uses** — a `test`, and the sharpest statement of I5 there is;
- the frame loop allocates nothing, over a fixture exercising every stage at once;
- nothing in the frame loop resolves by name or scans linearly;
- every per-frame loop is over the playing set, not over all content;
- parts sharing one texture leave resident texture bytes and upload count unchanged;
- a texture nothing draws is neither decoded, uploaded, nor counted against residency.

From [concerns/security.md](../concerns/security.md):

- a hostile fixture loaded while a good puppet renders leaves the rendered buffer unchanged
  ([I4](../invariants.md));
- **a node's composed transform and its deformation offsets are not guarded.** Only the
  accumulated transform and the evaluated vertices are safe to place geometry with. This
  subsystem is the first that could violate [I2](../invariants.md) here.

### Already ruled out

- **Counting through the graphics API rather than above it.** wgpu's noop backend executes no
  render or compute passes and its textures store no texels, so draw calls, offscreen passes and
  shaded pixels cannot be recovered from it — and the same holds for every candidate's null
  device. The command stream above the backend is the only place these counters can come from.
  The noop backend stays useful as the *device* for headless runs. See
  [research/2026-11-26-stack.md](../research/2026-11-26-stack.md).
- **Letting wgpu choose a backend on Windows.** It chose Vulkan on the machine tested, which
  crashes with an access violation, offscreen as well as windowed.
- **An sRGB surface format.** It applies the transfer function a second time. The spike pinned
  `Bgra8Unorm`, and `SurfaceConfiguration::color_space` defaults to `Auto`, which resolves to
  `Srgb` — so both must be set explicitly on every platform.
- **Compiling a pipeline when a parameter first reveals a part that uses it.** That is the hitch
  [I5](../invariants.md) exists to prevent, and it appears minutes into a stream rather than at
  load. The reachable set is enumerated from puppet data at load.
- **A transparent editor preview on Windows.** No wgpu backend there offers an alpha-capable
  swapchain; presentation goes through `CreateSwapChainForHwnd`. Not this subsystem's problem,
  recorded so nobody re-investigates.

---

## Decisions

Made for this feature. Anything meeting [decisions.md](../decisions.md)'s admission test moves
there immediately — a narrow set. This list is everything else, and it survives every task cleanup.

- **The runtime renders in linear light with premultiplied alpha.** Moved to
  [decisions.md](../decisions.md) and promotes [runtime.md](../runtime.md)'s `[open]` to
  `[decided]`; task 1 lands both. Settled with the owner on 2026-12-05.
- **The render criteria live in `docs/requirements/platform-acceptance.md`.** The plan paired the
  render area with [platform.md](../requirements/platform.md) and said the counter half could be
  commissioned before S6; this follows the existing `<area>-acceptance.md` naming rather than
  inventing a render requirements area.
- **The viewer is an example binary, not an application.** It keeps window ownership out of the
  runtime, which [runtime.md](../runtime.md) requires — the runtime is handed a surface and does
  not own one.

## Tried and rejected

- *(nothing yet)*

## Caught at gate

- *(nothing yet)*

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. The colour convention is settled on disk — `done`
Linear premultiplied is named in [runtime.md](../runtime.md), carried with its reasoning in
[decisions.md](../decisions.md), and no longer stands as the example of an unblocked open question
in [open-questions.md](open-questions.md). The section's own `[proposed]` tag was left alone — the
owner settled which convention it is, not whether the one-convention rule is agreed.

### 2. Acceptance criteria, design-blind — `done`
[platform-acceptance.md](../requirements/platform-acceptance.md) carries them, written without
sight of any implementation and indexed in [README.md](../README.md). Prefixes: `DRAW-`, `CNT-`,
`WARM-`, `LOOP-`, `SURF-`, `CONV-`.

The gaps are recorded in its *Criteria not written* section rather than routed, because answering
them is the owner's. Two of them bite inside this feature and are named under *Status*. The
fixtures the criteria introduce are not yet seen by `scripts/docs-check.sh`, whose catalogue check
reads only the puppet and deformation acceptance documents — it needs a third entry in the change
that first generates one of them.

### 3. The command stream, and the counters read from it — `todo`
A render stage that turns a posed tree into an explicit command stream: draw order is the tree's
order, a composite renders its children to an offscreen buffer, a mask restricts where another
part draws. The counters are computed by reading the stream, with no device. Reads only the
accumulated transform and the evaluated vertices.
**Done when:** the counters are produced headlessly on `reference` and `stress`, the task-2
criteria covering the stream pass, and the allocation and name-resolution assertions hold. No user
gate — all of it is assertable.

### 4. The warm-up pass — `todo`
Enumerate from puppet data, at load, every blend, mask and composite configuration the loaded
puppet can reach, and prepare each. Not discovered when a parameter first moves far enough to show
a part that was hidden.
**Done when:** the reachable set is derived at load and a puppet whose configuration is reachable
only through a parameter still prepares it, asserted against a fixture built for that case. No
user gate.

### 5. The wgpu backend submits the stream — `todo`
Device and queue, with the backend pinned on Windows and the noop device used headlessly;
`Bgra8Unorm` and the colour space pinned explicitly; textures uploaded at load, one bind per
distinct texture; pipelines compiled during warm-up; the stream submitted to an offscreen target.
Presentation through `Queue::present`.
**Done when:** a frame submits on both workloads with zero GPU resource creations after the first,
asserted; the suite passes; `scripts/test-record.sh` records it. No user gate — nothing is visible
yet.

### 6. The throwaway viewer — `todo`
An example binary opening a decoration-free winit window that loads a puppet and draws it, with
the runtime handed the surface rather than owning it. Scaffolding; the plan records that Studio
and Live delete it.
**Done when:** the owner has looked at a puppet drawn in the window and said it is right.
**This is the gate.** What to look at: the parts are in the tree's order with nothing drawn over
something it should sit behind; the masked part is restricted to its mask; the composite's group
blends as a group rather than per-part; alpha edges are clean rather than haloed, which is what a
premultiplication error looks like; and the colours match the source artwork rather than being
washed out or over-dark, which is what a double transfer function looks like. Wrong is any of
those, or anything on the surface that is not puppet content ([I2](../invariants.md)).

---

## Handoff

Filled as work proceeds; routed to the project documentation at finish. Leave a slot empty rather
than deleting it.

**Built:**

**Decisions made:**
- **The runtime renders in linear light with premultiplied alpha.** In
  [decisions.md](../decisions.md), which carries the reasoning and what it costs Studio.
  **Touched an `[open]` section** — *The frame has one convention* in
  [runtime.md](../runtime.md).

**Contradicts docs:**
- **[runtime.md](../runtime.md), *The frame has one convention*, argued against itself.** It
  said the convention "cannot sensibly be chosen before the plugin has a format" and, two
  paragraphs later, that both capture routes are reachable from any single convention by a
  boundary conversion. The second statement makes the first false. Corrected in task 1 rather
  than carried, and the correction is the reason the convention could be settled at all.
- **[invariants.md](../invariants.md) I5 and [concerns/performance.md](../concerns/performance.md)
  name a combination of "blend mode, mask and composite", and no document gives a part or a
  composite a blend mode or an opacity.** Verified by search across [format.md](../format.md) and
  [requirements/puppet.md](../requirements/puppet.md). The invariant names a feature the format
  does not carry. **Owner's to settle** — an invariant's wording is never an agent's call.
- **[evaluation.md](../evaluation.md) *7. Render* says masking applies to a composite's group;
  [requirements/puppet.md](../requirements/puppet.md) defines a mask as "a reference from one part
  to another".** A composite is not a part, so no stored mask can reach a group. Verified.
- **Whether the first presented frame may create a GPU resource is stated both ways.**
  [concerns/performance.md](../concerns/performance.md) says resource creations "after frame one"
  are zero, which permits them during frame one; [vocabulary.md](../vocabulary.md) defines steady
  state as "everything from the first presented frame onward. No warm-up is excluded." Verified.
  The criteria assert the stricter reading and say so.
- **Reported by the planner and not yet verified by this session:** [invariants.md](../invariants.md)
  I4's *Checked by* line asks for an assertion on a rendered buffer, which
  [testing.md](../testing.md) forbids twice over; [concerns/security.md](../concerns/security.md)'s
  entry on unguarded pose values is titled "no consumer **outside the runtime**" while its body
  tests the render stage, which is inside it; [platform.md](../requirements/platform.md)'s
  dimension table gives offscreen passes the same figure as masks and composites while its prose
  says neither row is evidence about the other.

**Traps:**

**Assumptions:**

**Deferred:**
