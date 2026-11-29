# Feature: the evaluation pass

**Branch:** `feature/s4-evaluation-pass`
**Phase subsystem:** S4 in [plan.md](plan.md)

`rigel-format` can read, validate and write a puppet, and `rigel-workload` can generate one at
any scale the budgets name. Nothing poses one. This feature builds the pass that turns channel
input into a posed tree, in the order [evaluation.md](../evaluation.md) sets, with every sum
taken in an order the data fixes rather than one a collection's iteration decides.

Done when a generated puppet evaluates to a posed tree for given channel input; the order is the
specified one and is asserted against hand-derived expectations rather than against the
implementation; physics reads backwards exactly once and cannot run away; a stale binding
contributes nothing; and the name-resolution counter is zero.

> This file lives only on its branch and is deleted in the last commit before merge. It exists
> so a session that has never seen this work can pick it up from this file alone — and so an
> implementer with no other context can be briefed from it. Strip anything that stops serving
> either. Git holds the history.

## Status

**Current task:** 1 — close the keypoint questions. Nothing is built yet.
**Blocked on:** nothing.

---

## Assignment

### Goal

Turn a loaded puppet and channel input into a posed tree, in
[evaluation.md](../evaluation.md)'s order, deterministically and with no name resolution in the
frame loop.

### Out of scope

- **Rendering.** S5 owns the command stream and the wgpu backend. This feature produces a posed
  tree — transforms and per-vertex offsets — and draws nothing. Stage 7 of
  [evaluation.md](../evaluation.md) is not this feature.
- **The counters and their baseline.** S6. The one counter this feature owes is
  name-resolution-is-zero, because it is the enforcement of [I3](../invariants.md) rather than a
  performance measurement.
- **The cross-platform determinism tolerance**, still `[open]` in
  [puppet.md](../requirements/puppet.md). Every `DET` criterion is per-platform bit-exact, so
  nothing here needs the figure. Do not invent one.
- **Composition modes.** `[open]` in [puppet.md](../requirements/puppet.md), and deferred until
  there is evidence. The stored form already carries the mode field; this feature implements the
  one defined value and must not add a second.
- **Scene-level lost-source policy.** Whether loss is per source or per puppet is `[open]` and
  belongs to the scene. The puppet-side behaviour — rest at neutral — is in scope; deciding what
  counts as lost is not.
- **A third parameter axis.** Settled 2026-11-29: a parameter is one- or two-dimensional and
  stays that way. See *Decisions*.

### Doc set

Read these and no others.

- `CLAUDE.md` — current state and invariants
- [vocabulary.md](../vocabulary.md) — **load-bearing**. This feature's prose is full of terms
  this document governs: *track*, *binding*, *keypoint*, *deformation*, *handle*, *rest pose*,
  *neutral keypoint*, *bob*
- [invariants.md](../invariants.md) — **I3** binds the frame loop: resolved handles, never
  names. **I5** forbids resource creation in it. **I2** is why a non-finite state must never
  reach geometry
- [evaluation.md](../evaluation.md) — **the specification for this feature.** Every section is
  `[proposed]`, which means in force, not pending
- [format.md](../format.md) — what a binding, a keypoint, a track and a physics node contain
- [puppet.md](../requirements/puppet.md) — the requirement the criteria trace to. Its
  determinism section states three distinct claims and is precise about which is promised
- [puppet-acceptance.md](../requirements/puppet-acceptance.md) — sections **O**, **P**, **Q**
  and **R**, plus `MAP-1`–`MAP-4` and `ORD-1`
- [runtime.md](../runtime.md) — the runtime's boundaries and what a counter is
- [concerns/performance.md](../concerns/performance.md) — *The frame loop* and *Physics timing*
- [concerns/security.md](../concerns/security.md) — *Physics, tracks and the limits they need*
- [testing.md](../testing.md) — the harness, and the nested-test-directory trap

### Acceptance criteria

From [puppet-acceptance.md](../requirements/puppet-acceptance.md). Referenced, not restated —
read them there.

| Section | Criteria | What it covers here |
|---|---|---|
| **O** | `DET-1`–`DET-6` | Bit-exactness on one platform, order independence, and the hand-derived expectation that keeps `DET-1` honest |
| **P** | `CHAIN-1`–`CHAIN-4` | The deformation model: mesh groups and chain deformers as producers of offsets |
| **Q** | `PHYS-1`–`PHYS-10`, `TRACK-1`, `TRACK-2` | Physics as a node that reads backwards once, and what a track is |
| **R** | `ADD-*`, `CLAMP-*`, `INTERP-*`, `END-*`, `LOST-*`, `UNF-1`, `LONG-1`–`LONG-3`, `ORD-1` | The evaluation half of the animation shape. `LONG-4` is already met by S3 |
| — | `MAP-1`–`MAP-4` | Channel mapping: a channel reaches its parameter through a response curve |

**`DET-4` is the one that makes the rest mean anything.** It asserts against an expectation
derived by hand from the specified order, not from the implementation. Without it `DET-1`
establishes only that the build agrees with itself.

**`LONG-1` and `LONG-2` have their fixture already.** `long-animation` is generated, validates
and loads; S3 asserted that much and nothing more. Playing it is this feature's.

### Concern criteria

These are specifications for this work, not checks to run afterwards.

From [concerns/performance.md](../concerns/performance.md), *The frame loop*:

- Nothing resolves by name or scans linearly; the name-resolution counter is zero and animation
  lookup is independent of animation length.
- Seeking a keyframe is logarithmic in the worst case, and a time jump never scans. A forward
  cursor that walks every keyframe it skipped passes every steady-state test and fails exactly
  on a deadline miss.
- Issuing a playback command or firing a trigger allocates nothing.
- Work per frame is counted by playing state, and held animations have a stated ceiling.
- A looping playhead is wrapped, not accumulated.

From [concerns/performance.md](../concerns/performance.md), *Physics timing*:

- Physics responds exactly one frame after its input, counted in frames, at any output rate.
- A chain lags by one frame whatever its depth — the delay must not accumulate, and the obvious
  implementation makes it accumulate and looks correct on a single pendulum.
- Previous-frame transform storage is allocated at load, swapped rather than copied, and read in
  constant time per node.
- Track evaluations per frame equal the playing tracks, independent of total tracks and of
  keyframes per track.

From [concerns/security.md](../concerns/security.md):

- Physics cannot produce a non-finite or out-of-range value from a finite file. A non-finite
  state resets that node to rest and never reaches geometry — the cliff [I2](../invariants.md)
  guards.
- Animation evaluation is finite for every finite file, including at the representable extremes,
  a zero derivative in a Bézier solve, and a zero-duration loop.

### Already ruled out

- **Composing transforms by multiplying matrices.** [decisions.md](../decisions.md) carries why,
  and [evaluation.md](../evaluation.md) names it as the one most likely to be "fixed" by someone
  who knows graphics. Transforms sum componentwise and the matrix is built once afterwards.
- **Summing in collection order.** Summation is commutative but not associative, and three
  bindings on one node is the ordinary case. Bindings on a node sum in ascending binding
  identifier; a physics node's displacement joins after them, having no identifier to sort by.
- **Simulating catch-up time after a stall.** The excess is discarded. Two seconds of catch-up
  motion is a visible lurch and unbounded work in the frame loop.
- **Modulating a tracked parameter with physics.** That is two drivers on one parameter. The
  pattern is a physics node driving a *second* parameter, with bindings combining the two;
  [evaluation.md](../evaluation.md) names it because it is what riggers will reach for.
- **Inventing a cross-platform tolerance figure.** See *Out of scope*.

---

## Decisions

Made for this feature. Anything meeting [decisions.md](../decisions.md)'s admission test moves
there immediately.

- **A keypoint carries exactly one coordinate per axis, and a keyframe's value the same.**
  Settled by the owner on 2026-11-29, closing the arity question
  [format.md](../format.md) *Validation* has marked `[open]` since the format was written.
  Anything else is refused at load. Every coordinate now has an axis to range-check against,
  where a surplus one was previously checked against nothing and an absent one against nothing
  at all. **Touches an `[open]` section** — `format.md` *Validation* and the
  `CoordinateCount` note, which says its figure was chosen so as not to answer this.

- **A two-dimensional parameter's keypoints lie on a grid, and the grid is derived rather than
  declared.** The coordinate set of each axis is the distinct coordinates the stored keypoints
  carry on it; the grid is their cross product. Settled by the owner on 2026-11-29.
  **Because** [evaluation.md](../evaluation.md) interpolates four keypoints bilinearly on a
  two-dimensional parameter and nothing made four of them exist. Both incumbents work this way —
  [2026-11-26-deformation-models.md](../research/2026-11-26-deformation-models.md) has it from
  Live2D's own documentation, and the corpus file records inochi2d's keypoint count as the
  product of its axis lengths.

- **A grid position with no stored keypoint is legal and contributes nothing.** The owner's
  condition on the decision above: the format expects a grid, and authors are not forced to
  record every intersection. **This is why no new validation rule refuses a file** — the grid
  being derived rather than declared means an absence is an absence, not a violation. Bilinear
  always has four corners; the ones not stored are zero.

- **A binding's values are contributions, not absolutes.** A deformation binding's value is a
  per-vertex offset from the [rest pose](../vocabulary.md); a transform binding's is a delta on
  each component. **Because** [evaluation.md](../evaluation.md) composes them by summation, and
  absolute transforms cannot be summed — two bindings each storing a 10° rotation would give
  20°. It is also what makes *an absent keypoint contributes nothing* well defined: nothing is
  zero. **Nothing stated this**, for transform bindings; it was forced by the composition rule
  and found only when something first tried to evaluate one. Task 1 writes it down.

- **A parameter stays one- or two-dimensional.** Settled by the owner on 2026-11-29. Two axes is
  the convenience case — one grid instead of two parameters a rigger must keep in step. Three
  becomes unwieldy in a way that is not convenience, the keypoint count goes cubic, and no
  incumbent offers it.

## Tried and rejected

Approaches discarded during this branch.

- *(none yet)*

## Caught at gate

What the user caught that automation did not. **Each becomes a checklist entry in
`docs/concerns/` before the phase closes.**

- *(none yet)*

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. Close the keypoint questions — `todo`

Write the four decisions above into the documents that own them, and into the validator. The
arity rule and the binding-value rule are new validation surface; the grid and the sparse-grid
rule are not, because a derived grid refuses nothing.

Touches [format.md](../format.md) *Validation* and the `CoordinateCount` note,
[evaluation.md](../evaluation.md) section 3, and
[puppet-acceptance.md](../requirements/puppet-acceptance.md) — the arity row in *Criteria not
written* retires and becomes a criterion. Needs defect fixtures for the arity rule in both
directions, hand-authored in `crates/rigel-fixtures`.

**Done when** `format.md` no longer marks the arity `[open]`, the validator refuses a keypoint
whose coordinate count disagrees with its parameter's axes, the fixtures exist, and
`scripts/docs-check.sh` no longer lists the question.

### 2. The acceptance tests — `todo`

`acceptance-planner`, which **must not see any implementation** and must run before task 3. The
criteria are already written design-blind; this implements them. It may read
[format.md](../format.md), because a test that loads a file has to know the encoding.

Will need fixtures that do not exist — `rigged:three-deform` and `rigged:off-centre-curve` are
named by `DET-4` and `LOST-1` and are not in `crates/rigel-fixtures`. **Hand-authored, using no
project code**, for the reason `puppet-acceptance.md` already states about the generated
workloads: a fixture produced by our writer and read by our reader asserts only that we agree
with ourselves.

**Done when** every criterion named under *Acceptance criteria* has a test, each failing for the
right reason against the empty runtime.

### 3. Handles, and the posed tree — `todo`

Load-time resolution of every stored identifier to a handle, and the structure the pass fills.
`ORD-1`. The name-resolution counter and its zero assertion, which is [I3](../invariants.md)'s
enforcement rather than a performance measurement.

**Done when** a generated puppet loads to a handle graph with no name lookup, and the counter is
asserted zero over a frame.

### 4. Stages 1–2: input and driving — `todo`

Channel mapping through the response curve, the base driver, tracks added, the one clamp.
`MAP-*`, `ADD-*`, `CLAMP-*`, `LOST-*`, `UNF-1`. A parameter with no data rests at its neutral
keypoint; a non-finite sum rests it there too, not at a range edge.

**Done when** those criteria pass.

### 5. Stages 3–4: binding evaluation and composition — `todo`

Keypoint interpolation — two on a one-dimensional axis, four bilinearly on a two-dimensional
one, with unstored corners contributing zero — and summation in ascending binding identifier.
Stale bindings skipped. `DET-1`–`DET-6`.

**Done when** those criteria pass, `DET-4` against its hand-derived expectation.

### 6. Stages 5–6: tree transform and group deformation — `todo`

Transforms accumulating root-down; mesh groups and chain deformers as producers of offsets,
applied after composition, nesting evaluated outermost-last. `CHAIN-1`–`CHAIN-4`.

**Done when** those criteria pass.

### 7. Physics, and the integrator-stability sweep — `todo`

`PHYS-1`–`PHYS-10`. Reads its own previous-frame transform, once; the delay does not accumulate
down a chain. Every runaway bound from [evaluation.md](../evaluation.md) — fixed timestep, capped
catch-up, clamped bob distance and velocity, non-finite resets to rest, output clamped to the
driven parameter's range — each a runtime constant a file cannot raise.

Carries the sweep over frequency, damping and length that
[format.md](../format.md) says settles its `[open]` upper bounds. **The sweep is a measurement,
and its figures are a technical decision.** Record what was measured, and where.

**Done when** those criteria pass and the sweep's figures are in `format.md` with the method
beside them.

### 8. Animation over time — `todo`

`INTERP-*`, `END-*`, `LONG-1`–`LONG-3`, `TRACK-*`. Seeking that is logarithmic and never scans,
a wrapped rather than accumulated playhead, and playback commands that allocate nothing.

**Done when** those criteria pass and `long-animation` plays from start to end.

### 9. Review, route the handoff, move the plan on — `todo`

`code-reviewer` on the diff against this assignment; `concern-analyst` in review mode for
**performance** and **security** at least — performance because this is the first feature inside
the frame loop. Then `doc-reviewer`, scoped to what this feature touched.

**Done when** findings are fixed or consciously declined with a reason, `plan.md` carries what S5
and S6 inherit, and this file is deleted in the same commit.

---

## Handoff

Filled as work proceeds; routed to the project documentation at finish. Leave a slot empty rather
than deleting it.

**Built:**

**Decisions made:**

See *Decisions* above. All of them were settled before the branch existed, and each says on its
own line whether it touches an `[open]` or `[proposed]` section.

**Contradicts docs:**

- **[evaluation.md](../evaluation.md) section 3 interpolates "four bilinearly on a
  two-dimensional one", and nothing made four keypoints exist.** Neither
  [format.md](../format.md) nor [puppet.md](../requirements/puppet.md) required a grid, so a
  two-dimensional parameter carrying three keypoints, or seven scattered ones, validated and had
  no defined pose. Found by reading the specification as something to satisfy. Settled by the
  owner on 2026-11-29; task 1 writes it down.
- **Nothing states whether a transform binding's values are absolute or deltas.**
  [format.md](../format.md) says only "one entry per keypoint";
  [vocabulary.md](../vocabulary.md) settles the deformation case — offsets from the rest pose —
  and leaves the transform case open. Summation forces deltas. Task 1 writes it down.

**Traps:**

**Assumptions:**

**Deferred:**

---

<!--
Cleanup rule for a completed task: keep the heading, the `done` status, and anything a fresh
session still needs. Delete the working detail. Decisions and handoff entries are never deleted
here — they move out at finish, to the documents that state the resulting rules.
-->
