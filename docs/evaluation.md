# Evaluating a puppet

In what order a puppet is evaluated, and what composes with what. This is the contract Studio's
viewport and Live's output both honour, and the reason a rig that looks right while being
authored looks right while being performed.

[requirements/puppet.md](requirements/puppet.md#composition-is-deterministic-now-and-configurable-later-proposed)
commits to the order being specified rather than emergent. This document is that specification.

## The order **[proposed]**

One pass per frame, each stage reading only what the stages above it produced. **The pass never
iterates.** Its one backward read is backward in *time* rather than within the pass: a physics
node reads the previous frame's transform, which stage 2 describes.

| | Stage | Produces |
|---|---|---|
| 1 | **Input** | A value for every channel a source is sending |
| 2 | **Driving** | One value for every parameter: the base driver's, every playing track's contribution added, then clamped |
| 3 | **Binding evaluation** | For each binding, its interpolated contribution |
| 4 | **Composition** | One accumulated transform and one accumulated deformation per node |
| 5 | **Tree transform** | Each node's final transform, accumulated from its ancestors. A physics node's own simulated displacement is part of it |
| 6 | **Deformer evaluation** | Cages and chain deformers applied to the geometry beneath them |
| 7 | **Render** | The frame |

The same pass runs in Studio and in Live. Studio differs only in what drives stage 2 — a rigger
dragging a parameter rather than a tracker — and in drawing gizmos **outside** the render
surface, never into it ([I2](invariants.md)).

**Every stage evaluates in 32-bit floating point**, which is the precision
[format.md](format.md#validation-proposed)'s finiteness rule is already judged at and the one
the renderer consumes. Stated here because it was load-bearing before it was written down:
`VAL-18` judges finiteness *at the precision the runtime evaluates in* and no document said what
that was, and two acceptance fixtures assert nothing at all under a wider one — `1e8 + 1.0`
rounds back to `1e8` in `f32` and does not in `f64`, and `3e38 + 3e38` overflows in `f32` and
does not. **A build evaluating in `f64` would satisfy `DET-4` and `ADD-4` vacuously** and fail
`CLAMP-3` outright. Settled 2026-11-29.

## 1. Input **[proposed]**

A channel value passes through four steps, in this order, and the order is the whole content of
this stage:

| | Step | |
|---|---|---|
| 1 | **Finite check** | Reject anything that is not a finite number, as it arrives |
| 2 | **Normalisation** | The source's own calibration, from Live's configuration, onto the channel's specified range |
| 3 | **Response curve** | The mapping's authored shaping, from the normalised channel onto one axis of the parameter |
| 4 | **Clamp** | To the parameter's range |

**The stage runs per axis.** A channel mapping carries a channel and a response curve **per
axis** of the parameter it feeds ([format.md](format.md#a-channel-mapping-proposed)), so a
two-dimensional parameter takes one value on each axis from the one mapping *at most one base
driver per parameter* permits it. An axis whose own channel is sending nothing is left at its
neutral coordinate while its neighbour is driven, which is the per-axis reading of *a parameter
whose base driver has no data rests at its neutral keypoint* below — and the reading everything
else here already takes, since the clamp, the clamp report and the non-finite rest are all per
axis.

**The first and last positions are the load-bearing ones.** The finite check is first because
a NaN entering normalisation propagates through everything after it and arrives as geometry.
The clamp is last because normalisation and the curve are both transformations that can leave
the range — so clamping earlier would protect raw input and nothing else. Between them, a
source cannot deform a puppet past its authored extremes however it is calibrated or shaped,
and a NaN never reaches the renderer.

**A response curve is linear between its stored points**, as a parameter's keypoints are.
Settled 2026-11-29: nothing stated it, and the format defines no other mode between stored
points anywhere else either. Another mode here would be a format addition, exactly as it is for
keypoints.

**Outside its stored domain a curve holds its first and last value**, which is the rule a track
already takes before its first keyframe and after its last. Settled 2026-11-29 with the shape
rules in [format.md](format.md#a-channel-mapping-proposed) — the points ascend strictly by
input, and a curve too short to span a domain is refused — so a curve always has a first and a
last value to hold, and they are distinct. **Because** extrapolating the end segment puts the puppet at a pose the rigger never
authored, at exactly the moment an uncalibrated source is sending past the channel's specified
range; and the clamp that follows would hide the overshoot at whichever end the range happens
to bound, making the error visible on one side of the face and not the other. A curve stored
over part of the channel is an authored statement that the rest of it changes nothing.

Every step happens **before stage 2 and therefore before any binding sees anything**, once, rather
than defensively at each later stage. Steps 2 and 3 are defined in
[performing.md](requirements/performing.md#normalisation-is-the-recipients-shaping-is-the-riggers-proposed);
what belongs here is only that they sit in this order.

Latest value wins. The queue never grows — a source sending faster than the frame rate has its
intermediate values discarded, not buffered.

## 2. Driving: one base driver, tracks added, one clamp **[proposed]**

**Every parameter has at most one base driver, declared in the puppet.** It is a channel
mapping, a physics output, or nothing — and nothing means the parameter rests at its neutral
keypoint. Two base drivers on one parameter is a validation failure, not a precedence question.
A parameter whose base driver has no data rests at its neutral keypoint as well, which is not
what a channel value of zero maps to: a response curve need not be centred on zero.

**Because** a precedence rule would resolve the conflict by silently discarding the loser,
turning a reportable authoring error into a behaviour nobody can see in the file. Determinism
here is by construction rather than by tie-break. [decisions.md](decisions.md) carries the
alternative and why it lost.

**The rule constrains parameters, not nodes.** Several bindings already sum on one node, node
transforms are not clamped, and nothing here limits how many contributions a node receives. A
parameter has one base driver and a clamp; a node has neither. This is stated because it is
the question people go and check.

### A track adds to its parameter **[proposed]**

**Every playing track adds its contribution to the parameter it drives.** There is no replacing
mode and no precedence between tracks: contributions sum, so no track is ever discarded. A
track is not a base driver and never was — a parameter may carry one alongside any number of
tracks across the animations playing.

**A keyframe holds a pose, and a track's contribution is the curve's value less the parameter's
neutral keypoint.** Keyframes are stored absolute, as keypoints are, so a track resting at the
neutral pose contributes a true zero and changes nothing, and a lone track on a parameter with
no base driver evaluates to the authored value **to within one rounding**.

It is deliberately *not* required to be bit-identical to the authored value. The contribution
is `value − neutral` and the base rests at `neutral`, so the result is
`neutral + (value − neutral)` — and in floating point those two roundings do not generally
cancel. Demanding exactness would mean special-casing a lone track, which is machinery for a
guarantee nothing needs. A track at neutral contributing exactly zero is the claim that does
have to hold, and it does, because the subtraction is exact when the operands are equal.

**A track's blend factor scales its contribution and never moves the curve.** Before its first
keyframe a track contributes that keyframe's value, which is a fact about the curve; the factor
applies to what the curve yields, after it. The factor is keyed to **the moment a track enters or
leaves the sum** and never to the playhead, so **a loop does not re-blend** — a wrap does not
re-enter the sum. **Absent is zero**: a track that declares no blend enters and leaves at full
strength, and nothing blends in unless asked. This is what lets an author keep every transition
into and out of a fallback behaviour continuous
([performing.md](requirements/performing.md#what-the-puppet-does-when-its-source-drops-is-a-scene-setting-decided)),
and **each half of that is a field of its own** — the entering duration and the leaving duration
are separate numbers on a track, stated in
[performing.md](requirements/performing.md#an-animation-is-started-by-a-trigger-and-triggers-are-puppet-data-proposed)
and carried by [format.md](format.md#how-an-animation-ends-proposed). One number cannot serve
both: a track released at the end of a long fade-in would ramp down over the duration it ramped
up with, which is an authoring constraint nobody asked for.

**Both ramps are the cubic smoothstep `3t² − 2t³`** of the elapsed fraction — rising at the
entering end, falling at the leaving end. **This is a decision and not a reading**: what the
requirement asks for is a transition with no step, and linear satisfies that. Linear kinks
twice, though, once where the ramp starts and once where it completes, and a kink in a pose's
path is a visible change of speed at exactly the moment a rigger asked for a graceful one.
Smoothstep's derivative vanishes at both ends, so a track leaves its curve at the speed the
curve had and arrives at nothing with none. The two ends share the function so that a track
which fades in and later releases does not change character between them.

It is the same function a [chain deformer](requirements/deformation.md) uses to blend a point
across the two joints bracketing it, **and that is a coincidence of shape rather than a rule
carried over**: one blends influence across space, this blends a contribution across time, and
nothing about either implies the other. What does carry is the reason — the derivative
vanishing at each end — which is wanted in both places.

**This is the price: an animation can push a parameter but never force it to a value.** *Head
roll exactly centred regardless of tracking* is inexpressible, because it would mean subtracting
a value the animation does not know. A replacing mode can be added later as a format addition
where absent means additive ([format.md](format.md#what-the-format-does-not-define-yet-proposed)).

**Because** override made the ordinary case unrepresentable. A breathing or idle animation
layered underneath live tracking is bread-and-butter vtubing, and under override a
permanently-playing idle blocks tracking entirely. The fallback override was designed for — a
source drops and an idle plays — is served as well by addition, once a lost source rests its
parameters at neutral. It also removes a precedence rule the project had already refused for
base drivers: *later-started wins* silently discarded the loser exactly as that rule would
have. [decisions.md](decisions.md) carries the supersession.

**Composition happens at the node wherever it can.** Layering a distinct motion — a saccade over
tracked pupil movement, a flinch over a tracked head pose — is better authored as a second
parameter bound to the same node than as a second track on one parameter, because nodes sum
unclamped and parameters clamp. Additive tracks exist for several animations layering on one
parameter, where the alternative is a parallel binding set per layer kept in sync by hand.

### The order of the sum is fixed by data **[proposed]**

**Float addition is commutative but not associative**, so three contributions give different
results depending on grouping, and three on one parameter is ordinary. The order is: the base
driver, then tracks by animation identifier, then by track identifier. It never depends on which
animation started first, on arrival order, or on how a collection happens to iterate. Without a
fixed order, two builds — or one build on two days — disagree in the last bits, which breaks the
bit-exact claim in [requirements/puppet.md](requirements/puppet.md#composition-is-deterministic-now-and-configurable-later-proposed).

### The clamp is the last step, and its result is always finite **[proposed]**

**The sum of every contribution is clamped to the range the parameter's axes declare.** A
track's own keyframe values sit inside that range; their sum with a base driver and with other
tracks need not. The clamp comes after the whole sum — clamping each contribution as it is added
gives a different answer — and the clamp at the end of [input](#1-input-proposed) is not this
one: that bounds a mapped channel, this bounds the total.

**A non-finite sum rests the parameter at its neutral keypoint**, not at a range edge. Every
contribution is finite and inside range, but a range may reach the float limit, so a sum can
overflow to infinity. **Summed strictly in the order above, an infinity is the only non-finite
value a conforming build can reach**: once a partial sum has overflowed, no finite contribution
cancels it. `inf - inf` is NaN, and reaching it needs a build that **regroups** the sum, so that
two contributions overflow separately, to opposite signs, before they meet. `CLAMP-3` is the
catch for such a build, not a case a correct one visits. A NaN passes straight through the
obvious clamp — Rust's `f32::clamp` propagates it — and would reach geometry, which
[I2](invariants.md) forbids on every failure path. An edge is a value somebody might have meant; neutral is the
one value every parameter declares as rest.

**The clamp is derived and never stored.** **Reporting it is edge-triggered and coalesced** —
once when a parameter starts clamping, once when it stops, never per frame, because a per-frame
report allocates in the frame loop and floods a log that is meant to stay bounded. A report
carries the parameter's identifier and never its name, because a name is puppet content.

### A track's value at a time **[proposed]**

Per-frame cost is one curve evaluation **per playing track**, not per keyframe. Keyframes are
storage plus the cost of finding the active one, by a cursor or a binary search and never a
scan.

**Before its first keyframe a track contributes that keyframe's value, and after its last it
contributes that one** — subject to the track's end behaviour, which decides what happens after
the end rather than before the beginning. Settled 2026-11-29 because `LONG-2` asks for the
before-the-start case by name and nothing stated it. Contributing nothing instead would put a
step at the first keyframe, which is a visible pop at the one moment a rigger is least
expecting one.

**A Bézier segment is cubic in time as well as in value**, so evaluating at a time means solving
for the curve parameter. The iteration count is **fixed**, never convergence-based, because the
bit-exact claim would otherwise depend on the arithmetic. **A fixed count is not enough**: a
Newton step divides by a derivative that can be zero. The requirement is a finite result inside
the segment for every input, degenerate control points included — bisection, or Newton with a
bisection fallback. The reader has already checked that control times lie inside the segment,
endpoints included, and
that control values are finite ([format.md](format.md#validation-proposed)), which is what keeps
the curve a function of time.

### Physics reads backwards, once **[proposed]**

Physics reads the previous frame's **anchor** — its ancestors' accumulated transform **as stage 5
produced it**, composed with the node's own *undisplaced* composed transform — which is what
makes hair follow a head turn. That is the one backward read, it is a frame
old deliberately, and it is why the pass never iterates. **The anchor is not the node's own
accumulated transform**: that carries the node's own displacement, so reading it would be
self-referential and the simulation would feed on its output and run away.
[vocabulary.md](vocabulary.md) names the anchor; this section owns the full rule.

**`Undisplaced` means undisplaced by that node's own simulation, and nothing else.** Only the
self-reference just described justifies excluding anything. A **deformer's** displacement of the node's own origin is not the node's output, so reading it
cannot run away — and it **belongs in the anchor**: a physics node directly beneath a bent cage
whose anchor excluded it would hang straight off the bend while the art around it moved, which is
[`DEF-7`](requirements/deformation-acceptance.md)'s own wrong build one level down. The anchor is
the ancestors' accumulated transform **as stage 5 produced it**, composed with the node's own
composed transform **including any deformer displacement of its origin and excluding its own
physics displacement**.

**Stage 5's, and not stage 6's, and the difference is not cosmetic.** A parent has two accumulated
transforms in a frame: the one stage 5 built the node's own matrix from, and the one stage 6 left
after displacing the parent's origin. Composing with the second carries the parent's origin
displacement down **as well as** the node's own, so a physics node beneath another physics node
beneath one cage takes that cage's map **twice** — which is precisely what *It does not cascade*
forbids. The anchor is therefore assembled on both sides of stage 6: the ancestors' half before
it, the node's own origin displacement after. Recovering stage 5's value afterwards by
subtracting the displacement back out is not the same thing, because `(t + s) − s` is not `t`.

A physics node reads
no node by reference — the ancestors' transform is where the tree puts it, not something stored
— so physics adds no reference kind and leaves a deletion nothing to dangle.

**A physics node's simulation also displaces its own node's transform**, and that displacement
joins the componentwise sum at stage 4 like any other contribution. This is what makes a chain
work: a physics node may contain only physics, so a child pendulum hangs from a parent that
already swings. **A chain lags by one frame however long it is** — each node reads a previous
frame in which its parent's displacement had already been applied, so the delay does not
accumulate down the chain. On the first frame after a load or a replacement there is no previous
frame, and every physics node reads its rest transform.

### Physics cannot run away **[proposed]**

A simulation described by a file that strangers trade is a differential equation with
arbitrary coefficients, and the only honest assumption is that some of them diverge. Every bound
below is a **runtime constant, not puppet data** — a rigger never sets one and a file cannot
raise one.

| Bound | Rule |
|---|---|
| **Timestep** | Fixed, independent of the output rate. Determinism is claimed only under a fixed step ([requirements/puppet.md](requirements/puppet.md#composition-is-deterministic-now-and-configurable-later-proposed)) |
| **Catch-up** | The simulated time a single frame may consume is capped. The excess is discarded, never simulated |
| **Bob distance** | Clamped to a multiple of that node's `length` |
| **Bob velocity** | Clamped to a multiple of `length` per second |
| **Non-finite state** | That node resets to rest for the frame |
| **Parameter output** | Clamped to the driven parameter's declared axis range |

**Discarding time rather than simulating it is the bound that matters on stream.** A two-second
stall must not produce two seconds of catch-up motion: that is a visible lurch, and it is
unbounded work inside the frame loop, which [I5](invariants.md) exists to prevent. Hair that did
not move is the right failure.

**The feedback loop is bounded by construction rather than by a limit.** Physics is the one stage
that reads backwards, and the only path from a physics node back to its own anchor runs through a
parameter: physics drives one, a binding on an ancestor reads it, the ancestor moves, the anchor
moves. **A parameter is clamped to its declared axis range**, so the gain around that loop has a
ceiling the data model already carries and nothing additional has to enforce. A chain needs no
equivalent, because a child never influences its parent — a chain is a cascade, not a loop.

**What these bounds buy is the severity of a bad rig, not its absence.** A node whose constants
are unstable at the fixed step still buzzes against its clamp. It does not produce a non-finite
transform, it never reaches the render surface ([I2](invariants.md)), and it cannot cost
unbounded time. That is why the constants carry no upper bound in the file:
[format.md](format.md#what-the-simulation-drives-proposed) settled on none, the frontier being a
property of this fixed step and not of the file.

**The pattern this forces, named because it is what riggers will reach for.** Inertia on a
tracked value — a head turn that overshoots and settles — is not physics modulating the tracked
parameter, because that would be two drivers on one parameter. It is a physics node anchored
beneath a node the tracked parameter moves, driving a *second* parameter, with bindings
combining the two. The extra parameter is the cost of every parameter's value having exactly one
origin.

## 3. Binding evaluation **[proposed]**

A binding stores values at its parameter's keypoints. **A binding's n-th value belongs to its
parameter's n-th stored keypoint.** A keypoint carries an identifier and a binding's entries
name none, so positional correspondence is the only reading there is, and everything in this
stage rests on it. Evaluating a binding means finding the keypoints
bracketing the parameter's current value and interpolating — two on a one-dimensional axis, four
bilinearly on a two-dimensional one. **Outside a parameter's stored coordinates the behaviour
holds the first and last value**, the rule a track's keyframes and a response curve already
follow; nothing extrapolates. Linear is the only mode the format defines between
keypoints; another is a format addition and does not change anything in this document. That
is a different question from how a track interpolates between keyframes, which is per segment
and answered under [driving](#a-tracks-value-at-a-time-proposed).

**A two-dimensional parameter's keypoints lie on a grid, and the grid is derived rather than
declared.** Each axis's coordinate set is the distinct coordinates the stored keypoints carry on
that axis, and the grid is their cross product. Nothing in the file declares it, nothing
validates it, and *four bilinearly* is satisfiable only because of it — nothing else made four
keypoints exist around a value. Settled 2026-11-29. Both incumbents work this way:
[the deformation-model research](research/2026-11-26-deformation-models.md) has it from Live2D's
own documentation, and the corpus records inochi2d's keypoint count as the product of its axis
lengths.

**A grid position with no stored keypoint is legal.** A derived grid means an absence is an
absence rather than a violation, so **the format adds no completeness rule and the validator
refuses no sparse parameter** — an author is not made to record intersections that do nothing.
Bilinear always has four corners, and the interpolation is over four values rather than over
however many happen to be there.

**A stored position is used exactly as stored, and an unstored one is the separable extension of
the stored ones** — the value they imply if the two axes do not interact. Precisely: per
component, the least-squares fit of `f(u, v) = a(u) + b(v)` over that parameter's stored
positions. For the case riggers meet, a grid whose fourth corner nobody authored, that is
`f(1, 0) + f(0, 1) − f(0, 0)` — **a consequence of the fit on that grid, and not a second rule**.
The fit is over the whole parameter's stored positions, never over one cell's corners: the two
agree on every grid small enough to hold a single cell, and diverge wherever the stored data
interacts, so a build that completes each unstored position from its own cell is right on every
fixture that existed before `GRID-4` and wrong on a rig. **It is derived at install and never in
the frame loop**, like the grid itself.

**Because the alternative is visibly wrong on the case two-dimensional parameters exist for.** An
unstored corner contributing the identity gives `offsetX = u(1 − v)` on a `pupil_position` grid with the
corner unauthored, so the further the eye looks up the less it can look sideways and **the pupil
returns to dead centre at full diagonal**. An unauthored corner means *these two axes do not
interact*, which is both what a rigger means by not authoring it and what the arithmetic should
say.

**Scale is extended additively, like every other component**, because interpolation within a
binding is a weighted sum in every component including scale, and an extension of a weighted sum
is one too. A multiplicative reading is arguable and is **recorded rather than settled**, because
nothing in the corpus distinguishes them.

**What makes the two readings agree is narrower than it looks, and the corpus is built to it
deliberately.** Writing the scale at the three stored positions of a single cell `s00` at the
origin position, `s10` and `s01`, the additive fill is `s10 + s01 − s00` and the multiplicative
one is `s10·s01/s00`. Those are equal exactly when `(s10 − s00)(s01 − s00) = 0` — that is, when
the scale is **constant along one of the two edges leaving the origin position**. A scale of `1`
at the origin position alone does not do it. `rigged:sparse-grid-transform` holds its scale at
`1` along the swept edge and carries a real delta along the lifted one, which keeps the two
readings indistinguishable while still giving the fixture a scale to get wrong: with every
stored scale `1`, **the scale slot alone** could not tell a correct fill from one returning the
identity, because both would read `1`.

**The fit fills absences and never moves a stored position.** A least-squares fit does not in
general reproduce the points it was fitted to, so the evaluated grid is a mixture: stored values
wherever a keypoint exists, fitted ones only where none does. The alternative — evaluating the
fit everywhere — discards authored data and silently smooths away every interaction a rigger
put in. The consequence worth stating, because it is easy to read the other way: *the two axes
do not interact* is a claim about **the filled position**, not about the grid. Where the stored
data interacts, the evaluated surface interacts too.

**Holding outside a parameter's stored coordinates is a clamp on the coordinate**, per axis,
applied before evaluation — not a lookup of the last stored keypoint's value. On a grid the two
differ: the held coordinate pair may itself land on an unstored position, and what is held there
is that position's separable extension like any other. Clamping the coordinate is one rule for
both cases; holding a value needs the extension special-cased and gives the identity at a held
position nobody authored.

**Where nothing is stored there is nothing to extend from, and the contribution is the
identity**: `0` for translation, rotation and a deformation offset, and `1` for scale, which is
the contribution that changes nothing as
[stage 4](#4-composition-is-additive-and-the-order-of-every-sum-is-fixed-proposed) defines it.
A literal zero in the scale slot is not a non-contribution at all — an absent corner of weight
*w* would multiply the node's scale by `1 - w` and collapse it, the exact failure the argument
against summing scale names.

**Where the stored positions leave the fit underdetermined the minimum-norm one is taken —
minimum norm of the coefficient vector `(a, b)`**, not of the fitted values. The distinction is
invisible on a diagonal pair, where both give the plain mean, and matters on any larger
disconnected grid; and it is the coefficient reading that produces the symmetry this rule is
justified by. Two stored positions on a diagonal tie neither of the other corners to anything:
each has its row fitted from one of them and its column from the other, with nothing relating
the two halves. The minimum-norm fit is the one choice symmetric between the two axes, and it
puts both corners at the mean of what the two imply.

**The identity above is a definition, not a branch a frame reaches.** A grid is the cross product
of the coordinates its stored keypoints carry, so every row and every column holds at least one
stored position by construction and the fit never runs out of data. The clause says what the
contribution *would* be, which is what makes `1` rather than `0` the right value in the scale
slot; no evaluation arrives there.

**Dropping the unstored position and renormalising over the stored ones is the other wrong
answer**, and the more plausible one: it agrees with every other rule over a complete grid, which
is most of any corpus, and it divides by a weight that goes to zero exactly at the missing
position — so it is singular there rather than merely different.

**All of this is about contributions because a binding's values are contributions.** A
deformation binding's value is a per-vertex offset from the [rest pose](vocabulary.md); a
transform binding's is a delta on each component, which is what
[stage 4](#4-composition-is-additive-and-the-order-of-every-sum-is-fixed-proposed)
then combines. Absolute transforms could not be summed at all — two bindings each storing a 10°
rotation would give 20° — so composition forces this, and it is what makes an extension of the
stored values mean something rather than beg the question. A **keyframe** is the opposite
and [driving](#a-track-adds-to-its-parameter-proposed) says why: it stores a pose, and its
contribution is derived by subtracting the neutral keypoint.

## 4. Composition is additive, and the order of every sum is fixed **[proposed]**

Several bindings routinely touch one node — head roll, pitch and yaw at once is ordinary rigging
rather than an edge case. They combine by **summation, with two components carved out that
multiply** — a transform's scale, and an opacity:

- **Deformations** are per-vertex offsets from the [rest pose](vocabulary.md). Offsets add.
- **Transforms accumulate componentwise** — each of translation, rotation angle and scale on its
  own — and the matrix is built once, afterwards, from the accumulated components.
- **Translation and rotation sum; scale multiplies.** A contribution that changes nothing is
  therefore `0` for translation and rotation and `1` for scale. Settled 2026-11-29, against the
  alternative of summing all three: a scale that accumulates by addition has `0` for *no change*,
  so a rigger's accumulated `-1` collapses the node and `-2` mirrors it, and nobody authoring a
  rig thinks of scale that way. **The order argument does not distinguish them** — this section's
  reason for refusing matrix composition is order-dependence, and multiplying scalars per
  component is commutative and associative exactly as summing them is. What it costs is this
  carve-out and nothing else.
- **Opacity multiplies, and the node's stored opacity is one of the factors.** A contribution that
  changes nothing is therefore `1`, as it is for scale, and the carve-out is the same one for the
  same reason. Summing was considered and lost: with a sum, *no change* is `0` and an author
  fading a part out has to keyframe `-1`, which is not how anyone thinks about opacity, and two
  bindings each halving a part would cancel to nothing instead of quartering it.
- **Each factor is clamped to `[0, 1]` as it enters the product, and the product therefore cannot
  leave it.** Clamping the factors rather than the result is deliberate. A **stored** opacity and
  a **stored** keypoint are both refused outside the range by the validator, but a *completed*
  one is not bounded by them: an unstored grid position is the separable extension of the stored
  ones, so corners of `1`, `1` and `0` complete to `2` and corners of `0`, `0` and `1` complete
  to `−1`, from a file nothing should refuse. An overshoot is therefore an artefact of the
  extension and not an authored intent — and if it multiplied, a factor of `2` would cancel a
  `0.5` the rigger did author. Clamping last would let the artefact eat the intent.
- **A non-finite factor resolves to `1`**, of the two ends the one that keeps art on screen. The
  completion is finite arithmetic over values the validator has already bounded, so **no lawful
  file is known to reach this** — it is a guard at a stage boundary rather than a case a fixture
  can exhibit, and a criterion for it is an injection test permanently rather than one owing a
  fixture.

**Transforms are never composed by multiplying matrices at this stage.** Matrix multiplication
is order-dependent, so two bindings rotating one node would give a different result depending on
which was applied first, and the rigger's feedback loop — adjust, look, adjust again — would be
sitting on top of something they cannot see or predict. This is the one most likely to be
"fixed" by someone who knows graphics; [decisions.md](decisions.md) says why it is deliberate.

**What would reopen this.** Componentwise summation and matrix composition agree for small
angles and diverge as rotations grow. The signal is therefore concrete rather than a matter of
taste: a rigger composing large rotations on one node — a limb, not a head tilt — and finding
the result visibly wrong in a way matrix composition would have got right. That is evidence, and
it should reopen the choice rather than be worked around. Nothing in the format depends on the
answer, so the cost of changing it is the runtime and the rigs already authored, not the files.

**Summation is commutative but not associative, so the order is load-bearing today.** Two
contributions are order-free; three or more give different results by grouping, and three
bindings on one node is the ordinary case this section opened with. Every sum in the pass —
here and on a parameter ([the order of the sum](#the-order-of-the-sum-is-fixed-by-data-proposed)) —
is therefore taken in an order fixed by the data and never by how a collection iterates.

**The bindings on one node are summed in ascending binding identifier.** Every other sum in the
pass already keys off an identifier, nothing but the file decides it, and reordering the stored
collection cannot change the result — which is what [ID-3](requirements/puppet-acceptance.md)
already asserts about the file's collection order. A physics node's displacement joins after
the bindings, because it is the one contribution that is computed rather than stored and so has
no identifier of its own to sort by.

A second composition mode would make the order matter further, and
[requirements/puppet.md](requirements/puppet.md#composition-is-deterministic-now-and-configurable-later-proposed)
defers that rather than ruling it out.

## 5–6. Tree transform and deformer evaluation **[proposed]**

**Transforms accumulate from the root down by composing matrices**, each node's own matrix being
the one stage 4 built for it. This is a different question from how several bindings on *one*
node combine, and takes the opposite answer: stage 4 refuses matrix composition because two
bindings rotating one node have no order a rigger can see, while a parent and a child *do* have
one — the tree states it. Composing components down the tree instead would be wrong rather than
merely different, because a child's local translation has to be rotated and scaled by its parent
before it means anything, and adding the two would leave a rotated parent failing to carry its
child around with it.

**The matrix convention, which the render stage needs as much as this one does.** A node's
accumulated transform is an affine matrix: a **column-major** linear part and a translation. A
child's is `above * own` — the ancestor's accumulated matrix applied to the node's own — and a
root's accumulated matrix is its own. Stated here because the stage that consumes it is in a
different crate, and a renderer that assumes the other handedness or the other multiplication
order produces a puppet that is subtly wrong everywhere rather than obviously wrong anywhere.

An unrotated node's matrix carries **`-0.0`** where a hand-written identity carries `0.0`, because
the entry is computed as `scale × -sin`. The two compare equal under `==` and differ under a
bit-wise comparison, which is a trap for a test that digests a matrix against a literal rather
than against the same code path.

**The axis convention.** Puppet space has **`+y` downward**, and a gravity multiplier of one
means `980` puppet pixels per second squared. Both are read off the reference puppet's own
geometry rather than declared anywhere in a file, and both bind the whole runtime — if the
first is wrong, gravity pulls every rig's hair upward, and the fix is one constant.
[runtime.md](runtime.md)'s *The frame has one convention* is about colour and alpha and is a
different rule.

Both deformer kinds then act on everything beneath them, after the composition stage — so a node
beneath a deformer has finished composing its own deformations before the deformer is applied to
the result.

Nesting is evaluated outermost-last, and the order among siblings is the tree's own — stable,
stored, and part of what canonical serialisation pins.

**An entry of a kind this build does not recognise is transparent to parentage and opaque to
everything else.** A node whose parent is such an entry hangs from whatever encloses *it*, so a
recognised deformer above an unfamiliar one still acts on the subtree beneath it — an unreadable
kind must not take a subtree out of the deformer above it. Everything else about the entry stays
unanswerable: a binding's target and a node's mask resolve against the nodes this build can read
and come back absent, because passing those through would be a guess about what the kind is
*for*. *Where is this in the tree* is answered by the identifier the entry carries; *what does
this kind do* has no answer at all, and `UNK-1` and `UNK-4` are where that is accepted.

**The trap is reading *an unfamiliar parent* as *no parent*,** which detaches the subtree — and a
detached subtree looks like a stiff one, so `UNK-1`'s first clause passes either way.

### A deformer contributes a displacement taken from rest coordinates **[proposed]**

**Every deformer computes its contribution from a point's rest coordinates, and the
contributions sum, outermost-last.** A point beneath nested deformers is not carried through
each in turn. The order is stated because summation is not associative: three enclosing
deformers differ in their last bits by grouping, and every sum in this pass is fixed by data.

This is what makes the mapping derivable once. A cage's cell and bilinear coordinates, and a
chain's position along its polyline, are fixed properties of the *rest* geometry
([Install derivation](#install-derivation-proposed)); re-deriving them from an already-deformed
position would put a division — and for a chain, a search — in the frame loop, with a cost that
grows with nesting. It is also the more predictable of the two for a rigger, because a
deformer's effect cannot change according to what deformers inside it happened to do. That is
the argument [stage 4](#4-composition-is-additive-and-the-order-of-every-sum-is-fixed-proposed)
already makes for refusing matrix composition, and it lands the same way here.

**A node's own origin is one of those points.** A deformer moves points, not only vertices
([deformation.md](requirements/deformation.md)), and a descendant node's origin is a point in the
deformer's space like any other: derived against the same rest geometry, taking one contribution
per enclosing deformer at **its own** rest position. The contribution lands in that node's
accumulated **translation**, after the tree transform has accumulated, and the **linear part is
untouched** — which is what makes the node's own rotation happen about the displaced origin.

**It does not cascade.** A displaced origin is not re-applied to that node's children; each
descendant origin takes the map at its own rest position, like every other point. Displacing
before the tree transform accumulates is the shape that suggests itself first and is wrong — a
child's matrix is built from its parent's, so the child would take the map once for itself and
again for every ancestor, which is a point carried through one deformer repeatedly and is exactly
what *taken from rest coordinates* refuses.

**A consequence worth stating, because it surprises:** a node's accumulated matrix no longer
reproduces its geometry. A vertex takes the map at the vertex's rest position and the origin
takes it at the origin's, and the two agree only where the map is constant between them. A
consumer placing geometry reads the vertex output; the accumulated transform is what a physics
anchor and a nested rotation's pivot need.

**What it costs:** an outer deformer does not follow art an inner one has moved far across it.
Where the outer deformation varies little over the distance the inner one moves things, the two
readings agree, and that is the case the model is for.
[requirements/deformation.md](requirements/deformation.md#nesting-composes-displacements-taken-from-rest-coordinates-proposed)
says what would reopen it.

### A cage **[proposed]**

A cage's own grid points are moved by the deformation bindings on it, exactly as a part's
vertices are. Each point beneath the cage is then reconstructed from its stored cell's four
deformed corners using the bilinear coordinates derived at install, and the difference from its
rest position is that cage's contribution.

**Outside the grid, the cell index is clamped and the coordinates are not** — a point beyond the
cage uses the nearest edge cell with coordinates outside the unit range, which is linear
extrapolation. It is continuous across the boundary, needs no special case, and does not tear.

### A chain deformer **[proposed]**

Each joint's posed frame is found by walking the chain from its first joint, applying each
joint's composed angle and length scale. **An angle is a bend relative to the previous link**,
not an absolute direction, so a straight chain is all zeros whichever way it points. **The first
joint has no previous link, and its angle bends the whole chain about it** — the cumulative sum
starts there. That is the only reading under which a straight chain is all zeros *and* a
first-joint angle does something. **That walk happens once per chain per frame, never per
point** — recomputing the prefix for each point is the obvious implementation and makes the cost
the product of joints and points.

**A point's arc-length position is the nearest point on the rest polyline** — a point beneath a
chain is somewhere in the plane, not on the polyline, and without a projection rule there is
nothing to bracket. Nearest is
the only reading that satisfies
[`CHN-6`](requirements/deformation-acceptance.md#c-a-chain-deformer-is-parameterised-by-arc-length-proposed):
vertices sharing an arc-length position must take the same blend whatever their perpendicular
distance from the centre line, so the perpendicular distance locates the point and then leaves
the arithmetic. **An exact tie between two links goes to the earlier one**, so the result is the
data's rather than a traversal order's.

A point's contribution comes from **the two joints bracketing its arc-length position and no
others**, blended by the cubic smoothstep `3t² − 2t³` of the within-link parameter — named,
because quintic members of the family also have vanishing end derivatives and differ everywhere
between them. Two contributions per point,
whatever the chain's length; smoothstep's derivative vanishes at each end of a link, so the blend
is smooth across a joint. Past either end of the chain the blend is clamped to the nearer end
joint.

**A driven length re-maps arc-length positions proportionally within the link it scales**, so
length-driving needs no second mechanism. And because adjacent joints differ by small angles even
where a chain's total bend is large, the shortening that linear blending produces stays small —
which is the whole reason a chain beats the same bend stored as interpolated vertex offsets.

### What it costs per frame **[proposed]**

Per frame the work is **points beneath, plus the deformer's own control points, plus its
joints**, each counted separately. A cage evaluates its own grid points as well as what sits
beneath it, so a fine cage over a small mesh is mostly grid cost and a counter that conflates the
two hides it. Over nesting, the quantity that scales is **point-passes** — the sum over points of
the deformers enclosing each — and a ceiling stated in vertices alone does not bound it.

## Install derivation **[proposed]**

What a deformer needs in order to evaluate is derived once, when the puppet is installed, and
never stored ([format.md](format.md#a-cage-proposed)). For each point beneath a cage: its cell
and its bilinear coordinates within that cell. For each point beneath a chain: its position
along the rest polyline in arc length. **Both come from rest geometry**, which is why the frame
loop never re-derives them.

**Derivation runs again only on a rest-geometry edit** — a mesh vertex moving, a cage's extent or
resolution changing, a joint's rest position moving, or a part being reparented into or out of a
deformer. Posing, scrubbing a parameter and editing deformation offsets change nothing it depends
on, and a single rest-vertex drag re-derives that point rather than its subtree.

**The work is bounded before any of it runs**, and the bound has the terms below. A build
written from the first alone declares a bound the worst case walks straight past:

- **Point-passes** — the sum over deformers of the points beneath each, so nesting multiplies it.
  This is the term influence derivation pays. **A node's own origin counts as one of its
  points**, so a node owning none — a composite, a physics node, a chain deformer — is charged
  for its origin rather than nothing. **Two entries are exempt**: an entry of an unfamiliar kind
  is not counted as a deformer for nesting depth, and an opaque entry is charged no origin, since
  nothing in it may be interpreted ([I1](invariants.md)). A node beneath one is charged as
  though the entry were absent.
- **The fill factorisation**, per two-dimensional parameter, **cubic in its derived grid's rows
  plus columns**. This is the term that dominates: *deformers nested to the cap with every
  vertex beneath all of them* — the shape the criteria name — costs hundreds of operations,
  while a parameter whose keypoints lie on a diagonal costs millions, because every coordinate
  on both axes is then distinct and the grid is maximally sparse. A complete grid skips the
  solve entirely, which is why no ordinary rig approaches it and why no fixture did until one
  was built for it.
- **One quadratic back-substitution per binding** reading such a parameter, **charged per
  stored component** — the fit is of `a(u) + b(v)` per component, and a deformation binding
  carries two per point.

**These terms are units of work, not units of content**, and the difference is where a bound
built from this list goes wrong. A point beneath a **chain** does not cost one operation: its
arc-length position is found by *searching* the polyline, so the cost is its chain's joint count.
Charging a point-pass as one operation under-charges such a file by up to that factor. Where a
term's unit is not constant, the charge multiplies by what makes it vary — over-charging is
safe and under-charging is the hole the limit exists to close.

**A work limit bounds what installing a file *costs*; a `Memory` basis bounds what it *holds*.**
Install time needs the first, which is why `install-work` exists at all.

**The derivation is not free of allocation, and a work limit does not see it.** Deriving once means keeping the result, so the store is one entry per point-pass. A cage's
entry is a cell and a pair of bilinear coordinates; at the `install-work` figure alone a puppet
wholly beneath cages would reach a few hundred megabytes of derived influence, against a player
budget of 700 MB for everything ([platform.md](requirements/platform.md)). A work limit bounds
that only transitively and generously, so **the store has a `Memory` limit of its own**:
`derived-influence-bytes`.

**Two quantities this stage materialises are therefore bounded on a `Memory` basis, and neither
is the work charge in other units.** A pass under a chain costs that chain's joint count in
*work* — the polyline search — and exactly **one entry** in memory, whatever the chain's length.
The second is `total-cage-grid-point-count`: a cage's grid points are derived from `rows ×
columns` rather than stored, so a flat tree of maximal cages is a few kilobytes of file and
hundreds of megabytes resident while charging **zero** work, nothing in a flat tree being beneath
a deformer. [format.md](format.md#load-limits-proposed) carries both figures. The bound is a closed-form function
of stored counts, computed from those counts with no projection performed, and a file exceeding
it is refused as a clean load rejection, **at load rather than at install**: install cannot fail
([I4](invariants.md)), so it has no refusal path once it starts.

**A cubic term constrains the figure itself.** The charge moves in jumps, so a limit set between
two cubes has no file sitting *just* over it and the just-over fixture every limit owes becomes
unbuildable. The figure is therefore chosen to be a cube.
[format.md](format.md#load-limits-proposed) carries the limit, its basis and why the figure is
a cube; the **figure itself lives in `limits.rs` with every other limit**, which is the one
place this project keeps them so that landing a measurement is an edit to one table.

**Install never runs on the frame thread of a puppet already being displayed.** Loading a second
puppet into a running scene is additive ([I4](invariants.md)), and a hostile one must not be able
to stall the render loop while it is refused.

**A transform's own components apply scale, then rotation, then translation**, and a deformation
offset applies in its node's **own space**, so the node's scale and rotation reach it. Both change
the result rather than merely the wording: offsets applied after the transform would ignore it, and a different component order
places a rotated, scaled node somewhere else.

**The accumulated form must hold a matrix product, and a translation-rotation-scale triple does
not.** An ancestor with **non-uniform** scale composed with a **rotated** descendant produces a
shear, which no combination of a translation, one angle and a per-axis scale can represent. The
two readings agree wherever an ancestor's scale is uniform or its descendants are unrotated, and
diverge otherwise — so a posed form carrying a triple silently approximates exactly the case
*composing matrices* was chosen for. The translation is the product's either way.

## Nothing non-finite reaches geometry **[proposed]**

[I2](invariants.md) is a cliff, and stages 3 to 6 each need a rule. The
clamp at [stage 2](#2-driving-one-base-driver-tracks-added-one-clamp-proposed) guards a
*parameter*; it does not guard what bindings, composition and the tree do afterwards, and a
binding may store values that overflow on their own.

Each fallback is finite by construction, and each prefers a pose a person can recognise as wrong
over one that cannot be drawn:

| Stage | Where | What happens |
|---|---|---|
| 5 | A node's composed transform is non-finite | That node rests at its authored transform |
| 5 | Composing down the tree overflows anyway | That node collapses onto its parent |
| 5 | A vertex overflows | It falls back to the node's origin **as the pass has it** — possibly already displaced by an inner deformer, rather than stage 5's. Both are finite, and a node has two once stage 6 has run |
| 5 | A deformation offset is non-finite | It contributes nothing |
| 6 | A deformer's own accumulated linear part is **not invertible** | That deformer is **inert**: exactly zero to every point and every origin beneath it, while every other deformer enclosing them still acts. Measured on the accumulated map and at evaluation precision, so a scale driven to zero and a singular *ancestor* both count |
| 6 | A deformer's composed output is non-finite | It contributes the identity. For a chain this covers **both** quantities the walk carries: a joint whose cumulative angle leaves `f32` bends nothing, and a running displacement that leaves `f32` rests the **whole chain** — every joint, not the ones after it, because a chain placed from a joint onward as though every link before it were at rest is a tear at an arbitrary joint rather than a pose |
| 6 | A deformed position overflows | That point falls back to the node's origin, as an overflowing vertex does |
| 6 | A descendant origin passes through an overflowing deformer | **That deformer's contribution is dropped** and the origin keeps the pose as the pass has it, including whatever a deformer *inside* this one already moved it by. The same reading the overflowing-vertex row takes, and for the reason every *contributes nothing* row carries: one deformer's overflow does not take another's finite contribution with it |
| 4 | A joint's **composed length scale** leaves its bounds, or is `NaN` | Clamped to the bounds, which are **`[open]`** — the figure in the build is a provisional guard against collapse and not an answer, and [deformation.md](requirements/deformation.md#a-parameter-drives-one-joints-angle-and-optionally-its-length-decided) carries the question; `NaN` becomes `1`. Scales multiply, so many bindings on one joint reach zero or overflow, and stage 2's clamp guards a *parameter* rather than this. The **angle is deliberately not clamped** — a bend of any finite magnitude is a pose, not a degeneracy |

**Resting rather than refusing**, because a load that has already succeeded cannot be undone
mid-frame, and [I4](invariants.md) binds the load rather than the pose.

## 7. Render **[proposed]**

Draw order is the tree's order. A composite renders its children to an offscreen buffer so that
blending and masking apply to the group, and a mask restricts where a node draws.

**The posed tree carries each node's opacity and its blend mode, and the two arrive there
differently.** An opacity is *evaluated* — stage 4 composes it, so the buffer holding it is reset
to each node's stored value every frame and the contributions multiply through. A blend mode is
*not*: no stage evaluates one, so it is resolved once at install — an unfamiliar token to
`normal` there, which keeps a string comparison out of the frame loop — and never written again.
It is in the pose because this stage reads the pose and must not reach back into the puppet.

**What a mask may restrict, what several of them do, whether one may be inverted, and whether the
masking part is itself drawn are in
[requirements/puppet.md](requirements/puppet.md#a-mask-restricts-a-node-by-another-parts-evaluated-geometry-and-its-artworks-alpha-decided)**,
which owns those rules; they are not restated here. The same document carries a node's
**opacity**, which this stage applies, and its **blend mode**, which selects the render state
this stage draws with — and which [I5](invariants.md) requires to exist before the first
presented frame.

**Nothing is culled.** A part outside the visible extent, a part entirely covered by another, and
a part at zero opacity are all drawn. Settled 2026-12-05.

**Because a draw has to be a function of the puppet rather than of the pose.** The per-frame
counters carry the whole of the frame budget ([platform.md](requirements/platform.md)), and a
ceiling over a pose-dependent quantity is a ceiling over whichever pose the baseline happened to
capture. Zero opacity is the tempting case and the worst of the three: a fade passes **through**
zero on every rig that has one, so the counter would flicker frame to frame along with the work.
This is a decision to revisit on measurement, not on instinct — and the measurement that would
reopen it is a profile showing covered or off-extent geometry dominating a real rig.

**A composite is flattened at install, or never.** One that can reach no mask, no blend mode but
`normal`, and no opacity but fully opaque has nothing for an offscreen pass to do, and skipping it
removes the dominant cost on the reference machine.

**The test is what the puppet can reach, never what a frame holds.** A composite's opacity is
drivable, so deciding per frame would make the offscreen-pass counter pose-dependent — the same
defect as culling, arriving by a different route. *Can reach* is read from the puppet at install,
the way the warm-up pass reads the configurations it prepares.

Offscreen passes are the dominant cost on the reference machine's integrated graphics, which is
why they are a counted quantity rather than an implementation detail —
[runtime.md](runtime.md) covers the counters and [platform.md](requirements/platform.md) the
budget they are measured against.

## What the frame loop may not do **[proposed]**

These are the rules that make the budget achievable, and each is counted rather than remembered:

| Rule | Why |
|---|---|
| **Nothing resolves by name.** A channel name resolves to a handle at install and when a source connects — and a channel name is the only name there is to resolve, because everything a puppet stores about itself it stores by identifier ([I3](invariants.md)) | A name resolution per frame is work that grows with the rig and buys nothing. The counter being zero is the enforcement ([I3](invariants.md)) |
| **No GPU resource creation and no pipeline compilation** | [I5](invariants.md). Every render state a puppet can reach is prepared before the first presented frame |
| **No CPU allocation** | A budget rather than an invariant, settled as one in [invariants.md](invariants.md) under I5: this is a slope, and invariants are for cliffs |
| **Animation lookup seeks; it does not scan** | The same shape as the name rule — cost that grows with the content for no gain |

## What a stale binding does **[proposed]**

Nothing. A binding whose mesh no longer matches it is skipped at stage 3 and contributes no
deformation, while remaining in the file and in the interface. It is a flagged state the rigger
resolves, and the runtime's only obligation is to be unsurprising about it: the puppet renders
as though that binding were absent, rather than refusing to load or producing distorted
geometry.
