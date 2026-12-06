# Requirements — platform and frame budget

What this must run on, and how well. Cross-cutting: it constrains both applications and the
runtime they share.

## Support tiers **[proposed]**

| Tier | Platforms | Means |
|---|---|---|
| Supported | Linux, Windows | **Target:** tested on real hardware before release, and a defect here blocks a release. **Today:** see [Who tests Windows](#who-tests-windows-and-on-what-proposed) — Linux is tested routinely, Windows only occasionally by hand |
| Best-effort | macOS | Built and released. Tested only by whatever is automatable and by users |

macOS is wanted and is not worth a significant amount of work. The way to get it cheaply is to
keep it a **build target rather than a port**: choose a portable GPU abstraction and avoid
platform-specific paths in the runtime, so that macOS costs packaging rather than
reimplementation. Where that stops being cheap — platform-specific output plumbing, code
signing and notarisation — macOS is `[open]` and may be dropped.

**Constraint, with its reason:** there is no Mac available to test on. Automated checks on
hosted macOS runners can verify that it builds and that structural assertions pass; they cannot
verify window compositing, transparency against a real compositor, or whether it feels right.
Any macOS claim stronger than "it builds and the tests pass" is unfounded, and the tier above
says so honestly rather than implying coverage that does not exist.

### Who tests Windows, and on what **[proposed]**

The project owner tests on real Linux and Windows hardware. Linux is tested routinely because it
is where development happens. Windows gets occasional checks by hand, and **before the work is
public the rest is trust**: hosted Windows CI gives a build and structural assertions only
([stack.md](../stack.md)), the same standard that is insufficient to claim anything for macOS.
So the Supported tier above is the target, and this is the state. It tightens when the work goes
public. A Windows laptop is reachable over SSH, so automating against real Windows hardware is
possible and not yet done; [ops.md](../concerns/ops.md) carries the caution on doing it.

**Operating-system floors:**

| Platform | Floor |
|---|---|
| Windows | Windows 10, 64-bit |
| Linux | glibc 2.31 — Ubuntu 20.04, Debian 11 |
| macOS | macOS 11 |

The glibc floor binds the CI runner image as much as it describes users: building on a newer
runner silently excludes older distributions.

## The speed requirement, stated as a budget **[proposed]**

The goal in plain terms is *smooth on a weak machine, while leaving room for everything else the
machine is doing*. Both halves matter, and the second is the one usually dropped: this software
never runs alone. It runs beside a game and beside an encoder, and those have the user's
attention.

So the budget is not "fast enough" but **a fixed share of a defined machine under a defined
load**.

**The requirement falls on the player, not equally on both. [decided]** The player runs while
someone is streaming in front of an audience, and a dropped frame there is visible and unrecoverable.
The editor is a tool someone sits in front of; an operation that takes a moment longer is
annoying, and so is a slow computer in general. Where the two conflict — a shared runtime
decision that helps one and costs the other — the player wins. The editor's figures below are
targets; the player's are the requirement.

### The reference machine **[proposed]**

A beginner streamer's computer, not a developer's. Named concretely, because a budget against an
unnamed machine cannot be reproduced or bought:

| | |
|---|---|
| CPU | Intel Core i5-8250U, or AMD Ryzen 5 3500U |
| GPU | Its integrated graphics — Intel UHD 620, or AMD Vega 8 |
| RAM | 8 GB, **dual channel** — integrated graphics is bandwidth-bound and single-channel roughly halves it |
| Storage | SATA SSD |
| Output | 1080p at 60 Hz |
| Power | Mains, after thermals have settled. Battery and cold-start numbers are not the budget |

**The co-tenant load is part of the machine definition.** Budgets are stated twice: once solo,
and once against a fixed synthetic CPU and GPU load standing in for a game and an encoder. The
contended figure is the one that reflects reality; the solo figure is the one that localises a
regression.

### Budgets are per puppet **[decided]**

Every figure below is stated against **one** puppet. A scene holding several costs roughly its
share for each, and that is the expected and acceptable outcome — the same bargain as opening
more browser tabs. Live is benchmarked on one puppet of average size rendering smoothly; it does
not promise a fixed budget across a whole scene, and it does not degrade a puppet to stay
inside one.

**Because:** a whole-scene budget would make the common case pay for the rare one, and the
number it produced would be arbitrary. Per-puppet costs are the ones a user can reason about
and act on.

### The reference puppet and the stress puppet **[proposed]**

A budget needs a defined workload, and on integrated graphics the dominant costs are fill rate,
offscreen passes and memory bandwidth rather than triangle count. The workload is therefore
described by what actually drives cost.

Calibrated against a corpus of freely available rigs — Live2D Cubism's own sample models and
inochi2d's example models by an experienced rigger — measured in
[2026-11-26-puppet-corpus.md](../research/2026-11-26-puppet-corpus.md). **The reference sits at
the corpus median; the stress sits above the largest rig measured on every dimension.**

| | Reference | Stress | |
|---|---|---|---|
| Parts | 85 | 300 | Drawn parts. **The comparable figure across formats** |
| Nodes | 190 | 500 | Tree entries of every kind **except physics**. The figure was derived from Cubism as parts, deformers and art meshes, which excludes physics because Cubism keeps physics outside the model — so **tree entries in total are this row plus the physics row below**, and a generator reading this row alone emits too small a tree |
| Cages | 83 | 105 | **Provisional**, below. What the Nodes row has left once the parts, the composites and the chain deformers are taken out of it — arithmetic over the rows above rather than a figure of its own |
| Chain deformers | 11 | 15 | **Provisional**, below. One deformer in eight, rounded down. Replaced by a corpus pass that counts deformers by kind |
| Cage resolution | 4 × 4 | 8 × 8 | **Provisional**, below. Rows × columns on every cage. Replaced by a measurement of what a rigger actually builds a region cage at |
| Joints per chain | 4 | 8 | **Provisional**, below. The format's floor is 2. Replaced by a measurement of a hair or tail chain in a real rig |
| Deformer nesting depth | 3 | 4 | **Provisional**, below. Deformers on the longest root-to-node path. Replaced by a measurement of how deep a rig actually nests them |
| Vertices | 3,200 | 9,600 | |
| Triangles | 4,700 | 14,100 | |
| Parameters | 42 | 150 | |
| Bindings | 260 | 780 | **Understated.** See below |
| Masks and composites | 11 | 80 | Measured as mask references in the corpus, which is a narrower unit |
| Masked composites | 2 | 20 | **Provisional**, below. The share of the row above whose mask restricts a **composite** rather than a part. Drives the row below, because a mask is one of the things that stops install flattening a group |
| Non-normal blend modes | 7 | 30 | **Provisional**, below. Nodes — parts or composites — carrying `multiply` or `screen` rather than `normal` |
| Opacity bindings | 45 | 160 | **Provisional**, below. Bindings of kind `opacity`, a share of the Bindings row rather than additional to it |
| Largest selector group | 0 | 24 | Options under one parent, all fully transparent but the selected one, each visible at its own keypoint. **Not a corpus figure** — below |
| Offscreen passes per frame | 4 | 40 | **Corrected 2026-12-06**, and no longer follows the mask row. An offscreen pass is opened for a **composite install could not flatten** and never for a mask — below |
| Shaded pixels per frame | 3 M | 9 M | **Declared here and reached by nothing** — the generated workloads measure 29 M and 87 M, about ten times over. See below |
| Physics nodes | 12 | 40 | Tree entries too, and **additional to the Nodes row rather than part of it**. Load limits derived from a node count must use the sum |
| Animations | 8 | 32 | The one row comfortably above the corpus at both ends |
| Tracks per animation | 42 | 150 | **Equal to the Parameters row, and cannot exceed it**: a track drives one parameter and two tracks on one parameter is a validation failure ([format.md](../format.md)). Corrected 2026-11-29 from 54 and 200, which counted every Cubism curve — including `PartOpacity` and `Model` targets, which are not tracks in this vocabulary — and so described a puppet that cannot exist. **Per-frame animation cost is this row**, one curve evaluation per playing track |
| Keyframes per track, median | 3 | 5 | **A workload to tune against, not a ceiling** — see below. Reference is the corpus median over every track; stress is the largest per-rig median measured |
| Keyframes per track, longest | 21 | 100 | The tail, which is where the work is. **Heavily skewed: most tracks sit at the floor and a thin tail carries the rest**, so a generator emitting a flat median produces about half the keyframe data a real animation holds. Reference is the corpus 99th percentile; stress is above the longest track measured |
| Keyframes per animation | 284 | 1000 | **A workload to tune against, not a ceiling.** Also **not the product of the two rows above**, which understates it by about 40% |
| Source artwork | 25 Mpx | 75 Mpx | |
| GPU-resident texture bytes | 100 MB | 300 MB | |

**The node row is only meaningful because we define the convention.** Cubism rigs through
hierarchies of deformers that draw nothing; inochi2d does comparable work with per-part
bindings. Node counts are not comparable across formats, so *parts* is the row to reason with
and *nodes* is a figure for our own tree.

**The deformer rows are provisional, and not one of them is a measurement.** They are marked in
the table and stated here together, because they share one reason. The corpus counted deformers
only inside the Nodes row, and that pass says plainly that node counts are **not comparable
across the two formats**: Cubism rigs almost everything through hierarchies of warp and rotation
deformers, while the inochi2d rigs measured do the same work with per-part deformation bindings
and carry almost no cages at all
([2026-11-26-puppet-corpus.md](../research/2026-11-26-puppet-corpus.md), *Where the comparison is
loose*). So nothing measured says how many deformers are cages and how many are chains, what
resolution a cage is built at, how many joints a chain carries, or how deep deformers nest.
Declaring these as though they were measurements is the defect the Tracks per animation row
records, one table revision later; declaring them provisionally, with the replacement named in
each row, is what keeps a generator able to emit a complete puppet in the meantime.

**What each row rests on instead** is a placeholder with a reason. Only the Nodes row constrains
them: it fixes how many deformers there are, so the cage row is what is left after the chain
deformers are taken out, and the split is the one thing chosen. A chain deformer rigs one long
thin thing — hair, a tail — while a cage covers a region, so chains are the minority kind, and
one deformer in eight is the fraction chosen to say so. The nesting depth is the arrangement
[format.md](../format.md)'s load limits already describe in words, a cage over a region with a
chain beneath it. The stress column is above the reference column on every one of them, because
no row of that column may fall back — not because anything measured a larger rig.

**The configuration rows were added for S6, and not one of them is a measurement either.** They
are marked in the table and stated here together, as the deformer rows are. They exist because
the table had no row for a blend mode or an opacity at all, so `reference` and `stress` carried
neither — and `WARM-1`, which asks for a window driving every parameter to both ends *including
opacity-driving parameters*, ran over workloads that had none to drive. A warm-up criterion over
a configuration space the workloads cannot enter is a criterion asserting nothing.

**What stands behind each.** The corpus pass counted mask references and did not break out what
they restrict, nor blend modes, nor binding kinds, so none of these could be read off it.

- **Masked composites.** Cubism cannot supply this figure in either direction: a mask there is a
  property of an ArtMesh through its Clipping ID, and the manual gives no mechanism for masking a
  group as a group ([2026-12-06-cubism-model.md](../research/2026-12-06-cubism-model.md)). So the
  Cubism half of the row above is entirely part-on-part, and only the inochi2d rigs can carry
  this at all. Reference takes a fifth of the corpus median; stress a quarter of its own row.
  **Replaced by** a pass over inochi2d rigs counting masks by what they restrict.
- **Non-normal blend modes.** Roughly one drawn node in twelve, which is the highlight and shade
  work a rig reaches for `multiply` and `screen` to do — eye shine, blush, hair highlight, rim
  light — and their mirrored pairs. Cubism's older set is normal, additive and multiplicative and
  older content uses it *routinely*, so the kind is ordinary rather than exotic; what nothing
  measured is how much of a rig carries it. **Replaced by** a corpus pass counting blend modes per
  drawable.
- **Opacity bindings.** About one binding in six. The Bindings row already contains these without
  separating them, and its own note says why the separation is hard: one Cubism keyform set
  carries deformation, opacity and draw order together where inochi2d counts three bindings. An
  opacity accompanying a deformation is therefore ordinary. The figure is a share of that row and
  is **not** added to it. **Replaced by** the same pass, counting opacity targets.
- **Largest selector group.** Not derived from the corpus at all, and the one row here that is
  not: the owner named the workload, a garment with dozens of print options every one of which is
  fully transparent but the selected one. Reference carries **none**, because the median rig has
  none and a reference puppet that invented one would overstate what a budget is measured
  against. Stress carries one, because it is the only pattern that makes per-frame culling worth
  anything — each option is visible at its own keypoint, so it is reachable, so the install-time
  *invisible at every keypoint* test never fires on it — and nothing else in this table can
  exhibit it. See [plan.md](../wip/plan.md), the culling row.

**What an offscreen pass actually is, and the measurement that settles it.** The question
[plan.md](../wip/plan.md) recorded as due before the subsystem that commits the ceilings is
closed here, and the answer is worse than the question supposed. **Measured on 2026-12-06:
`reference` and `stress` each produce zero offscreen passes**, against the 11 and 80 this row
declared. One of the three dominant costs named at the top of this section is exercised by
neither workload the budgets are measured against.

The quantity had three readings and nothing reconciled them:

- **This table** called it *offscreen passes per frame* and gave it the mask-reference figure.
- **`crates/rigel-workload`** reads the row as the **composite count** and emits that many
  composites, which is what `TOOL-1` checks — structurally, against the tree.
- **The runtime** opens a pass for a composite **install could not flatten**, and flattens one
  that can reach no mask, no blend mode but `normal`, and no opacity below one or drivable
  ([evaluation.md](../evaluation.md), *A composite is flattened at install, or never*). The
  generator emits plain composites, so every one of them flattens.

So the row was satisfied as a tree shape and was never satisfied as a cost. A mask opens no pass
at all — a restriction is evaluated inside the draw — which is why the figure it was copied from
could not have been right in any reading.

**What the row now counts** is unflattened composites, and it is driven by the three rows above
it: a composite is kept open by a mask on it, by a blend mode, or by an opacity below one or
drivable. The reference figure is the masked-composites row plus the few composites a blend mode
or an opacity keeps open. **The stress figure is deliberately above the sum of its own rows**,
because offscreen passes are a dominant cost and the stress column exists to sit above what a rig
reaches rather than to be arithmetic over the rows beside it.

***Shaded pixels per frame* is the third row of this table that nothing satisfies, and the only
one still open.** Measured on 2026-12-06: the generated `reference` shades **29,177,309** pixels
against the 3 M declared here, and `stress` **87,124,972** against 9 M — an order of magnitude in
both columns. `rigel-workload` has no field for it and targets it in no way; nothing compares it
to a frame; and the ceiling gate 3 commits is the **measured** figure, so the fill-rate budget is
tracked against a workload shading ten times what this row says it shades.

**Why it is left standing rather than quietly adjusted.** Which figure is wrong is a question
about what the workload is *for*, and that is the owner's. Either the declared row is right and
the generator lays its artwork out with far more overdraw than a rigger would — the measured
figure sits almost exactly on *Source artwork*, which is what drawing every part once at full
size would give — or the row is a corpus estimate that never described this workload. **The
two readings differ by what a build has to do to be too slow**, and fill rate is named at the top
of this section as a dominant cost on the reference machine. The same shape as the offscreen row
below, found the same way and not yet settled the same way.

**This row is an outcome, not an input, and that is what went wrong before.** A generator cannot
emit an offscreen pass directly: it emits composites and the things that keep one unflattened,
and the pass count is what the runtime then produces. So the row is **asserted against a recorded
frame** rather than reproduced structurally — which is the distinction `TOOL-1` could not make,
and why this row read as satisfied for as long as it has existed. The composite count the
generator works from is the *Masks and composites* row, which names them; how many of those
stay unflattened follows from the masked-composite, blend-mode and opacity rows.

**These rows matter to the counters and not to the format.** A stored puppet only has to
round-trip, and these figures do not bound what one may contain — the limits do, and
[format.md](../format.md) sets those from memory and from how long a load may take rather than
from here. What reads these is the per-frame deformer counter work — **`vertices_deformed`**, which has a
committed ceiling in the baseline and a driving dimension under `CNT-8`. This paragraph said
*point-passes above all, and the measurement is owed* until 2026-12-06; a point-pass is an
**install** charge bounded by the load limit on `Basis::Work`, there is no per-frame point-pass
counter, and reading this would have left somebody waiting for a measurement that had already
been taken on a different quantity.

**Bindings are understated.** One Cubism keyform set carries deformation, opacity and draw
order together where inochi2d counts three bindings, so the corpus measurement undercounts the
Cubism half and the true spread is wider than the row shows.

**The animation rows were measured later than the rest**, on 2026-11-28, by opening the
`.motion3.json` files the original pass had only counted
([2026-11-28-animation-dimensions.md](../research/2026-11-28-animation-dimensions.md)), and
corrected on 2026-11-29 when a generator first tried to satisfy them. Some of what follows does
not follow the pattern of the rows above.

**The per-track and per-animation keyframe rows are all needed, because none derives from the
others.** Multiplying tracks by the median keyframes per track gives far less than the measured
keyframes per animation, since most tracks sit at the floor while a few carry an order of
magnitude more. That is why the per-track figure is stated as a median **and** a longest rather
than one number: a single figure cannot carry both, and read as a median the old stress figure
implied ten times the keyframe data the per-animation row declares for the same workload. A
generator draws from the distribution the research file records and pins the median, the longest
and the total; a load limit binds total keyframes per **puppet** directly, and
[format.md](../format.md) carries that figure.

**The keyframe rows do not bound what a puppet may contain.** They describe the workload the
budgets are measured against, and the corpus they come from — hand-authored Cubism rigs — cannot
speak for script-generated animation, which is an ordinary way to make a puppet. A sine-wave
motion baked at one keyframe per frame over a long loop reaches several times the stress figure
here, and must load. What a file may actually carry is bounded by memory rather than by what a
rigger typically does, and is settled in [puppet.md](puppet.md) rather than here.

**A limit and a budget are different numbers, and conflating them is the error to avoid.** A
**limit** exists so a file traded between strangers cannot exhaust memory, and is set from memory
safety. A **budget** is the workload the frame targets are measured against, set from what a rig
realistically contains. A puppet may sit inside every limit and outside the budget: it loads, it
plays, and it misses the frame budget on the reference machine. **That is the author's choice and
not a refusal** — the same bargain as opening more browser tabs, and consistent with *Budgets are
per puppet* above.

**The extreme keyframe density is a workload of its own and is not part of `stress`.** Giving
every animation in `stress` one keyframe per frame would be several hundred megabytes of
keyframe data, against a player budget that already spends a large share on textures, and a
budget measured against a workload nobody authors is not a budget. Nor can `stress` hold one
dense animation among corpus-density ones: a minute at 60 fps on a *single* track is 3,601
keyframes, well past both keyframe rows above, and those rows are declared for every animation
in the puppet rather than for an average of them. The extreme therefore lives in
`long-animation`, a separate file that [puppet-acceptance.md](puppet-acceptance.md) lists as a
fixture and `crates/rigel-workload` generates. Long animations are ordinary, and Studio must
author them ([authoring.md](authoring.md#the-timeline-proposed)).

***Masks and composites* carries one measurement in two units, and a generator takes both from
it.** The figure was measured as mask references, and the composites are unmeasured — the two
carry the same number only because nothing counted composites separately. A workload satisfies
the row by taking mask references **and** composites from it, not by splitting one count between
them; the sum is what the *Nodes* row has to hold. The first thing a corpus that measured
composites would do is pull them apart.

**This paragraph used to send a generator to the *Offscreen passes per frame* row for its
composite count**, and that instruction was the defect corrected on 2026-12-06: that row is an
outcome rather than an input, so a generator reading it as a composite count emitted plain
composites, every one of which install flattened. Neither row was ever evidence about the
other.

**Tracks per animation is a property of the rig rather than of the animation**, in this corpus:
a Cubism motion is exported against the model's whole parameter list, so most rigs ship clips
that all drive an identical curve set. That is why the row equals the Parameters row rather than
sitting below it. Whether it carries over to a format where a rigger writes tracks deliberately
is unknown, and if it does not, this row is measuring the wrong thing.

**It was wrong once, and the way it was wrong is worth keeping.** The correction the row records
was not found by review. The figure described a puppet that a rule the format states plainly
forbids, it survived a requirements round and a planning round saying so, and it fell over only
when a generator first tried to build one and could not. The same pass found the extreme-density
paragraph above describing a `stress` workload the rows here cannot hold. **A dimension table is
a specification, and nothing had tried to satisfy it** — which is the ground for distrusting the
rows nothing has yet generated against, the texture rows below above all.

**The texture rows are the weakest in the table.** The Cubism samples cannot bound them — each
ships one or two 2048² packed atlases, which is an export setting, and the layered source never
leaves the artist's file. The honest datapoint is inochi2d's unpacked per-part artwork at
20–23 Mpx and 78–87 MB resident, which makes the reference figures plausible and the stress
figures **a deliberate headroom choice with no evidence behind them.** Treat them as the least
trustworthy numbers here.

**The byte rows are decimal.** 100 MB and 300 MB are 10⁸ and 3×10⁸ bytes, not mebibytes. That
is the reading under which they come to exactly four times the megapixel rows beside them at
RGBA8; read as mebibytes they do not, and the relation the paragraph below rests on disappears.

**The two texture rows are one dimension unless something is cropped.** *GPU-resident texture
bytes* is exactly four times *Source artwork* in both columns, which is RGBA8 over the whole
authored rectangle — so the second row adds nothing to the first unless what reaches the GPU is
smaller than what the artist drew. [format.md](../format.md) has a texture cropped to its
content, and cropping is the one thing here that separates them. The generated workloads crop
nothing, because a generated texture's content *is* its rectangle, which is what makes both rows
satisfiable by one file; artwork from a real corpus would not be, and the day one is measured
these become two rows again.

**Nothing in the corpus is a rig someone paid for**, which is the population this project
actually serves and the one systematically unobtainable for free. Live2D's samples are built to
demonstrate features, so they use more deformers, parameters and masks than a rig built to do a
job; part of the spread is also a decade of format growth rather than rigger skill. One
commissioned rig, obtained by asking a rigger directly, would be worth more than the whole
corpus, because it is the only way to learn whether these samples are the ceiling of commercial
work or the floor.

Both workloads are produced by a **committed generator** taking the declared dimensions above, not
authored by hand — necessarily, because authoring one needs an editor and the editor is built
after the runtime that these budgets constrain. A generated puppet also doubles as the
conformance fixture proving a third party can write a valid puppet without our code
([puppet.md](puppet.md)).

### The budgets **[proposed]**

Frame time, deadline miss, steady state and counter are defined in
[vocabulary.md](../vocabulary.md). Two consequences of those definitions drive the table: CPU
and GPU time are reported separately because on integrated graphics they contend for one pool,
and no warm-up is excluded from steady state because a hitch in the first minute of a stream is
still a hitch on stream.

| Budget | Solo | Contended | Why this one |
|---|---|---|---|
| Frame time, 99th percentile | 8 ms | 12 ms | Half the 16.6 ms frame solo. The remainder is the headroom requirement, made checkable |
| Deadline misses | 1 per hour | 60 per hour | **Frame pacing, not average frame rate.** A maximum-frame-time budget is unachievable under OS scheduling noise and so would be ignored; a miss rate is both honest and measurable |
| CPU per frame | 4 ms | 6 ms | Per frame rather than as a share of the machine, so that it binds |
| Resident bytes, player | 700 MB | | RAM and GPU memory are one pool on this machine, so they are budgeted as one number |
| Resident bytes, editor | 2 GB | | With the reference puppet and its source artwork open, on an 8 GB machine |
| GPU resource creation or pipeline compilation in the frame loop | None | | **Invariant — see `docs/invariants.md` I5.** A mid-frame texture or shader compile is a visible hitch, and on some drivers a stall of hundreds of milliseconds |
| CPU allocation in the frame loop | None | | A budget rather than an invariant, and settled as one — the reasoning is in [invariants.md](../invariants.md) under I5. The language is now chosen ([stack.md](../stack.md)), which makes zero natural and the counter exact rather than approximated, so the figure binds tightly even though it is not an invariant |
| First-use work from the first presented frame onward | None | | The broader form of the row above, and how I5 is actually asserted: every render state a puppet can reach is prepared before it is first needed, or paid for during load |
| Startup to first frame | 3 s cold, 1 s warm | | Cold means every derived cache empty, which is every beginner's first run |
| Puppet load | 2 s | | Including validation and texture upload |
| Input latency | 2 frames | | From a packet arriving to the frame it affects, for a **directly driven** parameter. Latest value wins; the queue never grows. A **physics-driven** effect adds exactly one frame and no more, because physics reads the previous frame's transform ([evaluation.md](../evaluation.md)) — stated so that hair is not measured against a budget it cannot meet, nor the budget quietly stretched to let it pass |

**Priority when budgets conflict. [decided]** Live's smoothness comes first: it is what is
streamed, and it runs beside OBS, a game and whatever else the streamer is doing. Studio's
performance is highly desired, but some issues are acceptable, since it is the heavier off-stream
application. Taking longer to **load** a puppet is acceptable in both. This is an ordering for
choosing what to sacrifice, not a licence to miss any figure above.

The editor's responsiveness splits by interaction kind, because one figure is wrong for two of
these three:

| Interaction | Budget |
|---|---|
| Continuous manipulation — dragging a vertex, scrubbing a parameter or the timeline, panning the viewport | Display rate. 100 ms here is unusable |
| Discrete command — paste, mirror, undo | 100 ms |
| Long operation — automatic meshing, PSD import, save | Progress shown within 100 ms, cancellable, off the interaction thread. Cancelling leaves the puppet unchanged |

Both applications idle at near-zero cost when nothing is changing, and the player never renders
faster than its output is consumed. Free-running at the GPU's maximum rate to produce frames
nobody sees is a defect, not speed.

### Cost grows no worse than linearly **[proposed]**

Each per-frame counter, measured on the stress puppet, is no more than its reference value
multiplied by the growth in **the workload dimension that drives it** — vertices for deformation
work, parts for draw calls, **masked composites** for offscreen passes. Stated per dimension
rather than as one figure, because the table above does not scale uniformly.

**The offscreen example said *masks* until 2026-12-06**, which is the reading the table above was
corrected away from on the same day: a mask opens no offscreen pass, and the row that does is
*Masked composites*. The section stating this claim was giving the reading its own table no
longer holds.

This is what catches accidental quadratic behaviour in **deformation composition**, which is the
failure mode that makes a tool pleasant on small rigs and useless on real ones. **Not in
physics** — no counted quantity measures physics work, so quadratic physics passes;
[concerns/performance.md](../concerns/performance.md) carries that and the rest of what the
ratios are weak evidence for.

**The measurement, taken 2026-12-06 when `CNT-8` was first asserted.** Maxima over a window on
both workloads, which is the statistic the criterion uses because a ceiling is a maximum.

| Quantity | Reference | Stress | Driven by | Of its allowance |
|---|---|---|---|---|
| Offscreen passes | 4 | 40 | Masked composites | 100% |
| Binding evaluations | 260 | 780 | Bindings | 100% |
| Estimated shaded pixels | 29,177,309 | 87,124,972 | Source artwork | 99.5% |
| Draw calls | 78 | 260 | Parts | 94% |
| Vertices deformed | 6,662 | 18,240 | Vertices | 91% |

**Every one passes, and the three at the top of the table have no usable margin.** Draw calls and
vertices deformed sit lower and the table shows it; *no slack* said flatly would overstate what
these figures hold. That is a property of the
declaration rather than a problem in the runtime: *binding evaluations* sits at its dimension
because a correct build evaluates each binding exactly once a frame, and *offscreen passes* sits
at twice its row because the generator pairs one composite kept open with every masked one.
Neither equality is the test comparing a number with itself — both counters are read off a frame,
and a build doing the work twice reports twice and fails. What the figures mean is that **a
ceiling set at a measured maximum has no headroom**, so the subsystem that commits one is
choosing between a gate that fires on any legitimate change and a figure above what was
measured, with its reason.

## How this is verified **[proposed]**

Wall-clock timing is not reproducible across machines, so the budgets split into an asserted
half and a recorded half. Both halves must carry weight: a split that puts every number in the
recorded half gates nothing.

**The runtime exposes per-frame counters headlessly**, computable from a frame's command stream
without a GPU present. This is a requirement on the runtime's design and not an afterthought: it
is what lets hosted CI, which has no real GPU, assert the things that cause the timing problems.

**Grouped by what has to be present to count it**, because that is what decides where each one
can be asserted — and grouping them by *when* they are counted hid that two of them are not the
runtime's at all.

| Counted from | Needs | Per frame | Per operation |
|---|---|---|---|
| The **stream, the pass and the loader** | Nothing — no backend, no device | Draw calls, state changes, offscreen passes, estimated shaded pixels, vertices deformed, binding evaluations, name resolutions (**must be zero**) | Puppet load steps, bytes read, bytes written per save |
| The **backend** | A backend in the process; **never a real GPU** — the noop device closes this | GPU resource creations, bytes uploaded | |
| The **test binary's global allocator** | A binary that registers one. `#[global_allocator]` is a property of a binary and **the runtime must not know one exists** | Heap allocations | Bytes retained per undo step, peak bytes during PSD import |

**Two corrections to this table, 2026-12-06, both found by transcribing it into code.** It said
*the command stream* where three of that row's per-frame quantities come from the **evaluation
pass** and both of its per-operation quantities come from the **loader** — the row was right,
since what each needs present is nothing, and only the heading overstated. And *bytes written per
save* sat in the backend's row while a save is `rigel-format`'s and nothing graphical is on its
path; by this table's own grouping it belongs where it now is. The backend's per-operation cell
is empty rather than removed, because a backend quantity measured per operation is a shape
nothing forbids.

**Each counter has a ceiling, or the baseline states why it has none**, and the file is where to
read which — it carries an `absent` row and its reason for every quantity without one, generated
from the counted set rather than written by hand, so one cannot go missing quietly. The reasons
are of three kinds: a criterion asserts the quantity's **zero** outright, which is stronger than
a ceiling, since a ceiling is a figure a stated reason may raise; an arrangement drives it rather
than a row of the dimension table, so no reference-to-stress ratio exists (see `CNT-3`); or
nothing performs the operation it is measured over, Studio having neither undo nor an importer. **This paragraph said
*each counter has a ceiling* flatly until 2026-12-06**, which was never true of the file it
describes.

CI fails on any counter above its
baseline unless the baseline changes in the same commit with a stated reason. This is the
primary gate, and it is exact.

**The first baselines are set from a development machine and are provisional**, because no
reference machine is available — see below. What a calibration sitting on real hardware buys is
not the baselines themselves but the relationship between a counter and milliseconds, which is
what stops the ceilings being arbitrary.

Nothing resolves anything by name inside the frame loop. A channel name resolves to a direct
reference when a puppet is installed and when a source connects — and a channel name is the
only name there is to resolve, because everything a puppet stores about itself it stores by
identifier ([I3](../invariants.md)). Animation lookup seeks rather than scanning. The name-resolution counter being zero is how this is enforced
rather than remembered.

**No reference machine is available for routine testing.** A weaker laptop can be borrowed on
a small number of occasions, late in development. This is a constraint with consequences that
must be stated rather than glossed:

- The wall-clock half of the strategy **does not run per commit**. There is no continuous
  frame-time series and no routine contended benchmark; the figures in the budget table are
  targets that nothing checks day to day.
- What occasional access buys is **calibration, not regression detection**. The right use of a
  rare sitting is to measure the counter-to-milliseconds relationship once — establishing what
  the per-frame counter ceilings actually cost in time on real hardware — so that the counters
  CI *can* run stop being arbitrary and start standing in for the budget. Spending a rare
  sitting hunting a regression instead would waste it.
- **This means the counter ceilings should be set provisionally and revised at the first
  sitting on real hardware**, rather than treated as settled now.
- **The per-frame counters therefore carry the entire requirement.** This is workable — they
  are exact, they catch the regressions that cause timing problems, and they run in CI without
  a GPU — but they measure work done, not time taken. A change that makes each unit of work
  slower without doing more of it passes every check.
- Consequently **the claim "runs well on weak hardware" is unverified** until someone with such
  hardware reports otherwise. The honest form of the claim is "designed to a budget, with the
  work-done half of that budget enforced".

The cheapest way to close this is a secondhand machine of the class above. For a project whose
premise is weak-hardware operation, it is the highest-value hardware there is to own, and the
gap above is what its absence costs.

A **soak run** at accelerated time, headless, with synthetic input, shows counters and resident
bytes flat over a stream's length. This is what catches the leak that only matters after three
hours, which is exactly when it is most expensive to discover.

**The stream length it targets is four hours** — long enough to cover the tail of real streams,
and past the point where the leak above would appear. **It is its own job, not a push gate.** At
sixty frames a second four hours is upward of eight hundred thousand frames, so folding it into
the workspace test run would put minutes onto every ordinary run and it would be turned off.
[testing.md](../testing.md) carries where it runs.

This section states *what must be verified and why the split falls where it does*, which is a
requirement. **How it is verified — the harness, the gates, and the full list of what is not
tested — is [testing.md](../testing.md)**, which does not restate the reasoning above.

## English only **[decided]**

User-facing text is English, and localisation is out of scope. No translation layer, no locale
files, no string catalogue built for extraction.

**Because:** the project's stated trade is depth over breadth, and a second language multiplies
the surface of every interface change for an audience the project has not yet got. This is a
scope decision rather than a technical one, and it is reversible at a real but bounded cost —
which is the reason not to build the machinery for it now.

It does not license the opposite mistake: text still lives where a person can find it rather
than being scattered through the interface code, because the user-facing string lint that
enforces the strict vocabulary ([decisions.md](../decisions.md)) needs somewhere to look.

## Behaviour under contention and over budget **[open]**

Two connected questions remain, neither decided, and nothing may assume an answer to either:

- Under contention, whether Live **yields** — dropping frames so the game wins — or **holds**,
  so the stream stays smooth and the game suffers.
- When a puppet exceeds the budget on a weak machine, whether Live **degrades, warns or
  refuses**, and whether it may hold textures below their authored resolution. This interacts
  with *no arbitrary dimension caps* in [puppet.md](puppet.md). Distinct from a **load limit**,
  which is a defence against a hostile file rather than a cap on authoring.

Both are Live's behaviour and are not needed until Live is built.

**The third question here has been answered.** The deadline-miss figures in the budget table
stand as written and stay provisional — they can only be measured at the calibration sitting, so
nothing routine checks them — and the soak targets four hours, above.

## Local log and diagnostics report **[proposed]**

Both applications keep a local log, bounded and rotated, never written synchronously or
allocated for inside the frame loop. A diagnostics report is one action in the control surface,
carrying build, commit, format version, operating system, graphics backend, adapter and the
recent log.

**The application never sends either.** A user attaches the report to an issue they file by
hand, which is the only route by which a problem reaches the developers
([decisions.md](../decisions.md)). **Neither may carry personal data:** home-directory paths are
redacted, and no puppet or scene content, channel value or camera-derived value appears.

The checks that hold this are in [ops.md](../concerns/ops.md), and
[analytics.md](../concerns/analytics.md) depends on it as its answer to whether a question can be
answered later.

## Windows code signing **[open]**

A certificate costs money. Whether to fund one or ship unsigned with published checksums is
undecided. macOS notarisation is `[open]` for the same reason, under *Support tiers* above.

