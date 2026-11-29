# Feature: the workload generator and the fixture corpus

**Branch:** `feature/s3-workload-generator`
**Phase subsystem:** S3 in [plan.md](plan.md)

Every frame budget in [platform.md](../requirements/platform.md) is stated against a defined
workload, and that workload does not exist. This feature builds the committed generator that
produces it from the declared dimension table: a `reference` puppet at the corpus median and a
`stress` puppet above the largest rig measured, both valid, both reproducing every dimension
declared for them. The same artifact doubles as the conformance fixture proving a third party
can write a valid puppet without our code.

Done when `reference`, `stress` and `long-animation` are generated from the committed dimension
table, each validates and loads, the loaded puppet reproduces every dimension declared for it,
and the two verification scripts `docs/concerns/security.md` has been describing without
implementing actually run.

> This file lives only on its branch and is deleted in the last commit before merge. It exists
> so a session that has never seen this work can pick it up from this file alone — and so an
> implementer with no other context can be briefed from it. Strip anything that stops serving
> either. Git holds the history.

## Status

**Current task:** 1, 2, 3 and 4 done. **Task 5 is in flight: the review has run and its
blocking findings are fixed** — see the `*Task 5 fixes:*` entries in every handoff slot. The
owner has approved and this session has applied two of the three items that were waiting on
them: `LIM-1` is split into the half the walk enforces and the half it owes, and four of the six
proposed checklist entries are adopted. What is left of task 5 is `platform.md`'s
extreme-density sentence, the rest of the handoff routing, carrying what S4 and S5 inherit into
`plan.md`, and deleting this file.
**Blocked on:** the owner's choice on `platform.md`'s extreme-density sentence — move it to
`long-animation`, or make the `stress` rows say which of them the dense animation is exempt
from. [format.md](../format.md)'s second copy of the sentence, which also says *two hundred
tracks* against a row that has been 150 since 2026-11-29, is fixed with whichever is chosen. Every declaration the generator commits — `probe`, `long-animation`,
`reference`, `stress` — generates, validates, loads and reproduces every dimension declared for
it; the digest manifest carries a row for each and is checked on push. `Dimensions::problems`
refused none of them, so the table as the owner corrected it on 2026-11-29 describes puppets that
exist, and the extreme keyframe density `platform.md` promises now has a file behind it.

---

## Assignment

### Goal

Produce the two workloads every budget in [platform.md](../requirements/platform.md) is measured
against, from the committed dimension table, with no project code in the generator.

### Out of scope

- **Anything that evaluates or renders.** S4 owns the evaluation pass and S5 the render stage.
  The generator writes files; nothing here poses a puppet or counts a frame.
- **The counters and their baseline.** S6. This feature produces the workload they will run
  against, not the measurements.
- **Closing `rigged:near-limit`.** Recorded in [plan.md](plan.md) as owed and unassigned. It
  lives in `rigel-fixtures`, which is a different corpus from the generated workloads, and
  regenerating it means two thousand nodes in the committed tree.
- **The keypoint/keyframe arity `[open]`.** [format.md](../format.md) *Validation* says nothing
  may assume an answer. The generator emits one coordinate per axis because that is what a
  sensible writer does, not because a rule says so.
- **The texture pixel-area limit.** Deferred by the owner on 2026-11-28.

### Doc set

Read these and no others.

- `CLAUDE.md` — current state and invariants
- [vocabulary.md](../vocabulary.md) — **load-bearing**
- [invariants.md](../invariants.md) — **I3** binds the generator: every reference it writes is by
  stable identifier
- [platform.md](../requirements/platform.md) — ***The reference puppet and the stress puppet*** is
  the specification for this feature. Read its cautions, not only its table
- [format.md](../format.md) — what a valid puppet is, its canonical form, and *Load limits*
- [puppet-acceptance.md](../requirements/puppet-acceptance.md) — *The fixtures*, `TOOL-1`,
  section J
- [2026-11-28-animation-dimensions.md](../research/2026-11-28-animation-dimensions.md) — the
  keyframe distribution the generator must draw from
- [2026-11-26-puppet-corpus.md](../research/2026-11-26-puppet-corpus.md) — where the rest of the
  table came from
- [concerns/security.md](../concerns/security.md) — the two entries task 1 implements
- [testing.md](../testing.md) — the harness and the nested-test-directory trap

### The traps in the dimension table

[platform.md](../requirements/platform.md) states each of these in the table itself, and each is
a way to generate the wrong workload:

| Trap | What it means for the generator |
|---|---|
| **Nodes excludes physics** | Tree entries in total are the Nodes row **plus** the Physics nodes row. A generator reading the Nodes row alone emits too small a tree |
| **Bindings is understated** | One Cubism keyform set carries what inochi2d counts as three bindings, so the real spread is wider than the row |
| **Keyframes per track is heavily skewed** | Most tracks sit at the floor and a thin tail carries the rest. **A flat 3 emits about half the keyframe data a real animation holds.** Draw from the distribution in the research file |
| **The two keyframe rows do not multiply** | Tracks × keyframes-per-track is far below the measured keyframes-per-animation. Both rows are needed and neither derives from the other |
| **The stress extreme is per animation, not across all of them** | One animation at extreme density and the rest at corpus density. Giving every animation a keyframe per frame is hundreds of megabytes and a workload nobody authors |
| **The texture rows are the weakest in the table** | Stress is explicitly a headroom choice with no evidence behind it. Treat the figures as least trustworthy, and do not derive anything new from them |

### Acceptance criteria

- **`TOOL-1`** — `reference` and `stress`, written by the committed generator with no project
  code, validate and load, and **the loaded puppet reproduces every dimension declared for that
  workload**. That last clause is the whole test: a generator that emits a valid puppet of the
  wrong shape passes validation and fails the budget it exists to define.
- **`LIM-1`** — every declared load limit has a fixture just over it. Task 1 makes this
  mechanical rather than remembered.
- **`LONG-1`** needs `long-animation` to exist: a generated puppet carrying an animation of a
  minute or more at two keyframes and one at a keyframe per frame. Its assertions are S4's.

### Concern criteria

| Entry | Dimension | What it requires here |
|---|---|---|
| **Load limits are defined in one place and each is exercised by a fixture just over it** | security | Task 1's completeness walk |
| **Every allocation sized from a file-derived length is preceded by a limit check** | security | Task 1's grep |
| **A canonical-writer rule is tested against a puppet built in memory, never only one decoded from a fixture** | data | The generator builds in memory and writes; it is the natural second writer the corpus has never had |

### Already ruled out

- **Committing the generated workloads.** `stress` is 300 MB of GPU-resident texture and 75 Mpx
  of source artwork. [puppet-acceptance.md](../requirements/puppet-acceptance.md) says every
  fixture in it is committed; that sentence was written before a workload this size existed and
  cannot hold for these two. See *Decisions*.
- **Reusing `rigel-fixtures`.** That crate is the hand-authored corpus, deliberately small and
  deliberately dependency-free. The generator is a different job with a different output, and
  folding them would make one crate serve two purposes with different rules.
- **Deriving the workload from the limits.** It runs the other way: `LIM-4` fixes limits at four
  times a stress dimension. A generator that read `limits.rs` would make the derivation circular.

---

## Decisions

Made for this feature. Anything meeting [decisions.md](../decisions.md)'s admission test moves
there immediately. This list is everything else, and it survives every task cleanup.

- **Tracks per animation equals the Parameters row — 42 and 150.** Owner's decision,
  2026-11-29. The row was 54 and 200, counting every Cubism curve; two of the three targets a
  curve can have are not tracks in this vocabulary, and a track drives one parameter, so the row
  can never exceed the parameters row. **Rejected:** raising Parameters to 54 and 200 instead,
  which would have moved the binding and channel-mapping budgets on the strength of a row that
  was measuring something else; and re-measuring, which the research predicts lands here anyway.
- **`Keyframes per track` is two rows — a median and a longest.** Owner's decision, 2026-11-29.
  One figure cannot carry both: read as a median, the old stress figure of 100 implied ten
  thousand keyframes against the thousand the per-animation row declares for the same workload.
  The table now carries **median 3 / 5** and **longest 21 / 100**. The reference longest is the
  corpus 99th percentile, because the per-animation table in the research file has **no header
  row** and its figures disagree with the aggregates above it, so it cannot settle the figure —
  reported under *Contradicts docs*.
- **The generator is committed; its output is not.** `reference` and `stress` are generated on
  demand, deterministically, into `target/`. A committed manifest of their digests is what
  catches drift, exactly as `scripts/fixtures-check.sh` does for the hand-authored corpus.
  **Because** the alternative is several hundred megabytes in git for files a program
  reproduces byte for byte. The claim *every fixture in this document is committed* in
  `puppet-acceptance.md` predates a workload this size and needs the generated case carved out
  — route that at finish rather than editing the criteria mid-feature.
- **The generator uses no project code**, the same rule `rigel-fixtures` carries and for the
  same reason: a workload produced by our writer and read by our reader proves only that we
  agree with ourselves, and `TOOL-1` exists to prove a third party can write a valid puppet.
- **Task 1 is in this feature rather than its own.** The two scripts are verification
  infrastructure, not workload generation, and that is scope creep on its face. They are here
  because **S3 is where provisional figures stop being guesses** — this feature commits the
  dimensions the limits table is derived from, so the completeness walk guards the work this
  feature is about to do, and a branch of its own would cost more process than the scripts.

## Tried and rejected

-

## Caught at gate

What the user caught that automation did not. Each becomes a checklist entry in
`docs/concerns/` before the phase closes.

-

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. The two checks that were never written — `done`

Both exist, both run in CI, and both have been seen to fail on planted violations:

| Check | Lives in | Gate |
|---|---|---|
| The limits-completeness walk | `crates/rigel-format/tests/limits_completeness.rs` | 2, with the suite |
| The allocation grep | `scripts/allocation-bounded.sh` | 5, beside the other source lints |

What a resuming session needs to know is in *Decisions*, *Contradicts docs* and *Traps* below.
The one thing not to re-derive: **the allocation gate found a live violation on its first run**,
an unbounded reservation over the extension namespaces under one object's `x` marker. It is
closed — `LimitKind::ExtensionNamespaceCount` now bounds it. Its just-over fixture is owed, and
the debt is a row in the completeness walk's `OWED` table rather than a sentence here.

### 2. The generator — `done`

`crates/rigel-workload`. Declared dimensions in, a valid archive out, deterministically, with no
project code. Its README carries the crate's own rules; `Dimensions`' doc comment carries the
mapping from `platform.md`'s rows onto the declaration, which is the thing task 3 needs.

Proved at scale before landing: reference- and stress-shaped declarations generate in under three
seconds, come to 100 MB and 301 MB, reproduce byte for byte on a second run, and both are
`accepted` by `rigel-validate`. The declarations used to prove it are **not** committed — they
are task 3's, and two of their rows are the block above.

### 3. `reference` and `stress` — `done`

`Dimensions::reference()` and `Dimensions::stress()`, beside `Dimensions::probe()`, generated by
the same command and asserted by `TOOL-1`. Both validate, both load, and the loaded puppet
reproduces every dimension declared for it.

What a resuming session needs:

| | |
|---|---|
| The declarations | `crates/rigel-workload/src/dimensions.rs`, and `declarations()` in `src/main.rs` |
| `TOOL-1` | `crates/rigel-format/tests/acceptance/workload.rs`, with `rigel-workload` a dev-dependency of `rigel-format` — the one place the two crates meet |
| The manifest | `crates/rigel-workload/digests.txt`, written and checked by `scripts/workloads-check.sh`, wired at gate 2 |
| Regenerating after a deliberate change | `scripts/workloads-check.sh --record` |

The one thing not to re-derive: **the three `[profile.dev.package]` overrides in the workspace
manifest are load-bearing for the suite's running time, not a tidy-up.** See *Traps*.

### 4. `long-animation` — `done`

`Dimensions::long_animation()`, generated by the same command as every other declaration, validating,
loading and reproducing every dimension declared for it.

What a resuming session needs:

| | |
|---|---|
| The declaration | `Dimensions::long_animation` in `crates/rigel-workload/src/dimensions.rs`, with `LONG_SECONDS`, `LONG_RATE` and `LONG_TRACKS` beside it |
| Its shape | Two animations over one minute, both on the rig's whole parameter list: one at two keyframes per track, one at a keyframe per frame |
| What asserts it | `the_long_animation_fixture_…` in `crates/rigel-format/tests/acceptance/workload.rs`, under `TOOL-1`'s own comparison — see *Decisions* for why it is there under a name that is not a `TOOL-1` name |
| Its row | `crates/rigel-workload/digests.txt`, carrying the digest and the byte count |
| `LONG-1` and `LONG-2` | **S4's.** This task built the fixture; nothing here plays an animation |

The one thing not to re-derive: **the dense animation's track count is bound by the rig and not
by the keyframe limit.** See *Decisions*.

### 5. Review, route the handoff, move the plan on — `todo`

`code-reviewer` on the diff against this assignment; `concern-analyst` in review mode for
**security**, **data** and **performance** — performance because this is the first feature whose
output is sized in hundreds of megabytes. Then `doc-reviewer` scoped to what this feature
touched, which is now required before every PR.

**Done when** findings are fixed or consciously declined with a reason, `plan.md` carries what
S4 and S5 inherit, and this file is deleted in the same commit.

---

## Handoff

Filled as work proceeds; routed to the project documentation at finish. Leave a slot empty rather
than deleting it.

**Built:**

- `scripts/allocation-bounded.sh` — gate 5. Over `decode.rs` and `archive.rs`, every name in a
  sizing expression (`with_capacity`, `reserve`, `reserve_exact`, `vec![x; n]`, `collect`) must
  have appeared in a `within(LimitKind::_, ..)` call earlier in the **same function**; a constant
  passes. Carries an `ALLOWED` table of stated exceptions and a `--self-test` that plants each
  failure shape, run before every real scan the way the other gate-5 scripts do.
- `crates/rigel-format/tests/limits_completeness.rs` — gate 2. Two committed tables, `JUST_OVER`
  and `OWED`, with every `LimitKind` in exactly one; each `JUST_OVER` fixture must be refused *by
  the limit it was built for*; and the one declared aggregate must sit below the product of the
  per-item limits it bounds.
- `LimitKind::ExtensionNamespaceCount`, at **128**, `Basis::Provisional` — the defect the gate
  found, closed. `Decoder::extensions` refuses `namespaces.len()` against it before reserving.
- The gate wired into `.github/workflows/push-gates.yml`, and the entries in
  `docs/concerns/security.md` now naming what implements each.

*Task 2:*

- **`crates/rigel-workload`** — the generator. A workspace member depending on **no other crate
  in this workspace**, with the same third-party set as `rigel-fixtures` at the same versions, so
  the locked graph gained nothing but the member itself.
- **`Dimensions`** — the declaration, in committed Rust rather than a file. Its doc comment is the
  mapping from `platform.md`'s table onto fields, including the rows that are deliberately not
  fields. `Dimensions::problems` refuses an unbuildable declaration as arithmetic over the
  declared rows, reporting every reason at once, before a byte is written.
- **`distribution.rs`** — the corpus keyframe histogram, and a draw that reaches a declared total
  and a declared median and a declared peak at once.
- **`mesh.rs`** — concentric-ring meshes built to an exact vertex and triangle count.
- **`image.rs`** — texture sizing that reproduces the artwork pixel total **exactly**, and
  payloads whose entropy is near-incompressible.
- **`rng.rs`** — SplitMix64, written out. Seed `DEFAULT_SEED = 0x5249_4745_4C32_4421`, which is
  `"RIGEL2D!"`.
- **`archive.rs`** — a second independent canonical zip writer, beside `rigel-fixtures`'.
- Unit tests in `src/tests.rs`, including the determinism test the task asked for.

*Task 3:*

- **`Dimensions::reference()` and `Dimensions::stress()`**, beside `Dimensions::probe()`, and
  `corpus_animations` — the helper that builds an animation list at corpus density, since every
  animation of a workload carries the same four keyframe figures and `platform.md` says why.
- **`declarations()` in `src/main.rs` returns all three**, smallest first, so a run that is going
  to fail on a shared defect fails in milliseconds rather than after three hundred megabytes.
- **`crates/rigel-format/tests/acceptance/workload.rs`** — `TOOL-1`. Generates, writes, runs
  `validate_file`, runs `load`, and compares every field of the declaration against the **loaded**
  puppet, collecting every row and reporting the mismatches together. `rigel-workload` is a
  dev-dependency of `rigel-format` for this and nothing else.
- **`crates/rigel-workload/digests.txt`** — the committed manifest: SHA-256 and byte count per
  workload.
- **`scripts/workloads-check.sh`**, and `--record` on the same script rather than a second one, so
  the writer and the reader of the manifest cannot disagree about its format. Wired into
  `.github/workflows/push-gates.yml` at gate 2, after `fixtures-check.sh`. Seen to fail on a
  tampered digest and on a row with no file.
- **Unit tests for the two declarations** in `src/tests.rs`: that neither is refused, that each
  holds the relations `platform.md` states *about* its rows, that stress is above reference on
  every row, and that every animation declares a median, a longest and a total.
- **Three `opt-level = 3` package overrides** under `[profile.dev.package]` in the workspace
  manifest, for `rigel-workload`, `png` and `flate2`.

*Task 4:*

- **`Dimensions::long_animation()`** — a minute at two keyframes per track beside a minute at a
  keyframe per frame, both on the rig's whole parameter list. Declared with `..Dimensions::probe()`,
  so the declaration is its animations and nothing else.
- **`LONG_SECONDS`, `LONG_RATE` and `LONG_TRACKS`**, public beside it, each carrying what fixes it.
- **Its row in `crates/rigel-workload/digests.txt`**, and `long-animation` second in
  `declarations()` — large in keyframes, small in bytes, so it still fails early.
- **`the_long_animation_fixture_validates_loads_and_reproduces_its_dimensions`** in
  `crates/rigel-format/tests/acceptance/workload.rs`, through `TOOL-1`'s own comparison helper.
- **Unit tests in `src/tests.rs`**: that the declaration is not refused; that it carries the
  fixture `puppet-acceptance.md` describes; that its keyframe total stays under the aggregate
  limit; that its track count is the rig's parameter count; and that the writer emits the two
  animations it declares.
- **`crates/rigel-workload/README.md`** gains *`long-animation` is a fixture rather than a budget*,
  which is the thing a reader of that crate would otherwise have to infer from a declaration that
  reproduces no row of `platform.md`.



*Task 5 fixes:*

- **`scripts/allocation-bounded.sh`'s scanner, rewritten.** The set of checked
  names is **block-scoped**: a name refused inside a block is forgotten when that
  block closes, so one match arm's check no longer stands in for a sibling's. The
  sizing expression is extracted **over however many lines the reservation
  spans**, for `with_capacity`, `.reserve`, `.reserve_exact` and `vec![x; n]`
  alike. A reservation whose expression does not close within the gate's reach is
  reported as `!unreadable` rather than dropped, and cannot be allowlisted. The
  `--self-test` gains a planted case for each shape: the two sibling arms with one
  check missing, the same pair with both checks present (which must pass), and a
  wrapped `with_capacity`, `reserve` and `vec![x; n]`.
- **The GPU-resident texture row in `crates/rigel-format/tests/acceptance/workload.rs`
  reads each payload's PNG IHDR** — dimensions, colour type and bit depth — and
  holds them against the authored size, the crop and the declared bytes per pixel.
  `ihdr`, `resident_bytes_per_pixel` and `join` are beside the comparison.
- **Rows for `AnimationShape::end_behaviour` and `AnimationShape::seconds`**, and
  the rows now carry strings on both sides so a row may be a token or a formatted
  length. `span` reads the last keyframe's time.
- **The exhaustiveness claim is now the compiler's.** `compare` destructures
  `Dimensions`, `Textures` and `AnimationShape` with no `..`, so a field added to
  any of them stops this test building.
- **`Scratch`**, a drop guard in the same file: the archive directory goes away on
  the failing path as well as the passing one.
- **`payload_is_near_incompressible`** in `crates/rigel-workload/src/tests.rs` —
  the artwork entropy nothing watched.
- **`Achieved` is counted out of what was emitted.** `Tree` carries counted
  composites, mesh groups, mask references, vertices, triangles and physics nodes,
  taken from the emitted node values; `resident_bytes` is the emitted texture
  sizes times the declared bytes per pixel rather than the declaration's own
  product.

**Decisions made:**

- **The allocation check is a shell script; the completeness walk is a test.** The allocation
  check is a source-text lint with no subject but source text, it belongs beside `no-outbound.sh`
  and `locked-graph.sh` at gate 5, and the self-test idiom those carry is what makes it *seen to
  fail* on every run rather than once. The walk's subject is the limit table as data and a
  rejection read back from a real load; a script would have to re-parse the enum out of Rust and
  shell out to the validator to reach either.
- **`OWED` is a table in the walk, not a loosened assertion.** `LIM-1`'s second half — a fixture
  just over every limit — is not met today and cannot be until the generator exists, so a walk
  demanding it would fail on the tree as it stands and a walk not demanding it would assert
  nothing. The table makes the debt a committed, countable thing: a kind in neither table fails,
  and a landed fixture that leaves its debt row behind fails the same test.
- **The limits-completeness entry is retagged from `judgment` to `test`**, and *Load limits are
  defined in one place and each is exercised by a fixture just over it* with it. Both now name a
  check that exists.
- **The allocation gate scans `decode.rs` and `archive.rs` only.** `json.rs` is bounded by the
  charge-based `ParseTreeBytes` budget rather than by per-collection checks, and `load.rs`,
  `validate.rs` and `save.rs` work over a puppet decode has already bounded. A scanned file that
  has gone missing fails the gate, so it cannot pass by having stopped looking.
- **`LimitKind::ExtensionNamespaceCount` is 128, not 64.** 64 was the natural figure beside
  `TriggersPerAnimation`, and it collides: `tests/acceptance/animation_shape.rs` finds that row
  **by its figure** (`figure_for(TRIGGERS, "trigger")` asserts exactly one row carries 64), so a
  second row at 64 makes the limit it pins ambiguous and fails the acceptance suite. The note on
  the row says so, because the next person to pick a round number will reach for 64 too.
- **The figure bounds the reservation, not the bytes.** `ExtensionDataBytes` bounds what one
  namespace carries; this bounds how many namespaces there are. The two multiply, and their
  product is above `DecompressedPayloadBytes` — so neither of these is what bounds the total.
  What they bound is the allocation taken **before** the structure is walked, which no byte
  ceiling reaches in time. Both notes now cross-reference, so a later reader does not have to
  work out whether one subsumes the other.
- **The debt is an `OWED` row, not a fixture.** A just-over fixture means a file with a hundred
  and twenty-nine namespaces under one marker, which is `crates/rigel-fixtures` and the next
  task's territory.

*Task 2:*

- **The dependency set matches `rigel-fixtures`' exactly, versions included** — `zip`, `flate2`,
  `png`, `serde_json`, minus the `crc32fast` only its hand-assembled malformed archives need.
  **Because** `scripts/locked-graph.sh` runs on push and a divergent version would put a second
  copy of a crate in the graph for no gain. The lock file grew by the workspace member and
  nothing else.
- **The declaration is Rust source, not a data file.** A file would be a second thing to keep in
  step with the dimension table, and it would give this program something to read —
  [I1](../invariants.md) is easier to hold in a generator that opens nothing but the directory it
  writes into.
- **The median, the peak and the total are three fields, not one row.** `platform.md`'s
  *Keyframes per track* row is a median in its reference column and cannot be one in its stress
  column (see *Contradicts docs*), so `KeyframeShape::Corpus` carries `median`, `peak` and
  `total` separately and a declaration says which statistic it means. The draw pins each:
  the sorted counts have the median clamped into the middle position, the peak into the last, and
  the total settled over the slots between them, so none disturbs another. Where the total cannot
  be reached without moving the median, it moves and `Achieved` reports where it landed, rather
  than the workload being refused over a statistic.
- **`platform.md`'s *Masks and composites* row becomes two fields.** It is measured as mask
  references and the *Offscreen passes per frame* row beneath it is composites; one figure cannot
  reproduce both, so the declaration apportions it and task 3 decides how.
- **Meshes are discs of concentric rings, not grids.** The corpus ratio is about 1.47 triangles
  per vertex and a rectangular grid at these mesh sizes tops out near 1.39 whatever its aspect,
  because almost every vertex is on the boundary and a boundary vertex is a triangle lost. Rings
  reach about 1.9 at the same vertex count. A unit test holds the ratio, so replacing the mesh
  builder with a grid fails rather than quietly emitting a third fewer triangles.
- **Nothing is cropped: `crop` is the whole authored rectangle.** `format.md` has a texture
  cropped to its content, and a generated texture's content *is* its rectangle. It is also what
  makes the two texture rows consistent — *GPU-resident texture bytes* is exactly four times
  *Source artwork* in both declared columns, which only holds if what is resident is the authored
  rectangle.
- **The artwork is near-incompressible, deliberately.** The first pattern was a gradient and a
  checker, which deflated a hundred to one: a 25 Mpx reference workload came to a 1 MB file.
  Every *Puppet load* figure measured against that would be meaningless. The payload now carries
  per-pixel noise over a smooth base, and the reference and stress shapes come to 100 MB and
  301 MB — within a quarter of a per cent of their declared resident bytes. **Artwork entropy is
  not a declared dimension and this is a choice**, taken at the conservative end: artwork heavier
  than real art makes a budget pessimistic, artwork a hundred times lighter flatters it.
- **The PNG compression level is pinned to `Fast`**, for the reason every zip default is pinned —
  a default that moves with a dependency moves the bytes. `Fast` because the payload is
  near-incompressible by construction, so a slower level buys nothing and costs minutes over
  300 Mpx.
- **Numbers are rounded to three decimal places** (six for keyframe times, which need the
  resolution at 60 fps). `format.md` marks number spelling `[open]`, so a value with seventeen
  significant digits would make this generator's bytes depend on a formatter nobody has
  specified.
- **The generator reports what it emitted (`Achieved`) and that is not the test.** `TOOL-1` reads
  the *loaded* puppet; a count taken inside the writer asserts only that this crate agrees with
  itself. `Achieved` exists for the figures a declaration does not fix — the keyframe median —
  and for looking at a declaration before committing it.

*Task 3:*

- **The *Masks and composites* figure is apportioned so that each row is satisfied in the unit it
  is stated in** — `mask_references` takes *Masks and composites*, which the table says is
  measured as mask references, and `composites` takes *Offscreen passes per frame*, which is
  composites. **Because** the two rows carry the same figure for a reason the table states, and
  inventing a second figure for one of them would put a number in the corpus that nothing
  measured. A unit test holds the two equal and holds their sum inside the *Nodes* row.
- **Textures are one per part.** Not a row in `platform.md`. The only corpus rigs whose artwork is
  unpacked per part are the two inochi2d models, which are also the only honest datapoint behind
  the artwork rows — and both have exactly one texture per part. It also makes the stress tiling
  exact: 75 Mpx over 300 textures is 500 × 500 with no remainder.
- **The manifest check joins the push gates**, at gate 2 beside `fixtures-check.sh`. **The figure:
  about seven seconds** on this machine with the generator already built, which on the runner it
  is — the preceding `cargo test` step builds it. Against that, a manifest nothing reads is a
  committed file that drifts silently, and *the generator is committed, its output is not* rests
  entirely on something noticing when the bytes move. Temporary disk is the two workloads at once,
  which the runner has many times over.
- **`TOOL-1` runs in the default suite rather than ignored.** It is the criterion the whole feature
  exists for, and an acceptance test that only runs when someone remembers asserts nothing on the
  day it matters. What made that affordable is the profile overrides below; unoptimised it was 38
  seconds against the whole suite's 20.
- **The `TOOL-1` comparison is collected and reported together**, not asserted row by row. A
  drifted generator has usually drifted on several rows, and finding them one `cargo test` at a
  time costs a full regeneration each.
- **`probe` is in the manifest too.** It is produced by the same command into the same directory,
  and the check refuses a produced file with no row — so leaving it out would mean either an
  exception in the script or a check that stops noticing a new declaration.

*Task 4:*

- **The rig is `probe`'s, by struct update rather than by a second set of figures.** Nothing but
  the two animations is read out of this file — `LONG-1` and `LONG-2` assert over keyframes — and
  `probe`'s doc comment already names it *the base a test or a one-off declaration adjusts from*.
  The gain is the one task 3 had to buy with profile overrides: the fixture generates in a
  fraction of a second, so a third workload in the suite costs nothing. The cost is that a change
  to `probe` moves `long-animation`'s digest, which the manifest catches and names.
- **Both animations carry the same track count**, so the pair differs in exactly one thing —
  density — which is what `LONG-1` compares when it asks for the committed values *in the
  low-density animation as much as the keyframe-per-frame one*.
- **Both hold at their last keyframe.** A loop would restart before the last committed time and a
  release would blend out of it, putting end behaviour into an assertion that is not about end
  behaviour. `rigged:endings` is the fixture for that question.
- **The track count is bound by the rig, not by the keyframe limit.** Eight tracks is the whole
  parameter list of the rig this fixture hangs on, and a track drives one parameter. The aggregate
  keyframe limit is what the product was *checked against* — 28,808 against 262,144 — and nothing
  in the declaration is derived from it, which is the circular derivation this feature rules out.
- **The aggregate figure is restated in a test, not in the generator.** `image.rs` already
  restates the texture-side limit, with the same justification: this crate depends on no other
  crate in the workspace. Putting it in a test keeps it a ceiling the declaration is checked
  against rather than an input.
- **`long-animation` is asserted in `TOOL-1`'s file, under a name that is not a `TOOL-1` name.**
  The criterion's text names `reference` and `stress`; its comparison helper is already general;
  the fixture costs milliseconds. Leaving it out would leave a file this generator produces
  unasserted until `LONG-1` is written in S4. The test says all of this in its own doc comment.
  Whether the criterion's text should be widened is `puppet-acceptance.md`'s — see
  *Contradicts docs*.



*Task 5 fixes:*

- **The allocation gate was fixed to match its claims, not the claims trimmed to
  match the gate.** Its header says it takes the sizing expression for each
  reservation and that it cannot pass by having stopped looking; both were false
  and both are now true. **Because** the two claims are the whole argument for the
  gate being a gate — a scanner that silently skips what it cannot read is the
  construction `docs/concerns/README.md` calls worse than no entry — and the
  cheaper edit would have left the project with a check whose stated scope nobody
  could rely on.
- **A sizing expression the gate cannot read is a finding, never a skip**, and
  cannot be quieted by an `ALLOWED` entry: those match on the expression text, and
  an unreadable site has none.
- **The gate gives a reservation twelve lines to close.** Long enough for anything
  rustfmt produces at any indentation, short enough that an unbalanced parenthesis
  is reported against the line it started on rather than swallowing the file.
- **Exhaustiveness is enforced by destructuring rather than asserted in prose.**
  A claim of exhaustiveness checked by nobody is exactly how the two missing rows
  arose. `Dimensions::name` and `Dimensions::seed` are named exempt where they are
  bound, with the reason; the seed is held by the digest manifest instead.
- **The end-behaviour row spells out its own expected token** instead of calling
  `EndBehaviour::token()`. That function is what the row exists to watch, and a
  row reading it would pass however it answered.
- **The length row compares the last keyframe's time.** The format stores no
  animation length, so the span the writer laid its times over is what a loaded
  puppet can be asked for. It is the declared length because every track carries at
  least two keyframes — see *Assumptions*.
- **Bytes per pixel comes from the IHDR's colour type and bit depth.** A palette
  payload (colour type 3) and any bit depth below eight are reported rather than
  approximated: their resident size is a property of the palette, not of the pixel
  data, and a workload whose resident row cannot be read off its artwork is a
  finding.
- **The entropy floor is nine tenths of the raw RGBA8 size, at 64x64.** The
  workload archives land within a quarter of a per cent of their declared resident
  bytes, so a tenth is slack for a small image's header and row filters while
  staying an order of magnitude above anything a smooth pattern reaches. See
  *Traps* for why the figure cannot be much lower.
- **`Achieved` is counted rather than its doc comment corrected.** `main.rs`
  prints it as the result of a run; a figure copied back off the declaration prints
  unchanged through a regression in `mesh::disc` or `image::texture_sizes`, which
  is the defect this round of fixes is about.

**Contradicts docs:**

- [puppet-acceptance.md](../requirements/puppet-acceptance.md) states that every fixture in it is
  committed. That cannot hold for `reference` and `stress`, whose declared dimensions put them in
  the hundreds of megabytes. The sentence predates a workload this size.
- **The namespaces under one object's `x` marker were a stored collection with no `LimitKind`.**
  [format.md](../format.md) *Load limits* says every size and count the loader trusts is limited;
  `LIM-8` says every stored collection has a declared limit. This one did not, and was bounded
  only by `ParseTreeBytes` — the budget `format.md` itself says every collection limit in
  `decode` runs *after*. **This is the finding of the task**: the gate found it on its first run,
  unasked, which is exactly the claim the concern entry makes for it. **Now closed**, and
  verified firing at the boundary — a file with 128 namespaces loads, one with 129 is refused as
  `limit.extension-namespace-count`.
- **This assignment's task 1 asks for an allowlist entry pointing at the arity `[open]`. No such
  entry was needed.** The three coordinate lists — a keypoint's `position`, a keyframe's `value`,
  a control point's `value` — all run through `Decoder::coordinate_list`, which refuses against
  `LimitKind::CoordinateCount` before reserving anything, so they pass the gate unaided. The
  assignment describes the tree before that helper landed. The script's header says so, so a
  later reader does not go looking for a missing exception.
- **[stack.md](../stack.md) *On push* says "Gate 5 is three scripts", and names the three.** It is
  four now. The workflow file carries the same sentence in its own comment and is updated;
  `stack.md` is outside this task's one in-scope documentation edit and is **not** updated. It
  needs routing.
- **[concerns/security.md](../concerns/security.md)'s aggregate entry cannot be fully mechanical.**
  *An aggregate limit exists wherever per-item limits multiply* needs someone to decide which
  products matter; a hand-written table of chains is the judgement again wearing a walk's clothes.
  The half that **is** mechanical — a declared aggregate still binding tighter than its per-item
  limits — is asserted. The entry now says which half is which rather than claiming nothing
  implements it.
- [limits.rs](../../crates/rigel-format/src/limits.rs)'s `LimitKind::ALL` doc comment says
  `LIM-1`'s *every declared limit has a fixture just over it* half "is blocked on S3", and
  `tests/acceptance/limits.rs` says the same at more length. Still true of the fixtures; no longer
  true that nothing checks it. Both read as though no mechanism exists.

*Task 2. These were found by reading [platform.md](../requirements/platform.md)'s table as a
specification to build to rather than a description to read, which nobody had done before.*

**The first two were blocking and are settled** — the owner answered both on 2026-11-29 and
[platform.md](../requirements/platform.md) now carries the corrected rows with their reasoning.
They are kept below because the arithmetic is the reusable part: each row had survived a
requirements round and a planning round, and was caught only when something first tried to build
the puppet it described. **A dimension table is a specification, and nothing had tried to
satisfy it.**

- **[2026-11-28-animation-dimensions.md](../research/2026-11-28-animation-dimensions.md)'s
  *Per animation* table has no header row** — seven unnamed columns — and the figures it appears
  to carry disagree with the *Corpus aggregates* table above it, which states a longest track of
  67 where the per-animation table reaches 35. One of the two is wrong, or the columns are not
  what a reader infers. It was reached for while settling the reference *longest* figure and
  could not settle it; the corpus 99th percentile was used instead. **Needs routing** — a
  research file is a dated finding and is corrected by erratum, never rewritten.

- **Tracks per animation exceeds parameters, and no puppet can have both.** A track drives one
  parameter and [format.md](../format.md) makes two tracks on one parameter a validation
  failure, so an animation's track count can never exceed the puppet's parameter count. The table
  declares **54 tracks against 42 parameters** for reference and **200 against 150** for stress.
  Both are impossible, in both columns, by construction rather than by margin.

  **Where it comes from, and it is not a typo.** The tracks row counts *every Cubism curve
  whatever it targets*, which
  [2026-11-28-animation-dimensions.md](../research/2026-11-28-animation-dimensions.md) says
  plainly — `PartOpacity` and `Model` curves are counted for cost and are explicitly *not* tracks
  in this project's vocabulary. The parameters row counts a model's parameters. Haru is the
  arithmetic in one rig: 63 curves per animation, of which 42 target a parameter, against a
  parameter count of 42. **The strict reading is the parameter column**, and taking it would put
  reference at 42 — exactly the parameters row — and the research's own estimate of the strict
  stress figure, "lower by roughly a sixth", at about 167, still above 150. So the reconciliation
  is a decision about figures and not a reading. The generator refuses the pair as
  `MoreTracksThanParameters`, naming both.

- **The *Keyframes per track* row carries a median in one column and cannot in the other.**
  Reference 3 is the corpus median, stated as one. Stress 100 cannot be: 200 tracks at a median
  of 100 puts at least a hundred tracks at a hundred keyframes or more, which is **at least
  10,000 keyframes** against the **1,000** the *Keyframes per animation* row declares for the
  same workload — out by a factor of ten, twenty if the figure is read as a mean. Read as the
  **longest track** it is consistent: 1,000 over 200 tracks is a mean of 5, a median of 3 and a
  tail reaching 100, which is the corpus shape with its maximum lifted from 67. That reading is
  also what the stress convention — *above the largest rig measured* — produces, since the
  longest track in the corpus is 67. **It needs saying in the row**, because a generator reading
  it as a median emits twenty times the keyframe data and one reading it as a maximum emits a
  twentieth, and the row as written licenses either.

- **The two texture rows are the same dimension under RGBA8, and only hold together if nothing is
  cropped.** 100 MB over 25 Mpx is exactly 4.00 bytes per pixel, and so is 300 over 75. So
  *GPU-resident texture bytes* adds no information to *Source artwork* unless something between
  them is lossy — and the obvious candidate is cropping, which `format.md` requires of every
  texture and which would put resident *below* four times authored. The generator emits uncropped
  textures so both rows hold, and that is a writer's choice standing in for a statement the table
  does not make.

- **The *Masks and composites* row is one figure for two quantities.** It is measured as mask
  references in the corpus; the *Offscreen passes per frame* row beneath it is composites and
  "follows the row above, though a mask and an offscreen pass are not the same thing". Eleven of
  one is not eleven of the other, and a generator cannot satisfy both from one figure.

- **[stack.md](../stack.md)'s *Workspace* table does not list `rigel-fixtures` and now does not
  list `rigel-workload` either**, although its own prose two paragraphs below says "`rigel-format`
  is separate so that the validator **and the workload generator** build and run without a GPU".
  The table is the four crates that make the product; the two that make its test material are
  missing from it. Needs routing — this task's one in-scope documentation edit is this file.

- **[puppet-acceptance.md](../requirements/puppet-acceptance.md)'s fixture table calls `reference`
  and `stress` fixtures and the document says every fixture in it is committed.** Already
  reported by task 1 from the size argument; task 2 adds the measurement: at the declared
  dimensions they are **100 MB and 301 MB**, reproduced byte for byte in under three seconds.

*Task 3. Found by reading [platform.md](../requirements/platform.md) and
[puppet-acceptance.md](../requirements/puppet-acceptance.md) as a specification to satisfy with a
file that now exists.*

- **[platform.md](../requirements/platform.md) says *the stress workload carries one animation at
  extreme density and the rest at corpus density*, and the rows of the same section cannot hold
  one.** At the stress figures a minute at 60 fps is one keyframe per frame on *some* number of
  tracks; on all 150 it is 540,150 keyframes against `TotalKeyframeCount`, and on even one track
  it is 3,601 against a *Keyframes per track, longest* row of 100 and a *Keyframes per animation*
  row of 1,000 declared for the same workload. **`stress` is therefore declared entirely at corpus
  density**, and the dense animation is `long-animation`, which
  [puppet-acceptance.md](../requirements/puppet-acceptance.md) lists as a fixture of its own and
  `LONG-1` asserts. The sentence describes a workload the table beside it does not. **Needs
  routing** — either the sentence moves to `long-animation`, or the stress rows have to say which
  of them the dense animation is exempt from.
- **Task 2's finding about
  [2026-11-28-animation-dimensions.md](../research/2026-11-28-animation-dimensions.md) is half
  wrong, and the half that is wrong must not be routed.** The *Per animation* table genuinely has
  no header row — seven unnamed columns, and that stands. But its figures do **not** disagree with
  the *Corpus aggregates* above them: the last column reaches 67, the same longest track the
  aggregates state, and the 35 task 2 read is Mao's. An erratum should add the header and say
  nothing about a disagreement.
- **[stack.md](../stack.md)'s *On push* gate 2 is now four steps**, not the three its table and its
  prose both name — `workloads-check.sh` joins `test-record.sh`, `tests-ran.sh` and
  `fixtures-check.sh`. The same paragraph's gate-5 count was already stale and already reported;
  this is a second one in the same section. Not edited — outside this task's one in-scope
  document.
- **[puppet-acceptance.md](../requirements/puppet-acceptance.md)'s *every fixture in this document
  is committed* now has a named alternative to point at**, which it did not when task 1 and task 2
  reported it: `crates/rigel-workload/digests.txt`, checked by `scripts/workloads-check.sh`. The
  carve-out this document needs is a sentence, not a decision.
- **[`limits.rs`](../../crates/rigel-format/src/limits.rs)'s `TracksPerAnimation` note still says
  the dimension was measured *at 200 for stress*.** The row is 150 since 2026-11-29. The figure it
  justifies — 600, derived from the parameter limit — is unaffected, because the derivation never
  used 200; only the aside about it does.
- **[`tests/acceptance/limits.rs`](../../crates/rigel-format/tests/acceptance/limits.rs)'s header
  says `LIM-4` is out of scope because *the `stress` workload is S3's*.** That reason has expired:
  `stress` exists, loads, and `limits.rs`'s own unit tests already assert the 4× figures. What
  `LIM-4` still wants is its two halves in one acceptance test. Not written here — it is the
  acceptance suite's and not this task's. See *Deferred*.

*Task 4.*

- **[puppet-acceptance.md](../requirements/puppet-acceptance.md)'s `TOOL-1` names `reference` and
  `stress`; the fixture table of the same document lists `long-animation` as another file the
  committed generator writes with no project code.** No criterion says that third file validates
  and loads — `LONG-1` assumes it does and goes on to play it. The gap is now covered by a test in
  `TOOL-1`'s own file under a non-`TOOL-1` name, which is a workaround and not a criterion.
  **Needs routing:** either `TOOL-1` says *the generated workloads*, or the fixture row says which
  criterion establishes that this one loads.
- **Task 3's finding about `platform.md`'s extreme-density sentence now has a file behind it**,
  which changes which of the two routings is cheap: *move the sentence to `long-animation`* is now
  a sentence pointing at something that exists and generates. Not a new finding; the routing
  choice is better informed than when it was reported.
- **[puppet-acceptance.md](../requirements/puppet-acceptance.md)'s `long-animation` row does not
  say whether *at two keyframes* is per track or per animation.** Read here as per track, which is
  where keyframes live and which makes the row the description of a curve rather than of a
  whole clip. See *Assumptions*.
- **Nothing in the project documentation is the home for what a generated workload costs to
  produce.** `crates/rigel-fixtures/README.md` has *What the aggregate fixture costs* for the
  hand-authored corpus; `crates/rigel-workload/README.md` has no counterpart, and task 3's figure
  for `reference` and `stress` lives in this file and its commit message. This task followed that
  rather than opening a second place. **Needs routing** if the figures are to survive this file's
  deletion.



*Task 5 fixes. Each is a claim a document or a doc comment made that the code
beside it did not support; each is now corrected in place.*

- **`scripts/allocation-bounded.sh`'s own header was false in two places.** It
  claimed to take the sizing expression *for each capacity reservation*, and its
  `SCOPE` paragraph claimed *this cannot pass by having stopped looking*. A
  reservation rustfmt had wrapped was dropped in silence, and a name checked in one
  match arm counted as checked in its sibling. Both claims now hold.
- **`Achieved`'s doc comment said *what the generator emitted*** while six of its
  fields were copied from the declaration.
- **`crates/rigel-format/tests/acceptance/workload.rs` claimed its comparison was
  *exhaustive by construction: one row per field of `Dimensions`*.** It was not:
  `AnimationShape::end_behaviour` and `AnimationShape::seconds` had no row, which
  left `long-animation` — a fixture whose purpose is to be a minute long — with
  nothing asserting its length.
- **`crates/rigel-workload/src/image.rs` described its artwork as *noise in the low
  bits* taken at *the conservative end*.** The code adds a full eight-bit noise
  byte to each colour channel, and the recorded archive sizes are what near-maximum
  entropy looks like. The comment now says what the artwork is, and says the choice
  is pessimistic about **bytes** and demonstrates nothing about **decode cost**.
- **The workspace `Cargo.toml`'s `[profile.dev.package]` comment said `rigel-format`
  is left out so the suite measures it at one profile.** `rigel-format` depends on
  `flate2`, which the same block overrides, so every inflate in the suite runs
  optimised inside an unoptimised `rigel-format`. The comment now says so, and says
  that `crates/rigel-format/tests/fuzz.rs` is time-boxed rather than
  input-counted, so its coverage is not comparable across this commit.
- **`crates/rigel-format/tests/limits_completeness.rs` used *layer*** for the depth
  a refusal is read at. [vocabulary.md](../vocabulary.md) retires the word and the
  rule is stated as strict, so the architectural sense is not an exemption.
  Reworded.
- **`crates/rigel-workload/src/dimensions.rs` linked `Dimensions::reference`'s doc
  to the private `corpus_animations`**, which `cargo doc -p rigel-workload
  --no-deps` warns on. Introduced by task 3, not pre-existing. The doc now names it
  without linking it.

**Traps:**

- **`close` is a reserved word in awk.** A function-local named `close` makes the whole program a
  syntax error, awk writes it to stderr, and a scanner that produced no output read as *clean* —
  the self-test passed every planted violation. The script now fails explicitly when its own awk
  does not run. Any future shell gate parsing source should carry the same guard.
- **A `within(..)` call's argument capture must stop at the call's close**, or a sizing expression
  a line or two below an unrelated limit check gets swallowed into the set of checked lengths and
  passes silently. The window is bounded by `)?` rather than by a line count for this reason.
- `scripts/test-record.sh` keys its record by `HEAD`, so a result recorded with a dirty tree says
  so in the file and describes the working tree rather than the commit.

*Task 2:*

- **An obvious synthetic texture pattern deflates about a hundred to one.** A gradient and a
  checker over 25 Mpx made a 1 MB archive — a workload that reproduces its declared pixel and
  byte rows exactly and whose *Puppet load* figure would be meaningless. It is the shape of
  defect this feature exists to prevent, it passes every assertion, and **nothing in the
  dimension table would have caught it**: artwork entropy is not a row. Anything later that
  changes how a payload is generated should check the archive against the resident figure.
- **`zip 9`'s `unix_mode()` returns the file-type bits as well as the permissions**, so a
  canonical `0644` reads back as `0o100644`. An assertion comparing it against `0o644` fails on a
  correct writer; mask with `0o7777`.
- **A rectangular grid cannot reach the corpus triangle-to-vertex ratio** at the mesh sizes the
  table implies, and the shortfall is a third — quiet, plausible and entirely invisible to a
  check that only counts totals. See *Decisions*.
- **`rng.real` must clamp after rounding, not before.** Rounding to three places carries a value
  up to half a thousandth past the top of its range, which is enough to put a keyframe outside
  its parameter's declared range and fail validation on a workload that is otherwise correct.

*Task 3:*

- **Unoptimised, `TOOL-1` cost 38 seconds against a 20-second suite**, almost all of it the
  per-pixel texture payload and its PNG encoding. `[profile.dev.package]` overrides at
  `opt-level = 3` for `rigel-workload`, `png` and `flate2` bring the pair to about 7. They are
  under `profile.dev` rather than `profile.test` deliberately: that also covers
  `cargo run -p rigel-workload`, so the gate script needs no separate release build, and the
  output is byte-identical at either optimisation level — which was checked, not assumed.
  `rigel-format` is **not** in the list, because `tests/acceptance/limits.rs` measures its
  allocation and should measure it under the profile the rest of the suite builds it under.
- **`rigel-validate` takes one path, not several.** Passing both workloads prints the usage and
  exits — a silent no-op if the exit status is not read.

*Task 4:*

- **`KeyframeShape::per_frame(60, 60)` is 3,601 and not 3,600** — endpoints included, which is
  what `LONG-2` wants when it asserts *on each keyframe* and *after the last*. A reader checking
  the arithmetic against the limit will reach for the round number.
- **The keyframe-time resolution is nowhere near binding, and it is worth knowing why.**
  `puppet.rs` rounds keyframe times to six decimal places and debug-asserts that a clip's step
  stays above `2e-6`; on a sixty-second clip that admits tens of millions of keyframes on one
  track. The aggregate keyframe limit binds first by three orders of magnitude, so a denser
  declaration is refused for the right reason rather than failing only in a debug build.



*Task 5 fixes:*

- **An awk gate that tracks brace depth must strip string literals and trailing
  comments first.** One brace inside a message string shifts the depth for the rest
  of the file, and the damage is silent in both directions — a check forgotten too
  early is a false finding, one kept too long is the hole being closed.
- **The brace delta has to be applied on the *following* line.** A line is read at
  the depth it opens at, so a closing brace prunes what its own block checked and
  not what the block around it did. Both of the gate's multi-line modes `next` past
  the rest of the program, so the tracking rule has to run before them.
- **A planted defect proves nothing unless the *old* check is run against it too.**
  Both of this gate's holes were confirmed by running `git show HEAD:` of the script
  against the planted tree and watching it report `clean`.
- **A gradient at 64x64 still comes to about a third of its raw size**, not a
  hundredth: the hundred-to-one deflation only appears at megapixel sizes, where
  the smooth base covers a far longer run. A small, fast entropy test therefore
  needs a floor well above that third, which is why nine tenths rather than, say, a
  half.
- **`tests/acceptance/support.rs::scratch` never removes its directory**, for any
  test in the acceptance suite. This machine held tens of thousands of them, enough
  that a `/tmp` glob failed with *argument list too long* — which is also how an
  attempt to measure the leak by globbing goes wrong. The workload tests are fixed
  by their own guard; the rest of the suite is in *Deferred*.

**Assumptions:**

- That `rigged:entry-name-overlong` is allowed to be refused as `ArchiveFault::EntryNameTooLong`
  rather than as `LimitKind::EntryNameBytes` — the container fault and the limit are the same
  refusal read at two depths, and `tests/acceptance/limits.rs` already allows for either. The
  walk accepts both, for that fixture and that kind only.
- That the `OWED` rows' reasons are right about *why* each fixture is missing. They were written
  from the figures and the corpus, not from an attempt to build each one.

*Task 2:*

- **That "100 MB" and "300 MB" in the texture row mean 10⁸ and 3×10⁸ bytes**, not mebibytes.
  Taken because at RGBA8 they are then exactly four times the megapixel figures beside them, and
  at mebibytes they are not.
- **That a workload wants a plausible rig shape where the table says nothing.** Keypoints per
  parameter, the split between bilateral and unipolar axes, the mix of interpolation modes within
  a track, the physics chain length, the response-curve point count and the tree's branching are
  all chosen by this generator and declared by nothing. Each is visible in `puppet.rs` and each
  would change a counter.
- **That generic channel names (`channel_0`) are right for a workload.** The names a source
  actually supplies are [performing.md](../requirements/performing.md)'s, and a generated
  workload inventing one would put a name into the corpus that nothing sanctions.
- **That `platform.md`'s stress keyframe density is reachable at a minute.** It is not, at the
  stress track count: one animation at 60 fps for a minute over 150 tracks is 540,150 keyframes
  against `TotalKeyframeCount`'s 262,144, so the loader would refuse it. **Task 4's
  `long-animation` must put its dense animation on few tracks** — eight tracks at 3,601 generates
  and validates, which this task checked.

*Task 3:*

- **That one texture per part is the right count.** `platform.md` carries no textures row at all.
  The corpus does, and the two rigs whose artwork is unpacked per part are the only ones that can
  speak to it — which is also the pair the artwork rows themselves rest on. A different count
  changes the per-texture size and therefore the PNG payloads, and nothing in the table would
  notice.
- **That clip lengths, the two-dimensional parameter share, the channel-mapping count and the
  physics-output count are plausible where the table says nothing.** Each is visible in
  `Dimensions::reference` and `Dimensions::stress`, each is a figure nothing measured, and each
  would move a counter. The clip lengths in particular only decide how keyframe times are spaced;
  nothing else reads them.
- **That `end_behaviour` should be cycled over all three.** A workload carrying one of them would
  leave the other two out of every figure measured against it, which is the same argument the
  artwork entropy choice rests on.

*Task 4:*

- **That *an animation of a minute or more at two keyframes* means two keyframes on each track**,
  rather than two in the whole animation. Both readings produce a valid fixture and `LONG-1` reads
  either; this one makes the low-density animation a set of curves that each hold a value and move
  to another, which is what the corpus says the commonest track is.
- **That a minute exactly satisfies *a minute or more*.** Longer costs keyframes linearly and
  asserts nothing further.
- **That `probe`'s rig is a carrier `LONG-1` can work with.** The dense tracks take the rig's
  parameters in order, so some of them drive a two-dimensional parameter and the keyframes there
  carry two coordinates. If S4 wants a specific parameter shape under the dense track, that is a
  change to this declaration rather than to the generator.



*Task 5 fixes:*

- **That every track carries at least two keyframes**, which is what makes the last
  keyframe's time the animation's declared span. `Problem::KeyframeTotalOutOfReach`
  states two as the floor, so a declaration that reached a track of one keyframe
  would be refused before this row saw it — but the row reads the span rather than
  asserting the floor.
- **That the generated workloads will stay eight-bit and non-palette.** The
  resident row reports a palette or sub-eight-bit payload as a finding rather than
  working out what it would cost resident. If a workload ever wants one, that is a
  decision about the GPU-resident row and not a gap in the test.
- **That nine tenths is the right floor for artwork entropy.** It is a floor
  against a pattern that deflates, not a measurement of real artwork, and nothing
  has measured how compressible real vtuber artwork is.

**Deferred:**

- **The just-over fixture for `ExtensionNamespaceCount`.** The kind and the check are in; the
  fixture is a row in `OWED` like every other, and lands with the corpus work.
- **Retiring the `OWED` rows.** That is tasks 2 to 4's output, which is the whole reason the half
  was blocked.
- **`stack.md`'s *On push* table and gate-5 prose.** One sentence, outside this task's scope.

*Task 2:*

- **The `reference`, `stress` and `long-animation` declarations themselves.** Tasks 3 and 4, and
  two of their rows are blocked above. The shapes were built and validated to prove the machine
  and then discarded rather than half-committed.
- **The `TOOL-1` test.** It reads the *loaded* puppet, so it needs `rigel-format` and belongs
  beside the acceptance suite with `rigel-workload` as a dev-dependency. Task 3's.
- **The digest manifest and whatever checks it**, which is the other half of *the generator is
  committed; its output is not*. Task 3 settles the storage.
- **Retiring the `OWED` rows.** Unchanged from task 1: the generator exists now, the fixtures do
  not.
- **`Achieved` as an assertion surface.** It reports; it does not test. See *Decisions*.

*Task 3:*

- **`LIM-4` as an acceptance test.** Its blocker — no `stress` workload — is gone, and its two
  halves are now writable: the 4× figures are already asserted as unit tests in `limits.rs`, and
  *`stress` loads successfully* is asserted by `TOOL-1`. Writing the criterion itself is the
  acceptance suite's job and not an implementer's, and it is scope beyond this task.
- **Retiring the `OWED` rows.** Unchanged: the generator and both workloads exist, the just-over
  fixtures do not.
- **`long-animation`.** Task 4.

*Task 4:*

- **`LONG-1` and `LONG-2` themselves.** S4's, and out of scope by the assignment: they belong to
  the evaluation pass and nothing in this feature plays an animation.



*Task 5 fixes. These are the review findings deliberately **not** fixed here,
each because it is larger than this feature.*

- **`limits_completeness.rs`'s *just over* is not asserted — the third
  declared-against-itself assertion.** `Rejection::LimitExceeded.declared` is the
  **declared** figure, so comparing it with `declared_limit(kind)` holds for any
  rejection of that kind: a fixture a thousand times over the limit satisfies the
  entry, and the just-under side is not asserted at all. A real fix needs
  `Rejection::LimitExceeded` to carry the **observed** value as a field, which is a
  change to the format crate's rejection type and beyond this branch.
- **`mesh.rs`'s `sin`/`cos` go to the platform libm** and are not bit-identical
  across implementations. Rounding to three decimals absorbs almost all of it; a
  coordinate within about 1e-6 of a half-thousandth boundary flips a digit, and
  `stress` emits of order twenty thousand coordinates. Harmless while
  `workloads-check.sh` runs only in the Linux job — **must be settled before the
  manifest check joins a Windows or macOS matrix.**
- **`every_owed_row_states_what_is_missing` asserts `why.len() > 20`**, so a kind
  can be parked with any twenty-one characters, and nothing stops `OWED` growing.
- **Peak memory of generation and of the suite is unmeasured.** `build()` returns
  the whole archive as a `Vec<u8>` after holding every PNG payload, and the three
  workload tests run on parallel threads. `tests/shared/counting_allocator.rs` has
  `peak_bytes_during` and is thread-local, so measuring is cheap — but it is a new
  assertion rather than a fix, and a ceiling nobody has chosen yet.
- **The scratch directories the rest of the acceptance suite leaves behind.**
  `support::scratch` removes a directory of the same name on the way in and never
  on the way out, so every test using it leaves its copy in the temporary
  directory. The workload tests are the ones that leave hundreds of megabytes and
  they are fixed; making the helper itself hand back a guard touches every test
  that calls it and is not this fix's scope.

**Tried and rejected:**

- **Allowlisting the `extensions` reservation as "owed a limit".** It would have put a real
  violation behind a stated exception, which is the construction the task exists to remove, and
  the script's own failure text argues against it.
- **Growing the vector instead of reserving it.** The first fix, and wrong: it removed the
  file-sized reservation and with it the only mechanical thing watching that collection. The
  gate's scope is the sizing expression — *what a loop then pushes is not covered*, as it prints
  on every run — and the walk only sees declared kinds, so the collection would have sat in
  neither. A defect visible for one run and invisible afterwards is worse than one never found.
- **`ExtensionNamespaceCount` at 64.** See *Decisions*.
- **Making the completeness walk a shell script.** It would have to re-parse `LimitKind` out of
  Rust source and shell out to `rigel-validate` to read a rejection back — two parsers to keep in
  step with the code, to reach what a test reaches by calling `load`.

*Task 2:*

- **Grid meshes.** They cannot reach the corpus triangle-to-vertex ratio at these mesh sizes, and
  the shortfall is silent. See *Decisions* and *Traps*.
- **Drawing keyframes per track and letting the total fall where it lands.** Drawing from the
  measured histogram alone gives a mean of about 4.98 against the corpus's 4.70 — uniform within
  each published bucket, which is an assumption the research does not settle — and either way the
  per-animation total misses the declared row, which is itself a declared dimension. The draw is
  for its *shape*; the total and the median are pinned.
- **Scaling the whole draw to hit the declared total.** It fixes the mean and moves the median,
  and the median is the figure the row states.
- **Choosing a per-workload seed until the median came out right.** The pins make it unnecessary,
  and a figure that holds because of the seed holds for no reason.
- **Rounding texture sizes and accepting a remainder on the artwork total.** A few hundred pixels
  out of twenty-five million is invisible in megapixels and still a declared dimension the loaded
  puppet would fail to reproduce. The remainder is factorised onto the last texture instead.
- **Reading a declaration from a file.** It would be a second thing to keep in step with the
  dimension table, and it would give the generator something to open.

*Task 3:*

- **Declaring `stress` with one animation at a keyframe per frame**, which is what
  `platform.md`'s prose asks for. It cannot be declared at the stress rows — see *Contradicts
  docs* — and `long-animation` is the fixture that carries it.
- **Committing the workloads rather than their digests.** Settled before this task; the
  measurement is now in the manifest rather than in an argument.
- **`sha256sum --check` as the comparison.** It would have made the manifest a file format
  somebody else owns, with no room for the byte count beside the digest, and the check could then
  not say *produced but not in the manifest* — which is the half that notices a new declaration
  nobody recorded.
- **A separate `workloads-record.sh`.** Two programs that have to agree about one file's format;
  `--record` on the checker is the idiom `allocation-bounded.sh --self-test` already carries.
- **Marking `TOOL-1` `#[ignore]` to keep the suite fast.** See *Decisions* and *Traps* — the profile
  overrides made the trade unnecessary, and an acceptance test nobody runs asserts nothing.

*Task 4:*

- **Giving the low-density animation a different track count from the dense one.** It would have
  made the pair differ in two things where `LONG-1` compares one, and the second difference would
  have been a figure nothing asked for.
- **A second home for the generation cost.** `crates/rigel-fixtures/README.md`'s *What the
  aggregate fixture costs* is the nearest durable place and belongs to the other corpus; inventing
  a parallel section here would have split a figure across two documents mid-feature. Reported for
  routing instead.


*Task 5 fixes:*

- **Trimming `allocation-bounded.sh`'s header to match what it did.** It was the
  cheap half of the choice the finding offered, and it would have left the project
  with a gate whose stated scope nobody could rely on. See *Decisions*.
- **Correcting `Achieved`'s doc comment instead of counting the fields.** Same
  shape of choice, same answer: `main.rs` prints those figures as the result of a
  run.
- **Keeping the GPU-resident row as crop area times the declared bytes per pixel.**
  That is the tautology — the declared factor appears on both sides and cancels,
  leaving the authored-pixel row restated. Demonstrated by declaring eight bytes
  per pixel against four-byte payloads: the old row passed, the new one names both
  halves.
- **Reading the expected end-behaviour token from `EndBehaviour::token()`.** The
  row exists because that function could answer "loop" for every variant it has.
- **Measuring the scratch-directory leak by globbing `/tmp`.** The glob covers
  every acceptance test's directory, not the workload's, and on this machine it was
  long enough to fail the command outright. The measurement has to be filtered by
  the workload's own label.

---

<!--
Cleanup rule for a completed task: keep the heading, the `done` status, and anything a fresh
session still needs. Delete the working detail. Decisions and handoff entries are never deleted
here — they move out at finish, to the documents that state the resulting rules.
-->
