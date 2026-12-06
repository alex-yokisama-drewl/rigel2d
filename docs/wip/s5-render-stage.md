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

**Current task:** none. Every task is `done` and **the gate is answered** — approved
2026-12-06 on `legible` and `legible:flat`.
**Blocked on:** nothing. The feature is at **finish**: review, route the handoff into the
permanent documents, move [plan.md](plan.md) on and retire this file.

**What the viewer found is for the owner to read before answering**, because some of it is
about gates other than this one and some of it changes which fixture a gate can be answered on:
`render-variety` cannot be looked at at all, `masked:composite` and `masked:members` render byte
for byte identically, and `rigged`'s `multiply` part composites over nothing. Each is in
*Contradicts docs* with what it means.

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

Task 11's three were settled by reading the shader and the convention rather than by building
and measuring, which is why each says what it was settled against.

- **Pre-compensating `legible`'s colours for the window's encoding mismatch.** The transfer is
  invertible, so a colour could be authored such that the desktop shows the one intended. It
  would bake one capture route into puppet data: Live converts for its consumer and would then
  show the wrong colours, and a second viewer would need a second fixture. A palette of
  saturated primaries and secondaries gets the same result by needing no compensation at all.
- **Giving `legible`'s mask parts a shaped artwork** — a circle, for a round hole. A restriction
  is the mask part's **triangles** and the coverage pass samples no texture, so the hole would
  have been the square mesh and the fixture would have looked like a backend fault. See *Traps*.
- **Two half-discs for the mask pair**, which was the first layout drafted. The inverted reading
  and the plain one then differ only in which way the flat edge faces, and a person has to hold both
  pictures in mind to see that they are complements. A quarter-pie against a disc with a square
  bite out of it is the same information in two shapes that visibly add up to one.
- **Moving the viewer's fit and its resize bookkeeping into `rigel-wgpu` so a test file could
  reach them.** A test target cannot see a cargo example's internals, which is a real obstacle and
  the wrong thing to solve this way: the fit **is** a camera, and the resize policy is a window
  policy, and the whole point of the boundary is that neither lives in the library. `test = true`
  on the example target solves the same problem and leaves the boundary alone.
- **`f32::MIN_POSITIVE` as the floor on a degenerate content box.** It keeps the *scale* finite in
  the sense that it is a number, and the scale is then about `1e40`, which overflows the
  translation and makes `begin_frame` refuse every frame. Caught by the one test written for the
  case rather than by looking at a window with nothing in it. The floor is a size, not an epsilon.
- **Capturing the gate's screenshots with `scrot`.** It photographs the desktop, so a transparent
  window arrives blended over whatever happened to be behind it — which confounds the one judgment
  the gate is for, and sweeps up whatever the person was doing. `xwd` on the window id returns the
  buffer the backend presented, with its alpha.
- **Putting the wgpu backend inside `rigel-runtime`, in `render/backend.rs`.** It is the one file
  `scripts/no-backend-in-the-runtime.sh` exempts, so it would have passed gate 5 — and the gate's
  own header says what it is for: *the runtime holds no field, no parameter, no `dyn Backend` and
  no generic bound anywhere a non-test path can reach*. An implementation there holds one. It
  would also have put wgpu in the graph of the crate whose whole design is that the counters need
  no backend in the process. Recorded because the exemption is sitting there and reads like
  permission.
- **Reallocating the offscreen targets inside `submit` when the frame's extent moved.** It spares
  the host a call and it is a texture creation in the frame loop, which is [I5](../invariants.md)
  exactly. The frame is refused instead and the host calls `size_for`; a resize is the host's
  event and it already knows about it.
- **Counting a command encoder and a command buffer as resource creations.** wgpu requires one of
  each per submission, so `WARM-1` would be unsatisfiable rather than merely demanding, and the
  honest response is to define the counter rather than to make it quietly skip something.
  `runtime.md` now does. See *Contradicts docs* — and note the definition it was read against was
  one nobody had written.
- **A single pass per mask entry, with the inversion done by clearing to one and drawing zero.**
  It collapses the two passes into one and is wrong for the union: the entries are combined with a
  `max`, and an inverted entry whose coverage is written as zero inside its triangles cannot lower
  what another entry already raised. Two passes, with the inversion applied in the fold, is what
  makes the order of the entries not matter.
- **Keeping the last finite framing when one is refused**, instead of refusing the frame. It
  escapes the objection a substituted identity meets — that framing *was* one somebody asked for
  — and it would keep the stream moving where refusing freezes the frame number. It is still
  wrong: the runtime would hold framing state across frames, which is a camera by another name,
  and a camera inside a library embedded in two applications that frame differently is what
  `CONV-9` and *The render surface boundary* exist to prevent. Raised by the author of `SURF-6`
  while stress-testing the settled rule, and recorded so it is not re-proposed as an
  improvement.

## Caught at gate

**Approved 2026-12-06**, on `legible` and `legible:flat`: the cascade's stacking, the mask pair
reading as complements, and the group's overlap flat in one picture and two-toned in the other.
The owner's words were *everything correct exactly as you described*, which is the bar — the
frames were checked against a written intent rather than against an impression.

Three catches, and none of them was a defect in the build. **Every one was a defect in the
gate**, which is the more expensive kind, because a gate that cannot be answered is discovered
only by asking someone to answer it.

- **The gate named what to look at and never said what correct was.** It asked for *parts in the
  tree's order* and handed over colourful checkerboards. The owner's reply is the whole finding:
  *"I have no way of knowing what is intended."* Fixed by writing each capture's expected picture
  out of the stored files — the tables now under *What each picture is supposed to be*.
- **The corpus could not answer a question about draw order even in principle.** `rigged`'s
  `hair`, `hair_highlight` and `hair_back` all carry texture `21`: the same image, at nearly the
  same place. Every other fixture's artwork is one seeded pattern, so parts are told apart by a
  texel's value — which a test can read and a person cannot. Fixed by task 11.
- **A capture was described wrongly, and the owner caught it against the description.** This
  document said `masked.png` showed *nothing visible*; it shows a full square, because the
  fixture carries an unmasked `control` part over the masked one. The restriction is what is
  invisible, not the puppet. **The written intent caught its own author's error on the first
  use**, which is the argument for writing it down.

## Found when the suite first ran green

Not gate catches. Recorded because the shape generalises and `finish-cycle` should see it.

- **Five acceptance tests were wrong, and four were invisible while the suite was red.** A test
  that panics at a fixture lookup, one asserting an equality no correct build can reach, and one
  reading a fixture that ships without its expectations all look **exactly** like a test waiting
  for an implementation. The separation that makes these tests worth having is also what hides
  their own defects until something real runs.
  **What follows:** the first green run is the start of the review, not the end of it. The
  implementer refusing to edit a failing test is what turned five silent defects into five
  findings — had it been allowed to adjust them, four would have been tuned away and `DRAW-14`
  would have forced the next implementer to prepare a redundant render state.
- **A fixture was built on a rule that had already been overturned.** `grouped` assumed an
  opacity binding *replaces* its node's stored value; it multiplies, which this project settled
  in S4e — and the agent that built the fixture is the one that had overturned the rule.
  **Knowing a rule is not the same as having built under it**, and nothing re-reads the
  artefacts a settled decision invalidates.

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. The definitions land in the design documents — `done`
The surface mapping is in [runtime.md](../runtime.md) *The render surface boundary*; *no culling*
and *flattened at install, or never* are in [evaluation.md](../evaluation.md) *7. Render*; the
definitions of **state changes**, **estimated shaded pixels** and **puppet load steps** are in
[runtime.md](../runtime.md) under *Counters are the requirement*. Three more were settled later,
when declaring the surface and implementing it found them: a composition back from a pass **is** a
draw and a state change; an offscreen target's **used region** is the bounding box of what was
drawn into it; and **every angle in a puppet file is in radians**, in
[format.md](../format.md), which no document had ever said.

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

### 5. The command stream, and the counters read from it — `done`
A render stage that turns a posed tree into an explicit command stream: draw order is the tree's
order, a composite renders its children to an offscreen buffer, a mask restricts where a node
draws, opacity and blend mode reach the draw. The counters are computed by reading the stream,
with no device. Reads only the accumulated transform and the evaluated vertices.
**Done when:** the counters are produced headlessly on `reference` and `stress`, the `DRAW-`,
`CNT-` and `LOOP-` criteria pass, and `scripts/test-record.sh` records it. No user gate.

**Built, and 124 of 129 acceptance tests pass** — 37 of the 42 render rows, and all 87 that were
passing before. The counters are produced headlessly on both workloads, nothing allocates over
`render-variety` for 200 frames, and the five that fail are recorded in *Contradicts docs*: four
assert something no correct build can produce, and one turns on a unit no document states.

### 6. The warm-up pass — `done`
Task 5 enumerated the prepared set at load in `PreparedPuppet::of`, which left `WARM-1`,
`WARM-2`, `WARM-3` and `WARM-6` already passing — `WARM-3`'s unfamiliar-mode clause included, it
asserting *no larger*, which is what *nothing extra is prepared* means, after the criterion and
its test were both corrected.

**`late-blend` is not needed and its mention here was stale.** The fixture existed to exhibit a
configuration first reached minutes into a stream; with nothing culled and composites flattened at
install, every reachable configuration is reached on the **first presented frame**, so that
failure cannot occur. [runtime.md](../runtime.md) carries the same correction.

**`WARM-4` and `WARM-5` never needed a real backend, and this task's own claim that they did
was wrong.** Both assert over the **ordering** of `Backend` calls and over the per-frame
resource-creation counter; neither needs pixels. *Deferred* below simultaneously claimed they
were already written, which no file bore out — the two halves of this document contradicted each
other and both were false.

**Done.** `warm_4_…` and `warm_5_…` in `crates/rigel-runtime/tests/acceptance/render.rs`, with a
call-logging `Sequenced` backend beside `Recording`, because an ordering is the one thing a
counter cannot show. Commissioned from an author that had not read the implementation, as
[testing.md](../testing.md) *Who writes what* requires: blindness was free until task 5 shipped
and is discipline afterwards, and this is the first task to pay for it.

**Both criteria gained a `script` half**, which is the finding that outlived the tests. Neither
row could be *enforced* by any test — `prepare`, `release` and the frame calls are separate
things a caller sequences, so a test picks the ordering it then asserts. The runtime holds a
`Backend` nowhere a non-test path reaches, so a call from the frame loop is **unconstructible**
rather than unobserved, and that is a grep: `scripts/no-backend-in-the-runtime.sh`, gate 5.
`DRAW-8` set the precedent in this feature.
**Done when:** `WARM-4` and `WARM-5` pass, their structural half runs in CI, and the suite is
recorded. No user gate.

### 7. A non-finite framing transform — `done`
Nothing rules on one. The evaluation pass guarantees finite vertices, so the only remaining route
to non-finite geometry in a frame is a `SurfaceTransform` the **application** supplies.
**`begin_frame` refuses it** — not trusting it, and not substituting an identity, which would
invent a rule and present a silently wrong frame.

- **[I2](../invariants.md).** A non-finite transform places every vertex nowhere, and what
  reaches the render surface on that path is not rendered puppet content.
- **It poisons the counters**, which is the reason that is easy to miss. `Bounds` accumulates
  placed vertices, so a NaN framing makes *estimated shaded pixels* NaN — and every comparison
  against a ceiling is false for NaN, so the S6 gate that exists to catch growth would **pass
  silently**. A poisoned counter is worse than a crash.
- **It is the grain already set.** `SurfaceRequirements::accept` refuses rather than falling back
  (`CONV-5`), and `Backend::configure` refuses rather than compensating. A substitution would be
  a second convention.

**Before the backend deliberately**, so the backend is written against the final surface rather
than adapted to it. Every `begin_frame` call site changed; that edit was mechanical, added no
assertion and weakened none.

**Done.** `Framing::accept` and `FramingRefused` in `render/surface.rs`, `begin_frame` returning
a `Result` and refusing before it touches anything, the rule in [runtime.md](../runtime.md)
*The render surface boundary*, and **`SURF-6`** with three tests — written by an author that had
read no implementation but the declared surface.

**The blind pass corrected the rule's own reasoning, which is why it was worth paying for.**
This task's argument said a non-finite framing makes *estimated shaded pixels* non-finite and
that every comparison against a ceiling is false for a NaN. True of the bounding box, false of
the counter: it is an integer, the cast **saturates**, and the two cases are not symmetric —
a NaN becomes **zero** and an infinity becomes the maximum. The conclusion stands and the NaN is
worse than stated, because *nothing was shaded* reads as healthy where a NaN would read as
broken. Measured, not reasoned about.
**Done when:** as above, and the suite recorded. No user gate.

### 8. `record` is reachable only through an accepted framing — `done`
**`begin_frame` refusing is not yet enough, and this is a hole, not a polish.** Nothing says what
`record` does after a refused framing, and what it does today is **append to the frame that was
supposed to stay whole**. Measured on `rigged`: a recorded frame of six commands becomes twelve
after `let _ = stage.begin_frame(non_finite);` and an ordinary `record`. `SURF-6`'s claim that
the last frame survives is therefore true only of a caller who reads the `Result`.

This is the same class of defect as the one task 6 closed, and it takes the same answer: make
the wrong call **unconstructible** rather than merely unobserved. A `begin_frame` that returns a
guard, with `record` living on the guard, is the shape — a successful accept becomes the only
route to recording, enforced by the compiler rather than by a counter or a reviewer.

**Before the backend**, for the reason task 7 was: the surface should stop moving before anything
is written against it.
**Done.** `begin_frame` returns a `FrameRecorder`, `record` lives on it and is private on the
stage, and **`SURF-7`** carries the claim — checked by
`scripts/recording-only-through-begin-frame.sh`, a gate-5 step that compiles probes against the
built library from outside the crate.

**A borrow, not a token.** A token the caller holds could be stashed and used again after a later
`begin_frame` was refused, which is the hole rather than the fix. Taking the stage is what makes
a stale one unconstructible: beginning another frame needs the stage back. Confirmed by
compiling it — `E0499`, *cannot borrow `*stage` as mutable more than once*.

**The gate was verified against the real crate, not only against its own self-test.** Making
`record` public again on the stage — the likeliest regression, and one the whole suite stays
green through — turns it red with the shape it was written for.
**Done when:** as above. No user gate.

### 9. The wgpu backend submits the stream — `done`

Device and queue, the backend pinned on Windows, the noop device used headlessly, `Bgra8Unorm` and
the colour space pinned explicitly, textures uploaded at load with one bind per distinct texture,
pipelines compiled during warm-up, the stream submitted to an offscreen target. Presentation
through `Queue::present`.
**Done when:** a frame submits on both workloads with zero GPU resource creations from the first
presented frame onward, asserted; the suite passes and is recorded. No user gate — nothing is
visible yet.

**Done, in a crate of its own.** `crates/rigel-wgpu` — `device`, `texture`, `backend` and
`draw.wgsl` — with its own tests beside the acceptance suite, which is unchanged and still green
at 134. The counters are zero across eight frames of `reference` and of `stress`, resource
creations and pipeline preparations both.

**A separate crate rather than a module, and the gate is what decided it.**
`scripts/no-backend-in-the-runtime.sh` refuses an `impl Backend` anywhere under
`crates/rigel-runtime/src` but `render/backend.rs` itself, and that file is exempt only because it
is where the trait is *declared*. Putting a renderer there would pass the letter of the gate while
breaking the sentence the gate's own header states — *the runtime holds no field, no parameter,
no `dyn Backend` and no generic bound anywhere a non-test path can reach*. The gate's scope note
already anticipates the answer: it covers the runtime crate, and a backend lives outside it. A
second thing falls out that is worth as much: **`rigel-runtime` still names no graphics library**,
so the whole command stream and every counter read from it compile and run with wgpu absent from
the graph.

**The declared backend surface could not be implemented, and that is this task's finding.** The
accessors it was short of are in *Contradicts docs*, each with what it unblocks.

**A real adapter was used, and it drew.** `tests/adapter.rs` reads the offscreen target back on a
host that has one and asserts coverage — `masked` and `masked:inverted` land at opposite ends,
which is the assertion worth having, since a mask that admits everything and a backend with no
masking at all look identical. On a host with no adapter it asserts nothing and says so.

### 10. The throwaway viewer — `done`
An example binary opening a decoration-free winit window that loads a puppet and draws it, the
runtime handed the surface rather than owning it.

**Built.** `crates/rigel-wgpu/examples/viewer.rs`, with winit a **dev**-dependency of that crate,
so nothing the workspace ships names a windowing library. It makes the window, makes the surface
from `rigel_wgpu::instance` so the pinned backend set is preserved, hands it to
`WgpuBackend::presenting`, and decides the framing itself — the runtime still owns no camera. A
`Resized` event is the only thing that calls `size_for`, which is what keeps a frame from being
refused at an extent nothing sized for.

```text
cargo run -p rigel-wgpu --example viewer -- [<puppet file>]
```

With no argument it opens `rigged`. Escape closes it. A refusal — a framing the stage will not
accept, a surface the device lost — goes to stderr and the last frame stays on screen; nothing
but what the backend submits reaches the surface ([I2](../invariants.md)).

**What was asserted, and why those and not others.** `scripts/ui-assertions.md` is written for a
DOM and computed styles, and a winit window has neither; what transfers is the principle, which
is to assert on structure and never on pixels. What turns out to be structural is in the table
below, as `#[test]`s in the example itself — `test = true` on its `[[example]]` target is what
makes `cargo test --workspace` run them rather than merely compile them:

| Asserted | Which wrong build it catches |
|---|---|
| The window is asked for with no decoration, carrying alpha, and no blur | A title bar or a compositor effect over the thing the stream shows |
| The fit centres the content, scales both axes alike, introduces **no flip or mirror**, and survives a puppet that draws a single point | A viewer with an opinion — every other assertion here passes unchanged against one that renders the puppet upside down |
| A frame still submits after a resize, with the control beside it: the same frame at an extent nothing sized for **is** refused | A `Resized` that reaches the framing and not the backend, which is this file's one real hazard |

**Left to the gate deliberately:** whether the frame is *right*. Draw order, a restriction, a
group blending as a group and a blend mode's arithmetic are claims about values; a screenshot
parsed by a model is what this project refuses, and the captures below exist for a person.

**The captures.** `target/gate-s5/<fixture>.png`, one per fixture, each the window's **own
buffer** read with `xwd` — alpha preserved, converted by nothing, which is the frame exactly as
Live would emit it. Opened in a viewer that shows transparency as white, a half-transparent black
reads as grey; that is the alpha, not the colour. `target/` is not committed and `cargo clean`
removes it, so regenerate rather than rely on them.

**What each picture is supposed to be.** Read off the stored files, not off the render — this is
the intent the capture is checked against, and a gate that names what to look at without saying
what correct looks like is a gate nobody can answer. Puppet space has **`+y` downward**, so a
negative `y` is higher up the picture.

#### `rigged.png` — draw order

The tree, and the order a preorder walk takes it in. `face_mask` **is not drawn** — a part
serving as a mask defines a region and never appears (`DRAW-9`):

| # | Part | Occupies (puppet space) | Carries |
|---|---|---|---|
| 1 | `face` | x `0…64`, y `-8…56` — the big square, lower two-thirds | opacity `0.6`, **`multiply`** |
| 2 | `hair` | x `0…48`, y `-40…-24` | masked by `face_mask` |
| 3 | `hair_highlight` | x `0…48`, y `-40…-24` — exactly over `hair` | — |
| 4 | `hair_back` | x `0…48`, y `-44…-28` — the topmost band | — |
| — | `face_mask` | x `0…32`, y `-8…16` | **never drawn** |

All four are composed into the root composite's buffer, which is then composed back at opacity
`0.85` with **`screen`**.

**So the picture is:** a narrow band across the top, and a large square below it. `hair_back` is
drawn **last of the three bands**, so where it overlaps `hair_highlight` — `y -40…-28` — it sits
**on top**. That is the draw-order check, and it is the only place in this fixture where order is
observable.

**`hair` contributes nothing, and that is correct.** Its mask `face_mask` covers `y -8…16`, and
`hair` sits at `y -40…-24`. The two do not overlap, so the restriction admits none of it. Nothing
is culled, so the draw is still emitted — it simply paints no texels. **If a third distinct band
is visible up there, that is wrong.**

#### `grouped.png` versus `grouped.flat.png` — the group

Both hold the same two squares, `under` at `[0,60]²` and `over` at `[30,90]²`, overlapping in the
`[30,60]²` square at the centre. Both reach **50%**. The only difference is where the 50% is
applied:

| | What happens | The overlap should look |
|---|---|---|
| `grouped.png` | The two compose **first**, opaque, then the group fades to 50% once | **the same as the rest of `over`** — one uniform 50% across the whole shape |
| `grouped.flat.png` | Each part fades to 50% **separately**, then they composite | **visibly denser** — 50% over 50% is about 75% |

**The whole gate is that centre square.** If the two pictures look alike there, the composite is
being treated as a plain container and the group is not blending as a group.

#### `masked.inverted.png` — a restriction and an inversion

A `100×100` target, with **two** mask entries that **union**:

- `veil`, covering `[0,40]²`, **inverted** — so it admits everything *outside* that square;
- `second`, covering `[20,60]²`, not inverted — so it admits everything inside it.

The target is therefore hidden only where the first excludes it **and** the second does not
admit it: `[0,40]²` minus `[20,40]²`.

**So the picture is:** the full square, with an **L-shaped notch out of the top-left corner** —
a `40×40` region missing, except its inner `20×20` quadrant, which stays visible as a small
island tucked into the corner of the L. **Wrong** is the whole `40×40` corner missing (the
entries' inversion composed instead of applied per entry), or no notch at all.

#### `legible.png` and `legible.flat.png` — every question, in colours with names

Added by task 11, after the captures above turned out to be unanswerable by anyone who had not
read the fixture builder. Every part is one flat colour and one plain shape, and the puppet is
three clusters with clear space between them. Read left to right, then down.

**Top left — draw order.** Three squares of one size, each stepped right and down from the one
before it:

| # | Part | Colour | Covers the right-hand edge of |
|---|---|---|---|
| 1 | `back` | cyan | — |
| 2 | `middle` | yellow | `back` |
| 3 | `front` | magenta | `middle` |

**So the picture is:** a cyan square; a yellow one over its right-hand edge and set a little
lower; a magenta one in the same relation to the yellow. **Wrong** is either overlap reading the
other way — cyan over yellow, or yellow over magenta. `back` and `front` do not touch, so there
is no further overlap to read.

**Top right — a restriction and its complement.** Two discs, each carrying **one** mask over
its own top-left quarter, the entries differing in nothing but `invert`:

| Part | Colour | Its mask entry | Shows |
|---|---|---|---|
| `restricted` | red | not inverted | only the quarter the mask covers |
| `complement` | blue | **inverted** | everything **but** that quarter |

**So the picture is:** a red quarter-disc — a quarter-pie, its square corner where the disc's
centre would be — and to its right a blue disc with a square quarter bitten out of its top-left.
Slid together the two would make one whole disc. **Wrong** is two whole discs (no restriction
applied), two quarter-pies (the inversion ignored), or two bitten discs (the inversion applied
to both).

**Bottom — the group, against `legible.flat.png`.** An opaque white backdrop, with a yellow
square and a blue square overlapping above it. The blue is drawn second, so it covers the
right-hand end of the yellow one. In `legible` those two are members of a composite at half
opacity; in `legible:flat` there is no composite and each member carries the half opacity
itself. Nothing else differs between the two files.

| | The blue square should look |
|---|---|
| `legible.png` | **one flat colour all the way across** — composed opaque inside the group, the group faded once |
| `legible.flat.png` | **two-toned** — the strip of it lying over the yellow square visibly darker and greyer, because there a half-transparent blue sits on a half-transparent yellow |

**The whole gate is that blue square.** If it is uniform in both files, the composite is being
treated as a plain container. **The white backdrop is deliberate and may be invisible**: both
squares fade over it rather than over transparency, so the comparison does not depend on what a
viewer shows for an empty texel — and in a viewer that shows transparency as white, the backdrop
cannot be told from the surround. That is the viewer, not the puppet.

**Nothing in either file carries a blend mode**, and nothing is driven by a parameter. A gate
fixture whose picture depends on where a parameter was left is a gate that can fail for a reason
the person looking cannot see.

| Capture | What it answers |
|---|---|
| `rigged.png` | Draw order, and the root composite's group. Its `multiply` part is the finding below |
| `grouped.png`, `grouped.flat.png` | The group blending as a group: the overlap reads alike in the first and visibly denser in the second, which is [DRAW-5](../requirements/platform-acceptance.md)'s own gate |
| `masked.inverted.png` | A restriction, and the inverted entry's complement. Its L-shaped hole is correct — the fixture carries a second, non-inverted entry, and the hole is the union of the two |
| `masked.png` | **A full square with no notch, which is correct and is not a blank picture** — an earlier note here said *nothing visible* and was wrong. The fixture carries an unmasked `control` part of the same size and position as the masked `target`, drawn after it, so the control covers the restriction rather than the picture being empty. The restriction is what cannot be seen here; the puppet very much can |
| `masked.composite.png`, `masked.members.png` | [DRAW-12](../requirements/platform-acceptance.md)'s gate pair — **byte for byte identical**, which that row names as wrong. See *Contradicts docs* |
| `render-variety.png` | One part, filling the window. See *Contradicts docs* |
| `legible.png`, `legible.flat.png` | Draw order, a restriction, an inverted entry's complement, and the group blending as a group — **each on parts that can be told apart by looking**. The captures above are what this pair was built to replace; keep them for what they carry that it does not |

**The window will look dark, and that is correct.** The frame is linear light with premultiplied
alpha and an X11 compositor reads encoded values; [runtime.md](../runtime.md) *The frame has one
convention* says outright that the desktop compositor is the one consumer the conversion cannot
reach, and gives the figures — white at half alpha arrives at the desktop as 128 where the
capture route gets 188. **The viewer presents the frame as the runtime produced it and converts
nothing**, because a viewer that encoded for the desktop would be showing something Live does not
emit, and this gate exists to look at what it does.

**This gate asks about structure, and the earlier wording asked about colour.** It wanted *colours
matching the source artwork rather than washed out or over-dark* — which a correct build fails,
and which would send whoever answered it to "fix" the one convention
[decisions.md](../decisions.md) predicts a newcomer would fix. Corrected before the gate ran
rather than after it misfired.

**Done when:** the owner has looked at a puppet drawn in the window and said it is right.
**This is the gate.** **Start at `legible.png` and `legible.flat.png`** — every bullet below but
the last is answerable on that pair alone, and on nothing else without reading the fixture
builder first. The older captures stay because each carries something the pair does not; where
they disagree with a bullet, the bullet says so.

- parts in the tree's order, with nothing drawn over something it should sit behind —
  `legible`'s cascade, where each square covers the right-hand edge of the one before it. Also
  `rigged` and `grouped`, whose parts are harder to tell apart;
- the masked part restricted to its mask, and the inverted one showing the complement —
  `legible`'s red quarter-pie beside its blue bitten disc, which are the two readings of one
  mask shape. Also `masked:composite` for the restriction and `masked:inverted` for the
  complement. **Not `masked`**, whose unmasked `control` part covers the masked one exactly, so
  its picture is the same either way;
- the composite's group blending as a group rather than per-part — `legible` against
  `legible:flat`, where the blue square is one flat colour in the first and two-toned in the
  second. Also `grouped` against `grouped:flat`, where the same difference is a density the eye
  has nothing to compare against;
- a `multiply` part darkening what is beneath it rather than sitting on it as a smear — **no
  fixture puts one over anything**, so this bullet cannot be answered as written; see
  *Contradicts docs*;
- nothing on the surface that is not puppet content ([I2](../invariants.md)).

Wrong is any of those.

**What this gate does not settle, so nobody reads it as having done so:** colour fidelity, and
whether alpha edges are clean rather than haloed. Both were measured on the two capture routes by
the transparency spike ([2026-11-27-transparency-spike.md](../research/2026-11-27-transparency-spike.md)),
and this window's encoding mismatch darkens the image enough to confound a fringe judged by eye.
Judging either here would be judging the compositor, not the build.

### 11. A fixture a person can read — `done`
`legible` and `legible:flat`, built because task 10's gate could not be answered — and for a
reason that is a defect rather than inattention. Every other fixture's artwork is one pattern:
a four-pixel checkerboard in blue with red and green ramping by position and seed, so two parts
differ by a colour offset. Worse, `rigged`'s `hair`, `hair_highlight` and `hair_back` — the three
parts whose stacking the gate turns on — **reference one texture**, drawn at nearly one place.
Telling them apart by eye is not hard, it is impossible.

**Built.** `puppet::legible(grouped)` in `crates/rigel-fixtures/src/puppet.rs`, registered by
`fixtures::gate_corpus`, with `image::block_payload` and `image::disc_payload` beside the
existing `pattern`, which is untouched. One flat colour and one plain shape per part, in three
clusters: the cascade, the mask pair, the group. The expected picture is above, under *What each
picture is supposed to be*; the parts, their colours and their shapes are in the doc comment on
`legible`.

**What was asserted, and what was left to the gate.** The picture is the gate's. What a test can
say about it is in `crates/rigel-fixtures/src/tests.rs`:

| Asserted | Which wrong build or later edit it catches |
|---|---|
| Every payload carries exactly one colour, every channel of it `0` or `255` | The fixture drifting back towards a pattern; a colour the capture route's encoding mismatch would shift |
| A disc payload is opaque at its centre, absent at its corners, and partly covered somewhere | A shape that is not a shape, and a hard edge that reads as a staircase at the magnification the viewer uses |
| No two parts of one cluster share a texture, and the one deliberate share is still there | Exactly the defect this task exists to fix |
| Parts overlap within a cluster and never between clusters | The layout's tension collapsing either way — too separate to read order, too crowded to read a part |
| The two mask entries differ in `invert` and nothing else, each over a quarter of its own disc | A pair whose pictures differ for a second reason, so the complement stops being the thing on show |
| `legible:flat` differs from `legible` in the composite alone | A comparison that answers a question nobody asked |
| Neither file carries a blend mode or a parameter | A picture that depends on arithmetic the person is not being asked about, or on where a parameter was left |

**No criterion reads either file**, and none may: their expectation is a picture, and
[testing.md](../testing.md) keeps pictures for the gate. The acceptance suite is untouched.

**Done when:** the owner has answered task 10's gate. This task adds no gate of its own — it
makes the existing one answerable, and it is marked `awaiting approval` so that a session
arriving mid-gate sees one gate rather than two.

---

## Handoff

Filled as work proceeds; routed to the project documentation at finish. Leave a slot empty rather
than deleting it.

**Built:**

*Task 11 — a fixture a person can read.* `legible` and `legible:flat`, in
`crates/rigel-fixtures`:

| Where | What is new |
|---|---|
| `src/image.rs` | `block_payload` and `disc_payload` — a flat colour filling its rectangle, and a flat colour filling the ellipse inscribed in it with analytic coverage at the edge. `encode` behind both and behind `payload`, so one PNG encoder serves the corpus. **`pattern` is untouched**, and so is every byte of every fixture that was there before |
| `src/puppet.rs` | `legible(grouped)`, its node and texture identifiers, its colours and its layout. `rect_part`, with `square_part` now calling it — a backdrop is not square |
| `src/fixtures.rs` | `gate_corpus`, separate from `render_corpus` because the two answer to different things: one is read by a criterion, the other by a person |
| `src/tests.rs` | The assertions in task 11's table |
| `docs/requirements/platform-acceptance.md` | One catalogue row, so the fixture-catalogue walk in `scripts/docs-check.sh` sees the pair. No criterion was touched |

*Task 10 — the throwaway viewer.* `crates/rigel-wgpu/examples/viewer.rs`, winit added as a
**dev**-dependency of that crate, and a `[[example]]` target carrying `test = true` so its
assertions run with the suite. What the file holds: the window attributes, the fit from a
puppet-space content box to a framing, a `Viewer` that holds no window — so its resize and its
frame are drivable on the noop device with no display — and the `ApplicationHandler` around it.
Everything else is in task 10.

*Task 9 — the wgpu backend.* `crates/rigel-wgpu`, a crate of its own and the first in this
workspace to name a graphics library:

| Module | Carries |
|---|---|
| `device.rs` | The instance, the adapter and the device. The **backend set pinned on Windows** (DX12 and GL, never Vulkan), the noop instance and its two required halves, and a `ready` that polls once rather than taking an executor into the graph |
| `texture.rs` | A stored payload as texels. A payload this build cannot decode becomes **one transparent texel** and never a placeholder |
| `backend.rs` | `WgpuBackend` and the `Backend` impl: three constructors, `size_for`, the prepared set compiled to pipelines, textures uploaded once per distinct texture, the stream read into one vertex and one index buffer, the passes, and `Queue::present` |
| `draw.wgsl` | One module for a draw and a composition, and the restriction's two steps. The only place the frame's convention could break |
| `tests/frames.rs` | Sixteen tests on the noop device: the surface refusal, the uploads, **zero creations and zero preparations across eight frames of `reference` and of `stress`**, two puppets in one frame, the extent refusal, the empty frame, and a sweep over every accepted fixture |
| `tests/adapter.rs` | What only a real adapter can say: a frame reaches texels, and inverting a mask entry inverts what it admits |

In `rigel-runtime`, the accessors the boundary turned out to need — all of them load-path reads,
none of them in the frame loop. They are listed in *Contradicts docs*.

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

*Task 5 — the stage behind the surface.* Every `unimplemented!()` in
`crates/rigel-runtime/src/render/` and in `PosedTree` is gone. What runs now:

| Piece | What it does |
|---|---|
| `PreparedPuppet::of` | Walks the resolved tree once at load and builds the **plan** — every command in order, with the node, target, texture, render state and resolved masks already on it. Decides flattening, enumerates the prepared set, and collects the distinct textures and the mask parts' triangles |
| `RenderStage::record` | Walks the plan and fills in the pose-dependent half: placed geometry, composed opacity, bounding boxes. No branch in it decides *what* to emit |
| `FrameCounters::of` | Reads a stream with no backend in the process: draw calls, state changes, offscreen passes, estimated shaded pixels |
| `Restriction::admits` | The union of a node's mask entries, each entry's own inversion applied first, answered by a half-plane test over the mask part's placed triangles |
| `SurfaceRequirements::accept` | A `match` per field with no wildcard arm, refusing by naming the field that disagreed |

*Task 6 — the warm-up criteria closed.* `warm_4_…` and `warm_5_…` in the acceptance suite, on a
call-logging `Sequenced` backend; `scripts/no-backend-in-the-runtime.sh` and its `--self-test`,
run in CI as a gate-5 step and named in [stack.md](../stack.md).

*Task 8 — recording behind a recorder.* `FrameRecorder` in `render/mod.rs`, `record` private on
the stage; `SURF-7`; `scripts/recording-only-through-begin-frame.sh` with its `--self-test`, run
in CI as a gate-5 step and named in [stack.md](../stack.md).

*Task 7 — the framing refusal.* `Framing::accept` and `FramingRefused` in `render/surface.rs`;
`RenderStage::begin_frame` returning a `Result` and refusing before any mutation; the rule in
[runtime.md](../runtime.md) *The render surface boundary*; `SURF-6` and its three tests, which
cover the refusal component by component, the survival of the recorded frame, and that no
refused framing reaches the counters.

**Decisions made:**

*Task 11.*

- **A new fixture rather than a change to any existing one.** Every fixture reproduces byte for
  byte under `scripts/fixtures-check.sh` and a great many hand-derived expectations are written
  against `pattern`'s output, so touching it would churn the whole corpus to improve two
  pictures. The new payload functions sit beside it; `payload`'s bytes are unchanged, which that
  script proves rather than this sentence.
- **A separate `gate_corpus`, and no criterion may read it.** Fixtures for a criterion and
  fixtures for a person want opposite artwork: one wants a texel whose value names its own
  provenance, the other wants a colour with a name. Asking one fixture to do both is what left
  this gate unanswerable, and a function boundary is the cheapest place to keep the two apart.
- **Every channel of every colour is `0` or `255`.** The viewer presents linear light that an X11
  compositor reads as encoded, which moves every intermediate value and leaves those two alone —
  so a saturated primary or secondary is the same colour on the desktop that it is in the file,
  and the person is naming the puppet rather than the capture route. Asserted, not merely
  intended.
- **No distinction is red against green**, and no cluster relies on colour alone where shape
  could carry it. The two overlaps in the cascade are each one bluish colour against one
  yellowish one; the mask pair differs in shape before it differs in hue.
- **Stored opacity, no parameter and no binding.** `grouped` carries a *driven* opacity because
  `DRAW-16` turns on what a composite can reach. A gate fixture must not: a picture that depends
  on where a parameter was left is a gate that can fail for a reason the person looking cannot
  see. `grouped` keeps that job.
- **An opaque backdrop under the group, outside it.** Both members then fade over one known
  colour rather than over transparency, so the comparison does not depend on what an image
  viewer shows for an empty texel — which is a thing task 10 already recorded as unknown.
- **The mask covers a quarter of its disc, not a half.** Two half-discs differ only in which way
  they face, and a person asked which is the complement has to work it out. A quarter-pie and a
  disc with a square bite out of it are different shapes that visibly add up to one disc.
- **A catalogue row in `platform-acceptance.md`.** That document is one of the three the
  fixture-catalogue walk reads, and without a row the walk reports the pair as unlisted debt. The
  row describes the fixture and names it as read by no criterion; **no criterion and no
  acceptance test was written, edited or read into.**
- **The capture script stays out of the repository**, which is task 10's deferral unchanged. A
  copy lives in the session scratchpad; it parses `xwd` and writes a PNG with nothing but the
  standard library, because this machine has `xwd` and no image converter.

*Task 10.*

- **The viewer is a cargo example of `rigel-wgpu`, and winit is a dev-dependency.** The viewer is
  scaffolding Studio and Live delete, so putting it anywhere that ships would put a windowing
  library in the product graph for a file whose whole purpose is to be thrown away. As an example
  it is still built by `--all-targets` and still run by the suite, so it cannot rot unnoticed.
- **Default features off on winit, dropping `wayland-csd-adwaita`.** Client-side decorations are
  what a decoration-free window has none of, and the feature drags a font rasteriser into the
  graph `scripts/locked-graph.sh` reads. Nothing denied arrives either way — the gate is clean,
  and what winit adds is windowing, X11, Wayland and each platform's own bindings.
- **The viewer's assertions live in the example, behind `test = true`.** A test file cannot see an
  example's internals, and the alternative — moving the fit and the resize into the library — puts
  a camera and a window policy into the crate that must hold neither. The flag is load-bearing:
  without it the assertions compile and never run, which reads exactly like a passing suite.
- **The framing is fitted to a content box taken once, at rest, from what the puppet draws.** Not
  per frame, which would be a zoom breathing with the animation; and not a fixed scale, which
  shows one fixture and clips the next. The fit is uniform on both axes and introduces no flip —
  puppet space has `+y` downward and so do a surface's pixels, so the viewer adds nothing that
  `CONV-3` and `CONV-8` would have to subtract.
- **A degenerate content box is floored, and nothing beyond that is invented.** A puppet drawing a
  point would otherwise divide by zero into an infinite scale. The floor keeps an ordinary
  puppet's fit finite; a puppet extreme enough to overflow it anyway produces a framing
  `begin_frame` refuses, which the viewer reports and the surface ignores. Substituting one would
  be the viewer deciding what the runtime deliberately will not.
- **A window with no area is not sized for and not drawn.** Minimising gives a zero extent, and
  configuring a surface at zero is a validation failure rather than an empty frame. The viewer
  holds no extent until one arrives and again whenever there is none.
- **The viewer does not call `Backend::configure`.** It has no route to: the offered requirements
  come from `Surface::get_capabilities`, which needs the adapter, and the backend owns that
  privately. `size_for` configures the surface with the pinned values, so nothing is unpinned —
  but `CONV-5`'s refusal is unreachable from the presenting path. Recorded in *Outstanding*.
- **The default fixture is `rigged`, not `render-variety`.** See *Contradicts docs*: the latter
  cannot be looked at.

*Task 9.*

- **The backend is a crate, `rigel-wgpu`, not a module of the runtime.** `no-backend-in-the-runtime.sh`
  permits an `impl Backend` only in the file that declares the trait, and shipping a renderer
  there would satisfy the script while breaking the sentence it exists to enforce. The crate also
  keeps wgpu out of `rigel-runtime`'s graph, so *the counters are produced with no backend in the
  process* stays true at the level of what is linked rather than of what is called.
- **The frame's extent reaches the backend through a call of its own, `size_for`, and a frame at
  another extent is refused.** The extent arrives on a framing, which is per frame; targets sized
  from the first frame would be created inside the window `WARM-1` measures. Reallocating on the
  spot was the alternative and is worse: it puts a texture creation in the frame loop to spare the
  host a call it has to make anyway when its window changes. A refusal leaves the last frame whole,
  which is the shape every other refusal in this subsystem takes.
- **The resource-creation counter counts durable device objects and not the command encoder or the
  command buffer.** See *Contradicts docs*: read literally, the written definition makes zero
  unreachable on this stack. The line is drawn in the open, in `backend.rs`'s module comment.
- **A part's artwork is uploaded as an sRGB format and the surface stays linear.** That asymmetry
  *is* the colour handling: a payload holds encoded values, so an sRGB format is what makes
  sampling return the linear light the convention is in, and the surface must not encode again.
  The shader premultiplies a part's sample and does not premultiply a buffer's, which is a
  per-vertex value rather than a second pipeline.
- **Blend modes are fixed-function.** `normal` is `S + D·(1−Sa)`; `multiply` is `S·D + D·(1−Sa)`;
  `screen` is `S + D·(1−S)`. Each is the premultiplied Porter–Duff form with an opaque backdrop,
  which is the case a rig draws into. Alpha is source-over in all three: a blend mode says how
  colours combine, never how much of the result is there.
- **A restriction is two passes per entry, not one.** An **inverted** entry covers everything its
  mask part does not, which no draw of that part's triangles can write — so the entry is rendered
  on its own and then folded into the union with a `max`. The max is also what makes the answer
  independent of the order the entries are stored in, which matters because the canonical writer
  sorts them (`MASK-3`).
- **Targets are matched to the stream by the order passes open them.** A `Target` resolves nothing
  and exposes only *is this the surface*; a frame opens its buffers in stream order, so the *n*th
  `Open` is the *n*th sized target. No accessor was needed for this one, which is why it is not
  on the list in *Contradicts docs*.
- **One render pass per run of commands sharing a target and carrying no restriction.** A mask has
  to be accumulated before the draw that reads it, which ends whatever pass was open; everything
  else batches. A pass per draw was the simpler shape and is hundreds of passes a frame on `stress`.
- **`png` is a direct dependency and `bytemuck` is not.** Vertex bytes are written with
  `to_ne_bytes` into a buffer that is cleared rather than replaced — no `unsafe`, no derive, and
  one fewer crate in a graph `scripts/locked-graph.sh` reads.
- **`pollster` was not added.** wgpu's adapter and device futures are ready on their first poll on
  every native backend — which is the assumption `wgpu::Device::noop` makes in wgpu's own source —
  so `device::ready` polls once and a `Pending` is a refusal rather than a panic.

*Task 8.*

- **A borrowing recorder, not a token.** A token can be stashed and reused after a later refusal,
  which is the hole rather than the fix.
- **`SURF-7` is a `script`, and the ladder in [testing.md](../../.claude/rules/testing.md) gained
  a rung above all six for it.** Making a wrong call impossible to write outranks asserting that
  it does not happen, because no rung below can bind a call nobody made — and this project has
  now twice found a defect sitting under a document that was never wrong. What is then checked is
  that it stays unconstructible, and that is a script with a self-test.
- **The gate pins rustc error codes**, deliberately. Accepting any compile failure would read a
  renamed method as a pass; pinning turns a toolchain bump into a cheap false red instead, and
  the toolchain is pinned in `rust-toolchain.toml` so that can only fire on a deliberate bump.

*Task 7.*

- **A non-finite framing is refused, not trusted and not substituted for.** The reasoning, and
  the counter-saturation argument that corrected it, are in task 7 and in
  [runtime.md](../runtime.md).
- **The refusal happens before any mutation**, so a refused frame costs the application a frame
  and never the one on screen. A stream half-cleared by a refused framing would leave `frame()`
  returning something that is neither the last frame nor this one.
- **The extent is not checked with the transform.** A zero dimension draws nothing and poisons
  nothing; it is a different question and is left open deliberately rather than answered in
  passing.
- **A refusal names which part disagreed** — the linear part or the translation — following
  `SurfaceRequirements::accept`, which refuses by naming the field rather than by `!=`.

*Task 6.*

- **`WARM-4` and `WARM-5` are asserted against the suite's own backend, not against wgpu.** Both
  are claims about the ordering of `Backend` calls and about a per-frame counter; neither needs
  pixels. Asserting them through wgpu would make two load-ordering criteria depend on a device
  being present in CI, which is the dependency the whole command-stream design exists to avoid.
- **Their code half is a `script`, not a `judgment`.** The blind author proposed judgment, having
  correctly found that no test can enforce either row — a test sequences the calls it then
  asserts over. The stronger fact is one it could not see: the runtime holds a `Backend` nowhere
  a non-test path reaches, so the wrong build is unconstructible rather than unobserved.
  [testing.md](../testing.md) ranks a script above an agent's attention, and `DRAW-8` had already
  set the precedent here.
- **The gate skips inline `#[cfg(test)]` blocks by brace depth, not by stopping at the first
  one.** A scanner that stopped reading there would leave a hole shaped exactly like the thing it
  refuses; the self-test plants a backend held *after* an inline test module and requires it to
  fail.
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

*Task 5.*

- **The plan is built at install and the frame only fills it in.** *A draw is a function of the
  puppet, not of the pose* stops being a rule somebody has to remember: there is no place in
  `record` where a per-frame decision about what to emit could be made without first abandoning
  the structure. `DRAW-15` and `DRAW-16` fall out of it.
- **A `Draw` carries the mask part's triangles as well as its placed vertices**, which is a field
  added to `MaskEntry` since the surface was declared. Vertices alone do not say what a mesh
  covers, and the bounding box — the alternative, which needs no index buffer — agrees with the
  four square fixtures and over-admits on every mesh that is not a rectangle. The copy costs a
  mask part's index count per frame and nothing per drawn part.
- **`covers` assumes no winding.** A point is inside a triangle when the three half-plane signs
  do not disagree, which admits both windings and the edge. A rule reading one winding admits
  nothing on a mirrored part, and a mirror is an ordinary thing for a rig to carry.
- **A node kind's role is an exhaustive `match`, not a `matches!` chain.** `role` and
  `drawn_mesh` list every variant of `NodeBody`, so a kind added to the format fails to compile
  here rather than silently drawing nothing — the shape S4e's review asked for and the reason a
  defaulting arm is worse than no arm.
- **`record` grows its target-bounds buffer if the caller skipped `reserve_for`.** An allocation
  is a slope and a frame that panics is a cliff ([I2](../invariants.md)); `CNT-5` is what keeps
  the reserved path the one that runs.
- **Targets are numbered per frame, not per puppet.** Each puppet's plan counts its buffers from
  one and `record` shifts them by what the frame has already opened, so two puppets in one frame
  cannot collide (`SURF-4`).
- **`Runtime::resolved` is a new crate-internal accessor.** The render stage builds its plan from
  the tree, the masks and the textures **as the install already resolved them**, rather than
  resolving them a second time from the stored form. It stays `pub(crate)`: a public route to
  the resolved form is a public route to the indices [I3](../invariants.md) keeps out of a file.
- **The full mask list is resolved here, not in `resolve.rs`.** `ResolvedNode::mask` holds only
  the first entry and its own comment defers the list to this stage, so `PreparedPuppet` resolves
  all of them and `masked:two` and `masked:inverted` have something to read.
- **`render/shapes.rs` is kept rather than deleted.** The acceptance suite's `DRAW-8` names it as
  where the structural half is checked — that `PosedTree` offers the two guarded quantities and
  no route to the unguarded pair — so deleting it would delete half a criterion.

**Contradicts docs:**

**Everything raised so far is routed and fixed.** Kept as a list because `finish-cycle` reads
this slot, and because *what a document got wrong* is worth more at the end of a cycle than *that
it is right now*.

| What was wrong | Where it went |
|---|---|
| `platform.md` listed heap allocations among what the runtime reports headlessly; the runtime structurally cannot, and GPU resource creations and bytes uploaded are the backend's | Its table is regrouped by **what must be present to count each quantity**, which is what decides where a thing can be asserted |
| `CNT-1` conflated *no real GPU* with *no backend in the process*; `CNT-2` asked for a comparison with counting disabled, which cannot exist | Both rewritten, each with a **Wrong test** clause — the failure was an implementer satisfying the row by building what the design forbids |
| `runtime.md` did not say whether compositing a pass back is a draw and a state change, nor what an offscreen target's *used region* means | Both in its definition table: it is a draw, and *used* is the bounding box of what was drawn, not the allocated extent |
| `runtime.md` justified the warm-up with a configuration first reached minutes into a stream, which no-culling and install-flattening now foreclose | Corrected in place; the rule is unchanged and stronger |
| **No document gave a unit for a node's `rotation` or a joint's `angle`**, and the runtime and a test had each picked a different one | `format.md`: every angle in a puppet file is in **radians** |
| `DRAW-14` asked for a comparison against an otherwise-identical sibling and named no fixture that could supply one | Criterion and test corrected — it compares the **blend component** |
| `WARM-3` said *nothing extra* loosely enough that its own test author read equality into it | Now says **no larger** in terms |
| `grouped` was built assuming an opacity binding replaces rather than multiplies | Fixture corrected, and it is now strictly harder than before |
| `masked:reference-removed` shipped without the expectations its test reads | Fixture builder corrected |
| `platform-acceptance.md`'s `WARM-4` and `WARM-5` carried a `test` half only, and neither is enforceable by a test — each sequences the calls it then asserts over | Both rows now `test`, `script`, each naming the wrong build the script sees and the test cannot |
| `render.rs`'s module comment said every body was `unimplemented!()` "so every test here fails", and that the fixture corpus was unbuilt. Both false since tasks 4 and 5, and the first tells the next blind author to read a pass as a fault | Corrected in place, and it now names which fixtures `platform-acceptance.md` still marks unbuilt and what stands in for each |
| **This document contradicted itself about `WARM-4` and `WARM-5`** — task 6 said they could not be written before a real backend, *Deferred* said they already were, and neither was true | Both corrected. Recorded because the shape generalises: a status slot and a deferral slot drifting apart is invisible while nobody reads both in one sitting |
| **`runtime.md` stated the framing rule as behaviour alone**, which a refusal nobody reads satisfies — and did: a discarded refusal plus an ordinary `record` appended to the frame that was supposed to stay whole. The document was never wrong, which is why nothing caught it | Task 8. `runtime.md` now states the structural rule beside the behavioural one, so a build that simplifies back is a documented regression rather than a silent one |
| `invariants.md`'s **I2** *Checked by* line said `test` only; the non-finite-framing route to it is checked by a test **and** a script. `I4`'s line was corrected for the same drift earlier this cycle | Corrected. The invariant's own statement is untouched |
| **`runtime.md`'s own new rule named the wrong mechanism**, written this cycle and caught by the blind pass before it was a day old: *estimated shaded pixels* is an integer, the float-to-integer cast **saturates**, and a NaN therefore reports **zero** rather than a NaN. The conclusion survived; the reason did not, and the NaN turned out to be the dangerous case precisely because zero reads as healthy | Corrected in place, in the criterion row and in the test, with the asymmetry stated. Measured with a three-line program rather than reasoned about |
| Nothing says what `record` does after a refused `begin_frame`. It **appends to the frame that was supposed to stay whole** — six commands become twelve on `rigged` | Task 8. `SURF-6`'s survival claim holds only for a caller that reads the `Result`, which is the gap that task closes |
| *frame number*, *frame count* and *frame counter* were three names for one thing, and the last of them sat one word from *per-frame counter*, which is a different thing entirely. **`frame` and `framing` had reached code and a settled design document with no [vocabulary.md](../vocabulary.md) row** | Settled by the owner 2026-12-05: **frame**. `vocabulary.md` now carries *frame*, *frame number* and *framing*, and the renames went through documents, comments and tests in one change, as that document requires |
| **The declared `Backend` surface could not be implemented.** Task 2's contract was verified by `render/shapes.rs`, which compiles the shape of each *criterion* — and no criterion needs pixels, so nothing ever compiled the shape of a backend that draws. Nine things a renderer cannot do without were absent, and each was found by hitting it | Added, all load-path reads: `PreparedPuppet::uvs(node)` and `triangles(node)` (a draw carries neither a sampling coordinate nor an index, and both are puppet data that must not ride on a frame); `vertices_per_frame()` and `triangles_per_frame()` (a backend sizes its own buffers for the same reason `reserve_for` does); `offscreen_targets()`; `prepared_handles()` (a draw names its configuration by an opaque handle, and nothing mapped a handle back to the state it stands for); `installed()` and `Frame::installed(handle)` (a `PuppetHandle` is a position in the record order and resolves nothing, so a backend holding two puppets' textures could not tell whose draws it had — and `BackendRefused::NotPrepared` was unanswerable); `Frame::triangles(span)` (a `MaskEntry` carries a span of triangles with no accessor to read it, where `geometry` has one) |
| **The resource-creation counter had no written definition at all**, which is sharper than it was first reported as: the finding quoted `runtime.md` as saying *every object the device allocates*, and that phrase is nowhere in it. Its definition table carried state changes, estimated shaded pixels and puppet load steps and stopped — while `CNT-7` requires every counted quantity to have a written definition and a fixture pinning it by hand. So the one counter `I5` rests on was the one with nothing to derive a figure from | **Routed and fixed.** `runtime.md`'s definition table now carries it: **durable** device objects, with the per-submission command encoder and command buffer named as not durable and the reason given — a counter including them makes zero unreachable and `I5` unassertable |
| **Task 10's gate text contradicted `runtime.md`'s settled convention**, and would have failed a correct build. It asked for *colours matching the source artwork rather than washed out or over-dark*; the frame is linear light, an X11 compositor reads encoded values, and *The frame has one convention* says outright that the compositor row cannot be converted away — white at half alpha reaches the desktop as 128 against the capture route's 188 | **Routed and fixed, before the gate ran rather than after it misfired.** Task 10 now asks only about structure, says the dark window is correct and why, and names what it does **not** settle — colour fidelity and alpha-edge cleanliness, both measured on the capture routes by the transparency spike and both confounded here by the very mismatch the gate would have been judging. A gate that needs a warning to interpret is a defective gate, so the warning was replaced rather than added to |
| **`PreparedPuppet::of` did not read a part's texture coordinates at all**, so nothing in the runtime knew that a stored uv is in the texture's *authored* pixel space while the payload is the **crop** of it (`TEX-4`), nor that a texture flip has to be folded in somewhere | Both are now derived at install, in `PreparedPuppet::derive_sampling`, which is where they cost one pass over the mesh instead of a branch per vertex per frame |
| `runtime.md`'s *peak of two puppets resident*, which `WARM-5` cites, is reachable by no assertion — resident bytes is a budget in `platform.md` and not one of its counted quantities, so it is observable only in the soak | Stated inside the `WARM-5` row rather than left to be rediscovered. The decision of whether to count it is S6's |
| **`DRAW-12`'s gate half cannot pass against this build, and its *what counts as wrong* is what this build does.** `masked:composite` and `masked:members` render **byte for byte identically** — measured, at 720 pixels square, with the capture in `target/gate-s5/`. The row expects a seam in the second where the mask's **partial alpha** is applied twice; a restriction here is hard-edged coverage, `coverage_fragment` writes `1` and never samples the mask part's artwork, so applying it once and applying it twice are the same multiplication by one. The row rests on a soft-edged mask and no fixture carries one | **Not routed and not fixed** — whether a mask restricts by its artwork's alpha is a design question, not an implementer's. The viewer is what made it visible, which is the only thing task 10 claims. Task 9 recorded *a mask part's own texture is uploaded, because a soft-edged mask restricts by its artwork's alpha* as an assumption; the shader does not sample it, so the upload is currently for nothing |
| **Task 10's gate asks for a `multiply` part darkening what is beneath it, and no fixture puts one over anything.** `rigged`'s face part is the corpus's only `multiply` part and it is the **first** draw into its composite's buffer, which is cleared transparent — so under task 9's opaque-backdrop assumption it composites to colour zero and reads as a black square at its own alpha. `render-variety`'s `multiply` is on a composite, and that fixture cannot be looked at (below) | **Not routed.** The bullet is marked unanswerable in task 10 rather than answered against a picture that would read as a fault. What it wants is a fixture with a `multiply` part over opaque content, which is a corpus addition and nobody's to make while the gate is open |
| **`render-variety` cannot be looked at.** Nothing is culled, and its overflowed part is **2.4e31** units across once the three nested scales have composed — the tree stage's fallback keeps every coordinate finite, which is correct, and finite is not small. That part therefore covers the surface under every framing there is and everything else is sub-pixel beneath it | **Not a defect and not routed as one.** The fixture is being exactly what it was built to be. Recorded because *the fixture that carries every hard case at once* reads like the obvious one to show a person, and it is the one fixture that can show them nothing. The viewer's default is `rigged` for this reason |
| **`platform-acceptance.md` says a fixture introduced there "will not be seen by the fixture-catalogue check, which reads `puppet-acceptance.md` and `deformation-acceptance.md` only", and asks for the check to be changed in the same change that first generates one.** Both halves are false: `scripts/docs-check.sh` has read `platform-acceptance.md` since the render corpus landed, and its own comment says so and says why. The paragraph now instructs the next author to make a change that was already made, three lines under a table whose rows it describes as unwatched | **Not routed and not fixed** — it is prose in a requirements document, which is `doc-writer`'s to edit and not an implementer's. Found by adding `legible`'s catalogue row and then checking whether the row was needed at all. It is: the walk does read the file, and without a row the pair is reported as debt |
| **The fixture `masked` cannot show a restriction**, although it is the fixture named for one: its unmasked `control` part has the same geometry and the same texture as the masked one and draws after it, so the picture is identical whether the mask restricts or not. The structural assertions read the command stream and are unaffected | Stated in task 10's gate list, which now names `masked:composite` and `masked:inverted` for the two halves a person can see |

**Outstanding, and what a fresh session should route:**

**Deferred by the owner on 2026-12-06**, the entries below marked *deferred*: the finish review
raised each as an assertion that does not assert what its name claims, and the ruling is that a
working tool comes before hardening one. They are recorded rather than closed so that the
session that measures, or the one that chases a regression these would have caught, finds the
gap already written down instead of rediscovering it. Nothing here is a defect in the build.

- **A mask naming the reserved identifier has no fixture, so nothing guards the crash it
  caused.** *Deferred.* The validator accepts a mask entry naming identifier zero — the file
  loads and saves — and `PreparedPuppet::plan_masks` drops the unresolvable entry, leaving the
  node unmasked. Taking `masked` from the **stored** list instead declared a masked
  configuration with no mask entry behind it, so the backend bound a pipeline expecting a
  restriction's bind group and never set one, and wgpu refused the submission: a file traded
  between strangers taking the player down mid-frame, which is what [I2](../invariants.md)
  binds every failure path against. The reasoning is in `state_for`'s doc comment and the fix is
  there. What is missing is an **accepted** fixture carrying such a mask, so
  `every_rendering_fixture_submits` sweeps a corpus in which the case does not occur. Closing it
  is a `rigged:<change>` variant and an `Expect::Accepted` row.

- **`resource_creations` is a hand-kept tally, and the presenting path creates a view per
  frame.** *Deferred.* `WgpuBackend` adds a literal figure at each creation site rather than
  observing wgpu, so a creation added later without its increment is invisible to the counter
  that is supposed to see it. Beside that, `submit` calls `create_view` on each acquired
  swapchain texture — a resource created inside the frame loop, exempt only by not being
  counted. `WARM-1`'s zero is asserted on the **offscreen** path, which is what task 9's *done
  when* names, so [I5](../invariants.md) is unasserted on the one path Live will actually use.
  The per-frame view is under *Deferred* already with the cache that closes it; the tally is
  the new half, and the honest statement of both is that the counter is a claim the backend
  makes about itself.

- **`LOOP-2` and `LOOP-3` compare numbers that are equal by construction.** *Deferred.*
  `lookup_iterations` increments by one per drawn part and `mask_lookup_iterations` by one per
  masked node, so each total **is** an item count whatever the code between the increments
  does. The criteria assert equality between fixture pairs chosen to hold the item count fixed,
  and that equality therefore holds for a reason unconnected to what the rows are about: a build
  that scanned the texture list per part would increment identically unless whoever wrote the
  scan also instrumented it. The wrong build these rows name is **not** caught. What would catch
  it is an iteration count the lookup itself cannot avoid raising — the index operation
  counting, rather than the loop around it.

- **`reference` and `stress` carry no blend mode, no opacity and no masked composite.**
  *Deferred.* `rigel-workload` emits deformation and transform bindings only, and nothing in it
  writes a blend mode or an opacity; the masks it generates are part-on-part. `WARM-1` names
  those two workloads and asks for a window driving every parameter to both ends, *opacity-driving
  parameters included* — so on the workloads that carry the budget it drives none, and only
  `late-blend`, a hand-built fixture with a single such node, supplies any of the configuration
  space at all. This is the blend-and-mask half of a gap
  [plan.md](plan.md) already records for opacity under *The workloads carry no opacity binding*;
  the generator dimension that closes one closes all of it.

- **[puppet.md](../requirements/puppet.md)'s mask section contradicts itself, and the section is
  `[decided]`.** Its heading and its binding clause say a mask restricts *by another part's
  **evaluated geometry***, which is what this build does — `coverage_fragment` writes a constant
  and never samples the mask part's artwork. Two clauses later the same section reasons about
  *where the mask has **soft edges*** and the members' overlap applying *the mask's **partial
  alpha** twice*, and says the two forms agree *only for a hard-edged mask*. **Partial alpha
  cannot come from geometry**; it can only come from the mask part's artwork. So the section
  describes two different features and `DRAW-12`'s gate was written against the second one.
  **This is the owner's**: whether a mask is a hard-edged region or a soft-edged alpha stencil
  changes what the software is and how masking feels to a rigger, and it is not an implementer's
  to settle. Until it is settled, `DRAW-12`'s gate half cannot be answered, `masked:composite`
  and `masked:members` are byte-identical, and the mask artwork `PreparedPuppet::textures`
  uploads is dead weight.

- **`Backend::configure` is unreachable from the presenting path**, so `CONV-5`'s refusal is
  asserted and never exercised. The offered `SurfaceRequirements` can only be built from
  `Surface::get_capabilities`, which needs the adapter, and `WgpuBackend` owns that privately —
  the viewer had nothing to hand it and so does not call it. `size_for` configures the surface
  with the pinned values either way, so nothing is unpinned; what is missing is the host's route
  to *discover a surface it must refuse*. Closing it is an accessor on the backend, and it is
  Live's question rather than the viewer's.
- **The wgpu restriction agrees with `Restriction::admits` texel for texel, and nothing asserts
  it.** Found by reading `masked:inverted`'s L-shaped hole off a capture and then reading the
  same shape out of the command stream — the second mask entry explains it exactly.
  `tests/adapter.rs` asserts only that the inverted pair lands at opposite ends, which is much
  weaker and is what it says of itself. The stronger assertion is cheap and belongs with the
  adapter test; it was left out as scope.
- **`docs/stack.md`'s *Workspace* table does not list `rigel-wgpu`.** The crate has existed since
  task 9 and the table that says what each crate owns stops before it; a reader taking that table
  as the index would conclude the backend is inside `rigel-runtime`, which is the one place the
  gate forbids. The viewer's own run command — `cargo run -p rigel-wgpu --example viewer` — has
  no home in *Running locally* either.
- **`record` is private, not absent.** `SURF-7` binds callers *outside* `rigel-runtime` — both
  applications and the whole acceptance suite — and nothing stops the crate's own later code from
  recording without beginning a frame. Stated in the row rather than left implied. Closing it is
  a crate-internal change and is not urgent.

- **The non-finite framing transform is ruled on and is now task 7** — `begin_frame` refuses.
  The reasoning, including the counter-poisoning argument that was not visible when this was
  first raised, is in that task.
- **Nothing in a design document says that *preparation* is load-path work.**
  [evaluation.md](../evaluation.md) says **install** never runs on the frame thread of a puppet
  already being displayed; `WARM-4` asserts about **preparing**, and `Runtime::install` and
  `Backend::prepare` are separate steps. The obligation on preparation is stated in
  `backend.rs`'s doc comment and in the criterion, which cite each other. A provenance defect
  rather than a soundness one, and the amended row and the script now both state it.
- **Nothing defines *the swap* that `WARM-5` turns on.** No replace entry point is named in
  `platform-acceptance.md`, in [runtime.md](../runtime.md) *Loading never disturbs what is
  already there*, or in the render stage's vocabulary, so the test had to define it. **This is
  the one of these that can make a passing test meaningless**: if a replace path is later built
  where the runtime owns the swap, `WARM-5` keeps passing against a sequence no build performs,
  and a green test and an uncovered path look identical from outside. Wants one sentence in
  [runtime.md](../runtime.md) naming the replace as an ordered step — loaded, installed,
  prepared, recorded in place of, released.
- **`WARM-5`'s *a changed file* is undefined.** It reads most naturally as the same puppet
  edited and re-saved to the same path, which is what a streamer re-saving from Studio does, and
  the corpus has no such pair — `rigged:<change>` variants are different files differing by one
  change. The test uses `rigged:masked-pair` and says so; if the row means same-path-rewritten,
  nothing covers it.
- **`WARM-4`'s *no frame is skipped* is undefined.** Read as the frame number advancing by
  exactly one per presented frame plus every recorded frame reaching `present`. `LOOP-5`'s *the
  frame number still advances* is the nearest definition; a cross-reference would settle it
  without adding one.

**Traps:**

*Task 11.*

- **A mask's shape is its mesh, never its artwork.** `coverage_fragment` in `draw.wgsl` writes
  `1` for every fragment the mask part's triangles cover and samples no texture, so a mask part
  whose artwork is a circle on a transparent field restricts by its **square**. The obvious
  design — a round mask, for a round hole — would have produced a square hole and read as a
  backend fault. Read the shader before authoring a mask's artwork; it is the same finding
  `DRAW-12` is stuck on, arriving from the fixture side.
- **Only `0` and `255` survive the window's encoding mismatch.** The frame is linear light and an
  X11 compositor reads encoded values, so a colour picked to look right in sRGB arrives darker
  and differently saturated — `200` becomes about `147`. A palette chosen by eye in a design tool
  would have to be re-judged on the capture, once per colour; a palette of saturated primaries
  and secondaries is invariant and needs judging once.
- **This machine has `xwd` and no image converter** — no `convert`, no `magick`, no `xdotool`.
  The capture route is `xwininfo -root -tree` to find the window by title, `xwd -id`, and a
  parser that writes the PNG with nothing but the standard library. Worth knowing before
  planning a capture around `imagemagick`.

*Task 10.*

- **An L-shaped hole in `masked:inverted` looks exactly like a backend bug and is not one.** The
  fixture carries a **second** mask entry, not inverted, whose square overlaps the first — so the
  union excludes the veil minus that overlap. Most of an hour went into the wgpu path, the
  shader's fullscreen fold triangle and the index base before the command stream was read, where
  `Restriction::masks()` shows both entries at once. **Read the stream before the shader.** The
  stream is what the GPU is being asked to draw, and it is three lines to print.
- **`pkill -f 'examples/viewer'` kills the shell that launched it**, because the pattern matches
  that shell's own command line. A capture loop dies after its first fixture with no output and
  an exit status that reads as the viewer crashing. Kill by recorded pid.
- **`xwd -id <window>` keeps the alpha channel and `scrot` does not.** `scrot` captures the
  desktop *composite*, so a transparent window arrives blended over whatever is behind it — which
  for a gate about structure is noise, and which also puts whatever the person was doing into the
  capture. `xwd` on the window id gives the buffer the backend presented, converted by nothing.
- **A fit over *everything the puppet draws* is dominated by one absurd node.** It is the obvious
  framing to write and it is correct; it is also how `render-variety` turned into one checkerboard
  filling the window with no hint that anything else existed. The diagnosis was a three-line dump
  of each drawn node's own box, which named the culprit immediately.

*Task 9.*

- **`target` is a WGSL reserved keyword.** A uniform named `target` fails shader compilation with
  *name `target` is a reserved keyword*, which arrives as a wgpu validation panic at
  `create_shader_module` rather than at build time — so it looks like a device problem and not a
  typo. The declaration is now `drawn_into`, with the reason beside it.
- **`png` 0.18's `Decoder::new` wants `BufRead + Seek`**, so a `&[u8]` does not satisfy it and the
  error arrives as four unsatisfied trait bounds on methods rather than one on the constructor.
  `std::io::Cursor` is the answer.
- **`Vec::reserve_exact(n)` reserves for `len + n`, again.** The trap task 5 recorded for the
  stage's buffers applies unchanged to the backend's staging buffers, which hold the last frame's
  bytes when `size_for` runs. Same fix, same shape, and it would have shown up only as an
  allocation inside the measured window.
- **A pipeline layout may have a hole.** `bind_group_layouts` is `&[Option<&BindGroupLayout>]` in
  wgpu 30, so the fold pipeline declares group 0 and group 2 with `None` between them, rather than
  binding an artwork group it never samples. Reading the vendored source settled this; guessing
  would have produced a bind group chosen for no reason, once per mask entry per frame.
- **wgpu's noop device runs the whole of wgpu-core's validation.** It was worth knowing early and
  it is not obvious from *executes no render or compute passes*: descriptor validation, bind group
  compatibility and buffer sizing all fire, and the shader keyword above was caught by it. What
  the noop device cannot say is whether a driver turns well-formed calls into texels, which is why
  `tests/adapter.rs` exists.

- **A `Frame` that borrows both the stage and the pose cannot be captured.** The first shape
  tried had `Draw` holding `&[[f32; 2]]` from the pose and `BlendMode` from the pose's buffer,
  which makes the stage's own command buffer self-referential and makes every cross-frame
  comparison criterion — `SURF-3`, `CNT-2`, `CONV-4` — unwritable. Spans into the stage's
  buffers are what make the stream plain data.
- **`#[derive(Clone)]` does not count as a read for dead-code analysis**, so a view type whose
  accessors are all `unimplemented!()` warns on its one private field. Each such field carries an
  `#[allow(dead_code)]` with the task that removes it named in the comment beside it.

*Task 5.*

- **`Vec::reserve(n)` reserves for `len + n`, not for `n`.** A sizing helper that passes the
  required total to `reserve` leaves a buffer short whenever it already has capacity, and the
  failure shows up only as an allocation inside the measured window — a `CNT-5` failure a long
  way from its cause. `reserve` here compares against **capacity** and calls `reserve_exact` with
  the difference from **len**.
- **The bounding-box accumulator cannot start at zero.** A box that starts at the origin reports
  a used region reaching back to it for any pass whose content is elsewhere, and silently inflates
  *estimated shaded pixels*. It starts at infinities and `Bounds::settled` turns an untouched one
  into a zero rectangle at the point it is emitted, so no command ever carries an infinity.
- **`-0.0 + 0.0` is `+0.0`, and it does not matter.** Placing a vertex under an identity framing
  changes the sign of a negative zero, which `CONV-8` compares with `assert_eq!` — and `-0.0 ==
  0.0` under `PartialEq`, so the comparison holds. A bit-wise comparison there would fail against
  a correct build, which is `CONV-2`'s warning arriving from a direction it did not name.

**Assumptions:**

*Task 11.*

- **Hue plus shape is enough redundancy for the common colour-vision deficiencies.** The palette
  was chosen so that no overlap is red against green and so that the mask pair differs in shape
  before it differs in hue, which is the standard advice; it has not been put through a
  simulator, and nobody with a deficiency has looked at the capture. The owner is the one person
  who can settle it, by looking.
- **The owner's image viewer shows an empty texel as white**, which is task 10's assumption
  unchanged and is why the group's white backdrop may be invisible. Nothing in the picture
  depends on it: the backdrop exists so that both members fade over a known colour, and seeing
  it is a bonus rather than the point.
- **A gate fixture is allowed to carry what no criterion reads.** `docs/testing.md` orders the
  verification ladder and says pictures are the gate's, but nothing states that the fixture
  corpus may hold an entry only the gate reads. The alternative — making the pair satisfy a
  criterion too — is what produced the fixtures that cannot be looked at.
- **The layout's separation is enough at the viewer's own fit.** The viewer scales a puppet to
  about nine-tenths of the shorter side, so a cluster's size on screen is the viewer's policy
  and not the puppet's. At a very different fit the clusters stay separated — the gaps are in
  puppet space — but a part could become too small to name.

*Task 10.*

- **A fit to what the puppet draws is the framing a person wants**, rather than a fixed scale or
  one the window's shape stretches. No document says what a viewer should frame to, because
  framing is deliberately outside what the runtime owns and no application exists yet to own it.
  What the fit must not do is settled — no flip, no origin the runtime decided — and that half is
  asserted.
- **A window of 720 pixels square is big enough for a person to judge structure on.** Arbitrary,
  and the window resizes.
- **The capture is honest about what it is.** `xwd` returns the buffer with alpha; an image viewer
  showing transparency as white renders a half-transparent black as grey. Nobody has checked that
  the owner's viewer does that rather than compositing over a checkerboard, and the two read
  differently.
- **Wall-clock elapsed time is the right timestep for a viewer**, clamped to a tenth of a second
  so that a dragged window or a breakpoint does not hand the evaluation pass an interval no rig
  was authored against. Nothing in the documents rules on a host's pacing.

*Task 9.*

- **A stored texture payload is a PNG.** Nothing in `docs/format.md` was read to confirm it; the
  fixture builder and the workload generator both write PNG, and `TextureRecord::payload` is
  documented only as *the stored bytes, exactly as the archive carries them*. Anything that does
  not decode becomes a transparent texel, so a second encoding arriving later is a blank part
  rather than a crash — but it would be silent.
- **A composition is drawn as a quad over its whole target**, rather than over the used region the
  `Compose` carries. The buffer's unwritten texels are transparent and composite as nothing, so
  the two agree; the used region is the counters' quantity and is not read here.
- **A blend mode's backdrop is opaque.** `multiply` and `screen` are the premultiplied
  Porter–Duff forms taken at `αb = 1`. Over a transparent backdrop they differ from the full
  separable formula, which no fixed-function blend can express in one pass. No criterion asserts
  either, and `DRAW-12`'s and `CONV-6`'s value halves are a person's.
- **The viewer's window will look dark on an X11 desktop** and that is correct. See *Contradicts
  docs*.

*Task 7.*

- **A refusal must name which part of the transform disagreed.** [runtime.md](../runtime.md) says
  only *refused*; the house pattern and `FramingRefused`'s shape make naming the obvious reading,
  so `SURF-6` asserts it. If naming is the declared surface's courtesy rather than the
  requirement's demand, the row is slightly stronger than what it traces to.
- **Which part is named when both are non-finite is unspecified**, so nothing asserts it. The
  table carries one non-finite component at a time.
- **Non-finite means both infinities as well as NaN**, which is the plain reading of the word and
  of `is_finite` — and the saturation finding shows the two behave quite differently downstream.

*Task 6.* Each is recorded in the test that rests on it, not only here.

- **`rigged:masked-pair` is *a changed `rigged`*** for `WARM-5`'s purposes — a `rigged:<change>`
  fixture being `rigged` with exactly one change. Chosen among them because its change shows in
  the **command stream**: a second mask names a second part, and a part a mask names is not drawn
  (`DRAW-9`), so the two draw sequences differ node for node rather than only in geometry.
- **The swap is the frame boundary** at which the new prepared puppet is recorded in place of the
  old and the old is released. See *Outstanding* — nothing defines it.
- **No frame is skipped** means consecutive frame numbers, plus every recorded frame presented.
- **`WARM-4`'s *draws are unchanged*** is asserted as the full command stream attributed to that
  puppet, not merely the drawn node sequence. The stronger reading held across the arrival.

*Task 5.*

- **A composition back from an offscreen pass is a draw call and contributes a state change**,
  since it binds a pipeline, a texture and a target like any other. Recorded as an assumption
  because no document says so — see *Contradicts docs*.
- **`Restriction::admits` answers a coverage question yes or no**, which is what the hard-edged
  fixtures ask. A soft-edged mask's partial alpha is a claim about values, which this project
  gates rather than asserts (`DRAW-12`).
- **One framing transform places every target in a frame**, offscreen buffers included. No
  criterion needs a per-target transform and `Pass` carries its own extent, so a later divergence
  is additive.

*Task 5.*

- **Nothing guards the framing transform.** The evaluation pass guarantees finite vertices, so the
  only route to a non-finite frame is a non-finite `SurfaceTransform` — which the application
  supplies and no document says what to do with. `DRAW-8` passes because a finite framing over
  finite vertices is finite. Recorded rather than guarded, because inventing a fallback would be
  inventing a rule; the cheap alternative is for `begin_frame` to be able to refuse.
- **A composition's bound texture is the buffer it reads.** The state-change counter treats it as
  a bind distinct from any part's texture, which `docs/runtime.md` implies — *it binds a pipeline,
  a texture and a target exactly as any other does* — without saying which texture.
- **A mask part's own texture is uploaded.** `PreparedPuppet::textures` includes it, because a
  soft-edged mask restricts by its artwork's alpha. No criterion asserts either way.

**Deferred:**

*Task 11.*

- **A fixture with a `multiply` part over opaque content**, which is what task 10's unanswerable
  gate bullet wants. `legible` carries no blend mode on purpose — the three questions it was
  built for are hard enough to read without arithmetic over them — so that bullet is still
  unanswerable. It is a corpus addition and the owner's to ask for.
- **A soft-edged mask**, which is what `DRAW-12`'s gate half rests on. Whether a mask restricts
  by its artwork's alpha is the design question in *Outstanding*; building a fixture for one
  reading would be answering it.
- **The viewer's default stays `rigged`.** Changing it to `legible` would make the no-argument
  run show the legible puppet rather than the reference rig, which is a viewer decision sitting
  inside a gate that is open.
- **Nothing in `legible` moves.** No parameter, no animation, no physics. A still picture is
  what a capture is, and a gate about draw order, a restriction and a group needs no motion;
  `rigged` is the fixture that moves.

*Task 10.*

- **Everything the viewer could be and is not.** No fixture picker, no pan or zoom, no pause, no
  parameter or animation control, no scene. It opens one puppet and performs it. Studio and Live
  delete it, so every one of those is work thrown away twice.
- **Recovering a lost surface.** `BackendRefused::SurfaceLost` is reported to stderr and the
  viewer carries on; nothing reconfigures or re-acquires. That is task 9's deferral unchanged and
  the viewer did not make it urgent.
- **`pre_present_notify`.** winit wants it immediately before presenting, and presenting is inside
  `Backend::present` where the viewer has no window. It is a pacing hint and nothing here measures
  pacing.
- **A capture script in the repository.** The screenshots were taken with a throwaway shell script
  that launches the viewer, finds the window and runs `xwd`. Committing it would be committing a
  tool for a gate that runs once, on a binary that is deleted.

*Task 9.*

- **The per-frame view of an acquired surface texture.** A swapchain image is handed over each
  frame and wgpu 30 offers no way to view it once, so the presenting path creates one object a
  frame where the offscreen path creates none. `WARM-1` is asserted on the offscreen path, which
  is what task 9's *done when* names. Closing it wants a small cache keyed on the acquired
  texture's identity, and is worth doing when the player's budget is being measured rather than
  now.
- **Mipmaps, filtering choices and texture compression.** One mip level, linear filtering,
  `Rgba8UnormSrgb`. *Textures reach the GPU however the counters say* leaves this to measurement
  and there is nothing to measure yet.
- **Anything that resizes while presenting.** `size_for` reconfigures the surface and replaces
  every target, and nothing yet calls it from a resize event — the viewer is where that lands.
- **A device lost, and recovery from one.** `BackendRefused::NoDevice` is returned where it is
  detected; nothing re-acquires.

*Task 5.*

- **The counter ceilings, the baseline file and the soak.** S6's, unchanged.

- **The wgpu implementation of `Backend`, and the noop device**, which are task 9. Nothing in
  this crate names a graphics library yet.
- **`tests/counters/`**, which `platform-acceptance.md` says does not exist yet. Task 3's, with
  the rest of the suite.
- **A headless `Backend` for tests.** `render/shapes.rs` shows one is implementable from outside
  the crate, which is the property that matters; shipping one is task 9's call once the noop
  device is in.
