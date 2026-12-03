# Feature: a blend duration has an upper bound

**Branch:** `feature/blend-duration-bound`
**Phase subsystem:** not one — a rule S4d's review raised and the owner settled

A track's blend durations are bounded above at **one second**. Done when a file declaring more
is refused by a named rule with its own just-over fixture per field, when the documents say so
and say the figure is arbitrary, and when the corpus declares nothing above it.

> This file lives only on its branch and is deleted in the last commit before merge.

## Status

**Current task:** 2 — finishing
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

- **One and a quarter seconds, on both fields, and the figure is arbitrary.** The owner's,
  2026-12-03. **Raising a bound is backward compatible and lowering one is a break**, so starting
  low is the safe direction and is why an arbitrary figure is tolerable here.
- **The rule is `blend-duration-within-bounds`, renamed from `blend-duration-non-negative`.** It
  enforces two bounds now, and this enum already spells that case that way —
  `keyframe-within-declared-range`, `physics-constant-within-range`. A rejection naming
  *non-negative* while reporting *is above 1.25* contradicts itself, and a rule name is what a
  stranger debugging a refused file reads first. Renaming one is free only while no puppet exists
  outside this repository.
- **An arbitrary figure moves when it collides with real cost.** It began at 1.0 and became 1.25
  when 1.0 turned out to cost a fixture redesign. A number nobody chose for a reason should not
  be defended as though somebody had.
- **The rule names the field**, as *at or above zero* already does, so a rejection says which
  end is wrong.

## Tried and rejected

- *(nothing yet)*

## Caught at gate

- *(nothing yet)*

---

## Tasks

### 1. The rule, its fixtures, and the corpus — `done`

`BLEND_DURATION_CEILING` is **1.25 seconds**, enforced per field by the rule that already
carried *at or above zero*, with `rigged:blend-in-duration-over-ceiling` and
`rigged:blend-out-duration-over-ceiling` a sixty-fourth over it. `VAL-26`'s test takes both.

**The figure moved from 1.0, and that is the whole of what this task learned.**
`rigged:blending` declares a 1.1s blend-in because `BLEND-5` asserts its own premise — the ramp
must span **two** wraps — and the fixture's loop is 0.5s, so the ramp has to beat 1.0s to do it.
A ceiling at 1.0 was therefore payable only by shortening that loop, rescaling three tracks'
keyframes and **re-deriving by hand the control samples a blind author derived**, in a fixture
five criteria depend on. Put to the owner with the cost stated, since the figure was arbitrary
by their own words; 1.25 leaves the fixture untouched and bounds the same behaviour.

### 2. The documents, and finish — in progress

`format.md`'s validation list states the bound and that the figure is arbitrary; `VAL-26` gains
the clause; the refuse-versus-warn question is recorded where open questions live. Then review,
`plan.md`, delete this file, PR.

**Done when:** `scripts/docs-check.sh` is clean and the question is on the agenda rather than in
this file.

---

## Handoff

**Built:**
A track's blend durations are bounded above as well as below, per field, with a just-over
fixture each. `format.md`'s validation list states the bound and that it is arbitrary;
`open-questions.md` carries what it leaves open.

**Decisions made:**

**Contradicts docs:**
- **`1e300` was never storable, and three documents said it was.** The S4d security sweep raised
  this rule by reporting that `blend_out_duration: 1e300` is legal under *finite and
  non-negative*. It is not: `numbers-finite` judges finiteness at the **single** precision
  evaluation uses — `value.is_finite() && (value as f32).is_finite()` — and `1e300` overflows
  `f32`. It has always been refused. The claim was repeated into `format.md`, into the constant's
  own comment and into this document before anyone checked it. **The conclusion survives**: the
  largest storable duration was about `3.4e38` seconds, some `10^31` years of release tail, so a
  ceiling is still worth having. The worked example was fiction and is corrected everywhere.
- **The published JSON Schema accepted what the reader refused, and its README claimed
  otherwise.** Both durations still pointed at `$defs/non_negative`, so a third party validating
  `rigged:blend-out-duration-over-ceiling` against the schema would be told it passes — while the
  README's row said `yes`, meaning the rule is fully covered. A `$defs/blend_duration` now
  carries both bounds. **Second time today that directory drifted from the build**; the first was
  S4d's blocking finding.
- **`docs/concerns/security.md`'s entry still described the rule as *finite and non-negative*,**
  which is what a reviewer judges a change against. One clause, corrected.

**Traps:**
- **A constant inserted above another item's doc comment silently takes it over.** The ceiling
  was placed between `RANGES` and the comment documenting it, so Rust attached the physics-range
  prose to `BLEND_DURATION_CEILING` and left `RANGES` — the table `VAL-25` is asserted from —
  undocumented. It compiles, the suite passes, and it is visible only in `cargo doc`.
- **A boundary stated in a document and enforced by a comparison is asserted by neither.**
  `>` could have become `>=` with the whole suite green, because every fixture sits clear of the
  bound. Only a value at **exactly** the ceiling can fail that, and nothing had one. Proven by
  flipping the comparison.
- **`rigged:blending` keeps its figures in two places on purpose, and an edit to one is silent.**
  The fixture builds from `blend_track(.., (in, out), ..)` tuples; a separate committed **plan**
  in the same file restates them, and `the_committed_plan_and_the_fixture_agree` holds the two
  together. A search-and-replace that matched the plan's `"blend_in_duration": 1.1` and not the
  tuple changed one side only — which is exactly what the second list exists to catch, and it
  would have caught it on the next run.
- **An acceptance test can assert a premise the fixture only just satisfies.** `BLEND-5` needs
  two wraps inside the ramp, so the fixture's blend-in must beat **twice** its loop. Nothing
  states that relationship outside the test; a ceiling chosen without reading it looks free and
  is not.

**Assumptions:**

**Deferred:**
