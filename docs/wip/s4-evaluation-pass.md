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

**Current task:** 2 — the acceptance tests. Task 1 is done.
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

### 2. The acceptance tests, and the surface they bind — `todo`

`acceptance-planner`, which **must not see any implementation** and must run before task 3. The
criteria are already written design-blind; this implements them. It may read
[format.md](../format.md) and [evaluation.md](../evaluation.md), because a test that loads a
file has to know the encoding and one that poses a puppet has to know the order.

**This task declares `rigel-runtime`'s public surface as well as the tests**, which is the shape
S2 and S2b both took — their commits are named *the acceptance tests, and the surface they
bind*. `crates/rigel-runtime/src/lib.rs` is a doc comment today, and tests calling an API that
does not exist do not fail, they fail to compile. So the task declares types, errors and
signatures, each doc-commented with the criterion that drives it, **every body
`unimplemented!()`**. The independence the tests exist for is preserved because there is no
behaviour to encode, not because there is no surface.

Will need fixtures that do not exist — `rigged:three-deform` and `rigged:off-centre-curve` are
named by `DET-4` and `LOST-1` and are not in `crates/rigel-fixtures`. **Hand-authored, using no
project code**, for the reason `puppet-acceptance.md` already states about the generated
workloads: a fixture produced by our writer and read by our reader asserts only that we agree
with ourselves.

**Gate 2 is red from this commit until task 8**, because a written criterion that has no
implementation is a failing test and `#[ignore]` would hide exactly what this task exists to
show. That is expected, it is the same state S2 ran in for four tasks, and **the branch must not
be pushed to a pull request until it is green again.** Local commits are fine.

**Done when** every criterion named under *Acceptance criteria* has a test, each failing at an
`unimplemented!()` in `rigel-runtime` rather than failing to compile, and none is `#[ignore]`d.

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

**Assumptions:**

- The rule covers a keypoint's `position` and a keyframe's `value`, as the decision states, and
  **not** a Bézier control point's `value` — see *Contradicts docs*. A control point is still
  bounded only by `CoordinateCount`.
- Decision 2's grid is stated in [evaluation.md](../evaluation.md) only, as the brief routed it.
  Nothing in [format.md](../format.md) describes the stored shape as a grid.

**Deferred:**

- **A completeness rule over the grid** — decision 3, deliberately refused, and
  [evaluation.md](../evaluation.md) now says why in the place someone would go looking.

---

<!--
Cleanup rule for a completed task: keep the heading, the `done` status, and anything a fresh
session still needs. Delete the working detail. Decisions and handoff entries are never deleted
here — they move out at finish, to the documents that state the resulting rules.
-->
