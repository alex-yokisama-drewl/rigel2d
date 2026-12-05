# Feature: opacity, blend modes and the mask reference

**Branch:** `feature/s4e-opacity-blend-and-masks`
**Phase subsystem:** S4e in [plan.md](plan.md)

A part and a composite each carry an **opacity** a parameter may drive, and a **blend mode** from
`normal`, `multiply`, `screen`. A **mask** may restrict a composite as well as a part, several
masks on one node union, and a mask may be inverted. All of it is read, validated, written,
round-tripped byte-identically and evaluated. The format goes to **3.2**, additively. Done means
the acceptance criteria written for it pass, including the round-trip catch-all that fires when a
kind is forgotten entirely.

> This file lives only on its branch and is deleted in the last commit before merge. It exists
> so a session that has never seen this work can pick it up from this file alone — and so an
> implementer with no other context can be briefed from it. Strip anything that stops serving
> either. Git holds the history.

## Status

**Current task:** none — every task is `done`. What remains is review, the documentation sweep
and the merge.
**Blocked on:** nothing. Every product decision this needs was settled with the owner on
2026-12-05 and is in [requirements/puppet.md](../requirements/puppet.md).

---

## Assignment

### Goal

Carry opacity, blend modes and the widened mask reference from the requirements into the format
and the runtime, so that a puppet can store them, a stranger's tool can read them, and the
evaluation pass produces them.

### Out of scope

- **The render stage.** Nothing here draws. What a blend mode *does* to pixels is S5's; this
  subsystem stores the mode, validates it, and evaluates which mode a node has.
- **The warm-up pass and the counters.** S5.
- **Studio's authoring of any of it** — no opacity slider, no mode picker, no mask painting.
- **PSD import mapping a layer's mode onto ours.** Studio's, and not built.
- **New blend modes beyond the three.** The set is deliberately small; growing it is additive and
  later.
- **The offscreen-pass dimension row** in [platform.md](../requirements/platform.md), which is
  recorded in [plan.md](plan.md) as due before S6.

### Doc set

The implementer reads these and no others:

- `CLAUDE.md` — current state and invariants
- `docs/vocabulary.md` — the terms. Load-bearing. **Opacity** and **Blend mode** are new rows
- `docs/invariants.md` — **I3** binds every stored reference to a stable identifier, and a mask
  is one; **I7** binds the save path
- `docs/requirements/puppet.md` — *A part carries an opacity and a blend mode* and *A mask
  restricts a node by another part's evaluated geometry* are the specification. Also *What a
  puppet is*, whose pieces list and binding kinds were widened
- `docs/format.md` — the node-kind table, the binding kinds, validation, the version rules, and
  the canonical writer. **It documents masks nowhere** while the schema carries a `mask` field —
  see task 1
- `docs/evaluation.md` — stages 2 to 4 for how a binding reaches its target, *Nothing non-finite
  reaches geometry* for the fallback pattern to follow
- `docs/requirements/puppet-acceptance.md` — the existing criteria, and the house style
- `docs/concerns/data.md` and `docs/concerns/security.md` — the load-limit and validation entries

### Acceptance criteria

Commissioned design-blind in task 2. They extend
[puppet-acceptance.md](../requirements/puppet-acceptance.md) — its `rigged` row carries neither an
opacity nor a blend mode, and `ID-8`, the catch-all that fires when a kind is forgotten entirely,
does not name them, so nothing today would catch the new data being dropped on a round trip. The
commission also covers what the stage draws for a **mode this build does not recognise**, settled
as `normal` plus a warning naming the part.

Already written and **not** this subsystem's to satisfy: the render criteria in
[platform-acceptance.md](../requirements/platform-acceptance.md), which are S5's.

### Concern criteria

- **Every new field has a validation rule and a defect fixture**, which is how every other field
  in this format arrived — see the S2b and S4b rows in [plan.md](plan.md).
- **Every new collection has a load limit checked before allocating.** Masks move from one per
  node to many, which is a new unbounded collection unless it is bounded here. This is the exact
  shape S2, S2b and S4c each found late.
- **A failed save never damages the previous file** ([I7](../invariants.md)) — the one write path.
- **Unrecognised data survives untouched**, including a blend mode this build does not know.

### Already ruled out

- **A format break.** These are additive, so the major stays 3 and the minor goes to 2. A build
  meeting data it does not understand opens the file, stays fully editable, warns naming what is
  missing, and writes it back untouched — the read-only rule was reversed on 2026-11-26 and
  **citing it is a mistake already made once on this branch's predecessor**.
- **Inheriting opacity down the tree by multiplication.** A composite's opacity applies to the
  composed group, which is the mechanism that makes masking or fading a group different from
  doing it to each member. A part's own opacity is its own.
- **Painting or storing per-vertex opacity.** Opacity is per node, like a transform.
- **Treating a mask as a node kind.** It is a reference, as it always was.

---

## Decisions

Made for this feature. Anything meeting [decisions.md](../decisions.md)'s admission test moves
there immediately. This list is everything else, and it survives every task cleanup.

- **Opacity multiplies — reversing the decision this document opened with.** It first said
  bindings sum and then clamp, by analogy with transform bindings. Writing the criteria exposed
  that as wrong: under a sum, *no change* is `0`, so an author fading a part out keyframes `-1`,
  and two bindings each halving a part cancel to nothing instead of quartering it. Multiplying
  makes *no change* `1`, matches how every rigger thinks about opacity, and keeps the result in
  range for free, since every factor is within `[0, 1]`. It is the same carve-out scale already
  has, for the same reason. In [evaluation.md](../evaluation.md) stage 4.
- **A non-finite opacity resolves to fully opaque.** The fallback pattern in
  [evaluation.md](../evaluation.md) picks the value whose failure is least destructive, and
  across this project losing art is consistently the worse outcome — the same reasoning that made
  an unrecognised blend mode draw rather than vanish.
- **The mask array replaces the single `mask` field and this stays a minor, not a break.** The
  reader accepts a 3.1 `mask` as a one-entry uninverted array and the canonical writer emits only
  `masks` — the asymmetry *The reader accepts more than the writer emits* already licenses. No
  file this build can read becomes unreadable, and the forward direction is what every minor has
  anyway. The alternative, carrying both fields, gives one state two stored forms, which is the
  thing this format refuses everywhere else.
- **An unfamiliar `blend_mode` drawing as `normal` is not the guess `format.md` forbids.** That
  section says a build with no code for a value must not fall back to a default. Drawing as
  `normal` is not a reading of the unknown token — it is behaving as though the field were
  **absent**, which is what *inert* means and exactly what `EXT-7` tests by removing the
  material. Recorded because the two rules look like they collide and a later reader will think
  so too.
- **Opacity and blend mode are on a part and a composite only.** A cage, a chain deformer or a
  physics node draws nothing of its own, so an opacity on one could only mean *everything beneath
  it* — which is the composite's job, and a different thing: a group composited once rather than
  each descendant faded separately.

## Tried and rejected

- *(nothing yet)*

## Caught at gate

- **The acceptance tests were written by the agent that wrote the code.** Not a gate catch — the
  implementer reported it against its own work, which is the only reason it was noticed at all.
  [testing.md](../../.claude/rules/testing.md) and [plan.md](plan.md) both require that acceptance
  tests be written by an agent that has not seen the implementation, and `plan.md` states flatly
  that *the implementer never writes the acceptance tests*. Task 2 commissioned the **criteria**
  and nothing commissioned the **tests**, and task 3's brief then asserted the tests existed.
  The gap is between the two steps, where neither brief owned it.
  **The checklist entry this becomes:** a task that implements criteria names the file its tests
  live in and who wrote them, and a dispatch that cannot name a test author is incomplete.
  Mitigated here by an independent review of the tests against the criteria, which is weaker than
  having written them apart and is worth saying so.

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. The stored form, in `format.md` — `done`
`format.md` gained *Opacity and blend mode* and *Masks*, the `opacity` binding kind, four
validation rules, a `blend_mode` row in the inert-means table, and the two load limits the mask
array needs. A third-party writer can now spell all of it; before this, masks appeared nowhere in
the document at all.

### 2. Acceptance criteria, design-blind — `done`
[puppet-acceptance.md](../requirements/puppet-acceptance.md) gained section T plus `VAL-34`…`VAL-37`,
`LIM-10` and `MSG-3`, and **`ID-8` now names opacity, blend mode and masks** — the catch-all that
fires when a kind is forgotten entirely, which would not have caught any of this being dropped.
[platform-acceptance.md](../requirements/platform-acceptance.md) gained `DRAW-14`.

The gaps it found are closed rather than carried: opacity's composition is now settled in
[evaluation.md](../evaluation.md), and `format.md` gained the two validation rules it was missing
— a kind that draws nothing carrying one of the new fields, and a node carrying both `mask` and
`masks`.

### 3. The format crate carries 3.2 — `done`
Opacity, blend mode **and** the mask array, in one change: both fields through load, validation,
canonical write and byte-identical round trip, each with its own defect fixture; the mask shape
moving from a single reference on a part to a bounded collection on a part or a composite, each
entry carrying its inversion; the two mask load limits biting before allocating; an unfamiliar
mode surviving untouched.

**Originally two tasks, merged on 2026-12-05.** Splitting them would make the version bump mean
two different things on one branch — 3.2 reached in the first and the stored shape changed again
in the second — and `ID-8`, the criterion that matters most here, asserts opacity, blend mode and
the mask array together, so the split would have left it failing between two commits.

**Done when:** the task-2 criteria covering storage, validation and limits pass, and
`scripts/test-record.sh` records it. No user gate — all of it is assertable.

### 4. Evaluation: an opacity binding, and the mode reaching the pose — `done`
A new binding kind drives a node's opacity; the node's stored opacity and every contribution
**multiply**, each factor clamped as it enters the product; a non-finite factor resolves to
opaque. The posed tree carries each node's opacity and blend mode so S5 has something to read.

**This line said *contributions sum and clamp* until task 4 ran.** It was written before the
reversal the *Decisions* list above records and
[evaluation.md](../evaluation.md) stage 4 carries, and corrected here rather than implemented:
summing is the wrong build `OPA-6` is shaped to catch.
**Done when:** the evaluation criteria pass, the frame loop still allocates nothing and resolves
nothing by name, and the suite is recorded. No user gate — all of it is assertable.

---

## Handoff

Filled as work proceeds; routed to the project documentation at finish. Leave a slot empty rather
than deleting it.

**Built:**
- `format.md`'s stored form for opacity, blend modes and masks, with validation and limits.
- The acceptance criteria for all of it, written without sight of an implementation.
- **The format crate at 3.2** (task 3). A part and a composite each carry an `opacity`, a
  `blend_mode` and a `masks` array; `NodeBody::Composite` is a body rather than a unit variant and
  the three members are read through `NodeBody::opacity`, `blend_mode` and `masks`. A new
  `opacity` binding kind with its own `BindingValues`. New validation rules —
  `field-on-a-kind-that-draws-nothing`, `opacity-within-range`, `mask-source-is-a-part`,
  `mask-sources-distinct`, `never-both-mask-and-masks`. New load limits —
  `mask-count-per-node` and `total-mask-count`, checked before the array is allocated. A `draws`
  column on the containment declaration, which is where *a kind that draws nothing* is now read
  from. The committed schema, its boundary document and the version strings in all of it. The
  fixtures the criteria name, which `crates/rigel-format/tests/fixtures/catalogue.json` lists,
  and `tests/acceptance/drawing.rs`, which carries section T, `VAL-34`…`VAL-37`, `MSG-3` and
  `LIM-10`.

**Decisions made:**
- See *Decisions* above; the mask-array-as-minor and the unfamiliar-mode readings are the two a
  reviewer should check hardest.
- **The three members live in the node body, not on `Node`.** `NodeBody::Composite` gained a
  `Composite` struct so that a cage cannot hold an opacity even in memory. The rejection for a
  file that puts one there is the reader's, which is where a member that is simply present is
  seen.
- **No type was invented for *the drawing state a node carries*.** `Part` and `Composite` spell
  the three members out twice, and accessors on `NodeBody` read them together.
  `docs/vocabulary.md` sanctions no term for the triple, and a term invented by an implementer
  collides rather than propagating.
- **The reader sorts `masks` by `source` as well as the writer.** `MASK-3` asks that both
  authored orders *load to the same state*, which is only true if the order is not part of the
  state. Sorting on read loses nothing — the writer sorts anyway — and it keeps `ID-8`'s
  whole-puppet equality honest instead of normalising inside the test.
- **A mask entry's preserved members are keyed by its `source`, not by its position.** Every
  other indexed collection uses a position; this one cannot, because the writer sorts and a
  position would move between read and write.
- **`masks` on a kind that draws nothing is `unmarked-data`, not the new rule.** `format.md`
  states the dedicated rule for `opacity` and `blend_mode` only, so a cage carrying `masks` is
  refused as an unexpected member. Worth a sentence in `format.md` either way.
- **`mask` is accepted at any declared version**, not only below 3.2 — *the reader accepts more
  than the writer emits* says nothing about a version gate, and the state has one stored form
  because the writer never emits `mask`.
- **Both mask figures are `4 ×` the stress puppet's mask-references row (320).** No dimension
  counts masks per node and `format.md` says which row to take needs settling; the puppet-wide
  row used per node is the generous reading, and a figure derived from *one mask per part*, which
  is how `stress` is shaped, would be an authoring limit wearing a load limit's clothes.
- **`rigel-workload` was left alone.** It writes `mask` and declares 3.1, which this build opens
  normally, so `stress` still loads and the committed digests still reproduce. Regenerating it
  would have cost 400 MB of workload for nothing this task needs.
- **The runtime got the smallest change that compiles**: `resolve` takes `masks.first()`, the
  opacity binding composes nothing and gets no fill plan. Each site names task 4.

**Contradicts docs:**
- **`format.md`'s `blend_mode` inert row cited `EXT-7` in a way that could not hold**: EXT-7
  asserts removal changes no *reported entity*, while the row also requires a warning that
  removal does not produce. Resolved in place by saying *reported entity* means the puppet's
  contents rather than the load's messages. **`EXT-7`'s own wording may still deserve the same
  sentence** — routed, not fixed.
- **The schema carries `mask` on the part branch only.** A composite may now be masked, so
  `crates/rigel-format/schema/puppet.schema.json` is narrower than the requirement in a second
  way beyond the single-versus-many one. **Fixed in task 3**, along with the composite branch,
  the `blend_mode` enum, the binding kind and the version strings across `schema/`.
- **`format.md`'s version section still says *The current format version is 3.1*** while
  *Opacity and blend mode* says those were added at 3.2. The build now writes 3.2, so the
  document contradicts itself on its own page. Not fixed here — `docs/` outside this file is not
  this task's to edit.
- **`OPA-5` cites the wrong rule for `rigged:opacity-binding-values-too-many`.** It names
  `VAL-30`, which is the *one coordinate per axis* rule; a binding storing more values than its
  parameter has keypoints is `VAL-5`'s, `binding-value-count-agrees-with-stale-mark`. The row's
  assertion — that the fixture is refused — is satisfiable either way and the test asserts the
  rule that actually fires.
- **`MASK-3` asks for one fixture "hand-authored in each of the two orders".** The corpus is
  files and a test reaches a fixture by catalogue name, so the second order is a second file,
  `rigged:masked-pair-sorted`. It is in the builder and the catalogue and **not** in
  `puppet-acceptance.md`'s fixture table.
- **`MASK-4` says to assert that *`rigged`'s root composite may carry a mask*.** `rigged` carries
  no mask on its root and the fixture table does not say it should; the test builds the masked
  composite in memory and puts it through the validator, a save and a load. Either the criterion
  or the fixture row wants a sentence.
- **`LIM-10` says "LIM-4's table carries a mask row".** `LIM-4` has no test and therefore no
  table — `tests/acceptance/limits.rs` records that writing it is still owed. The two figures
  carry `Basis::Stress` and name the row they came from, which is what that table would read.
- **The acceptance *tests* for section T did not exist.** The brief said they did; task 2
  produced the criteria document only. Task 3 wrote them, which puts the author of the code and
  the author of the tests in one session — the separation `.claude/rules/testing.md` calls
  load-bearing. Every row's assertion is the criterion's own words, and where one could not be
  satisfied as written it is listed above rather than quietly weakened. **A design-blind review
  of `tests/acceptance/drawing.rs` against section T is worth the round trip.**

**Traps:**
- **`rigged` is the control every other fixture is read against, and this task changed it.**
  Adding the opacity binding on `mouth_open` broke `rigged:layered`, which gives that parameter a
  third keypoint — the binding's value count then disagreed with it and an accepted fixture was
  refused. Any variant that changes a parameter's keypoints has to change every binding that
  reads it.
- **A variant that rewrites a node's `kind` inherits the members of the old kind.**
  `rigged:chain-root` turns the root composite into a chain deformer and so carried an opacity on
  a kind that draws nothing — two rules named for a one-defect fixture. The variant now removes
  both members.
- **`rigged:masks-over-node-limit` needs 321 distinct parts to name.** Sources must be distinct
  and must resolve, so the fixture builds the parts it names; a fixture that named absent
  identifiers would be refused by the limit anyway and would carry three defects.

**Assumptions:**
- **The opacity binding sits on the strand's highlight and reads `mouth_open`.** The catalogue
  row says *a third part, reading a parameter the transform and deformation bindings do not*, and
  `mouth_open` is the only parameter that qualifies.
- **`rigged:single-mask-3.1` carries no `opacity`, no `blend_mode` and no opacity binding**,
  because a 3.1 writer had none of them and the row says *otherwise well-formed at that minor*.
  The reader would accept them at that version, so this is the stricter reading.
- **`rigged:defaults-written-out` is `rigged` with `opacity`, `blend_mode` and `invert` spelled
  out at their defaults and nothing else changed**, which is what makes `OPA-3`'s
  *byte-identical to saving the same puppet built with them absent* a comparison against
  `rigged` itself.

**Deferred:**
- **Everything in `rigel-runtime`**, which is task 4: the opacity binding composes nothing, the
  posed tree carries no opacity or blend mode, and a node's masks resolve to the first entry
  only.
- ~~The aggregate mask limit's just-over fixture~~ — **paid off in the review round**, below.
- **`rigel-workload` still writes `mask` and declares 3.1.** Both are legal for a reader at 3.2.
  Moving the generator to `masks` is a digest regeneration and buys nothing until something
  needs a 3.2 workload.

**Tried and rejected:**
- **Comparing `rigged:masked-pair` before and after a round trip with the masks left in authored
  order**, which `ID-8` fails on, since the writer sorts. The first fix normalised inside the
  test; the second, kept, sorts in the reader, where the reason belongs — a union has no order.

---

### The review round

What the independent review of the format crate found, and what answering it changed. Everything
above stands unless a line here says otherwise.

**Built:**
- **The draws-nothing rule covers `masks` and is gated on the declared version.** The clause in
  `format.md` widened to cover `masks` after the first commit and the code had not followed,
  so `masks` on a cage fell to `unmarked-data` — and at a later declared version the sweep
  *licensed* it, so the same file was accepted while an `opacity` beside it was refused. The
  rule now returns the members it claims as known, which is what carries the gate: at the
  current version they are known and the rule refuses them; at a later version they are not and
  the sweep preserves them verbatim. Marking them known in both cases would have dropped a 3.3
  file's material on the next save. `rigged:masks-on-a-cage` and
  `rigged:future-minor-opacity-on-a-cage` are the pair.
- **`opacity-binding-value-within-range`**, a validator rule of its own with
  `rigged:opacity-binding-value-above-one` and `…-below-zero`. The committed schema bounded an
  `opacity` binding's values and the reader did not, so a file **our own reader accepted failed
  our own published schema** — the artifact a third-party writer is told to run.
- **`rigged:masks-over-aggregate`**, and `TotalMaskCount` moved from `OWED` to `JUST_OVER`.
- **The legacy `mask` spelling charges the aggregate.** The fallback path returned before both
  `within` calls, so the aggregate was evadable by choosing the older spelling.

**Decisions made:**
- **The binding-value range is its own rule rather than `opacity-within-range` widened.** The
  two sites send a rigger to different places — a node's rest value and a binding's factor — and
  the house pattern is a rule per site, as `joint-length-positive` is not `cage-extent-positive`.
- **`MaskCountPerNode` stays equal to `TotalMaskCount`**, and the `FIGURES` note now says the
  per-node figure is a **naming device** rather than a tighter bound, so that nobody later closes
  the equality as an oversight.
- **`LIM-10`'s *and `stress` loads* is carried by `TOOL-1`** rather than asserted a second time.
  It is the same artifact in the same test binary, and generating three hundred megabytes again
  would buy nothing.

**Contradicts docs:**
- **Nothing in the criteria names the opacity-binding range.** `VAL-34` is explicitly about a
  **stored rest value** and its three fixtures are node fields; `OPA-8` says in passing that a
  stored value out of range is refused at load, which is the only sentence reaching a binding's
  values. `format.md`'s *Validation* list has no bullet for it either, though the committed
  schema has bounded it since 3.2 landed. **Both documents want a line**, and the two fixtures
  want a row — routed, not written: `docs/` outside this file is not this task's to edit.
- **`rigged:masks-over-aggregate` and `rigged:future-minor-opacity-on-a-cage` are in the builder
  and the catalogue and not in `puppet-acceptance.md`'s fixture table**, like
  `rigged:masked-pair-sorted` before them. The first is `LIM-10`'s aggregate half, which that
  row expected to be a generated artifact; the second is the version gate `format.md` states and
  no criterion covers.
- **`LIM-10`'s debt row was false and is retired.** It said an aggregate fixture "needs a
  generated puppet … hundreds of masks across hundreds of parts". Sources must be distinct **per
  node**, not across the puppet, so two masked nodes sharing one pool reach one over the
  aggregate with little more than half the parts — *cheaper* than the per-node fixture beside it.
  `LIM-10`'s *may sit in `LIM-1`'s `OWED` table meanwhile* is now spent and the row could say so.

**Traps:**
- **Marking a field *known* and *refused* is one decision, and splitting it breaks the version
  gate silently.** The first fix added the three fields to the sweep's known set unconditionally;
  that is correct at the current version and wrong at a later one, where it would have made the
  rule stop refusing *and* the sweep stop preserving — a 3.3 file would have loaded, lost the
  field and saved without it, with every test green.

**Assumptions:**
- **An out-of-range value on an `opacity` binding is refused rather than clamped**, by the
  argument `VAL-34` makes for the node's own field: the file states a value nobody can mean. The
  clamp `OPA-8` specifies bounds a factor the separable extension *completed*, which no file
  states.

---

### Task 4 — evaluation

**The tests had an independent author.** `crates/rigel-runtime/tests/acceptance/opacity.rs` and
the two seams it rests on were written by an agent that had not seen any implementation of
evaluation, against section O and [evaluation.md](../evaluation.md) stage 4. That is the
separation [testing.md](../../.claude/rules/testing.md) asks for and the one task 3 did not get.

**What git can and cannot show, stated precisely, because the first version of this paragraph
claimed more than it could support.** The tests were written in the working tree and **not
committed before the implementation**; `opacity.rs` first appears in `1ba91fb`, which also
carries the production code and the three fixtures. So there is no failing-first commit to point
at. What was done instead: the main session ran the suite after the test author returned and
before the implementer was dispatched, and recorded that seven tests failed at the seam
(`unimplemented!`) with eighty passing beside them — failing at the missing behaviour rather than
at compilation. After the implementation it verified the seven names were unchanged, none
`#[ignore]`d, and no `todo!` left in the file. **A reviewer re-derived the three fixtures'
committed expectations by hand** and found them correct, which is the half that mattered most,
since `OPA-6` and `OPA-8` compare against numbers that landed in the same commit as the
arithmetic producing them.

**The lesson for the next feature is a commit, not a paragraph:** commit the tests failing, on
their own, before dispatching the implementer. Then the claim is checkable by anyone later
instead of resting on a session transcript nobody can read.

**Built:**
- **`Pose` carries an opacity per node and a blend mode per node**, which is what stage 7 reads.
  The opacity buffer is sized at install and **reset to each node's stored value**, because that
  value is a factor of the product rather than a starting point the bindings replace. The blend
  modes are never reset: nothing evaluates one.
- **`opacity_factor` and `compose_opacity`**, public on `rigel-runtime`. The first is the one
  place the clamp and the non-finite fallback are written; the second folds it. The pass
  multiplies each contribution through the same function, in place, so the seam `OPA-9` injects
  into exercises shipped arithmetic rather than a copy of the rule.
- **The `opacity` binding kind composes**: `opacity_at` interpolates a contribution the way
  every other kind's is interpolated, including the **separable extension** at an unstored grid
  position, and `Fill` gained its one-component case so a sparse grid completes for an opacity
  binding as it does for the others.
- **An unfamiliar blend mode resolves to `normal` at install**, which is what *inert* means for
  the field and what `DRAW-14` will compare against a sibling carrying none.

**Decisions made:**
- **The blend mode lives in the pose rather than being read back out of the resolved puppet.**
  The pose is what stage 7 holds, and an accessor that reached past it would make a pose depend
  on something it does not carry. The cost is one `Vec` cloned per install.
- **The unfamiliar inhabitant is resolved at install, not at the draw.** It keeps a `String`
  comparison out of the frame loop and gives stage 7 one answer per node; the token itself is
  untouched in the puppet, which is what writes it back.
- **Nothing clamps the product.** Every factor is inside `[0, 1]` by the time it multiplies, so
  the product cannot leave the range — and a clamp there would be the wrong build `OPA-8`
  separates, not a belt-and-braces guard.
- **`Pose::opacity` is guarded where the other evaluated accessors are not.** The fallback for a
  non-finite factor is knowable where the factor is, so it is applied there and the buffer is
  already safe for stage 7 — unlike `composed_transform` and `deformation`, whose fallbacks need
  something the pose does not hold.

**Contradicts docs:**
- **This document's own task-4 line said *contributions sum and clamp*.** It predates the
  reversal recorded in *Decisions* above, and summing is precisely the wrong build `OPA-6` is
  built to catch. Corrected in place.
- **A comment this branch added in `rigel-runtime::resolve` said that widening a node's masks
  past the first entry was task 4's.** It is not: what several masks do — they union, and one
  may be inverted — is a question about what is **drawn**, and
  [platform-acceptance.md](../requirements/platform-acceptance.md)'s `masked:two` and
  `masked:inverted` are where it is asserted. The comment now names the render stage. Nothing in
  the runtime reads that handle for anything but *does it resolve*.
- **Nothing in `evaluation.md` says where a node's blend mode goes.** Stage 4 settles what an
  opacity *composes* to and the stage table ends at *the frame*, but the mode is stored state
  that no stage evaluates and that stage 7 needs; which buffer carries it was decided here. A
  sentence in stage 4 or in the stage table would make it readable without reading the code —
  routed, not written.

**Traps:**
- **`clamp` alone gets the non-finite fallback wrong in one direction.**
  `(-f32::INFINITY).clamp(0.0, 1.0)` is `0.0`, and `0` is the end that hides art on a stream.
  The finiteness test has to come first, which is why the rule is one function and not a
  `clamp` call at each site.

**Assumptions:**
- **A kind that carries no opacity poses at `1`.** `Pose::opacity` answers for every node,
  including a cage and a physics node, because `OPA-8`'s range half walks every node the runtime
  carries. *A node that carries none is fully opaque* ([vocabulary.md](../vocabulary.md)) is
  read as covering a kind that cannot carry one at all.

**Deferred:**
- **The render stage**, which is S5: what a blend mode does to pixels, what a composite's
  opacity does to the group, and what several masks do. Everything this task produced is what
  that stage reads.
- **A node's masks still resolve to the first entry** in `rigel-runtime::resolve`, for the same
  reason.

---

### The S4e review's follow-ups

The review blocked nothing; what follows is what it found beside the verdict, and what answering
it changed. Everything above stands unless a line here says otherwise.

**Built:**
- **A blend mode the format gains later carries through to the pose on its own.** The install-time
  mapping listed the modes it knew and sent everything else to `normal`; it now names only the two
  things that *mean* `normal` — a node carrying none, and a token this build has never heard of —
  and clones anything else. [requirements/puppet.md](../requirements/puppet.md) says the mode set
  grows additively, so the old shape would have compiled, stayed green, and posed every node of a
  fourth mode as `normal` with no error on any path.
- **The reader's accepted blend-mode tokens are the enum's**, read through `BlendMode::ALL` and
  `as_str` rather than restated as literals, and `BlendMode::ALL` is now pinned to the enum by a
  test whose `match` is exhaustive — `Rule`'s `EVERY_RULE` mechanism. A mode added to the format
  breaks `as_str`, the test sends the author to the list, and the reader then accepts the token
  without being edited. `Decoder::enumerated` was split so the **version gate** stayed one
  function: `or_unfamiliar` is the gate, and `enumerated` is that with a slice in front of it.
- **A composite's opacity and blend mode are asserted to reach the pose**, beside a part's. The
  range assertion over the corpus passes on a build that posed every composite at `1`, so half of
  *every part and every composite carries one* had nothing behind it.
- **`OPA-8`'s range test enumerates the corpus** instead of naming four fixtures, and drives each
  opacity binding's parameter to each of its stored keypoint positions — which is what its own
  comment always claimed. Its assertion is untouched. A parameter another base driver owns cannot
  be driven through that surface at all and is covered at rest, which the comment now says.
- **The allocation measurement asserts it carries one binding of every kind**, through a `match`
  over `BindingValues` with **no wildcard arm**: a kind added later stops the suite compiling
  rather than quietly escaping the allocator. Both allocation measurements take it, because the
  combined fixture the checklist entry describes does not exist yet and these two stand in for it.

**Decisions made:**
- **`compose_opacity` stays `pub` with no production caller.** Removing it would push the `OPA-9`
  seam into reimplementing the rule, which is the one thing the test author asked against — a
  second copy could only assert that the two copies agree. The clamp and the fallback are
  genuinely one function, `opacity_factor`, which the pass multiplies through in place; the fold
  around it is exercised through the real pass by `OPA-6` … `OPA-8`.
- **The enumerated range test was made true rather than its sentence made smaller.** It is cheap —
  the walk filters to the fixtures that carry an opacity binding and runs in under a tenth of a
  second — and the alternative left the gap the review named: `rigged` carries an opacity binding,
  so every `rigged:` variant does, and a list of four would have gone on saying *every*.

**Contradicts docs:**
- **`docs/concerns/performance.md`'s combined-fixture entry has no fixture.** *The frame loop
  allocates nothing over a fixture exercising every stage at once* describes a file the corpus
  does not carry; what exists is two narrower measurements. The coverage assertion this round
  built is on both of them, and it will move with the fixture when it lands — but the entry reads
  as though the fixture were there. Routed, not written: `docs/concerns/` is not this task's to
  edit.

**Traps:**
- **A `match` that lists what it knows and sends the rest to a default is invisible when the enum
  grows.** Adding a variant breaks every *exhaustive* match — `as_str`, the schema test, the rule
  lists — and leads an author to each of them; it does not break an arm with a `_`, which keeps
  compiling and answers wrongly. The two shapes look alike at the call site and only one of them
  fails loudly.
