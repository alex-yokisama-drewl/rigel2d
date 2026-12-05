# Phase 1 — the spike and the runtime

The current phase: which subsystems get built, in what order where order matters.

**Status:** agreed 2026-11-26. **Everything through S4d is done** — the table below carries the
date each one landed, and S4e is the first row that is not. `rigel-format` is the
first subsystem with production code: a puppet file can be read, validated and written, the
animation shape included. `crates/rigel-workload` now generates the workloads every budget in
[platform.md](../requirements/platform.md) is measured against, so the rest of the phase has
both a reader and something to read.

**`rigel-runtime` now evaluates.** A generated puppet installs to a handle graph and evaluates
to a posed tree through stage 5, with physics simulating and animation playing over time. **S4's
task 6b was withdrawn**: stage 6 had no deformation model to build against, that model has since
been agreed, and the work it creates is **S4b and S4c** rather than a task — see below. S4
closed at stage 5.

**The next subsystem is S5**, the render stage. Its groundwork is already on `master` — the
colour convention and the render acceptance criteria — and S4e has now given it a configuration
space to be written against. *What S4 onward inherit* below is what it is handed.

**S4e existed because writing S5's criteria found a hole in the format.** No document gave a part
or a composite an **opacity** or a **blend mode**, while [I5](../invariants.md) required every
*blend*, mask and composite combination to be prepared before the first frame — an invariant
naming a feature the format could not carry, and a warm-up obligation whose own motivating
failure could not be built as a fixture, because nothing could hide a part. The owner settled it
by adding the features rather than narrowing the invariant.

**S4d is no longer the last of the format work.** The paragraph below is kept as written because
its reasoning about S4d still holds; what it got wrong was a forecast, and a forecast is not
worth rewriting history over.

**S4d is the last of the format work**, and it closed the gap between `evaluation.md`'s claim
that an author can keep every transition *into and out of* a fallback continuous and a format
that carried only the *out of* half. The format is at **major 3**; there are two superseded
majors and [format.md](../format.md#the-version-is-readable-on-its-own-proposed) carries what
each break cost.

**The deformation model was agreed on 2026-11-29** and reaches every layer:
[deformation.md](../requirements/deformation.md) is a new requirements area,
[format.md](../format.md) goes to **major 2** with a cage and a chain deformer as node kinds and a
`joint` binding kind, and [evaluation.md](../evaluation.md) gains stage 6 and *Install
derivation*. A mesh group is now a **cage**, in the documents; the code rename rides with S4b.
This reopens `rigel-format`, which S2 and S2b closed.

**Reading the dimension table as a specification found defects two review rounds had not**,
under [platform.md](../requirements/platform.md)'s *The reference puppet and the stress puppet*:
rows describing a puppet that cannot exist, rows that are one measurement in two units, and a
paragraph promising a keyframe density the rows beside it cannot hold. A figure in that table is
a specification, and nothing had tried to satisfy one until a generator did.

## Where this phase ends, and why there

This phase ends at the runtime. It does not reach Studio or Live.

[README.md](../README.md) records that Studio's and Live's own designs are deliberately not
written — the design pass covered the format, the evaluation pass, the scene, the runtime's
boundaries and the stack, in the build order [overview.md](../overview.md) sets out. There is
nothing to decompose the two applications from, and a plan that listed them would be listing
guesses. Studio's design is a `tech-design` pass in the next cycle, and the concern entries this
phase seeded are waiting for it.

What this phase delivers is the library both applications embed, proven against generated
workloads, with the one question that could reopen the stack settled first.

## Subsystems

Ordered. `Blocks on` names what genuinely must come first; everything else may move.

| | Subsystem | Done when | Blocks on |
|---|---|---|---|
| S0 | **Transparency and alpha-output spike** | **Done 2026-11-27** — measured on Linux and Windows, recorded in [research/2026-11-27-transparency-spike.md](../research/2026-11-27-transparency-spike.md). The `[open]` in [performing.md](../requirements/performing.md#which-platforms-need-an-obs-plugin-decided) is resolved and the Game Capture capability tension answered. **macOS was not attempted** — no Mac was reachable — so Syphon alpha stays unobserved, which [platform.md](../requirements/platform.md) permits at its tier | Nothing |
| S1 | **Workspace and the push gates** | **Done 2026-11-27** — the workspace builds from a clean clone with `--locked`, the gates that have a subject run and are required on `master`, `scripts/test-record.sh` records a result, and *Running locally* and *Running it* were corrected from a verbatim container walk. Gate 3 waits for a counter baseline; [stack.md](../stack.md#on-push-proposed) says which gates are live and why | S0 |
| S2 | **`rigel-format`: read, validate, write** | **Done 2026-11-28** — a puppet archive round-trips byte-identically, the hand-authored malformed corpus is rejected with stale bindings accepted as a state, load limits bite before allocating, extension data survives untouched, and every write goes through the one atomic path. The third-party gate was run by the owner and found one defect, now fixed. A review sweep found the reader's work and memory unbounded in four shapes and a late task closed them; *What S4 onward inherit* carries what that leaves | S1 |
| S2b | **The animation stored shape** | **Done 2026-11-28** — per-segment interpolation, an end behaviour, triggers and a parameter's order and `mappable` flag are read, validated and written, each with its own validation rule and defect fixture. Three load limits landed. A review found a non-finite control point reaching the writer, a collection the writer never canonicalised, and four allocations with no limit check; all are closed. Nothing is evaluated — that half of section R is S4's | S2 |
| S3 | **The workload generator and the fixture corpus** | **Done 2026-11-29** — `crates/rigel-workload` generates `reference`, `stress`, `long-animation` and `probe` from the committed dimension table with no project code; each validates, loads, and reproduces every dimension declared for it, asserted by `TOOL-1`. Their bytes are held by a committed digest manifest checked at gate 2 rather than by committing the files. The two checks [concerns/security.md](../concerns/security.md) had described without implementing both exist, and the allocation gate found an unbounded reservation on its first run. Reading the dimension table as a specification corrected rows that described a puppet that cannot exist, separated rows that carried one measurement in two units, and moved the extreme keyframe density out of `stress` into a workload of its own | S2b |
| S4 | **The evaluation pass, stages 1 to 5** | **Done 2026-11-30** — a generated puppet installs to a handle graph with no name lookup and evaluates to a posed tree for given channel input, in the order [evaluation.md](../evaluation.md) sets, **through stage 5**; physics simulates and the integrator-stability sweep closed the `[open]` upper bounds as *no upper bound*; animation plays over time, and a release blends out. One parameter has one driver, enforced by the validator and now in both orders at the input boundary; stale bindings behave as specified; the name-resolution counter is zero. The review re-derived the five criteria whose tests their own implementer wrote and found one fixture gap, now closed by a fixture proven against a deliberately broken validator. **Stage 6 is S4c's** — see below | S2b |
| S4b | **The deformation model's stored form** | **Done 2026-11-30** — a puppet carrying a cage, a chain deformer and `joint` bindings reads, validates and writes byte-identically at format **2.1**; a 1.x file is refused by name with no migration path; `joints` survive a canonical save in authored order; an unfamiliar node or binding kind loads, stays inert and round-trips untouched; install work is a declared limit on a new `Basis::Work`, checked at **load**, because install cannot fail. The acceptance tests were commissioned **design-blind in three passes** and two of them re-derived work that already existed — both held. The review found two blocking defects a green suite did not: the link floor measured at the wrong precision, and a binding on an unfamiliar kind making a file unopenable | S4 |
| S4c | **Deformer evaluation: install derivation and stage 6** | **Done 2026-12-01** — influence is derived at install from rest geometry and never in the frame loop; a cage and a chain each deform what is beneath them, nesting sums displacements taken from rest coordinates outermost-last, and a deformer moves **node origins** as well as vertices, which `DEF-7` required and nothing had built. Stage 6 contains no division. Degenerate geometry reaches a fallback rather than a divisor, every row of the fallback table fires under its own test, and a physics anchor now carries a deformer's displacement of its own origin — assembled either side of stage 6, because composing after it double-applies the parent's. Two `Memory` load limits were added for quantities this stage materialises. The review found a cage with **no deformation binding at all** moving its art, from a guard taken in `f64` before a narrowing that saturates — the third appearance of that class | S4b |
| S4d | **The blend fields: `blend_in_duration` beside `blend_out_duration`** | **Done 2026-12-03** — a track carries both durations, stored, validated, written and round-tripped at format **3.1**, and the entering one is **honoured**: a track ramps up over its own duration from a clock of its own, and neither a loop wrap nor a seek re-enters it. The plan had scoped this format-only, on the reasoning that a blend-in must stay inert *until the enter-the-sum clock exists* — **which was wrong**: the clock that does not exist is the clearing-event **release** clock, and entry was already recorded by `play` and by a trigger firing. The rename cost a major, so there are now two superseded majors and each keeps its own fixture. The blind tests found a defect unrelated to blending in: a track declaring **no** blend-out took full weight on the frame of its own release, unreachable until a fixture mixed a zero with a non-zero | S4b |
| S4e | **Opacity, blend modes and the mask reference** | **Done 2026-12-05** — a part and a composite each carry an opacity a parameter may drive and a blend mode from `normal`, `multiply`, `screen`; a mask may restrict a composite, several union, one may be inverted, and a masking part is not drawn. Format **3.2**, additively: the reader takes a 3.1 `mask` as a one-entry array and the canonical writer emits only `masks`, so no file this build reads became unreadable. Opacity **multiplies** — the reversal of this subsystem's own opening decision, forced by writing the criteria: under a sum, *no change* is `0` and two bindings each halving a part cancel instead of quartering it. Each factor is clamped as it **enters** the product, because a completed grid position is the separable extension of the stored ones and is not bounded by them. `format.md` gained the mask section it had never had | S4d |
| S5 | **The render stage: command stream and backend** | Evaluation output produces an explicit command stream countable with no GPU present; the wgpu backend submits it; the warm-up pass begins every configuration the loaded puppet can reach, enumerated from puppet data; GPU resource creations are zero from the first presented frame onward on both workloads. **That assertion needs a multi-mask fixture to mean anything** — the runtime resolves only a node's first mask today, so a first-use test over *every mask combination the puppet uses* would pass on a build that never reached the second one | S3, S4c, S4e |
| S6 | **The counter gate, growth and soak** | Counters have a committed baseline, CI fails above it, growth is asserted per dimension on the stress workload, and the soak shows counters and resident bytes flat | S5 |

### Why S4 gives up stage 6, and why the deformation work is two subsystems

**S4 was scoped before the deformation model existed.** Its task 6b found that nothing anywhere
said how either producer of group offsets actually deforms anything, and it blocked. That model
is now settled — [deformation.md](../requirements/deformation.md),
[format.md](../format.md), [evaluation.md](../evaluation.md) — and the work it creates is larger
than a task.

**S4 therefore closes at stage 5.** It keeps what it has built and what it has left (the affine
accumulated transform, physics, animation over time), and task 6b is withdrawn rather than
carried. Its red `CHAIN` criteria go with it: they predate the model, and the commission against
[deformation.md](../requirements/deformation.md) restates them.

**The stored form and the evaluation half are separate subsystems, for the reason S2 and S2b
were.** S2b was deliberately the narrowest subsystem in this phase — the animation stored shape
and nothing that evaluates it — *so that the evaluation half stays whole rather than arriving in
two pieces*. The same argument holds here and the shape is identical. They are also different
crates with different doc slices: an implementer of S4b needs [format.md](../format.md) and
nothing about the frame loop, and an implementer of S4c needs
[evaluation.md](../evaluation.md) and the types S4b has already landed.

**S4b carries the `mesh group` → `cage` rename**, because that is the change the rename belongs
to. Renaming `NodeKind::MeshGroup` without reshaping it would be churn, and
[vocabulary.md](../vocabulary.md) asks for a rename to happen everywhere in one change.

**They are serial, and not because of the plan.** S4b reshapes types in `rigel-format` that S4's
branch is actively building against, so running them together means a rename landing underneath
an implementer. Nothing else about them is ordered.

### What does not block what

S3 and S4 both depended only on S2b and were independent of each other. S3 went first because it
gives S4 its fixture, not because S4 needed it to exist. S4 is therefore unblocked on both
counts, and its fixtures are generated rather than hand-built.

S2b sits between them and S2 because both touch animation data, and
[format.md](../format.md)'s animation shape is implemented nowhere. It is deliberately the
narrowest subsystem in the phase: the stored form and nothing that evaluates it, so that the
evaluation half stays whole in S4 rather than arriving in two pieces. S4b and S4c repeat that
shape deliberately, for the deformation model.

**S5 now blocks on S4c rather than on S4.** The render stage consumes evaluation output, and
until deformers evaluate, that output is a posed tree no deformer has touched — a command stream
built against it would be built against half the geometry the runtime will produce.

S0 blocked everything, and that was the point rather than an inconvenience — see below.

### Why S0 was first

S0 went before everything else because a bad answer would have reopened the stack choice. It did
not: the stack survives, and what the spike found instead was a colour hazard no document had
anticipated. The conditions it imposed are in
[stack.md](../stack.md#what-the-transparency-spike-settled-decided), the rule it produced is in
[runtime.md](../runtime.md), the route it decided is in [decisions.md](../decisions.md), and the
measurements are in
[research/2026-11-27-transparency-spike.md](../research/2026-11-27-transparency-spike.md).

### What S2 onward inherit

| | |
|---|---|
| **Gate 2 is green over an empty suite** | **Closed by S2.** `scripts/tests-ran.sh` fails on a zero, null or missing count, carries its own self-test, and runs in CI after the recording step. What it does *not* yet catch is a count that merely falls, which is now an `ops` entry |
| **Gate 5 cannot see the dependency graph** | It reads first-party source. The first registry dependency is the point at which "gate 5 green" and the claim in [decisions.md](../decisions.md) start to diverge, and the approved `security` entries — the SHA-pinning check and the locked-graph check — are what close it. **Due with the first dependency, not later** |
| **The Linux package list is a floor** | Established against crates with no dependencies. Whichever subsystem first pulls in windowing or the GPU establishes its packages the same way and extends [stack.md](../stack.md#running-locally-proposed) — verbatim in a bare environment, which is the standard the `ops` entry now sets |
| **A bare nested test directory is silently skipped** | [testing.md](../testing.md#harness-proposed) prescribes `tests/acceptance/` and `tests/counters/`; cargo discovers `tests/*.rs` and `tests/<dir>/main.rs` only. The first subsystem to add one needs a `main.rs` or an explicit `[[test]]` |
| **The backend is pinned on Windows** | Never left to wgpu's default selection, which chose the one backend that crashed on the machine measured. [stack.md](../stack.md#what-the-transparency-spike-settled-decided) carries the reason, alongside the surface-format and colour-space condition from the same spike |
| **Read the vendored wgpu source before porting** | Due in S5, where the render stage meets wgpu. The spike's port found the API differs across majors enough to make guesses worthless; [stack.md](../stack.md#moving-to-a-new-wgpu-major-decided) carries what it cost |
| **The S0 instrument is in git, not the tree** | S1 discarded `spike/alpha-sender/` as planned. [research/2026-11-27-transparency-spike.md](../research/2026-11-27-transparency-spike.md) carries the commit and the commands to recover it, which matters because macOS and a second Windows machine are both still unmeasured |

### What S4 onward inherit

| | |
|---|---|
| **A node's masks resolve to the first entry, and S5 must widen that** | The runtime takes `masks.first()`. Everything the array exists for — several unioning, one inverted, a composite masked — is a question about what is **drawn**, so it is S5's and `platform-acceptance.md` carries the criteria. **The trap is that S5's own first-use assertion hides it**: an assertion over *every mask combination the puppet uses* passes on a build that never reaches a second mask, so it needs a multi-mask fixture to mean anything |
| **The pose carries an opacity and a blend mode, and the two arrive differently** | An opacity is evaluated — the buffer resets to each node's stored value every frame and contributions multiply through. A blend mode is resolved **once at install**, an unfamiliar token to `normal` there, so no string comparison reaches the frame loop and `BlendMode::Unfamiliar` can never inhabit the pose. S5 reads both as plain indexed loads and must not re-derive either; [evaluation.md](../evaluation.md) *7. Render* says so |
| **Nothing proves the install-time work stays at install** | A fill completion is derived at install, and a build that completed an unstored grid position **per frame** instead would be correct, slow, and invisible to every output-based test, because the value is identical either way. [concerns/performance.md](../concerns/performance.md) carries the entry and records that the counter it needs does not exist |
| **Two assertions read as satisfied and are owed** | The combined allocation fixture *exercising every stage at once* has no fixture — two narrower measurements stand in — and resident pose bytes per node are unasserted, while the pose gained two buffers. Both are entries in [concerns/performance.md](../concerns/performance.md) and both now say they are owed. **This class recurred four times in S4e**: a debt row that overstated a fixture's cost, two criteria rows citing figures no fixture carried, and a checklist entry naming a counter nobody wrote |
| **The reader's cost is bounded by figures that are mostly provisional** | S2 found and closed four shapes where the reader's work or memory was unbounded — a quadratic string scan, a quadratic duplicate-member scan, an uncounted parse tree and three unbounded collections. The figures that now bound them are in `crates/rigel-format/src/limits.rs`, and most are still `Provisional`. **S3 committed the workload dimensions the limits table is derived from**, so the derivation now has a subject and `limits.rs`'s unit tests assert the 4× figures against it; what is still missing is `LIM-4`, the acceptance criterion over the same ground, which is a row below. Note the basis column: `Memory` means the figure is **not** a workload multiple and must not be re-derived as one |
| **The animation shape is stored, and S4 evaluates it** | S2b landed per-segment interpolation, an end behaviour, triggers, and a parameter's order and `mappable` flag — read, validated, written, round-tripped. **The evaluation half of [puppet-acceptance.md](../requirements/puppet-acceptance.md) section R is green**: composition, the clamp, the Bézier solve by bisection at a fixed count, end behaviour over time, trigger dispatch and lost sources. What section R does **not** cover is a stop — `performing.md`'s clearing rule has no implementation, and no criterion asks for one, so the gap is invisible to the suite |
| **Three limits are `Provisional` and paired with constants outside `limits.rs`** | `TriggersPerAnimation` (64) and `CoordinateCount` (1024) each have a matching constant in `crates/rigel-fixtures/src/puppet.rs`, pinned by a unit test, because that crate may not read `limits.rs`. Changing either figure means changing both. `CoordinateCount`'s figure was chosen so as not to answer the keypoint/keyframe arity question, which **S4 settled on 2026-11-29**; the figure stands and that justification has gone. The two now cover the same three sites from different moments — the limit is the reader's and fires before a parameter is resolved, the arity rule is the validator's and needs an axis count in hand. It is still not slack to tighten |
| **The aggregate keyframe limit cost two wrong figures before it bit** | 262,144, basis `Memory`. Each earlier figure was set against one ceiling without checking the next one down, and `format.md` under *Load limits* now carries all three ceilings in one table with their units. **A keyframe costs about 458 bytes charged and nearer 556 live**; the budget is enforced in charge units. Re-deriving this figure as a workload multiple is the error `KeyframesPerTrack` carries a note about |
| **The limit fixtures are expensive, and S3's workloads are larger** | The aggregate just-over fixture carries 145 MB and about five seconds into every acceptance run, and the fixtures suite peaks near 900 MB. It is the first fixture whose cost is visible at all. `crates/rigel-fixtures/README.md` carries the lever if it starts to matter |
| **`rigged:near-limit` tests nothing** | `PROVISIONAL_NODE_LIMIT` in `crates/rigel-fixtures` is 256 while `NodeCount` is 2,160, so the fixture is nowhere near the node limit its name claims. Regenerating it means two thousand nodes in the committed corpus, which is a decision rather than an edit. **Owed, and not assigned** |
| **Two checklist entries are tagged `script` and no script exists** | **Closed by S3.** The completeness walk is `crates/rigel-format/tests/limits_completeness.rs`, a test rather than a script because its subject is the limit table as data and a rejection read back from a load. The allocation check is `scripts/allocation-bounded.sh` at gate 5, and it found a stored collection with no limit on its first run — the claim the entry makes for it, met unasked. Both entries now name a check that exists |
| **Every `ValidRange::max` is `None`, and that is the answer rather than a gap** | **Closed by S4's integrator-stability sweep.** There is no upper bound: the stability frontier is a property of the runtime's fixed step, not of the file, so a figure in the validator would pin a rig's validity to a constant invisible from the file and refuse on one build what loaded on another — and it sits two orders of magnitude below what the suite already requires a file to be allowed to declare. The measured frontiers are recorded as what **Studio** should warn at. Lower bounds are declared and validated |
| **The fuzz target bounds one input, not the campaign** | `drive` runs on a worker thread with a per-input timeout, which is what catches a hang. A hung thread cannot be killed, so the run fails and the thread dies with the process. A subsystem adding a slower loader path should check the figure still has margin |
| **The corpus is written by our own canonical writer** | So every fixture satisfies every writer rule, and no fixture can show that the *reader* accepts a container ordinary tooling wrote. This is what let a defect reach a human gate. The `data` entry that closes it is table-driven over the canonical-serialisation list and is not yet written |
| **A texture's pixel area is unbounded** | Each side is capped; the product is not, so a legal texture is a gigabyte of pixels at upload. The format crate only reads the header. **Deferred by the owner rather than owed to a subsystem** — it is a hardening item, and nothing should block on it |
| **The workloads are generated, not committed, and the manifest is what holds them** | `crates/rigel-workload` writes `reference`, `stress`, `long-animation` and `probe` into a directory given on the command line; `crates/rigel-workload/digests.txt` carries a digest and a byte count per file and `scripts/workloads-check.sh` regenerates and compares at gate 2. **A subsystem asserting against a workload regenerates it rather than expecting it in the tree**, and a change that moves the bytes fails the check by name rather than quietly changing what every acceptance test means |
| **`LIM-4` is writable now and is not written** | Its blocker was the absence of a `stress` workload and that is gone. The 4× figures are already asserted as unit tests in `limits.rs` and *`stress` loads successfully* is asserted by `TOOL-1`; what remains is the criterion itself, which is the acceptance suite's job. `crates/rigel-format/tests/acceptance/limits.rs` says so in its header. **Owed to whichever subsystem next touches section J** |
| **Most limits still have no just-over fixture, and the debt is declared rather than paid** | `LIM-1` asserts that every `LimitKind` sits in exactly one of the completeness walk's two tables — `JUST_OVER` or `OWED` — not that `OWED` is empty. A file one entity over four times a `stress` dimension is a generated artifact of thousands of entities, so each owed row needs a declaration in `crates/rigel-workload` or a hand-authored fixture where the figure is small enough. `ExtensionNamespaceCount` joined the list in S3. **The generator exists; it is not what is missing** |
| **A rejection carries the declared figure, never the observed one** | `Rejection::LimitExceeded.declared` is the limit itself, so an assertion comparing it with `declared_limit(kind)` holds for *any* rejection of that kind — a fixture a thousand times over the limit satisfies it, and the just-under side is not asserted at all. `limits_completeness.rs` has exactly that assertion and says so. Closing it means adding an observed value to the format crate's rejection type. **S4 or S5, whichever next touches `Rejection`** |
| **`mesh.rs`'s `sin` and `cos` go to the platform libm** | Rounding coordinates to three decimals absorbs almost all of the difference, but a value within about 1e-6 of a half-thousandth boundary flips a digit, and `stress` emits of order twenty thousand coordinates. Harmless while `workloads-check.sh` runs only in the Linux job. **Must be settled before the manifest check joins a Windows or macOS matrix** |
| **The acceptance suite's scratch directories are never removed** | `tests/acceptance/support.rs::scratch` removes a directory of its own name on the way in and never on the way out, so every test calling it leaves a copy behind; tens of thousands accumulated on one machine, enough that a `/tmp` glob failed outright. The workload tests carry their own guard because they leave hundreds of megabytes; making the helper hand back a guard touches every caller. There is now a `performance` entry for it |
| **Peak memory of generating a workload is unmeasured, and so is the suite's** | `build()` returns the whole archive as a `Vec<u8>` after holding every PNG payload, and the three workload tests run on parallel threads. `tests/shared/counting_allocator.rs` has `peak_bytes_during` and is thread-local, so measuring is cheap — what is missing is a ceiling nobody has chosen |
| **`long-animation` is played** | **Closed by S4.** `LONG-1` plays it start to end and `LONG-2` asserts a seek agrees with a reference scan. Two things that survive: the reference scan is over a fixture that is **not linear** — the generator puts a stepped, an inverse-stepped and a Bézier segment into every eleven keyframes — so the scan samples keyframe times and the interiors of linear segments only, the other modes being `INTERP-1`'s and `INTERP-5`'s. And a **seek is correct by construction rather than by assertion**: there is no cursor, so the failure mode the checklist entry names cannot occur today, and nothing would catch a cursor added later |
| **An `OWED` row can be parked with any twenty-one characters** | `every_owed_row_states_what_is_missing` asserts `why.len() > 20` and nothing more, so the table can grow against a reason nobody reads. A weak assertion over a debt table is how the debt stops being countable |
| **The deformation model is designed and nothing is built** | The subsystems are S4b and S4c above; this row is what an implementer of either inherits. The format goes to **major 2**: a mesh group becomes a cage holding rows, columns and an extent, a chain deformer becomes a node kind, a part loses its chain deformer, and a `joint` binding kind arrives. `rigel-format` was closed by S2 and S2b and this reopens it, so **every limit, validation rule and canonical-order rule it landed is in scope again** — including the completeness walk, which will fail until each new limit sits in `JUST_OVER` or `OWED` |
| **`evaluation.md` conflicts the moment S4 merges master, and the resolution is stated** | S4's branch rewrote stages 1–5 and added the non-finite rules; master rewrote stage 5–6 and added *Install derivation* against the older text. **Take S4's text for stages 1–5 and the non-finite section, and master's for stage 6 and install.** The conflict is deliberate: a conflict git shows you beats a follow-up nobody makes. **S4 merges master before its next task** — it also needs the `CHAIN` criteria gone, since task 6b is withdrawn and they are the red tests that belonged to it |
| **The `mesh group` → `cage` rename is done in the documents and not in the code** | Deliberate: renaming `MeshGroup` without reshaping it is churn, so the rename rides with the format reshape as one change, which is what [vocabulary.md](../vocabulary.md)'s rename rule asks for. Until then `NodeKind::MeshGroup` and the documents disagree **by design**, and a reviewer should not close the gap by renaming alone. **The rename must also take the code comments**, which are easy to miss because they are prose rather than identifiers — `crates/rigel-fixtures/src/puppet.rs` describes four nodes as being under *the mesh group*. And **nothing checks code comments for banned vocabulary**: `scripts/docs-check.sh` reads documents only. A check over `crates/**/*.rs` is worth adding **after** this rename and not before, because before it the check needs an allowlist for the legitimate `MeshGroup` occurrences, and an allowlist is the churn this row exists to avoid |
| **The stored form exists and nothing evaluates a deformer** | S4b landed the whole of it — both node kinds, the `joint` binding, every validation rule with its own rejected fixture, the install-work limit, and unfamiliar-kind material carried through untouched. **A deformer loads and does nothing**, which is the correct state: `DEG-2`, `DEG-3`, `DEG-4`, `DEG-6`, sections F and I, and the *evaluated geometry* halves of `UNK-1` and `UNK-4` are all **S4c's** and their tests are already written and `#[ignore]`d naming what they wait on |
| **S4c's behavioural core has no implementation-blind coverage, and the reason recorded for it was wrong** | Sections B, C, F, H and the evaluated halves of L are asserted entirely by unit tests **inside the implementation module**, written by the authors of the code — which [testing.md](../../.claude/rules/testing.md) names as the arrangement that encodes the code's assumptions. The deferral blamed missing fixtures (`cage-one-cell`, `chain-straight`, `nested-rest-coords`, `rigged:cage-singular`), but the unit tests build those same shapes in code, so an acceptance test could have. **What is missing is the blind author, not the fixture.** This is the largest residual risk S4c leaves, and whoever schedules the acceptance rows should commission them design-blind, as section S's were |
| **The acceptance criteria amended on S4c's branch are confirmed** | **Confirmed by the owner on 2026-12-03**, each on its own merits: `CHN-6`, `NEST-3`, `WORK-7`, `DEG-1`, `DEG-2` and `DEG-5`. The amended wording stands and is the criterion. None was edited to make a test pass — each was false (`WORK-7` said figures were owed that exist), unfalsifiable (`DEG-2`'s clause could not fail), arithmetically wrong (`CHN-6` claimed a strip's width is preserved generally, where blending two rigid frames differing by `d` scales a perpendicular offset by `cos(d/2)`), or too weak (`NEST-3`, which was strengthened). But [testing.md](../../.claude/rules/testing.md) says a wrong criterion is **a finding**, not an edit, and the rule exists because the author of a build is the worst judge of whether a criterion is wrong or merely inconvenient. The row stays because the amendments are only legible as amendments in git history, and a session reading `deformation-acceptance.md` cold must not re-raise them. **What the confirmation does not do is licence the route**: the next wrong criterion is still a finding, reported and not edited. The later review held that line — `DEG-3` was reported, not edited — and `WORK-7` is the one to learn from, because it did not only correct a false claim, it **added a limit dimension** (the puppet-wide total of a cage's `rows * columns`), which is a criterion gaining a requirement from the person building against it |
| **Four acceptance criteria are wrong as written, and that is the owner's to settle** | `VER-9` says every fixture declares the current major *with the superseded fixtures as the only exceptions*, and `rigged:breaking-version` declares a major **ahead** of this build — which is the whole of what `VER-2` asserts — so no corpus can satisfy it. `BLEND-5` asks for a seek to before the first keyframe and names only a fixture whose animation loops, where the seek wraps and the clause is unobservable. `BLEND-2`'s *the entry frame* is underdetermined between zero elapsed time and the first frame after the play command. `END-2` says a stopped animation contributes nothing *once any blend it declares has completed* while [format.md](../format.md) cites it for *a stop takes effect at once* — the row cannot tell the two builds apart. **Each was reported and not edited**, and each is implemented to a stated reading with the reasoning at the test. Confirm the readings or restate the rows |
| **`BRK-3` is singular and there are now two breaks** | It says *the new major* and *the superseded major*, written when there was one of each. `FormatVersion::SUPERSEDED` is a list and `rigel-fixtures` names a constant per break, so the code says what the criterion cannot. Belongs to [deformation-acceptance.md](../requirements/deformation-acceptance.md), which S4d did not touch |
| **A blend duration is bounded, and the premise that argued for it was false** | **Closed 2026-12-03.** `blend-duration-within-bounds` refuses anything above **1.25 seconds** at either end, with a just-over fixture per field and the bound expressed in the published JSON Schema as well as in the reader. The figure is **arbitrary** and recorded as arbitrary; it began at 1.0 and moved because `rigged:blending` needs a blend-in longer than twice its loop for `BLEND-5` to span the two wraps that row asserts its premise on. **The security sweep that raised this said `1e300` was legal and it never was** — `numbers-finite` judges finiteness at the single precision evaluation uses, so anything above about `3.4e38` has always been refused. The rule is still worth having at `3.4e38` seconds of release tail, but the worked example was fiction and had reached three documents. **What is still `[open]` is whether refusing the file is the right answer** — a three-second fade is unusual rather than dangerous, and the link floor's split, validator for the divisor and Studio for *too short to have been meant*, probably belongs here too. [open-questions.md](open-questions.md) carries it |
| **The entry clock is per-animation state the soak has never run** | `Playback::since_entry` stops accumulating past the animation's longest blend-in, which is what keeps it bounded over hours. Nothing asserts that in a soak, and S6 owns the soak. `concern_the_frame_loop_allocates_nothing_while_a_track_blends_in` covers the allocation half meanwhile |
| **`DEG-3` is wrong twice and was deliberately left alone** | It says a descendant origin passed through an overflowing deformer *rests at its authored origin*. The origin a node falls back to is its **accumulated** one, carrying its ancestors' transforms and whatever its own bindings drove; and *authored* picks the reading S4c settled **against** — the overflowing contribution is dropped and the pose is kept as the pass has it, including an inner deformer's finite contribution. `DEG-3`'s own fixture carries one deformer and cannot tell the difference. The code and both fallback tables agree with each other and not with the criterion |
| **The guard-then-narrow class has now appeared three times** | S4b's review found it in the link floor; S4c's found a cage with **no deformation binding at all** moving its art, because `CageRest::at` guarded in `f64` and stored an `as f32` that saturates to infinity. Every **stored** narrowing is covered by `VAL-18` at load — *finite, judged at the precision the runtime evaluates in* — but a **derived** number has no validator standing behind it, and that is where this one was. `composing.rs` and `resolve.rs` narrow stored values and **have not been audited** for the shape |
| **`scripts/allocation-bounded.sh` scans two modules and S4c's two holes were outside both** | It reads `decode.rs` and `archive.rs`. The derived influence store and the cage grid points materialised into `resolve::rest_vertices` were both found by hand — which is how the holes the script was written for were found. Its header no longer claims a scope it lost; **choosing a new scope is its own work**, because most of what a widened gate found in the runtime would be noise needing an `ALLOWED` entry apiece |
| **The CI workflow ran every gate twice, and a cancelled duplicate blocked the merge** | **Closed.** The concurrency key gave a `push` run `refs/heads/<branch>` and a `pull_request` run the PR number, so the whole workflow ran twice on the same commit — and both attach checks under the same required names, so a macOS job the runner queue times out at fifteen minutes left a `cancelled` check blocking the merge with `enforce_admins` on. Fixed by not double-triggering: `push` covers same-repo branches, `pull_request` covers forks, and every job is skipped when the pull request comes from this repository. [stack.md](../stack.md) *On push* carries it |
| **Three fixtures have no catalogue row, and the stored-binding aggregate is still owed** | `derived-influence-over-limit`, `cage-grid-points-over-aggregate` and the two `joint-binding-count-*` are not in [deformation-acceptance.md](../requirements/deformation-acceptance.md)'s fixture table, which `VAL-12` and `VAL-13` read; `scripts/docs-check.sh` reports rather than fails until the backlog is paid. Separately, the puppet-wide aggregate of **stored** deformer binding values is the one deformer limit still owed — `derived-influence-bytes` does not discharge it, being what install derives rather than what the file states |
| **The composed length-scale clamp is the only `[open]` with code built against it** | `[1/64, 64]`, applied once to the product at stage 4, `NaN` to `1`. A guard against collapse and **not an answer**: [deformation.md](../requirements/deformation.md) says what settles the bounds is a figure chosen against a real rig, and there is none on disk. The test repeats the constant rather than reading it off the implementation, so moving the figure fails a test rather than silently travelling with it. The `[open]` stays open |
| **The install charge is sound, and S4c must keep it that way** | The limit is checked at **load** because install cannot fail ([I4](../invariants.md)), so S4c writes an install that must stay inside a bound already committed. **Where a term's unit of work is not constant the charge multiplies by what makes it vary** — a point beneath a chain costs its chain's joint count, because its arc position is found by searching the polyline, and the fill is charged per stored component. Over-charging is safe; under-charging is the hole. If S4c binary-searches the arc table the chain charge can be tightened, and until then it is deliberately generous |
| **A floor on the *composed* link is owed and is not expressible at load** | The stored scale and the stored rest length are each above their own floor, and their product can still underflow. That is `DEG-3`'s fallback territory and **S4c's**: it cannot be a closed form over stored counts, because the scale is driven |
| **The workloads carry no opacity binding, so *revisit culling on measurement* would answer itself wrong** | `rigel-workload` generates **deformation and transform bindings only** — they alternate, and no other kind is emitted. So no part of `reference` or `stress` is ever invisible, and a measurement of what culling would buy returns **zero by construction**, for a reason having nothing to do with real rigs. The *no culling* decision is explicitly to be revisited on measurement, and the only workloads that carry the budget cannot exhibit the case. **The owner named the workload that matters**: a garment with dozens of print options, every one of them fully transparent except the selected one. That is a *selector* — each option is visible at its own keypoint, so it is reachable, so the install-time test *invisible at every keypoint* never fires on it and only per-frame culling would help. **Owed before S6 measures or commits a ceiling:** an opacity dimension on the generator, including a selector group, and a corpus pass for how common the pattern is. Note the second-order cost the owner raised, which is real and already paid once — *no culling* is not only a rule but the reason S5's plan is built at install and the frame only fills it in. Install-time culling leaves that structure intact; per-frame culling does not | S6, before the ceilings | [platform.md](../requirements/platform.md), `rigel-workload` |
| **The deformer dimensions are placeholders, and S6 is what needs them** | Five rows in [platform.md](../requirements/platform.md) are `Provisional` with their reason stated in the table: no measurement exists, because the corpus research counted deformers only inside node totals and says node counts are not comparable across the two formats. **A corpus pass counting deformers by kind, cage resolution, joints per chain and nesting depth is owed before the per-frame counters commit a ceiling against these files** |
| **Two inherited nits nobody has closed** | A cycle running through a node of an unrecognised kind is named by no rule, because `acyclic` walks typed nodes while containment and parent resolution walk the whole stored tree. And `WORK-7`'s sixth quantity — the puppet-wide aggregate of stored deformer binding values — sits in neither table of the completeness walk, because both key on `LimitKind` and nothing declares it; `format.md` now marks it owed. Neither lets a value past a limit today |
| **`moves_a_physics_anchor` is correct now** | **Closed by S4c.** It read *a binding on a node at or above a physics node* as *a binding that moves that node's anchor*, which a deformation binding does not. A deformer now displaces descendant origins, so the predicate asks whether the deformer is above the **physics node** itself, and `the_physics_anchor_predicate_agrees_with_the_pass` checks each row against what driving the parameter does to the simulation. **`rigged` cannot discriminate** — its two physics nodes sit one under the other, so a shape with one physics node directly beneath a deformer is what the fifth row adds |
| **The evaluation pass runs through stage 5, and the conventions it fixed are now written down** | Stages 1–5 evaluate, physics simulates, animation plays over time, and section R's evaluation half is green. The **matrix** convention — column-major linear part, `above * own` — and the **axis** convention — `+y` downward, a gravity multiplier of one meaning `980` puppet pixels per second squared — are in [evaluation.md](../evaluation.md) *5–6* rather than in a doc comment, because **S5's renderer needs both** and would otherwise guess. The axis figures were read off the reference puppet's geometry rather than declared in any file: if `+y` down is wrong, gravity pulls every rig's hair upward and the fix is one constant |
| **A stop is specified and not implemented** | [performing.md](../requirements/performing.md) settles the fallback-idle question with *Stopping is a rule, not a trigger* — an animation started by an event that can clear is released when it clears, so *source regained* needs no trigger. [format.md](../format.md) now states it too. **The runtime does not do it**: `Runtime::stop` is a host command taking effect at once, and nothing clears an event or releases what it started. So *reconnection is continuous* holds in the requirements and not in the code. **Owed, and not assigned** |
| **Both blend questions are answered, and S4d built the second** | **Closed.** A track carries `blend_in_duration` and `blend_out_duration`, and both are honoured. What is left is the clearing-event release clock, which still has no scene to raise events — `driving::blend_weight` reads the leaving ramp off `playhead − length` only because that *is* the elapsed time in the one case the end behaviour released. The entering clock is its own accumulator and is the shape the clearing-event one will take |
| **Studio's drive and a sending channel now refuse each other in both orders** | `set_channel` used to accept a value onto a parameter Studio was driving and stage 1 discarded it in silence, while the reverse order was refused — so which base driver won was decided by call order, which is precedence. The slot is now held by whoever claimed it first. **The product half is the owner's and is not blocking:** whether grabbing a parameter mid-tracking should override live input instead of being refused. Studio does not exist yet, so nothing turns on it today |
| **A node's composed transform and its deformation offsets are not guarded, and S5 must not read them** | The non-finite substitutions happen where the fallback is knowable — the rest transform in the tree stage, a dropped offset in the geometry stage — so only the accumulated transform and the evaluated vertices are safe to place geometry with. The guards cannot move to the accessors: the rest transform lives in the resolved puppet, not in the pose. Enforced today by a doc comment and a `security` entry; **S5 is the first subsystem that could violate [I2](../invariants.md) here** |
| **Install work is unbounded, and the bound belongs at load** | A sparse two-dimensional parameter's fill solve is cubic in `rows + columns`, and a parameter whose keypoints lie on a diagonal maximises it. Repeated across the parameter count, a file from a stranger makes an install take minutes. **Install cannot fail ([I4](../invariants.md)), so there is no refusal path once it starts** — the check has to be at load. A `performance` entry carries the fixture; the measurement is owed. **S4b or S4c** |
| **Two physics arity rules are stated and unchecked** | A physics node's `output_source` and `output_scale` are *per axis of that parameter* in [format.md](../format.md), `limits.rs` bounds them because it says so, and no rule compares either length against the parameter's axes — the reference puppet and the in-crate subject both slip through, the latter with **both lists empty**. The `one-entry-per-axis` rule is named so it can take them without a rename. `clamp.rs`'s physics branch reads axis zero's range whatever the axis count, for the same reason. Both **S4b's** |
| **The counter set is S6's, so most frame-loop checklist entries rest on judgment** | The frame loop is allocation-clean and name-free **by construction**, and measured so on small fixtures — but `Counters` carries only the name-resolution count, and `tests/counters/` and `tests/soak/` do not exist. Entries tagged `test` with no assertion behind them are listed in [concerns/performance.md](../concerns/performance.md). The cheapest one does not wait for S6: **no test advances a runtime over the `reference` or `stress` workloads** — only `probe` and `long-animation` — so *behaviour at realistic scale is known* has no evidence for this pass, and the generator and the counting allocator both already exist |
| **Three acceptance criteria belong to subsystems that do not exist** | `INTERP-3` asks for keyframe insert, delete and undo, which needs Studio's timeline; `CLAMP-7` gates an authoring interface; `ORD-1`, `MAP-1` and `MAP-2` are written in terms of *the targets Live offers* and are asserted over the runtime's derived list, so they move if Live ever derives it itself. `DET-1` and `ADD-5` each name the reference puppet for a clause it does not satisfy and use `rigged:three-deform` for the clause. **Restate or reassign when the owning subsystem is planned** |
| **Section S runs whole** | Every criterion in [puppet-acceptance.md](../requirements/puppet-acceptance.md) section S runs and passes against the fixture its row names, so the shipped fill rule is the specified one and these are regression guards. **The scale question stays open**: `rigged:sparse-grid-transform` is built so that the additive and multiplicative readings agree on it, and [evaluation.md](../evaluation.md) section 3 owns the condition under which they do |
| **Global-over-per-cell is settled and now covered** | [evaluation.md](../evaluation.md) section 3 rules that the fit is least-squares over **the parameter's stored positions**, and that `f(1,0) + f(0,1) - f(0,0)` is a consequence of that on a single-cell grid rather than a second rule. The two readings agree on any grid small enough to hold one cell, which every grid in the corpus was until `rigged:sparse-grid-nonseparable` — a 3x2 whose stored data interacts, built so that `GRID-4` can separate them. `GRID-4` runs and passes, so a per-cell build no longer passes everything that exists |
| **A latent two-rules-from-one-defect in `keyframes-ordered`** | A `NaN` keyframe time compares as neither before nor after, so a file naming it also names `numbers-finite`. No fixture reaches it. Left alone deliberately: changing a rule's behaviour for a case no fixture covers is how a corpus quietly stops meaning what it says |
| **Most generated fixtures have no catalogue row, and now a check says how many** | The fixture catalogues in [puppet-acceptance.md](../requirements/puppet-acceptance.md) and [deformation-acceptance.md](../requirements/deformation-acceptance.md) describe what a fixture carries; the generator produces far more than they describe. **Four separate S4b tasks reported it independently before anything checked it**, which is what *a bug found twice is a process failure* means here — the corpus grows every task and nothing made the prose keep up. `scripts/docs-check.sh` now counts it and names each one. It **reports rather than fails**, because the backlog mostly predates this subsystem and a failing check would block every commit until it is paid; **it becomes a failure once the count reaches zero**, and that step is the point of declaring the debt rather than silently carrying it |
| **Acceptance criteria for [deformation.md](../requirements/deformation.md) are commissioned** | **Done** — [deformation-acceptance.md](../requirements/deformation-acceptance.md) carries them, written design-blind before any implementation, and `docs/README.md` indexes it. The `CHAIN` criteria that predated the model are restated there rather than patched: `CHAIN-4`'s behavioural half is `NEST-5`, which pins the distinction the model turns on — nested chains **sum**, and blending across the joints of two chains is the weight partition the model refuses, which no containment rule can catch because the tree is identical either way. **This row said they were not commissioned until 2026-11-30**, which would have sent an S4b implementer to write criteria that already existed |

### Raised by the S1 review and not settled

Nothing here blocks a subsystem. The unadopted entries are for `finish-cycle`.

**The licence is settled** — `MIT OR Apache-2.0`, chosen by the owner on 2026-11-27 and carried
by `LICENSE-MIT` and `LICENSE-APACHE` at the repository root. S1 had written the same string into
the workspace manifest without authority and it was removed; the manifest now declares it because
the licence exists, rather than in place of one. The repository was already public and therefore
already published, which is why this was settled ahead of the subsystem rather than before a
release.

| | |
|---|---|
| **Proposed checklist entries not adopted** | The S1 review proposed more `docs/concerns/` entries than were approved — a secret scan in CI, a committed fixture set for gate 5, a `Cargo.lock` checksum assertion, a `panic = "abort"` grep, and a container job for the documented setup. They are in the review's record on `feature/s1-workspace-and-gates`. `finish-cycle` should revisit them rather than re-derive them |

## Acceptance criteria

Commissioned from `acceptance-planner` per area, which must not be shown an implementation.
Timing differs by area because the `[open]` sections that would change the criteria resolve at
different points.

| Area | When | Why then |
|---|---|---|
| [puppet.md](../requirements/puppet.md) | **Done**, refreshed 2026-11-27 and again with S4e on 2026-12-05 — [puppet-acceptance.md](../requirements/puppet-acceptance.md) | Its `[open]` on the compatibility promise is a signal from the owner and changes no criterion. The refresh was due because the physics, track and authoring-payload decisions moved the requirement under criteria already written |
| [platform.md](../requirements/platform.md) | **Counter and render half done 2026-12-05** — [platform-acceptance.md](../requirements/platform-acceptance.md), design-blind, before S5 starts. The rest with S6 | The counter half can be commissioned now. The soak length is settled at four hours and the deadline-miss figures stand as written, provisional until the calibration sitting |
| [performing.md](../requirements/performing.md) | **Due now** | S0 is done and the `[open]` that decides the output path is resolved |
| [authoring.md](../requirements/authoring.md) | **Partly done** — the operations settled on 2026-11-26 are in [authoring-acceptance.md](../requirements/authoring-acceptance.md); the rest is next cycle | Studio is not in this phase |
| [deformation.md](../requirements/deformation.md) | **Commissioned 2026-11-29**, design-blind, before S4b starts | A new area with no criteria at all. The commission also restates `CHAIN-1` to `CHAIN-4`, which predate the model — `CHAIN-3` is ambiguous about whether a joint is moved by the author or driven by a parameter, and `CHAIN-4` reads as forbidding the derived influence the model depends on. Its authoring half specifies Studio operations this phase will not build, which is the usual shape: the criteria are durable and the tests wait for a subject |

The planner's most useful output is the gaps it finds in the requirements. Those route back into
`docs/requirements/` before the subsystem they affect starts.

### The tests, and why they are not written yet **[decided]**

[requirements/README.md](../requirements/README.md) draws the line: *a criterion is confirmed
failing when its test is written, not when it is specified.* The criteria are design-blind and
durable. The tests that implement them are not yet writable, and the reason is concrete rather
than a matter of sequencing.

`crates/rigel-format/src/lib.rs` is a doc comment. There is no type to call, no error to match
on, and no `rigged` fixture — and `rigged` is a puppet archive, so building one by hand is the
format's own job. An agent writing the tests today would have to invent the crate's public API
and its encoding, which is the design and the implementation both, and would destroy the
independence the tests exist to provide.

**The tests are therefore written at the start of S2, before the implementer runs** — the
ordinary `feature` shape, `acceptance-planner` and then `module-dev`. Two things have to hold,
and both are easy to lose:

- **The implementer never writes the acceptance tests.** Tests written by the author of the code
  encode the code's assumptions ([testing.md](../testing.md)). The criteria are already written
  design-blind, so the test-writing agent *implements* them rather than deriving them, and it
  may read [format.md](../format.md) — a test that loads a file has to know the encoding.
- **`rigged` is hand-authored and uses no project code.** A fixture produced by our writer and
  then read by our reader asserts only that we agree with ourselves. This is the rule
  [puppet-acceptance.md](../requirements/puppet-acceptance.md) already puts on the generated
  workloads, and it holds here for the same reason.

### What blocked S2 — settled 2026-11-27

**S2 was gated on requirements gaps, not just on S1.** Writing criteria against
[puppet.md](../requirements/puppet.md) turned up places where the requirement did not say enough
for a criterion to exist without inventing the answer, recorded in the *Criteria not written*
table at the foot of
[puppet-acceptance.md](../requirements/puppet-acceptance.md#criteria-not-written-open). Three of
its rows bore on the format. Commissioning the criteria early is what surfaced them before any
code could settle them by accident, which was the point of the early commission.

| Row | How it was settled |
|---|---|
| **Which kinds of data are authoring-only** | **Dissolved rather than answered.** The authoring-only set turned out to be an import identifier and a content hash per part plus two axes — tens of kilobytes against a workload budgeted at hundreds of megabytes of texture — so the split was withdrawn and the player loads the whole structure. [FILE-6](../requirements/puppet-acceptance.md#n-one-file-decided) and FILE-7 are retired; [decisions.md](../decisions.md) carries why |
| **Whether physics is a node** | **It is**, and it also displaces its own node's transform and contains only physics, which makes a pendulum chain an ordinary subtree. It reads its own previous-frame transform, so the one-frame delay is deliberate and does not accumulate down a chain. Its reference to the parameter it drives is incidental, so a deletion cascade can never reach artwork through one |
| **The term for the part of an animation that drives one parameter** | **Track.** Defined in [vocabulary.md](../vocabulary.md), which also records *lane* — inochi2d's word for it — as a term this project does not use |

The table's remaining rows still do not block S2: the determinism tolerance is a figure the
evaluation pass needs, the unparseable-extension texture case is disclosed rather than fixable,
and the unknown-polarity import path decides whether a criterion is live or dormant on a path
Studio owns.

**Raised by that round and settled 2026-11-28, before S3.** The workload table had no dimension
for tracks per animation or keyframes per track, because the corpus counted `.motion3.json`
files rather than the curves inside them. Measured in
[2026-11-28-animation-dimensions.md](../research/2026-11-28-animation-dimensions.md); the table
now carries three rows rather than two, because the per-track and per-animation keyframe figures
do not derive from each other.

## Due before the subsystem that needs them

Not blocking the plan. Each is due before its subsystem starts, and named here so it is not
discovered late.

| Question | Due before | Lives in |
|---|---|---|
| **Whether a completed grid position may leave the range its stored values sit in, per component.** An unstored position is the separable extension of the stored ones, which is not bounded by them — settled for an **opacity** on 2026-12-05, where each factor is clamped as it enters the product. The mechanism belongs to the extension and not to opacity, so it reaches every component: a **transform's scale** completed to a negative value flips a node, from a file nothing refuses, and nothing in the project asserts against it. Predates S4e and is not its defect | The subsystem that next touches composition | [evaluation.md](../evaluation.md) — *Composition is additive*, beside the opacity bullet |
| **What the offscreen-pass dimension actually counts.** [platform.md](../requirements/platform.md)'s dimension table gives *Offscreen passes per frame* the same figure as the masks-and-composites row while its own prose says neither row is evidence about the other, and the table has no dimension for blend modes or opacity at all — so `reference` and `stress` cannot exercise the warm-up claim over the configuration space S4e creates | S6, which commits the ceilings | [platform.md](../requirements/platform.md) — *The reference puppet and the stress puppet* |
| Whether a texture has a pixel-area limit, and what figure | Not a subsystem — **deferred by the owner on 2026-11-28**, on the principle that the tool works first and is hardened second | [open-questions.md](open-questions.md) |

The rows that stood here on the soak length, on a puppet changed on disk, and on configuration
in the write path have all been answered in the documents that own them, and were struck when
that was noticed rather than left to be rediscovered.

## Carried out of this phase

Seeded by the planning sweeps on 2026-11-26 and not actionable until the applications have a
design. They are recorded so the Studio cycle inherits them rather than re-deriving them.

- The accessibility entries, which bite on Studio's custom canvases and Live's control surface.
- The ops entries covering packaging, release and failure on a user's machine.
- The documentation defects both sweeps found, which are being routed separately and are not
  waiting on this plan.
- **The deformation authoring operations** — moving vertices, the brush and its falloff, relax,
  symmetry, creating a deformer, and refusing an edit made between keypoints. Specified in
  [deformation.md](../requirements/deformation.md) and owned by Studio, which this phase does not
  reach. They are specified now because they constrain the model that S4b and S4c build, not
  because they are near.
