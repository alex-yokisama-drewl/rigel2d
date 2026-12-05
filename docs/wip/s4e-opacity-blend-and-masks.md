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

**Current task:** 3 — the format crate carries 3.2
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

- *(nothing yet)*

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

### 3. The format crate carries 3.2 — `todo`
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

### 4. Evaluation: an opacity binding, and the mode reaching the pose — `todo`
A new binding kind drives a node's opacity; contributions sum and clamp; a non-finite value
resolves to opaque. The posed tree carries each node's opacity and blend mode so S5 has something
to read.
**Done when:** the evaluation criteria pass, the frame loop still allocates nothing and resolves
nothing by name, and the suite is recorded. No user gate — all of it is assertable.

---

## Handoff

Filled as work proceeds; routed to the project documentation at finish. Leave a slot empty rather
than deleting it.

**Built:**
- `format.md`'s stored form for opacity, blend modes and masks, with validation and limits.
- The acceptance criteria for all of it, written without sight of an implementation.

**Decisions made:**
- See *Decisions* above; the mask-array-as-minor and the unfamiliar-mode readings are the two a
  reviewer should check hardest.

**Contradicts docs:**
- **`format.md`'s `blend_mode` inert row cited `EXT-7` in a way that could not hold**: EXT-7
  asserts removal changes no *reported entity*, while the row also requires a warning that
  removal does not produce. Resolved in place by saying *reported entity* means the puppet's
  contents rather than the load's messages. **`EXT-7`'s own wording may still deserve the same
  sentence** — routed, not fixed.
- **The schema carries `mask` on the part branch only.** A composite may now be masked, so
  `crates/rigel-format/schema/puppet.schema.json` is narrower than the requirement in a second
  way beyond the single-versus-many one. Task 4's.

**Traps:**

**Assumptions:**

**Deferred:**
