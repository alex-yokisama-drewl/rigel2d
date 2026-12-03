# Feature: the blend fields

**Branch:** `feature/s4d-blend-fields`
**Phase subsystem:** S4d in [plan.md](plan.md)

A track gains a `blend_in_duration` beside a renamed `blend_out_duration`, in the format and in
the runtime. Done when a track declaring a blend-in enters the sum continuously from zero rather
than snapping on at full strength, when both fields read, validate, write and round-trip at a
new major, and when a file at the superseded major is refused by name with no migration path.

> This file lives only on its branch and is deleted in the last commit before merge. It exists
> so a session that has never seen this work can pick it up from this file alone — and so an
> implementer with no other context can be briefed from it. Strip anything that stops serving
> either. Git holds the history.

## Status

**Current task:** 1 — the requirement states the blend-in half
**Blocked on:** nothing

---

## Assignment

### Goal

Close the gap between [evaluation.md](../evaluation.md)'s claim that the blend factor lets an
author keep every transition *into and out of* a fallback behaviour continuous, and a format
that carries only the *out of* half.

### What the gap actually is

A track's blend factor is keyed to the moment the track enters or leaves the sum. Leaving is
served: `blend_duration` ramps a released track to nothing. Entering is not — **absent is zero**,
so a track that declares no blend enters at full strength, and nothing lets it declare one. The
case this breaks is the one the fallback was designed for: a source drops, the *source lost*
trigger fires, and the idle animation **snaps on**. *Ease* cannot smooth it, because
[performing.md](../requirements/performing.md) scopes *ease* to the base drivers and the
triggered animation adds on top of whatever those are doing.

### Out of scope

- **The clearing-event release clock.** Still not built, and still correct: it needs a scene
  raising events, which this phase does not reach. `blend_weight` reads the blend-out ramp off
  `playhead − length`, which *is* the elapsed time in the one case the end behaviour released.
  Do not generalise it here.
- **A replacing composition mode.** Named as a later format addition where absent means
  additive; nothing here moves it.
- **Whether *play an idle* survives as a separate scene setting.** `[open]`, the owner's, and
  the blend-in field is wanted whichever way it lands.
- **Any migration path from the superseded major.** `BRK-2` forbids one and there must not be a
  code path, not even a partial one.
- **Stop.** A stop takes effect at once and does not ramp (`END-2`). A blend-in does not change
  that, and a stop is not a release.

### Doc set

- `CLAUDE.md` — current state and invariants
- `docs/vocabulary.md` — the terms. **Track**, **segment** (not *link*), **parameter**,
  **trigger**, **scene event**. A *weight* here is an animation's blend factor, which that
  document explicitly permits as ordinary arithmetic
- `docs/invariants.md` — what must never break. **I4** and **I7** bear directly: a refused
  version must not replace what is displayed, and a failed save must not damage the previous file
- `docs/format.md` — *How an animation ends*, *The version is readable on its own*, *Validation*,
  *Canonical serialisation*
- `docs/evaluation.md` — *A track adds to its parameter*, for what the factor is keyed to
- `docs/requirements/performing.md` — *An animation is started by a trigger*, and *What the
  puppet does when its source drops*
- `docs/requirements/puppet-acceptance.md` — sections E (version), R (animation), and `VAL-26`
- `docs/requirements/deformation-acceptance.md` — `BRK-1`, `BRK-2`, `BRK-3` only, for the shape
  a clean break takes. The rest of that document is not this work
- `docs/concerns/security.md`, `docs/concerns/performance.md`, `docs/concerns/data.md`

### Acceptance criteria

Existing, and which way they move:

- **`VAL-26`** — a track's keyframe times, values and blend durations are validated. Both fields
  now. Its fixture `rigged:blend-duration-negative` renames and gains a sibling.
- **`END-3`** — release blends out over *each track's own `blend_duration`*. **Names the field
  and must be restated** to `blend_out_duration`. This is a consequence of an owner decision,
  not a judgement about the criterion; say so where it is restated.
- **`END-2`** — a stop contributes nothing once any blend it declares has completed. Unchanged,
  and the reason it is unchanged is above.
- **`VER-2`, `VER-4`, `VER-6`, `CANON-1`** — the version and round-trip criteria, which the bump
  runs through.
- **`BRK-1`, `BRK-3`** — a superseded file is refused by name, and every current fixture declares
  the new major. Written for the 1→2 break; they are stated generally enough to carry 2→3, and
  a fixture in the superseded shape is owed for this break.

**New criteria are owed and are task 2**, commissioned design-blind. Nothing in requirements
states the blend-in half today — `performing.md` carries only *blending out over each track's own
blend duration* — which is why task 1 comes before task 2.

### Concern criteria

- **security.md** — every stored number finite and in range before anything indexes or divides
  by it. A blend-in duration is a divisor in the frame loop; negative and non-finite are refused
  at validation, and the install sanitises anyway because an install cannot fail.
- **performance.md** — the frame loop allocates nothing and resolves no name. `Playback` is
  allocated at install and a third field must not change that. A playback command is issued at
  the moment a source drops, which is the moment it can least be afforded.
- **data.md** — unknown fields survive a round trip; a save is atomic and a failed save damages
  nothing.

### Already ruled out

- **Keeping `blend_duration` and adding `blend_in_duration` beside it at a minor bump.** Cheaper
  — no break, no fixture regeneration — and rejected. It leaves an unqualified name meaning
  blend-out sitting beside a qualified one, in a format whose stated reason for being JSON is
  that a third party reads it. The break is free only while no puppet exists outside this
  repository's generated fixtures, and that is now.
- **Accepting both spellings for a release or two.** That is a migration path, which `BRK-2`
  forbids outright.
- **Narrowing `evaluation.md`'s *into and out of* sentence.** This was the cheaper answer and the
  owner chose the field on 2026-12-03. Do not reopen it.
- **Reading the entry clock off the playhead.** Wrong twice: `seek` moves the playhead, so a
  scrub would re-blend, and a loop wraps it, so a wrap would re-blend. `evaluation.md` says the
  factor is keyed to the moment a track enters the sum **and never to the playhead**, and a loop
  does not re-enter the sum. The clock is its own accumulator.
- **Deferring the runtime half to a later subsystem.** `plan.md` scoped S4d as format-only
  because *the enter-the-sum clock does not exist*. That reason does not survive reading the
  runtime: the clock that does not exist is the clearing-event **release** clock. Entry is
  already recorded — `play` and a trigger firing through `raise` both set playback state.
  Owner confirmed the wider scope on 2026-12-03.

---

## Decisions

- **The major goes to 3 and the minor to 1; the superseded major becomes 2.** A 2.x file carries
  `blend_duration`, which at major 3 is an unmarked core field no rule admits — which is
  `format.md`'s own test for a major. The minor is 1 rather than 0 for the reason it was 1 at
  both previous majors: `VER-4` needs an earlier *minor* to upgrade from, which the first minor
  of a major does not have.
- **Blend-in is honoured in the runtime, not stored and ignored.** The field exists to stop a
  triggered idle snapping on; a field nothing reads does not do that.
- **The entry clock is one accumulator per animation, not per track.** Every track of an
  animation enters the sum when that animation starts, so one value serves them all and each
  track reads its own duration off it. Same shape as `release_tail` being the longest of the
  track blends.
- **The accumulator stops accumulating once it passes the longest blend-in the animation
  declares.** It is never sampled for position, only compared against a duration, so clamping it
  costs nothing and removes the drift question that made the playhead wrapped rather than
  accumulated.
- **`performing.md`'s trigger section is `[proposed]` and this work writes into it.** Per
  `CLAUDE.md` that is the agent's to do and the handoff's to flag. **It is not promoted to
  `[decided]`.**

## Tried and rejected

- *(nothing yet)*

## Caught at gate

- *(nothing yet)*

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. The requirement states the blend-in half — `todo`

`performing.md` says a released animation blends out over each track's own blend duration and
says nothing about entering. Add the entering half in the same voice, so that task 2 has a
requirement to write criteria from rather than a design document's claim. Anchor
`evaluation.md`'s *into and out of* sentence to it.

**Done when:** `performing.md` states that a track enters the sum over its own blend-in duration
measured from the moment it enters, that absent is zero, and that a loop wrap is not an entry;
`scripts/docs-check.sh` is clean; the section is still `[proposed]`.

### 2. Commission the acceptance criteria — `todo`

Dispatch `acceptance-planner` with the requirements and **no sight of any implementation or of
this document's task list**. It writes the new rows into `puppet-acceptance.md` sections E and R,
and restates `END-3` and `VAL-26` for the renamed field.

**Done when:** criteria exist for the stored shape, the validation rules, the version break and
the runtime behaviour, each naming a fixture, an operation and an assertion; and the restatement
of `END-3` says it is a rename consequence.

### 3. The format carries both fields — `todo`

`Track` gains `blend_in_duration` and renames `blend_duration`; `TRACK_KEYS`, the decoder, the
writer's canonical order and the validator follow. A negative or non-finite value in either is
refused by its own named rule with its own rejected fixture.

**Done when:** both fields round-trip byte-identically, each rule has a fixture refused by name,
and `cargo test -p rigel-format` passes.

### 4. The version break — `todo`

`FormatVersion::CURRENT` to 3.1, `SUPERSEDED_MAJOR` to 2, in both `rigel-format` and
`rigel-fixtures`. A fixture in the superseded shape — a 2.x file carrying `blend_duration` — is
refused by name. The fixture corpus regenerates and its digest manifest with it.

**Done when:** `BRK-1` and `BRK-3` hold for this break, no code path converts 2.x to 3.x, and the
catalogue and the digest manifest agree with the corpus.

### 5. The runtime honours a blend-in — `todo`

`Playback` gains the entry accumulator; `play` and `raise` reset it, `advance_playheads` advances
and clamps it, `seek` and the loop wrap leave it alone. `blend_weight` multiplies the blend-in
ramp with the blend-out ramp it already computes.

**Done when:** a triggered track's contribution is continuous from zero over its declared
blend-in; a scrub does not re-blend; a loop wrap does not re-blend; the per-frame allocation
counter is still zero; `scripts/test-record.sh` records a pass.

### 6. Finish — `todo`

Review, route the handoff, documentation sweep, move `plan.md` on and delete this file.

**Done when:** `C. Finish` of the `feature` skill is done to its last step.

---

## Handoff

**Built:**

**Decisions made:**
See *Decisions* above; they move out at finish.

**Contradicts docs:**
- `crates/rigel-fixtures/src/fixtures.rs`, the doc comment on `flat_track`, says *a track blends
  in over its declared duration* and that `blend_duration` being zero is what keeps a test from
  depending on elapsed frames. No build has ever blended **in** over `blend_duration`; the
  runtime treats it as blend-out only. Found while surveying, before any code changed. After
  task 5 the sentence becomes true of `blend_in_duration` and still false of the field it is
  attached to, so it needs rewriting either way.
- `docs/wip/plan.md`'s S4d row said a blend-in must be inert *until the enter-the-sum clock
  exists*. The clock that does not exist is the clearing-event release clock. Corrected by this
  feature's scope; the row is rewritten at finish.

**Traps:**

**Assumptions:**
- Nothing is published, so the major break costs a fixture regeneration and not a migration
  path. `format.md` states it — *no puppet exists outside this repository's generated fixtures*
  — and `open-questions.md` has the hardening of the compatibility promise waiting on the
  owner's word. The owner chose the rename on 2026-12-03 with that cost stated.

**Deferred:**
- The clearing-event release clock, with the scene that raises events.
