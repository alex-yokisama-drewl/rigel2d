# Feature: the sparse-grid fixtures GRID-3 to GRID-7 wait on

**Branch:** `feature/sparse-grid-fixtures`
**Phase subsystem:** the fixture debt recorded in [plan.md](plan.md), under *What S4 onward
inherit* — the row about the sparse-grid criteria and the fixtures they wait on. **Due before
S4c.**

Section S of [puppet-acceptance.md](../requirements/puppet-acceptance.md) was commissioned
design-blind and its tests are written. Its rows were ignored on fixtures the corpus did not carry. This feature builds those fixtures
and removes the `#[ignore]`s. **No production code changes** — if a criterion fails once its fixture exists,
that is a finding about the build and is reported, not fixed here.

> This file lives only on its branch and is deleted in the last commit before merge. It exists
> so a session that has never seen this work can pick it up from this file alone — and so an
> implementer with no other context can be briefed from it. Strip anything that stops serving
> either. Git holds the history.

## Status

**Current task:** all tasks done — ready to finish. Every row of section S runs and `grid.rs`
carries no `#[ignore]`.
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
- The scale question (additive versus multiplicative extension). The transform pair is built so
  the two readings agree on it, **deliberately** — see the decision below for the condition.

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

### 1. `rigged:sparse-grid-nonseparable` — `done`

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

### 2. `rigged:sparse-grid-diagonal` — `done`

Two stored positions on a diagonal, so each unstored corner has its row fitted from one and its
column from the other with nothing relating the halves, plus a non-zero value at the origin
position. Commits the minimum-norm answer beside the `identity` and the `nearest`. Serves
`GRID-7`.

**Done when:** `GRID-7` runs un-`#[ignore]`d and the suite is green. No user gate.

### 3. `rigged:sparse-grid-transform` and `…-authored` — `done`

The same puppet twice, differing only in the fourth keypoint being authored at the separable
value in the second. A **transform** binding, not a deformation one — the only place a zero in
the scale slot can happen. Its stored scale is constant along one of the two edges leaving the origin position, which is
what makes the two readings of scale extension agree. Serves `GRID-6`,
which asserts the two give a **bit-identical** accumulated transform.

**Done when:** `GRID-6` runs un-`#[ignore]`d and the suite is green. No user gate.

### 4. The documents catch up — `done`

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

- `rigged:sparse-grid-nonseparable` — a 3×2 grid, five positions stored, `(1, 1)` unstored,
  both axes declared over `[-2, 2]` against stored coordinates `-1, 0, 1` and `0, 1`. Its
  deformation binding sits on the hair part, which carries no other binding. The fit, the
  residuals and every committed figure are derived in the fixture's doc comment.
  `GRID-3`, `GRID-4` and `GRID-5` run.
- `rigged:sparse-grid-diagonal` — a brow parameter with the resting position and both ends
  raised stored, and the two one-end-raised positions not, so the coordinates split into two
  connected components and every unstored position straddles them. `GRID-7` runs.
- `rigged:sparse-grid-transform` and `rigged:sparse-grid-transform-authored` — a hair-flick
  parameter read by a **transform** binding, three positions stored in the first and the
  fourth authored at the separable value in the second. `GRID-6` runs.
- `crates/rigel-runtime/tests/acceptance/grid.rs` carries no `#[ignore]` attribute. Every row
  of section S runs, and all eight pass.

**Decisions made:**

- **The second offset component is the negation of the first**, on every committed figure.
  One number per grid position read twice with opposite signs: a build that evaluates one
  component and copies it to the other, or that loses a sign in one, fails every case.
  Committed zeros are written as a plain `[0, 0]` so that no figure is `-0.0`, which would
  compare equal to `0.0` and quietly weaken an `assert_ne!`.
- **The grid is 3×2 with the missing position in the short row.** It is the smallest shape
  that gives both a cell whose four corners are all stored — `GRID-4`'s `agrees` half — and a
  cell holding the unstored one.
- **`extrapolated` is the holding cell's bilinear surface continued past its edge.** The
  criterion only asserts inequality, but a committed figure that nothing derives is worse than
  none; this is what a build that interpolates without clamping the coordinate produces.
- **`nearest` on the diagonal fixture is the value the position's own row implies**, not a
  distance. Both stored positions are one step from either unstored one, so there is no nearer
  one; what a wrong build actually picks is an axis, and committing the row-resolved answer
  names that. Its being different at the two unstored positions is the asymmetry the
  minimum-norm rule exists to refuse.
- **The diagonal fixture samples neither the centre of its cell nor anywhere else inside it.**
  At the centre the mean, the row-resolved answer and the column-resolved one coincide, because
  the two unstored corners carry equal weight and the two choices swap between them. A case
  taken there would pass for every build.
- **The transform pair carries a real scale delta, `[2, 4]` on the lift edge**, rather than
  keeping every stored scale at `1`. Both of the readings `GRID-6` must not decide between
  still agree there — see *Contradicts docs* for the condition that actually secures that, and
  why `1` everywhere does not. A fixture whose every stored scale is `1` also cannot tell a
  build that fills the corner correctly from one that ignores the fill and returns the
  identity, which is half of what the row asserts.
- **The pull axis is bilateral and the openness axis unipolar**, one of each as `rigged`'s own
  two-dimensional parameter has. Polarity says what reversing an axis would *mean*; it places
  no constraint on the range, so a unipolar axis declared over `[-2, 2]` is well formed.

**Contradicts docs:**

- **`GRID-6` could not fail**, and no reviewer of the fixtures could have seen it — the defect is
  in the blind-written criterion. Its two assertions (bit-identity between the pair, non-zero
  determinant) are both satisfied by a build applying **no transform binding at all**, because
  the two puppets differ only in the fourth keypoint. The criterion and its test now carry a
  non-vacuity guard, as `GRID-2` already did. Strengthening a criterion that cannot fail is not
  the forbidden act of editing a test to make it pass.
- **`crates/rigel-runtime/src/composing.rs`** carried the same false sentence as
  `evaluation.md` section 3 — *no fixture carries a scale delta other than `1.0`*. It is a code
  comment, so neither the no-production-code scope nor a documentation pass reached it.
- **`crates/rigel-runtime/tests/separable_extension.rs`** said no criterion covers a sparse grid
  yet. Section S covers it, and did before this branch.
- **`plan.md` carried two fixture-debt rows, not one.** The second said `GRID-4` waits on
  `rigged:sparse-grid-nonseparable` and that every grid in the corpus holds one cell; both are
  now false.

- **[puppet-acceptance.md](../requirements/puppet-acceptance.md) `GRID-6`, and the catalogue
  row for `rigged:sparse-grid-transform`, give a reason that does not establish what it
  claims.** Both say the row does not distinguish additive from multiplicative extension of
  scale *because* "every stored scale in the fixture at the origin position is `1`, where the
  two readings agree". The scale at the origin position being `1` is not on its own enough.
  Writing `s00`, `s01`, `s10` for the three stored scales, additive extension gives
  `s10 + s01 − s00` and multiplicative gives `s10 · s01 / s00`, and those are equal exactly
  when `(s10 − s00) (s01 − s00)` is zero — that is, when the scale is **constant along one of
  the two edges leaving the origin position**. With `s00 = 1` and both others free the two
  readings differ, and the pair would then be asserting the additive one, which is the thing
  the row says it does not do. The fixture is built to the sufficient condition: `1` at the
  origin position *and* along the sweep edge, which leaves the lift edge carrying a real
  delta. The criterion's text needs the second half; no assertion changed.
- **[evaluation.md](../evaluation.md) section 3's "no fixture carries a scale delta other than
  `1.0`" is now false**, as task 4 already anticipates. Recorded here so the two halves of
  that reword — the sentence and the criterion above — are routed together.

**Traps:**

- **The least-squares solve runs in `f64` and only the finished offset narrows to `f32`.** The
  minimum-norm gauge for a 3×2 grid divides by five, so the fitted terms are not dyadic and the
  `f64` result is not exactly the integer the hand derivation gives. It does not matter, and
  the reason is worth keeping: the `f64` error is around `1e-16` relative, some nine orders
  below the `f32` ulp at these magnitudes, so the narrowing lands on the exact value. A fixture
  whose figures were compared in `f64` would not have that margin.
- **The committed `identity` and `nearest` figures must not contain `-0.0`.** `[f32; 2]`
  equality compares `-0.0` equal to `0.0`, so a zero written with a sign would make an
  `assert_ne!` against it pass or fail for the wrong reason. Every committed zero is written
  as a plain `[0, 0]` rather than produced by negating one.

**Assumptions:**

- **`extrapolated` means the holding cell's bilinear surface continued past its edge.** No
  document says what a non-clamping build would do, and `GRID-5` only asserts inequality, so
  nothing rests on the choice; it is stated in the fixture's doc comment so the figure is
  re-derivable rather than arbitrary.
- **`nearest` means the value the unstored position's own row implies.** `GRID-7` describes it
  as "the nearer stored value", and on a diagonal there is no nearer one — both stored
  positions are one step away. The row-resolved answer is what a build picking an axis
  actually produces.

**Deferred:**

- Nothing. Task 4, the documentation catch-up, was done by the dispatching session rather than
  the implementer, and is `done`.
- **Two nits left for a criterion amendment**, because both need `GRID-6`'s or `GRID-3`'s text
  changed and neither is load-bearing today: `rigged:sparse-grid-nonseparable`'s expectation
  block uses the key `identity` in two senses (*the unstored position contributing nothing* in
  `cases`, *a build holding the last stored keypoint's value* in `held`), which coincide at the
  one `held` case carrying a non-null value; and `rigged:sparse-grid-transform-authored`
  inherits `at` and `separable` from its twin, where neither describes the file carrying them.

**Tried and rejected:**
