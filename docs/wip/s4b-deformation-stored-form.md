# Feature: the deformation model's stored form

**Branch:** `feature/s4b-deformation-stored-form`
**Phase subsystem:** S4b in [plan.md](plan.md)

Format **major 2** (current version **2.1**). A puppet carrying a cage, a chain deformer and `joint` bindings reads, validates
and writes byte-identically; a 1.x file is refused by name; every new validation rule and every
new limit has its own rejected fixture; `joints` survives a canonical save in authored order.
**Nothing evaluates a deformer** — that is S4c.

> This file lives only on its branch and is deleted in the last commit before merge. It exists
> so a session that has never seen this work can pick it up from this file alone — and so an
> implementer with no other context can be briefed from it. Strip anything that stops serving
> either. Git holds the history.

## Status

**Current task:** 2 — a cage replaces the mesh group.
**Blocked on:** nothing. **One answer is owed and does not block task 2:** the current version
is **2.1**, and [format.md](../format.md) has been corrected to match. The minor is never zero:
`VER-4` needs a fixture at an earlier version this build *upgrades*, a differing major is
refused rather than upgraded, so that fixture must share the current major — which a `.0` has
no earlier minor of. The same rule held at 1.1. **The major is 2 either way**, and nothing
about the break turns on the minor.

**Starting state:** master at `e290d0f`, 486 tests passing, `docs-check` clean. S4 merged as
PR #17. The documents describe format major 2 and **the code still carries the 1.x shape** —
`NodeKind::MeshGroup` and a part that owns its chain deformer. That gap is deliberate and this
subsystem is what closes it.

---

## Assignment

### Goal

Make `rigel-format` read, validate and write the deformation model's stored form at format major 2,
with the `mesh group` → `cage` rename riding along as one change.

### Out of scope

- **Anything that evaluates a deformer.** No stage 6, no influence derivation, no displacement.
  S4c owns all of it. A deformer that loads and does nothing is the correct outcome here.
- **Authoring operations** — brush, relax, mirror, dissolve, replacement art. Sections J, K and
  N of the acceptance criteria belong to whatever builds Studio.
- **The blend fields.** Renaming `blend_duration` → `blend_out_duration` and adding
  `blend_in_duration` was considered for this subsystem and **deferred** — see *Decisions*.
- **The deformation *budget*** question, as against the *limit*. It belongs to
  [platform.md](../requirements/platform.md)'s behaviour-over-budget question and to Live.
- **A stored per-vertex override.** `[open]` in
  [deformation.md](../requirements/deformation.md) and nothing may assume it.

### Doc set

Read these and no others. If you find yourself needing one that is not here, that is a finding
— say so rather than reading the whole set.

- `CLAUDE.md` — current state and invariants
- `docs/vocabulary.md` — **load-bearing**. **Cage**, **chain deformer**, **joint**,
  **influence**, **deformation** and **part** all carry narrow meanings, and *mesh group*,
  *bone* and *weight* are banned with one carve-out. A term used in a sense this document does
  not sanction is a defect
- `docs/invariants.md` — **I1**, **I3**, **I4** and **I7** all have a subject here
- `docs/format.md` — the stored shape, the validation rules, the load limits and the canonical
  ordering. The primary specification for this work
- `docs/requirements/deformation.md` — the model, and why it is this shape
- `docs/requirements/deformation-acceptance.md` — the criteria, written design-blind before any
  implementation
- `docs/requirements/puppet-acceptance.md` — **the fixture catalogue and its rules**, and
  sections L and M
- `docs/concerns/security.md` — the validation, limit and allocation entries
- `docs/testing.md` — how each kind of thing is verified here
- `docs/evaluation.md` — ***Install derivation* only**, for the closed-form function the
  install-work limit is computed from. Nothing else in that document is in scope

### Acceptance criteria

From [deformation-acceptance.md](../requirements/deformation-acceptance.md). The **stored half**
of each section only; where a criterion has a behavioural half, that half is S4c's and the
criterion says so.

- **A** — `DEF-1` (the kind table, `judgment`), `DEF-3` and `DEF-4`'s validation halves
- **B** — a cage's stored shape: rows, columns, extent
- **C** — a chain deformer's stored shape: its joints
- **D** — the `joint` binding kind
- **E** — the negative: **assert nothing stores influence**, in any fixture or any type
- **G** — the install-work limit, which is checked at load
- **H** — **`DEG-1` in full, and `DEG-5`'s validation half.** Brought into scope on 2026-11-30:
  `DEG-1` is *refused at validation by a named rule, with its own rejected fixture*, which is
  stored-form work start to finish — only section H's **heading** is about geometry. Without it
  the degenerate-rest-geometry rules tasks 2, 3 and 5 build have no criterion behind them.
  `DEG-5`'s *value count equals what its target implies, in both directions* is likewise the
  validator's; its *stale binding is skipped before any index is taken* half is S4c's
- **L** — a deformer kind this build does not recognise
- **M** — `BRK-1`, `BRK-2`, `BRK-3`. The version break

`DEF-2`, `DEF-5`, `DEF-6`, `DEF-7`, sections F and I, and `DEG-2`, `DEG-3`, `DEG-4`, `DEG-6` are
**S4c's** and must not be chased here.

### Concern criteria

From [concerns/security.md](../concerns/security.md), which are specifications rather than later
checks:

- Every new limit sits in the completeness walk's `JUST_OVER` or `OWED` table, with a stated
  reason if `OWED`
- Every allocation sized from a stored count is preceded by a limit check, and **a product of
  two stored counts has its own check** — a cage is rows × columns, which is exactly that shape
- A conditional member is rejected when its condition does not hold
- Every stored number is covered by the finiteness walk
- One defect per `rigged:<defect>` fixture, and a just-over fixture must clear every
  neighbouring limit or it tests the wrong rule

From [concerns/data.md](../concerns/data.md): a rule that only runs on data the corpus does not
carry has a fixture that carries it.

### Already ruled out

- **Migration code.** `BRK-2` forbids any path converting 1.x into major 2. A partial migration
  produces a file nobody authored and which cannot be told apart from one somebody did. The
  refusal is the feature.
- **Renaming `MeshGroup` without reshaping it.** That was refused across S2, S2b, S3 and S4 as
  churn; the rename rides with this reshape as one change, which is what
  [vocabulary.md](../vocabulary.md)'s rename rule asks for. **The rename must take the code
  comments too** — `crates/rigel-fixtures/src/puppet.rs` describes nodes as being under *the
  mesh group*, and nothing checks comments for banned vocabulary
- **Reading the old shape leniently** because most of it still parses. That is `BRK-3`'s wrong
  build and is a migration written by accident
- **One deformer kind with a mode field.** `DEF-1`'s wrong build: the validator and the deletion
  cascade then each need an exception for the kind that means two things
- **Sorting `joints`.** The order is the polyline, so a canonical sort rewires the chain into a
  different shape with every value in the file unchanged

---

## Decisions

Made for this feature. Anything meeting [decisions.md](../decisions.md)'s admission test moves
there immediately.

- **The install-work limit gets a new `Basis::Work`** — settling the `[open]` in
  [format.md](../format.md). The alternatives were a workload multiple and charged units. A
  workload multiple is the wrong quantity: install work is cubic in a *derived* figure, a sparse
  grid's rows plus columns, which no `stress` dimension carries. Charged units would make a byte
  figure stand for an operation count, which the next reader has to decode. `Basis::Memory`
  exists for the same reason and `Work` mirrors it, including its "not `Provisional`, not
  `Stress`" note. **Touches an `[open]` section.**
- **The blend fields are deferred out of this subsystem.** Renaming `blend_duration` →
  `blend_out_duration` asserts that a release and a clearing stop share one number, which is
  exactly the `[open]` question now with the owner. Getting it wrong means a wrong name forever
  or a second breaking rename. Later *additions* are free under the format's absent-means
  discipline, so deferring costs almost nothing.
- **The install-work bound is checked at load, not at install.** `install` cannot fail
  ([I4](../invariants.md)), so there is no refusal path once it starts. The S4 security sweep
  found this and it is why section G's criterion is a load rejection.

- **The current version is 2.1, not 2.0.** `VER-4` needs `rigged:old-version` to declare an
  earlier *minor* at the current major, so the first usable minor of any major is 1 — the rule
  that made format 1 current at 1.1, recorded in `crates/rigel-fixtures/src/puppet.rs` with its
  reason. The major bump did not retire `VER-4`, so the rule applies again.
  **[format.md](../format.md) said 2.0 and was wrong; corrected by the main session**, which is a `[proposed]` section and the
  owner's to confirm; the alternative is retiring `VER-4` and `VER-5`, which is a criteria change
  and not an implementer's. Taken as the only option leaving every existing criterion
  satisfiable. The major — which is what the break is about — is 2 either way.

## Tried and rejected

- **Format version 2.0 exactly.** The fixture builder does not compile: `rigged:old-version` is
  written at `VERSION_MINOR - 1`, which underflows at zero. Not a defect in the builder — it is
  `VER-4` refusing to be satisfied at the first minor of a major, as above.

## Caught at gate

- *(none yet)*

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. The version break and the refusal — `done`

Format goes to **major 2**, current version 2.1. A file at the superseded major is refused by name, saying which version
wrote it and which this build understands; nothing opens partially. No migration path exists.
The `superseded-part-deformer` fixture is added.

First, because every other fixture declares the current version and regenerating them is this
task's tail.

**Done when:** `BRK-1` and `BRK-3` pass, `BRK-2` holds by inspection, the corpus regenerates and
`scripts/fixtures-check.sh` is clean. No user gate — a refusal with a named version is asserted,
not looked at.

**Done.** The refusal, verbatim, for the committed fixture:

```
rejected: version.major-differs — the file declares version 1.1, and this build implements 2.1
```

The stored shape is unchanged, as this task intended: a 2.1 file is a 1.x file that declares
2.1. `NodeKind::MeshGroup` and the part-owned chain deformer are still there for task 2 and
task 3.

### 1b. Commission the acceptance tests, design-blind — `todo`

**Added after task 1, which found the gap.** `docs/requirements/deformation-acceptance.md` has
**no test suite at all**, so task 1 wrote section M's tests itself — the implementer testing
their own work, which [testing.md](../testing.md) forbids and which produced a real defect the
last time it happened: `VAL-30`'s fixtures could not catch the clause `VAL-30` names. Every
remaining task hits the same thing, so it is fixed once, here, rather than five times.

`acceptance-planner` writes the stored halves of sections A, B, C, D, E, G, L and M, from the
criteria text, **without sight of any implementation** — including task 1's own tests, which it
re-derives rather than reads. Tests needing fixtures that do not exist are `#[ignore]`d naming
the fixture, which is the pattern `rigel-runtime`'s `grid.rs` already uses.

**This turns the suite red, deliberately**, and it stays red until task 5. Every red test must
belong to a named task before this one commits — the S4 task-2 discipline, for the same reason.

**Done when:** the module is in `crates/rigel-format/tests/acceptance/deformation.rs`, it
compiles, every red test is assigned to a task here, and task 1's implementer-written tests are
replaced by re-derived ones — with any difference between the two reported, because a difference
is a finding about the criteria.

### 1b. Commission the acceptance tests, design-blind — `done`

`acceptance-planner` wrote the stored halves of sections A–E, G, L, M and `DEG-1` from the
criteria text, with no sight of any implementation, into
`crates/rigel-format/tests/acceptance/deformation.rs` — replacing task 1's implementer-written
tests.

**Section M re-derived identically**, which is the useful outcome: two independent readings of
`BRK-1` and `BRK-3` agree, and both of the clauses the re-derivation carried without knowing
whether they were there — *nothing opens partially*, and *refused rather than read leniently*,
asserted by the fixture's minor being one the minor rule would open — pass unmodified.

**The suite is red from this commit until task 5, deliberately.** Twelve red, fifteen `#[ignore]`d
naming the fixture or limit each waits on. Every red test belongs to a task: the `cage_*` and
`def_*` rows to task 2, the chain and `chn_*` rows to task 3, the `jnt_*` rows to task 4,
`inf_1` to whichever of 2 and 3 lands the stored shape it reads.

**Rule tokens and limit kinds are declared by tasks 2, 3 and 5**, not here. A rejection token is
local output and never travels in a file, so it is not part of the wire contract a third party
implements — the tests therefore assert the *structure* (one rule named, an offender named,
sibling defects naming distinct rules) rather than a spelling. `WORK-7`'s rows wait on the
`LimitKind`s task 5 declares, the same way the others wait on fixtures.

### 2. A cage replaces the mesh group — `todo`

`NodeKind::Cage`, carrying rows, columns and an extent. Validation rules for each, each with its
own rejected fixture. The rename reaches every identifier, doc comment and fixture comment.

**Done when:** section B's stored criteria pass, no occurrence of *mesh group* survives in
`crates/` or `docs/`, and rows × columns has a limit check rather than two independent ones.

### 3. A chain deformer becomes a node kind — `todo`

`NodeKind::ChainDeformer` carrying its `joints`. A part becomes a leaf and loses the chain
deformer it used to own. Containment: a chain deformer may not be the root, a cage may.
`joints` is written as authored and never sorted.

**Done when:** `DEF-3` and `DEF-4`'s validation halves pass, `rigged:part-contains` and
`rigged:chain-root` are each refused naming their rule, and a canonical save round-trips
`joints` in authored order.

### 4. The `joint` binding kind — `todo`

A binding that drives one joint's angle and optionally its length. Its stored values, its
arity rule against the joint it names, and its rejected fixtures.

**Done when:** section D's stored criteria pass, and a `joint` binding naming a joint that does
not resolve is a stale binding rather than a load failure — the existing rule, not a new one.

### 5. The install-work limit — `todo`

`Basis::Work`, the closed-form function from [evaluation.md](../evaluation.md)'s *Install
derivation*, computed from stored counts and checked **at load**. Deformer nesting depth limited
alongside it, well below `TreeDepth`.

**Done when:** section G's criterion passes, the limit sits in the completeness walk, a just-over
fixture is refused by this limit rather than a neighbouring one, and the **sparse two-dimensional
parameter** case the S4 security sweep found is refused — a parameter whose keypoints lie on a
diagonal, repeated, which makes install cubic in rows plus columns.

### 6. Regenerate the workloads and the corpus — `todo`

`reference`, `stress`, `long-animation` and `probe` carry deformers at the declared counts,
nesting depth, cage resolution and joint counts. Digests and the hand-authored corpus move with
them.

**Done when:** `scripts/workloads-check.sh` and `scripts/fixtures-check.sh` are both clean, and
the per-kind counter that shares no code with the generator agrees with the dimension table.

### 7. Review, route the handoff, move the plan on — `todo`

`code-reviewer` on the diff against this assignment. `concern-analyst` in review mode for
**security** at least — this subsystem is almost entirely validation and limits, on files traded
between strangers. Then `doc-reviewer`, scoped to what this feature touched.

**Done when:** findings are fixed or consciously declined with a reason, [plan.md](plan.md)
carries what S4c and S5 inherit, and this file is deleted in the same commit.

---

## Handoff

Filled as work proceeds; routed to the project documentation at finish. Leave a slot empty rather
than deleting it.

**Built:** *(task 1)*

- The format version moved to **2.1**, in the three places that hold it independently:
  `FormatVersion::CURRENT`, `rigel-fixtures`' `VERSION_MAJOR`/`VERSION_MINOR` and
  `rigel-workload`'s. The three are separate on purpose — the corpus and the generator are
  written against `docs/format.md` rather than against `rigel-format` — and the acceptance suite
  asserts they agree.
- `FormatVersion::SUPERSEDED_MAJOR`, which **nothing in the library references**. It exists so a
  test can name the number, and a reference to it from `src/` is asserted not to exist.
- The `superseded-part-deformer` fixture: a `mesh_group` holding a part that owns a
  `chain_deformer`, declaring 1.1. Built by `puppet::superseded_part_deformer()`, **frozen and
  never derived from `rigged()`** — see *Traps*.
- `crates/rigel-format/tests/acceptance/deformation.rs`, section M only. The refusal names both
  versions; nothing inside the file is read, asserted by replacing the fixture's `puppet.json`
  with bytes that are not JSON and requiring the refusal to be unchanged; a puppet already held
  is unchanged across the refused load ([I4](../invariants.md)); every fixture not named for
  another version declares the new major; the superseded major is refused rather than read under
  *the reader accepts more than the writer emits*.
- The corpus and the workload digests regenerate and match.

**Decisions made:**

- **2.1 rather than 2.0**, above in *Decisions*. Touches `[proposed]` — flagged.
- **`superseded-part-deformer` is built explicitly, not as a `rigged` variant.** Every other
  non-`rigged` fixture is small and hand-built; this one has to be, because `rigged` is the
  puppet at the *current* version and tasks 2 to 4 reshape it. A variant would silently become a
  second copy of the current shape and `BRK-1` would stop testing anything.
- **The superseded fixture is a small puppet, not a full one.** The loader refuses on the
  manifest and never reads the structure, so carrying every entity would assert nothing extra
  and would have to be maintained against a shape no build writes.
- **`BRK-2` gets a mechanical check beside its `judgment` tag** — the no-reference assertion on
  `SUPERSEDED_MAJOR`. A migration has to begin with library code naming that major;
  `.claude/rules/testing.md` prefers an assertion to attention wherever one is available. It
  does not replace the review reading.
- **The one unit test carrying the version as a literal now derives the numbers** —
  `save::tests::the_manifest_carries_the_name_and_the_version`. The *shape* of the manifest is
  still a literal, which is what that test is about; the numbers made it the one test a version
  bump breaks for no reason.

**Contradicts docs:**

- **[format.md](../format.md), *The version is readable on its own*: "The current format version
  is **2.0**".** It cannot be. `VER-4` in
  [puppet-acceptance.md](../requirements/puppet-acceptance.md) needs a fixture at an earlier
  *minor* of the current major, and the first minor of a major has none. The build is at 2.1 and
  that line wants changing, or `VER-4` and `VER-5` want retiring. The prose immediately below it
  — "A file written at 1.x carries shapes no rule at 2.0 admits" — carries the same number twice
  more. **The major is 2 either way**, so nothing about the break itself is in question.
- **`crates/rigel-fixtures/src/puppet.rs` said "README.md carries the note"** about why the minor
  is 1. It did not. Written now, in that README's *Why the current minor is never zero*.
- **[deformation-acceptance.md](../requirements/deformation-acceptance.md) has no test suite.**
  `docs/testing.md` puts `tests/acceptance/` in `acceptance-planner`'s hands, written without
  sight of an implementation; section M's tests were written by the implementer because task 1
  is *done when `BRK-1` and `BRK-3` pass*. The module header says so. The rest of that document's
  criteria still want commissioning properly, and tasks 2 to 5 will hit this again immediately.
- **[concerns/ops.md](../concerns/ops.md)'s entry — *each superseded stored shape has a committed
  fixture, and the loader's refusal of it is asserted by name* — is satisfied** and can move from
  seeded to covered. The refusal does **not** distinguish a superseded major from a future one;
  both render as `version.major-differs` naming the two versions. Nothing asks it to, and the
  rendered line tells a person their file is older, but it is the one thing a rigger reading it
  might want and does not get.

**Traps:**

- **A fixture for a superseded shape derived from the current base fixture is a time bomb.** It
  passes on the day it is written and asserts nothing from the day the base is reshaped, with
  nothing failing in between. `puppet::superseded_part_deformer()` carries a comment saying
  never to rebuild it from `rigged`; tasks 2 and 3 are exactly when someone would.
- **The version lives in three crates that must not share it.** `rigel-fixtures` and
  `rigel-workload` are written against `docs/format.md` and depend on no project crate, which is
  the whole reason the corpus means anything. Bumping one and not the others fails loudly —
  `the_corpus_and_the_build_agree_on_the_current_version`, and the workload digests — but the
  failure does not say *version*, so it is worth knowing in advance.
- **Regenerating the corpus rewrites every committed fixture**, because every one declares the
  version. A version bump is therefore a large diff with one meaningful byte per file, and the
  only thing standing between that and a fixture changing shape unnoticed is
  `scripts/fixtures-check.sh` rebuilding from the builder.

**Assumptions:**

- That section M's acceptance tests being implementer-written is acceptable for now, flagged
  rather than blocking. If it is not, they are four tests to re-derive and the fixture stands.

**Deferred:**

- **Distinguishing *older* from *newer* in the version refusal.** No criterion asks for it. Noted
  above under *Contradicts docs* so it is a choice rather than an omission.
- Everything the assignment's *Out of scope* lists, unchanged.
