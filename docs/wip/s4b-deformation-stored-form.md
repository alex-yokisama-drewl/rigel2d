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

**Current task:** 7 — review, route the handoff, land. Task 7a is **done**: every one of the
review's code findings is fixed, none declined.
**Blocked on:** nothing. **One answer is owed and does not block task 2:** the current version
is **2.1**, and [format.md](../format.md) has been corrected to match. The minor is never zero:
`VER-4` needs a fixture at an earlier version this build *upgrades*, a differing major is
refused rather than upgraded, so that fixture must share the current major — which a `.0` has
no earlier minor of. The same rule held at 1.1. **The major is 2 either way**, and nothing
about the break turns on the minor.

**Starting state:** master at `e290d0f`, `docs-check` clean. S4 merged as PR #17. The documents
described format major 2 and **the code still carried the 1.x shape** — `NodeKind::MeshGroup`
and a part that owns its chain deformer. That gap is deliberate and this subsystem is what
closes it. Task 2 closed the cage half and task 3 the chain's: **the stored form is now at major
2 throughout** — a cage, a chain deformer node, and a part that is a leaf. Task 4 added the
`joint` binding, which was the last of the 1.x shape: **nothing is left of it**, and the
deformation model's stored form is complete. Task 5 added the install-work limit and closed the
opaque-identifier hole; **it changed no stored shape**. Task 6 made the generated workloads valid
files at major 2 carrying both deformer kinds, and declared the deformer dimensions
**provisionally** — nothing measured them, and every row names what would replace it. **Only
review and landing are left.**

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

### 2. A cage replaces the mesh group — `done`

`NodeKind::Cage`, carrying rows, columns and an extent. Validation rules for each, each with its
own rejected fixture. The rename reaches every identifier, doc comment and fixture comment.

**Done when:** section B's stored criteria pass, no occurrence of *mesh group* survives in
`crates/` or `docs/`, and rows × columns has a limit check rather than two independent ones.

**Done.** Section B's five stored criteria pass; `CAGE-6`'s two `#[ignore]`d rows are un-ignored
and pass, because their fixtures now exist. The suite is red in seven places and **every one is
named as task 3's or task 4's**: `def_1`, `def_3`, `chn_1` and
`a_chain_deformer_stores_its_joints_and_nothing_else` wait on the chain-deformer node kind;
`jnt_1`, `jnt_3` and `jnt_6` wait on the `joint` binding. Twelve red became seven, and fifteen
ignored became thirteen.

The one `mesh_group` left in `crates/` is in
`crates/rigel-fixtures/src/puppet.rs`'s `superseded_part_deformer`, which writes it as a **value
in a 1.x file**. It is not a name for anything this build has, and rewriting it would make the
fixture a 1.x file carrying a 2.x kind — a shape nobody ever wrote. The function says so.

### 2b. Commission `DEG-1`'s tests, design-blind — `done`

**A sequencing mistake by the dispatching session, fixed the same way as task 1b.** `DEG-1` was
brought into scope *after* 1b commissioned the tests, so 1b's module excludes it — and task 2
has since implemented `DEG-1`'s cage rules covered only by tests their own implementer wrote.
That is exactly what 1b existed to prevent, and tasks 3 and 5 would hit it again.

`acceptance-planner` writes `DEG-1` in full and `DEG-5`'s validation half, blind. The cage rows
**re-derive something that already passes**, which is the check the mistake cost us: a derived
cage row that fails the current build is the most valuable thing it can return.

**Result: no derived cage row fails.** Task 2's implementation holds up to an independent
reading, including cases the corpus does not carry — a non-finite extent on the **second** axis,
a non-positive one on the **first**, a **negative** extent on either, and a surplus offset
against both a mesh and a cage's own grid. Rejections are attributable too: each derived case is
refused by the same rule as its committed sibling, names the offending cage, and non-finite and
non-positive name **different** rules.

**What the sequencing mistake did leave is a corpus gap.** Those axes and that direction pass
today with nothing committed standing guard, and a derived case leaves nothing for `VAL-12`'s
and `VAL-13`'s sweeps over the catalogue to find. **`rigged:binding-count-surplus-unmarked` and
`rigged:cage-binding-count-surplus` are owed** — task 3 picks them up, being adjacent work.

The module landed as its own file, `tests/acceptance/deformation_degenerate.rs`: 9 passing, 9
`#[ignore]`d naming the chain and joint fixtures they wait on.

### 3. A chain deformer becomes a node kind — `done`

**Fixtures owed here**, from task 2b's commission, each specified in its write-up:
`rigged:chain-joints-below-two`, `rigged:chain-joint-position-nonfinite`, a fixture for **two
adjacent joints below the link floor**, and the accepted `chain-folded`. Plus the two carried
from task 2b's corpus gap: `rigged:binding-count-surplus-unmarked` and
`rigged:cage-binding-count-surplus`. Un-`#[ignore]` each row as its fixture lands.

**Also fix on the way:** [puppet-acceptance.md](../requirements/puppet-acceptance.md)'s `VAL-16`
used to enumerate the containing kinds and has been made declaration-driven instead, so adding
the chain deformer does not falsify it. Check no sibling phrasing survives elsewhere.

`NodeKind::ChainDeformer` carrying its `joints`. A part becomes a leaf and loses the chain
deformer it used to own. Containment: a chain deformer may not be the root, a cage may.
`joints` is written as authored and never sorted.

**Done when:** `DEF-3` and `DEF-4`'s validation halves pass, `rigged:part-contains` and
`rigged:chain-root` are each refused naming their rule, and a canonical save round-trips
`joints` in authored order.

**Done.** `DEF-3` and `DEF-4`'s validation halves pass, including the clause the move off the
part was made for: `rigged`'s chain holds a strand and its highlight. The suite is red in **two**
places and **both are task 4's** — `jnt_1` and `jnt_3`, which need the `joint` binding kind.
`jnt_6` went green on the way, because *no channel mapping and no physics node names a joint* now
has joints to be true of. Seven red became two, and twenty-two `#[ignore]`d rows became fourteen.

The refusals, verbatim, for the fixtures this task owed:

| Fixture | Refused by |
|---|---|
| `rigged:chain-joints-below-two` | `chain-at-least-two-joints` |
| `rigged:chain-joints-coincident` | `chain-link-above-floor` |
| `rigged:chain-link-below-floor` | `chain-link-above-floor` |
| `rigged:chain-joint-position-nonfinite` | `numbers-finite` |
| `rigged:chain-root` | `root-is-a-kind-that-contains` |
| `rigged:part-contains-chain-deformer` | `containment` |
| `rigged:physics-contains-chain-deformer` | `containment` |
| `rigged:binding-count-surplus-unmarked` | `binding-value-count-agrees-with-stale-mark` |
| `rigged:cage-binding-count-surplus` | `cage-binding-values-match-its-own-grid` |
| `chain-folded`, `one-cage-root`, `rigged:chain-insert` | nothing — accepted |

`VAL-16` is already declaration-driven and needed no change. The one sibling phrasing left is
[format.md](../format.md)'s *The root is a cage or a composite*, which names the chain deformer's
exclusion in its own next sentence and is still true.

### 4. The `joint` binding kind — `done`

**Fixtures owed here:** `rigged:joint-length-nonfinite`, `rigged:joint-length-nonpositive` —
**two defects, two fixtures, two rules**, as the cage's extent already is — and
`rigged:joint-angle-nonfinite`.

A binding that drives one joint's angle and optionally its length. Its stored values, its
arity rule against the joint it names, and its rejected fixtures.

**Done when:** section D's stored criteria pass, and a `joint` binding naming a joint that does
not resolve is a stale binding rather than a load failure — the existing rule, not a new one.

**Done.** `jnt_1` and `jnt_3` pass, and so does every `#[ignore]`d row whose fixtures this task
owed. **The workspace is green**: nothing is red anywhere, and the acceptance suite's remaining
ignored rows are all named for tasks 5 and later, or are the one row below that contradicts its
own criterion.

The refusals, verbatim, for the fixtures this task owed and the three it added:

| Fixture | Refused by |
|---|---|
| `rigged:joint-length-nonfinite` | `numbers-finite` |
| `rigged:joint-length-nonpositive` | `joint-length-positive` |
| `rigged:joint-angle-nonfinite` | `numbers-finite` |
| `rigged:joint-length-zero`, `rigged:joint-length-negative` | `joint-length-positive` |
| `rigged:joint-length-infinite` | `numbers-finite` |
| `rigged:joint-length-nan` | `malformed-json`, as `rigged:nan` is |
| `rigged:last-joint-length` | `joint-length-not-on-a-last-joint` |
| `rigged:deformation-binding-on-a-chain` | `binding-target-kind-admits` |
| `rigged:joint-binding-on-a-node` | `binding-target-kind-admits` |

**The second claim of the *done when* was not built, and is a contradiction rather than an
omission** — see the first entry under *Contradicts docs* for task 4. `docs/format.md` says a
joint binding does **not** go stale and that every stored reference resolves; a joint target
naming nothing is refused by `reference-resolves`, which is indeed the rule that already exists
rather than a new one. **No new rule was written for it and no fixture carries it.** Reversing
this is one `if` in `Checks::references`.

### 4b. Section L: an unfamiliar kind — `done`

**Section L is in this assignment's acceptance criteria and had no task** — the third gap in my
original decomposition, after `DEG-1` and the `DEG-5` row. Task 4 found it: `unk_1`–`unk_5` are
`#[ignore]`d waiting on `rigged:future-minor-deformer-kind` and `…-binding-kind`, which nothing
owned.

**It is not an open question.** Section L is `[decided]` and answers it: an unrecognised node
kind's subtree **draws at rest rather than being dropped**, an unrecognised **binding kind
contributes nothing with no default and no guess**, both **round-trip untouched**, and an
unrecognised node kind **may contain any kind** — declared in the containment table rather than
left to a default.

**So the reader is wrong, not the criteria.** It refuses an unfamiliar binding kind at *every*
declared version, which contradicts `UNK-4` and the minor rule — a higher minor opens, warns and
stays editable — and `decisions.md`'s *unrecognised data is preserved, not a reason to stop*.

**Scope is the stored and reader half only.** `UNK-1`'s and `UNK-4`'s *evaluated geometry*
clauses need the deformer evaluation pass and are **S4c's**; what is here is: validates, loads,
round-trips byte-identically, the containment declaration, the warning naming the kind and what
sits beneath it, and `UNK-6`'s enumeration.

**Done when:** `unk_1`–`unk_3`, `unk_5` and `unk_6`'s stored halves pass, the two fixtures exist,
and an unfamiliar binding kind at an opening minor is inert and preserved rather than refused.

**Done.** Every `#[ignore]`d row of section L is un-ignored and passes — **`unk_4` included**: the
committed row is the *stored half* only and its own doc comment says so, so it went green with its
fixture rather than waiting for S4c. Nothing in `tests/acceptance/` is ignored for section L any
more, and the rows still ignored across the workspace are task 5's (`work_1`, `work_7`), the
`DEG-5` row task 4 reported, and `rigel-runtime`'s `grid_*`.

`UNK-6` had **no test at all** — it is tagged `script` — and is now the walk in
`crates/rigel-format/tests/unfamiliar_inhabitants.rs`, outside `tests/acceptance/` for the reason
`tests/limits_completeness.rs` gives in its header.

The outcomes, verbatim, for the fixtures this task owed and the one it added:

| Fixture | Outcome |
|---|---|
| `rigged:future-minor-deformer-kind` | accepted, warning naming `"warp_deformer"` and nodes 901, 902, 903 |
| `rigged:future-minor-binding-kind` | accepted, warning naming `"warp"` and binding 950 |
| `rigged:binding-kind-unfamiliar` | `enumerated-value-known`, at `[kind]` on 950 |

### 5. The install-work limit, and opaque identifiers — `done`

**Second item, from task 4b:** `Puppet::identifiers()` does not enumerate opaque material, so an
identifier on a node or binding of an **unfamiliar kind** is checked for neither uniqueness nor
the high-water mark (`ID-1`, `ID-5`). Task 4b declined to fix it, reading `EXT-7`'s *no reported
entity* as forbidding it. **That reading is wrong and the decision is reversed:** `EXT-7` governs
what the API *reports*, and uniqueness and the high-water mark are **file-integrity** rules —
checking them reports nothing.

**The bite is a silent collision.** `format.md` says a tool writing a puppet takes the high-water
mark from the file it read, and that an identifier is never reused. An opaque identifier above an
unchecked mark means the next issued identifier collides with it, and a future build that
understands that kind sees two entities sharing one — written by us, invisibly, from a file we
accepted. Pre-existing for nodes; task 4b gave it a second subject.

`Basis::Work`, the closed-form function from [evaluation.md](../evaluation.md)'s *Install
derivation*, computed from stored counts and checked **at load**. Deformer nesting depth limited
alongside it, well below `TreeDepth`.

**Done when:** section G's criterion passes, the limit sits in the completeness walk, a just-over
fixture is refused by this limit rather than a neighbouring one, and the **sparse two-dimensional
parameter** case the S4 security sweep found is refused — a parameter whose keypoints lie on a
diagonal, repeated, which makes install cubic in rows plus columns.

**Done.** `work_1` and `work_7` are un-`#[ignore]`d and pass. **The workspace is green**, and the
rows still ignored are the `DEG-5` one task 4 reported and `rigel-runtime`'s `grid_*`.

The figures, and the verbatim outcomes:

| Limit | Figure | Derived from |
|---|---|---|
| `InstallWork` | 16,777,216 operations, `Basis::Work` | how long a load may take, not what it holds: 256 cubed, under a second at the tens of nanoseconds an influence derivation or a solve step costs, against a stress charge four orders of magnitude below it. A cube so that a just-over fixture is expressible at all |
| `DeformerNestingDepth` | 16, `Basis::Provisional` | no dimension — `WORK-9` adds one and `LIM-4` then fixes this at four times it. Sixteen times below `TreeDepth`, which is what *well below* asks for |

| Fixture | Outcome |
|---|---|
| `install-work-worst-case` | accepted — charges 16,387,608 |
| `install-work-worst-case:over` | `limit.install-work` — *install work: 16777760 exceeds 16777216* |
| `deformer-nesting-over-limit` | `limit.deformer-nesting-depth` |
| `rigged:joints-over-limit` | `limit.chain-joint-count` |
| `rigged:future-minor-kind-dup-id` | `identifiers-unique`, at 20 |
| `rigged:future-minor-binding-kind-above-mark` | `identifier-within-high-water-mark`, at 10001 |

`ChainJointCount` moves out of the completeness walk's `OWED` table, which it has sat in since the
kind landed; the two new kinds go straight into `JUST_OVER`, so `OWED` gained nothing.

### 6. Regenerate the workloads and the corpus — `done`

The generated workloads must be **valid files at major 2** and carry the new kinds, so that
`workloads-check.sh` and `fixtures-check.sh` are clean and the digests move with the format.

**Scope narrowed 2026-11-30: the realistic deformer figures are not this subsystem's.** The
concern entry asks that the workloads carry deformers *at declared counts, nesting depth, cage
resolution and joint counts* — and **no measurement exists to declare them from**.
[research/2026-11-26-puppet-corpus.md](../research/2026-11-26-puppet-corpus.md) counted
deformers only inside `nodes = parts + deformers + art_meshes`, and says plainly that node
counts are **not comparable across the two formats** because Cubism rigs almost everything
through deformer hierarchies while the corpus's inochi2d rigs do the same work with per-part
deformation bindings. Inventing figures here would put a number in a specification table with
nothing behind it, which is the defect the dimension table was corrected for at S3.

So: declare the deformer dimensions **provisionally, with that reason stated**, and record the
measurement as owed. The figures matter to S5 and S6, which measure against them; they do not
matter to a stored form that only has to round-trip.

**Done when:** `workloads-check.sh` and `fixtures-check.sh` are clean, every workload validates
and loads at major 2 carrying a cage and a chain deformer, the per-kind counter that shares no
code with the generator agrees with the dimension table, and the provisional rows name what
would replace them.

**Done.** Every generated workload validates, loads and reproduces its declaration, deformer rows
included; `TOOL-1`'s three rows pass. The figures declared, all **provisional** and all marked so
in [platform.md](../requirements/platform.md) with what would replace each:

| Row | Reference | Stress | What it rests on |
|---|---|---|---|
| Cages | 83 | 105 | the Nodes row's residue once the parts, composites and chain deformers are out of it — arithmetic, not a figure of its own |
| Chain deformers | 11 | 15 | one deformer in eight, rounded down: a chain rigs one long thin thing while a cage covers a region, so chains are the minority kind. Nothing measured one |
| Cage resolution | 4 × 4 | 8 × 8 | carried from the placeholder task 2 left in the generator, doubled for the stress column because no row of that column may fall back |
| Joints per chain | 4 | 8 | the format's floor is 2; a hair strand bends in a few places. Doubled for stress on the same ground |
| Deformer nesting depth | 3 | 4 | the arrangement `limits.rs` already describes in words — a cage over a region and a chain beneath it, *two or three*. Four times the stress figure is 16, which is what `DeformerNestingDepth` already is |

The corpus did not move: nothing in `crates/rigel-fixtures` changed, so
`scripts/fixtures-check.sh` regenerates the same bytes and `docs-check.sh`'s catalogue figure is
where task 5 left it. The workload digests all moved, which a reshaped tree makes certain.

Measured, for whoever sizes the next declaration: the install charge the stress workload now
carries is **25,615 operations against `InstallWork`'s 16,777,216**, and the reference workload's
is 8,462. `limits.rs` said *four orders of magnitude* and now says three — see *Contradicts
docs*.

### 7a. Fix the review's findings — `done`

Three reviews ran. The documentation findings are fixed and committed; the security sweep's new
checklist entries are in. **These are the code findings.**

**Blocking — both confirmed by running `rigel-validate` on hand-built files:**

1. **The link floor measures the wrong quantity.** `validate.rs`'s `link_length` subtracts at
   `f64` and narrows the result; evaluation narrows the coordinates **first** and subtracts at
   `f32`. Joints at `[1000.0, 0]` and `[1000.00001, 0]` are accepted and are the *same point* in
   `f32`, so the link evaluation divides by is exactly zero. **This is `DEG-1`'s own *evadable
   in a different spelling* failure, moved from the value to the origin** — and the function's
   own doc comment claims it measures in `f32` *because that is what divides by it*. Every
   existing check sits at or beside the origin, where both readings agree, so none can tell them
   apart: not the `1e-300` fixture, not the implementer's unit tests, and not the design-blind
   row, which was written against the earlier *coincident* wording.
2. **A binding targeting a node of an unfamiliar kind makes the whole file unopenable.**
   `Checks::references` and `part.mask` resolve against typed nodes only, while task 4b built
   `Checks::tree` over every stored entry and used it for parents and containment. This
   contradicts `UNK-1`, which is `[decided]`, the later-declared-version rule, and
   `decisions.md`'s *unrecognised data is preserved*.

**The same class as finding 1, found independently by the security sweep:** a cage's **extent**
and a joint's **length scale** are both checked as `is_finite() && <= 0.0`. `1e-300` passes,
narrows to zero in `f32`, and the cell size is what install divides by.

**Both reviewers independently found the install charge under-charges** where the unit of work
is not constant: a chain point's arc position is found by searching the polyline, so one charged
operation buys up to `ChainJointCount` projections; and the fill is per **component**, where the
charge is per binding. Over-charging is safe and under-charging is the hole.

**Also:** parent resolution does a linear `find` at every step up the ancestor chain, in two
walks — a 15 KB file inside every declared limit validates in **1.5 s**, measured, with the
stored array order as the lever. And an unrecognised node stored *before* a typed sibling comes
back *after* it, which breaks `EXT-7` and draw order. And `issue_identifier` panics on a
file-derived high-water mark at its maximum.

**Done when:** both blocking findings are fixed with fixtures that would have caught them —
**away from the origin** for the first — the divisor floors are consistent, and anything left is
declined in the handoff with a reason.

**Done. Every finding is fixed; none is declined.** The workspace is green, `fixtures-check.sh`,
`workloads-check.sh`, `docs-check.sh` and `allocation-bounded.sh` are clean, and `cargo clippy
--workspace --all-targets` is silent.

| Finding | What it is now | What catches it |
|---|---|---|
| 1. The link floor | `link_length` narrows each coordinate and subtracts in `f32`, which is the order `rigel-runtime`'s `rest_vertices` computes in | `rigged:chain-link-below-floor-off-origin`, a chain rigged a thousand units out whose first link is `1e-5` to a double and nothing at all in `f32`; and `validate.rs`'s `a_link_below_the_floor_away_from_the_origin_is_refused`, which carries the same spelling at three magnitudes and two axes |
| 2. A binding on an unfamiliar kind | A binding's `target` and a part's `mask` resolve against `Checks::tree`, and a binding whose target is of an unfamiliar kind is **inert**: no kind rule, no count rule, no grid rule | `rigged:future-minor-deformer-kind` now carries an ordinary `transform` binding on its `warp_deformer`; `validate.rs`'s `a_reference_to_an_entry_of_an_unfamiliar_kind_resolves_and_is_inert` |
| 3. The divisor floors | `cage-extent-positive` measures the **cell size**, `extent / (points − 1)`, narrowed first; `joint-length-positive` requires a scale normal and positive in `f32`. Both guard on [`finite`] so a value overflowing `f32` stays `numbers-finite`'s alone | `rigged:cage-extent-below-floor` and `rigged:joint-length-below-floor`, each with an accepted `…-at-the-floor` sibling; four unit tests |
| 4. The install charge | A point-pass under a **chain** is charged by that chain's joints, bounding the arc-length search; the back-substitution is charged per stored **component**, not per binding. Made sound rather than recorded as a constraint — both figures are closed forms over counts already read | `install_work.rs`'s `a_pass_under_a_chain_is_charged_by_its_joints` and `the_back_substitution_is_charged_per_component` |
| 5. Quadratic parent resolution | `refuse_deep_trees` and the install charge each index the stored tree once, by identifier; the depth walk's visited set is a `BTreeSet` | `decode.rs`'s `a_file_inside_every_limit_is_decided_quickly`, which decodes a puppet at the entry and depth limits with the spine stored after the leaves hanging from it |
| 6. Opaque sibling order | `OpaqueNode` carries `typed_siblings_before`, derived from the stored position at load, and `node_order` splices each entry back in at it | `rigged:future-minor-deformer-kind` now stores a typed sibling **after** the unrecognised kind, which `unk_5` catches; `save.rs`'s `an_unreadable_node_is_written_back_between_the_siblings_it_arrived_between` pins first, between, after and adjacent |
| 7. `issue_identifier` | Returns `Option<Id>`; `save_as` refuses with the new `SaveError::IdentifiersExhausted` and the mark is left where it was | `puppet.rs`'s `a_mark_with_nothing_left_to_issue_refuses` |

Measured, before and after, release build, `rigel-validate` on a 13.7 KB hand-built file inside
every declared limit — the entry limit in composites, the depth limit in a spine, every leaf
hanging from the spine's foot, the spine stored after the leaves: **1.67 s before, 0.14 s
after.**

The install charges the generated workloads carry, against `InstallWork`'s 16,777,216, with the
charge as it now stands: `probe` 3,726, `long-animation` 3,726, `reference` 50,991, `stress`
140,045. The stress figure was 25,615 under the old charge, so `limits.rs`'s note moves from
*three orders of magnitude less* to *two* — the charge rose, the file did not.

### 7. Review, route the handoff, move the plan on — `todo`

**Re-derive what is still implementer-written.** Tasks 1b and 2b already closed section M and
`DEG-1`'s cage rows by blind re-derivation, and both held. **One case is still open:**
`rigged:chain-link-below-floor`, the `1e-300` link. `deformation_degenerate.rs` was commissioned
against `DEG-1`'s *coincident* wording, which the link floor replaced afterwards — so its row
names the exact-coincidence fixture and **nothing design-blind names a sub-normal link**. That
case is the one distinguishing the floor from an equality rule, and it is covered only by an
implementer-written unit test and the corpus's expected-outcome check. The reviewer re-derives
it from `DEG-1` as it now stands.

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

*(task 2)*

- **`NodeKind::Cage` and `NodeBody::Cage(Cage)`**, replacing `MeshGroup` across `rigel-format`,
  `rigel-runtime`, `rigel-fixtures` and `rigel-workload`. A cage carries `rows`, `columns` and an
  `extent` and **no mesh and no rest points**; `Cage::points()` is the row-major product, and it
  saturates.
- **The rename took the comments, the schema, the fixture names and the READMEs** — not only the
  identifiers. `rigged:part-contains-mesh-group` and `rigged:physics-contains-mesh-group` became
  `…-cage`, and their files are deleted rather than left beside the new ones.
- **A `grid` on a `Binding`**, `Option<[u64; 2]>` — the rows and columns, never their product —
  read, validated, written back and round-tripped.
- **New validation rules**, each with a row in `schema/README.md`'s boundary table and a unit
  test. `cage-resolution-at-least-two` and `cage-extent-positive` are `DEG-1`'s cage rows and
  each has its own rejected fixture; `cage-binding-declares-its-grid` and
  `cage-binding-values-match-its-own-grid` are the two halves `format.md` asks of a cage
  binding.
- **`VAL-5` now derives staleness per binding kind.** On a cage it is the stored `grid` against
  the cage's resolution, so a re-grid preserving the product is stale and unmarked is invalid.
  The rule is the existing `binding-value-count-agrees-with-stale-mark`, both directions intact.
- **New load limits** — `CageRowCount`, `CageColumnCount` and `CageGridPointCount` — each with a
  row in `FIGURES` and **each with a just-over fixture in `JUST_OVER`**, so nothing went into
  `OWED`. A unit test asserts the product limit binds tighter than its two factors, the way
  `TotalKeyframeCount` already does against its own.
- **New fixtures, each refused by the rule or limit it was built for** and each verified through
  `rigel-validate`:

  | Fixture | Refused by |
  |---|---|
  | `rigged:cage-rows-below-two` | `cage-resolution-at-least-two` |
  | `rigged:cage-columns-below-two` | `cage-resolution-at-least-two` |
  | `rigged:cage-extent-nonfinite` | `numbers-finite` |
  | `rigged:cage-extent-nonpositive` | `cage-extent-positive` |
  | `rigged:cage-binding-count` | `cage-binding-values-match-its-own-grid` |
  | `rigged:cage-rows-over-limit` | `limit.cage-row-count` |
  | `rigged:cage-columns-over-limit` | `limit.cage-column-count` |
  | `rigged:cage-grid-over-limit` | `limit.cage-grid-point-count` |
  | `rigged:cage-regrid` | nothing — accepted, and reported stale |
- **`rigged` carries a deformation binding on its cage with its `grid`**, which the catalogue now
  requires, so cage-binding staleness has a subject.
- **The runtime derives a cage's rest grid** rather than reading one: regular, row-major, centred
  on the node's origin, from the closed form in `format.md`. Unit-tested, including the
  reflection property `CAGE-1` names.

*(task 3)*

- **`NodeKind::ChainDeformer` and `NodeBody::ChainDeformer(ChainDeformer)`**, stored as
  `kind: "chain_deformer"`. It carries `joints` and **nothing else** — not even an identifier of
  its own, because a chain deformer is a node and the node's identifier is the chain's. Each
  joint carries an `id` and a `position`; nothing stores a length, and nothing stores influence.
- **A part is a leaf.** `Part::chain_deformer` is gone from the type, `PART_KEYS`, the schema and
  the writer, so a 2.x file carrying one on a part is refused as unmarked data.
- **Containment, in both directions.** The declaration gains a chain-deformer row — contains any
  kind, **may not be the root** — and the chain deformer is added to what a cage and a composite
  may contain. `VAL-23` drives itself over the square of `NodeKind::ALL`, so the two newly
  forbidden pairs needed fixtures and the five newly permitted ones needed carrying in
  `rigged:containment-permitted`.
- **Two new validation rules**, each with a row in `schema/README.md`'s boundary table, unit
  tests, and a rejected fixture verified through `rigel-validate`:
  `chain-at-least-two-joints`, and **`chain-link-above-floor`** — the link floor, below.
- **`joints` is written as authored and never sorted.** `canonicalise` leaves it alone, which it
  already did by omission; what is new is that `rigged` now makes the omission *testable*, and a
  unit test in `save.rs` asserts the written bytes carry the authored order back.
- **`rigged` gained what the catalogue requires**: a chain deformer node under the cage holding
  **two sibling parts** — `hair` and the new `hair_highlight` — and joints whose authored order
  (81, 83, 82) differs from their identifier order, so a build that sorted `joints` is caught by
  `CHN-1` rather than passing it unchanged.
- **New fixtures**, each in the table under task 3 above, plus the standalone `chain-folded` and
  `one-cage-root` and the accepted `rigged:chain-insert`.
- **The runtime carries the kind without evaluating it.** A chain deformer owns no points, so it
  contributes no node span and no rest positions. **Nothing derives influence and nothing is
  displaced** — that stays S4c's.

*(task 4)*

- **`BindingKind::Joint` and `BindingValues::Joint(Vec<JointDrive>)`**, stored as
  `kind: "joint"`. A `JointDrive` is an `angle` and an `Option<f64>` `length`: the absence **is**
  the stored form of *not driven*, and there is no flag anywhere beside it. `angle` is required
  and always written; `length` is written only when driven.
- **A joint is resolvable.** `Checks` now carries a map from joint identifier to the chain that
  holds it and whether it is that chain's **last in authored order**, built once. Nothing
  resolves a joint by its position in `joints` ([I3](../invariants.md)).
- **Three new validation rules**, each with a row in `schema/README.md`'s boundary table, unit
  tests, and at least one rejected fixture verified through `rigel-validate`:
  - **`binding-target-kind-admits`** — *a binding's target resolving to something its kind
    admits*, **both halves of `format.md`'s sentence at once**, which closes the pre-existing
    defect task 3 found. A `deformation` binding on a composite, a physics node or a chain
    deformer is now refused; so is a `joint` binding on a node. Driven over
    `BindingKind::ALL` × every target kind in a unit test, so a kind added later arrives needing
    an answer.
  - **`joint-length-positive`** — `DEG-1`'s non-positive row. Written so `NaN` and the
    infinities fall to the finiteness walk alone, the split task 2 made for a cage extent.
  - **`joint-length-not-on-a-last-joint`** — `JNT-9`. An *angle* on a last joint stays legal,
    which is what makes the rule about the length.
- **`Checks::references` now asks only whether a binding's target names something the puppet
  carries**, a node or a joint. Whether it is the right sort of thing is the new kind rule's, so
  one defect names one rule.
- **The finiteness walk reaches a joint binding's `angle` and its `length`**, the two numbers
  the kind adds.
- **`rigged` carries two joint bindings on two joints of its one chain** — one driving an angle
  alone, one driving an angle and a length — on `body_lean`, the parameter the cage's bindings
  already read. Neither target's identifier equals its index in `joints`.
- **`BindingKind::ALL` and `BindingKind::as_str`**, mirroring `NodeKind::ALL`: one place for the
  stored token, and a basis for a check driven over the kinds. A new unit test holds the
  committed schema's binding-kind enum and its per-kind `values` branches against it.
- **The schema gained a `joint_drive` definition** and is now held against the reader's key set
  the way every other definition is.

*(task 4b)*

- **An unfamiliar **binding kind** is opaque material rather than a refusal.** `OpaqueBinding` —
  the entry's identifier, its `kind` token and the whole entry as canonical JSON text — sits in
  `Preserved` beside `opaque_nodes`. At a **later declared minor** the reader keeps it and never
  looks inside; at this version it is `enumerated-value-known`, as it always was. The reader's
  comment pointing at `docs/wip/s2-format.md`, a working document deleted at S2's merge, is gone
  with it.
- **The writer merges the two collections by identifier.** A binding this build cannot read is
  written back among the ones it can, in the collection's canonical order, exactly as it arrived
  — nothing re-formats its numbers.
- **`StoredKind`**, the inhabitants of a node's stored `kind` field: the kinds the format defines,
  and the unfamiliar one. The containment table is keyed on it and gains the row `UNK-5` asks
  for — **an unrecognised node kind contains any kind, and may not be the root** — so the answer
  is declared rather than inherited from a default nobody chose. `may_contain` and `may_be_root`
  keep their old signatures over `NodeKind` and are wrappers.
- **The validator sees the whole stored tree.** `Checks` carries every entry of `nodes`, the ones
  it reads and the ones it cannot, against the kind each declares and the parent each names. Two
  rules read it: a node beneath an unrecognised kind **resolves its parent** rather than being
  refused as dangling, and containment is checked on both sides of every pair. Nothing else does
  — reading an opaque entry for anything more would be interpreting a kind we have no code for.
- **The warning on open names the kind and enumerates what is beneath it** (`UNK-2`), by
  identifier, for a node kind and for a binding kind alike. The generic version-gap line is still
  there; this is beside it, which is what makes *which part of the rig is inert* answerable.
- **`NodeKind::as_str` and `NodeKind::from_token`.** One place for the stored token, which
  `docs/format.md` calls part of the wire contract — the reader's known-kind test, the writer's
  `kind` member and the schema check now all read it, where the reader and the writer each held
  their own list.
- **The tree-depth walk spans the whole stored tree**, opaque entries included — see *Traps*.
- **`crates/rigel-format/tests/unfamiliar_inhabitants.rs`**: one row per enumerated field the
  format defines, carrying what *inert* means for its unfamiliar inhabitant and the committed
  fixture that carries one, with an `OWED` table beside it. The two **kind** rows list the tokens
  their field admits, held against `NodeKind::ALL` and `BindingKind::ALL`, so a kind added later
  fails the walk until somebody states its answer here.
- **`rigged:future-minor-deformer-kind`** — an unknown deformer node kind inside `rigged`'s
  recognised cage, carrying a part, a composite and a physics node of its own, and a member of
  its own. **`rigged:future-minor-binding-kind`** — an unknown binding kind on that same cage,
  reading `body_lean`. **`rigged:binding-kind-unfamiliar`** — byte-for-byte the same binding at
  the current version, refused; the pair is `EXT-8`'s differential assertion over the kind field,
  and `crates/rigel-fixtures`' own differential test now carries that row.

*(task 5)*

- **`LimitKind::InstallWork` on a new `Basis::Work`**, and `crates/rigel-format/src/install_work.rs`
  — the closed-form charge it is checked against, in the one place the function lives. The charge
  has three terms: **point-passes**, which is `evaluation.md`'s *sum over deformers of the points
  beneath each* reindexed by point so one walk computes it; the **cubic fill factorisation** per
  two-dimensional parameter, over its derived grid's rows plus columns; and one **quadratic
  back-substitution per binding** reading such a parameter, because the factorisation is the
  parameter's and every binding shares it.
- **The charge is taken at the end of the decoder's `puppet`**, after the tree and the parameters
  are both read and before anything is installed. **Nothing is derived** — the counts are read and
  the closed form is evaluated. `install` cannot fail ([I4](../invariants.md)), so there is no
  refusal path once it starts, which is why this is a load limit and not an install check.
- **`LimitKind::DeformerNestingDepth`, enforced inside the existing tree-depth walk.** One walk,
  two limits, because they are two readings of one ancestor chain and a second walk could disagree
  with this one about what the tree is. An entry of an **unfamiliar kind** is walked *through* and
  never counted as a deformer: this build derives nothing for a kind it cannot read, so counting
  one would refuse a file for work nobody does — the mirror of the depth limit, which counts the
  entry because the entry is there.
- **`puppet::install_work_worst_case(levels, diagonal_keypoints)`**, and the three fixtures it
  builds: `install-work-worst-case`, its `:over` sibling **one keypoint further along the
  diagonal**, and `deformer-nesting-over-limit`. A compile-time `const` assertion in
  `crates/rigel-fixtures/src/puppet.rs` holds the pair against the limit with the nesting term
  counted, so an edit to either figure fails the build rather than the suite.
- **`rigged:joints-over-limit`** — `rigged`'s own chain extended rather than replaced, so its two
  `joint` bindings keep resolving and the file carries one defect. `ChainJointCount` leaves the
  completeness walk's `OWED` table with it.
- **`Puppet::stored_identifiers()`**, beside `Puppet::identifiers()` rather than widening it. The
  two answer different questions — *what this build reports* against *what the file contains* — and
  the validator's identity rules now read the second. `EXT-7`'s *no reported entity* is untouched:
  an opaque node and an opaque binding are still absent from `identifiers()`, still round-trip
  byte-identically, and removing one still changes no evaluated geometry and no draw order.
- **`rigged:future-minor-kind-dup-id` and `rigged:future-minor-binding-kind-above-mark`** — one
  subject each (a node, a binding) and one rule each, so the corpus carries the data the reopened
  rules run on ([concerns/data.md](../concerns/data.md)).

*(task 6)*

- **Deformer rows in [platform.md](../requirements/platform.md)'s dimension table**, every one
  of them marked **provisional** and each naming what would replace it: *Cages*, *Chain
  deformers*, *Cage resolution*, *Joints per chain* and *Deformer nesting depth*. A paragraph
  beneath the table states the one reason they share — the corpus counted deformers only inside
  the Nodes row and that row is not comparable across the two formats — and what each placeholder
  rests on instead.
- **`Dimensions` carries them**: `chain_deformers`, `deformer_nesting`, `cage_rows`,
  `cage_columns` and `joints_per_chain`. `Dimensions::deformers()` is the Nodes row's residue and
  `cages()` is now that less the chain deformers, so **the measured Nodes row still fixes the
  total** and only the split is declared.
- **Every generated workload carries both deformer kinds and validates and loads at major 2.**
  `probe`, `long-animation`, `reference` and `stress` each pass `rigel-validate` and
  `rigel_format::load`.
- **Deformers are laid out as columns exactly as deep as the declared nesting**, each column
  hanging off a composite, with a chain deformer at the foot of as many columns as the declaration
  asks for and cages above it. The composites keep the four-way tree they had. So the nesting
  depth is **built to** rather than discovered, and a part or a physics chain hangs beneath
  chains as well as cages.
- **New `Problem` variants**, every one arithmetic over the declared rows before a byte is
  written: a split leaving no cage, a nesting depth no arrangement reaches, a cage grid or a joint
  count below the format's own floor, and an empty chain-deformer or nesting figure.
- **The per-kind counter in
  [`workload.rs`](../../crates/rigel-format/tests/acceptance/workload.rs) gained a row for each**,
  computed over `rigel_format`'s loaded types: the chain-deformer count, the deepest deformer
  nesting walked out of the parent links, and the **set** of resolutions and of joint counts, so
  that a workload carrying two of either says which rather than merely disagreeing. It shares no
  arithmetic with the generator, and `compare` still destructures `Dimensions` with no `..`, so
  each new field had to be given a row to compile.
- **Unit tests in the generator** for the cage shape, the chain shape with every link above the
  floor, the nesting depth read back out of `puppet.json` as a stranger would, a chain beneath a
  cage, and each new refusal. `every_reference_resolves_by_identifier` now walks `joints` too, so
  a joint identifier is held to uniqueness and the high-water mark on this side as well.
- **`digests.txt` regenerated**; `scripts/workloads-check.sh` and `scripts/fixtures-check.sh` are
  both clean.

*(task 7a)*

- **`link_length` measures what evaluation measures.** Each coordinate is narrowed to `f32` and
  the difference taken there, which is the order `rigel-runtime`'s `rest_vertices` computes in:
  *a stored number becomes an evaluated one at the boundary, once*. The function's doc comment
  already claimed this.
- **`rigged:chain-link-below-floor-off-origin`** — the first fixture for this rule **away from
  the origin**, where the two readings can disagree at all. Two joints `1e-5` apart a thousand
  units out, which is one `f32` point.
- **A binding's `target` and a part's `mask` resolve against the whole stored tree**, as the
  parent reference and containment already did, and a binding whose target is of an unfamiliar
  kind is **inert** — `Checks::targets_an_unfamiliar_kind`, read by `binding_targets` and by the
  count and grid rules. The runtime already resolved such a target to nothing and attached it to
  no node, so inertness holds on both sides without an edit there.
- **`rigged:future-minor-deformer-kind` carries the two things a build can get wrong about an
  entry it preserves**: an ordinary `transform` binding pointed at the `warp_deformer`, and a
  recognised composite stored **after** it under the same cage.
- **The divisor floors are one rule each, measured where the division happens.**
  `cage-extent-positive` now measures `extent / (points − 1)` narrowed first — the cell size,
  which is what install divides by — and `joint-length-positive` requires a scale that is normal
  and positive in `f32`. Four fixtures: `rigged:cage-extent-below-floor` and
  `rigged:joint-length-below-floor`, each with an accepted `…-at-the-floor` sibling that keeps
  the rule from drifting into the rig-sanity threshold that is Studio's.
- **The install charge is sound where the unit of work is not constant.** A point-pass under a
  chain is charged by that chain's joints, which bounds the per-point search along the rest
  polyline; the back-substitution is charged per stored **component**, which is what
  `evaluation.md` fits. `install_work.rs` gained `per_point_cost`, `components_of` and a `Tree`
  index.
- **The two ancestor walks index the stored tree once.** `decode.rs`'s `refuse_deep_trees` builds
  a `BTreeMap<Id, (Id, bool)>` and its visited set is a `BTreeSet`; `install_work.rs`'s
  `point_passes` builds its `Tree` once rather than per node. Both are bounded by
  `LimitKind::NodeCount`, checked before either runs.
- **`OpaqueNode::typed_siblings_before`**, derived from the stored position at load and never
  written to a file: how many of that entry's typed siblings the file stored before it. The
  writer splices each opaque entry back in at it, so sibling order — which is draw order —
  survives a load and save whatever the arrangement.
- **`Puppet::issue_identifier` returns `Option<Id>`** and leaves the mark where it was on
  refusal; `save_as` refuses with the new `SaveError::IdentifiersExhausted`.
- **`crates/rigel-format/schema/README.md`'s boundary table** moves `cage-extent-positive` and
  `joint-length-positive` from *yes* to *partly*, with what the schema cannot say.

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

*(task 2)*

- **`rigged`'s cage is three by four**, not square. A square grid has no second factorisation of
  its point count that is a different shape, so a square cage could not carry
  `rigged:cage-regrid` at all — which is the fixture for the whole of `CAGE-6`.
- **The degenerate-cage and over-limit fixtures add a cage beside `rigged`'s** rather than
  breaking `rigged`'s own. `rigged` now carries a deformation binding on its cage, so changing
  that cage's resolution makes the binding's grid disagree too and the fixture carries two
  defects. The forbidden-containment fixtures already use this shape.
- **A non-finite extent is `numbers-finite` and not `cage-extent-positive`.** `DEG-1` asks for a
  fixture per defect naming the rule that fired, and `security.md` asks that every stored number
  be covered by the finiteness walk. Both are satisfied by letting the walk take finiteness and
  the cage rule take the sign; the sign check is written so `NaN` falls to the walk rather than
  to both.
- **`CageGridPointCount` is `Basis::Derived` at 16384, below the 65536 its two factor limits
  permit together.** An aggregate set at the product bounds nothing the factors did not — the
  lesson `TotalKeyframeCount`'s note already carries — and it sits under `VertexCount` so a cage
  binding's offsets meet the grid limit first rather than a mesh limit for a node with no mesh.
- **The runtime derives a cage's rest points now rather than leaving the cage at zero points.**
  The validator has to know a cage owns `rows * columns` points for `VAL-5` and `CAGE-8`, and the
  runtime's node spans require the rest positions to agree with that count — a cage at zero would
  make `pose.deformation(cage)` silently empty while the file carries one offset per grid point
  per keypoint. This is the cage's **own** geometry, read the way a part's mesh is; **nothing
  here derives influence or displaces anything**, which stays S4c's.
- **`rigged`'s cage binding reads `body_lean`**, the parameter the transform binding on that same
  cage already reads. The reason is in *Traps*.

*(task 3)*

- **The link floor is `(length as f32).is_normal()`**, measured on the difference of the two
  positions. `DEG-1` asks for *a normal positive number in the evaluation precision*, and
  evaluation precision is already pinned at `f32` by `VAL-18` and `validate::finite`. Normality is
  a stricter bound than *the reciprocal is finite* — `1.0 / f32::MAX` is subnormal, not zero — and
  it is the one the criterion names, so it is the one implemented. A unit test asserts a link
  **at** the floor is accepted, which is what keeps the rule from drifting into the rig-sanity
  threshold that is Studio's.
- **`rigged:chain-joints-coincident` keeps its name and carries exact coincidence**, and
  `rigged:chain-link-below-floor` is a **second** fixture for the same rule carrying a `1e-300`
  link. The acceptance module names the first; the second is the case that tells the floor apart
  from a rule written as equality, and neither name would be honest about the other's content.
  Two fixtures naming one rule is the cage resolution's precedent.
- **The chain deformer node keeps identifier 80**, the one the record on the part used to carry,
  and its joints keep 81–83. The reshape is then a move rather than a reissue, and `ID-4`'s
  high-water mark is untouched.
- **`rigged:chain-root` changes the root node's *kind*** rather than re-rooting the tree.
  Re-parenting would orphan the composite and the cage and the fixture would carry two defects. A
  chain contains any kind, so every child below stays permitted and the only thing wrong with the
  file is what it is rooted at.
- **The degenerate chains are added beside `rigged`'s own**, as the degenerate cages are. Cutting
  `rigged`'s chain down would leave it the parent of two parts, and the fixture would read as
  being about containment.
- **`superseded-part-deformer` now spells its identifiers as literals.** It was reading `CHAIN`
  and `CHAIN_JOINT_TIP`, which are `rigged`'s and move with it — the time bomb its own comment
  warns about, one indirection further out than the one task 1 guarded.
- **The non-finite joint position is `numbers-finite`, not the floor.** The link check skips any
  pair with a non-finite endpoint, so one defect names one rule — the split task 2 made between
  `numbers-finite` and `cage-extent-positive`, for the same reason.

*(task 4)*

- **`length` is `Option<f64>` per keypoint, not per binding, and a binding may drive one at some
  keypoints and not others.** `format.md` says *a `length` scale when the author drives one*,
  which reads as a property of the binding — so an all-or-none rule was considered and
  **rejected**: no criterion asks for it, nothing in `format.md` states it, and an absent length
  already has a defined meaning (the identity, `1`). The cost is that a file can spell a
  partially-driven length, which means the same as a fully-driven one carrying `1` where the
  absences are. Recorded under *Deferred* so it is a choice rather than an oversight.
- **`binding-target-kind-admits` is its own rule rather than `reference-resolves`.**
  `format.md` says a kind mismatch is *refused as a dangling reference is*, which settles the
  verdict and not the attribution. Two rules, because the two failures send a rigger to
  different places — *the thing you named is gone* against *the thing you named is not that sort
  of thing* — and because `VAL-12` asks a rejection to name the rule that fired.
- **What a `deformation` binding may target is read from `points_of`**, the one function that
  says which kinds own points, rather than from a second list of kinds. The kind rule and the
  count rule then cannot disagree about what a deformation binding drives.
- **`JNT-4`'s four fixtures were built as well as `DEG-1`'s two**, although only `DEG-1`'s were
  owed. `JNT-4` is a section-D stored criterion and task 4 is *done when section D's stored
  criteria pass*, and leaving its row `#[ignore]`d would have left a red-equivalent row with no
  task owning it. The two lists overlap — see *Contradicts docs* — so each `JNT-4` fixture
  carries its defect at the **other end** of the binding's values, making the files distinct and
  showing the check walks every entry rather than only the first.
- **The degenerate joint fixtures are `rigged`'s own binding, not an added one.** The degenerate
  cages and chains are added beside `rigged`'s because changing `rigged`'s carries a second
  defect with it; a length scale is read by nothing stored, so rewriting one is exactly one
  defect and an added binding would only be a second copy of the same shape.
- **`rigged`'s joint bindings read `body_lean`**, for the reason task 2's cage binding does:
  every other parameter is entangled with a variant or with the physics-anchor predicate, and
  `body_lean` already answers that predicate the same way through `B_BODY_TRANSFORM`.
- **Nothing in the runtime evaluates a joint binding.** It resolves to no node handle, so no
  node's binding list carries it; it gets no separable-extension fill, because a fill is derived
  for values a stage reads and stage 3 skips it. Both sites carry an arm saying so. Posing a
  chain is S4c's.

*(task 4b)*

- **An unfamiliar binding kind is opaque material, not a `BindingKind::Unfamiliar` variant.** The
  kind is what selects the shape of `values`, so there is no typed binding to build and no values
  to carry in one. Keeping the entry whole makes *contributes nothing, with no default and no
  guess* true **by construction** rather than by every reader downstream remembering an arm —
  there is nothing to mistake for the nearest known kind. It is also exactly the answer an
  unknown node kind already gets, so the two halves of section L are one mechanism.
- **`StoredKind` is a separate enum rather than a sixth `NodeKind` variant**, although the
  project's established shape for an unfamiliar inhabitant is a variant
  (`Interpolation::Unfamiliar` and its siblings). `NodeKind::ALL` means *the kinds the format
  defines*, `VAL-23` drives over its square, and a sixth member would demand a rejected fixture
  or a carried pair for every one of the new pairs plus a mechanical arm in every exhaustive
  match in the runtime and three acceptance files — for an inhabitant that never reaches
  `Puppet::nodes` at all. A unit test holds the two lists against each other, so a kind added to
  one cannot go missing from the other. **Touches `[proposed]`** — `format.md`'s *The node tree*.
- **An unrecognised node kind may not be the root.** `format.md` names a cage or a composite
  there, and an opaquely preserved entry is no reported entity — a puppet rooted at one carries
  no root this build can name, so `exactly-one-root` already refused it and the declaration now
  says so rather than leaving it to that accident. Section L asks what an unrecognised kind may
  *contain* and is silent on this. **Touches `[proposed]`** — flagged.
- **The warning enumerates every node beneath the unrecognised one, not only its children.** A
  composite beneath it carries parts of its own, and a streamer told only about the composite has
  not been told what is inert. It is also what `unk_2` asserts.
- **`rigged:binding-kind-unfamiliar` was added although no criterion names it.** The new rule's
  *unlicensed* branch is code this task wrote, and [concerns/data.md](../concerns/data.md) asks
  that a rule running only on data the corpus does not carry get a fixture that carries it. One
  defect, one rule, one offender, verified through `rigel-validate`.
- **`UNK-6` is a walk test rather than a shell script**, against its `script` tag. Its sharpest
  assertions are that a fixture **opens** at a later declared minor and that the warning **names**
  the kind, which means running a load and reading a report back; a script would have to re-parse
  the enums out of Rust source and shell out to the validator. `tests/limits_completeness.rs`
  made the same call for the same reason and its header says so.

*(task 5)*

- **The install-work figure is 16,777,216 operations**, where an operation is one point's influence
  derived under one deformer or one step of a sparse parameter's fill solve. Both are tens of
  nanoseconds, which is what makes one figure over the two meaningful, and the figure is therefore
  **under a second** of install work — far short of the minutes
  [concerns/performance.md](../concerns/performance.md) records and far above the stress workload's
  charge, which is four orders of magnitude below it. Derived from how long a person waiting on a
  stream will sit through, which is what `Basis::Work` means.
- **It is exactly 256 cubed, and that is load-bearing rather than tidy.** The dominant term is
  cubic, so the charge moves in jumps and a figure between two cubes has no file sitting *just*
  over it — `LIM-1`'s just-over fixture would be unbuildable and the kind would sit in `OWED` with
  no route out. A unit test holds the figure to a cube for that reason.
- **The deformer nesting cap is 16, on `Basis::Provisional` rather than `Basis::Work`.** `WORK-5`
  says the stress workload will declare its nesting depth and `WORK-9` adds the row, so this is a
  figure a dimension is coming for — which is exactly what `Provisional` marks. Keeping it off
  `Work` also keeps that basis meaning one thing: a figure stated in install operations.
- **The fill factorisation is charged for every two-dimensional parameter, not only the sparse
  ones**, although a complete grid skips the solve entirely. A bound has to hold for whatever the
  install pass does, and which parameters that pass skips is S4c's business rather than the
  reader's; charging them all costs an ordinary rig nothing, because an authored grid is small and
  the term is cubic in a small number. Over-charging is safe; under-charging is the hole.
- **The install charge is the last limit in the decoder**, because it is the only one computed
  from the rest. Everything else is checked as its collection is read; this one needs the tree and
  the parameters together.
- **The nesting limit fires before the install charge on any file over both.** Deformers are a
  subset of entries, so a deformer chain past its own cap is the smaller file and the more specific
  rejection. `deformer-nesting-over-limit` carries no parameter at all, so the install limit cannot
  stand behind it.
- **`stored_identifiers()` is a second enumeration and not a flag on the first.** A predicate
  parameter would make every caller decide which question it is asking, and the one place it is
  easy to get wrong — the validator — is the one place a wrong answer is silent.

*(task 6)*

- **The deformer dimensions are declared in `platform.md`'s table, provisionally, rather than
  left to the generator.** The alternative — keeping `CAGE_ROWS` and friends as generator
  constants, as task 2 left them — was rejected because
  [concerns/performance.md](../concerns/performance.md) asks that the workloads carry deformers
  *at declared counts, nesting depth, cage resolution and joint counts*, **asserted by a counter
  sharing no code with the generator**. A constant inside the generator is not a declaration and
  nothing independent can disagree with it.
- **The Nodes row still fixes the deformer total; only the split is declared.** `cages()` is the
  residue, so a chain-deformer row that grew without the cage row shrinking is impossible rather
  than merely wrong. The Nodes row is the one figure here with a measurement behind it and
  nothing new may move it.
- **The chain-deformer row is one deformer in eight, rounded down.** A placeholder, stated as
  one. The fraction says the thing that is actually known — a chain rigs one long thin thing
  while a cage covers a region, so chains are the minority kind — and nothing beyond that.
  Equalling the *Physics nodes* row was tried first and rejected: see *Tried and rejected*.
- **The stress column sits above the reference column on every new row**, because no row of that
  column may fall back and `stress_is_above_reference_on_every_row` enforces it — **not** because
  anything measured a larger rig. The table says so in the rows.
- **The nesting depth is built to rather than discovered**, which is what made the container
  layout change. Under the four-way tree the previous code used, nesting was whatever the
  deformer count happened to produce, and a declared figure that the tree merely happened to
  satisfy would stop being satisfied the next time a count moved.
- **A cage's extent and the spacing between two joints stay generator constants.** Neither is a
  quantity of work and neither has a row to satisfy; the format asks only that an extent be
  positive and a link be above the floor, and both are far above it. Had they been declared,
  every one would have been a figure with nothing behind it and nothing reading it.
- **The limits whose notes said *the table has no cage row* keep their figures and basis.**
  A provisional dimension is not a measurement, so there is still nothing to take four times
  (`LIM-4`), and moving `ChainJointCount`, `CageRowCount`, `CageColumnCount` or
  `DeformerNestingDepth` would move a just-over fixture and a `PROVISIONAL_*` constant with it.
  What changed is the notes, which had become false — see *Contradicts docs*.

*(task 7a)*

- **The install charge was made sound rather than recorded as a constraint on S4c.** Both terms
  are closed forms over counts the reader already has — a chain's `joints` and a binding's stored
  components — so neither needs the install algorithm that does not exist yet. Recording the
  constraint instead would have left a figure justified in wall clock resting on a promise about
  code nobody has written, which is the weaker of the two.
- **A chain's per-point pass is charged by its joint count and not by `log2` of it.** The
  logarithm is the figure a build that binary-searches the arc table would pay, and nothing says
  S4c must. Over-charging is safe and under-charging is the hole, so the bound is the linear
  search; a build that does better is simply under its charge. The cost is nothing an authored
  rig notices — `stress` charges 140,045 against 16,777,216.
- **A binding whose target is of an unfamiliar kind is checked for nothing beyond its own
  identity and finiteness.** Not *admitted as if it named a node*: this build does not know
  whether that kind owns points, what it drives or how many values a binding on it carries, so
  every count, grid and kind rule here would be a guess about a kind a later version defined.
  Inertness is also exactly what an unfamiliar **binding** kind already gets, which keeps the two
  halves of section L one mechanism.
- **The cell-size floor stays `cage-extent-positive` rather than becoming a rule of its own**, and
  the scale floor stays `joint-length-positive`. A rule token is a rejection a rigger reads, and
  *this cage's cells are too small to divide by* is the same complaint as *this cage has no
  extent* told at a different magnitude — the link floor already folds exact coincidence and a
  sub-normal link into one rule for the same reason. The detail line carries both figures.
- **`typed_siblings_before` counts typed siblings only.** Counting *all* stored siblings would
  make each opaque entry's position depend on where the other opaque entries landed, which is a
  constraint system rather than a splice; counting typed ones lets the writer walk a parent's
  typed children once and insert.
- **`issue_identifier` became fallible rather than the high-water mark becoming a load rule.**
  Refusing a file whose declared mark leaves nothing to issue would be a new validation rule, a
  new token, a boundary-table row, a `format.md` edit and a fixture — for a file no tool could
  edit anyway. The fallible issue is where the impossibility actually bites and is one call site
  in production code.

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

*(task 2)*

- **[deformation-acceptance.md](../requirements/deformation-acceptance.md)'s section H is in this
  subsystem's acceptance criteria and has no test.** The assignment above brought `DEG-1` into
  scope on 2026-11-30 — *refused at validation by a named rule, with its own rejected fixture*,
  which is stored-form work start to finish. `crates/rigel-format/tests/acceptance/deformation.rs`
  was commissioned before that and its header says H is excluded as needing evaluation, so
  **nothing design-blind asserts `DEG-1`**. The cage half is covered here by unit tests and by
  fixtures verified through `rigel-validate`, which is the implementer testing their own work —
  the thing `docs/testing.md` forbids and task 1b existed to stop. Tasks 3 and 5 hit this again.
- **[puppet-acceptance.md](../requirements/puppet-acceptance.md), `VAL-16`: "cages and composites
  are the kinds that contain".** True as far as it goes and it will be wrong at task 3: a chain
  deformer contains too. Worth a sweep for the same phrasing elsewhere once that kind lands.
- **[format.md](../format.md), *A cage*, is silent on the type of `rows` and `columns`.** It says
  *at least 2* and nothing about signedness or width. Read here as a non-negative whole number;
  a third-party writer emitting `3.0` is refused, which nothing in the document sanctions either
  way.
- **[format.md](../format.md), *A binding*, does not say where `grid` sits in the stored order.**
  It does not have to — members are sorted — but the sentence *also carries the `grid` it was
  authored against* reads as positional and is not.
- **[concerns/security.md](../concerns/security.md)'s entry — *a product of two file-derived
  counts in a sizing expression has its own limit check* — now has a subject and the script half
  is still owed.** `LimitKind::CageGridPointCount` is checked in `decode.rs`, but
  `scripts/allocation-bounded.sh` was not extended to flag an unchecked multiplication, and its
  own scope comment covers the decoder and the archive reader only — the runtime, where the
  install derivation will size from this product, is outside it. The entry beneath it
  (*every module that sizes an allocation from stored counts is inside the gate's scope*) is the
  same gap read from the other side.

*(task 3)*

- **[format.md](../format.md), *Validation* and *A chain deformer*: "no two adjacent joints
  coincident".** Both say it twice, as exact coincidence. `DEG-1` replaced that wording with the
  **link floor** on 2026-11-30 — a link of `1e-300` is finite, positive and not coincident, and
  its reciprocal overflows — and those two passages were not carried along. The build implements
  the floor, which is what the criterion asks for, so **the document is behind its own
  criterion** in two places. `rigged:chain-link-below-floor` is the file that fails a build
  written to the document's wording and passes one written to `DEG-1`'s.
- **The floor's distinguishing case has no design-blind test.** The degenerate module was
  commissioned against the *coincident* wording, so its row names
  `rigged:chain-joints-coincident` and nothing in `tests/acceptance/` names a sub-normal link.
  The `1e-300` fixture is covered by the corpus's expected-outcome check and by an
  implementer-written unit test — which is exactly the shape task 1b existed to stop. One
  design-blind row would close it.
- **[format.md](../format.md), *Validation*: "a binding's target resolving to something its kind
  admits — a `deformation` binding to a part or a cage" is not implemented.** A `deformation`
  binding on a composite or a physics node is accepted today: `points_of` returns `None` and no
  rule fires. That is **pre-existing** — it predates the cage and the chain alike — but a chain
  deformer widens the set of kinds it is wrong about. It belongs with task 4, which lands the
  other half of the same sentence (*a `joint` binding to a joint*). A unit test now pins the half
  that does hold, so a build that started comparing a chain against zero points fails loudly.
- **[puppet-acceptance.md](../requirements/puppet-acceptance.md)'s fixture catalogue does not
  list the new fixtures.** Nothing checks that it does — `catalogue.json` is generated from the
  builder and the suite reads that — so the document and the corpus can drift silently. This is
  not new with task 3, but task 3 adds twelve files to the gap.
- **[deformation-acceptance.md](../requirements/deformation-acceptance.md), `CHN-1`: the
  canonical-ordering check should exempt `joints` "by declaration rather than by omission".** It
  is still an omission. `canonicalise` sorts the collections it names and leaves everything else
  alone, so a collection added later inherits the exemption silently. The acceptance module says
  the same and reports it as a gap. Deferred, below, with the reason.
- **[format.md](../format.md), *The node tree*, is silent on the stored token for a chain
  deformer.** It names the kinds in prose — *part*, *cage*, *chain deformer* — and the other
  three tokens are settled by the corpus. Read here as `chain_deformer`, the `snake_case` of the
  sanctioned term, which is the rule `crates/rigel-fixtures/README.md` states for keys and not
  for kind values.

*(task 4)*

- **The assignment's *done when* contradicts [format.md](../format.md), and format.md was
  followed.** Task 4 was briefed as *a `joint` binding naming a joint that does not resolve is a
  stale binding rather than a load failure*, with *treating an unresolved joint reference as a
  load failure* listed as already ruled out. [format.md](../format.md) says the opposite twice:
  *every reference resolves, or is the reserved zero*, and, under *Stale bindings are a state*,
  **"A joint binding does not go stale."** The brief is also self-contradictory — it asserts
  both halves in the same paragraph — and [I3](../invariants.md) binds every stored reference to
  something the file contains. **The build refuses an unresolved joint target, under the
  existing `reference-resolves` rule and with no new rule and no fixture**, which is the
  reading that leaves every document and every criterion satisfied. Nothing in
  `tests/acceptance/` asserts either way, so this is a choice the owner can still reverse: it is
  one `if` in `Checks::references`.
- **[deformation-acceptance.md](../requirements/deformation-acceptance.md), `DEG-1` and `JNT-4`
  name different fixture sets for the same two defects.** `DEG-1` asks for *not finite* and
  *not positive*, two fixtures; `JNT-4` asks for zero, negative, non-finite and NaN, four. The
  corpus now carries six files for two rules. Neither criterion is wrong on its own and the
  overlap is unremarked in both.
- **[deformation-acceptance.md](../requirements/deformation-acceptance.md), `DEG-5` says a
  `joint` binding is *not in scope here* — and the design-blind module commissioned for `DEG-5`
  carries a row for one.** `deformation_degenerate.rs`'s
  `deg_5_a_joint_binding_value_count_is_refused_in_both_directions` names
  `rigged:joint-binding-count-surplus` and `…-deficit`, which `DEG-5`'s own text rules out as a
  duplicate of the generic rule. The row is left `#[ignore]`d and **no fixture was built for
  it**; an acceptance test is not an implementer's to edit. The behaviour it would assert does
  hold — a joint binding's count is judged against its parameter's keypoints by the existing
  rule, pinned by a unit test — so what is owed is a decision about the row, not code.
- **[puppet-acceptance.md](../requirements/puppet-acceptance.md)'s `rigged` catalogue row says
  "a `joint` **binding** driving one of those joints", singular.** `JNT-3` needs two — a joint
  whose length a binding drives and a joint whose length nothing does, in one puppet — so
  `rigged` now carries two, and the row wants widening. The same row still does not list any of
  the fixtures added since task 2, which task 3 already reported.
- **[format.md](../format.md), *A binding*, does not name the stored key for a joint binding's
  angle.** It spells `length` in backticks and writes *an angle* in prose. Read here as `angle`,
  the `snake_case` of the term — the same gap, and the same reading, as task 3's
  `chain_deformer` kind token. Changing it later is a format break.
- **[format.md](../format.md), *Validation*, still says "The format is at 1.1 and no file exists
  outside this repository's own fixtures".** Task 1 moved the build to 2.1 and did not carry
  that sentence. Harmless — the claim it supports, that no migration is owed, is still true —
  but it is the third place in that document carrying a superseded number.
- **`crates/rigel-format/schema/` still describes itself as format 1.1**, while describing
  format 2's cage, chain deformer and now `joint` binding. Every site is found by
  `grep -n '1\.1' crates/rigel-format/schema/`, plus `README.md`'s *a node's `kind` is one of
  four*, which the chain deformer falsified at task 3. **Not fixed here**,
  deliberately: the correct number depends on the 2.1-against-2.0 question that is
  still the owner's, and baking a `[proposed]` decision into the artifact a third party runs is
  worse than leaving it visibly stale. It is the schema's half of the same gap the first
  *Contradicts docs* entry records.
- **Section L's fixtures belong to no task.** `deformation.rs`'s `unk_1`–`unk_5` wait on
  `rigged:future-minor-deformer-kind` and `rigged:future-minor-binding-kind`, and no task in
  this file owes them, although **L is in the assignment's acceptance criteria**. `unk_4` would
  also fail against the current reader, which refuses an unfamiliar binding kind *at every
  declared version* — `decode.rs` says so and points at `docs/wip/s2-format.md` — so it is a
  format question and not only a missing fixture.

*(task 4b)*

- **[format.md](../format.md), *An unfamiliar value in a field this build knows*, does not know
  about the two **kind** fields.** It names five enumerated fields — a physics node's
  `output_source`, axis polarity, composition mode, a segment's interpolation, an animation's end
  behaviour — and its *What inert means is stated per field* table carries two rows. A node's
  `kind` and a binding's `kind` are enumerated fields the format defines, section L is
  `[decided]` about what inert means for each, and neither appears in that passage or that table.
  The build implements section L; **the document is behind its own criterion**, exactly as it was
  behind `DEG-1` at task 3. `tests/unfamiliar_inhabitants.rs` is that table in code until it is
  not.
- **[format.md](../format.md), *The node tree*: the containment table has no row for the
  unfamiliar inhabitant**, which `UNK-5` requires — *the containment table declares this answer
  for the unknown-kind case rather than leaving it to a default*. `containment.rs`'s table now
  has one, with *may not be the root* as this task's answer. The document's table wants the row
  and wants that answer confirmed.
- **[format.md](../format.md), *A binding*, says nothing about an unfamiliar binding kind**, and
  the reader refused one *at every declared version* citing `docs/wip/s2-format.md` — a working
  document deleted when S2 merged, so the question it recorded had nowhere left to be answered.
  The citation is gone and the behaviour is section L's. **`docs/wip/` must not be cited from
  `crates/`**, and three more such citations survive:
  `grep -rn 'docs/wip/s2-format.md' crates/` finds them in `rigel-format`'s `lib.rs` and
  `limits.rs` and in `rigel-fixtures`' README. Not fixed here — each points at a different claim
  and re-homing them is a documentation routing decision, not an implementer's.
- **[deformation-acceptance.md](../requirements/deformation-acceptance.md), `UNK-6`, does not
  parse literally.** *Every node kind and binding kind the format defines has an unfamiliar
  inhabitant* reads as one unfamiliar inhabitant per **kind** — per part, per cage, per
  `transform` — which is incoherent: a part has no unfamiliar inhabitant, the node-kind *field*
  does. Read here as one per enumerated **kind field**, which is what the two fixtures the
  catalogue names imply and what `docs/format.md`'s *one more inhabitant than it lists* says. The
  clause *so a kind added later cannot arrive without one* is implemented as the walk failing
  when `NodeKind::ALL` or `BindingKind::ALL` gains a member the table does not account for.
- **[deformation-acceptance.md](../requirements/deformation-acceptance.md)'s fixture catalogue:
  "`rigged:future-minor`'s shape with an unknown deformer node kind".** *Shape* is ambiguous
  between *declaring the same later minor* and *carrying `rigged:future-minor`'s own three
  unknowns as well*, and **the two readings are not interchangeable**: `unk_1`, `unk_2`, `unk_3`
  and `unk_5` each take the *first* node whose kind they do not know, so the second reading would
  hand them `rigged:future-minor`'s childless `warp_field` and `unk_1` would fail on *with nodes
  beneath it*. Read as the first. See *Assumptions*.
- **[concerns/ops.md](../concerns/ops.md)'s entry — *every node kind and binding kind the format
  defines has an unfamiliar inhabitant with a stated inert meaning, and a later-version file
  carrying one loads, round-trips byte-identically and warns naming it* — is satisfied** and can
  move from seeded to covered — the walk, `unk_3`'s byte-identical re-save, and the warning
  naming the kind cover it clause for clause.
- **`Puppet::identifiers()` does not enumerate opaque material**, so an identifier a node or
  binding of an unfamiliar kind carries is checked for neither uniqueness nor the high-water mark
  (`ID-1`, `ID-5`, [format.md](../format.md) — *Identifiers are integers, not UUIDs*). Pre-existing
  for nodes; this task gives it a second subject. **Not fixed deliberately**: `EXT-7` asserts an
  unknown kind is *no reported entity* and that function's own contract is *every piece "What a
  puppet is" lists*, so including them there would be answering one criterion by breaking
  another. The honest fix is a second enumeration, and which criterion it belongs to is not an
  implementer's call.
- **[puppet-acceptance.md](../requirements/puppet-acceptance.md)'s fixture catalogue still does
  not list the fixtures added since task 2**, now three more. Task 3 reported it; nothing checks
  it, because `catalogue.json` is generated from the builder and the suite reads that.

*(task 5)*

- **[format.md](../format.md), *Load limits*: "**The basis is `[open]`** — the existing bases are
  workload multiples and memory, and this is neither."** It is settled: the build carries
  `Basis::Work`, and the document still records the question and still says *nothing may assume
  either*. That sentence and the two options it offers want replacing by the answer. **Not edited
  here** — it is a `[proposed]` section and routing is not an implementer's.
- **[evaluation.md](../evaluation.md), *Install derivation*, states only one of the two terms.**
  *It is the sum over deformers of the points beneath each* is the whole of the function there,
  and [concerns/performance.md](../concerns/performance.md)'s entry adds a second that dominates
  it by four orders of magnitude — the sparse two-dimensional parameter's fill solve, cubic in rows
  plus columns. A build written from *Install derivation* alone would declare a bound the worst
  case walks straight past. The two passages want reconciling in the document that states the
  function.
- **[deformation-acceptance.md](../requirements/deformation-acceptance.md), `WORK-7`, names a
  quantity nothing declares: "the puppet-wide aggregate of stored deformer binding values".** The
  other five are now `LimitKind`s and this one is not. [format.md](../format.md) *Load limits* names
  it too — *as is the puppet-wide total of stored deformer binding values, which is on a `Memory`
  basis* — so both documents assert a limit the build does not have. **Deliberately out of scope
  here**: it is a `Memory` figure about what a file holds, not a `Work` one about how long it takes,
  and it wants the parse-tree arithmetic `TotalKeyframeCount` was set by. Reported under *Deferred*.
- **[format.md](../format.md), *Load limits*, says install work is *computed as a closed-form
  function of stored counts*, and the figure a cube is not a consequence of that.** Nothing in
  either document observes that a cubic charge moves in jumps, so `LIM-1`'s *every declared limit
  has a fixture just over it* is unsatisfiable for such a limit unless the figure is chosen to sit
  between the right two cubes. The build does choose it that way and a unit test holds it; the
  documents are silent on the constraint.
- **[concerns/security.md](../concerns/security.md)'s *A product of two file-derived counts in a
  sizing expression has its own limit check* does not reach this charge, and should not be read as
  if it did.** The charge multiplies file-derived counts — points by enclosing deformers, a grid
  span by itself twice — and **sizes no allocation**, so there is nothing for the gate to flag.
  What it does read is `Cage::points()`, whose product is already checked by
  `CageGridPointCount` in the decoder. The entry beneath it — *every module that sizes an
  allocation from stored counts is inside the allocation gate's scope* — is still the live one, and
  `install_work.rs` is outside the gate's declared scope by construction rather than by oversight:
  it allocates nothing.
- **[puppet-acceptance.md](../requirements/puppet-acceptance.md)'s fixture catalogue still does not
  list the fixtures added since task 2**, now six more. Reported by tasks 3, 4 and 4b before this
  one; nothing checks it.

*(task 6)*

- **`crates/rigel-format/src/limits.rs` said *the table has no cage row* and *the table has no
  chain-deformer row*, and after this task it does.** `ChainJointCount`, `CageRowCount`,
  `CageColumnCount` and `DeformerNestingDepth` each carried a note opening *no dimension:*
  followed by a claim about `platform.md` that adding the rows falsified. Every one now reads
  *no dimension that is a measurement*, with what the provisional row is and why it does not
  discharge `LIM-4`. The module header made the same claim twice — that a `Basis::Provisional`
  figure is one the table has **no row for**, and that a chain's joints has no dimension — and
  both are corrected. **Worked around by rewording, not by moving a figure**: see *Decisions*.
- **`limits.rs`'s `InstallWork` note said *the stress workload charges some four orders of
  magnitude less*, and it charges three.** Measured by generating the declaration and summing the
  same terms over the emitted file: the stress workload charges 25,615 operations against a limit
  of 16,777,216, a ratio of about 655. It was already an overstatement before this task — the
  shallower nesting the old layout produced charged less still, so the gap was wider, not
  narrower — and the deeper columns here have not come close to closing it. The note now says
  three and says where the figure came from.
- **[performance.md](../concerns/performance.md)'s entry asks for declared figures that no
  measurement exists to declare.** *The generated reference and stress workloads contain
  deformers at declared counts, nesting depth, cage resolution and joint counts* reads as though
  the dimension table already carried them; it did not, and
  [the corpus research](../research/2026-11-26-puppet-corpus.md) says plainly that nothing
  measured could. The entry is satisfiable only with placeholders, which is what the narrowing of
  this task recorded and what the table now says in the rows themselves. **The entry is not
  wrong, but it reads as though the figures were available.**
- **[platform.md](../requirements/platform.md)'s *the stress sits above the largest rig measured
  on every dimension* is now vacuous for some of its rows.** Nothing measured a rig on the
  deformer dimensions at all, so there is no largest to sit above. The sentence is left as it
  stands — it is true of every row that was measured — and the new rows say in their own cells
  that they are not.
- **[puppet-acceptance.md](../requirements/puppet-acceptance.md)'s fixture catalogue is still
  short of the fixtures added since task 2**, unchanged from what tasks 3, 4, 4b and 5 reported.
  This task added none, so the `docs-check.sh` catalogue figure did not move in either direction.
- **`docs/research/2026-11-26-puppet-corpus.md` still says *mesh groups*.** Task 2's *done when*
  was that no occurrence survives in `crates/` or `docs/`, and one does, in *Where the comparison
  is loose* — the paragraph this task's whole justification rests on. [vocabulary.md](../vocabulary.md)'s
  rename rule says a rename takes every document. **Not fixed here**: a dated research record is
  not this task's to edit and the routing is the main session's. It is one word, to `cages`, and
  nothing reads the file mechanically. The paraphrase written into `platform.md` says *cages*.

*(task 7a)*

- **[format.md](../format.md), *Validation*, on the cage extent and the joint length scale.** Both
  are stated as *strictly positive*, and strict positivity is not the property either quantity
  needs: what install divides by is the **cell size** and what the arc-length parameterisation
  divides by is the **scaled link**, and a value positive as a double can be zero in both. The
  code now reads the way `DEG-1`'s link-floor clause does — *a normal positive number in the
  evaluation precision* — and `format.md`'s two sentences are behind it. Same shape as the floor
  that replaced *coincident*, in the two places that replacement did not reach.
- **[format.md](../format.md), *Canonical serialisation*: *order among siblings is draw order*,
  against what the writer could do.** The document states the rule and nothing recorded the one
  piece of information needed to keep it across a load — where an entry of an unfamiliar kind sat
  among its siblings. `EXT-7` asks the same thing from the other end. Fixed here; the documents
  were right and the code was not.
- **[format.md](../format.md) on the high-water mark**: *a tool writing a puppet takes it from the
  file it read*. Taken literally and correctly, that makes the mark file-derived, which is exactly
  what made `issue_identifier`'s assertion — *a puppet has not issued 2^64 identifiers* — a claim
  about this build rather than about the file. Nothing in `format.md` is wrong; what is missing is
  any statement of what a tool does when the mark leaves nothing to issue. This build refuses the
  save.
- **[puppet-acceptance.md](../requirements/puppet-acceptance.md)'s fixture catalogue is short of
  five more fixtures**, each added here:
  `rigged:chain-link-below-floor-off-origin`, `rigged:cage-extent-below-floor`,
  `rigged:cage-extent-at-the-floor`, `rigged:joint-length-below-floor` and
  `rigged:joint-length-at-the-floor`. `docs-check.sh` reports them rather than failing, as it does
  for the rest of the declared debt. Routing is the main session's.
- **`crates/rigel-format/schema/README.md` claimed the schema carried `cage-extent-positive` and
  `joint-length-positive` in full.** It did, for the rule as it then was. A schema has no bound
  that says *normal in another precision* and none that relates an extent to a resolution, so both
  rows are now *partly* and say what is missing. Fixed in place — that file is in `crates/`.
- **[evaluation.md](../evaluation.md), *Install derivation*, states the three terms and not what a
  term's unit costs.** Its first term is *the sum over deformers of the points beneath each*,
  which reads as an operation count; its own earlier section says a point beneath a chain is
  found by *its position along the rest polyline in arc length*, which is a search. Nothing
  contradicts, but the bound a reader builds from the three-term list alone under-charges a chain
  by its joint count — the second time that document's *a build written from that alone declares
  a bound the worst case walks straight past* has been true of it. Worth a sentence there saying
  the terms are work and not content.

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

*(task 2)*

- **Adding a binding to `rigged` is not a local change, and this cost most of the debugging.**
  `crates/rigel-runtime/tests/acceptance/animation.rs`'s `moves_a_physics_anchor` reads *a
  binding on a node at or above a physics node* as *a binding that moves that node's anchor*,
  and uses it to choose which branch `TRACK-2` asserts. `rigged`'s cage is an ancestor of its
  physics node, so putting the new cage binding on `head_turn` made that predicate true while a
  **deformation** binding moves no transform and so no anchor — and `TRACK-2` failed on the
  wrong branch. Putting it on `mouth_open` instead failed differently: `rigged:layered` adds a
  keypoint to that parameter, so the binding's value count stopped matching. It reads
  `body_lean`, whose transform binding already targets the cage, so every predicate's answer is
  unchanged. **The predicate becomes right in S4c**, when a deformer displaces descendant
  origins, so do not "fix" it here.
- **A non-finite number cannot be written through `serde_json`.** `json!(f64::INFINITY)` is
  `null`, silently. `rigged:cage-extent-nonfinite` goes through `Doc::raws` and the literal
  `1e400`, the way the other infinity fixtures do, and its test reads the bytes rather than a
  parsed tree.
- **A deformation binding's offsets are bounded by `VertexCount` in the decoder**, whatever the
  target kind, because the reader has no target to look at. The cage's own limits fire first on
  a file that declares a `grid`, and `VertexCount` is what stands behind one that does not.

*(task 3)*

- **`VAL-23` is driven over the square of `NodeKind::ALL`, so adding a kind is nine new
  obligations, not one.** Two forbidden pairs need their own rejected fixture, five permitted
  ones need carrying in `rigged:containment-permitted`, and the two remaining come free from
  `rigged`. The failure is a clear panic naming the pair, but only after the two `match`
  statements in `tests/acceptance/validation.rs` are given an arm — and those are in an
  acceptance file, where the mechanical arm is allowed and the assertion is not.
- **`Expect::Rejected` alone does not check *which* rule fired.** The corpus check asserts only
  accepted-or-rejected, so a fixture refused by a neighbouring rule still passes it. Every new
  rejected fixture here was run through `rigel-validate` by hand and the rule read off; the table
  under task 3 is that output.
- **The predicate `moves_a_physics_anchor` rests on did not fire this time**, and the reason is
  worth knowing: task 3 adds a node but no binding. `rigged`'s chain sits under the cage and is
  **not** an ancestor of the physics node, so *a binding on a node at or above a physics node*
  is unchanged. Task 4 adds a `joint` binding and should check this again before assuming it is
  safe. **The predicate becomes correct in S4c** — do not fix it before then.

*(task 4)*

- **The physics-anchor predicate did not fire, and the reason is worth keeping.**
  `crates/rigel-runtime/tests/acceptance/animation.rs`'s `moves_a_physics_anchor` walks the tree
  from each physics node and compares each ancestor's identifier with `binding.target`. A
  `joint` binding's target is a **joint** identifier, which is never a node identifier, so the
  predicate is false for one whatever parameter it reads — and `body_lean` already answers it
  *true* through the cage's transform binding, so no answer moved. Task 5 and S4c should check
  it again rather than assume: **the predicate becomes correct in S4c**, and must not be
  "fixed" before then.
- **A new binding kind is nine obligations, not one**, the way `VAL-23` makes a node kind
  twenty-five. The kind rule's unit test is driven over `BindingKind::ALL` × every target kind,
  and `BindingValues` is matched exhaustively in the runtime and in three acceptance files —
  where the arm is mechanical and the assertion is not, which is task 3's precedent.
- **`json!(f64::INFINITY)` is `null`, silently**, and a bare `NaN` is not JSON at all. Both
  non-finite joint fixtures go through `Doc::raws` and a literal. The `NaN` one is refused as
  `malformed-json` rather than `numbers-finite`, exactly as `rigged:nan` is — `JNT-4` asks only
  that it be refused, so this is fine, but a reader expecting a rule name will not find one.
- **A joint binding's target had to be let past `reference-resolves` before anything else could
  work.** `Checks::bindings` resolved its target in `self.nodes` and `continue`d when it was not
  there, so every joint-binding rule would have been silently skipped and every joint target
  would have been reported as a dangling reference. Both sites now ask about nodes **and**
  joints.

*(task 4b)*

- **The tree-depth walk stopped at a node of an unfamiliar kind, and letting its children load
  opened the hole.** `refuse_deep_trees` walked parent links through `nodes` alone, so a tree
  alternating a kind we know with one we do not read as a stack of depth-one trees. Before this
  task the children of an opaque node were refused as dangling parents and the shape was
  unreachable; `UNK-5` makes it the point of the fixture. The walk now spans the whole stored
  tree, and a unit test builds an alternating chain one past `TreeDepth` — **it passes against
  the old walk**, which is what makes it worth keeping.
- **`scripts/allocation-bounded.sh` scans `decode.rs` and `archive.rs` whole, `#[cfg(test)]`
  included, and flags any `.collect()` in a function with no `within(..)` in it.** A helper
  collecting over a compile-time constant is a finding there, and so is a two-line
  `Vec<(Id, Id)>` built from two already-bounded slices. Neither is a real unbounded allocation
  and neither belongs in `ALLOWED`, which the script's own header says is for a claim somebody
  checked. The way through is to not allocate — an iterator `chain` over the two slices — and to
  keep test-only helpers out of the scanned files.
- **The acceptance rows find the unrecognised node with `find`, so they read the *first* node
  whose kind they do not know.** `rigged:future-minor-deformer-kind` therefore carries exactly
  one, and a later variant adding a second would quietly point `unk_1`, `unk_2`, `unk_3` and
  `unk_5` at the wrong node rather than failing loudly.
- **An opaque binding cannot be permuted, and `canonicalise` permutes binding values.** When a
  parameter's keypoints sort, every typed binding on it has its `values` permuted to match;
  an opaque one is bytes and is left as it stands. `rigged`'s keypoints are already canonical so
  nothing moves, but a later-minor file whose keypoints arrive out of order **and** which carries
  an unfamiliar binding on that parameter would be written back inconsistent. No criterion covers
  it and no fixture carries it; noted so it is a known edge rather than a surprise.
- **The physics-anchor predicate did not fire, again.** This task adds no binding and no node to
  `rigged` itself — both new fixtures are variants — so
  `crates/rigel-runtime/tests/acceptance/animation.rs`'s `moves_a_physics_anchor` sees exactly
  what task 4 left it. **It becomes correct in S4c** and must not be "fixed" before then.

*(task 5)*

- **A node identifier colliding with a texture's is invisible until the validator runs.** The first
  `install-work-worst-case` numbered its cages from `N_ROOT`, and the sixteenth landed on `T_FACE`.
  The fixture was refused by `identifiers-unique` and the install charge was never reached — a
  just-over fixture testing nothing, which is exactly what `rigel-validate` is run by hand to
  catch. A standalone fixture numbering nodes from a base must clear every other block `rigged`
  uses, textures included.
- **The physics-anchor predicate did not fire, and this time the reason is that nothing touches
  `rigged`'s tree.** `rigged:joints-over-limit` adds joints, which are not nodes; the identifier
  fixtures add an opaque node and an opaque binding, neither of which reaches
  `Puppet::nodes` or `Puppet::bindings`. So
  `crates/rigel-runtime/tests/acceptance/animation.rs`'s `moves_a_physics_anchor` sees exactly what
  task 4b left it. **It becomes correct in S4c** and must not be "fixed" before then.
- **The charge is in the hundreds for the nesting half and the millions for the parameter half**,
  which is counter-intuitive and worth knowing before sizing a fixture. Nesting to the cap with a
  quad beneath buys 544 operations; a diagonal of 128 keypoints buys 16,777,216. *Deformers nested
  to the declared cap with every vertex beneath all of them* is the shape the criteria name, and it
  is nowhere near the expensive case.

*(task 6)*

- **The container layout decides the nesting depth, and nesting depth is what multiplies two
  different costs.** Before this task the containers were one four-way tree, so the deformer
  nesting a workload reached was a by-product of the deformer count and sat at two or three by
  accident. Both the install charge and the per-frame point-passes are linear in it, so a change
  to the container branching is a change to every figure measured against these files — and
  nothing would have said so. The columns make it a declared input instead; a future change to
  the layout has to keep reaching the declared depth or
  `the_deformer_columns_reach_the_declared_nesting_depth` fails.
- **The install charge rises with the nesting depth and nobody is watching it.** Deepening the
  columns from an accidental two to a declared three and four roughly doubled the stress
  workload's charge. It is still three orders of magnitude inside the limit, so nothing failed —
  but a declaration raising the nesting row is the way a generated workload first stops loading,
  and the failure would be a limit rejection in the acceptance suite with nothing pointing at the
  dimension that caused it. The figures are in *Contradicts docs* so the next reader has a
  baseline.
- **A joint identifier is drawn from the same counter every other entity uses, and
  `every_reference_resolves_by_identifier` was not walking `joints`.** The generator was
  therefore emitting identifiers that only the validator was checking for uniqueness and the
  high-water mark — the same hole task 5 closed on the reader's side, open here on the writer's.
  Nothing was wrong with the output; what was missing was anything on this side that would have
  noticed.
- **A `debug_assert` and an unused binding will pass `cargo build` and fail `clippy`.** The
  column arithmetic went through several shapes and left both behind; `cargo clippy --workspace
  --all-targets` is what named them, not the compiler.

*(task 7a)*

- **Every existing check of the link floor sat at or beside the origin, where the two readings
  agree.** The `1e-300` fixture, both implementer-written unit tests and the design-blind row all
  did, so three independent checks tested one spelling and the spelling none of them tested is the
  one a stranger's writer produces by rigging away from zero. A fixture that passes before the fix
  tests nothing; the useful question about any precision rule is *where would the two readings
  have to disagree*, and then whether anything is there.
- **The stored array's order is a lever an attacker chooses for free.** The depth walk's cost was
  entries × depth × entries only because a parent was found by scanning, and a spine stored
  **after** the leaves hanging from it makes every scan run to the end: 0.27 s one way and 1.67 s
  the other, same file. Any walk that resolves by scanning has this shape, and the file that shows
  it is small enough to be unremarkable.
- **A timing assertion needs the unfixed figure measured on the same build**, or the bound is a
  guess. The indexed walk decodes the worst-case tree in about 0.7 s on an unoptimised build and
  the scan-per-step took about 6.7 s on the same one; the test's three-second bound sits between
  them with room on both sides. Measuring only the fixed side would have produced a bound either
  too tight to be stable or too loose to catch anything.
- **An `#[test]` attribute written *above* a doc comment compiles and runs, and warns.** `cargo
  build` says `duplicate_macro_attributes` and nothing fails; the test still runs. Worth reading
  the warning rather than the error.
- **`(x as f32)` of a value that overflows single precision is infinite, and `is_normal()` is
  false for it** — so a floor written as *normal* fires on an overflowing value too, and names the
  defect twice alongside `numbers-finite`. The guard is the module's `finite`, which is already
  *finite in both precisions*, and not `f64::is_finite`. The existing sign checks did not have
  this problem because `1e300 <= 0.0` is false.

**Assumptions:**

- That section M's acceptance tests being implementer-written is acceptable for now, flagged
  rather than blocking. If it is not, they are four tests to re-derive and the fixture stands.
- *(task 2)* That `DEG-1`'s cage rows being covered by implementer-written unit tests is
  acceptable for now, on the same terms. Commissioning section H design-blind would re-derive
  them.
- *(task 2)* That the cage figures in `rigel-workload` — a four-by-four grid at 400 by 400 —
  stand until task 6. `platform.md`'s dimension table has no cage row, so there is nothing to
  derive them from, and choosing what the budgets are stated against is a dimension question.

- *(task 3)* That `rigged:chain-link-below-floor` being covered only by an implementer-written
  unit test is acceptable for now, on the same terms as the two assumptions above. One
  design-blind row against the floor's own wording would close it.
- *(task 3)* That the `chain_deformer` kind token is right, per *Contradicts docs*. Nothing in
  `format.md` states it, and changing it later is a format break.

- *(task 4)* That **refusing an unresolved joint target** is right and the assignment's *done
  when* is wrong, per the first *Contradicts docs* entry for task 4. Reversible in one `if`, and
  no fixture or criterion rests on either answer.
- *(task 4)* That the stored key for a joint binding's angle is **`angle`**, per *Contradicts
  docs*. Nothing in `format.md` states it, and changing it later is a format break — the same
  assumption task 3 left for the `chain_deformer` kind token.
- *(task 4)* That `length` being per keypoint rather than per binding is acceptable, so that a
  partially-driven length is expressible and means the same as a fully-driven one carrying `1`
  where the absences are. See *Decisions* and *Deferred*.

- *(task 4b)* That `UNK-6` means one unfamiliar inhabitant per enumerated **kind field** rather
  than per kind, and that *`rigged:future-minor`'s shape* means *declaring that later minor*
  rather than *carrying its unknowns too*. Both in *Contradicts docs*, both reversible — the
  second by one line in the fixture builder, the first by rewriting the walk's rows.
- *(task 4b)* That the walk in `tests/unfamiliar_inhabitants.rs` being implementer-written is
  acceptable, on the same terms as the three assumptions above. `UNK-6` is tagged `script`, which
  puts it outside `tests/acceptance/` and so outside what `acceptance-planner` commissions — but
  it is still a criterion checked by the person who implemented it.
- *(task 4b)* That the kind tokens `warp_deformer` and `warp` are fine as the fixtures' spelling.
  Nothing may read them, so unlike `chain_deformer` and `angle` this is not a format decision —
  but `tests/unfamiliar_inhabitants.rs` asserts the warning contains `warp`, so renaming them
  means renaming that needle.

- *(task 5)* That an **operation** is a usable unit over both terms — one influence derivation and
  one solve step costing about the same. Neither has been measured, because neither is written:
  stage 6 is S4c's. If they diverge by an order of magnitude the figure moves, and moving it moves
  `INSTALL_WORK_DIAGONAL_KEYPOINTS` with it — the `const` assertion in `rigel-fixtures` is what
  makes that a build failure rather than a silent one.
- *(task 5)* That charging the fill factorisation for **every** two-dimensional parameter is right,
  per *Decisions*. Reversible in one `if` over whether the stored keypoints fill the derived grid,
  and the only cost of the current reading is that a complete grid is charged for work it will not
  do.
- *(task 5)* That `install-work-worst-case` and its `:over` sibling being **implementer-written**
  is acceptable, on the same terms as the assumptions above. `work_1` itself is design-blind and
  names both fixtures; what an implementer chose is what they contain.

- *(task 6)* That **a provisional dimension row is still *no dimension* for `LIM-4`'s purposes**,
  so the deformer limits keep `Basis::Provisional` and their figures. The alternative reading —
  that a declared row is a row whatever its provenance — would make `DeformerNestingDepth`
  exactly conformant at its current 16 (four times the provisional stress figure of 4) and would
  require moving `ChainJointCount`, `CageRowCount` and `CageColumnCount` down by an order of
  magnitude, each with its just-over fixture and `PROVISIONAL_*` constant. Reversible, and
  nothing rests on it today.
- *(task 6)* That the **placeholder figures themselves** are acceptable as placeholders. Not one
  of them is a measurement and the table says so in every row; what a measurement would replace
  is named per row. If any of them is thought to describe a real rig, it does not, and that is
  the point of the marking rather than a defect in it.
- *(task 6)* That **a chain deformer with no binding on any of its joints** is what a workload
  should carry for now. The workloads' bindings are still `deformation` on parts and `transform`
  on nodes; nothing reads a joint. See *Deferred*.

*(task 7a)*

- That the four lines changed in `crates/rigel-format/tests/acceptance/identity.rs` are an
  acceptable touch of a design-blind file. `issue_identifier` returning `Option<Id>` makes them
  not compile; each gained `.expect("the mark has room")` and **no assertion changed** — the
  surrounding `assert_ne!(issued, Id::NONE)` and the retired-identifier check are untouched. If
  that is not acceptable, the alternative is refusing the exhausted mark at load as a new
  validation rule, which is a `format.md` edit and a fixture.
- That `components_of` reading a binding's **stored** values, rather than resolving its target, is
  the right side to take the component count from. A stale or empty binding charges less than a
  full one; it also fills less. Resolving the target would mean deciding what a node of a kind
  this build cannot read owns, which is the thing finding 2 exists to stop.
- That a three-second wall-clock bound is a stable gate on a build machine slower than this one.
  It is roughly four times what the fixed walk costs here unoptimised.

**Deferred:**

- **Distinguishing *older* from *newer* in the version refusal.** No criterion asks for it. Noted
  above under *Contradicts docs* so it is a choice rather than an omission.
- *(task 2)* **Extending `scripts/allocation-bounded.sh` to flag an unchecked product**, and
  widening its scope past the decoder. Both are `script` entries in
  [concerns/security.md](../concerns/security.md) and both want a planted-violation self-test,
  which is a gate change rather than a format change. The limit itself is in place and checked.
- *(task 2)* **The cage's resolution as a declared workload dimension.** Task 6's.
- Everything the assignment's *Out of scope* lists, unchanged.

- *(task 3)* **Making the `joints` ordering exemption a declaration.** `CHN-1` asks for one and
  the honest mechanical form is a table `canonicalise` *reads*, which is a restructuring of the
  writer's ordering pass rather than a constant beside it — a constant nothing consults is
  decoration that goes stale exactly as silently as the omission does. Better done when task 6
  and S4c add collections. Reported above.
- *(task 3)* **The kind rule for a `deformation` binding's target.** Task 4's, with the other
  half of the same sentence. Reported above.
- *(task 3)* **A fixture for a 2.x file carrying `chain_deformer` on a part.** It would be a
  second fixture for `unmarked-data`, which already has one, and `superseded-part-deformer`
  covers the shape at the version that wrote it. Noted so it is a choice rather than an omission.
- *(task 3)* **`LimitKind::ChainJointCount`'s just-over fixture.** Still in the completeness
  walk's `OWED` table with its reason, unchanged by this task.

- *(task 4)* **A rule that a joint binding drives a length at every keypoint or at none.** The
  conditional member `format.md` names is *a `length` scale when the author drives one*, and
  driving is a property of the binding — so a mixed one is arguably ambiguous. No criterion
  asks for the rule, an absent length already means the identity, and the rule would need a
  fixture and a name of its own. Reported above so it is a choice.
- *(task 4)* **`rigged:joint-binding-count-surplus` and `…-deficit`.** The `DEG-5` row naming
  them contradicts `DEG-5`'s own text, which puts a joint binding out of that criterion's scope.
  The row stays `#[ignore]`d and the decision is the owner's or the reviewer's.
- *(task 4)* **Correcting the schema's *format version 1.1*.** Reported above with the reason:
  the right number is a `[proposed]` decision still with the owner.
- *(task 4)* **Section L's `rigged:future-minor-deformer-kind` and
  `rigged:future-minor-binding-kind`.** No task owes them, `unk_4` needs a format answer as well
  as a fixture, and building them would have been a task of its own. Reported above.

- *(task 4b)* **`UNK-1`'s and `UNK-4`'s evaluated-geometry clauses.** *Geometry equals its rest
  geometry* and *identical to the same puppet with that binding absent* need the deformer
  evaluation pass. S4c's, as the assignment says. The committed rows are already split along that
  line, so nothing is left ignored for it.
- *(task 4b)* **A fixture for an unknown **node** kind at the *current* version.** The unlicensed
  branch of the node-kind rule has none — `rigged:binding-kind-unfamiliar` now covers the binding
  half and nothing covers this one. Pre-existing and untouched by this task; it is one
  `c.variant` and belongs with whoever next sweeps [concerns/data.md](../concerns/data.md).
- *(task 4b)* **Opaque nodes and opaque bindings in `Puppet::identifiers()`.** Reported above with
  why it is not an implementer's call.
- *(task 4b)* **A row for an unfamiliar composition mode** in the walk's covered table. It sits in
  `OWED` with its reason: the field's only reader is S4c's composition pass.

- *(task 5)* **A limit on the puppet-wide total of stored deformer binding values.** `WORK-7` and
  [format.md](../format.md) both name it and nothing declares it — reported above. It is a `Memory`
  figure about what a file holds rather than a `Work` one about how long it takes, and setting it
  means the parse-tree arithmetic `TotalKeyframeCount` was set by, which is a task rather than a
  line.
- *(task 5)* **Charging the per-component multiplier on the back-substitution term.** A binding's
  component count is its kind's, and the kinds are not all evaluated yet; the term as charged is one
  back-substitution per binding. It under-charges a deformation binding on a large cage by its
  offset count, which is bounded by `CageGridPointCount` and `KeypointCount` either way. Worth
  revisiting when stage 6 exists and the real shape of the solve is known.
- *(task 5)* **Checking the install charge on the save path.** It is a reader-side limit, like
  `NodeCount` and every other figure in `FIGURES`, so a puppet assembled in memory past the charge
  saves and is refused on the way back in. Consistent with the rest rather than an oversight, and
  noted so it is a choice.
- *(task 5)* **A workload dimension for deformer nesting depth.** Task 6's, and `WORK-9`'s. Until it
  lands, `DeformerNestingDepth` stays `Provisional` with that note.

- *(task 6)* **The measurement itself.** A corpus pass counting deformers by kind, a cage's rows
  and columns, a chain's joints and how deep a rig nests them. It is what every new row names as
  its replacement, and it is **owed before the per-frame deformer counters commit a ceiling
  against these files** — which is S6's. Nothing in a stored form needs it: a puppet only has to
  round-trip.
- *(task 6)* **`joint` bindings in the generated workloads.** The criteria for this task ask that
  the workloads carry the new *node* kinds; a binding kind is a different row and apportioning
  the *Bindings* row across three kinds instead of two is a dimension question of its own. A
  chain whose joints nothing drives still exercises the stored shape, the limits and the install
  charge, which is what this task is for.
- *(task 6)* **A `deformation` binding on a cage in the generated workloads**, with the `grid`
  task 2 added. Same reason: it moves what the *Bindings* row apportions. `rigged` carries one,
  so the stored shape has a subject in the corpus.
- *(task 6)* **Raising or lowering any load limit.** The deformer limits stay where tasks 2, 3
  and 5 put them, for the reason in *Decisions*.

*(task 7a)*

- **A floor on the *composed* link length — a stored scale times a stored rest length.** Each is
  now non-degenerate on its own, and their product can still underflow: a scale of `1e-30` on a
  link of `1e-20` is two legal values whose product is zero in `f32`. Bounding it in the validator
  is not possible in closed form, because scales compose multiplicatively across every binding
  driving that joint and are interpolated between keypoints — the combination is a function of the
  pose, not of the file. That is what `DEG-3`'s *each stated fallback fires, and each is finite by
  construction* is for, and it is **S4c's**. `DEG-1` asks only that each stored value be
  non-degenerate, which is what is built.
- **Catalogue rows for the five fixtures added here.** `docs/` outside this file is the main
  session's to route; the names are under *Contradicts docs*.
- **A cycle that runs through an unrecognised node** (the review's finding 7) and **`WORK-7`'s
  sixth quantity being invisible to the completeness walk** (its finding 6). Both are tagged `nit`
  there, neither is in this task's brief, and neither lets a value past a limit. Recorded so they
  are not lost.
- **Distinguishing a chain's arc search by what S4c actually does.** The charge bounds the linear
  search. If S4c builds a prefix table and binary-searches it, the charge is loose by
  `joints / log2(joints)` and could be tightened then — with a measurement behind it rather than a
  guess.

**Tried and rejected:**

- *(task 2)* **`rigged`'s cage binding on `head_turn`, and then on `mouth_open`.** Both are in
  *Traps* above with what each broke. `body_lean` is the one that disturbs nothing.
- *(task 2)* **Imposing the degenerate-cage defects on `rigged`'s own cage.** It carries a
  deformation binding, so every resolution change is two defects and the rejection names two
  rules.
- *(task 3)* **Asserting that a `deformation` binding on a chain deformer is refused as a kind
  mismatch.** It is not refused at all — see *Contradicts docs*. The unit test was rewritten to
  pin what does hold rather than to assert a rule that does not exist yet.

- *(task 4b)* **A sixth `NodeKind` variant for the unfamiliar inhabitant**, which is the shape
  `Interpolation::Unfamiliar` and its siblings set. It puts an inhabitant that never reaches
  `Puppet::nodes` into the enum `VAL-23` drives over the square of, and into every exhaustive
  match in the runtime and three acceptance files. `StoredKind` keeps `NodeKind::ALL` meaning
  what its own comment says.
- *(task 4b)* **`BindingKind::Unfamiliar(String)` carrying empty values.** It makes *no default
  and no guess* a promise every downstream reader has to keep rather than something the type
  system holds, and there is no honest `BindingValues` for a shape the kind was supposed to
  select.
- *(task 4b)* **Building the depth walk's parent list as a `Vec<(Id, Id)>`.** Correct, and
  `scripts/allocation-bounded.sh` refuses it — the sizing expression is file-derived and the
  bound is a function away. An iterator `chain` over the two slices allocates nothing and is
  what the gate is asking for.

- *(task 5)* **An install charge of `deformer count x total points`**, which needs no tree walk and
  is a closed form in the plainest sense. It is loose by the whole shape of the tree — a hundred
  deformers over disjoint regions charge a hundred times what they cost — and a loose bound forces a
  higher figure, which is a weaker limit. Point-passes is the same sum reindexed, costs one walk,
  and is the quantity `evaluation.md` already names.
- *(task 5)* **Bounding install work by a workload multiple, and by charged units.** Both are in
  *Decisions* at the top of this file with their reasons; neither was reopened.
- *(task 5)* **Widening `Puppet::identifiers()` to include opaque material.** It is the function
  `EXT-7`'s *no reported entity* is about, and `ID-1` reads it too — one list cannot be both *what
  the build reports* and *what the file contains* without one of the two criteria losing.

- *(task 6)* **Setting the chain-deformer row equal to the *Physics nodes* row.** A chain rigs
  the same long thin things a physics node simulates, so it looked like a rationale rather than a
  guess. It is not buildable: at 12 against reference's 94 deformers and 40 against stress's 120,
  the **cage** row falls from 82 to 80 between the two columns, and no row of the stress column
  may sit below the reference column's.
- *(task 6)* **Carrying the same provisional figure in both columns**, with the reason *nothing
  measured distinguishes them*. Honest, and it makes the stress workload fail to stress the one
  dimension the row exists for; `stress_is_above_reference_on_every_row` refuses it, and that
  test is right.
- *(task 6)* **Leaving the four-way container tree and declaring whatever nesting it produced.**
  The figure would then be a transcription of an accident, and the next change to the branching,
  the composite count or the deformer count would silently move it. See *Traps*.
- *(task 6)* **Declaring a cage's extent and the joint spacing as dimensions.** Neither is a
  quantity of work and neither has a row to satisfy — see *Decisions*.

*(task 7a)*

- **Recording the chain's per-point cost as a constraint on `LimitKind::InstallWork` for S4c to
  inherit.** The brief offers it as the alternative to making the charge sound; it is not needed,
  because the joint count is a stored number the reader already has. A constraint written into a
  limit's note is a promise about code nobody has written, and the first build that breaks it
  breaks a figure justified in wall clock, silently.
- **Charging the fill's back-substitution per binding and raising `InstallWork` to compensate.**
  A higher figure is a weaker limit everywhere, to fix an under-charge in one term.
- **Resolving a binding's target to decide how many components it fills.** It would make the
  charge depend on a reference the validator has not checked yet, and would need an answer for a
  target of a kind this build cannot read — which is finding 2's whole subject.
- **A new rule token for the cell-size floor, and another for the length-scale floor.** Two more
  rejections for a rigger to tell apart from the two they already have, where the difference is a
  magnitude rather than a kind of mistake.
- **Asserting the depth walk's cost structurally instead of timing it.** Nothing in the puppet
  expresses *parent lookups performed*; a counter would be test scaffolding in production code,
  and the quantity the limit protects is wall clock.

