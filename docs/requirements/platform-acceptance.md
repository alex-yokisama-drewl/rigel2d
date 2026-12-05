# Acceptance criteria — the render stage and its counters

The criteria that decide whether what gets built satisfies the counter half of
[platform.md](platform.md#how-this-is-verified-proposed), stage 7 of
[evaluation.md](../evaluation.md#7-render-proposed), and the obligations
[runtime.md](../runtime.md#counters-are-the-requirement-proposed) places on the runtime's
boundaries. Written from those documents **without sight of any implementation**, before the
render stage existed — which is the point, and
[testing.md](../testing.md#who-writes-what-decided) says why: a criterion derived from the code
can only establish that the code was written, so a build that renders something plausible and
misses the requirement would pass.

**Written 2026-12-05.** The colour and alpha convention it depends on was settled the same day
and is recorded in [decisions.md](../decisions.md); these criteria read it and do not reopen it.

## How to read this **[decided]**

**These are criteria, not tests.** The render stage is not built, so none has been run and none
has been confirmed failing. Each is written to the point where the test that implements it is
obvious: a fixture, an operation on it, and an assertion. The location is
[testing.md](../testing.md#harness-proposed)'s — `tests/acceptance/` for what a frame must
contain, and `tests/counters/` for the counted quantities, which does not exist yet.

**No criterion here sets a number.** Counter ceilings, the committed baseline and the CI gate
that fails above it belong to the subsystem that calibrates them; the soak belongs there too.
What these criteria fix is what each counted quantity *is*, that it is observable without a
graphics device, and that it moves with the thing it is named for. A ceiling over a counter
wired to the wrong quantity gates nothing, and nothing else in the project would catch it.

Each criterion carries a `How` — the tags are [concerns/](../concerns/README.md)'s: `test` is an
assertion in the suite, `script` a check in `scripts/`, `judgment` an agent reading code or
specification at review, `gate` a person looking at something. Where it is `gate`, what the
person looks at and what would count as wrong is stated with it.

**A criterion is never firmer than the requirement it traces to.** Each section carries the
status tag of the section it derives from, and links to it. Where a requirement could not be
made checkable, the row says so and the reason is in
[Criteria not written](#criteria-not-written-open) rather than being filled with a guess.

Identifiers are stable. A retired criterion keeps its identifier and is marked retired.

### The identifier prefixes **[decided]**

One prefix per question a reader arrives with, chosen not to collide with the prefixes already
in use in [puppet-acceptance.md](puppet-acceptance.md),
[deformation-acceptance.md](deformation-acceptance.md) and
[authoring-acceptance.md](authoring-acceptance.md).

| Prefix | The question it answers |
|---|---|
| `DRAW-` | What reaches the frame, in what order, and what a composite and a mask do to it |
| `CNT-` | Whether a counted quantity is reported, is exact, and counts what it is named for |
| `WARM-` | Whether everything a frame can need exists before the first frame is presented |
| `LOOP-` | What the frame loop does not do |
| `SURF-` | What the render surface carries, in every state including the ones nobody plans for |
| `CONV-` | The conventions a frame is produced in — matrix, axis, colour and alpha |

## The fixtures **[proposed]**

Described by what they carry, never by how they are encoded.
[puppet-acceptance.md](puppet-acceptance.md#the-fixtures-proposed) is the one catalogue and its
rules hold here unchanged: every fixture declares the current format version unless its name
says otherwise, and a `rigged:<defect>` fixture carries exactly one change.

`rigged` already carries a root composite, a cage with two part children, a part sharing a
texture with one of them, a part acting as a mask for another, a chain deformer with two part
children, a physics subtree, parameters, bindings, an animation and a channel mapping. `one-part`
is the smallest valid puppet. `reference`, `stress`, `long-animation` and `probe` are generated
from the committed dimension table by `crates/rigel-workload` using no project code. The
fixtures below are what the render stage adds.

| Fixture | What it carries |
|---|---|
| `grouped` | A cage root holding a **composite**, which holds two parts whose meshes overlap over a known extent, each referencing a texture whose alpha is a known constant below one over its whole rectangle. Transparency comes from the texture, because nothing in the format gives a part an opacity — see [Criteria not written](#criteria-not-written-open) |
| `grouped:flat` | The same cage root, the same two parts, the same textures and the same overlap, with **no composite** between the root and the parts. One structural difference from `grouped` and no other, which is what makes *the composite is not merely a container* observable at all |
| `masked` | A part masked by a second part; the **mask part sits beneath a cage driven by a parameter**, so its evaluated geometry moves while its rest geometry does not; and a third, unmasked part covering the same extent as a control. The fixture that separates a build resolving a mask against evaluated geometry from one resolving it against rest geometry — the two agree at the neutral keypoint and nowhere else |
| `masked:reference-removed` | `masked` with the mask reference deleted and nothing else changed, which is [puppet.md](puppet.md#what-a-puppet-is-proposed)'s incidental-reference case: the part survives unmasked |
| `render-variety` | One puppet exercising the render stage's whole variety at once: a composite inside a composite, a masked part inside the inner one, two parts sharing one texture, a deformer whose own transform is not invertible and is therefore inert, and a node whose composed transform is non-finite so that the tree stage's fallback fires. The allocation fixture — the per-path fixtures each cover one path, and these have never been drawn in one frame |
| `textures-many`, `textures-few` | A pair with equal part counts, equal meshes and equal tree shape, differing only in how many **distinct** textures the parts reference. The pair that separates a lookup from a search, and the pair the bind-per-texture question will be settled on when the counters are read ([runtime.md](../runtime.md#textures-reach-the-gpu-however-the-counters-say-proposed)) |
| `rigged:inert-bulk` | `rigged` with many added nodes that draw nothing — deformers and physics — and **no added parts**. Against `rigged`, the pair that shows per-frame render work follows what draws |
| `transform-chain` | A parent node rotated by a known angle and scaled **non-uniformly**, holding a child translated along one axis and rotated by a second known angle, holding a part whose vertices sit at known positions. Small enough to work by hand, and chosen so that the two matrix multiplication orders and the transposed linear part each give a different answer. Its hand-derived expected vertices are committed with it |
| `y-pair` | Two parts with identical meshes, one translated from the other by a positive `y` in puppet space. The fixture for the axis convention reaching the frame unflipped |
| `one-part` *(reused)* | The counter fixture: the smallest puppet, on which every per-frame counter has a hand-derived expectation committed with it |

**Fixtures this document names but cannot yet specify** are listed in
[Criteria not written](#criteria-not-written-open) with what each needs. They are recorded rather
than approximated, because a fixture built on a guess makes the criterion that reads it assert
the guess.

**A fixture introduced here will not be seen by the fixture-catalogue check**, which reads
`puppet-acceptance.md` and `deformation-acceptance.md` only. That check needs this document added
to its list in the same change that first generates one of these fixtures, or the rows above
stop being kept up by anything.

## A. Draw order is the tree's order **[proposed]**

Traces to [7. Render](../evaluation.md#7-render-proposed) and to
[the node tree](../format.md#the-node-tree-proposed), which declares per kind what draws.

| ID | Operation and assertion | How |
|---|---|---|
| **DRAW-1** | **Draw order is a depth-first walk of the tree, taking children in their stored order.** Produce one frame from `rigged` and record the order its parts are drawn in. Assert it equals the pre-order walk from the root, with the kinds that draw nothing of their own contributing nothing of their own to the sequence. Then reverse sibling order at every level ([ID-3](puppet-acceptance.md#a-every-entity-has-a-stable-identity-proposed)) and assert the recorded order reverses correspondingly. **Wrong build:** sorts the drawn parts by identifier, or groups them by texture to save binds — both invisible on a puppet whose parts do not overlap, and wrong on every puppet that does, which is every real one | `test` |
| **DRAW-2** | **Draw order does not depend on what is driving the puppet.** Over `reference`, drive every parameter to both ends of its declared range, play every animation to its end behaviour, raise every scene event the puppet listens for, and drop the source. Assert that at every frame the sequence of parts drawn is a **subsequence** of DRAW-1's walk order — subsequence rather than equality, because nothing in the requirements says whether the stage may skip a part, which [Criteria not written](#criteria-not-written-open) records. **Wrong build:** emits draws in the order bindings evaluated, or drops a part whose contribution is zero and re-inserts it elsewhere, which silently reorders an overlap mid-stream | `test` |
| **DRAW-3** | **An entry of a kind this build does not recognise is transparent to draw order.** On `rigged:future-minor-deformer-kind`, whose unfamiliar entry sits inside a recognised cage and carries a part, assert the part beneath it **is drawn**, and that it is drawn at the position the walk gives it — between the subtrees of its recognised siblings. **Wrong build:** skips the subtree of a kind it cannot interpret, so a file from a later build loses art rather than losing an effect; or hoists that subtree to the end, which reorders every overlap around it | `test` |
| **DRAW-4** | **A composite's children are drawn somewhere that is not the frame's surface, and the composite's result reaches the enclosing target exactly once.** On `grouped`, assert the two children's draws target something other than the surface the frame presents; that exactly one composition of that target into the enclosing target follows them; and that it occupies the composite's own position in DRAW-1's walk. **Wrong build:** draws the children straight to the surface, which is indistinguishable from the requirement on any puppet whose parts do not overlap — so the fixture's overlap is load-bearing and `grouped:flat` is why | `test` |
| **DRAW-5** | **Grouping changes the picture; a composite is not a container.** `grouped` and `grouped:flat` carry identical parts, identical geometry and identical textures, and differ only in whether a composite encloses the overlapping pair. The structural half is DRAW-4. The half that needs a person: render both and look at the overlap. **What counts as wrong:** the overlap region reading identically in the two, which means the composite did nothing; or the grouped one showing a seam, an edge or a darker band where the two meshes meet, which means the group was composited twice. **Why a gate:** the arithmetic of the group composite is a claim about values, and this project asserts on structure and never on pixels ([testing.md](../testing.md#not-tested-and-why-proposed)) | `gate` |
| **DRAW-6** | **A mask restricts the part that names it, by the mask part's *evaluated* geometry.** On `masked`, assert the masked part's draw is restricted by the mask part, and that what restricts it is that part's geometry **for this frame**. Drive the parameter that moves the mask and assert the restriction moves with it, while the control part beside it is unaffected. **Wrong build:** resolves the mask against rest geometry, which agrees with the requirement at the neutral keypoint and disagrees everywhere the rig is actually posed — the failure a rigger sees only in motion | `test` |
| **DRAW-7** | **A part no mask names is restricted by nothing, and the reference is resolved by identifier.** On `masked:reference-removed`, assert the part draws unrestricted and the frame is otherwise unchanged. On `masked`, rename and reorder every entity ([ID-2](puppet-acceptance.md#a-every-entity-has-a-stable-identity-proposed), [ID-3](puppet-acceptance.md#a-every-entity-has-a-stable-identity-proposed)), save, reload, and assert the **same** part restricts the **same** part in the frame. The identifier criteria assert the stored reference survives; this asserts the frame uses it | `test` |
| **DRAW-8** | **The render stage places geometry only from the quantities that are guarded.** A node's composed transform and its raw deformation offsets are **not** guarded — only the accumulated transform and the evaluated vertices are ([concerns/security.md](../concerns/security.md)). On `render-variety`, whose non-finite node makes the tree stage's fallback fire, assert every vertex in the emitted frame is finite, that it equals the stated fallback, and that no emitted value derives from the unguarded quantities. The code half is a script asserting the stage reads those two and no others. **Wrong build:** a consumer walking around [I2](../invariants.md#i2-nothing-but-rendered-puppet-content-ever-reaches-the-render-surface) by reading a pose value from before its guard — today prevented only by a doc comment | `test`, `script` |

## B. The counters are the requirement **[proposed]**

Traces to [How this is verified](platform.md#how-this-is-verified-proposed) and
[Counters are the requirement](../runtime.md#counters-are-the-requirement-proposed). There is no
reference machine for routine testing, so the counters carry the whole of the frame budget and a
criterion resting on wall-clock time is worthless here.

| ID | Operation and assertion | How |
|---|---|---|
| **CNT-1** | **Every counted quantity is reported, and reported with no graphics device present.** Table-driven over the quantities named in [How this is verified](platform.md#how-this-is-verified-proposed), **enumerated from that table rather than from a list kept here**, so a quantity added there is covered without an edit to this document. Advance `reference` for a frame on a host with no real GPU; assert every per-frame quantity is reported, and that none is absent, and none reads zero merely because nothing was submitted. **Wrong build:** a counter populated only once a real backend has run, so hosted CI reads zeros, every ceiling holds forever and the gate that carries the entire budget asserts nothing | `test` |
| **CNT-2** | **Counting is exact, repeatable, and changes nothing.** Advance `reference` over the same frames twice in one process and once in a fresh process; assert every per-frame counter is identical across all three. Then advance with counting enabled and disabled and assert the emitted frame is identical. **Wrong build:** a sampled or time-derived counter, which makes a ceiling flaky and then makes it generous; or instrumentation that perturbs the thing it measures | `test` |
| **CNT-3** | **Each counter moves with its own quantity and with nothing else.** Table-driven, a row per counted quantity, each naming the workload dimension that drives it **and a second dimension it must be independent of** — drawn parts against parameter count for draw calls; composites and masks used against part count for offscreen passes; vertices beneath deformers against texture count for vertices deformed; bindings read against tree depth for binding evaluations; texture content changing against frame number for bytes uploaded. Assert each counter changes with the first and not with the second. **Wrong build:** a counter wired to what the *file* contains rather than to what the *frame* did — offscreen passes counted as composites in the tree, so a build that renders a composite straight to the surface reports the pass it never performed, and [DRAW-4](#a-draw-order-is-the-trees-order-proposed) is the only thing that catches it. **This is the criterion a ceiling cannot replace**, and nothing else in the project checks it | `test` |
| **CNT-4** | **Name resolutions are zero, and zero is the assertion rather than a ceiling.** Advance `reference` across a window containing a source connecting, channel values arriving, a trigger firing, an animation reaching its end behaviour, the source dropping, and a second puppet being loaded alongside. Assert the counter is zero on every frame of it. A non-zero count is a defect and not a regression ([runtime.md](../runtime.md#counters-are-the-requirement-proposed)). **Wrong build:** resolves a channel name per packet rather than once at connect, which costs nothing on a fixture with one channel and grows with the rig | `test` |
| **CNT-5** | **Heap allocations in the frame loop are zero, counted exactly.** Under the counting global allocator, advance `render-variety` for several hundred frames from the first presented frame; assert zero. A budget rather than an invariant, and the figure binds tightly because the counter is exact rather than approximated ([I5](../invariants.md#i5-no-gpu-resource-creation-or-pipeline-compilation-happens-in-the-frame-loop)). **Wrong build:** allocates the frame's command stream, or a collection per composite, which is invisible on a fixture with one composite | `test` |
| **CNT-6** | **The per-operation quantities are reported per operation and attributed to it.** Table-driven over the per-operation column of [How this is verified](platform.md#how-this-is-verified-proposed), enumerated from that table as CNT-1 is. Load `reference` and assert load steps and bytes read are reported against **that load** and against no frame; save and assert bytes written; undo and assert bytes retained. The import row has no operation to measure yet and is recorded in [Criteria not written](#criteria-not-written-open) rather than left looking covered. **Wrong build:** folds a load's work into the first frame's counters, which both hides the load cost and poisons the frame ceilings | `test` |
| **CNT-7** | **Every counted quantity has a written definition and a fixture that pins it by hand.** On `one-part` — one part, one texture, one root — assert each per-frame counter equals an expectation **derived by hand from the definition and committed with the fixture**, not recorded from a run. Then assert each definition is written down beside the counter. **Wrong build:** a counter whose meaning is whatever the implementation happened to count, which the first baseline then makes permanent; the quantities for which no definition exists to write against are in [Criteria not written](#criteria-not-written-open) | `test`, `judgment` |
| **CNT-8** | **Cost grows no worse than linearly, per dimension.** Each per-frame counter on `stress` is no more than its `reference` value multiplied by the growth in **the dimension that drives it**, taken from [the dimension table](platform.md#the-reference-puppet-and-the-stress-puppet-proposed) and asserted per dimension rather than as one figure, because the table does not scale uniformly ([Cost grows no worse than linearly](platform.md#cost-grows-no-worse-than-linearly-proposed)). **Wrong build:** accidental quadratic behaviour, which makes a tool pleasant on small rigs and useless on real ones, and which every steady-state test on a small fixture passes | `test` |

## C. Everything a frame can need exists before the first frame is presented **[proposed]**

Traces to [I5](../invariants.md#i5-no-gpu-resource-creation-or-pipeline-compilation-happens-in-the-frame-loop),
to [What the stack settled](../runtime.md#what-the-stack-settled-proposed), and to the
*First-use work after the first presented frame* row of [the budgets](platform.md#the-budgets-proposed).

**These criteria are written against the stricter of two readings.** *Prepared before the first
presented frame* and *zero after frame one* are a frame apart, and they are a frame apart in the
documents too — see [Criteria not written](#criteria-not-written-open). Frame one is on stream
like every other, so the criteria below assert from the first presented frame **inclusive**, and
say so where it bites.

| ID | Operation and assertion | How |
|---|---|---|
| **WARM-1** | **No resource is created and no pipeline prepared from the first presented frame onward.** Over `reference` and `stress`, advance through a window that drives every parameter to both ends of its declared range, plays every animation to its end behaviour, and raises every scene event the puppet listens for. Assert the resource-creation and pipeline-preparation counters are zero on every frame of it, **including the first**. **Wrong build:** creates a render pass or a framebuffer on the first frame that reaches a given configuration — cheap metadata objects rather than a shader compile, and still a non-zero counter, and still the hitch the invariant is about | `test` |
| **WARM-2** | **The prepared set is enumerated from the puppet's own data at load.** Assert that what is prepared is a function of the loaded puppet and of nothing about the frames that follow: prepare from `rigged`, then advance it arbitrarily, and assert the prepared set is unchanged frame by frame. The fixture that makes the sharp edge bite — a configuration the puppet can reach but has not reached yet — **cannot be built from what the format specifies**, and that is recorded in [Criteria not written](#criteria-not-written-open) rather than approximated with a fixture that does not actually hide anything. **Wrong build:** prepares what frame one happened to touch, so a rarely-used expression stalls minutes into a stream, at a moment nobody is testing | `test` |
| **WARM-3** | **The prepared set is bounded by the puppet, not by the format.** Load `one-part` and `stress`; assert the preparation count at load is strictly smaller for `one-part`. Then load a `rigged:future-minor` variant declaring an unfamiliar value in a configuration-bearing field and assert nothing extra is prepared for it. **Wrong build:** prepares every combination the format admits, which satisfies WARM-1 completely, blows the puppet-load budget, and is invisible to every other criterion in this section — this is the one that sees it | `test` |
| **WARM-4** | **Preparing a second puppet never runs on the frame thread of one already displayed.** With `rigged` presenting, load `stress` alongside. Assert no frame of `rigged` carries a non-zero resource-creation counter, that no frame is skipped, and that `rigged`'s own draws are unchanged throughout. Install never runs on the frame thread of a puppet already being displayed ([evaluation.md](../evaluation.md)), and a hostile file must not be able to stall the render loop while it is being refused. **Wrong build:** installs inline, so loading a large puppet from a stranger is a visible stall on stream | `test` |
| **WARM-5** | **A replace prepares the new puppet before anything of the old one is released.** Reload `rigged` from a changed file while it is presenting; assert every frame until the swap carries the old puppet's draws, that the swap happens between frames rather than within one, and that no frame after it creates a resource. The peak of two puppets resident is accepted and is the price of the invariant ([runtime.md](../runtime.md)) | `test` |

## D. What the frame loop does not do **[proposed]**

Traces to [What the frame loop may not do](../evaluation.md#what-the-frame-loop-may-not-do-proposed).
Each rule there is counted rather than remembered, and each row here says what the count is taken
over.

| ID | Operation and assertion | How |
|---|---|---|
| **LOOP-1** | **Per-frame render work follows what draws, not what the tree contains.** `rigged:inert-bulk` against `rigged`: the added nodes draw nothing. Assert draw calls, offscreen passes and bytes uploaded are **equal** between the two. **Wrong build:** per-frame work proportional to tree entries, which is correct-looking on `rigged` and is the growth the deformer rows exist to warn about | `test` |
| **LOOP-2** | **Resolving what a part draws with is a lookup, not a search.** `textures-many` against `textures-few`: equal parts, equal meshes, different distinct-texture counts. Assert the per-frame iteration count spent finding each part's texture and its prepared configuration is **equal** between them — iterations, not evaluations, which is the distinction a per-frame-work assertion alone does not make. **Wrong build:** scans the texture list or the prepared set per part, which is free on a fixture and linear in the rig | `test` |
| **LOOP-3** | **A mask costs no search.** `masked` and a variant of it with many more parts and the same single masked part. Assert the per-frame iteration count attributable to the masked part is equal in both, and that the mask reference was resolved at install rather than per frame ([CNT-4](#b-the-counters-are-the-requirement-proposed) covers the name half; this covers the identifier half, which is a lookup and must not become a search) | `test` |
| **LOOP-4** | **Nothing in the frame loop resolves by name, creates a GPU resource, compiles a pipeline, or allocates.** The assertions are [CNT-4](#b-the-counters-are-the-requirement-proposed), [WARM-1](#c-everything-a-frame-can-need-exists-before-the-first-frame-is-presented-proposed) and [CNT-5](#b-the-counters-are-the-requirement-proposed); this row exists so that the rule table in [evaluation.md](../evaluation.md#what-the-frame-loop-may-not-do-proposed) has a criterion against each of its rows and a rule added there is visibly uncovered | `judgment` |
| **LOOP-5** | **A frame is produced even when there is nothing to draw.** On a puppet whose every deformer is inert and whose every pose has fallen back, and on a puppet carrying a root and no part, assert a frame is still produced and the frame count still advances. **Wrong build:** an early return on the nothing-to-draw path, which stops the stream rather than showing an empty one — and which [SURF-1](#e-the-render-surface-carries-puppet-content-and-nothing-else-proposed) would otherwise read as compliant | `test` |

## E. The render surface carries puppet content and nothing else **[proposed]**

Traces to [I2](../invariants.md#i2-nothing-but-rendered-puppet-content-ever-reaches-the-render-surface),
[I4](../invariants.md#i4-a-load-that-fails-never-replaces-what-is-already-displayed) and
[The render surface boundary](../runtime.md#the-render-surface-boundary-proposed).
[DEG-6](deformation-acceptance.md#h-nothing-degenerate-and-nothing-non-finite-reaches-geometry-proposed)
already carries the degenerate-geometry states; these are the states the render stage adds.

| ID | Operation and assertion | How |
|---|---|---|
| **SURF-1** | **In every state, the frame contains puppet draws and nothing else.** Table-driven over states: no puppet loaded; a load in progress; a load that failed; a scene item whose file is missing; a source dropped; a puppet carrying a root and no part; a texture that decoded but is referenced by no drawn part. Assert the frame's content is draws of loaded puppet content and nothing else — no placeholder, no error texture, no outline, no text, no checkerboard, no tint. **Wrong build:** the magenta missing-texture fill that is the industry habit, which an audience sees and which is worse than whatever caused it | `test` |
| **SURF-2** | **The stage has no capability to draw anything that is not puppet content.** Read at review, and asserted by a script over the stage's surface-facing path: nothing it accepts originates anywhere but a loaded puppet. This is the structural half — SURF-1 observes the states somebody thought of, and this one binds the states nobody did ([runtime.md](../runtime.md#the-render-surface-boundary-proposed)) | `script`, `judgment` |
| **SURF-3** | **A failed load leaves the frame identical, command for command.** With `rigged` presenting, attempt to **replace** it with each hostile fixture [puppet-acceptance.md](puppet-acceptance.md#the-fixtures-proposed) names. Assert the emitted frame is identical to the frame before the attempt, for every frame during the attempt and after it, and that the frame count advanced throughout. **Asserted on the emitted frame rather than on a rendered buffer**, because no test in this project requires a GPU ([testing.md](../testing.md#harness-proposed)) — the invariant's own *Checked by* line says buffer and cannot be run as written; see [Criteria not written](#criteria-not-written-open). **Wrong build:** clears the surface, or swaps in a partially built puppet, before the new one is complete | `test` |
| **SURF-4** | **Loading an additional puppet displaces nothing.** With `rigged` presenting, load `one-part` alongside. Assert `rigged`'s draws are unchanged and still in their order, and that the new puppet's draws are additional rather than substituted. Loading an additional puppet is outside [I4](../invariants.md#i4-a-load-that-fails-never-replaces-what-is-already-displayed) entirely, which is exactly why a build can get it wrong without failing SURF-3 | `test` |
| **SURF-5** | **A frame produced during a failure is a frame of the previous content, not an absent frame.** Over the states in SURF-1 that can arise while something is already displayed, assert no frame is skipped and no frame is duplicated beyond what the previous content implies. A frozen stream and a wrong stream are different failures, and this criterion and SURF-3 separate them | `test` |

## F. The frame has one convention **[proposed]**

Traces to [The frame has one convention](../runtime.md#the-frame-has-one-convention-and-every-consumer-converts-from-it-proposed),
settled 2026-12-05 as linear light with premultiplied alpha, and to the matrix and axis
conventions in [evaluation.md](../evaluation.md)'s *Tree transform and deformer evaluation*,
which are stated there precisely because the stage that consumes them is in another crate.

| ID | Operation and assertion | How |
|---|---|---|
| **CONV-1** | **A child's accumulated transform is `above * own`, with a column-major linear part.** On `transform-chain` — a non-uniformly scaled, rotated parent over a translated, rotated child — assert the emitted vertex positions equal the committed hand-derived expectation. The fixture is built so that the other multiplication order and a transposed linear part each give a different answer. **Wrong build:** either of those, each of which agrees with the requirement wherever an ancestor is unrotated or its scale uniform, and is wrong everywhere else — a puppet subtly wrong everywhere rather than obviously wrong anywhere | `test` |
| **CONV-2** | **No criterion in this document is implemented as a bit-wise comparison against a hand-written matrix.** An unrotated node's matrix carries `-0.0` where a literal identity carries `0.0`, because the entry is computed as `scale × -sin`; the two compare equal under `==` and differ bit-wise. Read at review over the tests implementing this section. **Wrong test:** digests a matrix and compares it to a literal, which fails against a correct build and is then "fixed" by changing the build | `judgment` |
| **CONV-3** | **The axis convention survives the render stage.** Puppet space has `+y` downward. On `y-pair`, assert the part translated by a positive `y` emits the greater `y`, and that the sign the render stage emits agrees with the sign the tree stage produced — no flip introduced anywhere in the stage. **This asserts the relation within puppet space and not where either part lands on the surface**, because nothing states how puppet space maps to the surface; see [Criteria not written](#criteria-not-written-open). **Wrong build:** a flip inside the stage, under which every structural assertion in this document still passes and every rig renders upside down | `test` |
| **CONV-4** | **One convention, never varied by platform.** Assert the emitted frame for one puppet and one set of inputs is identical on each supported platform's runner, and read at review that the stage carries no platform-conditional path. **Wrong build:** a `cfg` on the output convention, which puts the Studio-versus-Live divergence the shared runtime exists to prevent back inside the frame loop, and which each platform's own tests pass | `test`, `judgment` |
| **CONV-5** | **The surface the runtime requires is not an sRGB surface, and its colour space is pinned explicitly.** Assert the surface configuration the runtime asks for, and that it refuses rather than silently accepting one that would apply the transfer function a second time. **Wrong build:** an sRGB surface format — the thing a newcomer "fixes" to, which is why [decisions.md](../decisions.md) carries it | `test` |
| **CONV-6** | **Alpha is premultiplied and light is linear, measured at an output boundary rather than assumed.** A half-transparent white part over black, through Live's output into a capture host, measured against the value committed in [the transparency spike](../research/2026-11-27-transparency-spike.md). **What counts as wrong:** the straight-alpha value, which reads as a plausible picture rather than a fault, and which neither capture host documents or reports. **Not reachable in CI** — it needs a running host on a real desktop, and the output route is not built; recorded in [Criteria not written](#criteria-not-written-open) with what it waits on | `gate` |
| **CONV-7** | **A new output route is not integrated until its conversion has been measured.** Read at review, against any route added: a route integrated on the strength of its documentation is a route whose colour is wrong in a way no test covers. Both hazards the spike found were invisible by eye | `judgment` |

## Concern entries carried **[decided]**

The entries in [concerns/](../concerns/) tagged for this area, and where each lands. Entries not
listed here belong to other areas or to subsystems that do not exist yet.

| Concern entry | Criteria |
|---|---|
| performance — no first-use work after the first presented frame | WARM-1 … WARM-5 |
| performance — nothing in the frame loop resolves by name or scans linearly | CNT-4, LOOP-2, LOOP-3 |
| performance — every per-frame counter has a committed baseline ceiling | CNT-1, CNT-3, CNT-7 — the quantities; the ceilings are the next subsystem's |
| performance — per-frame counters scale no worse than linearly, reference to stress | CNT-8 |
| performance — the frame loop allocates nothing over a fixture exercising every stage at once | CNT-5 |
| performance — the runtime is advanced over the reference and the stress workloads | CNT-1, CNT-8, WARM-1 |
| performance — parts sharing one texture leave resident bytes and upload count unchanged | CNT-3, LOOP-2 |
| ux — the render surface's structure contains nothing but the render target, in every error state | SURF-1, SURF-2 |
| ux — no dialog or error state stops the frame counter advancing | LOOP-5, SURF-5 |
| ux — one broken scene item never blocks the rest | SURF-1, SURF-4 |
| security — a failed load leaves the displayed puppet unchanged | SURF-3 |
| security — no consumer reads a pose value from before its guard | DRAW-8 |

**Entries this document shows are missing from the checklists** are in the report that
accompanied it, not invented here: `concerns/` is grown by harvest and by the planning sweep, and
an acceptance document adding rows to it on its own authority would put the same rule in two
places with only one of them maintained.

## Criteria not written **[open]**

Each is a place where the requirements do not say enough for a criterion to be written without
inventing the answer. They are recorded rather than guessed, and they are routed as requirements
work, not filled in here. They are **ordered by what they cost**: the rows at the top block a
criterion outright, and the rows below them leave one standing but weaker than the requirement
deserves.

| What could not be written | What it needs |
|---|---|
| **Anything about blend modes, and the whole first word of *every blend, mask and composite combination*.** [runtime.md](../runtime.md#counters-are-the-requirement-proposed) and [concerns/performance.md](../concerns/performance.md) both require every blend combination a puppet uses to be prepared before the first frame. Nothing gives a part or a composite a blend mode, and nothing gives either an opacity: neither appears in [What a puppet is](puppet.md#what-a-puppet-is-proposed) nor in [the node tree](../format.md#the-node-tree-proposed). So the requirement either names a feature no document specifies or is vacuous, and there is no third reading. **Every fixture in this document takes its transparency from texture alpha** for this reason | A sentence saying whether a part and a composite carry a blend mode and an opacity, and if so what the set of modes is. Until then the warm-up obligation covers two of the three things it names, and the counter ceiling for the drawn-state dimension cannot be reasoned about |
| **The fixture that makes the warm-up sharp edge bite.** [runtime.md](../runtime.md#what-the-stack-settled-proposed) names the failure precisely — a configuration *discovered when a parameter first moves far enough to reveal a part that was hidden*. Under the format as specified a part cannot be hidden: there is no opacity, no visibility, and no stated rule permitting the stage to skip a part. So the set of render configurations a puppet reaches is fixed at load and **the failure mode the obligation exists to prevent has no fixture that can exhibit it.** [WARM-2](#c-everything-a-frame-can-need-exists-before-the-first-frame-is-presented-proposed) asserts the weaker, buildable form | The row above, or the culling row below. Either answers it; neither is answered |
| **Whether the stage may skip drawing a part.** A part entirely outside the visible extent, entirely covered, or entirely transparent — nothing says whether any of these may be skipped. This decides what a draw call counts and therefore what a draw-call ceiling means: a ceiling over a pose-dependent quantity is a ceiling over the pose the baseline happened to capture. [DRAW-2](#a-draw-order-is-the-trees-order-proposed) is written tolerantly because of it, and so is strictly weaker than the requirement deserves | A sentence saying whether culling happens and on what basis. *No culling* is a perfectly good answer and makes the counters simpler; what cannot stand is the question being settled silently by whoever writes the stage first |
| **Whether a composite with nothing to blend and no mask still costs an offscreen pass.** The dominant cost on the reference machine's integrated graphics, and the obvious optimisation. [evaluation.md](../evaluation.md#7-render-proposed) states the behaviour unconditionally; the dimension table gives *Offscreen passes per frame* a figure that follows the composite and mask count, which reads as unconditional, while its own prose warns that neither row is evidence about the other | One sentence. Until it exists, [CNT-3](#b-the-counters-are-the-requirement-proposed)'s offscreen-pass row cannot state the expected count for any fixture, and [CNT-7](#b-the-counters-are-the-requirement-proposed)'s hand-derived expectation on `one-part` — whose root is a composite — cannot be derived at all |
| **What a mask costs in passes, and whether a composite can carry one.** [platform.md](platform.md#the-reference-puppet-and-the-stress-puppet-proposed) says a mask and an offscreen pass are not the same thing, and gives the two rows the same figure. Separately, [evaluation.md](../evaluation.md#7-render-proposed) says masking applies to a composite's group, while [puppet.md](puppet.md#what-a-puppet-is-proposed) defines a mask as a reference **from one part to another** — and a composite is not a part | What a mask costs, and which kinds may carry one. Both are needed before the offscreen-pass counter has a definition |
| **What a mask does, beyond restricting.** Whether the mask part draws itself; whether a part may name several masks and whether those union or intersect; whether a mask may be inverted. None is stated anywhere, and all three are ordinary in the tools riggers come from | A paragraph in [puppet.md](puppet.md). [DRAW-6](#a-draw-order-is-the-trees-order-proposed) asserts only that the restriction follows the mask part's evaluated geometry, which every one of those readings satisfies |
| **How puppet space maps to the render surface.** `+y` downward is fixed in puppet space and nothing says where the surface's origin is, what extent of the puppet is visible, or what decides it. **Every structural assertion in this document passes unchanged under a vertical flip**, which is why [CONV-3](#f-the-frame-has-one-convention-proposed) is written within puppet space and is weaker than it should be | A sentence fixing the surface's origin and the mapping. The camera question behind it may belong to the player rather than the runtime, and saying which is itself the answer |
| **What *state changes* counts.** It is named as a per-frame counted quantity and defined nowhere. The only hint is an aside in [puppet.md](puppet.md) that a bind per distinct texture is a few dozen state changes per frame. [CNT-7](#b-the-counters-are-the-requirement-proposed) requires a written definition per counter; this is the one with nothing to write | A definition — which things change and which of those are counted. Without it the quantity cannot be hand-derived on `one-part`, and a ceiling over it enshrines whatever the first build happened to count |
| **What *estimated shaded pixels* estimates**, and whether an offscreen pass contributes its own target's area. The dimension table gives the figure and says it belongs to the runtime counters, which is where it comes from rather than what it is. Since offscreen passes are the dominant cost on the reference machine, the answer changes the quantity by a large factor | A formula, stated beside the counter. Then [CNT-3](#b-the-counters-are-the-requirement-proposed) gets its independent dimension and [CNT-7](#b-the-counters-are-the-requirement-proposed) gets its hand-derived value |
| **What a *puppet load step* is.** Counted per operation, defined nowhere, so [CNT-6](#b-the-counters-are-the-requirement-proposed) asserts that it is attributed to the load and not what it counts | A definition, as above |
| **Whether the first presented frame may create a resource.** [I5](../invariants.md#i5-no-gpu-resource-creation-or-pipeline-compilation-happens-in-the-frame-loop) and [concerns/performance.md](../concerns/performance.md) say *after frame one*; [runtime.md](../runtime.md#what-the-stack-settled-proposed) says *before the first presented frame* and *during load*; [vocabulary.md](../vocabulary.md) defines steady state as everything from the first presented frame onward, no warm-up excluded. The three readings differ by one frame, and frame one is on stream like every other | One wording, in all three places. Section C asserts the stricter reading and says so, which is a position rather than an answer |
| **Peak bytes during an import** has no operation to measure. Studio's import is not built | Nothing, yet. Recorded so that [CNT-6](#b-the-counters-are-the-requirement-proposed)'s table is visibly incomplete rather than looking finished |
| **The arithmetic of a group composite, and of premultiplied alpha**, cannot be asserted in the suite. Both are claims about values; this project asserts on structure and never on pixels, and no test requires a GPU | Nothing in the requirements — this is a stated limit of the harness. [DRAW-5](#a-draw-order-is-the-trees-order-proposed) and [CONV-6](#f-the-frame-has-one-convention-proposed) are gates for it, and the spike's measured values are the only numbers anyone has |

**[I4](../invariants.md#i4-a-load-that-fails-never-replaces-what-is-already-displayed)'s own
*Checked by* line cannot be run as written**, and that is a defect in the invariant rather than a
gap in the requirements. It says *assert the rendered buffer is unchanged*; a rendered buffer
needs a device and a pixel comparison, and the project has neither in CI.
[SURF-3](#e-the-render-surface-carries-puppet-content-and-nothing-else-proposed) asserts the
emitted frame instead, which is strictly stronger — command for command rather than pixel for
pixel — and the invariant's line should say so.
