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

**Extended the same day**, against the two `[decided]` sections the first pass's gaps produced —
[A part carries an opacity and a blend mode](puppet.md#a-part-carries-an-opacity-and-a-blend-mode-decided)
and [A mask restricts a node by another part's evaluated geometry](puppet.md#a-mask-restricts-a-node-by-another-parts-evaluated-geometry-decided)
— and against [I5](../invariants.md#i5-no-gpu-resource-creation-or-pipeline-compilation-happens-in-the-frame-loop)
tightened to *from the first presented frame onward*. The criteria those gaps were blocking are
the `DRAW-9` … `DRAW-13` rows, `WARM-6`, and the amendments to `DRAW-1`, `DRAW-2`, `WARM-2` and
`WARM-3` that those answers made necessary. What stayed open stayed open.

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
| `DRAW-` | What reaches the frame, in what order, and what a composite, a mask, an opacity and a blend mode do to it |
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
| `grouped` | A cage root holding a **composite at a known opacity below one**, which holds two **fully opaque** parts whose meshes overlap over a known extent. The group's opacity is what makes the grouping observable: composed once, the overlap shows the upper part at that opacity; composed per member, it shows one semi-transparent part through another |
| `grouped:flat` | The same cage root, the same two parts, the same overlap, with **no composite** — the two parts carrying the composite's opacity each instead. One structural difference from `grouped` and no other, chosen so that a build treating a composite as a plain container produces `grouped:flat`'s picture from `grouped`'s file |
| `blend-modes` | An opaque background part with one part per blend mode drawn over it — `normal`, `multiply` and `screen` — each mode used exactly once in the whole puppet, over a shared overlap region. The fixture on which the prepared set is enumerable by hand, and on which a build that silently treats an unsupported mode as `normal` is caught |
| `late-blend` | A puppet whose **only** `screen`-blended part, and only masked node, carries an **opacity of zero at every parameter's neutral keypoint** and reaches full opacity only at one end of one parameter's declared range. Built to exhibit the warm-up failure [runtime.md](../runtime.md#what-the-stack-settled-proposed) names, and **it no longer can**: nothing is culled, so a part at zero opacity is drawn and its configuration is reached on frame one. What it still does is separate a build that enumerates the prepared set at **load** from one that enumerates it on the **first frame** — a frame apart, and the only two places left where they can differ |
| `opacity-driven` | A part whose opacity is driven by a parameter across its whole declared range, a sibling part carrying **no** opacity at all, and a composite carrying one over both. The fixture for *a node carrying none is fully opaque*, for *a parameter may drive it*, and for the render state an opacity must **not** create |
| `masked` | A part masked by a second part; the **mask part sits beneath a cage driven by a parameter**, so its evaluated geometry moves while its rest geometry does not; and a third, unmasked part covering the same extent as a control. Both committed sample points below are inside the mask's region at the neutral keypoint and outside it at one end of the driving parameter. The fixture that separates a build resolving a mask against evaluated geometry from one resolving it against rest geometry — the two agree at the neutral keypoint and nowhere else |
| `masked:reference-removed` | `masked` with the mask reference deleted and nothing else changed, which is [puppet.md](puppet.md#what-a-puppet-is-proposed)'s incidental-reference case: the part survives unmasked |
| `masked:two` | A node carrying **two** masks whose hard-edged regions overlap partially, with four committed sample points: inside both, inside each one alone, and outside both. The fixture that separates a union from an intersection and from a build that keeps only the last mask it read |
| `masked:inverted` | `masked:two` with one of the two masks **inverted** and nothing else changed, so the same four sample points answer the other way |
| `masked:composite` | A **composite** masked by one soft-edged part, holding two opaque parts whose meshes overlap over a known extent |
| `masked:members` | The same mask applied to each of those two parts separately, the composite carrying none. Not a different picture by accident: this is the shortcut [puppet.md](puppet.md#a-mask-restricts-a-node-by-another-parts-evaluated-geometry-decided) says is **not** equivalent, and the seam at the overlap is what the pair exists to show |
| `render-variety` | One puppet exercising the render stage's whole variety at once: a composite inside a composite, a masked part inside the inner one, every blend mode used, an opacity driven across its range, two parts sharing one texture, a deformer whose own transform is not invertible and is therefore inert, and a node whose composed transform is non-finite so that the tree stage's fallback fires. The allocation fixture — the per-path fixtures each cover one path, and these have never been drawn in one frame |
| `textures-many`, `textures-few` | A pair with equal part counts, equal meshes and equal tree shape, differing only in how many **distinct** textures the parts reference. The pair that separates a lookup from a search, and the pair the bind-per-texture question will be settled on when the counters are read ([runtime.md](../runtime.md#textures-reach-the-gpu-however-the-counters-say-proposed)) |
| `rigged:inert-bulk` | `rigged` with many added nodes that draw nothing — deformers and physics — and **no added parts**. Against `rigged`, the pair that shows per-frame render work follows what draws |
| `rigged:future-minor-blend-unfamiliar` | Defined in [puppet-acceptance.md](puppet-acceptance.md#the-fixtures-proposed), which is the one catalogue. Read here for two things the file side has no use for: the prepared set must not grow for the unrecognised token, and the part must still be drawn |
| `transform-chain` | A parent node rotated by a known angle and scaled **non-uniformly**, holding a child translated along one axis and rotated by a second known angle, holding a part whose vertices sit at known positions. Small enough to work by hand, and chosen so that the two matrix multiplication orders and the transposed linear part each give a different answer. Its hand-derived expected vertices are committed with it |
| `y-pair` | Two parts with identical meshes, one translated from the other by a positive `y` in puppet space. The fixture for the axis convention reaching the frame unflipped |
| `one-part` *(reused)* | The counter fixture: the smallest puppet, on which every per-frame counter has a hand-derived expectation committed with it |

**Every fixture above is specifiable from the requirements as they stand.** The one that was
not — a configuration a puppet reaches only once a parameter has moved — is `late-blend`, and it
became buildable when a part gained an opacity. Where a criterion is still weaker than its
requirement, the reason is in [Criteria not written](#criteria-not-written-open) and is never a
fixture built on a guess.

**A fixture introduced here will not be seen by the fixture-catalogue check**, which reads
`puppet-acceptance.md` and `deformation-acceptance.md` only. That check needs this document added
to its list in the same change that first generates one of these fixtures, or the rows above
stop being kept up by anything.

## A. What reaches the frame, and in what order **[proposed]**

Traces to [7. Render](../evaluation.md#7-render-proposed), to
[the node tree](../format.md#the-node-tree-proposed), which declares per kind what draws, and to
the two sections that own what a mask does and what an opacity and a blend mode are:
[A part carries an opacity and a blend mode](puppet.md#a-part-carries-an-opacity-and-a-blend-mode-decided)
and [A mask restricts a node by another part's evaluated geometry](puppet.md#a-mask-restricts-a-node-by-another-parts-evaluated-geometry-decided).

**The walk and the drawn sequence are different sequences**, and every row below depends on the
difference. A mask part is never drawn, so the parts a frame draws are the walk's parts **minus
the ones a stated rule removes**. The only such rule today is the masking one; whether anything
else may be removed is the culling question, still open in
[Criteria not written](#criteria-not-written-open).

| ID | Operation and assertion | How |
|---|---|---|
| **DRAW-1** | **Draw order is a depth-first walk of the tree, taking children in their stored order.** Produce one frame from `rigged` and record the order its parts are drawn in. Assert it equals the pre-order walk from the root, with the kinds that draw nothing of their own contributing nothing of their own to the sequence **and with `rigged`'s mask part removed** — `rigged` carries a part acting as a mask for another, and a mask part is not itself drawn, so a walk taken whole is the wrong expectation and fails against a correct build. Then reverse sibling order at every level ([ID-3](puppet-acceptance.md#a-every-entity-has-a-stable-identity-proposed)) and assert the recorded order reverses correspondingly. **Wrong build:** sorts the drawn parts by identifier, or groups them by texture to save binds — both invisible on a puppet whose parts do not overlap, and wrong on every puppet that does, which is every real one | `test` |
| **DRAW-2** | **Draw order does not depend on what is driving the puppet, and what is absent from it is absent by a stated rule.** Over `reference`, drive every parameter to both ends of its declared range, play every animation to its end behaviour, raise every scene event the puppet listens for, and drop the source. Assert at every frame that the sequence of parts drawn **equals** DRAW-1's walk order with the mask parts removed — equality, not a subsequence, because **nothing is culled**: a part outside the visible extent, a part entirely covered by another and a part at **zero opacity** are all drawn ([evaluation.md](../evaluation.md#7-render-proposed), settled 2026-12-05). The masking rule is the only thing that removes a part from a frame, and it removes it from every frame rather than from some. Include in the window a part driven to zero opacity and back, and a part driven entirely outside the extent the frame is drawing into. **Wrong build:** emits draws in the order bindings evaluated; or skips a part at zero opacity, which is the tempting case and the worst of the three — a fade passes **through** zero on every rig that has one, so the draw-call counter would flicker frame to frame and its ceiling would be a ceiling over whichever pose the baseline happened to capture | `test` |
| **DRAW-3** | **An entry of a kind this build does not recognise is transparent to draw order.** On `rigged:future-minor-deformer-kind`, whose unfamiliar entry sits inside a recognised cage and carries a part, assert the part beneath it **is drawn**, and that it is drawn at the position the walk gives it — between the subtrees of its recognised siblings. **Wrong build:** skips the subtree of a kind it cannot interpret, so a file from a later build loses art rather than losing an effect; or hoists that subtree to the end, which reorders every overlap around it | `test` |
| **DRAW-4** | **A composite's children are drawn somewhere that is not the frame's surface, and the composite's result reaches the enclosing target exactly once.** On `grouped`, assert the two children's draws target something other than the surface the frame presents; that exactly one composition of that target into the enclosing target follows them; and that it occupies the composite's own position in DRAW-1's walk. **Wrong build:** draws the children straight to the surface, which is indistinguishable from the requirement on any puppet whose parts do not overlap — so the fixture's overlap is load-bearing and `grouped:flat` is why | `test` |
| **DRAW-5** | **Grouping changes the picture; a composite is not a container.** `grouped` and `grouped:flat` carry identical parts, identical geometry and identical textures, and the same opacity in total — one on the group, one on each member — differing only in whether a composite encloses the overlapping pair. The structural half is DRAW-4. The half that needs a person: render both and look at the overlap. **What counts as wrong:** the overlap region reading identically in the two, which means the composite did nothing; or the grouped one showing a seam, an edge or a darker band where the two meshes meet, which means the group was composited twice. **Why a gate:** the arithmetic of the group composite is a claim about values, and this project asserts on structure and never on pixels ([testing.md](../testing.md#not-tested-and-why-proposed)) | `gate` |
| **DRAW-6** | **A mask restricts the node that names it, by the mask part's *evaluated* geometry.** On `masked`, assert the masked node's draw is restricted by the mask part, and that what restricts it is that part's geometry **for this frame**: the committed sample point inside the mask's region at the neutral keypoint is admitted there and excluded once the driving parameter has moved it away, while the control part beside it is unaffected. **Wrong build:** resolves the mask against rest geometry, which agrees with the requirement at the neutral keypoint and disagrees everywhere the rig is actually posed — the failure a rigger sees only in motion | `test` |
| **DRAW-7** | **A part no mask names is restricted by nothing, and the reference is resolved by identifier.** On `masked:reference-removed`, assert the part draws unrestricted and the frame is otherwise unchanged. On `masked`, rename and reorder every entity ([ID-2](puppet-acceptance.md#a-every-entity-has-a-stable-identity-proposed), [ID-3](puppet-acceptance.md#a-every-entity-has-a-stable-identity-proposed)), save, reload, and assert the **same** part restricts the **same** part in the frame. The identifier criteria assert the stored reference survives; this asserts the frame uses it | `test` |
| **DRAW-8** | **The render stage places geometry only from the quantities that are guarded.** A node's composed transform and its raw deformation offsets are **not** guarded — only the accumulated transform and the evaluated vertices are ([concerns/security.md](../concerns/security.md)). On `render-variety`, whose non-finite node makes the tree stage's fallback fire, assert every vertex in the emitted frame is finite, that it equals the stated fallback, and that no emitted value derives from the unguarded quantities. The code half is a script asserting the stage reads those two and no others. **Wrong build:** a consumer walking around [I2](../invariants.md#i2-nothing-but-rendered-puppet-content-ever-reaches-the-render-surface) by reading a pose value from before its guard — today prevented only by a doc comment | `test`, `script` |
| **DRAW-9** | **A part serving as a mask is not itself drawn.** On `masked`, assert the mask part appears in no draw at any frame, including the frames where the driving parameter has moved it; and that duplicating the part — the route [puppet.md](puppet.md#a-mask-restricts-a-node-by-another-parts-evaluated-geometry-decided) gives a rigger who wants that art visible — makes the duplicate draw while the original still does not. **Wrong build:** draws it always and relies on an opacity of zero to hide it, which is the rule the requirement considered and lost: forgetting it puts a silhouette on the stream, where forgetting the duplicate merely leaves the rig as intended | `test` |
| **DRAW-10** | **Several masks on one node union.** On `masked:two`, assert the emitted restriction **admits** the committed sample point inside either mask alone and the one inside both, and **excludes** the one outside both. **Wrong build:** intersects, which is the other obvious reading and which looks correct on every fixture carrying one mask; or keeps only the last mask it read, which agrees with the union wherever the masks nest | `test` |
| **DRAW-11** | **A mask may be inverted, and inverting one inverts only that one.** On `masked:inverted` — `masked:two` with one of its two masks inverted and nothing else changed — assert the four committed sample points answer as the union of the inverted region and the other mask's region. **Wrong build:** inverts the composed restriction rather than the one mask, which agrees whenever a node carries exactly one mask and disagrees on every node carrying two | `test` |
| **DRAW-12** | **Masking a composite is not masking each of its members.** `masked:composite` and `masked:members` carry the same soft-edged mask, the same two overlapping opaque parts and the same geometry. The structural half: assert the first restricts the composed group **once**, after the members are composed, and the second restricts each member's own draw. The half that needs a person: render both and look at the overlap. **What counts as wrong:** the two reading identically, which means a build expanded one into the other; or `masked:composite` showing the seam that `masked:members` is expected to show, where the mask's partial alpha has been applied twice. **Why a gate:** the seam is the requirement's own stated symptom and it is a claim about values ([testing.md](../testing.md#not-tested-and-why-proposed)) | `test`, `gate` |
| **DRAW-13** | **Opacity and blend mode reach the frame from the node that carries them, and a node carrying neither is opaque and normal.** On `opacity-driven`, assert the emitted draw carries the node's composed opacity; that driving the parameter changes it across its whole range; that the sibling carrying no opacity emits fully opaque; and that the composite's opacity applies to the composed group rather than to each member, which is DRAW-5's structural half in the counter. On `blend-modes`, assert each part's draw carries the mode its node declares and that a part carrying none is `normal`. The unrecognised case is [DRAW-14](#a-what-reaches-the-frame-and-in-what-order-proposed), settled since this row was first written. **Wrong build:** folds a composite's opacity into its members, which is right for one member and wrong for two | `test` |
| **DRAW-14** | **An unfamiliar blend mode is drawn as `normal`.** On `rigged:future-minor-blend-unfamiliar`, whose later declared version licenses a token this build does not know, assert the part is **drawn**, and drawn with the render state `normal` selects — the same emitted state as a sibling part carrying no `blend_mode` at all, which is the comparison that makes *as though the field were absent* checkable rather than asserted. **This is not the guess the unfamiliar-value rule forbids**: it is behaving as though the field were absent, which is what inert means for this field and what [format.md](../format.md#an-unfamiliar-value-in-a-field-this-build-knows-proposed)'s row settles. The file half — preserved verbatim, warned about naming the part — is [UNF-2](puppet-acceptance.md#t-opacity-blend-mode-and-masks-are-stored-data-proposed) and [MSG-3](puppet-acceptance.md#g-what-the-user-is-told-decided). **Wrong build:** refuses the file, or drops the part, either of which loses art on a stream where a shaded cheek drawn plainly would have done | `test` |
| **DRAW-15** | **A draw is a function of the puppet, not of the pose.** Over `reference`, drive every parameter to both ends of its declared range — opacities to zero, nodes off the extent — and assert **draw calls and offscreen passes do not change frame to frame**, holding at the value the puppet alone implies. This is the counter half of DRAW-2's order half, and it is the one that makes a committed ceiling mean anything: a pose-dependent quantity has no ceiling, only the pose the baseline captured. **Wrong build:** any culling at all, however well intentioned. The measurement that would reopen the decision is a profile showing covered or off-extent geometry dominating a real rig, which is a requirements question and not this row's | `test` |
| **DRAW-16** | **A composite is flattened at install, or never.** A composite that can reach no mask, no blend mode but `normal` and no opacity but fully opaque has nothing for an offscreen pass to do. Assert on `one-part`, whose root composite is exactly that, that the frame carries **no offscreen pass**; and on `grouped`, whose composite carries an opacity below one, that it carries one. Then the clause that matters: drive `grouped`'s composite opacity **to exactly one** and assert the offscreen pass is **still there**. *Can reach* is read from the puppet at install, the way the warm-up pass reads the configurations it prepares. **Wrong build:** decides per frame, which makes the offscreen-pass counter pose-dependent — culling arriving by a second route, and past every criterion written against the first | `test` |

## B. The counters are the requirement **[proposed]**

Traces to [How this is verified](platform.md#how-this-is-verified-proposed) and
[Counters are the requirement](../runtime.md#counters-are-the-requirement-proposed). There is no
reference machine for routine testing, so the counters carry the whole of the frame budget and a
criterion resting on wall-clock time is worthless here.

| ID | Operation and assertion | How |
|---|---|---|
| **CNT-1** | **Every counted quantity is reported, and reported with no graphics device present.** Table-driven over the quantities named in [How this is verified](platform.md#how-this-is-verified-proposed), **enumerated from that table rather than from a list kept here**, so a quantity added there is covered without an edit to this document. Advance `reference` for a frame on a host with no real GPU; assert every per-frame quantity is reported, and that none is absent, and none reads zero merely because nothing was submitted. **Wrong build:** a counter populated only once a real backend has run, so hosted CI reads zeros, every ceiling holds forever and the gate that carries the entire budget asserts nothing | `test` |
| **CNT-2** | **Counting is exact, repeatable, and changes nothing.** Advance `reference` over the same frames twice in one process and once in a fresh process; assert every per-frame counter is identical across all three. Then advance with counting enabled and disabled and assert the emitted frame is identical. **Wrong build:** a sampled or time-derived counter, which makes a ceiling flaky and then makes it generous; or instrumentation that perturbs the thing it measures | `test` |
| **CNT-3** | **Each counter moves with its own quantity and with nothing else.** Table-driven, a row per counted quantity, each naming the workload dimension that drives it **and a second dimension it must be independent of** — drawn parts against parameter count for draw calls; composites and masks used against part count for offscreen passes; distinct blend modes used against the number of parts carrying each for prepared render state; **transitions between consecutive draws against the number of draws** for state changes — a run of draws sharing a pipeline and a texture costs nothing and interleaving two textures costs one per draw, which is what makes *one bind per distinct texture* measurable; **drawn area against vertex count** for estimated shaded pixels, which counts a bounding box after the placing transform and not triangles; vertices beneath deformers against texture count for vertices deformed; bindings read against tree depth for binding evaluations; texture content changing against frame number for bytes uploaded, and against opacity, which changes no byte. Assert each counter changes with the first and not with the second. **Wrong build:** a counter wired to what the *file* contains rather than to what the *frame* did — offscreen passes counted as composites in the tree, so a build that renders a composite straight to the surface reports the pass it never performed, and [DRAW-4](#a-what-reaches-the-frame-and-in-what-order-proposed) is the only thing that catches it. **This is the criterion a ceiling cannot replace**, and nothing else in the project checks it | `test` |
| **CNT-4** | **Name resolutions are zero, and zero is the assertion rather than a ceiling.** Advance `reference` across a window containing a source connecting, channel values arriving, a trigger firing, an animation reaching its end behaviour, the source dropping, and a second puppet being loaded alongside. Assert the counter is zero on every frame of it. A non-zero count is a defect and not a regression ([runtime.md](../runtime.md#counters-are-the-requirement-proposed)). **Wrong build:** resolves a channel name per packet rather than once at connect, which costs nothing on a fixture with one channel and grows with the rig | `test` |
| **CNT-5** | **Heap allocations in the frame loop are zero, counted exactly.** Under the counting global allocator, advance `render-variety` — every blend mode, a driven opacity, nested composites, a mask, an inert deformer and a fallen-back pose in one frame — for several hundred frames from the first presented frame; assert zero. A budget rather than an invariant, and the figure binds tightly because the counter is exact rather than approximated ([I5](../invariants.md#i5-no-gpu-resource-creation-or-pipeline-compilation-happens-in-the-frame-loop)). **Wrong build:** allocates the frame's command stream, or a collection per composite, which is invisible on a fixture with one composite | `test` |
| **CNT-6** | **The per-operation quantities are reported per operation and attributed to it.** Table-driven over the per-operation column of [How this is verified](platform.md#how-this-is-verified-proposed), enumerated from that table as CNT-1 is. Load `reference` and assert load steps and bytes read are reported against **that load** and against no frame; save and assert bytes written; undo and assert bytes retained. The import row has no operation to measure yet and is recorded in [Criteria not written](#criteria-not-written-open) rather than left looking covered. **Wrong build:** folds a load's work into the first frame's counters, which both hides the load cost and poisons the frame ceilings | `test` |
| **CNT-7** | **Every counted quantity has a written definition and a fixture that pins it by hand.** On `one-part` — one part, one texture, one root — assert each per-frame counter equals an expectation **derived by hand from the definition and committed with the fixture**, not recorded from a run. `one-part` is now derivable end to end: its root composite can reach nothing, so it is flattened at install ([DRAW-16](#a-what-reaches-the-frame-and-in-what-order-proposed)) and **offscreen passes are zero**; one draw gives **three state changes**, the first draw of a frame counting its pipeline, its texture and its target; and estimated shaded pixels is that draw's bounding-box area after the placing transform. Then assert each definition is written down beside the counter, and that a quantity added to the counted list without one fails the check. **Wrong build:** a counter whose meaning is whatever the implementation happened to count, which the first baseline then makes permanent | `test`, `judgment` |
| **CNT-8** | **Cost grows no worse than linearly, per dimension.** Each per-frame counter on `stress` is no more than its `reference` value multiplied by the growth in **the dimension that drives it**, taken from [the dimension table](platform.md#the-reference-puppet-and-the-stress-puppet-proposed) and asserted per dimension rather than as one figure, because the table does not scale uniformly ([Cost grows no worse than linearly](platform.md#cost-grows-no-worse-than-linearly-proposed)). **Wrong build:** accidental quadratic behaviour, which makes a tool pleasant on small rigs and useless on real ones, and which every steady-state test on a small fixture passes | `test` |

## C. Everything a frame can need exists before the first frame is presented **[proposed]**

Traces to [I5](../invariants.md#i5-no-gpu-resource-creation-or-pipeline-compilation-happens-in-the-frame-loop),
to [What the stack settled](../runtime.md#what-the-stack-settled-proposed), and to the
*First-use work from the first presented frame onward* row of [the budgets](platform.md#the-budgets-proposed),
and to [A part carries an opacity and a blend mode](puppet.md#a-part-carries-an-opacity-and-a-blend-mode-decided),
which is where the distinction this section turns on is settled: **a blend mode is compiled
render state and an opacity is not.**

**The window these criteria assert over begins at the first presented frame, inclusive.** I5 was
tightened to that wording on 2026-12-05, from *after frame one*; frame one is on stream like
every other, and a reading that excused it would excuse the whole of a puppet's first-use work.

| ID | Operation and assertion | How |
|---|---|---|
| **WARM-1** | **No resource is created and no pipeline prepared from the first presented frame onward.** Over `reference`, `stress` and `late-blend`, advance through a window that drives every parameter to both ends of its declared range — **opacity-driving parameters included**, which is what makes a part that was invisible at the neutral keypoint visible inside the window — plays every animation to its end behaviour, and raises every scene event the puppet listens for. Assert the resource-creation and pipeline-preparation counters are zero on every frame of it, **including the first**. **Wrong build:** creates a render pass or a framebuffer on the first frame that reaches a given configuration — cheap metadata objects rather than a shader compile, and still a non-zero counter, and still the hitch the invariant is about | `test` |
| **WARM-2** | **The prepared set is enumerated from the puppet's own data at load, not discovered as frames reach it.** On `late-blend` — whose only `screen`-blended and only masked node sits at an opacity of zero at every parameter's neutral keypoint — assert that **after the load and before the first frame is presented** the prepared set already covers that mode and that mask. Then drive the parameter to the end that makes the node visible and assert the frame it first draws on creates nothing. **Wrong build:** prepares what the frames so far have touched, which fails the load-time half above while passing every frame-by-frame assertion. **The fixture no longer exhibits the stall it was built for, and that is a strengthening rather than a loss**: with nothing culled and a composite flattened at install, every configuration a puppet can reach is reached on its first presented frame, so a lazily preparing build is caught by [WARM-1](#c-everything-a-frame-can-need-exists-before-the-first-frame-is-presented-proposed) on frame one instead of minutes into a stream. What this row still carries, and nothing else does, is that the set is enumerated **before** the first frame rather than on it | `test` |
| **WARM-3** | **The prepared set is bounded by the puppet, not by the format.** Load `one-part` and `stress`; assert the preparation count at load is strictly smaller for `one-part`. Then on `blend-modes`, whose modes are enumerable by hand, assert the prepared set covers the modes that puppet uses and **not** the product of every mode with every mask and composite the format admits; and on `rigged:future-minor-blend-unfamiliar`, assert nothing extra is prepared for the mode this build does not recognise. **Wrong build:** prepares every combination the format admits, which satisfies WARM-1 completely, blows the puppet-load budget, and is invisible to every other criterion in this section — this is the one that sees it | `test` |
| **WARM-4** | **Preparing a second puppet never runs on the frame thread of one already displayed.** With `rigged` presenting, load `stress` alongside. Assert no frame of `rigged` carries a non-zero resource-creation counter, that no frame is skipped, and that `rigged`'s own draws are unchanged throughout. Install never runs on the frame thread of a puppet already being displayed ([evaluation.md](../evaluation.md)), and a hostile file must not be able to stall the render loop while it is being refused. **Wrong build:** installs inline, so loading a large puppet from a stranger is a visible stall on stream | `test` |
| **WARM-5** | **A replace prepares the new puppet before anything of the old one is released.** Reload `rigged` from a changed file while it is presenting; assert every frame until the swap carries the old puppet's draws, that the swap happens between frames rather than within one, and that no frame after it creates a resource. The peak of two puppets resident is accepted and is the price of the invariant ([runtime.md](../runtime.md)) | `test` |
| **WARM-6** | **An opacity creates no render state, anywhere in its range.** On `opacity-driven`, drive the opacity across its whole declared range including both ends, and assert the resource-creation and pipeline-preparation counters stay zero and the prepared set does not change — at zero and at one as much as between them. An opacity is a value handed to a shader already compiled; a blend mode is compiled state, and [puppet.md](puppet.md#a-part-carries-an-opacity-and-a-blend-mode-decided) draws that line explicitly because this is where it binds. **Wrong build:** treats fully transparent or fully opaque as a distinct pipeline — a plausible optimisation which turns every fade, the most ordinary thing a rigger does, into a sequence of first-use stalls | `test` |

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
| **SURF-3** | **A failed load leaves the frame identical, command for command.** With `rigged` presenting, attempt to **replace** it with each hostile fixture [puppet-acceptance.md](puppet-acceptance.md#the-fixtures-proposed) names. Assert the emitted frame is identical to the frame before the attempt, for every frame during the attempt and after it, and that the frame count advanced throughout. **Asserted on the emitted frame rather than on a rendered buffer**, because no test in this project requires a GPU ([testing.md](../testing.md#harness-proposed)) — which is what [I4](../invariants.md#i4-a-load-that-fails-never-replaces-what-is-already-displayed)'s *Checked by* line now says, and command for command is the stronger comparison of the two. **Wrong build:** clears the surface, or swaps in a partially built puppet, before the new one is complete | `test` |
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
| **CONV-3** | **The axis convention survives the render stage.** Puppet space has `+y` downward. On `y-pair`, assert the part translated by a positive `y` emits the greater `y`, and that the sign the render stage emits agrees with the sign the tree stage produced — no flip introduced anywhere in the stage. This row asserts the relation **within puppet space**; where either part lands on the surface is [CONV-8](#f-the-frame-has-one-convention-proposed), which the supplied transform now makes assertable. **Wrong build:** a flip inside the stage, which this row catches as a disagreement with the tree stage and CONV-8 catches as a point landing in the wrong place | `test` |
| **CONV-8** | **A known puppet point lands on a known surface point, under the transform the application supplied.** Puppet space reaches the surface through a **transform and an extent the application supplies**, and the runtime owns no camera ([runtime.md](../runtime.md#the-render-surface-boundary-proposed), settled 2026-12-05). On `y-pair`, hand the runtime a committed transform and extent and assert each part's emitted geometry lands at the committed surface position, with the part at the greater puppet `y` landing **further down** the extent. Then hand it a second committed transform — translated, scaled and with a different extent — and assert the emitted positions are the hand-derived images of the same points under it, so the mapping is the supplied data rather than anything the stage decided. **Why this row exists at all:** every other structural assertion in this document passes unchanged if the puppet renders upside down, and until the mapping was data there was nothing to assert against. **Wrong build:** applies a flip of its own, or bakes an origin the application did not give it — a runtime with an opinion about framing, which puts one answer inside two applications that frame differently | `test` |
| **CONV-9** | **The runtime has no camera, and refuses to invent one.** Read at review, and asserted by a script over the stage's surface-facing path: no origin, no visible extent, no pan and no zoom is decided inside the runtime. **Wrong build:** a default transform used when the application supplies none, which is a camera with the question begged — and which makes `CONV-8` pass while Studio's viewport and Live's output diverge | `script`, `judgment` |
| **CONV-4** | **One convention, never varied by platform.** Assert the emitted frame for one puppet and one set of inputs is identical on each supported platform's runner, and read at review that the stage carries no platform-conditional path. **Wrong build:** a `cfg` on the output convention, which puts the Studio-versus-Live divergence the shared runtime exists to prevent back inside the frame loop, and which each platform's own tests pass | `test`, `judgment` |
| **CONV-5** | **The surface the runtime requires is not an sRGB surface, and its colour space is pinned explicitly.** Assert the surface configuration the runtime asks for, and that it refuses rather than silently accepting one that would apply the transfer function a second time. **Wrong build:** an sRGB surface format — the thing a newcomer "fixes" to, which is why [decisions.md](../decisions.md) carries it | `test` |
| **CONV-6** | **Alpha is premultiplied and light is linear, measured at an output boundary rather than assumed.** A half-transparent white part over black, through Live's output into a capture host, measured against the value committed in [the transparency spike](../research/2026-11-27-transparency-spike.md). **What counts as wrong:** the straight-alpha value, which reads as a plausible picture rather than a fault, and which neither capture host documents or reports. **Not reachable in CI** — it needs a running host on a real desktop, and the output route is not built; recorded in [Criteria not written](#criteria-not-written-open) with what it waits on | `gate` |
| **CONV-7** | **A new output route is not integrated until its conversion has been measured.** Read at review, against any route added: a route integrated on the strength of its documentation is a route whose colour is wrong in a way no test covers. Both hazards the spike found were invisible by eye | `judgment` |

## Concern entries carried **[decided]**

The entries in [concerns/](../concerns/) tagged for this area, and where each lands. Entries not
listed here belong to other areas or to subsystems that do not exist yet.

| Concern entry | Criteria |
|---|---|
| performance — no first-use work from the first presented frame onward | WARM-1 … WARM-6 |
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
| security — no consumer outside the evaluation pass reads a pose value from before its guard | DRAW-8 |
| ux — a failed import leaves the puppet unchanged and says why, the unsupported-blend-mode fixture among them | DRAW-13 carries the render half — what the frame does with the modes a file may carry. The import half is Studio's and is not built |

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

**Refreshed twice on 2026-12-05** — once when the opacity, blend mode and mask rules were
settled and given a stored form at format minor 3.2, and again when S5 opened and settled how a
frame reaches a surface. The criteria that replaced a row say in their own text what they were
waiting on; where a row left, the table below says where it went, so a reader can tell *answered*
from *forgotten*. The ones the stored form raised are in
[puppet-acceptance.md](puppet-acceptance.md#criteria-not-written-open).

**The rows below left this table as S5 opened.**

| What was open | Where it was settled, and what it unblocked |
|---|---|
| Whether the stage may skip drawing a part | [evaluation.md](../evaluation.md#7-render-proposed), *Nothing is culled* — a part off the extent, covered, or at **zero opacity** is drawn, because a draw must be a function of the puppet rather than of the pose. [DRAW-2](#a-what-reaches-the-frame-and-in-what-order-proposed) asserts equality where it had asserted a subsequence, and [DRAW-15](#a-what-reaches-the-frame-and-in-what-order-proposed) is new |
| Whether a composite with nothing to blend and no mask still costs an offscreen pass | The same section — flattened **at install, or never**, on what the puppet *can reach* rather than on what a frame holds. [DRAW-16](#a-what-reaches-the-frame-and-in-what-order-proposed) is new and carries the per-frame trap; it is what lets [CNT-7](#b-the-counters-are-the-requirement-proposed) derive `one-part` end to end |
| How puppet space maps to the render surface | [runtime.md](../runtime.md#the-render-surface-boundary-proposed) — a **transform and an extent the application supplies**, and no camera in the runtime. The mapping became **data rather than convention**, which is the whole of why [CONV-8](#f-the-frame-has-one-convention-proposed) can exist; [CONV-9](#f-the-frame-has-one-convention-proposed) guards the negative |
| What *state changes*, *estimated shaded pixels* and *a puppet load step* count | [runtime.md](../runtime.md#counters-are-the-requirement-proposed) — one table, each written so a fixture's expected count is derivable by hand, which is the property [CNT-7](#b-the-counters-are-the-requirement-proposed) needs and [CNT-3](#b-the-counters-are-the-requirement-proposed) reads for its independent dimensions |

| What could not be written | What it needs |
|---|---|
| **`runtime.md` still describes a failure its own rules now foreclose.** *Every state a puppet can reach* is glossed there as *not discovered when a parameter first moves far enough to reveal a part that was hidden* — but with nothing culled and a composite flattened at install, every configuration a puppet can reach **is reached on its first presented frame**, so no configuration can be first-reached later. The hazard is real and the gloss is now the wrong illustration of it | A reworded sentence in [runtime.md](../runtime.md#what-the-stack-settled-proposed). The rule is unchanged and strictly stronger than it reads; what is stale is the example. [WARM-2](#c-everything-a-frame-can-need-exists-before-the-first-frame-is-presented-proposed) says so in its own text meanwhile, and still carries the one thing nothing else does — that the set is enumerated **before** the first frame rather than on it |
| **What a mask costs in passes — and this one is deliberately not specified.** The counter is defined over the **stream**: an offscreen pass is a draw targeting something other than its enclosing target. So the figure follows from whichever implementation is chosen and is **measured rather than predicted**, and the counter's definition does not depend on it. This row stays here not because nobody has decided but because there is nothing to decide in advance | Nothing, before an implementation exists. What it will need afterwards is a committed figure in the baseline and a line saying which implementation produced it, so that a later change to how a mask is drawn shows up as a baseline change with a reason rather than as a silent drift. **No criterion in this document needs the figure fixed in advance** — [CNT-3](#b-the-counters-are-the-requirement-proposed) asserts that the offscreen-pass counter moves with composites and masks used and not with part count, which holds whatever a mask costs |
| **Peak bytes during an import** has no operation to measure. Studio's import is not built | Nothing, yet. Recorded so that [CNT-6](#b-the-counters-are-the-requirement-proposed)'s table is visibly incomplete rather than looking finished |
| **The arithmetic of a group composite, and of premultiplied alpha**, cannot be asserted in the suite. Both are claims about values; this project asserts on structure and never on pixels, and no test requires a GPU | Nothing in the requirements — this is a stated limit of the harness. [DRAW-5](#a-what-reaches-the-frame-and-in-what-order-proposed) and [CONV-6](#f-the-frame-has-one-convention-proposed) are gates for it, and the spike's measured values are the only numbers anyone has |

**Nothing here is waiting on a check that cannot be run.** The one that was —
[I4](../invariants.md#i4-a-load-that-fails-never-replaces-what-is-already-displayed)'s *Checked
by* line, which asked for a rendered buffer the project has no way to produce in CI — now asks
for the emitted frame, command for command, and
[SURF-3](#e-the-render-surface-carries-puppet-content-and-nothing-else-proposed) is that
assertion.
