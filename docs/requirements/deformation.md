# Requirements — the deformation model

How a puppet's geometry moves, and how an author produces that movement. One document rather
than two, because *what bends my art* and *how do I make it bend* are one question a rigger
arrives with, and the answers constrain each other. [puppet.md](puppet.md) keeps what a puppet
is; [authoring.md](authoring.md) keeps the rest of Studio.

## What deformation is, and what moves geometry **[decided]**

A puppet's geometry is triangulated meshes with texture coordinates. **Deformation moves
vertices; the drawing follows by affine interpolation inside each triangle.** Nothing else is
on the table and nothing else is wanted — it is what the GPU does with a textured triangle for
free, and the alternatives (spline free-form deformation, moving least squares,
as-rigid-as-possible) either need a denser mesh anyway or cost per-frame CPU the budgets in
[platform.md](platform.md) do not have.

Three things move geometry, and they are deliberately different:

| | Moves | Stored as |
|---|---|---|
| A **node transform** | A whole node and everything beneath it | Translation, rotation, scale |
| A **deformation binding** | The points one node owns — a mesh's vertices, or a cage's grid points | An offset per point, per keypoint |
| A **deformer node** | Everything beneath it | Per kind, below |

Only the second is a *deformation* in the sense [vocabulary.md](../vocabulary.md) defines.

## There are two deformer node kinds, and the tree shows two **[decided]**

A **cage** bends a region of several parts together. A **chain deformer** bends one long thin
thing along its length. They are **separate node kinds** — not one kind with a mode — in the
interface and in the format alike.

**Because** [puppet.md](puppet.md#what-a-puppet-is-proposed) declares what a node may contain
*per kind*, and both the validator and the deletion cascade reason over kind. One kind with a
discriminant would push the difference into validator exceptions, which is the failure the
per-kind declaration exists to prevent. A rigger seeing two things while the format declares one
is also how someone comes to hold a wrong model of what they are editing.

**A part is a leaf and carries no deformer of its own.** Art that wants a chain sits beneath a
chain deformer, exactly as art that wants a shared transform sits beneath a container. This is
what lets a hair strand drawn as a base part and a separate highlight part share one chain,
which a per-part form could never do.

**A chain deformer may not be the root.** It bends geometry along a line, and a puppet-wide one
deforms everything by a rule nobody can mean. **A cage may**, and ordinarily is — an undeformed
cage is the container the root has always been.

**Neither kind draws.** Both are subject to the existing rule for a node that renders nothing.

**A cage nobody deforms is a plain container**, and that is where art wanting only a shared
transform goes. Its rest grid is the identity, so an undeformed cage changes nothing and is
skipped; the rigger picks no resolution unless they intend to bend something. This is not a new
burden — the node kind a cage replaces always carried a mesh too — but it is the answer to
*where do I just group things*, and [puppet.md](puppet.md#what-a-puppet-is-proposed) now says so.

## A deformer moves points, not only vertices **[proposed]**

Everything beneath a deformer passes through its map: mesh vertices, **and each descendant
node's own origin**. A rotation nested under a bent cage that did not carry its origin would
stay behind while the art around it moved, which reads as a rigging mistake rather than a bug.

## A cage is a regular grid at rest **[proposed]**

A cage declares a resolution — rows and columns — and an extent in its own node space. Its rest
points are **regular by construction**, evenly spaced across that extent and **centred on the
node's origin**, so that mirroring a cage across either axis maps its points onto each other;
the node's own transform positions, rotates and scales it.

Each point beneath takes **bilinear coordinates** in the cell of the *rest* grid it falls in,
and is reconstructed from the same cell of the *deformed* grid. Finding the cell is a division
rather than a search.

**Outside the cage, the cell index is clamped and the coordinates are not.** A point beyond the
grid uses the nearest edge cell with coordinates outside the unit range, which is linear
extrapolation: continuous across the boundary, no special case, and no tearing.

**The rest grid cannot be pre-shaped to hug curved art.** A rigger who wants a cage to follow a
tail uses more cells, rotates the cage, or uses a chain. The exchange is O(1) point location and
a stored form nothing derived has to agree with.

**A cage binding carries rows and columns, not a point count.** A resolution change that
preserves the product — three by four to four by three — leaves a count-derived staleness rule
silent while every offset re-attaches to a different point. Shape, not count, is what a cage
binding's validity is judged against.

**Changing a cage's resolution in Studio resamples the authored offsets onto the new grid**, and
the result names the cage and says it resampled. The offsets are a field over a regular grid
sampled **bilinearly**, the same interpolation the cage itself uses, so the new points sample it;
this is the *remap where a remap is defined* half of
[puppet.md](puppet.md#adding-artwork-when-the-art-and-the-rig-disagree-proposed)'s rule rather
than an exception to it. Resampling is lossy and is not silent.

**Resampling and staleness answer different events, and only one of them is an edit.** Studio
changing a resolution resamples and produces no stale binding, because the operation has both
the old grid and the new one in hand. A binding whose stored grid disagrees with its cage
*in a file* — written by a tool that is not ours, or by a build that reshaped one without the
other — has no such pair to interpolate between and is **stale**, as any binding whose subject
moved under it. The first is a remap; the second is a disagreement nobody witnessed.

### Why not expose the vertices of every mesh beneath instead **[decided]**

Considered and rejected: a container exposing the union of its descendants' vertices as one
editable set, with a binding storing an offset per vertex of that union.

- It makes the node a **bulk-edit tool**. The smooth field brushed across several parts is baked
  into per-vertex offsets the moment the stroke ends, and *bend this a little more* means
  re-brushing. This is the behaviour
  [puppet.md](puppet.md#a-deformer-is-a-permanent-structure-not-a-bulk-edit-tool-decided)
  already rejected for the chain deformer, for the same reason.
- Offsets would be indexed by **position in a concatenation derived from the tree**, so
  reordering two children silently re-permutes every offset onto the wrong vertex.
  [I3](../invariants.md) is pointed at exactly this.
- **A part meshed as a four-vertex quad cannot bend**, only shear. A cage carries it however
  coarsely it is meshed, which matters for an audience that cuts art into simple repeated shapes.

## A chain deformer is parameterised by arc length **[proposed]**

A chain is an ordered sequence of **joints**, each carrying an identifier and a rest position.
Together they are the chain's rest polyline. **Joint order is the polyline and is therefore
never sorted by identifier** — it is an exception to the canonical ordering every other stored
collection takes, and the format states it as one.

Each point beneath the chain is projected onto that polyline at install, giving its position
along the chain in rest arc length. **The two joints bracketing that position contribute, and
no others**, blended by the **cubic** smoothstep `3t² − 2t³` of the within-link parameter — the
family has quintic members too and they differ everywhere between the ends, so naming one is the
difference between a criterion with a hand-derived expectation and a criterion that only says
the implementation was implemented. Bounded at two
contributions per point whatever the chain's length, and smooth across a joint because
smoothstep's derivative vanishes at both ends of a link. Past either end the blend is
clamped: fully the first joint before the start, fully the last after the end, so a strand's
root stays pinned and its tip swings rigidly.

**Influence varies along the chain and not across it.** Perpendicular distance from the centre
line does not enter. Letting it do so makes the edges of a strip lag behind its middle, and the
strand reads as rubber rather than as hair.

**A chain influences everything beneath it, with no threshold.** There is no thickness or radius
to tune. A rigger wanting partial influence splits the part, which is already this project's
answer elsewhere, and it beats a knob whose effect nobody can predict.

**Blending happens between adjacent joints only, which is why a chain beats baked offsets.** The
shortening linear blending produces scales with the angle *between the joints being blended*,
not with the chain's total bend. Five joints through ninety degrees differ by eighteen degrees
each; the same bend stored as interpolated vertex offsets shortens the strand by thirteen per
cent at mid-swing and collapses it entirely at a half-turn.

## A parameter drives one joint's angle, and optionally its length **[decided]**

**A binding targets one joint**, not a whole chain, and names it by identifier. Per-joint values
inside a chain-wide binding would be indexed positionally, which is the objection this document
raises against the union model above; one binding per joint makes the target a reference, and
the bindings on a chain compose under the existing ascending-binding-identifier rule.

The span between adjacent joints is a **link**. A joint's **length** is the rest length of the
link that leaves it, so the last joint has none.

- **An angle is relative to the previous link**, not absolute in the puppet. A chain is posed by
  walking it from its first joint, so each angle is a bend at that joint and a straight chain is
  all zeros whatever direction it points.
- **Length is drivable, and not driven is the default state.** There is no stored flag:
  *drivable* means a length binding exists, so the state has exactly one stored form. **The last
  joint has no link leaving it**, so a length binding on it scales nothing and is invalid rather
  than inert — a third-party writer will produce one, and accepting it silently would make a
  file mean less than it appears to.
- **Angles sum and length scales multiply**, matching
  [evaluation.md](../evaluation.md#4-composition-is-additive-and-the-order-of-every-sum-is-fixed-proposed).
  A contribution that changes nothing is `0` for an angle and `1` for a length, for the reason
  that section already gives about scale.
- **A length is a scale on the rest length**, not an absolute, so it composes and mirrors like
  every other scale. It is finite and strictly positive — a negative scale reverses a link,
  which nothing wants and which the symmetry rules would have to answer for.
- **The composed scale is clamped after composition.** Scales multiply, so many bindings on one
  joint can reach zero or overflow; the stage-2 clamp guards a parameter and not this. **The
  bounds are `[open]`** and must leave headroom above zero — the stored rule, *finite and
  strictly positive*, cannot serve as the clamp, because a product approaching zero collapses a
  link without ever being invalid. What settles it is a figure chosen against a real rig.
- **Driving a joint by coordinates is out of scope.** It is a presentation of angle and length as
  axis offsets, wanted later as a convenience, and it changes nothing stored.

**Tracking data reaches a joint at no cost.** A channel mapping feeds a parameter and a parameter
drives the joint, so nothing new is needed and [vocabulary.md](../vocabulary.md)'s rule that a
channel binds only to a parameter is untouched. **A physics node drives a chain the same way**,
by driving the parameter it already may.

**Inserting or deleting a joint keeps its neighbours' length bindings and reports them.** The
bindings stay valid — they reference a joint by identifier and still mean *scale this link* —
but the link they scale has changed, and the operation's result names each joint whose rest
length moved. Marking them stale instead would mean storing the rest length each binding was
authored against, which is derived data written into the file, and a kind of staleness with no
count mismatch to derive it from.

## Influence is derived and never stored **[decided]**

Neither kind stores per-point weights. A cage's bilinear coordinates and a chain's arc-length
positions are derived from **rest geometry** at install.

- **Nothing to paint.** The intended use is a long thin mesh needing smooth bending, which is
  tedious to author by hand and is the reason the tool exists.
- **Nothing to go stale.** Edit a part's mesh and its influence re-derives; no stored weight can
  disagree with the geometry it applies to.
- **Nothing to carry in the file.** A deformer's stored size and its undo-step size do not grow
  with the points beneath it.

**The cost, stated:** a deformation is no longer *kept exactly as authored* in the way stored
offsets are. Editing a mesh beneath a deformer changes how it bends. That is the opposite trade
from a stale binding and it is deliberate — but it is **not silent**: the operation's result
names the deformers whose influence re-derived and the parts affected, as
[authoring.md](authoring.md) already requires of an operation that changes something the rigger
did not point at.

**Re-derivation is triggered by rest geometry and by nothing else.** A mesh vertex moving, a
cage's extent or resolution changing, a joint's rest position moving, and a part being reparented
into or out of a deformer each invalidate what was derived. Posing, scrubbing a parameter and
brushing deformation offsets do not, and a single rest-vertex drag re-derives that point rather
than its subtree.

**Whether a stored per-vertex override is ever added is `[open]`**, and nothing may assume it.
If one arrives it is additive: an absent override means the derived value.

## Nesting composes displacements taken from rest coordinates **[proposed]**

Deformers nest, and a point beneath more than one is moved by each. **The contributions are
summed outermost-last**, matching the order [evaluation.md](../evaluation.md) accumulates in —
stated because summation is not associative, so three enclosing deformers differ in their last
bits by grouping, and this project fixes every sum's order by data rather than by iteration.
**Each deformer contributes a displacement computed from the point's rest coordinates, and the
displacements sum.**

The alternative is to re-derive the point's cell or arc-length position from its already-deformed
position each frame, which is a search in the frame loop and a per-frame cost that grows with
nesting. It is also less predictable: a deformer's effect would depend on what deformers inside
it had done, which a rigger cannot see — the argument
[evaluation.md](../evaluation.md#4-composition-is-additive-and-the-order-of-every-sum-is-fixed-proposed)
already makes for refusing matrix composition at stage 4.

**The cost, stated:** an outer deformer does not follow art an inner one has moved far across
it. Where the outer deformation varies little over the distance the inner one moves things — a
cage over a head, a chain swinging a strand within it — the two agree.

**What would reopen this** is concrete rather than a matter of taste: a rigger with a large inner
deformation crossing a strongly varying outer one, finding the result visibly wrong in a way
relocation would have got right. Nothing in the format depends on the answer.

**Chains may nest, and a point beneath more than one takes a contribution from each** — which
is not the thing [puppet.md](puppet.md#no-general-skeleton-decided) forbade, for the reason the
next section gives. Every contribution is rest-derived and summed, as for any enclosing
deformer. A chain for a head
of hair with a chain per strand inside it is the case this is for.

### Why that is still not a skeleton **[decided]**

The negative this model inherits was *no vertex is ever influenced by more than one chain at a
time*, and it does not survive summed displacements — a point beneath nested chains is
influenced by both, at once, by construction. **Stated as a count of chains, the claim was
always a proxy for the thing actually being refused.** Restated as what it means:

> **No point's influence is blended across the joints of more than one chain.** Each chain
> blends exactly two of its own joints. Where chains nest, their displacements **sum**, which is
> deformer stacking and not skinning.

What makes a skeleton a skeleton is a **weight partition** — one vertex's motion divided among
many bones by per-vertex weights that someone painted and nobody can see. That is what costs the
authoring work this project declined, and none of it is here: influence is derived, it is never
painted, and no point is ever weighted between two chains. Two nested deformers summing is the
same arithmetic as two bindings on one node, which this project has always done.

**What it costs:** the negative is no longer mechanically checkable the way a containment rule
would be. Nesting chains *can* build something shaped like a bone tree, and `CHAIN-4` is read at
review by a person who has to judge it. The alternative — refusing a chain anywhere above
another — would have made it a script, at the price of a bespoke ancestor rule the per-kind
containment table cannot express, and of the nested-strand case above. Settled 2026-11-29.

This supersedes [puppet.md](puppet.md#no-general-skeleton-decided)'s negative. There is still no
bone tree in the sense that matters, no painted weights, and no weight partition. The chain
deformer remains the only bone-like primitive.

## Work is bounded before any of it runs **[proposed]**

Install-time derivation is the model's new cost, and its **time** is something no memory limit
sees: deriving once means keeping the result, so what it holds is bounded by a limit of its own,
but no byte figure bounds how long it takes to produce. A file inside every other limit can nest
deformers to the tree-depth cap with every vertex beneath all of them, and the projection work is
the sum over deformers of the points beneath each. A load that never finishes is neither a load
that failed nor one that succeeded, so [I4](../invariants.md) does not bite either.

- **The install cost is a closed-form function of stored counts**, computed from those counts
  with no projection run, and a file exceeding the declared bound is refused as a clean load
  rejection before any derivation begins.
- **Per-frame work is `O(points beneath + a deformer's own control points + joints)`**, with each
  term counted separately. A cage evaluates its own grid points as well as the points beneath it,
  so a fine cage over a small mesh is mostly grid cost.
- **Cumulative joint transforms are computed once per chain per frame**, never per point.
- **Per frame, influence derivations are zero** from the first presented frame — across posing,
  scrubbing and offset editing — and so are heap allocations. Every scratch buffer a nested
  evaluation needs is sized at install.
- **Joint references resolve to handles at install**, like every other reference
  ([I3](../invariants.md)).

**Load limits.** A cage's rows, its columns, and their **product** are each declared limits, the
product with its own check because two checked factors do not bound a multiplication. So are the
puppet-wide total of cage grid points, joints per chain, deformer nesting depth, the install work
and the bytes the derivation keeps. An aggregate over the puppet of stored deformer binding
values is owed, on a memory basis rather than as a multiple of a workload, because per-item
limits multiply; no `LimitKind` carries it yet. Each limit's quantity, basis and reason are in
[format.md](../format.md#load-limits-proposed) and its figure is in `limits.rs`. **The workload
dimension table gains rows** for deformer count, nesting depth, cage resolution and joints per
chain; a budget measured against a workload with no deformers is the failure that table has
already recorded once.

**Whether a puppet may exceed a deformation-work budget, and whether exceeding it degrades,
warns or refuses, is `[open]`** — it is the same question
[platform.md](platform.md) already carries about behaviour over budget, sharpened by the fact
that a downloaded puppet can be slow without being large. The limits above are declared and
refuse hostile files whatever the answer; what the answer decides is what a puppet that is merely
heavy does.

## Nothing degenerate and nothing non-finite reaches geometry **[proposed]**

Derivation divides by a cell size and by a link length, so rest geometry that makes either
zero is a load-time hazard rather than a rendering one. Each of the following is refused at
validation by a named rule, with its own rejected fixture: a cage with fewer than two rows or
columns, or a non-finite or non-positive extent on either axis; a chain with fewer than two
joints, with two adjacent joints coincident at rest, or with a non-finite joint position; a stored length
scale that is not finite and positive; a non-finite stored angle.

A cage or chain node whose transform is not invertible is **inert**: it contributes nothing rather
than producing an undefined map. A singular linear part projects every displacement onto a line,
and a map that collapses a plane to a line is not a deformation.

**The rule does not hold because derivation needs it.** A point is located by composing **down**
from the deformer, so a singular deformer reaches no divisor at install; the rule holds because
a map that collapses a plane to a line is not a deformation. **Inertness is measured on the
*accumulated* map**, at evaluation precision, so an authored singular scale, a scale driven to
zero, and a singular **ancestor** all count.

[evaluation.md](../evaluation.md)'s rules on what may reach geometry carry rows for
this stage: a deformer whose composed output is non-finite contributes the identity and its
content draws undeformed; a point whose deformed position overflows falls back as a vertex
already does; a descendant origin passed through an overflowing deformer loses that deformer's
contribution and keeps the pose as the pass has it. [I2](../invariants.md) is the cliff and each
fallback is finite by construction.

## Deleting, dissolving, and what a deformer takes with it **[decided]**

**Delete takes the subtree**, as every container does, behind the confirmed cascade whose report
names every part, binding and track it removes. **Dissolve is a separate operation** that removes
the deformer and its bindings and reparents its children, naming the bindings it discards.
Without dissolve, removing an unwanted cage is a way to delete a head of hair; without delete, one
node kind stops behaving like every other container.

Deleting a **joint** removes the bindings that target it, names them, and leaves the chain and
the art beneath it standing. A chain cannot be reduced below the minimum joint count by an edit —
that is refused at the edit rather than discovered at save.

## Replacement art and a cage above it **[decided]**

A part's mesh scales into the new coordinate space as the existing rule defines. **The cage does
not move**, and the result names every deformer with a point beneath it that now falls outside
its extent — which is what *no longer covers its content* means, since a cage extrapolates rather
than clipping and so has no visible boundary to judge by eye. A cage
usually covers more than the part that was replaced, so scaling it with one child would move
every other child's deformation.

## A deformer kind this build does not recognise **[decided]**

A puppet declaring a later version may carry a deformer kind this build has never heard of. **Its
subtree draws at rest, undeformed by that kind**, the warning on open names the kind and what
sits beneath it, and the unrecognised data round-trips untouched. On a stream, hair that is
present but stiff beats hair that is missing.

**The entry is transparent to parentage**: a recognised deformer above it still acts on the
subtree beneath it, and an unreadable kind must not take art out of the deformer enclosing it.
[evaluation.md](../evaluation.md#56-tree-transform-and-deformer-evaluation-proposed) states the
rule and `UNK-1` asserts it.

The same shape applies to a binding kind: an unrecognised one **contributes nothing**, with no
default and no guess. **An unrecognised node kind may contain any kind** — the stated answer
rather than one inherited from a default nobody chose. Refusing its children would make the
subtree unloadable and contradict *draws at rest* above, which is the whole point of the rule.

## The format breaks cleanly **[decided]**

No puppet exists outside this repository's generated fixtures in the shape this model replaces,
so there is no migration. The format version bumps, a file in a superseded shape is **refused by
name** with a committed fixture asserting that outcome, and no migration code is written. The
refusal says which version wrote the file and which this build understands, and nothing opens
partially ([I4](../invariants.md)).

This is permitted because the compatibility promise has not become hard —
[puppet.md](puppet.md) leaves that to a signal from the owner, and this is not it.

## Authoring: the operations that produce a deformation **[proposed]**

### Creating a deformer

Wrapping a selection in a cage, and placing a chain's joints, is **one operation and one undo
step** each. Every default it picks — a cage's extent and resolution, a chain's joint spacing —
is named in the result as a default, and the placement is inspectable before it commits.

### Moving vertices

A rigger moves a single vertex, or a selection, directly. Picking one on a dense mesh uses a
fixed minimum tolerance with the nearest winning, so no operation depends on precision.

### One brush, with a radius and a falloff

Not two tools. *Pencil* and *brush* are one operation with a different **falloff** — a box kernel
and a smooth one — and writing them as two tools is how a third falloff becomes a third code
path.

- **The radius is screen-space; the offsets it produces are mesh-space.** Otherwise the brush
  changes size as the rigger zooms.
- **Radius, falloff and strength are named controls that expose their value as text and can each
  be set without dragging.** A canvas gesture is an accelerator, never the only route. Nothing
  depends on pressure, tilt or hover.
- **A brush never reaches a mesh the rigger did not select.** Per-sample work is bounded by the
  selected meshes' vertices.

### Relax

A third behaviour rather than a fourth falloff: it averages a vertex toward its neighbours rather
than displacing it, and it is what a rigger reaches for after a stroke has made a mesh ugly. It
relaxes toward the **active keypoint's** positions — relaxing toward the rest pose would undo the
rigger's work rather than tidy it. Whether it also exists as a command over a whole selection is
`[open]`.

### A stroke is atomic

One undo step, however many input samples it contains, retaining each touched vertex's prior
offset once rather than once per sample. Pointer release anywhere ends it, including outside the
window. **Escape, focus loss or capture loss cancels it**, restoring the prior state exactly —
both the stroked mesh and its mirror — and adding nothing to the undo stack.

### Symmetry

A symmetric stroke finds its partner by **computed reflection across the mirror axis at stroke
time**. A stored correspondence is ruled out by the existing mirror rules, and reflection needs
nothing stored. The result names the axis used and lists everything that had no partner —
on-axis vertices, unmatched vertices, unresolved parts. Nothing is silently skipped. A mirrored
chain negates a joint's angle on a bilateral axis and leaves its length scale alone; a mirrored
cage mirrored across the left–right axis reverses its column order, and one mirrored across the
top–bottom axis reverses its row order; because a cage's rest points are centred on its origin,
either reversal maps points onto points.

### What is being edited is never ambiguous

[authoring.md](authoring.md#the-person-can-always-tell-what-an-edit-will-do-proposed) governs,
and this document settles the case it names.

**Editing a deformation while the parameter sits between keypoints is refused**, and the refusal
names the keypoints on either side and offers one action to move to the nearer or to add a
keypoint at the current position. An edit that lands somewhere the rigger did not choose is the
trap; snapping would move the puppet under their hand mid-gesture, and adding a keypoint silently
leaves a parameter carrying keypoints nobody meant.

Every stroke, relax, move and symmetric stroke returns a structured result naming the node, the
parameter, and the keypoint or the rest pose it wrote. **Which of a deformer's own data is being
edited follows from its kind** — a cage's grid points, a chain's joints, a mesh's vertices — and
a deformer selected for editing shows the points it owns rather than the geometry beneath it.

**An operation unavailable on a kind or in a mode says why.** Every pairing of operation, node
kind and mode is either available or carries a stated reason, so a new operation or a new kind
cannot arrive with a blank.

### Pointer and keyboard

A cage's grid points and a chain's joints are **pointer-only and not individually registered**,
inheriting the existing exemption for dragging gizmos: a cage's points run to hundreds, and
[authoring.md](authoring.md#mouse-and-keyboard-are-the-whole-interaction-model-decided) requires
every operation to be convenient with a mouse and a keyboard rather than without a pointer.

**Every hit-test kind a canvas can return is nonetheless classified** — registered,
keyboard-walked, or exempt — in one list, so a kind added later cannot silently inherit the
exemption. Brush controls are chrome and are not covered by it.

## What is deliberately not here

- **A general skeleton**, per above.
- **Weight painting.** `[open]` only as the per-vertex override noted above.
- **Composition modes.** `[open]` in [puppet.md](puppet.md), deferred until there is evidence.
- **Driving a joint by coordinates.**
- **A cage whose rest shape is authored.**
- **Keyboard editing of deformer points.**

## Open

| Question | Why it is open |
|---|---|
| Whether a puppet may exceed a deformation-work budget, and what happens if it does | The same question [platform.md](platform.md) carries about behaviour over budget. Nothing waits on it: the deformer limits are declared |
| A cage's default resolution | Wants a real rig to choose against |
| The set of falloff curves offered | Wants evidence from use; one box and one smooth is the floor |
| Whether a stored per-vertex influence override is added | Additive if it arrives |
| Whether relax also exists as a command over a selection | Adds scope; no evidence yet that the brush form is insufficient |
| Whether the local diagnostics report carries a content-free deformation summary | It is the only route by which a bug report could inform the open questions above, and the report is content-free by rule today. A privacy call, not an engineering one |
