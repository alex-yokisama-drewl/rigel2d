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

**Current task:** 9 — review, route the handoff, move the plan on. Tasks 1 to 8b are done.
**Blocked on:** nothing.

**The suite is green** — 483 tests, no failures. Gate 2 has been red since task 2 turned it red
deliberately, and task 8b closed the last of it. **The branch may be pushed to a pull request
now**, which task 2 forbade until this point.

**One question is routed to the owner and blocks nothing:** whether a track blends *in*, which
[evaluation.md](../evaluation.md) asserts and [format.md](../format.md) does not. Task 8b
carries the evidence.
**Task 6b is withdrawn** — see below.

**Physics simulates** (task 7). The decision that will not be obvious from the code: the anchor
is the node's origin after its **ancestors'** transforms, never after its own simulation, which
is [vocabulary.md](../vocabulary.md)'s definition and not
[evaluation.md](../evaluation.md)'s looser wording. Reading it the other way runs away — see
task 7.

**Stage 5 composes matrices** (task 6c), so `Pose::transform` returns an `AccumulatedTransform`
and a node's own `composed_transform` is still a triple.

**Stage 5 now composes matrices** (task 6c), so `Pose::transform` returns an
`AccumulatedTransform` and a node's own `composed_transform` is still a triple. Two things that
outlive this branch:

- **Two conventions are stated nowhere durable, and S5's renderer needs both.** The **matrix**
  convention — column-major linear part, `above * own`, parent applied to child — lives only in
  `AccumulatedTransform`'s doc comment. The **axis** convention is worse: nothing anywhere says
  which way puppet-down points or what a gravity multiplier of one means in acceleration. Task 7
  chose `+y` and `980` puppet px/s², read off `rigged`'s own geometry, and documented both in
  `physics.rs`. [runtime.md](../runtime.md)'s *The frame has one convention* is about colour and
  alpha and is not this. **Route both at task 9.** If puppet-down is wrong, gravity pulls hair
  upward in every rig and the fix is one constant, `physics::DOWN`.
- **`-0.0` appears in a matrix that looks like an identity.** `AccumulatedTransform::of` computes
  `linear[1][0]` as `scale[1] * -sin`, which is `-0.0` for an unrotated node. `==` ignores the
  sign and `to_bits` does not, so a bit-wise comparison against a hand-written identity will
  surprise. `DET-1` is unaffected, both sides running the same code.

**`master` is merged**, as the resume note required. What that merge settled, so a session
arriving now does not re-derive it:

- **`docs/evaluation.md` conflicted exactly where it was predicted to**, at *5–6. Tree transform
  and deformer evaluation*, and was resolved the decided way. This branch's stage-5 paragraph —
  transforms accumulate **by composing matrices**, and why a parent and child have an order
  stage 4 denies two bindings — was kept whole, because it is what task 6c implements. The
  deformer half took master's sentence, which names *deformer kinds* rather than the retired
  *mesh group*. Master's *Install derivation*, *A cage* and *A chain deformer* sections and this
  branch's *Nothing non-finite reaches geometry* all auto-merged and are present.
- **The merge changed no code.** Master's commits were documentation, so the red set across the
  merge is the red set before it.
- **`CHAIN-3`'s test is deleted**, with the `chained_part` helper that served it alone. It
  asserted that moving a joint changes evaluated geometry, which needs the stage 6 this
  subsystem does not build, and master has since restated the criterion as *authoring* — moving
  a joint's **rest position**, with influence re-deriving — while the parameter-driven reading
  it conflated became `CHAIN-5`. Both are **S4b/S4c's**. [plan.md](plan.md) authorised this:
  *its red `CHAIN` criteria go with it*.
- **`CHAIN-1` and `CHAIN-2` stay and are green**, and the file now says what they do not assert.
  Both hold over a chain whose contribution is zero, so they are claims about the *pass* — a
  round trip changes no evaluation, and evaluating writes nothing back — and not about a chain
  bending anything. **This is the `PHYS-10` vacuity in a second place, and S4c re-reads both.**

**The merge brings documents the code does not implement, and that is deliberate.** `format.md`
on master describes version 2.0 — a cage, a chain deformer node kind, a `joint` binding — while
`crates/rigel-format` still carries `NodeKind::MeshGroup` and the old shape. **Do not close that
gap by renaming**: the rename rides with the reshape, as one change, in S4b.
[plan.md](plan.md) records this under *What S4 onward inherit*. `puppet-acceptance.md`'s
`:physics-contains-mesh-group` fixture name is the same deferral and renames with it.

**Gate 2 is red and must be**, until task 8 — see task 2. Every red test belongs to a named
task: `PHYS-2`/`3`/`4`/`6` to 7, and `END-3`/`INTERP-1`/`INTERP-5`/`LONG-1`/`LONG-2` to 8.
**Nothing red is unassigned**, which is what the merge's `CHAIN-3` check was for.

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
| **P** | `CHAIN-1`, `CHAIN-2` only | The chain deformer's stored form surviving a round trip. **`CHAIN-3`, `CHAIN-4` and the new `CHAIN-5` left with task 6b** and belong to S4b/S4c; all five were restated on `master` and the section now traces to `deformation.md` |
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

- **Composing transforms by multiplying matrices — *at stage 4*.** The qualifier is load-bearing
  and was missing here until task 6c: **stage 5 composes matrices and is specified to**, because
  a parent and a child have an order the tree states, while two bindings on one node do not.
  [decisions.md](../decisions.md) carries why, and it is correctly scoped — *where several
  bindings drive one node's transform* — and its *Rejected* clause already anticipates this
  stage, calling matrix composition "the right answer for a scene graph, where one transform has
  one parent". **Checked at task 6c; it needs no amendment.** What stays ruled out is a node's
  *own* composed transform becoming a matrix: [evaluation.md](../evaluation.md) section 4 names
  that the one most likely to be "fixed" by someone who knows graphics, and `PHYS-2` reads
  `composed_transform` as a triple for exactly that reason.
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

- **Scale multiplies; translation and rotation sum.** Settled by the owner on 2026-11-29, after
  task 2 found that `evaluation.md` said *sum componentwise* in its heading and *accumulated on
  their own* in its body, while `rigged`'s own binding helper — named `delta` — writes `1.0` in
  the no-change scale slot, which three summed contributions would treble. A contribution that
  changes nothing is `0` for translation and rotation and `1` for scale. **The order argument
  does not distinguish the two**: per-component scalar multiplication is commutative and
  associative exactly as summation is, so the reason this project refuses matrix composition
  does not reach here. Written into [evaluation.md](../evaluation.md) section 4.

- **Stage 5 composes matrices; stage 4 does not.** Mine, 2026-11-29. `evaluation.md` refuses
  matrix composition *"at this stage"* — stage 4, where several bindings touch one node and
  there is no order a rigger can see. A parent and a child do have one, the tree states it, and
  composing components down the tree would be wrong rather than merely different: a child's
  local translation must be rotated and scaled by its parent before it means anything.
  **Touches a `[proposed]` section.**

- **A track contributes its first keyframe's value before that keyframe**, and its last after
  the last, subject to end behaviour. Mine, 2026-11-29, because `LONG-2` asks for the
  before-the-start case by name and nothing stated it. Contributing nothing would step at the
  first keyframe.

- **A response curve is linear between its stored points.** Mine, 2026-11-29. Nothing stated it,
  and the format defines no other mode between stored points anywhere else.

- **The pass evaluates in 32-bit floating point.** Mine, 2026-11-29 — stated rather than
  decided, since `validate.rs` already enforces it and `VAL-18` judges finiteness *at the
  precision the runtime evaluates in* without any document saying what that is. **It is
  load-bearing:** two of task 2's fixtures assert nothing under a wider precision, and a build
  evaluating in `f64` would satisfy `DET-4` and `ADD-4` vacuously while failing `CLAMP-3`.

- **A channel mapping carries a channel and a response curve per axis**, as a physics node
  already carries an output source and a scale per axis. Settled by the owner on 2026-11-29,
  after task 4 found that a mapping produces one number, a 2D parameter needs two, and *at most
  one base driver per parameter* forbids a second mapping — so **a two-dimensional parameter
  could not be driven from a tracker at all**, which is the case 2D parameters exist for. The
  implementer had put the value on axis 0 because there was nothing else to do.
  **Rejected: moving the driver into the parameter's axis** so that two drivers on one axis
  become unrepresentable. It is the better shape in the abstract and it does not pay here —
  physics already drives per axis from the node, so the rule survives unless physics inverts
  too, which reopens settled S2b design including the direction of the deletion cascade. The
  idiom chosen is the one the format already uses for exactly this problem.

- **An unstored grid position is the separable extension of the stored ones.** Settled by the
  owner on 2026-11-29 at task 5b, **superseding the identity rule below**, which shipped in task
  5 and was wrong. An unstored position takes the value the stored ones imply if the two axes do
  not interact: for a missing fourth corner that is `f(1,0) + f(0,1) − f(0,0)`, and in general it
  is the least-squares fit of `f(u,v) = a(u) + b(v)` per component over the stored positions.
  **The identity survives only where nothing is stored to extend from.**
  **Because** the identity rule is visibly wrong on the case 2D parameters exist for. On a
  `pupil_position` grid whose corner is unauthored it gives `offsetX = u(1−v)`, so the further
  the eye looks up the less it can look sideways, and **the pupil returns to dead centre when it
  looks diagonally**. The owner's reading — an unauthored corner means *these axes do not
  interact* — is both what a rigger means and what the arithmetic should say.
  **Rejected: dropping the absent position and renormalising** over the stored ones. It divides
  by a weight that goes to zero exactly at the missing position, so it is singular rather than
  merely different.
  **Verified against both named cases**: a missing fourth corner gives the additive answer, and
  four corners stored with the edges and centre unstored reproduce the bilinear surface through
  those corners — the rigger's "set the corners, get a rectangle".

- ~~**An absent grid corner contributes the identity, which for scale is `1` and not `0`.**~~
  **Superseded at task 5b — see above.** Kept because its argument still holds for the degenerate
  case, and because the trap it names is real. Mine,
  2026-11-29, made at task 5 and **touching a `[proposed]` section**.
  [evaluation.md](../evaluation.md) section 3 said an unstored corner *contributes zero*; it was
  written before the owner settled on the same day that scale multiplies, and was not revisited.
  Taken literally against a transform binding, an absent corner of weight *w* multiplies the
  node's scale by `1 - w` and collapses it — the exact failure the owner's argument against
  summing scale names. Read instead as *contributes nothing*, which section 4 already defines as
  `0` for translation and rotation and `1` for scale. **Rejected: dropping the absent corner and
  averaging the rest**, which is the more plausible wrong answer — it agrees over every full
  grid, which is the whole corpus, and differs only where a grid is sparse.
  [evaluation.md](../evaluation.md) section 3 and [format.md](../format.md) both said *nothing is
  zero* and both now state the identity.

- **A parameter stays one- or two-dimensional.** Settled by the owner on 2026-11-29. Two axes is
  the convenience case — one grid instead of two parameters a rigger must keep in step. Three
  becomes unwieldy in a way that is not convenience, the keypoint count goes cubic, and no
  incumbent offers it.

## Tried and rejected

Approaches discarded during this branch.

- **Task 4b: folding a channel mapping's arity into `one-coordinate-per-axis`.** The brief
  offered it. A channel's name is not a coordinate, and task 1's reason for one rule over
  three sites — *a value in the same parameter space* — does not reach it, so a rejection
  would name the wrong thing. `one-entry-per-axis` is the sibling.
- **Task 4b: `axes: [{channel, response_curve}]` on a mapping**, instead of two parallel
  lists. Cannot go out of step with itself, and discarded anyway: the format already answers
  this question with `output_source` beside `output_scale`, and a second shape for one idea is
  how independently-written code stops composing.

## Caught at gate

What the user caught that automation did not. **Each becomes a checklist entry in
`docs/concerns/` before the phase closes.**

- *(none yet)*

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. Close the keypoint questions — `done`

Extended after the first commit, on the owner's decision: the arity rule reaches a Bézier
**control point's** `value` as well, under the same rule name. It was reported as a gap and
deferred; closing it now rather than rediscovering it when the Bézier solve is written at
task 8.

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

### 2. The acceptance tests, and the surface they bind — `done`

`crates/rigel-runtime` is a **declared surface**: types, errors and signatures doc-commented
with the criterion that drives each, every body `unimplemented!()`. The acceptance suite in
`crates/rigel-runtime/tests/acceptance/` is written against it. Tasks 3 to 8 implement that
surface rather than inventing one, and **an acceptance test that seems wrong is a finding, not
an obstacle** ([testing.md](../testing.md)) — the implementer is the one person who must not be
the one to change it.

**Gate 2 is red from this commit until task 8.** Every criterion with no implementation is a
failing test, `#[ignore]` would hide exactly what the suite exists to show, and **the branch
must not be pushed to a pull request until it is green again.** Local commits are fine.

### 3. Handles, and the posed tree — `done`

Load-time resolution of every stored identifier to a handle, and the structure the pass fills.
`ORD-1`. The name-resolution counter and its zero assertion, which is [I3](../invariants.md)'s
enforcement rather than a performance measurement.

**Done when** a generated puppet loads to a handle graph with no name lookup, and the counter is
asserted zero over a frame.

Both done, the second in `crates/rigel-runtime/src/runtime.rs`'s own tests rather than in the
acceptance suite — see *Assumptions* for why the acceptance form of it cannot run until task 4.

### 4. Stages 1–2: input and driving — `done`

Channel mapping through the response curve, the base driver, tracks added, the one clamp.
`MAP-*`, `ADD-*`, `CLAMP-*`, `LOST-*`, `UNF-1`. A parameter with no data rests at its neutral
keypoint; a non-finite sum rests it there too, not at a range edge.

Of those criteria, the ones still red are red on a **later task**, not on this one — `ADD-5` and
`CLAMP-1` on stage 4, `CLAMP-3` and `UNF-1` on stage 6's geometry — except `LOST-3`, which is red
on a fixture defect this task found and must not fix. See *Contradicts docs*.

### 4b. A channel mapping reaches every axis — `done`

**Before task 5**, because every later task would otherwise encode a model known to be wrong.

`ChannelMapping` gains a channel and a response curve **per axis of the parameter it names**,
mirroring `PhysicsNode`'s `output_source` and `output_scale`. *At most one base driver per
parameter* is unchanged — one mapping still covers the whole parameter. The arity rule task 1
settled extends to it unchanged: one entry per axis, both directions refused.

Touches `format.md` *A channel mapping*, the JSON Schema, `ChannelMapping`, the validator,
`crates/rigel-fixtures`, `crates/rigel-workload`, `evaluation.md` stage 1, the `MAP-*` criteria,
and `driving.rs`'s stage 1, which currently feeds axis 0. **No fixture maps a channel to a
two-dimensional parameter**, which is why nothing caught this; one is owed.

Settle three things about a response curve that task 4 found unstated, and that this task is
the right moment for — the validator requires only finite pairs today:

- **Points ascend strictly by input**, as a parameter's keypoints do along an axis. Two points
  at one input have no defined value between them.
- **A curve carries at least two points.** Fewer is not a function over a domain.
- **Outside its stored domain a curve holds its first and last value**, which is the rule a
  track already takes before its first keyframe.

**Done when** a channel can drive each axis of a two-dimensional parameter, a fixture proves it,
the three curve rules are enforced and stated, and the `MAP-*` criteria cover the two-axis case.

### 5. Stages 3–4: binding evaluation and composition — `done`

Keypoint interpolation — two on a one-dimensional axis, four bilinearly on a two-dimensional
one, with unstored corners contributing **the identity** — and summation in ascending binding
identifier. Stale bindings skipped.

**Its criteria list was wrong and is corrected here.** The entry named `DET-1`–`DET-6`. `DET-1`,
`DET-2` and `DET-3` digest `Pose::transform` or `Pose::vertices`, which this task was told to
leave panicking, and `DET-5` is physics — so the reachable pair was `DET-4` and `DET-6`, and the
rest moved to tasks 6 and 7, where their entries now name them. Green here: `DET-4`, `DET-6`,
`ADD-5`, `CLAMP-1` and **`INTERP-4`**, which no task had claimed and which is stage 3's.

`CLAMP-1` needed a fixture fix the implementer correctly refused to make — see *Contradicts
docs*. **The corpus in `crates/rigel-format/tests/fixtures` is committed and regenerated with
`cargo run -p rigel-fixtures -- crates/rigel-format/tests/fixtures`**; editing a builder without
regenerating leaves the old bytes on disk and the test reading the old expectation.

`CHAIN-2` and `PHYS-10` were re-read as the entry required. `CHAIN-2` now makes its no-write-back
claim over a pass that evaluates rather than one that does nothing, but is **still vacuous about
the chain deformer** — nothing evaluates a chain until stage 6. `PHYS-10` is **still vacuous**:
no binding in `rigged` targets either physics node. Both carried forward to tasks 6 and 7.

### 5b. An unstored grid position is the separable extension — `done`

**Before task 6**, for task 4b's reason: every later task would otherwise build on a model known
to be wrong, and this one is wrong in a way a rigger sees immediately.

Task 5 shipped *an unstored grid position contributes the identity*. It is wrong. On the case
two-dimensional parameters exist for — a `pupil_position` grid whose fourth corner nobody
authored — it gives `offsetX = u(1−v)`, so **the pupil returns to dead centre when the eye looks
diagonally**. The rule becomes the **separable extension**: the value the stored positions imply
if the two axes do not interact. See *Decisions*.

**The rule, precisely.** A stored position is used as stored; nothing is derived for it. An
unstored position takes the least-squares fit of `f(u,v) = a(u) + b(v)`, per component, over the
stored positions of that parameter's grid. Where no position is stored there is nothing to
extend from and the contribution is the identity — `0` for translation, rotation and a
deformation offset, `1` for scale.

**Two cases pin it, and both are asserted:**

- A missing fourth corner, three stored, gives `f(1,0) + f(0,1) − f(0,0)`.
- Four corners stored, carrying an interaction, are used **exactly as stored** and the interior is
  the bilinear surface through them — set the corners, get a rectangle.

**The second case was briefed wrongly and the brief is corrected here.** It asked for *four
corners stored with the edges and the centre unstored*, which **cannot exist on a derived grid**:
an axis's coordinate set is the distinct coordinates its stored keypoints carry, so four stored
corners give each axis two coordinates and a complete 2×2 grid. There is no third coordinate for
an edge or a centre to be unstored at — those are interpolated points, not grid positions, and no
fill is involved. What the case is *about* survives, and is the sentence above: a stored position
is never refitted. A build that fitted every position would move all four corners, because an
additive fit cannot carry their interaction.

**And the extension does not reproduce a bilinear surface in general.** An additive function has
no interaction term, so the two coincide only where the interaction is zero. Wherever *reproduces
the bilinear surface* is written it needs that clause.

**Scale is extended additively like everything else**, because interpolation within a binding is
a weighted sum in every component including scale. The multiplicative reading is arguable and
nothing asserts either: no fixture carries a scale delta other than `1.0`. Recorded rather than
settled.

**Derived at install, never in the frame loop**, like the grid itself.

**A fixture is owed that would have caught this.** No fixture has a sparse grid — `rigged`'s
`body_lean` is a complete 3×2 — which is why the corpus could not tell the identity rule from
the right one. The in-crate unit test that pins the identity answer is pinning the wrong answer
and changes with the rule.

Touches [evaluation.md](../evaluation.md) section 3 and [format.md](../format.md), both of which
task 5 wrote the identity wording into.

**Done when** both cases above are asserted, the fixture exists, the superseded unit test asserts
the new rule, and the two documents say the separable extension.

### 6. Stage 5: tree transform, and geometry — `done`

**Split from the original task 6 on 2026-11-29, which paired stage 5 with stage 6.** Stage 6 was
not buildable then and is not this branch's work now — task 6b is withdrawn and S4c owns it.
Stage 5 is fully specified and carries almost everything the original task was for.

Transforms accumulating root-down **by composing matrices**, each node's own matrix being the one
stage 4 built for it. `Pose::transform` and `Pose::vertices` get bodies — geometry being rest
vertices with stage 4's deformation and stage 5's transform applied.

`DET-1`, `DET-2`, `DET-3`, `CHAIN-1`, and the rest-pose trio below.

**`CHAIN-3` was red here, and left with task 6b.** It moved a joint and asserted the evaluated
geometry along the chain changed; nothing on this branch evaluates a chain, and after the merge
the restated `CHAIN-3` is an authoring criterion belonging to S4b/S4c. **Stage 6 must not be
stubbed as a
silent no-op** — a chain deformer at rest contributes zero offset, so a no-op stage 6 would make
every fixture's geometry correct at rest and leave `CHAIN-3` as the only thing betraying that the
model does not exist. That is the vacuous green this branch has now hit three times.

**`DET-1`, `DET-2` and `DET-3` are this task's**, moved from task 5. Each digests
`Pose::transform` or `Pose::vertices` through `support::digest` or `support::all_vertices`, so
none of them can pass until this task implements those two accessors. `DET-4` and `DET-6` are
already green.

**`CHAIN-2` is still vacuous about the chain deformer and this is the task that settles it.**
Task 5 made its no-write-back claim mean something — the pass now reads binding values every
frame and writes only into the pose — but nothing evaluates a chain until stage 6, so
*evaluating a chain deformer bakes nothing into the file* has not yet been tested on a chain
deformer being evaluated. Check at that moment that it asserts something.

**Task 3's rest-pose trap fires here for three more criteria.**
`concern_physics_cannot_produce_a_non_finite_or_out_of_range_value`, `PHYS-7` and `PHYS-8` all
assert something true of a puppet that never moves and are red today only because
`Pose::transform` and `Pose::vertices` panic. This task turns all three green in one commit;
check each is asserting something rather than enjoying the rest pose.

**Stage 4 lets a non-finite contribution through, deliberately, and geometry is where it is
caught.** Task 5 did not guard the composition — `evaluation.md`'s non-finite rule is stage 2's
clamp, and `CLAMP-3`, `UNF-1` and the security sweep all judge geometry, which is this task's.
[I2](../invariants.md) is the cliff: a non-finite state must never reach the render surface. If
the guard belongs at stage 4 after all, that is a finding.

**Reconcile `PHYS-2`'s test with the stage-5 rule before implementing.** Task 2 wrote it
assuming a descendant's accumulated translation is its ancestor's plus its own, which was the
only reading consistent with stage 4 at the time and is not what stage 5 now says. The
*criterion* is unaffected — it says only that descendants move with the node. Under matrix
composition the two agree wherever the ancestor has no rotation or scale, so the test may pass
unchanged; if it does not, **that is a finding and not a test to edit into agreement**.

**Done when** those criteria pass. `CHAIN-3` was named red here for task 6b's reason and has
since gone with it.

### 6b. Stage 6: the deformation model — `withdrawn`

**Withdrawn on 2026-11-29. It is not this branch's work any more.** The blocker was real:
nothing anywhere said how either producer of group offsets actually deformed anything — a mesh
group's mesh had no stated mapping onto the vertices beneath it, and a chain deformer carried
joints with no influence rule, no weights, and nothing in `format.md` at all.

**That model has since been agreed**, and the work it creates is larger than a task. It is now
two subsystems in [plan.md](plan.md):

| | |
|---|---|
| **S4b** | The stored form. `format.md` at **2.0** — a mesh group becomes a **cage** holding rows, columns and an extent; a **chain deformer** becomes a node kind; a part loses the chain deformer it carried; a `joint` binding kind arrives. Carries the `MeshGroup` → `Cage` rename, as one change with the reshape |
| **S4c** | The evaluation half. Install derivation, stage 6, the install-work bound, and nothing non-finite reaching geometry |

**S4 therefore closes at stage 5**, and its *Done when* in [plan.md](plan.md) was amended to say
so. Nothing here evaluates a deformer, and that is correct rather than missing.

Where the model is written down: [requirements/deformation.md](../requirements/deformation.md),
[requirements/deformation-acceptance.md](../requirements/deformation-acceptance.md),
[format.md](../format.md), and [evaluation.md](../evaluation.md) — all on `master`.

**The one trap worth carrying forward.** Task 6 recorded that stage 6 must not be stubbed as a
silent no-op, because a deformer at rest contributes zero and a no-op would leave every fixture
correct at rest with one criterion betraying it. That is still true and is now **S4c's** to
honour.

### 6c. The accumulated transform is an affine matrix — `done`

[evaluation.md](../evaluation.md) says stage 5 accumulates **by composing matrices**, and the
form it accumulated into could not hold the result: the product of an unevenly scaled ancestor
with a rotated descendant is a shear, which a translate-rotate-scale triple has no slot for.
Task 6 implemented the triple and flagged it rather than choosing quietly.

**`Pose::transform` now returns `AccumulatedTransform`** — an affine matrix, the 2×2 linear part
held **by column** (`linear[0]` is where the x basis vector lands) with the translation column
beside it. `compose` is the matrix product and `place` applies it to a point; neither decomposes
anything. **A node's own composed transform is still a triple**, which is the half that must not
move: stage 4 refuses matrix composition deliberately and `PHYS-2` reads `composed_transform`
for that reason.

`resolve.rs` gained `rest_accumulated`, the rest transforms as matrices built once at install,
so the frame's reset of the accumulated buffer stays a `copy_from_slice` rather than a `sin_cos`
per node for values stage 5 immediately overwrites.

**The test that holds the two readings apart** is
`a_rotated_descendant_of_an_unevenly_scaled_ancestor_shears`, in `tree.rs`'s own test module:
ancestor scale `[2, 1]`, descendant rotated an eighth turn, expectations derived by hand from
the product — columns `[2c, c]` and `[-2c, c]` for `c = √2/2`, a column dot product of `-1.5`
proving no rotation-and-scale describes them, and the placed vertex at `[2c, c]`. The triple
would have given `[2c, 2c]`, and it fails all three.

**One unit test could not be adapted and was replaced.**
`rotations_sum_and_scales_multiply_down_the_tree` asserted `rotation == 0.75` and
`scale == [6, 2]` over an ancestor scaled `[2, 4]` with a rotated descendant — the approximation,
asserted on precisely the shear case. It was a unit test and so the implementer's to replace;
**had it been an acceptance test it would have been a finding.** The replacement keeps what was
true on a uniform ancestor scale and says where the agreement ends.

Two acceptance-suite readers were adapted to the matrix's six components and **neither changed
what it claims**: `support::digest` hashes them for `DET-1`'s bit-exactness, and `concerns.rs`
asserts them finite. `physics.rs` reads `.translation`, which is still a field, and needed no
change.

**Done** — `cargo fmt`, `clippy` and the suite all run, and the red set is unchanged at the nine
criteria belonging to tasks 7 and 8.

### 7. Physics, and the integrator-stability sweep — `done`

`PHYS-1`–`PHYS-10`, `TRACK-1` and `DET-5` pass, and `PHYS-9`, `PHYS-10` and `DET-5` are no
longer vacuous. `crates/rigel-runtime/src/physics.rs` is the stage: a spring pendulum per
physics node, integrated semi-implicitly at a fixed step in puppet space, its displacement
joining stage 4's sum after the bindings and its output filling stage 1's base-driver slot.

**`TRACK-2` is not here. It is task 7b** — it went red against working physics, and it is a
finding about the criterion rather than about the build. See below.

**The anchor is the node's origin after its *ancestors'* transforms, not after its own
simulation — and this is the one decision worth carrying.** [evaluation.md](../evaluation.md)
says physics reads *the previous frame's accumulated transform of its own node*, and
implementing that literally **runs away**: the node sinks by its own stretch, the next frame
measures the arm from the sunken origin, finds it at rest, and sinks again, unbounded, with the
clamps never firing. [vocabulary.md](../vocabulary.md)'s **Anchor** entry is the precise one —
*that node's own origin, after its **ancestors'** transforms have been applied* — and the stage
follows it. A frame leaves a per-physics-node anchor behind, composed from the parent's
accumulated transform and the node's own **undisplaced** composed transform.

**Consequence: `Runtime::previous` and `Pose::swap_accumulated` are gone.** The new store is
written once and read once per frame, so it is neither swapped nor copied — which is what
[concerns/performance.md](../concerns/performance.md)'s *swapped rather than copied* clause was
protecting. The clause now describes a mechanism that no longer exists and is routed at task 9.

**The `[open]` upper bounds in [format.md](../format.md) are closed as *no upper bound*,** and
the sweep is what settled them. The frontier is a property of the runtime's fixed step, not of
the file, so a figure in the validator would pin a rig's validity to a constant invisible from
the file and refuse on one build what loaded on another — and it sits two orders of magnitude
below what the suite already requires a file to be allowed to declare. The measured frontiers
are recorded as what **Studio** should warn at. The sweep's two tests re-derive the figures on
every run rather than pinning them in prose.

**`one-entry-per-axis` now covers a physics node's `output_source` and `output_scale`**, with a
fixture per direction per list and a validator unit test each. `clamp.rs` reads a physics output
per axis rather than axis 0 only, and its doc comment states the rule instead of reporting the
gap.

**`rigged` itself is byte-identical** — the four new fixtures are variants, and
`scripts/fixtures-check.sh` reproduces the whole committed corpus byte for byte. The
`displacement`-helper trap never fired, because nothing binds anything to a physics node and the
implementer did not make it so.

**The pre-authorised `PHYS-2` correction was made**, and it was passing before and after: in
this model `rigged`'s pendulums are unrotated, so gravity acts straight down the arm, the
tangential component is an exact zero, and addition and composition still agree. It was passing
on the coincidence task 6c predicted; it now asserts what stage 5 does.

Traps worth keeping, all in `physics.rs`'s module documentation: the self-referential anchor
(the symptom is a pendulum that never settles, which reads as a bad integrator); `PHYS-10`'s
exactly-zero displacement, which holds only because every step of the rest case is exact, so any
reformulation through an approximation breaks it in a way that looks like a tolerance problem;
the gravity grouping, which `PHYS-6`'s bit-identical clause pins; `STEP` as `f64` with `DT`
narrowed from it, because the other way round makes a 240 Hz frame take no step at all; and the
velocity clamp's spurious fixed point, which is why the sweep measures against a closed form
rather than asking whether the thing settled.

### 7b. `TRACK-2` and `CLAMP-3` against working physics — `done`

**A finding about two criteria, not about the build.** Both asserted that some set of *other*
parameters does not move, and on any `rigged`-derived fixture that is false once physics works:
`hair_sway` moves because the lean binding moves the node its physics node hangs under, **and
independently because that node sags under the puppet's gravity**. A build that could satisfy
either row as written is one in which physics never moves, which fails `PHYS-2`, `PHYS-3` and
`PHYS-6`. [evaluation.md](../evaluation.md)'s *Physics cannot run away* names this path as the
intended one.

Restated by `acceptance-planner`, design-blind, and **routed into
[puppet-acceptance.md](../requirements/puppet-acceptance.md)**. The implementer of the physics
never touched them, which is what [testing.md](../testing.md) requires.

**The construction both rows now share**, instead of an exclusion: record a run's stage 2
values frame by frame, replay those exact bit patterns into a control run that differs in
*only* the thing under test, and compare bit patterns. It concedes the **route** a value
travelled — through node transforms and the previous-frame read — and never the **fact** that it
changed, so every parameter stays asserted. A plain *exclude the physics-driven ones* would have
left `mouth_open` as the fixture's only witness and would have stopped testing anything the day
a second physics output was added.

**Why the comparison may be exact rather than within [ADD-2](../requirements/puppet-acceptance.md)'s
one rounding.** The control **replays** the first run's output rather than re-deriving it from
the keyframes, so `neutral + (value − neutral)` is never evaluated. All it asks of the clamp is
that an in-range finite value pass through unchanged — which `ADD-2` already requires, since a
track of all-neutral keyframes must leave the parameter bit-identical to the no-animation run,
and that is `clamp(x + 0.0)` against `clamp(x)`. Checked against `ADD-2`'s text before routing.

**`CLAMP-3` was green for an accidental reason**, and this is the part worth not losing: it
advanced exactly **one frame** in both its baseline and its test run. On frame one a physics
node reads its rest transform, so nothing had sagged and the *other parameters are unchanged*
clause never had a chance to fail. It was not a stricter test than the replacement; it was a
shorter one.

**`MAP-5` is not a defect and was not restated** — a sentence was added saying its resting-axis
half holds only with no animation playing, because the two-dimensional parameter it feeds is the
one `rigged`'s animation carries a track for. Its test starts no animation, so this documents a
trap rather than closing a hole.

**Both tests are green and both bite.** `support::trace` is the shared construction — it records
each frame's stage 2 values over the bits, the pose digest and per-frame finiteness, and runs a
`before_frame` hook so a control run drives what it is replaying at the matching frame index.
Non-vacuity was checked by mutation rather than asserted: perturbing the replayed value by
`1e-6` fails both tests, and so does offsetting the replay by one frame.

**The bit-identity is real on this build.** Ninety frames of a swinging, sagging pendulum, and
every parameter — `hair_sway` included — comes back bit-for-bit equal between the animated run
and the replayed control. The criterion needed no tolerance.

**Two traps worth carrying:**

- **`drive_parameter` is refused for a parameter that already has a base driver.** Both control
  runs are only expressible because `head_turn`, `body_lean` and `rigged:float-range`'s `wide`
  have none. **A fixture change giving any of the three a channel mapping breaks both tests with
  a message that does not point at the cause.**
- **Shortening either test restores a test that asserts nothing.** The old `CLAMP-3` ran one
  frame, where a physics node still reads its rest transform. Both doc comments say so.

**`TRACK-2`'s test is renamed** to `track_2_an_animation_contributes_only_to_the_parameters_its_tracks_name`,
because the old name stated the claim the row no longer makes.

**Found while writing them, and routed at task 9:** `evaluation.md`'s *The clamp is the last
step* reads as though a conforming build could reach `inf - inf`, but summing strictly in the
specified order from four finite contributions can only reach `+inf` — the cancelling case is
reachable **only** by a build that regroups the sum. `CLAMP-3` keeps it as a regrouping catch
rather than a case a correct build visits, and the document should say which it is.
`crates/rigel-fixtures/src/fixtures.rs` already recorded this in `float_range`'s comment.

### 8a. The four animation test defects — `done`

All four were test defects, and **three of them went green on a build nobody changed.**
`crates/rigel-runtime/src/` was not touched; only the tests were.

**Task 8's premise was wrong, and that is the finding.** It said animation over time was
unimplemented. It is not: `driving.rs` already carries `advance_playheads`, all four
interpolation modes, the Bézier solve and a `partition_point` seek that never scans — tasks 4
and 5 built them as *input and driving*. What is actually missing is the **release blend-out**,
which is `END-3` and nothing else. Verified by reading `driving.rs` and by the suite.

**Nothing was weakened; each now asserts strictly more.**

| | Was | Now |
|---|---|---|
| `LONG-1` | one coordinate of a two-axis parameter | every axis, per-axis clamp, plus a floor on how many samples had a reference |
| `LONG-2` | one coordinate, against a reference summing an animation that was not playing | every axis, reference restricted to the playing set |
| `INTERP-1` | five of six committed samples assertable | all six, the closing endpoint included |
| `INTERP-5` | 256 of 257 sweep samples assertable | all 257, both endpoints, as the row demands |

**`LONG-1`/`LONG-2`:** `expected_parameter` returned one `f32` and was compared against a whole
two-axis parameter, so the assertion read `[-0.367, 1.0] == [-0.367]`. **It carried a second
defect the record did not name:** it summed *every* animation with a track on the parameter
rather than the playing ones, and `rigel-workload` gives each of `long-animation`'s two
animations a track on every parameter — harmless in `LONG-1`, which plays both, wrong in
`LONG-2`, which plays one.

**`INTERP-1`/`INTERP-5`:** the degenerate Bézier's closing endpoint *is* the last keyframe, and
`rigged:mixed-interpolation` inherits `rigged`'s **looping** animation, which
[format.md](../format.md) says restarts at that keyframe. **The endpoint is genuinely
unobservable while the animation loops.** Both now install the fixture with that animation's
`end_behaviour` set to `Hold`, via one helper carrying the reason. An end behaviour decides only
what happens at and after the last keyframe, so nothing before it moves — **checked by
reverting the helper, where samples 0–4 still pass and only the endpoint fails**, reading the
opening keyframe because the loop restarted. Loop coverage is not lost: `END-1` asserts the
restart on `rigged:endings`.

**Deferred:** making `rigged:mixed-interpolation` hold in the committed corpus, which would let
both tests drop the helper. It means regenerating the corpus and amending a `rigel-fixtures`
comment that asserts those endpoints are sampleable — a decision rather than an edit.

### 8b. `END-3`: the release blend-out — `done`, with blend-in deferred to the owner

**`END-3` passes and the whole suite is green** — 483 tests, no failures, the first time gate 2
has been green since task 2 turned it red deliberately. Only `src/` changed: no acceptance test
and no fixture was touched.

A released animation now keeps playing through its blend. `driving::blend_weight` is a **pure
function of the playhead** — no clock of its own — and `advance_playheads` stops the animation
only once its slowest track has reached nothing, the tail being the max of its tracks' blends,
derived at install so the frame loop never scans.

**The ramp is `1 − (3t² − 2t³)`, the cubic smoothstep's complement.**
[evaluation.md](../evaluation.md) requires only continuity, so the shape was the implementer's
to choose. Linear meets the letter — no step — but kinks twice, at the end and at the blend's
completion, and a kink is a visible change of speed exactly where the rigger asked for a
graceful exit. **The shape coincides with the chain deformer's within-link blend and does not
inherit from it** — that one blends influence across space, this one a contribution across time
— and `blend_weight`'s doc comment says so as a coincidence rather than a rule.

**Three properties hold the determinism together**, each a trap if disturbed:

- **The weight is *exactly* `1.0` outside the blend**, so every other animation multiplies by a
  true one and stays bit-identical to the build before this task. A ramp returning `0.9999999`
  off the blend would pass most assertions and fail the bit-exact ones by a last bit.
- **The weight multiplies `(value − neutral)`, never `value`.** Multiplying the value would make
  a track at its neutral pose contribute `neutral × (w − 1)` throughout the blend, breaking
  `ADD-2`'s true-zero claim.
- **`END-3` samples through a fresh runtime, a seek and a *zero* timestep.** Any implementation
  carrying its own clock reads zero at every sample and fails for a reason that looks nothing
  like the cause. This is what will bite anyone who later "fixes" the ramp by moving it onto
  state.

**A stop takes effect at once and does not ramp.** `format.md` defines `blend_duration` for one
thing — what a release blends out over — and says nothing about a stop; `END-2` asks only that
a stopped animation contribute nothing *once any blend it declares has completed*, which an
immediate stop satisfies. `Runtime::stop`'s doc comment had promised a ramp that was never
there and now states the reason instead.

#### Blend-in is unresolved, and it is the owner's **[open]**

[evaluation.md](../evaluation.md)'s *A track adds to its parameter* says a track "blends **in**
and out over its declared blend duration". **The out half is implemented and measured. The in
half is implemented nowhere, and the documents do not agree that it should be.**

Both readings were built, measured and reverted rather than argued about — the tree carries
neither:

| Reading | Currently-green tests it turns red |
|---|---|
| Blend-in keyed to the **playhead** | `INTERP-2`, `LONG-1`, `LONG-2` |
| Blend-in keyed to **elapsed time since the animation started** | those three plus `INTERP-1`, `END-2` and `END-3` itself |

Reading B fails everything sampled by *play, seek, advance a zero timestep*, which is the
suite's standard route for a criterion with committed times.

**What the documents say, and where they conflict:**

- [format.md](../format.md), which *defines* the field, defines it as the release blend-out and
  says nothing about blending in.
- [evaluation.md](../evaluation.md) elsewhere says *before its first keyframe a track
  contributes that keyframe's value*, settled on the record on 2026-11-29 with `LONG-2` named as
  the reason. A blend-in keyed to the playhead contradicts it directly, and `LONG-2`'s
  **criterion text** asks for that case by name.
- Reading A makes a **looping** animation fade in again at every wrap — a dip once a second on
  `rigged`'s idle. Nothing sanctions that, and restricting blend-in to non-looping animations is
  stated nowhere either.

**But blend-in has a purpose the implementer could not see**, because
[requirements/performing.md](../requirements/performing.md) was not in its doc set and is what
`evaluation.md`'s blend sentence actually cites: *What the puppet does when its source drops*
requires that the transition **into** a fallback behaviour — including playing an idle animation
— be continuous. A fallback idle that snaps on is exactly what that forbids. **That transition
may belong to the scene rather than to a track's `blend_duration`**, and the scene is Live's and
not this phase's — which is why nothing here is blocked on the answer.

**Not decided here.** It is user-visible behaviour in a `[proposed]` section, and settling it
either removes "in and" from `evaluation.md` or adds the three clauses it is missing — measured
from what, multiplying what, and what a loop does — and then the conflicting criteria are
restated by `acceptance-planner`, design-blind, as `TRACK-2` and `CLAMP-3` were at task 7b.
**Routed to the owner at task 9.**

### 9. Review, route the handoff, move the plan on — `todo`

**Five acceptance criteria on this branch were written by the agent that implemented them**,
which `docs/testing.md` says must not happen: `VAL-30` at task 1, and `VAL-31`, `VAL-32`,
`MAP-5`, `MAP-6` at task 4b. Both agents flagged it rather than hiding it, and both mitigated
it the same way — every expectation committed in the fixture and read back out of it. **The
reviewer re-derives those five from the criteria text**, which is the only thing that restores
what the rule was protecting. Everything else in sections O, P, Q and R came from
`acceptance-planner` at task 2, which saw no implementation.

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

Task 1. The four decisions are written into the documents that own them and into the validator.

- **`Rule::OneCoordinatePerAxis`**, rejection string `one-coordinate-per-axis`, in
  `crates/rigel-format/src/validate.rs`. It refuses a keypoint's `position`, a keyframe's
  `value` or a Bézier control point's `value` whose length disagrees with its parameter's
  `axes`, in both directions. One rule over the three sites. A keypoint violation names the
  parameter and the keypoint; a keyframe or control-point violation names the animation and the
  track, which is the shape `VAL-26`'s and `VAL-28`'s rules already take, and a control-point
  violation's detail says which of the pair — the handle leaving the earlier keyframe, or the
  one arriving at the later.
- Six hand-authored defect fixtures in `crates/rigel-fixtures`, one per direction per site:
  `rigged:keypoint-coordinates-too-few`, `rigged:keypoint-coordinates-too-many`,
  `rigged:keyframe-coordinates-too-few`, `rigged:keyframe-coordinates-too-many`,
  `rigged:control-point-coordinates-too-few`, `rigged:control-point-coordinates-too-many`. Each
  names exactly one rule.
- Unit tests in `validate.rs` (both directions on both sites, the axis count read from the
  parameter, and the offender/field shape) and in `crates/rigel-fixtures/src/tests.rs` (each
  fixture departs from its parameter's axes by exactly one, in the direction its name says, and
  nothing else in the file departs at all).
- **`VAL-30`** in [puppet-acceptance.md](../requirements/puppet-acceptance.md) section H, with
  its acceptance test in `crates/rigel-format/tests/acceptance/validation.rs`.
- [format.md](../format.md): the arity bullet in *Validation* states the rule over all three
  sites instead of marking it `[open]`; the `CoordinateCount` note is corrected rather than
  left; the binding-values paragraph under *Stale bindings are a state, not a failure* states
  that a binding's values are contributions.
- `crates/rigel-format/src/puppet.rs` and `crates/rigel-format/schema/puppet.schema.json` said a
  control point's arity *follows* the parameter's axes. Both now say it is enforced, and name
  the rule.
- [evaluation.md](../evaluation.md) section 3: the derived grid, the unstored position that
  contributes zero, and the contribution rule that makes zero mean something.

Task 2. The surface the pass will fill, the tests that bind it, and the fixtures they read.

- **`crates/rigel-runtime`'s public surface**, every body `unimplemented!()`. `runtime.rs`
  carries `Runtime` — install, resolution, the input boundary, playback and `advance` — and
  `Embedding`; `pose.rs` the posed tree, with a node's **own** composed transform separate from
  its accumulated one; `handle.rs` the four opaque handle types; `input.rs` `Timestep`,
  `SceneEvent` and `InputRefused`; `clamp.rs` the edge-triggered report and the static
  prediction; `counters.rs` the one counter this feature owes. Each item's doc comment names
  the criterion that shaped it.
- **The acceptance suite**, `crates/rigel-runtime/tests/acceptance/`, one module per group of
  criteria: `determinism.rs`, `deformation.rs`, `physics.rs`, `animation.rs`, `mapping.rs`,
  `concerns.rs`, over `support.rs` and a `main.rs` that exists so cargo runs the directory.
  **Fifty-five tests, fifty-five failures, every one at an `unimplemented!()` in
  `rigel-runtime`** and none `#[ignore]`d. The five that pass are the counting allocator's own
  self-tests, which run in every binary that registers it.
- **Six hand-authored fixtures** in `crates/rigel-fixtures`: `rigged:three-deform`,
  `rigged:off-centre-curve`, `rigged:layered`, `rigged:order-sensitive`, `rigged:saturating`,
  `rigged:float-range`. Each carries its hand-derived expectation as marked extension data
  under `com.rigel2d.fixture-expectations`, the shape `rigged:mixed-interpolation` established.
- A row for **`rigged:three-deform`** in [puppet-acceptance.md](../requirements/puppet-acceptance.md)'s
  fixture table, which named the fixture in `DET-4` and described it nowhere.
- `serde_json` and `rigel-workload` as dev-dependencies of `rigel-runtime`, at the versions the
  workspace already locks, so the graph gained no package.

Task 3. The resolution every later stage reads **through**, and the storage every frame writes
**into**. No stage of the pass is implemented; each `unimplemented!()` body now names the task
that fills it.

- **`crates/rigel-runtime/src/resolve.rs`**, a private module. `Resolved::of` runs once, in
  `Runtime::install`, and resolves every identifier a puppet stores: a node's parent, a part's
  mask and the texture it references, a physics node's driven parameter, a binding's parameter
  and its target node, a track's parameter, a channel mapping's parameter and its channel name.
  Identifier lookups are a sorted table and a binary search.
- **The tree's preorder is computed rather than assumed.** `Resolved::preorder` walks from the
  roots with siblings in their stored order — which is draw order — and is what
  `Runtime::nodes` returns. Stored order and preorder coincide only in a canonical file.
- **Bindings are held in ascending binding identifier**, and each node carries the positions of
  the bindings targeting it in that order. That is the order [evaluation.md](../evaluation.md)
  section 4 fixes stage 4's sum in, so the order is the data's before a stage exists to take it.
- **`Runtime` holds an installed puppet**: the puppet unchanged, the resolution, the pose, the
  previous-frame transform store, the clamp-report buffer and the counters. Everything on its
  surface except the stages has a body — install, resolution, the handle-to-identifier reports,
  `connect_channel`, `mapping_targets`, `pose`, `clamp_reports` and `advance`.
- **`Pose` is the posed tree's storage, sized once at install**: flat buffers with a span per
  entity rather than a vector per node, because a vector per node is an allocation per node and
  the thing most easily grown inside a frame by accident. `frame`, `parameter`,
  `composed_transform` and `deformation` read it. `transform` and `vertices` still panic —
  their content is stages 5 and 6, and the panic names task 6.
- **`advance` is the frame loop's own bookkeeping and nothing else**: the clamp reports cleared,
  the accumulated-transform buffer **swapped** with the previous-frame store rather than copied,
  every buffer reset to the rest state, the frame counted. Stages 1 to 6 are where tasks 4 to 8
  write. Nothing in it allocates, resolves a name, or reads the puppet.
- **The rest state is what an install produces and what every frame resets to**: each parameter
  at its neutral keypoint, each node at its authored transform, every deformation offset zero.
  It is a copy out of install-time values, so the reset reads no puppet data and allocates
  nothing.
- **`Counters::name_resolutions`** rises once per channel mapping at install and once per
  `Runtime::connect_channel`. Nothing else in the crate resolves a name.
- **`Runtime::mapping_targets`** derives Live's list: a parameter is offered when it is
  `mappable` **or** something is mapped to it, ordered by stored presentation order with ties by
  identifier and a parameter carrying none last. Derived at install and never written back.
- **Unit tests** in `resolve.rs`, over a hand-built puppet whose nodes are stored out of preorder
  and whose bindings are stored out of identifier order, and in `runtime.rs`, over the generated
  `probe` workload taken through the archive and the decoder.
- **`ORD-1` and `MAP-1` pass**; nothing that passed before fails. `.test-results/` carries the
  run.

Task 4. Stages 1 and 2, and the playhead stage 2 samples at.

- **`crates/rigel-runtime/src/driving.rs`**, a private module: the response curve, a track's
  value at a time, what an animation's end behaviour does to its playhead, and the two stages as
  free functions over borrowed fields of `Runtime`. Nothing in it allocates, resolves a name or
  searches by identifier — every list it walks and every buffer it writes is built at install.
- **Stage 1** is the response curve and the clamp. The finite check is at the boundary, in
  `Runtime::set_channel` and `Runtime::drive_parameter`, where `docs/runtime.md` puts it;
  normalisation is Live's configuration and never reaches this crate. A parameter whose base
  driver has no data is left where the frame's reset put it, which is its neutral keypoint.
- **Stage 2** writes one value per parameter in place: the base driver, then every playing
  track's contribution — its curve's value **less the neutral keypoint** — added in the order
  `Resolved::parameter_tracks` fixes, then one clamp per axis. A non-finite sum rests that axis
  at its neutral coordinate and reports no clamp.
- **The clamp report is edge-triggered against a per-axis `clamping` flag** held on the
  `Runtime`, so a held clamp reports once and the storage is bounded by the puppet.
- **`Runtime` gained the input and playback state, all sized at install**: the latest value of
  every channel, Studio's drive and which parameters it holds, one `Playback` per animation, and
  the clamp flags. `set_channel`, `lose_sources`, `drive_parameter`, `release_parameter`, `play`,
  `stop`, `is_playing`, `seek`, `playhead` and `raise` all have bodies.
- **`Timestep::seconds` and `as_seconds`**, which is what unblocked every acceptance test that
  advances a frame, and `SceneEvent`'s constructors and `Display`. `InputRefused` and
  `ClampReport` display by identifier and never by name.
- **`predicted_clamps`**, in `clamp.rs`: a pure function of the file. Per axis, the base driver's
  own extent — the response curve's stored output range, the declared range for a physics output,
  the neutral keypoint for a parameter with neither — plus every track's keyframe extent less the
  neutral keypoint, against the range the parameter declares.
- **`Resolved` carries what the stages read**: each parameter's narrowed ranges, its base driver,
  whether a physics node drives it; each animation's length, end behaviour and whether it may
  start; each track's inertness; each mapping's response curve sorted by input; the flat
  parameter spans, which `Pose` is now laid out by rather than computing its own.
- **Unit tests** in `driving.rs` over hand-built tracks and curves, and in `runtime.rs` over a
  hand-built puppet carrying one of everything the stages do — an order-sensitive sum, an
  overflowing one, a two-dimensional parameter, a physics-driven one, an unfamiliar end
  behaviour, an unfamiliar segment mode and a trigger.
- **The acceptance suite went from seven passing to thirty-one**, with nothing that passed before
  failing. `.test-results/` carries the run. Which criteria those are, and which of them are
  green over a puppet that still never moves, is in *Traps*.

Task 2, after the fact: `rigged:triggered` gains **a second animation**, `ribbon`, waiting on
the unraised event name alone, with one track and a `hold` ending. `A_IDLE` keeps all three
triggers, so everything the fixture already carried is unchanged and two animations naming one
event is ordinary — one animation naming one event **twice** is what is invalid.
`crates/rigel-fixtures/src/tests.rs` now reads the triggers per animation, and
`crates/rigel-format/tests/acceptance/animation_shape.rs` does the same where it asserts the
writer's order.

Task 4b. A channel mapping reaches **every axis** of the parameter it feeds, and a response
curve is a function over a domain.

- **`ChannelMapping::channel` and `ChannelMapping::response_curve` are lists, one entry per
  axis**, mirroring `PhysicsNode::output_source` and `output_scale`. The JSON keys stay
  singular, which is this format's existing idiom for a per-axis list — `position`, `value`,
  `output_source`, `output_scale` are all singular and all lists. Both are positional and
  never sorted, since position *is* the axis. `source` stays one per mapping.
- **`Rule::OneEntryPerAxis`**, rejection string `one-entry-per-axis`, in
  `crates/rigel-format/src/validate.rs`: one channel and one curve per axis, both directions,
  both lists, naming the mapping **and** the parameter. A **sibling** of
  `one-coordinate-per-axis` rather than the same rule — see *Decisions*.
- **`Rule::ResponseCurveAtLeastTwoPoints`** and **`Rule::ResponseCurvePointsOrdered`**, in the
  same module: a curve carries at least two points, ascending strictly by input. A non-finite
  input is `numbers-finite`'s alone, guarded so one defect names one rule.
- **Both per-axis lists are bounded by `LimitKind::AxisCount`** in `decode.rs`, which is where
  a physics node's two already are and which `limits.rs` already said covered *every list the
  format states is per axis*. The curve's own `points` keep `ResponseCurvePoints`.
- **Stage 1 drives per axis**, in `crates/rigel-runtime/src/driving.rs`: each axis takes its
  own channel through its own curve, and an axis whose channel is sending nothing is left at
  its neutral coordinate while its neighbour is driven. `ResolvedMapping` carries
  `channels: Vec<ChannelHandle>` and `curves: Vec<Vec<[f64; 2]>>`, both built at install.
- **`clamp.rs`'s `predicted_clamps` reads the curve per axis.** It previously took axis zero's
  curve extent and left every later axis predicting against its neutral coordinate.
- **Seven fixtures** in `crates/rigel-fixtures`: `rigged:two-axis-mapping`, which maps a
  channel to each axis of `rigged`'s two-dimensional `body_lean` and commits what each axis
  takes; `rigged:mapping-channels-too-few`, `rigged:mapping-channels-too-many`,
  `rigged:mapping-curves-too-few`, `rigged:mapping-curves-too-many`;
  `rigged:curve-points-unordered` and `rigged:curve-one-point`.
- **`VAL-31`, `VAL-32`, `MAP-5` and `MAP-6`** in
  [puppet-acceptance.md](../requirements/puppet-acceptance.md), with their acceptance tests in
  `crates/rigel-format/tests/acceptance/validation.rs` and
  `crates/rigel-runtime/tests/acceptance/mapping.rs`, and a fixture row for
  `rigged:two-axis-mapping`.
- **`crates/rigel-workload`** emits a channel and a curve per axis. It already mapped channels
  onto two-dimensional parameters — the parameters a mapping lands on are the first ones
  built, which are the two-dimensional ones — so every generated workload exercises the case,
  and a unit test asserts it does.
- **Unit tests**: in `validate.rs` over both lists in both directions, the axis count read from
  the parameter, both curve rules and the non-finite guard; in `runtime.rs` over a second
  two-dimensional parameter added to the in-crate subject and fed by a two-axis mapping — each
  axis on its own channel, an axis with no data resting while its neighbour is driven, the
  hold outside a stored domain, and Studio's drive refused when any one axis is sending; in
  `rigel-fixtures` that each arity fixture departs on one list by one, and that each curve
  fixture breaks one curve rule; in `rigel-workload` as above.
- [format.md](../format.md) *A channel mapping* and its *Validation* list,
  [evaluation.md](../evaluation.md) stage 1, `schema/puppet.schema.json` and
  `schema/README.md`.

Task 5. Stages 3 and 4, and the grid stage 3 interpolates over.

- **`crates/rigel-runtime/src/composing.rs`**, a private module beside `driving.rs`: stage 3 (a
  binding interpolated against its parameter's current value) and stage 4 (the bindings on one
  node summed into that node's own composed transform and its accumulated deformation) as one
  loop over borrowed fields of `Runtime`. Two keypoints on a one-dimensional axis, four
  bilinearly on a two-dimensional one; a stale binding skipped; translation and rotation summed,
  scale multiplied. Nothing in it allocates, resolves a name or searches by identifier.
- **The keypoint grid is derived at install**, in `resolve.rs`: `Grid` on `ResolvedParameter`
  carries each axis's distinct stored coordinates, ascending, and a flat cell table saying which
  stored keypoint sits at each grid position — `None` where nothing is stored. A binding's values
  are indexed by the keypoint's stored position, which is what the cell table holds.
- **`Pose::composed_mut` and `Pose::deformation_mut`**, `pub(crate)`. Stage 4 composes in place
  onto what the frame's reset put there — the authored transform, and zero offsets.
  `Pose::transform` and `Pose::vertices` still panic naming task 6.
- **Outside a parameter's stored coordinates the first and last are held**, the rule a track's
  keyframes and a response curve already follow. The bracketing pair is then one coordinate
  twice, at a fraction of zero. Found by binary search, never by a scan.
- **Unit tests in `composing.rs`** over a hand-built subject whose two-dimensional parameter has
  a **deliberately sparse** grid — the only thing in reach that can tell an absent corner from a
  dropped one.
- **`rigged:saturating`'s `translation_at_edge` corrected to `[0.0, -50.0]`** and the corpus
  regenerated. Not the implementer's — see *Contradicts docs*.
- `runtime.rs`'s `a_frame_counts_itself_and_leaves_the_rest_state_where_no_stage_writes` is now
  `a_frame_counts_itself_and_repeats_itself`: its premise was that no stage moves a node, which
  this task falsifies. It asserts that three frames with nothing playing produce the same pose —
  which catches a reset that leaves part of the pose for the next frame to accumulate onto — and
  that a node no binding targets is exactly where it was authored. A unit test, not an
  acceptance test.

Task 6. Stage 5, and the geometry the pass leaves for stage 7.

- **`crates/rigel-runtime/src/tree.rs`**: `tree_transform` walks `Resolved::preorder` and composes
  each node's own stage-4 transform with its parent's accumulated one — the child's local
  translation rotated by the parent's accumulated rotation and scaled by its accumulated scale,
  angles summed, scales multiplied per axis. `geometry` writes rest vertices plus stage 4's
  offsets, placed by that transform.
- **`Pose::transform` and `Pose::vertices` have bodies.** `Resolved` gained `rest_vertices` and
  the span table moved there out of `Pose`, so both per-vertex buffers share one layout.
- **Install runs stage 5 once**, so the installed rest state is a real posed tree and
  `Runtime::previous` is seeded with rest **accumulated** transforms rather than local ones.
  Physics reads the accumulated one; this was invisible while the accessors panicked.
- **The non-finite guard is at stage 5 and geometry, not stage 4** — the question task 6's entry
  asked, answered with a reason: `composed_transform` is read elsewhere as *this node's own
  contribution*, and stage 5 can overflow on its own anyway. The fallbacks are in
  [evaluation.md](../evaluation.md), *Nothing non-finite reaches geometry*.
- Eleven unit tests over a three-deep chain stored out of preorder.
- **Two defects in the acceptance suite's own helper**, both fixed by the main session because the
  implementer must not: `digest_from_child` was called with a bare function name where libtest's
  `--exact` needs the module path, so the child filtered every test out; and the parser anchored
  `DIGEST` at the start of a line, where `--nocapture` puts it on the end of libtest's progress
  line. Together they made `DET-1` read as *the criterion fails* while the child was printing the
  right digest. `DET-1` passes.

Task 5b. The separable extension, replacing the identity rule task 5 shipped.

- **`Fill` and `FillPlan` in `resolve.rs`**: the least-squares fit of `f(u,v) = a(u) + b(v)` over
  a parameter's stored grid positions, derived at install. The plan depends only on *which*
  positions carry a keypoint, so it is computed per **parameter** and applied per binding. `Fill`
  stores `a(u)` and `b(v)` rather than the filled positions, so the frame loop does two loads and
  an add, and storage is bounded by twice the binding's own values however pathological the grid.
- **Nothing is built for a complete grid**, a one-dimensional parameter, a stale binding or a
  binding short of a value — so every fixture but the new one costs one pass over the grid and no
  solve.
- **`rigged:sparse-grid`**: a `pupil_position` grid with the fourth corner unauthored, committing
  at three positions what the extension gives **and** what each replaced rule gives there — the
  identity rule, and drop-and-renormalise. No two agree at any case, and one case exists because
  renormalising agrees with the extension on one component and differs only on the other.
- **`crates/rigel-runtime/tests/separable_extension.rs`** reads it. Deliberately **not** in
  `tests/acceptance/`: no criterion covers a sparse grid, and the implementer must not write the
  criterion that judges their own rule.
- [evaluation.md](../evaluation.md) section 3 and [format.md](../format.md) state the separable
  extension, with the identity kept only for the nothing-stored case.

**Decisions made:**

The four settled before the branch are in *Decisions* above, each saying on its own line whether
it touches an `[open]` or `[proposed]` section. Taken while building:

- **One rule, not two, and then not three.** [format.md](../format.md) carried the keypoint half
  and the keyframe half as one `[open]` question, and a fixture per direction per site already
  distinguishes the cases without another rule name to keep in step. The control-point site
  joined the same rule for the same reason.
- **On a control point the rule is ungated — checked on every control point a keyframe carries,
  whatever mode that keyframe declares.** This is **broader than the follow-up brief asked
  for**, which named a Bézier control point. Two reasons. It is exactly the treatment
  `BezierControlValueFinite` has, and the reason it has it: a reader reads `control_points`
  whatever the mode says, `rigged:control-value-nonfinite-without-bezier` exists because the
  mode-gated version let a bad control point through once already, and
  [concerns/security.md](../concerns/security.md) carries the lesson as a checklist entry. And
  gating it would mean a rigger changing a segment from linear to Bézier could turn a valid file
  into one whose solve indexes past an array, without touching the control point — the defect
  arriving a release later, by an edit that looks like a mode change. The cost is that a
  stranger's file carrying a leftover control point at an arity its parameter no longer has is
  now refused; it was already internally inconsistent. A unit test asserts the ungated half
  specifically.
- **`ascends`'s trailing differing-length branch stays.** A *valid* file can no longer reach it,
  but an invalid one does, because `validate` collects every violation rather than stopping at
  the first. Without the branch a keypoint short of a coordinate would read as out of order as
  well, and one defect would name two rules — the opposite of what the one-defect corpus is for.
  Its doc comment now says this.
- **The rejection detail is worded around the counts** — *a coordinate count of 1 against an axis
  count of 2* — because the natural phrasing reads "1 coordinates against 1 axes".
- **Five code comments that asserted the arity question was `[open]` were corrected**, in
  `limits.rs` (the `CoordinateCount` kind and its `FIGURES` note), `decode.rs`
  (`coordinate_list`), `rigel-fixtures`' `PROVISIONAL_COORDINATE_COUNT` and its
  `coordinates-over-limit` builder, `rigel-workload`'s keyframe writer, and the `LIM-1` test's
  doc comment. Each carried the same justification the brief required correcting in
  [format.md](../format.md); leaving them would have left the claim true nowhere and asserted in
  five places. Comments only, no behaviour.
- **`VAL-30`** as the criterion identifier, the next free one.

Task 2, on the surface. Every one of these is a contract tasks 3 to 8 implement.

- **The pass is evaluated in `f32` and the stored form stays `f64`.** Not a new decision —
  `validate.rs` already refuses a value that is finite as a literal and infinite once narrowed
  (`VAL-18`) — but it is the first time anything says which precision that is. Two fixtures
  depend on it: `rigged:float-range` overflows only in `f32`, and `rigged:order-sensitive`'s
  grouping shows only there.
- **A node's own composed transform is exposed beside its accumulated one.** `PHYS-2` asks what
  the physics node's *own* transform became, which the accumulated form cannot answer without
  the caller undoing its ancestors.
- **`Pose::deformation` exposes stage 4's accumulated offsets.** `DET-4`'s expectation is about
  composition order; a vertex position would carry the node's transform as well, which is not
  what was derived by hand.
- **`Embedding::{Studio, Live}` selects nothing in the pass**, and exists because `DET-3` needs
  two things to compare. The test is what keeps it empty.
- **Studio's drive takes the base-driver slot, and is refused when that slot has data** —
  `InputRefused::AlreadyDriven`. *Every parameter has at most one base driver* is a validation
  rule about the file; a driver arriving from an application is the same rule's other side, and
  nothing stated it. `DET-1` and `DET-2` need some way to set parameter values, so the question
  could not be left open.
- **Losing the source and raising the event are two calls.** The scene decides what counts as a
  lost source and whether loss is per source or per puppet is `[open]`; the puppet-side
  behaviour is not, so `lose_sources` is the data stopping and `raise` is the scene saying so.
- **Clamp reports are per frame, cleared by `advance`.** At most one edge per axis per frame, so
  the storage is bounded by the puppet rather than by how long it has run — which is what lets
  `CLAMP-5` assert zero allocation across clamped frames.
- **`predicted_clamps` is a free function of a `Puppet`**, not a method on `Runtime`: `CLAMP-6`
  asks it of a file with nothing installed and nothing playing, and *pure* is half the criterion.
- **Handles are opaque.** A handle exposing its index or its identifier is one somebody can
  store in a file, which is the state [I3](../invariants.md) exists to make unreachable.
  `Runtime::node_id` and `parameter_id` go the other way, for a report.
- **`Counters` carries `name_resolutions` and nothing else.** The counter set is S6's; this one
  is here because a non-zero count is a defect rather than a regression.

Task 2, on the tests and the fixtures.

- **No new criteria document.** `acceptance-planner` normally writes
  `docs/requirements/<area>-acceptance.md`; here the criteria were already written design-blind
  and this task implements them. A second document would be a second list to keep in step, and
  [documentation.md](../documentation.md) would want it indexed. Traceability is in the test
  names and in each test's own comment instead.
- **A criterion with a stored half already asserted in `crates/rigel-format/tests/acceptance/`
  gets only its evaluated half here**, and the comment says where the other half lives. The
  alternative is two tests asserting one thing, which drift.
- **Every committed expectation is read out of the fixture**, including the identifiers of the
  animations to play and the channel value to feed. A test holding its own copy of the plan is a
  test that stops matching the fixture it reads.
- **Every channel value a case feeds lands on a point of its response curve.** Nothing states
  how a curve behaves between its stored points, so a case landing between two of them would
  assert an answer nobody has settled. `rigged:layered`'s curve carries a point at each value
  its cases use.
- **The counting allocator is included from `rigel-format`'s test tree rather than copied.** A
  `#[global_allocator]` is a property of a binary and that file is written to be registered by
  each binary that wants one; a copy would be a second thing to keep in step.
- **`rigged:three-deform`'s three deformations sit on three different parameters whose
  identifiers run the other way from the bindings'.** Bindings are stored in identifier order,
  so ascending binding identifier and collection order are the same order in any canonical file
  and a fixture cannot tell them apart. What it can tell apart is binding order from *parameter*
  order, which is the order a build that walked parameters would use.

Task 3.

- **A handle is a position in the stored collection it names**, and every order anything
  presents is a separate list beside it. The alternative — a handle that *is* a position in
  draw order, or in identifier order — makes every other order an indirection and makes two
  handles for one node possible. Opacity is unchanged: the position is private.
- **The counter counts *names*, never identifiers.** Counting identifier resolutions would make
  it a measure of puppet size that could never be asserted against anything, and the claim it
  carries is that nothing resolves a **name** after install. The only names a puppet carries
  that anything resolves are its channel mappings'.
- **`connect_channel` counts a resolution even when the puppet knows no such channel.** The work
  of resolving a name was done; a source sending a channel this puppet does not use did it too.
- **`Pose::transform` and `Pose::vertices` stay `unimplemented!()` although their buffers are
  allocated.** Returning a node's own transform and its rest vertices would be a *wrong* answer
  rather than a missing one — and `DET-1`, `PHYS-7`, `PHYS-8` and the security sweep over
  physics all digest geometry, so every one of them would have gone green over a puppet that
  never moves. See *Traps*.
- **`Timestep::seconds` was left unimplemented**, which is why no acceptance test that runs a
  frame can pass yet. It is stage 1's finite check applied to the clock, and stage 1 is task 4.
  The in-crate tests build a `Timestep` through the crate-private constructor.
- **Install resolves defensively rather than refusing.** `install` cannot fail
  ([I4](../invariants.md)) and takes a `Puppet` a caller may have built or edited — several
  acceptance tests mutate a fixture and install it. So a reference to nothing resolves to
  `None`, and the preorder walk carries a seen-set and appends whatever it did not reach, the
  way `rigel-format`'s canonical writer already has to.
- **A parameter with no neutral keypoint rests at zero brought inside its declared range.**
  Unreachable for a file that came through a load, because `exactly-one-neutral-keypoint` is a
  validation rule; it exists because install cannot fail.
- **Channels are the distinct names the mappings carry, sorted by name.** Several mappings may
  read one channel, and a handle whose value depended on the order a collection iterated would
  be one more thing standing between two runs and bit-exactness.

Task 4.

- **The narrowing from `f64` to `f32` happens where a stored number becomes an evaluated one,
  and every sum after it is `f32`.** *The pass evaluates in 32-bit floating point* does not by
  itself say whether a keyframe's **interpolation** is done in the stored precision and narrowed,
  or narrowed and then interpolated, and the two differ in the last bits. The stored precision,
  because `LONG-2`'s own reference scan in the acceptance suite interpolates in `f64` and
  narrows the result, and an implementation that disagreed with the reference would be wrong by
  the only measure there is. The response curve follows the same rule, for symmetry.
- **A non-finite sum rests the offending axis at its neutral coordinate, not the whole
  parameter.** `docs/evaluation.md` says *a non-finite sum rests the parameter at its neutral
  keypoint* and separately makes the clamp and the clamp report per axis; nothing says which a
  two-dimensional parameter follows. Per axis, because that is what everything beside it is, and
  because resting an axis whose own sum is finite would be discarding a value that is fine. No
  fixture has a two-dimensional parameter that can overflow, so nothing asserts it either way.
- **An axis whose clamp changed nothing is not clamping**, so a sum landing exactly on a range
  edge reports no edge. The alternative — comparing against the edge — reports a clamp on a
  value that was never clamped, and `rigged:saturating`'s own *free* case lands exactly on the
  edge, so it would report one there.
- **Stage 1's clamp applies to the base driver, and is reported to nobody.** `docs/evaluation.md`
  is explicit that it is not the same clamp as stage 2's; a report from it would be a report
  about a mapped channel rather than about a parameter leaving its range, which is what
  `CLAMP-5` is about.
- **Studio's drive is refused where the parameter is a physics output, or where its channel
  mapping has a value this frame.** *Has data* rather than *exists*: `ADD-5` drives a parameter
  that carries a channel mapping whose channel nothing has connected, and expects that to be
  accepted.
- **A looping playhead is wrapped by `rem_euclid`, so a playhead at exactly the animation's
  length is at its start.** `docs/format.md` says a looping animation *restarts at the last
  keyframe*, which is that. It has a consequence for task 8 — see *Contradicts docs*.
- **The Bézier solve is here, by bisection at a fixed count.** It belongs to task 8 (`INTERP-5`,
  `INTERP-6`), and is written now because stage 2 samples every playing track and a hole in the
  sampler is a panic inside the frame loop. Task 8 owns asserting it; what is here is bisection
  rather than Newton, because a Newton step divides by a derivative a degenerate segment makes
  zero, and a fixed count rather than a convergence test, because the bit-exact claim would
  otherwise depend on the arithmetic.
- **A response curve's points are sorted by input at install.** Nothing in the format requires a
  writer to order them — see *Contradicts docs* — and sorting in the frame loop is not an
  option. A curve with no points produces no base value and leaves its parameter at neutral;
  outside the stored domain the first and last values are held, which is the rule a track's
  keyframes already follow.
- **A channel mapping feeds axis 0 of its parameter.** Also a gap rather than a decision — see
  *Contradicts docs*.

Task 4b.

- **`one-entry-per-axis` is a sibling rule and not `one-coordinate-per-axis`.** The brief left
  the call open. Task 1's reason for folding three sites into one rule is that all three store
  *a coordinate* — a number in the parameter's own space — and that reason does not reach a
  channel's name or a curve. A rejection telling a rigger their mapping breaks
  *one-coordinate-per-axis* would be naming the wrong thing, and the one-defect corpus exists
  so that a rule name is actable. Named for *entry* rather than for the mapping so that a
  physics node's `output_source` and `output_scale` can join it later without a rename — see
  *Contradicts docs*, which is where they stand today.
- **Parallel lists rather than a list of per-axis records.** `axes: [{channel, curve}]` cannot
  go out of step with itself and would need one rule rather than two checks. Rejected because
  the format already answers this question twice — `output_source` beside `output_scale` — and
  a second shape for the same idea is the thing `docs/vocabulary.md`'s argument is about, one
  level down. The cost is that the two lists are counted separately, which the rule does.
- **The JSON keys stay singular.** `channel` and `response_curve` now hold arrays. Every
  per-axis list this format already has is a singular key holding one — `position`, `value`,
  `output_source`, `output_scale` — so `channels` would be the odd one. Nothing has shipped
  (`format.md`: *the format is at 1.1 and no file exists outside this repository's own
  fixtures*), so a reader meeting the old string form fails loudly at the schema rather than
  reading it wrongly.
- **`source` stays one per mapping.** Two axes of one parameter fed from two different sources
  is the niche case of a niche case; the brief scoped the change to the channel and the curve,
  and splitting the field later costs one key. Recorded in `format.md` so it is a decision
  rather than an oversight.
- **An axis whose channel has no data rests at its neutral coordinate while its neighbour is
  driven.** `docs/evaluation.md` says *a parameter whose base driver has no data rests at its
  neutral keypoint* and does not say what a partly-fed parameter does. Per axis, because the
  clamp, the clamp report and the non-finite rest are all per axis already (task 4 settled the
  last of those the same way), and because resting an axis that is being driven would discard
  a value that is fine. **Touches a `[proposed]` section** — `evaluation.md` stage 1, which now
  states it.
- **Studio's drive is refused when a mapping is sending on *any* axis**, not per axis. Deciding
  it per axis would mean two base drivers on one parameter, settled per frame by which channels
  happened to arrive — which is exactly the precedence rule `evaluation.md` refuses.
- **The name-resolution counter rises once per axis at install**, not once per mapping. Each
  axis names its own channel and each name is a separate resolution. Task 3 recorded the
  per-mapping figure as an assumption nothing asserts; it is now per entry.
- **Too-few goes on the two-dimensional parameter and too-many on the one-dimensional one.**
  Not only task 1's reason — it is forced. `AxisCount` is 2, because a parameter is one- or
  two-dimensional, so a third entry is refused by the **reader** and the fixture would be
  attributable to the limit rather than to the rule. Found by `rigged:mapping-channels-too-many`
  being rejected with no violations at all.
- **The install-time sort of a curve's points stays**, although `response-curve-points-ordered`
  now makes a validated file's points already ascend. Install cannot fail ([I4]) and takes a
  puppet a caller may have built or edited, and stage 1 binary-searches, which answers
  unordered points wrongly rather than failing. Its doc comment says this, the way `ascends`'s
  unreachable branch does.
- **The ordering check skips a non-finite input**, so a non-finite curve point names
  `numbers-finite` and nothing else. `keyframes-ordered` has the same hazard and no such guard
  — reported rather than changed, since no fixture reaches it.
- **`VAL-31`, `VAL-32`, `MAP-5` and `MAP-6` were written by the implementer**, which task 1 did
  for `VAL-30` and for the same reason: the criteria are this task's *Done when*, and a
  criterion with no test is not coverage. What keeps them honest is that every expectation is
  **committed in the fixture and read out of it**, hand-derived from `docs/evaluation.md`, so
  no test holds its own copy of the arithmetic.
- **`MAP-2` and `MAP-3`'s tests gained a `send` helper** that connects and feeds every channel
  a mapping names. That is a type-driven widening — `mapping.channel` is a list now — and not
  a weakening: both still assert exactly what they asserted.

Task 5. The first is in *Decisions* above, as it touches a `[proposed]` section.

- **Stage 3 and stage 4 are one loop.** Holding each binding's contribution first would need a
  per-binding buffer — for a deformation binding, one offset per vertex — allocated at install
  and written once per frame for a reader that is the sum immediately after it. The numbers and
  their order are identical.
- **The sum over the four bilinear corners is taken in ascending grid position.**
  `evaluation.md` fixes the order of the sum *across bindings* and says nothing about the order
  within one interpolation. Ascending grid position is ascending keypoint position, which is an
  order the file fixes rather than one an iteration decides.
- **The grid's coordinates stay `f64`, and the narrowing is the binding's contribution.** The
  boundary task 4 settled falls here at the interpolated contribution: the weights and the
  interpolation are `f64`, the contribution narrows once, and the sum across bindings is `f32`,
  which is what `DET-4`'s committed expectation depends on. Deriving the coordinate set *after*
  narrowing would also merge two stored coordinates differing only below `f32`, giving a grid
  the file does not describe.
- **Nodes are walked in stored order.** Each node's sum is over its own bindings and no node
  reads another's, so the walk decides nothing; preorder is stage 5's business.
- **The stored `values` variant decides what a binding drives**, not `Binding::kind`. The decoder
  reads the values under the kind, so the two agree for anything that came through a load, and
  the variant is the one carrying the numbers.
- **Stage 4 does not guard against a non-finite contribution.** The non-finite rule in
  `evaluation.md` is stage 2's clamp, and `CLAMP-3`, `UNF-1` and the security sweep all judge
  geometry, which is task 6's. Carried into task 6's entry as a thing to confirm rather than
  inherit silently.


**Contradicts docs:**

- **[puppet-acceptance.md](../requirements/puppet-acceptance.md) *Criteria not written* has no
  arity row to retire.** This assignment and the brief both say one retires. It is not there and
  it is not in this file's history: the question lived in [format.md](../format.md)
  *Validation*, in the `CoordinateCount` note, and in
  [concerns/security.md](../concerns/security.md) — nowhere in that table. `VAL-30` was written
  fresh rather than promoted.
- **[concerns/security.md](../concerns/security.md), the entry *Evaluation never indexes one
  stored array by a count taken from another without a rule making them agree*, is now false in
  all three of its claims.** Its *Catches:* line says validation zips them *today*, that a
  surplus coordinate is range-checked against nothing and an empty one against nothing at all,
  and that it ties to the arity `[open]` "which nothing may assume an answer to". The rule is
  the answer, and the entry's `test` tag is now discharged by `VAL-30`. Not touched — out of
  this task's scope.
- **[plan.md](plan.md), the row on the three `Provisional` limits**, says `CoordinateCount`'s
  figure "is chosen so as **not** to answer the keypoint/keyframe arity `[open]`". The figure
  stands and the justification does not; the replacement is in [format.md](../format.md). Not
  touched — explicitly out of this task's scope.
- **[puppet-acceptance.md](../requirements/puppet-acceptance.md) *Concern entries carried* has
  no row for that security entry**, although every other security entry with a criterion has
  one. `VAL-30` is where it now lands.
- **A Bézier control point's arity was asserted in two places and enforced nowhere.**
  `crates/rigel-format/src/puppet.rs` said a control point is "shaped like keyframes, so a
  control point's arity follows the parameter's axes", and
  `crates/rigel-format/schema/puppet.schema.json` repeated it in its description, while nothing
  checked it. **Closed** on the owner's decision in the follow-up: the rule now covers control
  points and both descriptions name it.

Task 2. **Read this list before task 3** — four of these decide something an implementer would
otherwise settle alone.

- **A transform binding's scale delta has no identity, and the corpus assumes one answer while
  the specification implies the other.** [evaluation.md](../evaluation.md) says transforms *sum
  componentwise — translation, rotation angle and scale each accumulated on their own*, and
  task 1 settled that a binding's values are **deltas**. A delta that changes nothing is `0`
  for translation and rotation; for scale it is `1`, and `rigged`'s own transform bindings write
  `scale: [1.0, 1.0]` in the slot that means *no change*. Summed, three such bindings treble the
  node. Either scale composes multiplicatively — and *componentwise sum* is wrong for one of the
  three components — or the neutral scale delta is `0` and every transform binding in the corpus
  is wrong. **Nothing states which.** No test in this suite depends on the answer, and
  `physics.rs` says so where it reads translation and rotation only.
- **`inf - inf` is unreachable under the specified order.** `CLAMP-3` asks for *the case where
  the sum overflows to infinity and the case where it is `inf - inf`*. Summed strictly in the
  specified order, finite contributions can reach `±inf` and never `NaN`: a `NaN` needs an
  infinity of each sign and no single contribution is infinite. `rigged:float-range`'s quartet
  is `+inf` left to right and `inf - inf` only to a build that sums positives and negatives
  separately or pairwise — so the fixture catches the regrouping build, which is worth having,
  but [evaluation.md](../evaluation.md) reads as though the conforming path produces the `NaN`
  and it cannot.
- **How a parent's transform and a child's combine is stated nowhere.**
  [evaluation.md](../evaluation.md) stage 5 says transforms *accumulate from the root down* and
  stops. Stage 4's rule is componentwise summation, so `PHYS-2` asserts that a descendant's
  accumulated translation is its ancestor's plus its own — the only reading consistent with the
  stage above it. If stage 5 is meant to be matrix composition, that test is wrong and the
  document owes a sentence.
- **What a track contributes before its first keyframe is stated nowhere.**
  [evaluation.md](../evaluation.md) says what happens at the **end** — loop, hold, release — and
  nothing about a playhead before a track's first keyframe, which a seek reaches and which
  `LONG-2` asks for by name. `long_2_a_seek_agrees_with_a_reference_scan` assumes the first
  keyframe's value, which is what both incumbents do and the only continuous reading, and says
  so in its own comment.
- **Nothing states how a response curve behaves between its stored points.**
  [format.md](../format.md) gives a mapping *a response curve*,
  [performing.md](../requirements/performing.md) says whose intent it is and what its input
  domain is, and neither says what happens between two points or outside the first and last.
  Worked around rather than assumed: every committed case feeds a value that is a point of its
  own curve.
- **`DET-1` and `ADD-5` both name `rigged` for a clause `rigged` does not satisfy.** Each asks
  for *three bindings touching one node* or *a node receiving several bindings*; `rigged`
  carries a transform binding and a deformation binding on the face part, which do not sum with
  each other, and its catalogue row says exactly that. `rigged:three-deform` is the fixture that
  satisfies the clause and both tests say so where they use it. `DET-1` evaluates `rigged` as
  well, because the criterion names it.
- **`LONG-2` asks for a *reference linear scan* over a fixture that is not linear.**
  `crates/rigel-workload` puts a stepped, an inverse-stepped and a Bézier segment into every
  eleven keyframes, so a linear scan has nothing to agree with across those segments. The test
  samples every keyframe time — where the value is that keyframe's whatever mode opens or closes
  there — and the interiors of linear segments only. The other three modes are `INTERP-1`'s and
  `INTERP-5`'s, over the fixture built for them.
- **`ORD-1`, `MAP-1` and `MAP-2` are written in terms of *the targets Live offers*, and Live is
  a shell that prints and exits.** The list is derived data — stored presentation order, with
  `mappable` **or** the presence of a mapping — so it is the runtime's and is asserted over
  `Runtime::mapping_targets`. If it is ever decided that Live derives this itself, those three
  tests move.
- **`INTERP-3` is an editing criterion in an evaluation subsystem.** *For every operation that
  inserts or deletes a keyframe … and undo restores the bytes exactly* needs operations no crate
  has. Its stored half is already in `crates/rigel-format/tests/acceptance/`; the rest is owed
  by whatever builds Studio's timeline. The assignment's table lists `INTERP-*` as this
  feature's.
- **`CLAMP-7` is a gate on an interface that does not exist.** A person authoring a layer that
  exceeds a parameter's range in Studio cannot be gated until Studio can author one.
- **`rigged:three-deform` was named by `DET-4` and described in no fixture row.** Added.
- **[testing.md](../testing.md)'s harness table says counters live in `tests/counters/` and the
  soak in `tests/soak/` in `rigel-runtime`.** Neither exists yet, and this task deliberately did
  not create them: the counter set is S6's. Mentioned because the table reads as though they
  are there.

Task 3. The first two are the ones worth routing.

- **Nothing resolves "at load", and five documents say it does.**
  [vocabulary.md](../vocabulary.md)'s **Handle** entry — *what an identifier resolves to once, at
  load* — [invariants.md](../invariants.md) I3 — *resolving identifiers down to handles or
  indices once at load is required* — [runtime.md](../runtime.md) *Counters are the requirement*
  — *identifiers resolve to handles once, at load and at source connection* —
  [evaluation.md](../evaluation.md) *What the frame loop may not do* — *when a source connects
  and when a puppet loads* — and [concerns/performance.md](../concerns/performance.md)
  *Physics timing* — *previous-frame transform storage is allocated at load*. A load returns a
  `Puppet` whose references are all still identifiers; the moment both of those things happen is
  **install**, which `runtime.md` itself insists two sections earlier is a separate step with a
  complete puppet between it and the load. The same document says both. It is worth fixing
  rather than reading past, because a reader looking for the resolution looks in `rigel-format`,
  where there is none and must be none.
- **[evaluation.md](../evaluation.md) says parameter *names* resolve to handles.** Same row:
  *channel **and parameter** names resolve to handles*. Nothing stored names a parameter — a
  channel mapping names its parameter by identifier, which is [I3](../invariants.md) — so there
  is no parameter-name resolution anywhere and the counter can never count one. The clause
  describes a thing the format rules out.
- **`crates/rigel-runtime/src/pose.rs` said all three transform components sum.**
  `PosedTransform`'s doc comment was written at task 2, before the owner settled that scale
  multiplies, and `evaluation.md` section 4 now says otherwise. Corrected in place: it is this
  crate's own comment, not a document.
- **`crates/rigel-runtime/src/lib.rs` said every body in the crate is `unimplemented!()`.** True
  when task 2 wrote it. Corrected, and it now says what is behind the surface and what is not.
- **`Runtime`'s own doc said install creates every playback state a puppet can reach.** It does
  not — see *Deferred* — and the doc now names the task that will.

Task 4. The first is the one that needs somebody else's hand.

- **`LOST-3` and `LOST-4` cannot both pass over `rigged:triggered` as it is built, and the
  fixture is what is wrong.** `rigged:triggered` hangs every trigger — `on_load`, `source_lost`
  and the unraised `plugin_ribbon_snapped` — on `A_IDLE`, the only animation `rigged` carries.
  `LOST-4` raises each recognised event and asserts `A_IDLE` starts; `LOST-3` raises the same
  events and then asserts that every animation waiting on the unraised name is **not** playing,
  which is `A_IDLE` again. Both tests read their criteria correctly: what is missing is an
  animation behind the unraised name **alone**, which is what `LOST-3`'s *the other triggers are
  unaffected* presumes. `LOST-3` is red for this and nothing else, and the fix is a fixture
  change that `docs/testing.md` says the implementer is the one person who must not make.
- **Nothing states which axis of a two-dimensional parameter a channel mapping feeds.**
  [format.md](../format.md) *A channel mapping* gives a mapping a channel, a parameter and a
  curve; a curve takes one number to one number; and [evaluation.md](../evaluation.md) stage 1
  clamps *to the parameter's range* without saying where the one number lands. Implemented as
  axis 0, the rest left at their neutral coordinate. No fixture maps a channel to a
  two-dimensional parameter, so nothing asserts it.
- **Nothing states the shape of a response curve.** The validator requires its points to be
  finite pairs and nothing else: not that there are at least two, not that they ascend by
  input, not what input domain they must cover.
  [performing.md](../requirements/performing.md) *Normalisation is the recipient's* says the
  curve is *defined over the normalised channel* and [evaluation.md](../evaluation.md) says it
  takes *the normalised channel onto the parameter's axis*, and neither pins the domain. Task 2
  recorded the between-the-points half of this and the owner settled it as linear; **the
  ordering, the emptiness and the domain are still open**, and the code works around all of
  them rather than assuming.
- **`InputRefused` has no variant for an interval that is negative rather than non-finite**,
  although `Timestep::seconds`'s own doc comment says it refuses both. `NotFinite` is returned
  for a negative interval. Nothing asserts the variant, and adding one would be public surface
  nothing reads.
- **`LONG-1` and `LONG-2` compare a two-dimensional parameter's value against a single
  coordinate.** `expected_parameter` in the acceptance suite sums `position[0]` and returns one
  `f32`, and the parameter it is asked about in `long-animation` declares two axes — so the
  assertion compares a two-element run with a one-element vector and can never hold. Task 8's
  to settle; reported here so that it is not read as an implementation failure.
- **`INTERP-1` and `INTERP-5` sweep a segment's closing endpoint over an animation that loops.**
  Both seek to the last keyframe's time, where a looping playhead has already wrapped to the
  animation's start, so the value they read is the **opening** keyframe's. `docs/format.md` says
  a looping animation *restarts at the last keyframe*, so the wrap is the specified behaviour
  and the sweep's endpoint is the thing to reconcile. Task 8's, and the reason those two fail
  at their last sample rather than anywhere in the interior.

Task 2, found when `LOST-3` and `LOST-4` were run against the first implementation of dispatch.

- **`rigged:triggered` could not satisfy `LOST-3` and `LOST-4` at once, and the fixture row is
  why.** [puppet-acceptance.md](../requirements/puppet-acceptance.md) described *an animation*
  carrying all three triggers, while `LOST-3` asserts that *the animation behind the unraised
  name never starts* and that *the other triggers are unaffected*. With all three on one
  animation those are the same animation: the load event starts it, correctly, and there is
  nothing left for the unraised name to fail to start. The clause presumes an animation behind
  the unraised name **alone** and the fixture had none. Fixed in the fixture, as
  [testing.md](../testing.md) requires — the implementer must not be the one adjusting the
  material their code is judged against — and the fixture row now describes the second
  animation and says what it is for.
- **`the_writer_canonicalises_what_the_reader_accepts` asserted trigger order across the whole
  document.** [format.md](../format.md) orders **an animation's** triggers by event name, and
  that test collected every trigger in `puppet.json` and sorted the lot. It passed only while
  exactly one animation in the corpus carried any, and went red the moment a second did —
  against a writer that is behaving correctly. Now asserted per animation. Worth noting because
  the same assumption is easy to make again: no collection in this format is ordered across the
  entities that own it.

Task 4b. The first two are the ones worth routing.

- **A physics node's `output_source` and `output_scale` are stated to be per axis and nothing
  checks it.** [format.md](../format.md) says they are *per axis of that parameter*,
  `crates/rigel-format/src/limits.rs` says `AxisCount` bounds them *because* the document says
  so, and `crates/rigel-format/src/puppet.rs` repeats it on both fields — and no rule compares
  either length against the parameter's axes. The validator reads `output_scale` only for
  finiteness. This is the *same* defect this task exists to fix, on the base driver whose shape
  was copied: `rigged`'s own physics node drives a one-axis parameter with
  `output_source: ["length"]`, and the in-crate subject in `runtime.rs` drives a one-axis
  parameter with **both lists empty**, which no rule refuses. `one-entry-per-axis` is named so
  that it can take them without a rename. **Not touched — physics is out of this task's
  scope**, and the new rule is written to be extended rather than replaced.
- **[vocabulary.md](../vocabulary.md)'s *Channel mapping* entry says *a puppet's assignment of
  a channel to one of its parameters*.** It is now a channel **per axis** of one parameter. The
  entry's negative half — not a binding, Studio edits bindings and Live edits mappings — is
  unaffected. Worth fixing because that document governs, and because the singular reading is
  exactly the assumption that produced the defect.
- **[performing.md](../requirements/performing.md) *Normalisation is the recipient's, shaping
  is the rigger's* speaks of a mapping's curve in the singular throughout**, and *Channels have
  default names* says **a mapping names a channel, and may name a source**. Both now understate
  it: a mapping names a channel per axis. The *source* half is unchanged and is now a stated
  decision rather than a silence — one source per mapping, not per axis. Neither section's
  argument changes; the arity in its sentences does.
- **Nothing in any document gave a response curve an input domain, and the gap is wider than
  task 4 recorded.** `performing.md` says the curve is *defined over the normalised channel*
  and `evaluation.md` says it takes *the normalised channel onto the parameter's axis*. Neither
  says the stored points must cover that channel, and the rules settled here deliberately do
  **not** require it: a curve stored over part of the channel is legal and holds its end values
  outside. So *defined over the normalised channel* is true of the mapping and false of the
  stored points, and `rigged:two-axis-mapping` is a valid file whose second curve spans
  `0.25..0.75`. `evaluation.md` now states the holding rule; `performing.md`'s sentence is the
  one that still reads as though the stored curve spans the channel.
- **`crates/rigel-runtime/src/clamp.rs` predicted a clamp from axis zero's curve alone.** Its
  own doc comment says the prediction is *per axis*, and the body wrote the base driver's
  extent into `reach.first_mut()`. Fixed for the mapping here. **The physics branch beside it
  is still axis zero only** — it reads `parameter.axes[0].range` for a parameter a physics node
  drives, whatever its axis count. Left alone as physics, and the doc comment now says so
  rather than claiming otherwise.
- **[format.md](../format.md)'s canonical-ordering section lists what is ordered by identifier
  and what is exempt, and a per-axis list is neither.** A mapping's two lists, like a
  keypoint's coordinates and a physics node's output lists, are positional — sorting them would
  change which axis an entry belongs to. The section's exceptions name keypoints, keyframes and
  triggers, and separately argue the control-point pair; it has no general statement that a
  per-axis list is positional, which is now four places that rely on one. Stated in *A channel
  mapping* for the mapping's own two.
- **`docs/testing.md` says an acceptance test is written by an agent that has not seen the
  implementation, and `VAL-31`, `VAL-32`, `MAP-5` and `MAP-6` were written by the
  implementer** — as `VAL-30` was at task 1, for the same reason and with the same mitigation.
  Flagged rather than hidden: if the rule is meant to hold without exception, these four and
  `VAL-30` are what a reviewer should re-derive from the criteria text.
- **`keyframes-ordered` has the non-finite hazard the curve-ordering rule is guarded against.**
  A keyframe time of `NaN` compares as neither before nor after, so `follows` returns false and
  the file names `keyframes-ordered` as well as `numbers-finite`. No fixture reaches it and
  nothing asserts the pair, so it is a latent two-rules-from-one-defect rather than a live one.
  Not changed — out of scope, and changing a rule's behaviour for a case no fixture covers is
  how a corpus quietly stops meaning what it says.

Task 6. The first is the one worth routing.

- **`evaluation.md` says *by composing matrices* and the form stage 5 accumulates into cannot hold
  the result.** Task 6c exists for this; its entry carries the detail. Flagged rather than chosen
  quietly, with the translation made exactly the product's.
- **Nothing stated the order a transform's own components compose in, nor the space a deformation
  offset applies in.** Implemented as scale, then rotation, then translation, with offsets in the
  node's own space. Both change the result rather than the wording, and **`DET-4` cannot catch
  either**, because it reads `Pose::deformation` rather than geometry. Now in
  [evaluation.md](../evaluation.md) section 5–6.
- **`evaluation.md` had no non-finite rule for stages 3 to 6**, although `CLAMP-3`, `UNF-1` and
  the security sweep all judge geometry. The fallbacks the implementation needed are now stated
  there under *Nothing non-finite reaches geometry*.
- **`support::digest_from_child` had two defects**, described under *Built*. Neither was an
  implementation failure and both read as one.

Task 5b. The first is the one worth routing, and it corrects this file.

- **The second case task 5b's brief pinned cannot exist on a derived grid.** *Four corners stored
  with the edges and the centre unstored* is impossible: an axis's coordinate set is the distinct
  coordinates its stored keypoints carry, so four stored corners give a complete 2×2 grid and the
  edges and centre are interpolated points rather than grid positions. Read literally the case
  constrains nothing and a test written for it would assert nothing. **Corrected in task 5b's
  entry**; what survives is *a stored position is never refitted*, which is asserted.
- **The separable extension does not reproduce a bilinear surface in general**, only where the
  interaction is zero. Task 5b's brief and this file both said it did, without the clause. Both
  corrected.
- **[puppet-acceptance.md](../requirements/puppet-acceptance.md) has no criterion for a sparse
  grid**, which is why the rule shipped wrong at task 5 and nothing caught it. A criterion is
  owed and the implementer was the one person who could not write it. **Task 9's**, with the
  other criteria the reviewer re-derives.
- **A fixture row for `rigged:sparse-grid`** was owed in the same table, where every other fixture
  has one. Added by the main session, which is description rather than a criterion.
- **`composing.rs`'s module doc and `resolve.rs`'s `Grid` doc stated the identity rule.**
  Corrected in place — this crate's own comments, not documents.

Task 5. The first two are the ones worth routing.

- **`docs/evaluation.md` section 3 and section 4 disagreed about what an absent grid corner
  contributes**, and the literal reading of section 3 collapses the node. Section 3's *contribute
  zero* predates the owner's 2026-11-29 scale decision and was not revisited.
  [format.md](../format.md) carried the same claim in the same words — *nothing is zero*.
  **Both fixed**, section 3 stating the identity and carrying the reason, `format.md` stating it
  and pointing at section 3. See *Decisions*.
- **`rigged:saturating`'s committed `translation_at_edge` omitted the node's authored transform,
  so `CLAMP-1` could not pass.** The fixture committed `[0.0, -10.0]`, the binding's stored delta
  at the keypoint the clamp lands on; the test compares it against
  `Pose::composed_transform(hair).translation`, and the hair part's authored translation is
  `[0.0, -40.0]`. The fixture's own doc comment — *the transform a test reads there is this
  binding's contribution and nothing else* — shows the authored transform was overlooked rather
  than excluded. **The implementer correctly refused to touch it** ([testing.md](../testing.md):
  a committed expectation is material the implementer must not adjust); fixed by the main session
  to `[0.0, -50.0]`, with the fixture's doc comment corrected to say which reading it is. That
  `composed_transform` includes the authored transform is not in doubt — `physics.rs`'s
  `displacement` helper, `PHYS-2`'s criterion text, `evaluation.md` stage 5 and task 3's reset
  all require it.
- **Task 5's own criteria list named `DET-1`–`DET-6` and most of section O could not pass
  before task 6.** `DET-1`, `DET-2`, `DET-3` and `DET-5` all digest `Pose::transform` or
  `Pose::vertices`, which the task was told to leave panicking. Corrected in the task entries;
  `DET-1`–`DET-3` are task 6's and `DET-5` is task 7's.
- **Nothing states that a binding's n-th value belongs to its parameter's n-th stored keypoint.**
  [format.md](../format.md) says *one entry per keypoint of its parameter* and *one is indexed by
  a keypoint*; a keypoint carries an identifier and a binding's entries do not name one, so
  positional correspondence is the only possible reading and is the one implemented. It is the
  pairing the whole of stage 3 rests on and no sentence says it.
- **[evaluation.md](../evaluation.md) section 3 leaves the behaviour outside a parameter's stored
  coordinates unstated.** Implemented as holding the first and last — the rule a track's
  keyframes and a response curve already follow, and which task 4b wrote into stage 1 for curves.
  A unit test pins it; `INTERP-4` does not reach the case.
- **`tests/acceptance/physics.rs`'s `displacement` helper now conflates a binding's contribution
  with a simulated displacement.** It reads a displacement as `composed_transform` less the
  authored transform, which from this task onward also contains any binding contribution on that
  node. Harmless today — no fixture binds anything to a physics node — and a trap for task 7,
  whose entry now carries it.


**Traps:**

- **Where a defect fixture puts its wrong arity decides whether it carries one defect or two.**
  `ascends` compares positions coordinate by coordinate, so a position short of a coordinate on
  any keypoint but the **first** also reads as out of order against the one before it, and a
  long one on any but the **last** reads as out of order against the one after. The two keypoint
  fixtures are built accordingly, and a unit test in `rigel-fixtures` pins it — without that
  test, a builder edit that moved the change would still produce a rejected file, for the wrong
  rule, with every acceptance assertion still green.
- **`rigged:coordinates-over-limit` now breaks the arity rule as well as the limit, and is still
  attributable only because the reader runs first.** `decode`'s `coordinate_list` refuses the
  list before it is allocated, which aborts the load before `validate` is reached, so `LIM-1`
  still sees `Rejection::LimitExceeded`. Move that check after validation and `LIM-1` starts
  asserting the wrong rule while passing.
- **A new `Rule` variant takes five edits**: the enum, `as_str`, `EVERY_RULE`, the exhaustive
  `match` beside it, and a row in `crates/rigel-format/schema/README.md`. The last is the one
  that is not obvious, and a unit test fails until it is there.
- **The control-point fixtures have a second neighbour to clear.** A control point carries a
  `time` that must lie inside its segment, and `rigged:bezier-control-time-outside-segment`
  already exists for that; a wrong-arity fixture that also moved a time would be attributable to
  either rule. Both fixtures keep their times inside and their values finite, and the arity-by-one
  unit test now walks control points so a builder edit that drifted would fail there.

Task 2.

- **A fixture whose committed expectation is order-sensitive has to be order-sensitive in
  `f32`.** `1e8 + 1.0` rounds back to `1e8` there and does not in `f64`, so the same fixture
  read at double precision asserts nothing at all. Both `rigged:three-deform` and
  `rigged:order-sensitive` depend on it, and `crates/rigel-fixtures/src/fixtures.rs` says so
  where the figures are.
- **Where the small value sits in the triple decides whether the grouping shows.** With a large
  value, its negation and a small one, the sum is the small value only when the two large ones
  are *not* adjacent in the order taken. `+1e8, +1.0, -1e8` gives `1.0` in the specified order
  and `0.0` regrouped; `+1e8, -1e8, +1.0` gives `1.0` either way and would assert nothing.
- **An expectation on the puppet itself comes back in `Puppet::extensions`; one on an entity
  comes back in `Puppet::preserved`.** The loader has a typed slot for extension data on the
  puppet and on a node, and nothing else — an animation's `x` block arrives as a preserved
  member keyed by owner. `support::expectations` and `support::expectations_of` are the two
  routes, and picking the wrong one finds nothing.
- **Every test reads its pose *after* the frame.** `advance` borrows the runtime mutably and
  returns a `&Pose` tied to that borrow, so `let pose = runtime.advance(..)` then
  `support::digest(&runtime, pose)` does not compile. The suite's shape is
  `runtime.advance(frame());` and then `runtime.pose()`.
- **The across-processes half of `DET-1` computes its own digest first.** A child that panicked
  prints no digest, and a parent that spawned it first would fail with a message about the
  child rather than about the criterion.

Task 3.

- **A rest pose makes a vacuous green easy, and three criteria are sitting on one.**
  `concern_physics_cannot_produce_a_non_finite_or_out_of_range_value`, `PHYS-7` and `PHYS-8` all
  assert something that is true of a puppet which never moves: finite transforms, geometry that
  does not depend on gravity, a save that matches a save at rest. They are red today only
  because `Pose::transform` and `Pose::vertices` panic. **Whoever implements stage 5 turns all
  three green in the same commit**, and should check at that moment that each is asserting
  something rather than enjoying the rest pose.
- **Stored order is not preorder, and no fixture can tell.** Every canonical file has the two
  equal, so a build returning `puppet.nodes` straight out of `Runtime::nodes` passes over the
  whole corpus. The same holds for ascending binding identifier against collection order, which
  task 2 recorded for `rigged:three-deform`. Both are pinned by a unit test whose subject stores
  them the other way round on purpose.
- **A `Puppet` reaching `install` has not necessarily been validated.** `install` returns a
  `Runtime` and not a `Result`, and the acceptance suite installs fixtures it has edited. An
  implementation that indexed a children map directly would hang on a cycle rather than refuse
  it, and `rigged:cycle` never reaches `install` to say so.

Task 4.

- **Task 3's rest-pose trap fired, and these are the criteria it caught.** `CHAIN-2` and
  `PHYS-10` are now **green over a puppet that still never moves**. `CHAIN-2` asserts that
  evaluating a chain deformer bakes nothing into the file, and nothing deforms; `PHYS-10`
  asserts that zero gravity stops every pendulum, and every displacement it reads is
  `composed_transform` less the authored transform, which is zero for every node until stage 4
  exists. They were red only because `play` and `advance` panicked. **Whoever lands stages 4
  and 6 must re-read both**, because nobody re-examines a green test unless they already knew
  to.
- **`concern_the_frame_loop_allocates_nothing` is green and measures less than it will.** It
  runs frames over `rigged:physics-chain` with nothing playing, so what it covers today is the
  bookkeeping and stages 1 and 2. Each later stage has to keep it green over more.
- **`CLAMP-4` is green for a structural reason rather than an evaluated one.** The pass never
  writes back, so two saves taken in different states are equal however little the pass does.
  It will stay green through every later task without asserting more than it does now.
- **Where a frame's output is `0.0` for several reasons at once, an assertion cannot tell them
  apart.** `END-3` fails with *the releasing animation contributes nothing at its last
  keyframe*, `left: [0.0] right: [0.0]` — an `assert_ne!` against a resting value that is also
  zero. The same shape will recur in stage 4: a parameter at neutral, a contribution of nothing
  and a node that never moved all read alike.
- **`Pose::parameter_mut` is re-sliced per parameter rather than held across the track loop.**
  A `&mut [f32]` held while `Resolved` is read is fine; one held across a push into the clamp
  reports is not. Re-slicing is an index pair and costs nothing, and the shape is deliberate.

Task 5b.

- **A fit over constant data must come back *exactly* constant.** Every transform binding in the
  corpus writes `scale: [1.0, 1.0]` in the slot meaning *no change*, so a fill returning
  `0.9999999` would shrink nodes invisibly across the whole corpus. Pinned by a test.
- **A derived grid cannot be sparse the way task 5b's brief described**, so a test written for
  that case literally passes having asserted nothing. See *Contradicts docs*.
- **The install-time solve is cubic in `rows + columns`, per sparse two-dimensional parameter.**
  `KeypointCount` bounds that at about 512, and `ParameterCount` is `stress(150)`, so a file
  carrying many sparse two-dimensional parameters can make an **install** take seconds. Nothing
  in the frame loop, and unreachable for an ordinary rig — every complete grid skips the solve
  entirely. But install is on the path a streamer waits on and the input is a file from a
  stranger, so it is a resource-exhaustion question rather than a defect. **Owed: a concern entry
  and a measurement**, routed at task 9 rather than written here, because `docs/concerns/` is
  also being edited on `requirements/value-origin` and the two would conflict.

Task 5.

- **An absent grid corner is not a corner to be dropped from the average.** A build that
  interpolated over *however many corners happen to be stored* passes every full-grid fixture in
  the corpus — which is all of them — and differs only on a sparse grid. `rigged`'s `body_lean`
  is a complete 3×2, so nothing in the corpus can tell the two apart; the in-crate subject's
  sparse grid is what does, and its committed value is chosen so the two builds differ.
- **The scale identity is invisible wherever every corner is stored**, because a weighted sum of
  corners that are all `1.0` is `1.0` either way. It shows only where a corner is absent — the
  same sparse grid as above.
- **A fixture's committed transform expectation must say whether it includes the authored
  transform.** `CLAMP-1` is the live case. `DET-4` and `ADD-5` escape it only because a
  deformation's rest value is zero, so authored-plus-contribution and contribution-alone agree.
  Every later transform expectation will meet this.
- **The fixture corpus is committed bytes and a builder edit does not regenerate it.**
  `crates/rigel-format/tests/fixtures` is read by the suite;
  `cargo run -p rigel-fixtures -- crates/rigel-format/tests/fixtures` rewrites it, and
  `scripts/fixtures-check.sh` is what notices. Editing `fixtures.rs` alone leaves the old bytes
  on disk and the test reading the old expectation — which looks exactly like the fix not
  working. It cost a confused re-run on `CLAMP-1`.
- **A grid derived after narrowing to `f32` is a different grid.** Two stored coordinates
  differing below `f32` would merge into one cell and one of the two keypoints would become
  unreachable — silently, and only on a rig authored finely enough.

Task 4b.

- **`AxisCount` is 2, so a per-axis list cannot be made *too long* against a two-dimensional
  parameter.** The reader refuses the third entry before the validator runs, and the fixture
  comes back `Rejection::LimitExceeded` with **no violations at all** — which reads as *the
  rule did not fire* rather than as *a different gate caught it*. The too-many fixtures
  therefore sit on a one-dimensional parameter. The same trap is waiting for anyone who later
  brings a physics node's output lists under the rule.
- **The whole generated corpus already mapped channels onto two-dimensional parameters.**
  `rigel-workload` lays the two-dimensional parameters out first and hands mappings
  `plans[0..channel_mappings]`, so `probe` maps both of its mappings onto two-dimensional
  parameters. Nothing caught the one-axis defect because the **validator** had no rule, not
  because no workload reached the case — so the workload is a place a regression here will
  surface loudly, and a place where forgetting to regenerate `digests.txt` looks like a
  generator bug.
- **A unit test that widens a parameter has to widen its mapping too.**
  `the_coordinate_count_is_read_from_the_parameters_axes` pushes a second axis onto the subject's
  parameter and went red naming `OneEntryPerAxis` twice — correctly. Any later test that gives
  a mapped parameter another axis will do the same, and the failure reads as though the new
  rule is wrong rather than as though the subject is now invalid.
- **Two of `rigged:two-axis-mapping`'s committed values exist only to tell holding from
  extrapolating.** Axis one's curve spans `0.25..0.75` with outputs `0.4` and `0.9`: holding
  gives `0.4` at a channel of `0.0`, extrapolating gives `0.15`, and both are inside the axis's
  declared range, so the **clamp cannot rescue an extrapolating build**. Had the curve been
  `0.0`–`1.0` over that domain, extrapolation would clamp back to the held value at one end
  and the fixture would assert nothing there. The same hazard as the order-sensitive triple.
- **`MAP-5`'s *one channel moves one axis* half needs the fixture's `neutral`.** A build that
  fed one value to both axes passes every whole-parameter case and fails only that assertion,
  so the case that drives one channel and checks the *other* axis against its neutral
  coordinate is the one doing the work.

**Assumptions:**

- ~~The rule covers a keypoint's `position` and a keyframe's `value` and **not** a Bézier
  control point's `value`.~~ **Superseded by the follow-up on the owner's decision**, which
  brought control points under the same rule, ungated on the segment's mode — see *Built*.
- Decision 2's grid is stated in [evaluation.md](../evaluation.md) only, as the brief routed it.
  Nothing in [format.md](../format.md) describes the stored shape as a grid.

Task 2. Each of these is a place a test asserts something the documents do not state, and each
is in *Contradicts docs* above with the sentence that is missing.

- **A track contributes its first keyframe's value before that keyframe**, asserted by
  `LONG-2`.
- **Stage 5 accumulates a parent's and a child's transform componentwise**, asserted by
  `PHYS-2` on translation.
- **A response curve is not asked about between its stored points.** Worked around rather than
  assumed, but the fixtures are built around the hole and would need revisiting if the answer
  turns out to be something other than *linear between points*.
- **`Runtime::mapping_targets` is where the list Live presents is derived**, asserted by
  `ORD-1`, `MAP-1`, `MAP-2` and `MAP-3`.
- **The physics constants swept in `concerns.rs` stay inside what a file may declare.** The
  sweep sets frequency and gain to a million, which `validate` accepts today because
  `ValidRange::max` is still `[open]`. Task 7 sets those figures; if any lands below a million
  that test needs its constants lowered, and it asserts `validate` accepts them so it will say
  so rather than silently testing an unreachable file.

Task 3.

- **The counter's install contribution is one per channel mapping.** `counters.rs` says it rises
  at install without saying on what. Nothing asserts the figure beyond its being greater than
  zero, so a later task may count differently without breaking anything.
- **The acceptance form of the zero-counter assertion cannot run yet**, because
  `concern_the_name_resolution_counter_is_zero_across_a_frame` plays an animation and sets a
  channel before it advances. The same claim is asserted in-crate over a generated puppet
  instead, and the acceptance one stays red until task 4 and task 8 between them give it the
  calls it makes.
- **Nothing asserts that a frame allocates nothing.** The counting allocator is a property of a
  test binary and this crate must not register one, so the claim belongs to
  `concern_the_frame_loop_allocates_nothing` in the acceptance suite — which cannot advance a
  frame until `Timestep::seconds` exists. The frame loop is written to allocate nothing and is
  unmeasured until then. **Both are now measured** — `Timestep::seconds` exists and both
  concern tests are green.

Task 4. Each is in *Contradicts docs* with the sentence the documents owe.

- **A channel mapping feeds axis 0 of a two-dimensional parameter.** Unasserted anywhere,
  because no fixture maps a channel to one.
- **A response curve's points may arrive unordered, may be absent, and say nothing about their
  input domain**, so stage 1 sorts them, treats an empty curve as no data and holds the end
  values outside the stored domain. No fixture exercises any of the three.
- **A non-finite sum rests the offending axis rather than the whole parameter.** Unasserted,
  because no fixture has a two-dimensional parameter that can overflow.
- **`rigged:triggered` needs a second animation** carrying only the unraised event, which is
  what `LOST-3` is written against. Not made here, deliberately.

Task 5.

- **Stage 4 lets a non-finite contribution through.** A binding storing values that overflow
  `f32`, or a parameter at an extreme multiplied into a scale, reaches `composed_transform` and
  `deformation` non-finite. Unasserted either way: the two criteria that would catch it,
  `CLAMP-3` and the animation-finiteness concern, both read `Pose::vertices`. Task 6's to confirm
  or move.
- **Scale interpolates linearly between keypoints, as every other component does.** It multiplies
  at composition and interpolates by weighted sum within one binding; nothing states whether a
  scale delta between two keypoints should interpolate geometrically instead. No fixture carries
  a scale delta other than `1.0`, so nothing asserts it.
- **The four bilinear corners are summed in ascending grid position.** Unasserted — no fixture's
  committed expectation distinguishes an order within one interpolation, and at `f64` it would
  take values far apart in magnitude to.
- **A grid position carrying two keypoints leaves the later one in the cell.**
  `keypoints-ordered` refuses it, so it is unreachable from a load and exists because install
  cannot fail.

Task 4b.

- **A mapping's `source` qualifies every axis.** Nothing asks for two sources on one parameter
  and nothing asserts it either way; stated in `format.md` so the next reader meets a decision.
- **A physics node's per-axis lists are left unchecked**, and the new rule is named so they can
  join it. If task 7 brings them under it, `rigged` and the `runtime.rs` subject both need
  their output lists filled in first — the subject's are empty today.
- **Nothing asserts the name-resolution counter's per-axis figure** beyond its being greater
  than zero, which is where task 3 left the per-mapping one.
- **No fixture has a two-dimensional parameter whose mapping can overflow**, so task 4's
  *a non-finite sum rests the offending axis rather than the whole parameter* is still
  unasserted. `rigged:two-axis-mapping` could carry it later; it was left out because the
  fixture's job here is the per-axis drive and one fixture carrying two arguments is how a
  committed expectation stops being readable by hand.

**Deferred:**

- **A completeness rule over the grid** — decision 3, deliberately refused, and
  [evaluation.md](../evaluation.md) now says why in the place someone would go looking.

Task 2.

- **The frame-loop concern entries that need counters S6 owns** — work per frame counted by
  playing state, track evaluations per frame equal to the playing tracks, a held animation's
  stated ceiling, and seeking's logarithmic worst case. `concerns.rs` names them and does not
  fake any of them with a timing. The one counter this feature owes, name resolutions, is
  asserted.
- **The soak half of *a looping playhead is wrapped, not accumulated*.** The wrapping itself is
  asserted at `END-1`, ten thousand loops past the end; the four-hour run is S6's.
- **`INTERP-3`, `CLAMP-7`** — see *Contradicts docs*. Neither has anything to run against yet.
- **`tests/counters/` and `tests/soak/` in `rigel-runtime`**, which
  [testing.md](../testing.md)'s harness table names. S6's.

Task 3.

- **Per-animation playback state**, which `Runtime`'s own doc says install allocates so that a
  playback command allocates nothing. What a playing animation has to remember is settled by the
  task that implements playing — task 8 — and allocating a shape nobody has decided would be
  guessing at it. The concern entry stays unasserted until then.
- **`Pose::transform` and `Pose::vertices`** — stages 5 and 6, task 6. The buffers are allocated
  and swapped; the accessors panic.
- **`resolve.rs` carries a module-wide `allow(dead_code)`.** Most of what it resolves is read by
  stages that do not exist, and a reference the resolution did not carry would be one the stage
  that needed it resolved inside the frame loop instead. The attribute goes with the last stage.

Task 4.

- **The blend a track declares.** A track blends in and out over its own `blend_duration`, on a
  start, on a stop and on a release. `END-2` and `END-3` are the criteria that measure it and
  they are task 8's; `Runtime::stop` and a release currently cut the contribution off at once,
  which is what a duration of zero means and what every fixture this task is measured against
  declares. `END-3` is red on exactly this.
- **A seek that is logarithmic *by construction*.** The bracketing keyframe is found by binary
  search on every sample, so a time jump does not scan — but `LONG-3` wants the claim asserted
  and `docs/concerns/performance.md` wants a forward cursor ruled out, and both are task 8's
  with S6's counters behind them.
- **Physics as a base driver.** A parameter a physics node drives has no base value until
  task 7, so it rests at its neutral keypoint. Stage 2 reads nothing about it beyond refusing
  Studio's drive onto it.

Task 4b.

- **Arity on a physics node's `output_source` and `output_scale`** — the same rule, the same
  defect, out of this task's scope. See *Contradicts docs*; `one-entry-per-axis` is named to
  take them.
- **`predicted_clamps`'s physics branch reading axis zero only.** Fixed for the mapping,
  reported for physics, whose own prediction is task 7's anyway.
- **A per-axis `source`.** One key away if anything ever asks.
- **`keyframes-ordered`'s non-finite guard.** The curve rule has one; the keyframe rule does
  not. No fixture reaches it.

Task 5.

- **`Pose::transform` and `Pose::vertices`** — stages 5 and 6, task 6. Still panicking, still
  naming task 6.
- **A physics node's displacement joining the sum after the bindings** — task 7. The place it
  joins is named in `advance`'s remaining comment.
- **`resolve.rs`'s module-wide `allow(dead_code)`** stays: the masks, the textures and the
  physics outputs are still read by stages that do not exist.
- **A guard on a non-finite contribution at stage 4** — see *Assumptions*. Geometry is where
  [I2](../invariants.md) binds, and geometry is task 6's.

---

<!--
Cleanup rule for a completed task: keep the heading, the `done` status, and anything a fresh
session still needs. Delete the working detail. Decisions and handoff entries are never deleted
here — they move out at finish, to the documents that state the resulting rules.
-->
