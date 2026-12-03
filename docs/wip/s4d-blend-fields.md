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

**Current task:** 7 — finish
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
- **A blend duration is always written, never omitted when zero.** *Absent is zero* is the
  **reader's** rule — a stranger's file omitting the field is read as zero — and not a writer's.
  `format.md`'s canonical rule binds the omit-when-default behaviour to *exactly the fields this
  document gives a default*, which lists the physics constants and the puppet's gravity and not
  these. The writer already always writes `blend_duration`; this states what it does rather than
  changing it, and `format.md` gains the sentence that was missing. Settling it matters because
  it decides bytes, and therefore `CANON-1`.
- **A blend-in ramps on the cubic smoothstep `3t² − 2t³`**, the complement of what the blend-out
  already uses. No document states the ramp's shape at either end — see *Contradicts docs* —
  and the reason to match is that a track which fades in and later releases should not change
  character between its two ends.
- **`performing.md`'s trigger section is `[proposed]` and this work writes into it.** Per
  `CLAUDE.md` that is the agent's to do and the handoff's to flag. **It is not promoted to
  `[decided]`.**

## Tried and rejected

- *(nothing yet)*

## Caught at gate

- **A test I wrote to catch a missing clamp did not catch it, twice.** Not caught by the owner
  — caught by running it against a deliberately broken build, which is the only reason it is
  not in the branch as a test that asserts nothing. Both false passes came from a downstream
  guard doing the catching: first `CLAMP-3`, which rests a non-finite sum at its neutral
  keypoint, so asserting *finite* passes against a build with no clamp at all; then a `moved`
  check answered by `rigged`'s physics node and mapped channel, which move whatever the blend
  does. **Dimension:** ops, or testing. **The check:** a test whose whole purpose is to catch
  the removal of a specific guard is run against a build with that guard removed, before it is
  committed. S4 already did this once — *a fixture proven against a deliberately broken
  validator* — and it is not a rule anywhere, which is why it was not done here by default.
- **Code cites feature documents, which are deleted by design, and nothing checks it.** Raised by
  the owner asking whether `doc-reviewer` should move later in `C. Finish`. It should not, and
  the reason is structural: **the deletion is what makes the citation false**, so no review
  scheduled before step 5 can see it — at step 3 the file still exists and the pointer is
  correct. Measured across the workspace: every completed subsystem has left these behind, and
  every cited feature document is already gone. `docs-check.sh` reads `crates/` only for the
  fixture catalogue, so this surface has never been checked.
  **Dimension:** ops. **The check:** code may cite `docs/wip/plan.md`, which reaches master, and
  never a feature document. A grep in `docs-check.sh`, firing when the comment is written rather
  than when the file is deleted, which is the only moment it usefully can. **Report rather than
  fail until the backlog is paid**, the pattern that file already uses for the fixture-catalogue
  debt. Paying it is real work — each comment needs a judgement about what it should say
  instead, and some point at reasoning with no durable home yet, the blend ramp's shape among
  them.
- **`doc-reviewer` never reads the `plan.md` rows a feature writes.** `C. Finish` runs the review
  at step 3 and updates `plan.md` at step 4, so *what the next subsystem inherits* — durable text
  that reaches master, and where drift collects — is written after the only review that would
  read it. **Dimension:** ops. **The check:** move the review after the `plan.md` update. This is
  the half of the owner's question that does land, and it is a separate change from the one
  above.
- **Deferred to `finish-cycle` by the owner on 2026-12-03**, rather than done as a small-fix
  mid-feature.

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. The requirement states the blend-in half — `done`

`performing.md` now states the entering half beside the leaving half, in *An animation is
started by a trigger*: the duration is the track's, absent is zero, and neither a wrap nor a seek
is an entry. It also says why nothing else covers it — *ease* smooths what the idle is added to
and never the idle itself. `evaluation.md`'s *into and out of* sentence cites it, and says why
one number cannot serve both ends.

### 2. Commission the acceptance criteria — `done`

Written design-blind. `BLEND-1` to `BLEND-6` in section R, `VER-7` to `VER-9` in section E,
`VAL-33` in section H; `END-3` and `VAL-26` restated for the rename, each saying the change is a
consequence of the rename and naming its cause. New fixtures: `rigged:blending`,
`superseded-blend-duration`, `superseded-unreadable-body`, and `rigged:endings` gains differing
durations so that `END-3` is not passed by a build reading one field at both ends.

**Verdict on the previous break's rows**, which the implementer needs: `BRK-1` does not carry
over — its fixture is a file in the shape the *deformation* model replaced — so `VER-7` is
written to its shape and cites it. `BRK-2` carries as written, being a negative over all code
phrased over *a* superseded version. `BRK-3` is now ambiguous and is a finding for whoever owns
`deformation-acceptance.md`: *the new major* and *the superseded major* are singular and were
written when there was one of each.

### 3. The format carries both fields — `done`

Both fields are on `Track`, in `TRACK_KEYS`, in the decoder, in the writer and in the published
JSON schema. One rule covers both with the violation naming the field; `rigged:blend-in-duration-negative`
and `rigged:blend-out-duration-negative` replace the single fixture, and
`rigged:blend-duration-old-name` carries `VAL-33` — the superseded spelling refused as unmarked
core data. `format.md` describes both fields and why both are always written. The whole suite is
green and recorded.

**Still at version 2.1** — the bump is task 4, so the branch is deliberately inconsistent until
then: the shape has changed and the declared version has not.

### 4. The version break — `done`

The format is at **3.1**. `SUPERSEDED_MAJOR` became `FormatVersion::SUPERSEDED`, a list of
`Superseded { major, because }`, and the fixtures crate's single constant split into
`DEFORMATION_BREAK_MAJOR` and `BLEND_FIELDS_BREAK_MAJOR` — **this is the `BRK-3` ambiguity
arriving in code**, and the comment warning against `VERSION_MAJOR - 1` was written for exactly
this moment. `superseded-blend-duration` and `superseded-unreadable-body` are new; the corpus
and the workload digests are regenerated, and the stale
`rigged.blend-duration-negative.rigel2d` is deleted, which regeneration does not do.

`format.md` now carries a table of the breaks rather than a paragraph about the one, and
`docs/README.md`'s claim that deformer evaluation is unbuilt — false since S4c — is corrected
with it.

### 5. Commission the acceptance tests — `done`

Written implementation-blind, in `crates/rigel-runtime/tests/acceptance/blending.rs` and across
the format crate's acceptance modules, with the `rigged:blending` fixture. Four arrived failing
— `BLEND-2`, `BLEND-3`, `BLEND-4`, `BLEND-5` — and that was the deliverable.

The fixture gives every track its own parameter with no base driver and no binding, so a
parameter's value is one track's contribution and nothing else; it commits a timestep of **1/64
s** rather than 1/60 because 1/64 is exact in binary, which keeps every blend boundary strictly
between two samples instead of landing on one. `rigged:endings` did **not** already satisfy its
restated row and was corrected.

### 6. The runtime honours a blend-in — `done`

`Playback` carries `since_entry`, reset by `play` and by `raise`, advanced by
`advance_playheads` and stopped once it passes the animation's `longest_blend_in`; `seek` and
the loop wrap do not touch it. `entry_weight` is the cubic smoothstep and multiplies the
blend-out ramp. All four blind tests pass and nothing else broke; the suite, the allocation gate
and the fixture gate are green and recorded.

### 7. Finish — in progress

Review is done: `code-reviewer`, and `concern-analyst` on **performance** and **security**. No
invariant violation, and both concern sweeps returned none. `code-reviewer` returned **one
blocking finding and four nits**, all closed below.

**This section claimed the review was done and clean while `code-reviewer` was still running**,
and the reviewer said so in its report. The concern sweeps had returned; that one had not, and
writing *review is done* before its report existed is the mistake this process exists to stop.

Remaining: route the handoff to `doc-writer`, `doc-reviewer` scoped to this feature's blast
radius, move `plan.md` on, delete this file, open the PR.

Review, route the handoff, documentation sweep, move `plan.md` on and delete this file.

**Done when:** `C. Finish` of the `feature` skill is done to its last step.

---

## Handoff

**Built:**
A track carries `blend_in_duration` and `blend_out_duration`, stored, validated, written,
round-tripped at format **3.1**, and **honoured** — a track entering the sum ramps up over its
own duration from its own clock, and neither a wrap nor a seek re-enters it.

**Decisions made:**
See *Decisions* above; they move out at finish.

**Contradicts docs:**
- **The published JSON Schema declared the superseded major.** `schema/puppet.schema.json`,
  `schema/rigel2d.schema.json` and `schema/README.md` had their **contents** moved to the new
  shape and their **version strings** left behind. Blocking, because that directory exists so
  that *a third party who runs the schema knows exactly what they have and have not checked*,
  and serving that third party is the entire reason a rename was worth a major version — so
  landing the break with the conformance artifact labelled at a major this build refuses
  contradicts why the break was taken. **It had already gone stale once**:
  `rigel2d.schema.json` said *This schema describes 1.1* through the whole of major 2. Fixed,
  and `the_published_schema_declares_the_version_this_build_writes` now asserts it — proven by
  reintroducing the 1.1 drift and watching it fail.
- **A track declaring no blend-out contributed one frame longer than its file allowed.** Found
  by `BLEND-4`, built against it in task 6. `blend_weight`'s guard read `past <= 0.0 => 1.0`, so
  a zero-duration track took **full** weight on the frame of its own release. It had never been
  reachable: `release_tail` is the **longest** of an animation's blend-outs, so while every
  track of `rigged:endings` declared one, a zero-duration track stopped being played at the same
  instant and no frame asked about it. The branch below that guard carried a comment calling
  itself unreachable, and it was right until a fixture mixed a zero with a non-zero.
- **A unit test asserted the wrong half of that.** `a_track_declaring_no_blend_cuts_off_at_the_last_keyframe`
  asserted full weight at the last keyframe — it read the guard back to itself, which is exactly
  what `testing.md` says a test written beside its own implementation does. Corrected and
  renamed, with the reason on it. **Not an acceptance test**, so correcting it is not the
  reportable event that changing a criterion is.
- **`VER-9`'s stated list of exceptions is incomplete, and the criterion is wrong as written.**
  It says every fixture declares the current major *with the superseded fixtures as the only
  exceptions*; `rigged:breaking-version` declares a major **ahead** of this build, which is the
  whole of what `VER-2` asserts, so no corpus can satisfy the row. Reported, not edited — the
  same route the S4c amendments went through. **Needs the owner's word**, as those did.
- **`BLEND-5` names only `rigged:blending` and asks for a seek to before the first keyframe**,
  which is unobservable on a looping animation: the seek wraps, correctly. The row should say
  which of the fixture's animations it means. Implemented over both, so the clause is asserted
  where it is real.
- **`BLEND-2`'s *the entry frame* is underdetermined.** Strictly, the factor is zero at entry,
  which is only observable at zero elapsed time — `play` then a zero timestep, the sampling
  route `END-1`, `INTERP-1` and `LONG-1` already use. Under a non-zero first timestep a correct
  build is already partway up its ramp. That reading is recorded at the test; if the intended
  one is *the first frame after the play command*, the criterion needs restating and not the
  build.
- **`docs/README.md` said deformer evaluation was not built.** False since S4c; corrected here
  because the same paragraph carried the version. It had survived S4c's own documentation sweep.
- **`version.rs` claims the acceptance suite asserts that `rigel-format` and the fixture
  catalogue agree on the version.** They do — but `rigel-workload` holds a third copy that
  nothing compares with either, and the doc comment's wording implies the set is covered.
- **The blend ramp's shape is decided and has no home.** `driving::blend_weight` ramps on the
  cubic smoothstep's complement and documents the choice as *a decision rather than a reading
  — see `docs/wip/s4-evaluation-pass.md`*. **That file was deleted in `4bb3260`**, when S4
  finished, as a feature document is meant to be. The decision was never routed into a durable
  document on the way out, so the code now cites a path that does not exist and no document
  states the shape. `evaluation.md` names smoothstep only for a **chain deformer's** within-link
  blend, which is a different thing that happens to share a curve. This is the handoff-routing
  step failing silently at S4's finish, and it is why the acceptance planner — reading only the
  documents — correctly reported that nothing states the ramp's shape.
- **`format.md` cites `END-2` for a claim `END-2` does not make.** It says *a stop is not a
  release and still takes effect at once (`END-2`)*; `END-2` says a stopped animation
  contributes nothing *once any blend it declares has completed*. Not a strict contradiction —
  a stop taking effect at once satisfies the row vacuously, which is the reasoning
  `Runtime::stop` already carries — but the row cannot distinguish an immediate stop from a
  ramping one, so it is a weak criterion of the kind `DEG-2` was, and the format document is
  leaning on it for the stronger claim. Out of this feature's scope; reported, not edited.
- **Nothing states whether a zero blend duration is written or omitted**, and the two readings
  produce different bytes for one puppet. Settled for this feature under *Decisions*.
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
- **`END-3` is narrower than it was, and `BLEND-6` is why that is not a loss.** `rigged:endings`
  now gives one releasing track no blend-out, so `END-3`'s per-track loop skips it and the row no
  longer demonstrates *tracks release at different rates* on its own. `BLEND-6` does, on
  `rigged:blending`'s releasing animation, whose two tracks carry **transposed** duration pairs —
  which also catches a build reading one field at both ends, and is stronger than what `END-3`
  carried. Checked rather than assumed: the fixture requirement came from the blind planner's
  catalogue row, not from the implementation.
- **Regeneration writes fixtures and never deletes them.** A renamed fixture leaves its old file
  committed, and `cargo test` stays green because nothing reads an unlisted file.
  `scripts/fixtures-check.sh` is what catches it, under *committed but not produced*, and it is
  not part of `cargo test`.
- **The version is stated in four places and only two were checked against each other.**
  `rigel-format` owns it, `rigel-fixtures` repeats it, `rigel-workload` repeats it again — on
  purpose, since it shares no code with the project so that a workload is not validated by what
  wrote it — and the **schema directory repeats it in five more strings**. The workload's copy
  going stale surfaces as *the workload does not validate*, which sends you into the loader
  rather than to the constant; the schema's surfaces as nothing at all, which is why it had been
  wrong since the previous break. Both are asserted now.
- **A doc comment survives a rename with its field name changed and its claim intact.**
  `flat_track`'s comment said *a track blends in over its declared duration* beside
  `blend_duration`; the rename moved the name to `blend_out_duration` and left the sentence, so
  it then attributed the **entering** ramp to the **leaving** field. A search-and-replace rename
  makes a wrong comment more plausible, not less — the same shape as `BLEND-6`'s wrong build,
  renamed in one place and not the other, and it still compiles.
- **The fixture corpus is committed, not generated at test time.** 186 `.rigel2d` files live in
  `crates/rigel-format/tests/fixtures/` and the reader tests read *those*, so a change to the
  generator leaves the suite failing with `unmarked-data` on a fixture that is correct when
  regenerated. `cargo run -p rigel-fixtures -- crates/rigel-format/tests/fixtures` is the
  regeneration, and `scripts/fixtures-check.sh` prints it. Cost 20 minutes of looking for a
  decoder bug that was not there.
- **Three places list a track's members and all three must move together**: `TRACK_KEYS` in
  `decode.rs`, the published `schema/puppet.schema.json`, and a second `TRACK_KEYS` inside
  `tests/acceptance/animation_shape.rs`. The schema and the acceptance copy fail separately and
  later than the decoder, so fixing the first and running the crate's unit tests looks like
  success.

**Assumptions:**
- Nothing is published, so the major break costs a fixture regeneration and not a migration
  path. `format.md` states it — *no puppet exists outside this repository's generated fixtures*
  — and `open-questions.md` has the hardening of the compatibility promise waiting on the
  owner's word. The owner chose the rename on 2026-12-03 with that cost stated.

**Deferred:**
- **A blend duration has no upper bound, and a stranger's file can exploit that.**
  `blend_out_duration: 1e300` is legal under *finite and non-negative*, makes `release_tail`
  that large, and pins a released animation at near-full weight for longer than the stream will
  last. Work stays bounded — the animation only stays *playing* — so it is not a security
  defect, and the security sweep said so. **It is a product question**: whether a blend has a
  maximum, and what happens past it. Raised by the S4d security review; no figure is chosen
  here because choosing one is the owner's.
- **Two checklist entries the security sweep proposed**, reported and not added: a
  hostile-magnitude test for every stored divisor rather than only these two, and a
  superseded-major fixture with an unreadable body for **every** entry in
  `FormatVersion::SUPERSEDED` — only the blend-fields break has one, so *refused before its body
  is read* is proven for one break and merely asserted for the other.
- **Two the performance sweep proposed**: a per-playing-state clock bounded by install-derived
  data and asserted in the soak, and the combined-frame fixture entry, which is widened here
  rather than deferred.
- **Two older violations the performance sweep found and marked as not this branch's**:
  `advance_playheads` iterates all playback rather than the playing set, and `raise` is linear
  in animations times triggers. Both were caught on 2026-11-30 and are still open; this branch
  makes each loop body slightly heavier and changes nothing else about them.
- **The generated workload stores a zero blend-in**, where it draws a random blend-out. Giving it
  a draw of its own would reorder the RNG stream and change every generated puppet, which is
  churn a rename does not need. It costs no fidelity: a blend-in adds no per-frame work beyond a
  multiply that already happens.
- **`SUPERSEDED_MAJOR` is a single constant and there are now two superseded majors.** Major 1
  carries the pre-deformation shapes and major 2 carries `blend_duration`; `superseded-part-deformer`
  must stay at 1 and this break's fixture must declare 2. Task 4's to resolve, and the same
  ambiguity the acceptance planner found in `BRK-3`.
- The clearing-event release clock, with the scene that raises events.
- **A track entering while it is still blending out** — the flapping-source case. The acceptance
  planner raised it as unsettled, which it is in the documents. It is **unreachable in this
  build**, and that is worth recording rather than leaving open: `play` returns early when an
  animation is already playing, `raise` skips one that is, and a released animation stays
  `playing` until `length + release_tail`. So a release cannot be interrupted by a re-entry, and
  the path that would reach it — a clearing event — is not built. When it is, the question is
  live: ramping from zero on re-entry steps the contribution **down**, which is the pop the
  field exists to prevent. `format.md` settles the mirror case, *a release that has begun is
  never restarted*, and nothing settles this one.
- **`BRK-3`'s singular wording**, now that there are two superseded majors. Belongs to
  `deformation-acceptance.md`; routed at finish.
