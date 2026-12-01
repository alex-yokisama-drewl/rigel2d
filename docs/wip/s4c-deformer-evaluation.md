# Feature: S4c — deformer evaluation, install derivation and stage 6

**Branch:** `feature/s4c-deformer-evaluation`
**Phase subsystem:** S4c in [plan.md](plan.md)

S4b landed the deformation model's stored form: a cage, a chain deformer and `joint` bindings
read, validate and write at format 2.1, and **a deformer loads and does nothing**. This makes
them evaluate. Influence is derived once at install from rest geometry and never in the frame
loop; a cage and a chain each deform what is beneath them; nesting sums displacements taken from
rest coordinates, outermost-last; and nothing degenerate or non-finite reaches geometry.

> This file lives only on its branch and is deleted in the last commit before merge. It exists
> so a session that has never seen this work can pick it up from this file alone — and so an
> implementer with no other context can be briefed from it. Strip anything that stops serving
> either. Git holds the history.

## Status

**Current task:** 10
(every other task is done, review fallout `R1`–`R5` included; the workspace carries no ignored
test)
**Blocked on:** nothing

---

## Assignment

### Goal

A puppet carrying a cage or a chain deformer evaluates to a posed tree in which what sits beneath
each deformer is displaced as [evaluation.md](../evaluation.md) sets, with every per-point
mapping derived at install from rest geometry.

### Out of scope

- **Anything the render stage owns.** S4c produces displaced geometry; S5 turns it into a command
  stream. No GPU work, no command stream.
- **Studio's authoring operations** — section N of
  [deformation-acceptance.md](../requirements/deformation-acceptance.md). There is no editor yet.
- **A stored per-vertex influence override.** `[open]` in
  [deformation.md](../requirements/deformation.md) and nothing may assume it. Influence is
  derived, always.
- **Driving a joint by coordinates.** Explicitly out of scope in the requirement.
- **Re-deriving on a rest-geometry edit.** The rule is stated and the trigger is an editor
  operation that does not exist. Derive at install; leave the incremental path.

### Doc set

- `CLAUDE.md` — current state and invariants
- `docs/vocabulary.md` — **load-bearing.** A *cage* is not a mesh group and holds no mesh; a
  *joint* is not a bone and not a node; *influence* is not a weight and is never painted or
  stored; a *deformation* is offsets on a node's own points, not what a deformer does to what is
  beneath it
- `docs/invariants.md` — **I2** and **I4** bind this work directly
- `docs/evaluation.md` — *5–6. Tree transform and deformer evaluation*, *A deformer contributes a
  displacement taken from rest coordinates*, *A cage*, *A chain deformer*, *What it costs per
  frame*, *Install derivation*, and *Nothing non-finite reaches geometry*. **This is the
  specification.**
- `docs/requirements/deformation.md` — the model, and the `[open]` on composed-scale bounds
- `docs/requirements/deformation-acceptance.md` — sections E, F, G, H, I, L
- `docs/format.md` — what a cage, a chain deformer and a `joint` binding store, and the
  install-work limit
- `docs/concerns/performance.md` — the frame loop's budget

### Acceptance criteria

From [deformation-acceptance.md](../requirements/deformation-acceptance.md): sections **E**
(influence derived, never stored), **F** (nesting composes displacements from rest coordinates),
**G** (work bounded before any of it runs), **H** (`DEG-2`, `DEG-3`, `DEG-4`, `DEG-6`), **I**
(diagnostics), and the **evaluated-geometry halves** of `UNK-1` and `UNK-4` in section L.

`DEG-5` is `#[ignore]`d on two fixtures the corpus does not carry — see task 9.

### Concern criteria

- **I2** — nothing but rendered puppet content reaches the render surface, on every degenerate
  and extreme path. `DEG-6` is the assertion.
- **I4** — install cannot fail. The work bound is therefore checked at **load**, which S4b
  already landed; S4c must stay inside a bound already committed.
- **I5** — no GPU resource creation in the frame loop. Untouched here, but the per-frame work
  this adds is what `docs/concerns/performance.md` budgets.
- `docs/concerns/security.md` — degenerate rest geometry must never reach a divisor.

### Already ruled out

- **Carrying a point through each nested deformer in turn.** Rejected in `evaluation.md`:
  contributions are computed from rest coordinates and summed, outermost-last, because summation
  is not associative and a deformer's effect must not depend on what inner ones did.
- **Re-deriving the mapping in the frame loop.** That is the whole reason install derivation
  exists; it would put a division, and for a chain a search, in the per-frame path.
- **Recomputing a chain's joint prefix per point.** The walk happens once per chain per frame.
  The obvious per-point implementation makes the cost the product of joints and points.
- **A posed form carrying a translation-rotation-scale triple.** `evaluation.md` is explicit: a
  non-uniformly scaled ancestor with a rotated descendant produces a shear no triple represents.
  The accumulated form holds a matrix product.
- **Storing influence.** Section E, and `docs/vocabulary.md`.

---

## Decisions

- **Influence lives in its own module, `crates/rigel-runtime/src/influence.rs`.** The derived
  values hang off `Resolved` like every other install derivation and are built inside
  `Resolved::of`, which is the existing shape; what is separate is the derivation itself, because
  `resolve.rs` was already 1880 lines and the derivation is a self-contained body of geometry
  with its own degenerate table. `docs/vocabulary.md` already names the thing, so the module has
  the term's name and nothing new was invented.
- **A point is located by composing *down* from the deformer, never by inverting the deformer's
  accumulated matrix.** Walking up from the point and multiplying each ancestor's own rest matrix
  gives the same relative transform with no divisor, so a collapsed scale anywhere in the tree is
  not a degenerate case here. An inverse would have been one per deformer per install **and** a
  fallback table entry.
- **A chain position is held as a link and a fraction of it, not as one arc-length number.** They
  are the same quantity and `ChainRest::arc` converts, but the pair is the form the quantity is
  *used* in: the link is the two bracketing joints, and the fraction is what a driven length
  re-maps proportionally within. Holding the single number instead would put the search that
  recovers the link back into the frame loop, which is the whole of what deriving at install
  avoids. Nothing stores both, so nothing can hold two readings that disagree.
- **The within-link fraction is clamped and a cage's coordinates are not.** That asymmetry is
  the documents' own — a cage extrapolates past its edge (*A cage*) and a chain clamps to the
  nearer end joint (*A chain deformer*, `CHN-5`) — and doing the chain's clamp here rather than
  at the blend means stage 6 needs no guard for a smoothstep of a negative.
- **Two counters, `influence_derivations` and `points_outside_a_cage`.** `INF-7` asks for the
  second by name and `NEST-4`/`WORK-4` need the first to be able to assert zero across a frame.
  Both are install-time totals that never move again, which is what makes the frame assertion a
  counter rather than a promise.
- **The composed length-scale clamp is `[1/64, 64]`, provisional.**
  [deformation.md](../requirements/deformation.md) leaves the bounds `[open]` and says what
  settles them is "a figure chosen against a real rig". There is no real rig on disk, and the
  requirement is only that the bounds leave headroom above zero so a product of many bindings
  cannot collapse a link. Powers of two so the clamp is exact in binary and the figure is
  obviously a placeholder rather than a measurement. **The `[open]` stays open** — this is a
  guard against collapse, not an answer to the question, and the section is not promoted.

- **Stage 6 lives in `crates/rigel-runtime/src/deforming.rs` and runs after the geometry stage,
  adding each contribution into the pose's own vertex buffer.** A contribution is a displacement
  in the deformer's own node space, so it reaches puppet space through the **linear part** of
  that deformer's accumulated transform — exact rather than an approximation, because
  `Accum(node)` is `Accum(deformer) * relative` whatever sits between the two, and a
  displacement takes no translation. Nothing is inverted and nothing is divided.
- **A cage's contribution is the bilinear reconstruction of its grid *offsets*, not the
  difference between two reconstructed positions.** The two are the same quantity — bilinear
  weights sum to one at every coordinate, inside the cell or outside — but only the first is
  exact in floating point. `DEF-6` asks for **exactly** zero from a cage nobody deformed, at
  every parameter value and including points outside its extent; zero offsets reconstruct to
  zero, while two nearly equal positions do not subtract to it. A cage used only to group art
  would otherwise move what is beneath it by a rounding.
- **Stage 6 evaluates deformers in reverse preorder, held as `Derivation::order`.** An ancestor
  precedes its descendants in preorder, so reversing it puts every deformer before the ones
  enclosing it; each contribution is added where it is computed, so the sum a point takes is
  innermost first and **outermost last** with no per-point ordering work. Two sibling deformers
  never enclose one point, so the order between them decides nothing, and it is the tree's own
  regardless.
- **A joint's posed frame is held as a displacement from its rest position and a cumulative
  bend, never as a position.** The walk accumulates `rot(bend) · span · scale − span`, so an
  undriven chain's displacement is a sum of exact zeros and `cos 0 − 1` is exactly zero.
  `CHN-10` asks for an undriven oblique chain's posed geometry to equal its rest geometry
  **exactly**, and the absolute form cannot give it: it recovers a rest position by accumulating
  differences, and `p + (q − p)` is not `q` in `f32`.
- **A driven length stretches a point along its own link's rest direction, measured from
  whichever bracketing joint is placing it.** Both joints bracketing a link use **that link's**
  scale and no other, which is what makes *proportionally within the link it scales* true at
  both ends: the start of the scaled link stays on its joint and so does the end. Folding the
  scale into a joint's own frame instead — the obvious alternative — leaks it into the
  neighbouring link and moves the next joint off the end of the one it bounds. The link's unit
  direction is derived at install (one division per link, never per frame), so the stretch is a
  dot product.
- **Joint bindings compose into a per-joint buffer on the pose, off a list of their own.** A
  joint is not a node, so a `joint` binding is on no node's binding list;
  `Resolved::joint_bindings` is in ascending binding identifier because the resolved binding
  list already is, which is the order section 4 fixes. Angles sum and length scales multiply,
  matching a transform binding's rotation and scale. An **undriven length is `1`** wherever it
  is read — the stored form has no flag, so an absent length is the contribution that changes
  nothing rather than a hole — and a `joint` binding now gets a separable-extension fill like
  every other kind, which it was skipped for while nothing read it.
- **Two per-frame counters, `joint_walks` and `joint_contributions`.** The first is `WORK-3`'s
  *once per chain per frame, never per point*, and the second is `CHN-3`'s *two joints and no
  others* — neither is observable in the geometry of a short chain, which is the case a wrong
  build is written against. They are the first counters here that rise every frame; what is
  asserted is what they rise *by*.
- **A point's arc-length position is the nearest point on the rest polyline, ties to the earlier
  link.** `evaluation.md`'s *A chain deformer* never stated a projection rule — a point beneath a
  chain is in the plane, not on the polyline — so task 2 inferred it from `CHN-6`, which requires
  vertices sharing an arc-length position to blend identically whatever their perpendicular
  distance. That is the only reading satisfying it, so the rule is now **stated** in
  `evaluation.md` rather than left as an implementer's assumption. Touches a `[proposed]`
  section; nothing was promoted.

- **A node origin is displaced in the accumulated transform's translation, after stage 5, and
  does not cascade.** The alternative is to displace a node's origin *before* the tree transform
  accumulates it, which is the shape that first suggests itself and is wrong: a child's
  accumulated transform is built from its parent's, so a child would take the map once at its
  own origin and again for every ancestor — a point carried through one deformer repeatedly,
  which is what *taken from rest coordinates* refuses. Applied after the accumulation, each
  origin takes exactly one contribution per enclosing deformer, at its own rest position, summed
  in the same reverse-preorder pass the points take. The **linear** part is untouched, which is
  what makes the node's rotation happen about the displaced origin.
- **The origin influence is one more point of the deformer's own influences, derived by the same
  code.** A node origin is a point in the deformer's space like any other, so it takes the same
  arithmetic, the same degenerate table and the same fallback as a vertex; what is separate is
  only which buffer the contribution lands in. `ResolvedDeformer::origins` indexes into the same
  run `ResolvedDeformer::beneath` does, so there is one influence store and not two.
- **The derivation now walks nodes that own no points**, which it did not before. A composite, a
  physics node and a chain deformer own none and each has an origin; skipping them was
  precisely `DEF-7`'s gap.
- **Node-origin passes get a counter of their own, `origin_derivations`, rather than joining
  `influence_derivations`.** The second number is the quantity `rigel_format::install_work`
  prices an install by, and the charge walks only the nodes that own points — so folding origins
  in would put the counter above a bound that is still correct about the work it priced, and
  would hide which of the two grew. Both carry the same frame assertion: zero across a frame
  (`NEST-4`).
- **A node origin does not move `joint_contributions`.** `CHN-3` is a claim about how many
  joints reach one point of the art — two, whatever the chain's length — and `NEST-5` reads it
  as *two for each chain rather than four pooled across both*. A number that also counted node
  origins would grow with the tree rather than with the blend, and neither criterion would be
  legible on it.
- **A node's accumulated matrix no longer reproduces its geometry, and that is the model rather
  than a defect.** A vertex takes the map at the vertex's rest position and the origin takes it
  at the origin's, so the two agree only where the map is constant between them. A consumer
  placing geometry reads `Pose::vertices`; `Pose::transform` is the node's origin and its linear
  part, which is what a physics anchor and a nested rotation's pivot need. Said on both
  accessors.

- **Inertness is read off the deformer's *accumulated* linear part, as
  `determinant().is_normal()`.** Not off its authored scale, which is what `DEG-2`'s fixture
  varies and what a literal reading would test. The determinant covers that case, a scale driven
  to zero by a binding, and a singular **ancestor** — each produces a map with no inverse, and
  it is the map that stage 6 carries a displacement through. `is_normal` rather than a
  comparison with zero is the floor-at-evaluation-precision shape
  [security.md](../concerns/security.md) already requires of every divisor guard, so a scale of
  `1e-300` cannot evade it in a different spelling. **A deformer beneath a singular ancestor is
  therefore inert too**, which the requirement does not say either way: everything under such an
  ancestor is already flattened onto a line, and a displacement projected onto that line is the
  undefined map rather than a deformation.
- **The composed length scale is clamped once per joint per frame, on the product, and a product
  that is not a number becomes `1`.** On the product because that is the quantity the
  requirement is about — clamping each contribution instead would bound no product at all, since
  a joint may carry as many bindings as a file likes, while changing what a single ordinary
  binding means. `1` for a `NaN`
  because a `NaN` compares with neither bound and `clamp` would carry it into the walk; `1` is
  the contribution that changes nothing, which is the answer section 4 gives for a scale
  everywhere else. **The angle is deliberately not clamped**: an angle sums, a bend of any size
  is a pose a person can read, and a sine is bounded whatever its argument.
- **The walk's own `length.is_finite()` guard was removed** rather than left as insurance. Stage
  4 now guarantees the bounds, and a guard whose comment claims to catch something unreachable
  is worse than none — the next reader has to work out which of the two statements is true.
- **An overflowing vertex falls back to the node's origin *as the pass has it*.** `DEG-3` says
  *falls back as a vertex already does* and the table says *the node's origin*, and after stage 6
  a node has two finite origins — stage 5's and the one an inner deformer displaced. The pass
  takes the latter, which is the nearer of the two to the pose the frame is building and is
  finite by the same guarantee. **This changed what tasks 3 and 4 left**: they dropped the
  overflowing contribution and kept the point's pre-deformer position, which is finite but is
  not the row the documents state.
- **`DEG-6` asserts the surface that feeds the render surface**, the render surface being S5's
  and not existing. What is asserted structurally is that in each degenerate and fallback state
  the posed tree is the puppet's own nodes one for one (nothing added, so no marker or
  placeholder can reach the stream), each node's run of geometry is as long as the points that
  node owns (nothing substituted), and every coordinate a consumer would read is finite. The
  diagnostics a degenerate file produces reach `Runtime::counters` and `Runtime::clamp_reports`,
  which no render path reads. `VER-2`, in `rigel-format`'s acceptance suite, took the same shape
  for the same reason and says so.
- **The unit-test puppets in `deforming.rs` are now files that validate** — a distinct puppet
  identifier and a texture record, which is all they were missing. `DEG-2` says *the file
  validates and loads* and `DEG-4` says *every finite file*, and neither means anything asserted
  over a structure a loader would refuse.

- **An entry of an unfamiliar kind is transparent to parentage and opaque to everything else.**
  `Resolved::of` resolves `Node::parent` through any run of `Preserved::opaque_nodes`, so a node
  beneath a kind this build cannot read hangs from whatever that entry hangs from. Everything
  else — a binding's target, a part's mask — still resolves against the nodes this build can
  read and comes back `None`, because passing those through would be a guess about what the kind
  is *for*, which is the thing `UNK-4` refuses. The two cases are different questions: *where is
  this in the tree* is answered by the identifier the entry carries, which
  [`OpaqueNode`](../../crates/rigel-format/src/puppet.rs) already keeps for the writer, while
  *what does this kind do* has no answer at all.
- **The walk through opaque entries is bounded by their count**, which is what makes it
  terminate on a cycle among them — the bound `preorder` and the influence derivation already
  take, for the same reason: a cycle is the validator's to name and the reader runs first.

- **The anchor is assembled in two passes, one on each side of stage 6, rather than by undoing
  stage 6 inside one.** The ancestors' half needs the accumulated transform **stage 5** produced
  and the node's own half needs what **stage 6** applied, and no single point in the frame has
  both: after stage 6 the parent's translation already carries its own origin displacement, and
  recovering the stage-5 value by subtracting it back out is a rounding where an ordering is
  free. Two passes cost one extra loop over the physics nodes, allocate nothing and iterate
  nothing.
- **`Pose` keeps each node's own origin displacement beside the accumulated transform it was
  added to** (`Pose::origin_displacement`), rather than physics recovering it. The accumulated
  translation is the one place that quantity is already mixed with the node's **own** simulated
  displacement, which is the single thing an anchor must leave out — so the consumer that needs
  it on its own needs it kept on its own. It records what was *applied*: a displacement stage 6
  dropped for overflow contributes nothing here either.
- **An origin displacement of exactly zero is skipped rather than added.** `DEF-6` asks a cage
  nobody deformed for exactly zero, and `t + 0.0` turns a `-0.0` into a `+0.0` — so the skip is
  what makes *a deformer nobody deformed changes nothing* true of an anchor to the bit, as it
  already is of the geometry.

- **The derived influence store gets a limit of its own rather than a written acceptance.** Task
  2b offered both and the measurement decided it: the entry is 20 bytes, not 16, so the ceiling
  `install-work` left standing is 335 MB and not 268 — half the player's 700 MB budget, reachable
  from a **1 KB** file. Accepting that would mean accepting that a stranger's puppet can take
  half the budget before any art is loaded, which is the shape [I1](../invariants.md)'s threat
  model is about. The acceptance was a real option and it is the worse one.
- **The figure is 64 MiB on a `Basis::Memory` footing, set from the player's budget.** Under a
  tenth of 700 MB, and still under a fifth of it if the store's growing vectors hold twice their
  length — which a doubling allocator permits and nothing here prevents. Measured against the
  generated workloads, `stress` derives **441,320 bytes** and `reference` **153,400**, so the
  figure is some 150 times stress, which is what *deliberately far above any authored puppet*
  means for this basis. **A multiple of the workload would be the wrong quantity**, the same
  argument `Basis::Memory` already carries: what decides this number is the budget it has to
  leave room in, not what a rigger builds.
- **The memory charge is a second closed form and not a reading of the work charge.** They differ
  in exactly one place and it matters: a pass under a **chain** costs that chain's joints in work
  — the arc position is found by searching the polyline — and **one entry** in memory, because
  what the search produces is one link and one fraction of it whatever the chain's length.
  Deriving one from the other would over-charge a chain by up to 256× on a figure justified in
  bytes, which stops being safe over-charging and becomes a different limit. The two share the
  tree walk and nothing else; `Tree` now answers both *what does a point cost above here* and
  *how many deformers are above here*.
- **The per-entry byte figures live in `rigel-format` and are asserted from `rigel-runtime`.**
  The store is the runtime's and the limit is the loader's, and `rigel-format` depends on nothing
  in this crate and must not. So the figure is stated where the limit is reasoned about, and
  `influence::charged_bytes` fails there if an entry outgrows it — the same shape as *the figure
  in `limits.rs` must match `crates/rigel-fixtures`*, which the corpus constants already use.
- **A node-origin pass is charged as one more of the node's points, not as a fourth term.** The
  derivation locates an origin with the same code at the same cost — a chain's polyline search
  included — so `(points_owned + 1) × cost_above(parent)` is the charge and a separate term would
  be the same arithmetic written twice. It is **not** charged in the memory limit the same way
  for the same reason in reverse: there the two differ, because a node-pass keeps bookkeeping a
  point-pass does not.
- **`derived-influence-over-limit` is a real just-over fixture rather than an `OWED` row.** It is
  **1,018 bytes** and straddles the figure by **one leaf cage**, asserted at compile time in
  `crates/rigel-fixtures`. The file size is the finding as much as the fixture is: a hand-built
  corpus can express this limit precisely *because* a cage amplifies, which is the same fact
  that makes the limit necessary.

- **The cage-grid aggregate is a count and not a byte figure**, which is `TotalKeyframeCount`'s
  footing rather than `DerivedInfluenceBytes`'s. Points are what a file's two numbers multiply
  out to; bytes are what the *runtime* holds them in, and the runtime holds a mesh vertex in the
  same buffers, so a byte figure here would be charging a store that is not all this limit's
  subject. The byte argument is kept where it belongs — `CAGE_GRID_POINT_RESIDENT_BYTES`, the
  multiplier the figure was set by, asserted from `rigel_runtime::pose` as the influence entry
  figures are asserted from `influence`.
- **It is charged as a running total in the decoder rather than as a closed form over the
  finished node list.** The two install charges need a tree walk and are taken once the tree is
  read; this one is a sum of `rows × columns` and nothing it needs arrives later, so charging it
  as each cage is read refuses the file before the rest of it is parsed — which is what *before
  allocating* means for a count only a running total can reach (`LIM-2`), and the shape the
  other declared aggregate already takes.
- **The figure is a whole number of maximal cages**, for the reason `InstallWork`'s is a cube:
  it is what makes a just-over fixture expressible. The full cages land exactly on it and a 2×2
  cage carries it over by four points, which is the smallest step the format permits.

## Tried and rejected

## Caught at gate

---

## Tasks

One commit each. Status: `todo` / `awaiting approval` / `done`.

### 1. Install derivation for a cage — `done`
Each point beneath a cage gets its cell and its bilinear coordinates within that cell, from
**rest** geometry. Outside the grid the cell index is clamped and the coordinates are not.
**Done when:** derivation is covered by unit tests including points outside the grid, and the
derived values are not written to the puppet (`CANON-1` still holds).

### 2. Install derivation for a chain — `done`
Each point beneath a chain gets its position along the rest polyline in arc length, found by
searching the polyline — which is why the install charge multiplies a point-pass by the chain's
joint count.
**Done when:** as above, including points past either end of the chain.

### 2b. The derived influence store gets a ceiling anyone has chosen — `done`

Tasks 1 and 2 created an allocation that did not exist before: the derivation is kept, so the
store is one entry per point-pass. A cage's entry is 16 bytes, and the `install-work` figure is
`2^24` point-passes, so a puppet wholly beneath cages reaches **about 268 MB of derived
influence** — against [platform.md](../requirements/platform.md)'s **700 MB resident budget for
the player**, on a machine where RAM and GPU memory are one pool. Chains store 8 bytes and are
charged per joint, so cages are the worst case.

It is **bounded** — `install-work` caps it transitively — but the figure was chosen from how long
an install may take, and its own note said so: *"and not from what it holds"*. Nobody has chosen
a figure for what it holds, and this is the first work that makes it hold anything.

`evaluation.md` and `limits.rs` both claimed the derivation *"allocates almost nothing"*. Both are
corrected; this task is the other half.

**Done when:** either a `Basis::Memory` limit on derived influence bytes exists, checked at
**load** like `install-work` because install cannot fail ([I4](../invariants.md)) and computed as
a closed form over stored counts; **or** the ceiling is measured against the budget and
deliberately accepted, with the figure and the reasoning recorded. Picking the second is a real
answer and must be written down as one, not reached by not doing the first.

**The limit was built, not the acceptance**, and the measurement is what decided it. The entry is
**20 bytes and not 16** — `Option<CageInfluence>` has no niche to put its `None` in — so the
ceiling `install-work` left standing is **335 MB**, not 268, and up to twice that while the
store's vectors hold more than their length. Half the player's whole 700 MB budget, on a machine
whose stress workload already spends 300 MB of it on textures, is not a ceiling anybody would
choose; and the file that reaches it is **1 KB**, because a cage's grid points are derived from
its `rows` and `columns` rather than stored. That amplification is the decompression bomb's shape
in a quantity no payload or parse-tree figure can see, which is what makes it a limit rather than
a budget.

`LimitKind::DerivedInfluenceBytes`, `Basis::Memory`, **64 MiB**, charged in
`crates/rigel-format/src/derived_influence.rs` at load. Entry and node-pass byte figures live in
`limits.rs`; the store they describe is the runtime's, so `influence.rs` asserts its own structs
against them rather than `rigel-format` reaching across.

### 3. Stage 6: a cage deforms what is beneath it — `done`
The cage's own grid points move by the deformation bindings on it; each point beneath is
reconstructed from its cell's four deformed corners by the derived bilinear coordinates, and the
difference from its rest position is that cage's contribution. Outside the grid this is linear
extrapolation, continuous across the boundary with no special case.
**Done when:** section B and the cage half of F pass.

### 4. Stage 6: a chain deforms what is beneath it — `done`
The joint walk happens **once per chain per frame**. A point takes its contribution from the two
joints bracketing its arc-length position and no others, blended by the cubic smoothstep
`3t² − 2t³`; past either end the blend clamps to the nearer end joint. A driven length re-maps
arc-length positions proportionally **within the link it scales**.
**Done when:** section C and the chain half of F pass, and a counter shows the walk runs once per
chain per frame rather than once per point.

### 4b. A deformer moves node origins, not only vertices — `done`

**`DEF-7` has nothing behind it and no task claimed it.** It asserts that a deformer containing a
child node whose origin is offset from the deformer's centre displaces that child's evaluated
**origin**, and that the child's rotation then happens about the displaced origin. Its named
wrong build is exactly what this branch currently is: *passes vertices through the map and leaves
node origins behind, so a rotation nested under a bent cage stays put while the art around it
moves.*

Install derivation covers only nodes that **own points** — a part's mesh vertices, a cage's grid
points — so a node origin takes no influence at all today.

**This blocks task 8.** [plan.md](plan.md) records `moves_a_physics_anchor` as knowingly wrong
*until a deformer displaces descendant origins, which is S4c*. Until this exists, task 8 has
nothing to become correct against.

**Done when:** `DEF-7` passes over both deformer kinds, a node origin beneath a deformer is
displaced by the map at its rest position, and a nested rotation happens about the displaced
origin. If the answer turns out to be that `DEF-7` should be restated rather than implemented,
that is a finding to raise, not a decision to take quietly — the criterion's wrong-build clause
describes a visible defect.

**Built as stated.** The derivation walks every node rather than only the ones that own points,
and each node's own origin is one more point of its enclosing deformer's influences; stage 6
adds the contribution into the node's accumulated **translation** after stage 5 has accumulated
it, so each origin takes the map once at its own rest position and nothing cascades. `DEF-7` is
a table-driven unit test over both kinds.

### 5. Nesting sums displacements taken from rest coordinates — `done`
Outermost-last, siblings in tree order.
**Done when:** section F passes whole, including a nested case whose grouping the sum order
decides.

**Section F, row by row, and where each is asserted** — all in `crates/rigel-runtime/src/deforming.rs`:

| Row | Test |
|---|---|
| `NEST-1`, cages | `nested_cages_each_contribute_at_the_points_rest_coordinates_and_sum` |
| `NEST-1`, chains | `nested_chains_sum_and_neither_blends_the_others_joints` |
| `NEST-1`, the two kinds together | `a_cage_over_a_chain_sums_two_rest_derived_contributions` |
| `NEST-2` | the same test, which also asserts the relocating build's answer is **not** produced |
| `NEST-3` | `nested_contributions_sum_outermost_last`, and `the_nested_sum_is_outermost_last_whatever_the_stored_order` |
| `NEST-4` | `nesting_derives_no_influence_in_the_frame_loop` |
| `NEST-5` | `nested_chains_sum_and_neither_blends_the_others_joints` |

Task 3 and task 4 had built reverse preorder and the two same-kind cases. What task 5 found
missing was the mixed-kind sum, `NEST-2` as a refusal rather than as a remark, the frame-loop
counter, and an order fixture whose **stored** layout is neither the tree's preorder nor its
reverse — the existing `NEST-3` fixture stores its nodes in tree order, so a build summing in
reversed stored order passes it.

### 5b. `install_work` prices no node-origin pass — `done`

Task 4b made every node's origin take influence under each enclosing deformer.
`rigel_format::install_work` still charges only nodes with `points_owned(node) > 0`, so a
composite, a physics node and a chain deformer are charged nothing although each now has an
origin derived under every deformer above it — and a node that does own points is charged for its
points but not its origin.

[evaluation.md](../evaluation.md)'s *Install derivation* states the rule this breaks:
**over-charging is safe and under-charging is the hole the limit exists to close.** This is that
hole, in the small.

**The quantity is node-passes** — nodes times enclosing deformers — bounded transitively at
`NodeCount` × `DeformerNestingDepth` ≈ 34,560 against an `install-work` figure of 2²⁴ ≈ 16.7
million, and about 1.4 MB of memory against task 2b's ≈ 268 MB. **Nothing is unbounded and this
does not move task 2b's arithmetic**, which is why task 4b left it rather than changing a load
limit's figure mid-task.

**Done when:** the charge prices node-origin passes, **or** the under-charge is accepted in
writing with this figure and `evaluation.md`'s rule amended to permit it. Changing the charge
moves the figure every existing just-over fixture is measured against, so it is a limits
conversation: take it with task 2b, which is the other half.

**The charge prices them**, as `(points_owned(node) + 1) × cost_above(parent)` — an origin is one
more of the node's points rather than a term of its own, because the derivation locates it with
the same code at the same cost, under a chain's polyline search included. The walk no longer
skips a node owning nothing.

**What it moved:** `install-work-worst-case`'s nesting term goes from 544 to 680 against a figure
of 16,777,216, so both halves of that pair still mean what their names say — and the compile-time
straddle in `crates/rigel-fixtures` now counts five points per cage rather than four, or it would
have stopped proving the under-case loads. `derived-influence-over-limit` gains 225 operations
against the same figure. Nothing else in the corpus moved and every fixture still reproduces byte
for byte, because what changed is the charge and not any file.

### 6. Degenerate and non-finite: the fallback table — `done`
`evaluation.md`'s *Nothing non-finite reaches geometry*, and the composed-scale clamp decided
above. Degenerate rest geometry never reaches a divisor.
**Done when:** `DEG-2`, `DEG-3`, `DEG-4` pass, each fallback fires under its own fixture, and
`DEG-6` asserts the render surface structurally.

**Built as stated, and the table turned out to be in two halves.** The rows `evaluation.md`
writes down were already real in stage 5 and already had a test each; what had nothing behind it
was everything this stage adds — the rows that live only in
[deformation.md](../requirements/deformation.md) and in `DEG-3`. See *Contradicts docs*.

| Row | Where it now is |
|---|---|
| A deformer whose own transform is not invertible is **inert** (`DEG-2`) | `deforming`, on `AccumulatedTransform::invertible` |
| A composed length scale reaching zero or overflowing | Stage 4, clamped into `[1/64, 64]` — `composing::clamp_length` |
| A composed angle leaving `f32` | `walk` |
| A cage grid offset that is not finite | `reconstruct`, unchanged |
| A point whose deformed position overflows | `deforming::fallback` — the node's **origin**, as a vertex already does |
| A descendant origin whose displacement overflows | `Pose::displace_origin`, unchanged |

`DEG-3` is one table-driven test over every row of both halves; `DEG-4` sweeps generated files
that each **validate**, and asserts the sweep reached a clamp bound and a non-invertible
transform so that passing is a claim about extremes; `DEG-6` is structural over what feeds the
render surface, the surface itself being S5's.

### 7. Unfamiliar kinds evaluate inertly — `done`
The evaluated-geometry halves of `UNK-1` (a subtree beneath an unknown deformer kind draws at
rest, undeformed) and `UNK-4` (an unrecognised binding kind contributes nothing).
**Done when:** both pass against the fixtures S4b built.

**Task 1's assumption was wrong, and `UNK-1` says the opposite.** The assumption read *a node
whose parent is an entry of an unfamiliar kind resolves to no parent, so it takes nothing from
the deformers above that entry*. `UNK-1`'s third clause is *and that the recognised cage
enclosing it still acts on it*, the fixture sits inside `rigged`'s cage for exactly that reason
and says so in its own builder comment, and `rigel_format::install_work` already walks **through**
opaque entries with a unit test naming the clause. So an unfamiliar entry is an **identity link**
and never a wall: `Resolved::of` resolves a parent through any run of opaque entries, and the
entry itself contributes no transform, no displacement and no containment, because nothing in it
may be interpreted ([I1](../invariants.md)).

The corollary the assumption drew — that the install-work charge over-charges such a file — is
false with it. The charge was already right; the runtime was the half that was wrong.

### 8. `moves_a_physics_anchor` becomes correct — `done`
[plan.md](plan.md) records it as **knowingly wrong until S4c**: it reads *a binding on a node at
or above a physics node* as *a binding that moves that node's anchor*, which a deformation
binding does not. It becomes correct when a deformer displaces descendant origins, which is this
subsystem. **Four S4b tasks each checked it and left it deliberately — do not treat it as a
stray.**
**Done when:** it reflects what actually moves an anchor, with a test that fails against the old
reading.

**What was wrong turned out to be the `joint` row, not the `deformation` one.** Task 4b made a
deformation binding on a cage above a physics node move that node's anchor, so the old reading
became right about the kind it had been wrong about. What it was still wrong about is a `joint`
binding: its target is a **joint identifier**, which a walk up the node tree can never match
against a node's, so every driven chain read as reaching nothing. The predicate now has a row
per binding kind, and `the_physics_anchor_predicate_agrees_with_the_pass` checks each against
what driving the parameter actually does to the simulation — the joint row is the one that fails
against the old reading.

**And it found a gap in `physics::anchors`** — see *Contradicts docs*. A deformer that is a
physics node's **direct parent** displaces that node's own origin and leaves its anchor where it
was, because `anchors` rebuilds the anchor from the **parent's** accumulated transform. The
predicate states what the pass does rather than what the model says, because a wrong oracle here
would redden `TRACK-2` for something that is not `TRACK-2`'s. Left as a finding: it is a change
to the physics pass, not to this predicate.

### 9. `DEG-5`'s two fixtures — `done`
`rigged:joint-binding-count-surplus` and `…-deficit`. The one remaining `#[ignore]` in the
workspace.
**Done when:** `DEG-5` runs un-`#[ignore]`d and the workspace carries no ignored test.

Both are `rigged` with its **angle-driving** joint binding one entry longer or one entry shorter
than its parameter's keypoints, and neither adds a figure of its own — the surplus repeats the
last entry and the deficit drops it — so nothing new had to be representable in `f32`. The
angle-only binding rather than the one that also drives a length, because an entry of the second
carries two members and adding or dropping one would differ in a length as well as in a count.
Both are refused by the one rule every binding's count takes, standalone and through the loader,
and the acceptance test's `assert_eq!` on the rules named is what says so.

### 8b. A physics node's own origin displacement reaches its anchor — `done`

Task 8 measured this rather than inferring it: **a physics node whose parent *is* a deformer
never gets its own origin displacement into the anchor.** `physics::anchors` rebuilds the anchor
from the **parent's** transform, so on `rigged` — whose `hair_physics` is a direct child of the
cage — driving the cage's deformation binding alone leaves that node completely still, while
`hair_physics_tip` one level down does move. The visible failure is hair hanging straight off a
bent cage, which is `DEF-7`'s own wrong build one level down.

**The rule is now settled** in [evaluation.md](../evaluation.md), *Physics reads backwards,
once*: `undisplaced` means undisplaced by **that node's own simulation** and nothing else. The
word was doing two jobs until stage 6 existed, and only one is justified by the reason the
section gives — self-reference. A deformer's displacement of the node's origin is not that node's
output, so reading it cannot run away, and it belongs in the anchor.

**Done when:** the anchor is the ancestors' accumulated transform composed with the node's own
composed transform **including** any deformer displacement of its origin and **excluding** its
own physics displacement; a test over a shape with **one physics node directly beneath a
deformer** fails against the current build (`rigged` hides the gap, because its two physics nodes
sit one under the other); and the physics pass still never iterates.

**The anchor is written in two pieces, because it is built out of two stages' output.**
`physics::anchors` moved to **between stage 5 and stage 6** and composes the ancestors' half;
`physics::anchor_origins` runs after stage 6 and adds what a deformer did to the node's own
origin, read off `Pose::origin_displacement`. Neither iterates and the backward read is the same
one frame old.

**The composition had to move, and that is the half task 8 did not measure.** Composing with the
parent's transform *after* stage 6 carries the parent's own origin displacement down as well —
so a node beneath another beneath one cage would take that cage's map **twice**, which is what
*taken from rest coordinates* refuses and what stage 6's own *it does not cascade* already
forbids for an origin. It is invisible on `rigged`, whose two physics nodes sit close enough
together that the cage's map barely differs between them. The install agreed with the new
reading all along: `Simulation::at_rest` seeds the anchor straight off the installed accumulated
transform, stage 6 included and nothing cascaded, so a frame now reproduces what an install
produced.

**`moves_a_physics_anchor` followed the pass**, as task 8 said it would: its two deformer rows
ask whether the deformer is above the **physics node**, not above its parent, and
`the_physics_anchor_predicate_agrees_with_the_pass` gained the fifth shape that tells the two
readings apart — `rigged` with its second physics node hung from the root, so the only one left
beneath the cage is the cage's direct child. That row fails against the parent-based reading,
which was checked by putting it back.

### 5c. A cage's grid points are materialised and charged by nothing — `done`

Found by task 2b while building the derived-influence limit, and **not closed there** because it
is a third limit rather than a correction to that one.

`rigel_runtime::resolve::rest_vertices` materialises every cage's grid points into the rest
buffer, and the pose keeps a second copy. A **composite may be root and may contain cages**, so a
composite root with `NodeCount − 1` flat cages at `CageGridPointCount` each is `2159 × 16_384` ≈
**35.4M points — about 283 MB per buffer and 566 MB across the two**, against
[platform.md](../requirements/platform.md)'s 700 MB player budget.

**It charges zero under both new limits**, because `install-work` and `derived-influence-bytes`
are charges over *passes* and a flat tree has none. It charges nothing under any payload or
parse-tree figure either: a cage's grid points are derived from `rows × columns` rather than
stored, so the file is **a few kilobytes**. That amplification is the decompression bomb's shape
in a quantity nothing currently measures.

**S4c created it** — before stage 6 a cage loaded and did nothing, so nothing materialised its
grid.

**Done when:** a puppet-wide aggregate of cage grid points is a load limit with its own just-over
fixture, checked at **load** (`I4`) as a closed form over stored counts. It is the same shape
[format.md](../format.md) already records as owed for deformer binding values, and `WORK-7` is
where the criterion row goes.

**`LimitKind::TotalCageGridPointCount`, `Basis::Memory`, 1,048,576 points**, charged as a running
total across the node walk in `crate::decode`'s `cage` — the shape `TotalKeyframeCount` already
takes, and the one that bites earliest. Stated in **points** and not in bytes, as that aggregate
is, because points are what the file's two numbers multiply out to; what turns the count into the
memory argument is `CAGE_GRID_POINT_RESIDENT_BYTES`, a figure in `limits.rs` that
`rigel_runtime::pose` asserts against from the other side.

**The arithmetic above understates by a third, and the correction is the better argument.** There
are **three** buffers sized per point, not two — `Resolved::rest_vertices`, `Pose::deformation`
and `Pose::vertices`, each `[f32; 2]` — so the uncapped case is **24 bytes a point** and some
**849 MB**, which is past the whole player budget on its own rather than most of it.

**What the figure is derived from:** 1,048,576 points is 25 MB across those three, or 34 MB while
the rest buffer's growing vector holds twice its length — under a twentieth of
[platform.md](../requirements/platform.md)'s 700 MB resident budget for the player, on a machine
where RAM and GPU memory are one pool and the stress workload already spends 300 MB of it on
textures. **What would move it:** that budget, or a fourth per-point buffer, which moves what the
count buys without moving the count. The generated workloads charge **6,720** cage grid points at
`stress` and **1,328** at `reference` — measured on 2026-12-01 by summing `rows × columns` over
the cage nodes of each loaded workload — so the figure is some 156 times stress.

**`cage-grid-points-over-aggregate`**, a **1,253-byte** fixture: a composite root with 64 cages at
the full grid, landing exactly on the figure, and one **2×2** cage more. Four points over is the
smallest a cage can carry it, `cage-resolution-at-least-two` being the floor. The tree is
deliberately **flat**, so the fixture charges zero install work and zero derived influence — a
unit test asserts both — and nothing but this limit can be what refuses it. Its straddle and its
neighbouring limits are asserted at compile time in `crates/rigel-fixtures/src/puppet.rs`, and
`LimitKind::TotalCageGridPointCount` is in the completeness walk's `JUST_OVER` table.

### 10. The documents catch up, and the plan moves on — `todo`
Including two items carried into this branch rather than left in a session: the **CI concurrency
defect** (below) and anything the handoff turns up.
**Done when:** `scripts/docs-check.sh` is clean, `doc-reviewer` has run over this feature's blast
radius, and `plan.md` records S4c done with what S5 inherits.

### R1. An undeformed cage could move its art — `done`
`influence::CageRest::at` took its finiteness guard on the bilinear coordinate in `f64` and then
narrowed it with `as f32`, **which saturates**. A cage with `extent: [1e-30, 1e-30]` over a
vertex at `[1e10, 0]` — a file nothing is wrong with, `1e-30` being an ordinary `f32` and
`cage-extent-positive` wanting only finite and positive — gives `1e40`, finite as a double and
`+inf` once narrowed. The infinite coordinate makes infinite bilinear weights, `∞ × 0` is `NaN`,
and `fallback` drops the vertex onto the node's origin: **a cage with no deformation binding at
all moving what is beneath it**, which `DEF-6` says is exactly zero.

**Fixed by guarding the narrowed value**, which is the row *a rest point that is not finite takes
nothing, and its neighbours are unaffected* already states — it had simply never been applied at
the precision the coordinate is stored in. Two tests written first and failing first:
`influence::tests::a_coordinate_that_saturates_when_narrowed_takes_nothing` (the influence is
`None`, and the neighbouring point is not) and
`deforming::tests::a_coordinate_that_saturates_when_narrowed_leaves_the_art_where_it_was` (the
art is bit-identical to its rest position). Before the fix the second returned `[0, 0]` for a
vertex at `[1e10, 0]`.

**`DEG-4`'s sweep is left where it is.** It asserts *finite*, and the fallback this defect
produced **is** finite — the whole mesh at the node's origin — so no range of extents would have
reddened it and none would now. What catches this shape is `DEF-6`'s *exactly zero*, which is
where the regression test went. Widening the sweep would add a path and assert nothing new about
it.

### R2. `points_outside_a_cage` counted node origins — `done`
`INF-7` is about **art** that overhangs a cage. Both the origin pass and the point pass ran
through `influence::locate`, which incremented the counter, so a number meant to grow with the
overhang grew with the tree as well. `locate` now takes a `Pass`, and only `Pass::Art` counts —
the split `deforming::chain_origins` already makes for `joint_contributions`, for the same
reason and now with the same words.

### R3. The overflowing-origin row had three answers — `done`
`evaluation.md` said the node *rests at its authored origin*, `deforming.rs`'s own table said
*the origin stage 5 gave it*, and `Pose::displace_origin` implements a third: it drops the
overflowing contribution and keeps what is already there, **including an inner deformer's
displacement**. They agree under one deformer and part under two.

**The code's behaviour is right and both tables now say so.** Not because it is what exists:

- a rewind would discard an inner deformer's finite, correct contribution because an **outer**
  one overflowed, which is the opposite of what every other row of the table does — *it
  contributes nothing, and does not take the rest of its cell with it*, *its neighbours are
  unaffected*;
- the **vertex** row was settled the same way on this branch, and a node origin is one more
  point of the deformer's influences by this branch's own decision. Two readings of one table
  for the same quantity is the ambiguity, not the fix;
- `Pose::origin_displacement` records *what was applied, not what was offered*, because a
  physics anchor needs it; a rewind would have to rewind that too, and nothing keeps the
  undisplaced translation, so recovering it is a subtraction and a rounding — which the anchor
  decision above already refused.

`an_overflowing_deformer_leaves_an_origin_where_the_inner_one_put_it` is the case the readings
part on: two nested cages, only the outer overflowing, the inner's offset exact in binary at the
coordinates involved so the expectation is arithmetic.

### R4. A chain's overflow behaviour was in neither table — `done`
`walk` reset the running displacement to `[0, 0]` and carried on, so every joint past the
overflow posed as though every link before it were at rest. Finite on every path, so `I2` held —
but it is a partial reset of a quantity no row names.

**The behaviour changed to match a row that exists** rather than the row being added. *A deformer
whose composed output is non-finite contributes the identity and its content draws undeformed* is
what `DEG-3` asks of a chain, and the whole chain now poses at rest when its own walk leaves
`f32`. The reason is not economy of rows: reaching the overflow at all takes a sum of at most a
few hundred terms passing `3.4e38`, so **every joint before it is already displaced by some
`1e36`** — art that is unreadable or has already fallen back to its node's origin. Preserving it
buys nothing and the reset adds a tear at an arbitrary joint. Both tables say it, under the row
it belongs to rather than as a row of its own. `JointFrame`'s derived `Default` went with it: it
gave `cos` a zero, which is not the identity it is used as.

`a_chains_displacement_leaving_f32_rests_the_whole_chain` fails against the reset — it produced
`[0, 0]` for a vertex at `[5, 0]`, the `NaN` blend's fallback onto the part's origin.

### R5. The allocation gate's scope note claimed what is no longer true — `done`
`scripts/allocation-bounded.sh` scoped itself to `decode.rs` and `archive.rs` as *the two modules
that build collections out of a file before anything downstream has bounded it*. S4c put two
file-amplified allocations outside that scope — the derived influence store and a cage's
materialised grid points — and both were found by hand. The header now names them, says plainly
that a pass here covers nothing outside those two files, and says why choosing a new scope is a
piece of work of its own. **The scope is unchanged**: `docs/concerns/README.md` holds that a
check reading as covering more than it does is worse than no check.

---

## Carried in

**The CI concurrency defect**, found while landing S4b and deliberately not fixed there.
`.github/workflows/push-gates.yml`'s concurrency group is
`push-gates-${{ github.event.pull_request.number || github.ref }}`, which gives a `push` run
`refs/heads/<branch>` and a `pull_request` run the PR number — **different groups**, so the whole
workflow runs twice, concurrently, on metered runners. Its own comment says the key exists to
prevent exactly that.

It is **not** merely wasted minutes: both runs attach check runs under the same required context
names to the same commit, so a macOS job that the runner queue times out at 15 minutes leaves a
`cancelled` check that blocks the merge even when its twin is green. `enforce_admins` is on, so
nobody can override it. PR #18 hit this and needed the push run's job re-run separately.

**The comment's own stated intent is also wrong.** Putting both events in one group with
`cancel-in-progress` would reliably leave a *cancelled* check under a required name, which is the
failure above. The fix is to not double-trigger: keep `push` for same-repo branches and let
`pull_request` fire only for forks, via a job-level guard on
`github.event.pull_request.head.repo.full_name != github.repository`.

**Scoped here rather than as a `small-fix`** because it is a configuration change to how the
project's gates run, which that lane excludes, and getting it wrong either ungates the default
branch or blocks every merge. It belongs in task 10 or its own branch once S4c is not in flight.

---

## Handoff

**Built:**

- `crates/rigel-runtime/src/deforming.rs` — **stage 6**, both halves. Deformers are evaluated in
  reverse preorder (`Derivation::order`), so each point's sum is innermost-first and
  outermost-last. A cage's contribution is the bilinear reconstruction of its own grid offsets
  at the derived coordinates; a chain's is the cubic-smoothstep blend of its two bracketing
  joints' posed frames, with a driven length re-mapping positions within the link it scales.
  Either way the contribution is a displacement in the deformer's own node space and reaches
  the frame through that node's accumulated **linear** part.
- The **joint walk**: every chain posed once per frame, before any point is touched, into a
  scratch sized at install and held on the `Runtime`.
- **Joint binding evaluation**, which did not exist: `Resolved::chains`, a joint identifier
  index, `Resolved::joint_bindings`, a `Values::Joint` fill, and a per-joint composed-drive
  buffer on the `Pose` reset each frame to *angle 0, length 1*.
- Two per-frame counters: `joint_walks` and `joint_contributions`.
- `crates/rigel-runtime/src/influence.rs` — influence derived at install from rest geometry,
  reached through `Resolved::influence`. A cage's half: each point beneath gets its cell, clamped
  into the grid, and its bilinear coordinates within it, unclamped. A chain's half: each point
  beneath gets its position along the rest polyline, found by projecting it onto every link and
  taking the nearest, as the link it falls in and how far along that link it is.
- Two counters on `Counters`: `influence_derivations` and `points_outside_a_cage`.
- **Section F covered whole**, including the mixed-kind nested sum, `NEST-2` asserted as a
  refusal of the relocating answer, `NEST-4`'s frame-loop counter over a `Runtime` across
  posing and scrubbing, and an order fixture whose stored layout is neither preorder nor its
  reverse.
- **A deformer moves node origins** (`DEF-7`): the derivation walks every node, not only the
  ones that own points, and each node's own origin is one more point of its enclosing deformers'
  influences (`ResolvedDeformer::origins`). Stage 6 adds the contribution into the node's
  accumulated **translation** through `Pose::displace_origin`, after stage 5 has accumulated it,
  so nothing cascades and the linear part is untouched. A third counter, `origin_derivations`.
- **The fallback table, made real and proved**, across three modules: `deforming` turns a
  deformer whose own transform is not invertible inert (`AccumulatedTransform::invertible`) and
  falls an overflowing vertex back to its node's origin (`deforming::fallback`); `composing`
  clamps a joint's **composed** length scale into `[1/64, 64]` after composition
  (`composing::clamp_length`); the rows stage 5 already took are unchanged. `DEG-2` over both
  deformer kinds, `DEG-3` as one table over every row of both halves, `DEG-4` as a generated
  sweep of validating files, and `DEG-6` as a structural assertion over what feeds the render
  surface.
- **The unit-test puppets in `deforming.rs` are files a loader accepts**, which they were not:
  they carried the puppet's identifier on a node as well and named a texture nothing held.
- **`rigged:joint-binding-count-surplus` and `rigged:joint-binding-count-deficit`**, which
  removes the **last `#[ignore]` in the workspace**: `DEG-5`'s joint row runs, and the suite
  reports zero ignored tests everywhere.
- **A physics node's anchor carries its own deformer displacement** (task 8b):
  `physics::anchors` composes the ancestors' half between stage 5 and stage 6, and
  `physics::anchor_origins` adds stage 6's displacement of that node's own origin afterwards,
  off a new `Pose::origin_displacement`. Three unit tests in `physics.rs` over a cage with one
  pendulum hanging straight from it: the simulation moves when the cage bends, an undisplaced
  anchor is **exactly** the origin stage 6 placed, and a second pendulum beneath the first takes
  the cage's map once rather than twice.
- **`moves_a_physics_anchor` has a row per binding kind** and no longer reads a `joint`
  binding's target as a node identifier. `the_physics_anchor_predicate_agrees_with_the_pass`,
  beside it, checks the predicate against the pass over four shapes — one binding kind on
  `body_lean` at a time, with a physics subtree moved under the chain for the row the old
  reading fails.
- **Unfamiliar kinds evaluate inertly** (`UNK-1`, `UNK-4`): `Resolved::of` resolves a parent
  through any run of opaque entries, so a subtree beneath a kind this build cannot read stays
  inside the deformers above it and takes nothing from the entry.
  `crates/rigel-runtime/tests/unfamiliar_kinds.rs` carries the evaluated halves over the two
  committed fixtures — the subtree draws and is finite, it evaluates exactly as it does with the
  entry removed and its children hung from the cage, the enclosing cage's **deformation** reaches
  it, and an unrecognised binding kind leaves every vertex bit-identical at the neutral keypoint
  and away from it. Three of the four `UNK-1` tests fail against the previous reading.

- **A load limit on what the install derivation keeps** (task 2b):
  `LimitKind::DerivedInfluenceBytes`, `Basis::Memory`, **64 MiB**, charged in
  `crates/rigel-format/src/derived_influence.rs` as a closed form over stored counts at load and
  never at install ([I4](../invariants.md)). Point-passes at one entry each and node-passes at an
  entry plus their bookkeeping; a pass under a chain is **one** entry whatever the chain's joints,
  which is where this charge parts company with the work one. `install_work::Tree` now answers
  both *what does a point cost above here* and *how many deformers are above here*, and the two
  charges share the walk and nothing else.
- **The per-entry byte figures**, `DERIVED_INFLUENCE_ENTRY_BYTES` and
  `DERIVED_INFLUENCE_NODE_PASS_BYTES` in `limits.rs`, with
  `influence::charged_bytes` in `rigel-runtime` failing if the store they describe outgrows them
  — the cross-crate half of the limit, since `rigel-format` cannot see what it is pricing.
- **`derived-influence-over-limit`**, a **1,018-byte** fixture whose derived influence is one leaf
  cage past the figure, refused by this limit and not a neighbour. Its straddle and its three
  neighbouring limits are asserted at compile time in `crates/rigel-fixtures/src/puppet.rs`.
  `LimitKind::DerivedInfluenceBytes` is in the completeness walk's `JUST_OVER` table, not `OWED`.
- **`install_work` prices node-origin passes** (task 5b): the charge is
  `(points_owned(node) + 1) × cost_above(parent)` and the walk no longer skips a node owning
  nothing, so a composite, a physics node and a chain deformer beneath a deformer are charged what
  their origins cost. The compile-time straddle behind `install-work-worst-case` counts five
  points per cage rather than four, or it would still assert something true while no longer
  proving the under-case loads.

- **A load limit on the puppet-wide total of cage grid points** (task 5c):
  `LimitKind::TotalCageGridPointCount`, `Basis::Memory`, **1,048,576 points**, charged as a
  running total across the node walk in `crate::decode`'s `cage` and so at **load**, never at
  install ([I4](../invariants.md)). It closes the one quantity both install charges are blind to,
  because both are over *passes* and a flat fan of cages beneath a composite root has none —
  and the one no payload or parse-tree figure reaches, because a cage's grid points are derived
  from `rows × columns` rather than stored.
- **`CAGE_GRID_POINT_RESIDENT_BYTES`** in `limits.rs`, with an assertion in
  `rigel_runtime::pose` that fails if a point is held in more than it says — the cross-crate
  half, since the limit is a count and the argument behind it is in bytes `rigel-format` cannot
  see. A fourth per-point buffer fails there rather than silently making the figure wrong.
- **`cage-grid-points-over-aggregate`**, a **1,253-byte** fixture whose cage grid points are four
  past the figure: 64 cages at the full grid landing exactly on it, and one 2×2 cage beside
  them, all directly beneath a composite root. `LimitKind::TotalCageGridPointCount` is in the
  completeness walk's `JUST_OVER` table.
- **The completeness walk's aggregate assertion is table-driven**, over every declared aggregate
  and the per-item chain each has to bind tighter than, rather than over the keyframe chain
  alone — which is the home `docs/concerns/security.md` names for *an aggregate limit exists
  wherever per-item limits multiply*.
- **`docs/format.md` *Load limits* names every limit the loader enforces again**: the cage-grid
  aggregate, and `derived-influence-bytes`, which the previous task landed without it.
- **The review fallout**, `R1`–`R5` above: a cage's bilinear coordinate guarded at the precision
  it is stored in, `points_outside_a_cage` counting art alone, the overflowing-origin row
  settled and said in both tables, a chain whose walk overflows resting all of it, and the
  allocation gate's scope note no longer claiming a scope it lost.

**Decisions made:** in *Decisions* above, and in `R1`–`R5` for the review fallout.

**Contradicts docs:**

- **`docs/requirements/deformation-acceptance.md`, `DEG-3`: *a descendant origin passed through
  an overflowing deformer rests at its authored origin*.** Settled the other way by `R3`, and
  the wording is wrong twice over. *Authored* is not what any build does or could do — the
  origin a node falls back to is its **accumulated** one, carrying its ancestors' transforms and
  whatever its own bindings drove, which is not what a file authored. And it picks the reading
  that discards an inner deformer's finite contribution, which is what the row now refuses. The
  criterion's own fixture cannot tell the difference, carrying one deformer. **Reported and not
  edited**: amending a criterion is not an implementer's to do. The nearby *falls back as a
  vertex already does* is neutral and stays true.
- **`docs/evaluation.md`'s fallback table had no row for a chain's walk overflowing**, and
  `deforming.rs`'s had none either, while the code did something neither described. `R4` closed
  it by moving the behaviour under the row that already existed rather than by writing a
  seventh. Worth noting for the sweep this leaves: a table of fallbacks is checked against the
  code by `DEG-3`, which only asserts the rows that are *in* it — a behaviour in neither table
  is invisible to the one test whose job is coverage of the set.
- **Task 5c's own statement of the defect, and the *Contradicts docs* entry it came from, say
  the pose keeps a **second** copy of a cage's grid points. There is a third.** The buffers
  sized one entry per point are `Resolved::rest_vertices`, `Pose::deformation` and
  `Pose::vertices`, each `[f32; 2]`, so a point costs **24 bytes** resident and not 16. The
  uncapped case is **849 MB** rather than 566 — past
  [platform.md](../requirements/platform.md)'s whole 700 MB player budget on its own, not most
  of it. Both figures are corrected in the task above. The error direction is the dangerous one:
  it under-states what the limit exists to stop.
- **`docs/requirements/deformation-acceptance.md`, `WORK-7`: *The figures are owed … so until
  they exist these fixtures sit in LIM-1's `OWED` table*.** Plainly false now, and it was
  already false before this task: a cage's rows, its columns, their product, joints per chain
  and the deformer nesting depth all carry figures and all sit in `JUST_OVER`. What is still
  owed is one quantity — the puppet-wide aggregate of **stored deformer binding values** — and
  the clause should say so rather than speaking for the row as a whole. **The clause was
  edited**, in commit `7102a87`, which brought the row's owed-figures statement in line with the
  limits that exist; amending a criterion is not an implementer's to do, so that edit is the
  owner's to confirm or revert.
- **`crates/rigel-format/tests/acceptance/deformation.rs`,
  `work_7_joints_per_chain_has_a_fixture_just_over_its_limit`, says *the remaining five
  quantities … have no `LimitKind` yet*.** Four of the five do, and have had since S4b. Only the
  binding-values aggregate is without one. The test's assertion is still right; its doc comment
  describes a state of the world two tasks old. Left alone because it is an acceptance test.
- **`docs/format.md`, *Load limits*, named neither `derived-influence-bytes` nor this task's
  aggregate**, which is the gap the previous task reported and this one closes. The sentence
  *the solve is what it catches while allocating almost nothing* is corrected in place rather
  than deleted, because the conclusion it draws survives and the reason given for it does not —
  the derivation is kept, so it allocates one entry per point-pass.
- **`docs/evaluation.md`, *Install derivation*, still describes a limit set two members short**,
  and task 10 owns it. It is the one remaining document in which a reader of the specification
  alone builds a loader that admits what this one refuses.
- **`docs/evaluation.md`, *Install derivation*, and `docs/format.md`, *Load limits*, now both
  describe a limit set that has one more member and a charge with one more thing in it.** Neither
  names `derived-influence-bytes`, and `format.md` is the narrative home of every load limit, so
  a third-party implementer reading it builds a loader this one refuses files past. The claims in
  those sections that need the edit are false now rather than merely incomplete:
  `evaluation.md`'s *whether that ceiling is the right one is a figure nobody has chosen* (it is
  chosen, 64 MiB, `Basis::Memory`); its first bound term, **point-passes**, which now counts a
  node's own origin as one more of its points; and `format.md`'s *the solve is what it catches
  while allocating almost nothing*, which is the same *allocates almost nothing* the branch has
  already corrected twice elsewhere. `limits.rs`'s own doc comment was corrected in place.
- **`docs/requirements/deformation-acceptance.md`'s fixture catalogue table has no row for
  `derived-influence-over-limit`**, so `docs-check.sh` lists it among the unlisted fixtures; run
  the script for the current list. The check reports rather than fails, so this is a debt and not
  a break, but it is a debt this work added.
- **`WORK-7`'s owed list is unchanged by this and should say so.** It is table-driven over six
  quantities, of which *the puppet-wide aggregate of stored deformer binding values* still has no
  `LimitKind` — `derived-influence-bytes` is a different quantity (what install derives, not what
  the file stores) and does not discharge it.
- **Nothing bounds a cage's grid points in aggregate, and the new limit does not reach them.**
  `rigel_runtime::resolve::rest_vertices` materialises every cage's grid points — `rows × columns`
  of them, derived rather than stored — into the rest buffer, and the pose keeps a second copy. A
  **composite** may be root and may contain cages, so a puppet of a composite root with
  `NodeCount − 1` flat cages at `CageGridPointCount` each is some **35 million points**, around
  **566 MB** across the two buffers, from a file of a few kilobytes. It charges **zero**
  install work and **zero** derived influence, because nothing is beneath a deformer: both
  charges are over passes, and a flat tree has none. `docs/format.md` *Load limits* already
  records the shape — *per-item limits multiply* — for the deformer-binding aggregate it says is
  owed; this is the same shape over a second product and is not in that sentence. Out of scope
  here and reported rather than fixed: it is a third limit, not a figure in either of these two.
- **`docs/wip/s4c-deformer-evaluation.md`'s own task 2b said a cage's entry is 16 bytes and the
  ceiling about 268 MB.** The struct is 16 bytes; the entry the store holds is
  `Option<CageInfluence>`, which has no niche to put its `None` in and is **20**. The ceiling is
  **335 MB**, and up to twice that while the store's vectors hold more than their length. Both
  figures are corrected in the task above. `evaluation.md`'s looser *a few hundred megabytes*
  survives the correction.
- **`docs/requirements/deformation-acceptance.md`'s `DEG-5` says *a `joint` binding is not in
  scope here*, and section H's own acceptance module carries a `DEG-5` row for one.** The
  criterion was amended on 2026-11-30 — *its count is against its parameter's keypoints, which
  is the rule every binding already carries … a row here would duplicate the generic one* — and
  `deg_5_a_joint_binding_value_count_is_refused_in_both_directions` was written in the same
  commit and left `#[ignore]`d on two fixtures the corpus did not carry. Task 9 built the
  fixtures and the row passes, so nothing is broken; what is wrong is the criterion saying the
  row is out of scope while the suite asserts it. Either the sentence should say the joint case
  is covered by the generic rule **and asserted on this kind too**, or the row should move to
  wherever the generic count rule is accepted. The two fixtures are also not in the fixture
  catalogue table, which is where `VAL-12` and `VAL-13`'s sweeps read from — `docs-check.sh`
  lists both as unlisted.
- **Task 8b resolved this, and it is kept because the wording it names is still in the
  document.** `docs/evaluation.md` now says two things about a physics anchor that stopped
  agreeing when stage 6 landed, and `physics::anchors` implemented the older one. *Physics reads backwards,
  once* defines the anchor as *the ancestors' accumulated transform composed with the node's own
  undisplaced composed transform*, which is what `anchors` builds; the stage-6 section task 4b
  added says *the accumulated transform is what a physics anchor and a nested rotation's pivot
  need*, and that transform is the one stage 6 **displaced**. The two disagree for a physics
  node whose parent is a deformer: `anchors` rebuilds from the parent, so the node's own origin
  displacement — the thing `DEF-7` exists for, and which `Pose::transform` does carry — never
  reaches the arm. `rigged` is exactly that shape, with `hair_physics` a direct child of the
  cage: drive the cage's deformation binding alone and `hair_physics` does not move while
  `hair_physics_tip`, one level further down, does. The visible failure is the hair hanging
  straight off a bent cage, which is `DEF-7`'s own wrong-build clause one level down.
  **Fixed by task 8b**, which settled it the way *Physics reads backwards, once* now states:
  the anchor carries the node's own deformer displacement and excludes only its own simulation.
- **`rigel_format::OpaqueNode::parent` says it is read *"to place the entry back in the canonical
  order, and to resolve a reference to the entry … never to interpret it"*, and that list is
  already short by one.** `rigel_format::install_work::Tree` reads it to walk *through* the
  entry, which is neither placing nor resolving a reference to it, and `UNK-1` requires the
  runtime to do the same. The rule the comment is reaching for is right — the entry's **kind**
  and its **source** are never interpreted — but what it actually says forbids the one reading
  `UNK-1` mandates. It needs a third line: the parent is also read to place what hangs *beneath*
  the entry, because an entry nobody can read still holds a position in the tree.
- **`docs/requirements/deformation-acceptance.md`, `UNK-1`, is the only place the transparency
  rule is written down**, and it is written as an assertion rather than as a rule.
  `docs/evaluation.md` says nothing about an entry of an unfamiliar kind anywhere in stages 5
  and 6; `docs/format.md`'s *A node* and the containment table do not say what one means to the
  tree; `docs/requirements/deformation.md` does not either. The assumption task 1 recorded is
  what a reader of the specification alone arrives at, and it is the opposite of the answer —
  which is the same shape tasks 4b and 6 found, the claim living in an acceptance criterion
  while the specification is complete-looking and silent. `evaluation.md` needs the sentence:
  an entry of a kind this build cannot read is an identity link in the chain of transforms and
  in the chain of enclosing deformers, and contributes nothing of its own.
- **`docs/requirements/deformation-acceptance.md`, `UNK-1`, has one clause nothing can falsify
  today.** *With no displacement from the unknown node* cannot be told apart from *the unknown
  node's own transform is applied* on `rigged:future-minor-deformer-kind`, because the entry's
  stored transform is the identity. It cannot be told apart on **any** file either: an opaque
  entry reaches the runtime as bytes nobody parses, so there is no inhabitant of the type that
  could carry a transform to apply. The clause is satisfied by construction rather than by a
  check, which is worth a sentence where a later version might be tempted to read one member of
  an entry it otherwise cannot read.

- **`docs/requirements/deformation-acceptance.md`, `CHN-6`: "the strip's width is preserved
  under a pure rotation of a joint".** Not true of the model the same documents specify, except
  where the two bracketing joints share a posed frame. Blending two rigid frames linearly
  scales a perpendicular offset by `cos(d/2)`, `d` being the angle between them — a strip
  across a link whose ends differ by a quarter turn loses 29% of its width.
  [deformation.md](../requirements/deformation.md)'s *Blending happens between adjacent joints
  only* names that shortening itself and accepts it, small because adjacent joints differ by
  small angles. The clause holds under a rotation of the chain's **first** joint, which turns
  every frame alike, and that is how the test asserts it; as written it reads as a general
  guarantee, and a build written from it would renormalise the blended rotation, which is a
  different model.
- **`docs/evaluation.md`, *A chain deformer*, does not say what the **first** joint's angle is
  relative to**, that joint having no previous link. The build takes it as a bend of the whole
  chain about that joint — the cumulative sum starts at it — which is the only reading under
  which a straight chain is all zeros *and* a first-joint angle does anything. Worth a sentence
  where the relative-angle rule is stated.
- **`docs/evaluation.md` never says a deformer moves a node's origin, and the whole of stage 6
  follows that document.** *A deformer contributes a displacement taken from rest coordinates*,
  *A cage* and *A chain deformer* each say what a deformer does to a **point**, and *Install
  derivation* lists what is derived as *for each point beneath a cage* and *for each point
  beneath a chain* — points of nodes that own points. The claim `DEF-7` traces to lives only in
  `docs/requirements/deformation.md`'s *A deformer moves points, not only vertices*:
  *everything beneath a deformer passes through its map: mesh vertices, **and each descendant
  node's own origin***. Task 4b implemented the requirement; `evaluation.md` is the document
  that is silent, and the silence is why the gap survived four tasks. It needs the sentence —
  what an origin is derived against, that the contribution lands in the accumulated
  translation, and that it does not cascade.
- **`docs/evaluation.md`, *Install derivation*, states the install-work bound's point-pass term
  as what the derivation costs, and `rigel_format::install_work` charges it that way — neither
  prices a node-origin pass.** `point_passes` walks only the nodes with `points_owned(node) > 0`,
  so a composite, a physics node and a chain deformer are charged nothing although each now has
  an origin derived under every deformer above it, and a node that owns points is charged for
  its points and not for its origin. The uncharged quantity is **node-passes** — nodes times
  enclosing deformers, bounded transitively by the node-count and tree-depth limits and far
  smaller than point-passes on any file near the figure — so nothing is unbounded, but the
  charge under-charges, which `Install derivation`'s own *over-charging is safe and
  under-charging is the hole the limit exists to close* names as the thing not to do. Left
  alone deliberately: changing the charge moves the figure every existing fixture is measured
  against, which is a limits conversation and not this task. `origin_derivations` is a separate
  counter so the gap is visible rather than hidden inside a number that used to mean
  point-passes.

- **`docs/evaluation.md`, *Install derivation*: "It allocates almost nothing, so no memory limit
  sees a file that takes minutes to install."** The first clause is false of any build that
  **keeps** the derivation, which is what install derivation is for — the point of deriving once
  is that the frame loop reads it back. The store is one entry per point-pass, so at the
  `install-work` figure of 2^24 a file wholly under cages reaches a few hundred megabytes of
  derived influence. The conclusion the sentence draws still holds (no memory limit *bounds the
  time*, which is why the work limit exists), but the reason given for it does not, and a build
  written from the sentence alone would have no reason to expect the allocation at all.
  `crates/rigel-format/src/limits.rs`, `LimitKind::InstallWork`, repeats the claim verbatim.
- **`docs/evaluation.md`, *A chain deformer*, never says what a point's arc-length position is
  measured *from*.** A point beneath a chain is somewhere in the plane, not on the polyline, and
  the document gives no projection rule — the nearest point on the polyline is the only reading
  that satisfies `CHN-6` (*influence varies along the chain and not across it*), so that is what
  this build does, but it is inferred from an acceptance criterion rather than stated in the
  specification. The same sentence also leaves what happens at an exact tie between two links
  undefined; ties go to the earlier link here, which keeps the result the data's.

- **`docs/evaluation.md`, *Nothing non-finite reaches geometry*, says nothing about a deformer,
  although its own opening sentence says it covers *stages 3 to 6*.** Every row of its table is
  stage 5's — a node's composed transform, the composition with its parent, a vertex, a
  deformation offset — and each already had a build and a test behind it before this task. The
  rules this stage actually needs are **not there**: that a deformer whose composed output is
  non-finite contributes the identity, that a point whose deformed position overflows falls back
  as a vertex does, and that a descendant origin passed through an overflowing deformer rests at
  its authored origin all live only in `docs/requirements/deformation.md` and in `DEG-3`. The
  inert non-invertible deformer and the composed length-scale clamp are rules of the same kind
  and are in neither table. **This is the same shape task 4b found and the section's own closing
  paragraph names it** — the specification complete-looking and wrong by omission, the claim
  living in the requirement. The table needs the rows.
- **`docs/requirements/deformation.md`'s reason for inertness is false of this build.** *A cage
  or chain node whose own transform is not invertible is inert — **influence is derived in node
  space from rest geometry**, and a non-invertible deformer contributes nothing rather than
  producing an undefined map.* The clause in bold is the reason given, and it presupposes that
  reaching the deformer's node space means inverting its transform. It does not: task 1 decided
  to compose **down** from the deformer, so a singular deformer reaches no divisor at install and
  nothing about the derivation needs this rule. The rule is still right and is now implemented —
  but for the reason the build had to supply, which is that a singular linear part projects every
  displacement onto a line, and art sliding along an invisible rail is the undefined map rather
  than a deformation of anything. The behaviour the document asks for is unchanged; the
  justification it gives is not the one that holds.
- **`DEG-2` asserts that the file *validates and loads*, and there is nothing that could refuse
  it.** The validator has no rule about a node transform's scale beyond finiteness — a zero scale
  is a legal value on any node, deformer or not — so the clause is satisfied vacuously and the
  wrong build it guards against ("refuses the file") is not reachable from the rules as they
  stand. Worth either a sentence saying so or a rule that makes the clause bite.
  `rigged:cage-singular` is also not in the corpus, so the criterion's own fixture is still owed.
- **`docs/evaluation.md`'s table row *A vertex overflows → It falls back to the node's origin*
  is ambiguous once stage 6 exists.** A node has **two** finite origins during the pass — the one
  stage 5 accumulated and the one an inner deformer displaced — and the document names neither.
  This build takes the displaced one; both are finite, so the choice is invisible to [I2](../invariants.md) and
  visible in the geometry. One clause settles it.
- **`DEG-1`'s link floor is a rule about joint *positions*, not only about the gap between
  them, and nothing says so.** The criterion reads *adjacent joints must lie far enough apart
  that the link length is a normal positive number in the evaluation precision*, which a reader
  takes as a statement about the distance. The validator measures the link between the two
  positions **after narrowing them**, so a gap of `6e-4` between joints at `1e6` is a link of
  exactly zero and the file is refused — the gap is above any floor and the positions are
  ordinary. That is the right behaviour, and it is what `DEG-4`'s generator fell over on. The
  criterion should say that a link has to survive narrowing *against the positions it is
  measured between*.

- **`docs/evaluation.md`, *Physics reads backwards, once*, says *the ancestors' accumulated
  transform* without saying which one, and the two readings differ.** A physics node's parent has
  two accumulated transforms in a frame — the one stage 5 built the node's own matrix from, and
  the one stage 6 left after displacing the parent's origin. Composing with the second carries
  the parent's origin displacement down into the child's anchor **as well as** the child's own,
  which is one point passed through one deformer twice and is what the same document's *It does
  not cascade* forbids for an origin. The sentence needs the stage named: the ancestors'
  accumulated transform **as stage 5 produced it**. Nothing else in the document chooses, and the
  build that reads it the other way looks right on any rig whose physics nodes sit close
  together.

- **`crates/rigel-runtime/src/physics.rs`'s module documentation said *a physics node reads the
  previous frame's **accumulated** transform of its own node*, and
  `docs/wip/s4-evaluation-pass.md` is cited for the mismatch.** It is now a third thing again:
  the anchor is neither the accumulated transform (which carries the node's own simulation) nor
  the ancestors' alone (which misses the node's own origin displacement). The module's own text
  was corrected here; whether `docs/evaluation.md`'s loose sentence is still worth keeping is
  task 10's.

**Traps:**

- **A guard taken in one precision and a value stored in another is not a guard**, and this
  codebase has produced it twice now — S4b's review found the shape, and `R1` found it again in
  `CageRest::at`. The tell is a `is_finite` or `is_normal` whose argument is not the expression
  the `as f32` is applied to. The two places that get it right say so and why
  (`ChainRest::of` narrows a joint position before measuring the link; `CageRest::of` tests the
  cell at `f32` although it keeps it at `f64`), so a new one is readable against them. Checked
  across both modules while fixing it: nothing else in `influence.rs` or `deforming.rs` guards
  before it narrows.
- **A degenerate-geometry defect can live entirely inside the *finite* guarantee**, where every
  test asserting finiteness passes. `R1`'s cage produced `NaN`, the fallback caught it, every
  coordinate stayed finite, `DEG-4` was green, and the bug was an **undeformed** cage moving
  art. A property sweep asserting *finite* can never find it however wide its range; what finds
  it is `DEF-6`'s *exactly zero*. Worth knowing before widening a sweep in response to a
  finding.
- **Counting the buffers a point is held in is something to do by reading the fields, not by
  trusting a sentence.** Two documents and the task's own statement said two; the third buffer
  is two struct fields apart from the others and in a different module. A per-point byte figure
  is one `grep` from being wrong by a third, and wrong the way that admits the file.
- **`scripts/allocation-bounded.sh` reads `decode.rs`'s test module too**, and a `vec![x; n]`
  whose `n` came from the **limit table** reads to it exactly like one whose `n` came from the
  file. It is a source-text lint and that is the bargain; the fix is to push in a loop rather
  than to widen the gate, which `docs/concerns/README.md` calls worse than no entry.
- **A just-over fixture for an aggregate wants the limit to be a whole number of maximal
  items.** The fixture lands exactly on the figure with full cages and goes over with a minimal
  one — four points, which is as *just* as a product of two counts bounded below by two can be.
  Had the figure not been a multiple of the per-cage limit, the nearest expressible file above
  it would have been most of a cage over, and the straddle would have asserted much less.
- **A byte figure taken off the struct rather than off the stored element under-charges by a
  quarter.** `CageInfluence` is 16 bytes and the store holds `Option<CageInfluence>`, which has
  no niche to put its `None` in and is 20. The task's own arithmetic, and the paragraph in
  `evaluation.md` behind it, both took the struct. `size_of` the thing the `Vec` is **of**.
- **A `Vec` grown by pushing can hold twice its length**, so a store charged at its length can be
  twice that resident. The influence store is built by `push` throughout. The figure was chosen
  with that doubling in it rather than the charge being inflated, because a charge that is not
  the bytes it says it is would be the fiction `Basis::Work`'s own note warns about.
- **A leaf hanging off a stack of deformers is one level deeper than the stack.** A fixture built
  to stress a limit *below* the nesting cap has to put its stack at `cap − 1`, or the leaves put
  a path at `cap + 1` and the nesting limit refuses it first — a just-over fixture for somebody
  else's limit, which is the failure the completeness walk exists to catch.
- **Changing an install charge leaves the compile-time straddle in `crates/rigel-fixtures` true
  and no longer meaningful.** The assertion is `charge <= limit`, so raising the real charge
  without raising the term in the assertion keeps it green while it stops proving the under-case
  loads. Nothing fails; the fixture simply stops being guarded. The acceptance test is what
  actually caught it, which is one `load` of one fixture and would not have caught a smaller
  margin.
- **An anchor that is wrong by a deformer's map does not look wrong.** Every anchor error this
  task touched moves a pendulum by the same displacement the art around it took, so the hair
  still hangs near the hair — a single physics node under a bent cage sits still while its
  parent's art moves, and a cascading anchor overshoots by the map's difference across one link.
  Both read as a slightly stiff or slightly loose rig. What tells them apart is an equality
  against the node's **posed origin** with the simulation held at rest, which is what the two
  unit tests in `physics.rs` assert.

- **A chain's posed frames must be relative, not absolute.** Accumulating joint positions and
  subtracting the rest position gives a displacement that is not exactly zero for an undriven
  chain, and `CHN-10` asks for exactly. The same trap in the other half: a cage's contribution
  taken as *reconstruction minus rest position* is not exactly zero for an undeformed cage,
  which `DEF-6` asks for. Both are one shape — subtract where the quantities cancel **before**
  they are rounded, not after.

- **A link's floor is measured against the magnitude of the joint positions.** See *Contradicts
  docs*. Any generator placing joints by accumulating steps has to draw the step and the
  position from **one** decade, or it produces files the validator refuses for a reason that
  looks nothing like what it did.
- **A singular deformer's contribution does not look broken.** A zero scale on one axis projects
  the displacement onto a line, which reads as a weaker deformer rather than as an undefined map
  — so a test asserting *the content beneath draws at rest* against a lone singular deformer
  passes whether the build is inert or projecting. Only nesting it **inside a healthy deformer**
  tells the two apart, which is why `DEG-2`'s fixture is two cages.
- **The test module's shared puppet builder produced structures no loader would accept**, and
  nothing had noticed because nothing had asserted it: the puppet carried the same identifier as
  a node and every part named a texture that was not there. Any new fixture in that module
  inherited both, and the symptom is an `IdentifiersUnique` violation reported against whatever
  the test thought it was asserting.
- **A `joint` binding's target is a joint identifier, so `node_of` returns `None` for it** and
  the binding silently belongs to no node's list. That is correct and is why there is a second
  list; a build that only ever walks node binding lists evaluates every chain as undriven, and
  every fixture asserted at rest still passes.
- **The last joint of a chain has a composed length that scales nothing**, because it leaves no
  link. The walk composes it anyway and stores zero stretch for it, so a file carrying one —
  which `joint-length-not-on-a-last-joint` refuses, but install cannot — changes nothing.

- **A cage's axes are `[columns, rows]`, not `[rows, columns]`.** Axis zero is spanned by the
  columns and axis one by the rows, and the stored resolution names them the other way round.
  `rigel_format`'s validator already takes the axis-order reading; `CageInfluence` does too and
  carries `corner()` so nothing downstream has to hold the inversion in its head.
- **A rest point's position has to be carried into the deformer's node space before it means
  anything.** Deriving a cell from the vertex as stored passes every fixture whose part sits at
  the cage's origin with an identity transform, which is most hand-built ones.
- **A chain's links are not one per joint and are not one per `windows(2)` either.** The last
  joint leaves none, and a link below the floor is left out — so a link's index into `joints` has
  to be carried on the link rather than inferred from its position in the list. Stage 6 reads
  `ChainInfluence::link` as a position in `joints`, never as a position in `ChainRest::links`.

- **A node origin displaced before stage 5 cascades, and the symptom is a plausible number.** A
  child under a displaced parent lands at the parent's contribution plus its own, which looks
  like a slightly stronger deformer rather than like a point carried through one deformer twice
  — the discriminating case needs two nested origins at *different* places in the map, which is
  what `a_displaced_origin_does_not_cascade_onto_its_children` builds.
- **A nesting-order fixture only tests the order if its stored layout fights it.** The
  `NEST-3` fixture stores its nodes in tree order, so a build summing in *reversed stored
  order* produces the right answer on it and fails only on a file laid out some other way —
  which is a file from a writer that is not ours. The second fixture stores
  `MIDDLE, UNDER, OUTER, INNER` precisely so that neither stored order nor its reverse gives
  the specified result.
- **A physics node's anchor is not `Pose::transform` of that node**, and the gap is invisible
  on the obvious fixture. `rigged` carries two physics nodes, one under the other, and the
  deeper one's anchor *does* move when a cage above them bends — so a test asserting *a
  deformer above a physics node moves its anchor* over the puppet as a whole passes while the
  node directly beneath the cage sits still. Only a shape with **one** physics node directly
  beneath the deformer tells the two apart.

- **A detached subtree looks like a stiff one, and `UNK-1`'s first clause passes either way.**
  *The part beneath the unknown kind draws* holds whether the subtree hangs from the cage or
  from nothing at all — a detached part still has its own vertices and its own transform, and
  still evaluates finite. What tells the two apart is driving the parameter the enclosing cage
  is bound to and asserting the part **moves**; a test built only from the first clause accepts
  the build that dropped the subtree out of the deformer.

- **Walking only the nodes that own points is invisible in every hand-built fixture**, because
  the usual shape is a part directly beneath a deformer and a part's own origin is rarely the
  thing asserted. A composite between the two is what makes the gap show, and nothing in the
  corpus had one.

**Assumptions:**

- *Task 1's assumption about a parent of an unfamiliar kind was **wrong** and is settled by task
  7 — see that task and* Contradicts docs. *The entry is an identity link, not a wall, and the
  install-work charge it said over-charges was already correct.*

**Deferred:**

- **Carrying the physics node's own stage-6 origin displacement into its anchor** — see
  *Contradicts docs*. It needs stage 6 to hand `anchors` what it applied, and it needs
  `docs/evaluation.md` to say which of its two sentences is the rule.
- **Section L's rows in `rigel-runtime`'s acceptance suite.** `UNK-1` and `UNK-4`'s evaluated
  halves are asserted in `crates/rigel-runtime/tests/unfamiliar_kinds.rs`, which is the
  implementer's own check and deliberately not in `tests/acceptance/` — the position
  `separable_extension.rs` already holds, and for the same reason. The acceptance suite is
  still owed the rows.
- ~~**Charging a node-origin pass in `rigel_format::install_work`**~~ — **done**, task 5b.
- ~~**An aggregate limit over a puppet's cage grid points**~~ — **done**, task 5c.
- **The puppet-wide aggregate of stored deformer binding values is still owed**, and this does
  not discharge it: of the aggregates `WORK-7` lists, that one alone has no `LimitKind`.
  The quantity is what the file *states* — joints times keypoints times bindings — rather than
  what two of its numbers multiply out to, so nothing here reaches it.
- **A just-under sibling for `cage-grid-points-over-aggregate`.** The under-case is asserted at
  compile time and loaded by a unit test in `decode`, which is where the straddle for the
  derived-influence limit also sits; a second committed artifact would prove what those already
  do. The same reasoning as the row below, and no criterion asks for one here either.
- **Whether a part's mesh vertices want an aggregate too.** They go into the same three buffers,
  and `VertexCount` times `NodeCount` is tens of millions — but a vertex is *stored*, so the
  parse-tree figure holds the total at a couple of million and some tens of megabytes. Bounded
  transitively, by a figure that is an accounting estimate rather than a measurement, which is a
  weaker guarantee than a declared aggregate and worth revisiting when that charge is retuned.
- **A just-under sibling for `derived-influence-over-limit`.** `install-work-worst-case` has one
  because `WORK-1` asks for it by name; no criterion asks here, and the straddle is asserted at
  compile time instead, so the loading half would be a second artifact proving what the
  assertion already does.
- **`WORK-2`'s separate counters** for a deformer's own control points and the points beneath
  it. `joint_walks` and `joint_contributions` are the two the chain criteria name; the full
  per-term set belongs with the counter baseline, which `docs/runtime.md` puts in S6.
- **The `[open]` on the composed length-scale bounds stays open.** `[1/64, 64]` is in the build
  and is a guard against collapse, not an answer:
  [deformation.md](../requirements/deformation.md) says what settles it is *a figure chosen
  against a real rig*, and there is still no real rig on disk. The section is not promoted and
  nothing may read the figure as settled. It is repeated as a constant in the test rather than
  read off the implementation, so moving it fails a test rather than silently taking it along.
- **Fixtures and acceptance tests for section H.** `rigged:cage-singular` and the other
  `rigged:<defect>` fixtures the section names are not in the corpus, so `DEG-2`, `DEG-3`,
  `DEG-4` and `DEG-6` are unit tests in `deforming.rs` building the same shapes in code — the
  same position sections B, C and F are in, below, and for the same reason.
- **Fixtures and acceptance tests for section F.** `nested-rest-coords`, `nested-order-sensitive`
  and `chain-nested` are named in the criteria and are not in the corpus, so every row above is
  asserted by a unit test building the same geometry in code. The expectations are hand-derived
  either way; the acceptance suite is still owed the rows, as it is for sections B and C below.
- **Fixtures and acceptance tests for sections B and C.** `cage-one-cell`, `cage-outside`,
  `chain-straight`, `chain-overhang`, `chain-strip` and the rest are named in the criteria and
  are not in the corpus, so every criterion above is asserted by a unit test building the same
  geometry in code. The expectations are hand-derived either way, but the acceptance suite is
  still owed the rows.

Settled rather than deferred, from task 2's list: the rest position of a point in the
deformer's node space is **recomputed**, from one rest transform per node kept on `Beneath`.
Storing it per point would be an entry per point-pass, which is the quantity task 2b is already
weighing against the player's memory budget; recomputing is four multiplies and four adds. A
cage needs it not at all.

**Tried and rejected:**

- **Widening `DEG-4`'s swept extent range in response to `R1`.** It is the obvious reading of
  *the sweep did not reach this*, and it is the wrong lever: the sweep asserts *finite*, the
  defect's output was finite, and no range reddens a test that cannot express the claim. The
  range stays where it is and the regression test is `DEF-6`-shaped.
- **Adding a seventh fallback row for a chain's walk overflowing** (`R4`). The behaviour was
  statable — *every joint past the overflow poses as though every link before it were at rest*
  — but nobody would choose it, the pose it preserves is already unreadable, and it is a
  partial reset of an intermediate quantity rather than an answer. The row that exists is the
  better one and the behaviour moved to it.
- **Rewinding an overflowing origin to the one stage 5 left** (`R3`). It is what
  `evaluation.md` and `deforming.rs` both said and it is implementable —
  `Pose::origin_displacement` keeps the quantity to subtract. It discards an inner deformer's
  finite contribution, costs a rounding to recover, and splits the table's reading of a vertex
  from its reading of an origin, which are the same point by this branch's own decision.
- **Stating the cage-grid aggregate in bytes rather than in points.** It would carry its own
  justification and need no second constant. It also prices a quantity `rigel-format` cannot
  see — the buffers are the runtime's — in a unit the file never speaks, where
  `TotalKeyframeCount` already shows an aggregate count working and keeping the byte argument
  in the figure's note. The byte figure is there all the same, as the thing the count is
  multiplied by rather than as the thing charged.
- **Charging the aggregate in its own module beside `install_work` and `derived_influence`.**
  Those two need a tree walk and a closed form worth testing on its own. This one is a sum of
  `rows × columns`, and a running total in the decoder bites before the rest of the file is
  read — which is what *before allocating* means for a count only a running total can reach.
- **Charging a deformation binding's declared `grid` as well.** It carries the same two numbers
  and the validator already requires it to agree with its cage's, so charging both would double
  every bound cage against a figure argued from what the runtime materialises **once**.
- **Deriving the memory charge from the work charge.** They look like the same walk in different
  units and they are not: a pass under a chain costs that chain's joints in work and one entry in
  memory. Reusing `cost_above` would over-charge a chain by up to 256× on a figure justified in
  bytes, which is not safe over-charging but a different limit with a misleading name.
- **Charging the memory limit in entries rather than bytes.** It would spare `rigel-format` the
  two byte constants and the cross-crate assertion behind them. It also makes the figure one the
  next reader has to decode against a budget stated in megabytes, which is the fiction
  `Basis::Work`'s own note rejects for the opposite case.
- **Putting `DerivedInfluenceBytes` in the completeness walk's `OWED` table.** Every honest reason
  a row could give there is false: the fixture is a few dozen cage nodes and 1,018 bytes, and the
  reason it is that small is the same amplification that makes the limit necessary.
- **Charging a node-origin pass as a fourth term of the install-work bound.** It is the same
  arithmetic as the point term over the same walk at the same per-deformer cost, so a term of its
  own would be one expression written twice and two places to forget a chain's joint count.
- **Rounding `DERIVED_INFLUENCE_ENTRY_BYTES` up to 32 for headroom.** A figure that is not the
  bytes it claims is the thing this limit is supposed to answer; the headroom belongs in the
  limit, where it is argued against the budget, rather than hidden in the unit.
