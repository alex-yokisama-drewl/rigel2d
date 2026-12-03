# Feature: a blend duration has an upper bound

**Branch:** `feature/blend-duration-bound`
**Phase subsystem:** not one — a rule S4d's review raised and the owner settled

A track's blend durations are bounded above at **one second**. Done when a file declaring more
is refused by a named rule with its own just-over fixture per field, when the documents say so
and say the figure is arbitrary, and when the corpus declares nothing above it.

> This file lives only on its branch and is deleted in the last commit before merge.

## Status

**Current task:** 1 — the rule and its fixtures
**Blocked on:** nothing

---

## Assignment

### Goal

Stop a stored blend duration being any positive magnitude. `blend_out_duration: 1e300` is legal
under *finite and non-negative*, makes `release_tail` that large, and pins a **released**
animation at near-full weight for longer than a stream lasts.

### Why it is a rule and not a load limit

`limits.rs` bounds work and memory **before allocating** — its figures are integer counts and
its bases are a workload multiple, memory, or install work. A blend duration allocates nothing
and divides nothing unsafely; `f64::MAX` through the real frame loop is finite and bounded, which
`concern_a_blend_duration_of_hostile_magnitude_stays_finite` asserts. What a huge duration costs
is **behaviour**: a released animation that never finishes releasing.

So this is a **value-range rule**, beside *at or above zero*, in the shape of the composed
length-scale clamp — a figure in code with the question it stands in for recorded as open.

### Out of scope

- **A Studio warning.** Studio does not exist. The refuse-versus-warn question is recorded, not
  answered.
- **Any change to how a blend is evaluated.** The ramp, the clock and the weights are S4d's and
  are settled.
- **A lower bound beyond zero.** *Absent is zero* stays, and a zero duration is a cut.

### Doc set

- `CLAUDE.md`, `docs/vocabulary.md`, `docs/invariants.md`
- `docs/format.md` — *Validation*, and *An animation and its tracks*
- `docs/requirements/puppet-acceptance.md` — `VAL-26`, and section J for how a limit states a
  figure
- `docs/concerns/security.md` — the entry `VAL-26` carries

### Acceptance criteria

`VAL-26` covers a track's blend durations being validated. **It does not state a bound**, so a
row is owed. Written here rather than commissioned blind, because the criterion is one sentence
and the figure is the owner's, not an agent's reading of a requirement — the blind route exists
to stop an implementer inventing what was asked for, and nothing is being invented.

### Already ruled out

- **A load limit in `limits.rs`.** Wrong table — see *Why it is a rule and not a load limit*.
- **Clamping at evaluation instead of refusing.** `docs/requirements/puppet-acceptance.md`
  section H: a puppet that fails its integrity rules is **rejected, not repaired**.
- **Refusing only at an absurd figure and warning at one second.** Offered to the owner and not
  taken. It matches how the link floor splits — validator for the divisor, Studio for *too short
  to have been meant* — and it needs a Studio that does not exist.

---

## Decisions

- **One second, on both fields, and the figure is arbitrary.** The owner's, 2026-12-03, stated
  as arbitrary and revisitable. **Raising a limit is backward compatible and lowering one is a
  break**, so starting low is the safe direction and is why an arbitrary figure is tolerable
  here.
- **The rule names the field**, as *at or above zero* already does, so a rejection says which
  end is wrong.

## Tried and rejected

- *(nothing yet)*

## Caught at gate

- *(nothing yet)*

---

## Tasks

### 1. The rule, its fixtures, and the corpus — `todo`

The validator refuses a duration above one second, per field, each with its own just-over
fixture. `rigged:blending` declares **1.1s** on two tracks and must come down; its blend-in has
to stay longer than the fixture's 0.5s loop, because `BLEND-5` reads the ramp across a wrap.

**Done when:** both fixtures are refused by name, `rigged:blending` is inside the bound with
`BLEND-5` still meaningful, the corpus regenerates and the suite is green.

### 2. The documents, and finish — `todo`

`format.md`'s validation list states the bound and that the figure is arbitrary; `VAL-26` gains
the clause; the refuse-versus-warn question is recorded where open questions live. Then review,
`plan.md`, delete this file, PR.

**Done when:** `scripts/docs-check.sh` is clean and the question is on the agenda rather than in
this file.

---

## Handoff

**Built:**

**Decisions made:**

**Contradicts docs:**

**Traps:**

**Assumptions:**

**Deferred:**
