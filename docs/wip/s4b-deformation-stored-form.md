# Feature: the deformation model's stored form

**Branch:** `feature/s4b-deformation-stored-form`
**Phase subsystem:** S4b in [plan.md](plan.md)

Format **2.0**. A puppet carrying a cage, a chain deformer and `joint` bindings reads, validates
and writes byte-identically; a 1.x file is refused by name; every new validation rule and every
new limit has its own rejected fixture; `joints` survives a canonical save in authored order.
**Nothing evaluates a deformer** — that is S4c.

> This file lives only on its branch and is deleted in the last commit before merge. It exists
> so a session that has never seen this work can pick it up from this file alone — and so an
> implementer with no other context can be briefed from it. Strip anything that stops serving
> either. Git holds the history.

## Status

**Current task:** 1 — the version break and the refusal.
**Blocked on:** nothing.

**Starting state:** master at `e290d0f`, 486 tests passing, `docs-check` clean. S4 merged as
PR #17. The documents describe format 2.0 and **the code still carries the 1.x shape** —
`NodeKind::MeshGroup` and a part that owns its chain deformer. That gap is deliberate and this
subsystem is what closes it.

---

## Assignment

### Goal

Make `rigel-format` read, validate and write the deformation model's stored form at format 2.0,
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
- **L** — a deformer kind this build does not recognise
- **M** — `BRK-1`, `BRK-2`, `BRK-3`. The version break

`DEF-2`, `DEF-5`, `DEF-6`, `DEF-7` and sections F, H, I are **S4c's** and must not be chased here.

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

- **Migration code.** `BRK-2` forbids any path converting 1.x into 2.0. A partial migration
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

## Tried and rejected

- *(none yet)*

## Caught at gate

- *(none yet)*

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. The version break and the refusal — `todo`

Format goes to **2.0**. A file at the superseded major is refused by name, saying which version
wrote it and which this build understands; nothing opens partially. No migration path exists.
The `superseded-part-deformer` fixture is added.

First, because every other fixture declares the current version and regenerating them is this
task's tail.

**Done when:** `BRK-1` and `BRK-3` pass, `BRK-2` holds by inspection, the corpus regenerates and
`scripts/fixtures-check.sh` is clean. No user gate — a refusal with a named version is asserted,
not looked at.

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

**Built:**

**Decisions made:**

**Contradicts docs:**

**Traps:**

**Assumptions:**

**Deferred:**
