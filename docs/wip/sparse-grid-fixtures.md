# Feature: the sparse-grid fixtures GRID-3 to GRID-7 wait on

**Branch:** `feature/sparse-grid-fixtures`
**Phase subsystem:** the fixture debt recorded in [plan.md](plan.md), under *What S4 onward
inherit* — the row about the sparse-grid criteria and the fixtures they wait on. **Due before
S4c.**

Section S of [puppet-acceptance.md](../requirements/puppet-acceptance.md) was commissioned
design-blind and its tests are written. Three of its rows run; the rest are `#[ignore]`d on
fixtures the corpus does not carry. This feature builds those fixtures and removes the
`#[ignore]`s. **No production code changes** — if a criterion fails once its fixture exists,
that is a finding about the build and is reported, not fixed here.

> This file lives only on its branch and is deleted in the last commit before merge. It exists
> so a session that has never seen this work can pick it up from this file alone — and so an
> implementer with no other context can be briefed from it. Strip anything that stops serving
> either. Git holds the history.

## Status

**Current task:** 1 — `rigged:sparse-grid-nonseparable`
**Blocked on:** nothing

---

## Assignment

### Goal

Build the fixtures named below, with their committed expectations hand-derived from
[evaluation.md](../evaluation.md) section 3, so that `GRID-3` to `GRID-7` run.

### Out of scope

- **Any change to `rigel-runtime`, `rigel-format` or the fill rule.** This feature adds
  fixtures and deletes `#[ignore]` attributes. Nothing else.
- **Editing an acceptance test to make it pass.** The tests were written without sight of the
  implementation, which is their whole value. A test that fails against a correct fixture is a
  finding — report it, leave it failing, do not touch the assertion.
- `GRID-1`, `GRID-2`, `GRID-8` — already running against `rigged:sparse-grid`.
- The scale question (additive versus multiplicative extension). The transform pair keeps every
  stored scale at the origin position `1`, where both readings agree, **deliberately**.

### Doc set

- `CLAUDE.md` — current state and invariants
- `docs/vocabulary.md` — **load-bearing.** A *cage* is not a mesh group, a *deformation* is not
  a transform, *influence* is not a weight
- `docs/invariants.md`
- `docs/evaluation.md` section 3, *Binding evaluation* — **the specification being accepted
  against.** The separable extension, the global least-squares fit over the parameter's stored
  positions, the clamp outside the stored coordinates, and the minimum-norm choice where the fit
  is underdetermined
- `docs/requirements/puppet-acceptance.md` — section S for the criteria, *The fixtures* for the
  catalogue rows that currently say **Not yet built**
- `docs/format.md` — what a parameter, a keypoint, a deformation binding and a transform binding
  store

### Acceptance criteria

`GRID-3`, `GRID-4`, `GRID-5`, `GRID-6`, `GRID-7` in
[puppet-acceptance.md](../requirements/puppet-acceptance.md) section S. Each row names its
fixture and the alternatives that fixture must commit so a wrong build fails **by name**.

The tests already exist, written blind, in `crates/rigel-runtime/tests/acceptance/grid.rs`.
**They define the expectation keys each fixture must carry** — read them for the shape, and do
not change them.

### Concern criteria

- `docs/concerns/performance.md` — a fixture is loaded by the suite; keep them small.
- Every figure must be **exactly representable in `f32`**, so each expectation is an equality
  and not a tolerance. This is the single most important property of this work: a figure that
  needs rounding turns a criterion into a weaker one silently.

### Already ruled out

- **`rigged:sparse-grid` standing in for any of these.** Three stored positions on a two-by-two
  grid are fitted *exactly*, so nothing on it distinguishes a stored value from the fit, nor a
  global fit from a per-cell one. That is why these fixtures exist.
- **Deriving the expectations from the build.** They are hand-derived from `evaluation.md`. A
  figure read off a running implementation accepts whatever the implementation does.
- **Tolerance-based assertions.** See above — exact `f32` figures instead.

---

## Decisions

- **The fixtures branch from `master`, not from `feature/s4b-deformation-stored-form`.**
  `grid.rs` and section S are already on `master`; nothing here touches the deformation model,
  so this work is independent of PR #18 and need not wait for it.

## Tried and rejected

## Caught at gate

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. `rigged:sparse-grid-nonseparable` — `todo`

A parameter whose axes declare a range **wider than their stored coordinates** on both, with
five stored grid positions, a sixth unstored, and stored data **no separable surface fits**.
Serves `GRID-3`, `GRID-4`, `GRID-5`.

Per the catalogue row and the tests, its expectation block carries, beside the specified value
at each case: the `fit` (the least-squares separable surface at a stored position), the `local`
answer (completion from the three corners of the position's own cell), the `identity`, the
`renormalised` where it is not singular, and the `extrapolated` for the held cases. The `agrees`
cases are cells whose four corners are all stored, which must stay plain bilinear.

**Done when:** `GRID-3`, `GRID-4` and `GRID-5` run un-`#[ignore]`d, the suite is green, and
`scripts/fixtures-check.sh` passes. No user gate — the correctness here is arithmetic, and the
test either agrees with the hand-derived figure or does not.

### 2. `rigged:sparse-grid-diagonal` — `todo`

Two stored positions on a diagonal, so each unstored corner has its row fitted from one and its
column from the other with nothing relating the halves, plus a non-zero value at the origin
position. Commits the minimum-norm answer beside the `identity` and the `nearest`. Serves
`GRID-7`.

**Done when:** `GRID-7` runs un-`#[ignore]`d and the suite is green. No user gate.

### 3. `rigged:sparse-grid-transform` and `…-authored` — `todo`

The same puppet twice, differing only in the fourth keypoint being authored at the separable
value in the second. A **transform** binding, not a deformation one — the only place a zero in
the scale slot can happen. Every stored scale at the origin position is `1`. Serves `GRID-6`,
which asserts the two give a **bit-identical** accumulated transform.

**Done when:** `GRID-6` runs un-`#[ignore]`d and the suite is green. No user gate.

### 4. The documents catch up — `todo`

The catalogue rows in *The fixtures* lose **Not yet built**; section S's *Not every row can run
yet* paragraph goes; [plan.md](plan.md)'s fixture-debt row is retired.

**One sentence must be reworded rather than left standing:** [evaluation.md](../evaluation.md)
section 3 argues that additive and multiplicative extension of scale are indistinguishable
*because no fixture carries a scale delta other than `1.0`* — and task 3 builds one that does.
The scale question stays **open**; only its justification changes.

**Done when:** `scripts/docs-check.sh` is clean and no document claims these fixtures are unbuilt.

---

## Handoff

**Built:**

**Decisions made:**

**Contradicts docs:**

**Traps:**

**Assumptions:**

**Deferred:**
