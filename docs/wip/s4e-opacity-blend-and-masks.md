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

**Current task:** 1 — the stored form, in `format.md`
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

- **Opacity bindings sum, then clamp to `[0,1]`.** Consistent with transform bindings, which
  [decisions.md](../decisions.md) settled sum componentwise rather than composing. Clamping last
  matches stage 2's treatment of a parameter.
- **A non-finite opacity resolves to fully opaque.** The fallback pattern in
  [evaluation.md](../evaluation.md) picks the value whose failure is least destructive, and
  across this project losing art is consistently the worse outcome — the same reasoning that made
  an unrecognised blend mode draw rather than vanish.

## Tried and rejected

- *(nothing yet)*

## Caught at gate

- *(nothing yet)*

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. The stored form, in `format.md` — `todo`
Design and document how an opacity, a blend mode and masks are stored: the fields, where they sit
in the node-kind table, the validation rules, the load limit bounding the mask collection, and the
move to minor **3.2**. **`format.md` documents masks nowhere today**, so this writes the section
that was never written as well as widening it from one mask to many with inversion.
**Done when:** `format.md` carries it, `scripts/docs-check.sh` is clean, and a third-party writer
could spell the data from the document alone. No user gate — a technical design, announced here
rather than submitted.

### 2. Acceptance criteria, design-blind — `todo`
Dispatch `acceptance-planner` against the requirements and task 1's format design, before any
implementation exists. Must not be shown the crate. Covers the round-trip refresh, the validation
rules, the mask semantics and the unrecognised-mode behaviour.
**Done when:** the criteria exist and the gaps they find are routed or recorded. No user gate.

### 3. Opacity and blend mode: read, validate, write — `todo`
The format crate carries both fields through load, validation, canonical write and byte-identical
round trip, each with its own defect fixture. An unfamiliar mode survives untouched.
**Done when:** the task-2 criteria covering storage pass and `scripts/test-record.sh` records it.
No user gate.

### 4. Masks: one becomes many, with inversion and composite targets — `todo`
The stored shape moves from a single reference to a bounded collection, each carrying its
inversion flag, and a mask may name a composite as its target. The load limit bites before
allocating.
**Done when:** the task-2 criteria covering masks pass, including the limit's defect fixture. No
user gate.

### 5. Evaluation: an opacity binding, and the mode reaching the pose — `todo`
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

**Decisions made:**

**Contradicts docs:**

**Traps:**

**Assumptions:**

**Deferred:**
