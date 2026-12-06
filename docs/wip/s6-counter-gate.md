# Feature: the counter gate, growth and the soak

**Branch:** `feature/s6-counter-gate`
**Phase subsystem:** S6 in [plan.md](plan.md), the last of Phase 1.

S6 turns the counters the render stage produces into a gate: a committed baseline that CI fails
above, growth asserted per dimension on the stress workload, and a soak showing counters and
resident bytes flat over a stream's length. It is the first subsystem that **measures** rather
than builds, which is why its first work is making the things it measures worth measuring.

> This file lives only on its branch and is deleted in the last commit before merge. It exists
> so a session that has never seen this work can pick it up from this file alone — and so an
> implementer with no other context can be briefed from it. Strip anything that stops serving
> either. Git holds the history.

## Status

**Current task:** not started.
**Blocked on:** nothing. The two decisions that gated starting were settled by the owner on
2026-12-06 and are under *Decisions* below.

---

## Assignment

### Goal

Every per-frame counter has a committed baseline that CI enforces, grows no worse than linearly
per dimension from `reference` to `stress`, and stays flat across a soak — measured on workloads
that actually contain the configurations the counters are about.

### Out of scope

- **The state-change ceiling.** Settled by the owner: it is **not** committed by this subsystem.
  See *Decisions*. Every other ceiling is.
- **A parameter-driven draw order.** Wanted, `[open]`, and a later phase's. S6 must leave its
  ceiling uncommitted rather than design around it.
- **Studio and Live.** Phase 1 ends at the runtime.
- **The deferred render-stage findings that the gate does not rest on** — `LOOP-2` and `LOOP-3`'s
  lookup counters, and the missing mask fixture for the reserved identifier. Both are recorded in
  [concerns/performance.md](../concerns/performance.md) and
  [concerns/security.md](../concerns/security.md), neither is a baseline quantity, and the owner's
  standing ruling is to defer until needed. `resource_creations` is the one that **is** in scope,
  because the gate rests on it.
- **Soft-edged masking.** The requirement outran the build in S5 and is recorded in
  [plan.md](plan.md). Not this subsystem's, and it does not block a ceiling.

### Doc set

The fixed set, then the specific ones. An implementer reads these and not the rest.

- `CLAUDE.md` — current state and invariants
- [vocabulary.md](../vocabulary.md) — **load-bearing**; the counter vocabulary is precise and
  *frame*, *frame number* and *framing* are three different things
- [invariants.md](../invariants.md) — I5 is this subsystem's
- [requirements/platform.md](../requirements/platform.md) — the budgets, *How this is verified*,
  and *The reference puppet and the stress puppet*, whose dimension table this work extends
- [requirements/platform-acceptance.md](../requirements/platform-acceptance.md) — the `CNT`
  criteria, which are the specification
- [runtime.md](../runtime.md) — the counter definition table, which **owns** what each quantity
  counts. S5 made it the single owner; nothing here may restate a second test
- [concerns/performance.md](../concerns/performance.md) — the frame-loop entries, several of
  which this subsystem closes and several of which say they are owed
- [stack.md](../stack.md) — gate 3, which has had no baseline to enforce

### Acceptance criteria

`CNT-1` through `CNT-8` in [platform-acceptance.md](../requirements/platform-acceptance.md).
**What is already covered, and what is not:**

| Criterion | State at the start of S6 |
|---|---|
| `CNT-1`, `CNT-2`, `CNT-3`, `CNT-5`, `CNT-7` | Have tests, written in S5 |
| `CNT-4` | Cited in `render/mod.rs` and by **no test**. Owed |
| `CNT-6` | Nothing anywhere. Owed |
| `CNT-8` | Nothing anywhere, and it is this subsystem's central claim. Owed |

Beside them, `WARM-1` is re-run once the workloads carry blend modes and opacity — it is the row
whose fixtures S5 found missing, and task 2 is what makes it mean something.

### Concern criteria

From [concerns/performance.md](../concerns/performance.md), *The frame loop* and *Memory and
loading*. The entries this subsystem is expected to close or move:

- Every per-frame counter has a committed baseline ceiling — `judgment` → `script`. **This is the
  subsystem.**
- Per-frame counters scale no worse than linearly from reference to stress — `judgment` → `test`.
  `CNT-8`.
- The runtime is advanced over the reference and the stress workloads under the counting
  allocator — the cheapest owed entry, and the generator and counting allocator both already
  exist.
- A looping playhead is wrapped, not accumulated, and the soak asserts it.
- `resource_creations` observes the device rather than being tallied by the backend — **in scope**,
  because a baseline over a counter the backend keeps by hand is a baseline over a claim.

### Already ruled out

- **Committing the state-change ceiling and adding draw order later.**
  [puppet.md](../requirements/puppet.md) says outright that this ordering produces a gate quietly
  asserting nothing: state changes are counted in stream order, so reordering the same draws
  changes the count, which makes the quantity pose-dependent. Settled against on 2026-12-06.
- **Designing the worst-reachable-ordering ceiling now.** Considered and declined by the owner as
  a design cycle this phase does not need. The orderings a puppet can reach are bounded by its
  keypoints and enumerable at install, in the spirit of the prepared set — that is the shape the
  analysis will take when someone does it, and nobody has.
- **Measuring real rigs to set the new dimension figures.** Declined as a research cycle before
  S6 can start. The figures are derived from the same corpus reasoning the existing rows used,
  and the owner reviews them.
- **Turning counting on and off.** `CNT-2` requires that there be nothing to turn on. A sampling
  or feature-gated counter is the wrong shape and the criterion says so.
- **Re-running the suite to learn what passed.** `scripts/test-record.sh` records the outcome by
  commit SHA and anything that wants to know reads the file ([testing.md](../testing.md)).

---

## Decisions

Made for this feature. Nothing here meets [decisions.md](../decisions.md)'s admission test —
deferrals do not belong there, and an `[open]` tag already records them.

- **The state-change ceiling is not committed by S6**, and the gate says so rather than leaving
  the quantity silently absent. *Owner's call, 2026-12-06.* Every counted quantity whose value is
  a function of the puppet gets a ceiling; state changes are the one that becomes pose-dependent
  the moment a parameter can drive draw order, and that feature is wanted. A gate on four real
  quantities and an honest gap beats a gate on five where one is a number the next feature
  invalidates. **This touches an `[open]` section** — *A parameter may drive draw order* in
  [puppet.md](../requirements/puppet.md), which demanded exactly this ordering.
- **The dimension table gains blend-mode, opacity and masked-composite rows, derived rather than
  measured**, and the owner reviews the figures rather than producing them. *Owner's call,
  2026-12-06.* Includes a **selector group** — many options, all fully transparent but the
  selected one — which is the garment case the owner named and the one pattern that makes
  per-frame culling worth anything.
- **`resource_creations` becomes observed rather than hand-tallied**, before a baseline rests on
  it. *Agent's call.* `WgpuBackend` adds literal figures at each creation site, so a creation
  added later without its increment is invisible to the counter that exists to see it — and a
  committed ceiling over that counter would be a ceiling over the backend's own claim about
  itself.

## Tried and rejected

*(Nothing yet.)*

## Caught at gate

*(Nothing yet.)*

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. The dimension table gains blend mode, opacity and masked composite — `todo`

[platform.md](../requirements/platform.md)'s *The reference puppet and the stress puppet* has no
row for a blend mode or an opacity, which is why `reference` and `stress` carry neither and why
`WARM-1` runs over no fixture carrying the configurations it is about. Add the rows, with each
figure's derivation stated beside it as the existing rows state theirs. Resolve what *Offscreen
passes per frame* counts while here — [plan.md](plan.md)'s *Due before the subsystem that needs
them* says it is due before the subsystem that commits the ceilings, and that is this one.

**Done when:** the table carries the new rows with derivations, `scripts/docs-check.sh` is clean,
and **the owner has reviewed the figures**. A human gate: the figures are a specification and the
owner asked to check them rather than produce them. What to look at — each new row's number and
the sentence deriving it; what would count as wrong — a figure that describes a puppet nobody
would rig, or one derived from our own corpus rather than from what rigs contain.

### 2. The generator emits the new dimensions — `todo`

`crates/rigel-workload` emits deformation and transform bindings only. Give it blend modes,
opacity bindings including a **selector group**, and masked composites, driven by the table from
task 1. Regenerate `reference` and `stress`, update the committed digest manifest, keep `TOOL-1`
passing.

**Done when:** `TOOL-1` reproduces every dimension declared for each workload including the new
ones, gate 2's digest check passes, and `WARM-1` runs over workloads that carry a blend mode and
a driven opacity. No gate.

### 3. `resource_creations` is observed, not tallied — `todo`

Replace the hand-kept increments in `WgpuBackend` with a count that cannot drift from what the
device is actually asked for — taken from the device side, or guarded so that a creation call
appearing without its increment fails a check. Whichever shape, it must be the kind of guard
[testing.md](../testing.md) ranks above a test: make the wrong call hard to write, then assert
it stays that way with a script carrying a `--self-test`, in the idiom of
`scripts/no-backend-in-the-runtime.sh`.

**Done when:** a creation added without an increment fails something, demonstrated by planting
one. No gate — the self-test is the evidence.

### 4. `CNT-4` and `CNT-6` — `todo`

The two owed criteria that are not about growth. `CNT-4`: name resolutions are zero across a
window containing a source connecting, channel values arriving, a trigger firing, an animation
reaching its end behaviour, the source dropping, and a second puppet loading alongside — zero as
the assertion, not as a ceiling. `CNT-6`: per-operation quantities reported per operation and
attributed to it, table-driven over `platform.md`'s per-operation column.

**Done when:** both have tests enumerated from the tables rather than from a list kept in the
test, so a quantity added to a table and not to the code fails. No gate.

### 5. `CNT-8`: growth per dimension — `todo`

The subsystem's central claim. Each per-frame counter on `stress` is no more than its `reference`
value times the growth in **the dimension that drives it**, asserted per dimension rather than in
aggregate.

**Done when:** the assertion is table-driven from
[the dimension table](../requirements/platform.md), fails when a counter is made to grow
superlinearly, and that failure has been demonstrated rather than assumed. No gate.

### 6. The baseline file and gate 3 — `todo`

`tests/counters/`, which [platform-acceptance.md](../requirements/platform-acceptance.md) records
as not existing. A committed baseline per counted quantity, CI failing above it, and a baseline
change requiring a reason in the same commit. **The state-change ceiling is deliberately absent**
and the file says why — an absent ceiling that does not explain itself is indistinguishable from
one nobody got round to. [stack.md](../stack.md)'s gate 3 becomes live.

**Done when:** gate 3 runs on `master`, fails on a planted regression, and the absence of the
state-change ceiling is stated in the baseline file and in `stack.md`. No gate — the planted
regression is the evidence.

### 7. The soak — `todo`

`tests/soak/`. Counters and resident bytes flat over the stream length
[platform.md](../requirements/platform.md) states. Catches what no steady-state test does: a
looping playhead accumulated rather than wrapped, held animations accumulating, float drift that
grows with elapsed time.

**Done when:** the soak runs, is not in the ordinary suite's path, and its flatness assertion
fails against a deliberately leaking build. No gate.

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

**Tried and rejected:**
