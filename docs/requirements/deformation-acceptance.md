# Acceptance criteria — the deformation model

The criteria that decide whether what gets built satisfies
[deformation.md](deformation.md): the two deformer node kinds, how each deforms what is beneath
it, influence derived at install, what a parameter drives on a chain, nesting, degenerate
geometry, deletion and dissolve, replacement art, an unrecognised deformer kind, the clean format
break, and the Studio operations that produce a deformation.

Written from [deformation.md](deformation.md) **without sight of any implementation**, in the
position [testing.md](../testing.md#who-writes-what-decided) states: a criterion derived from the
code can only establish that the code repeats itself.

**[format.md](../format.md) and [evaluation.md](../evaluation.md) were read, and that is a
departure from [puppet-acceptance.md](puppet-acceptance.md), which was written without them.**
They were read for two things only — how a deformer is encoded, because a criterion that loads a
file has to know what a file carries, and which limits exist, because a limit with no just-over
fixture is a failure under [LIM-1](puppet-acceptance.md#j-load-limits-proposed). They were not
read as a design to assert against, and no criterion below rests on one of them for a figure, an
ordering or a definition.

**Resolved 2026-11-29.** The first pass could not write criteria for nested chains, the
containment of an unrecognised kind, resampling against staleness, a cage's extent anchoring, the
smoothstep and the sense of a joint's angle, the direction of the nested sum, a length binding on
a last joint, which joints *coincident* forbids, what *covers* means, or the second mirror axis.
Each is now settled in [deformation.md](deformation.md) and the criteria that were waiting on
them are written. What remains owed is in
[Criteria not written](#criteria-not-written-open), which carries figures and `[open]` decisions
and no unanswered question of meaning.

## How to read this **[decided]**

**These are criteria, not tests.** No deformation code exists, so none of this has been run and
no criterion here has been confirmed failing. Each is written to the point where the test that
implements it is obvious: a fixture, an operation on it, and an assertion. The harness and the
location are [testing.md](../testing.md#harness-proposed)'s —
`crates/rigel-format/tests/acceptance/` for what a file guarantees, `tests/ui/` for the
structural assertions on Studio's canvases, `tests/counters/` for the counter rows. **None of
this belongs in the soak.**

Each criterion carries a `How`, with [concerns/](../concerns/README.md)'s tags: `test` is an
assertion in the suite, `script` a check in `scripts/`, `judgment` an agent reading code or
specification at review, `gate` a person looking at something. Every `gate` names what the person
looks at and what would count as wrong.

**Every criterion names what a wrong build would do that it catches**, so a later reader cannot
delete a row they are unable to account for. **Every expectation is derived by hand from the
requirement and committed with its fixture**, never taken from what an implementation produces —
the position [DET-4](puppet-acceptance.md#o-composition-is-deterministic-proposed) takes, and the
only thing that makes a numeric assertion about a deformer mean anything.

**A criterion is never firmer than the requirement it traces to.** Each section carries the
status tag of the section of [deformation.md](deformation.md) it derives from and links to it.
Identifiers are stable; a retired criterion keeps its identifier and is marked retired.

**What this document does not carry.** Rendering and the GPU; the animation timeline's own shape;
physics, which is [section Q](puppet-acceptance.md#q-physics-tracks-and-the-puppets-gravity-proposed)'s
except where a physics node drives a joint's parameter; and the `CHAIN` criteria, which live in
[section P](puppet-acceptance.md#p-the-deformation-model-proposed) of
[puppet-acceptance.md](puppet-acceptance.md). Those predate this model and were restated in
place rather than moved here, because identifiers are stable and are cited from concern tables
and review reports — moving them would either break the citations or leave retired stubs
carrying no information. Nothing here duplicates them;
[CHN-1](#c-a-chain-deformer-is-parameterised-by-arc-length-proposed),
[CHN-3](#c-a-chain-deformer-is-parameterised-by-arc-length-proposed) and
[INF-1](#e-influence-is-derived-and-never-stored-decided) are the behavioural halves section P
cites back to, so those headings stay put.
[NEST-5](#f-nesting-composes-displacements-taken-from-rest-coordinates-proposed) is the
behavioural half of `CHAIN-4`'s middle clause — *summing is permitted, blending across two
chains is not* — which that row, being `judgment`, does not yet point at.

## The fixtures **[proposed]**

Described by what they carry, never by how they are encoded.
[puppet-acceptance.md](puppet-acceptance.md#the-fixtures-proposed) is the one catalogue and its
rules hold here unchanged: every fixture declares the current format version unless its name says
otherwise; a just-over-limit fixture must clear every neighbouring limit or it tests the wrong
rule; one defect per `rigged:<defect>` fixture.

**`rigged` already carries a chain deformer with joints and a joint binding, and a cage with two
part children.** The fixtures below are what this model adds.

| Fixture | What it carries |
|---|---|
| `cage-one-cell` | A cage of one cell over a part whose vertices sit at known positions within it, chosen so every bilinear weight is a round fraction. The fixture every cage expectation is worked out on by hand |
| `cage-outside` | `cage-one-cell` with further vertices on the cage boundary and beyond it along the same ray, at known multiples of the cell size |
| `cage-offset-field` | A cage at a known resolution carrying a deformation binding whose offsets form a field with hand-computable samples at every point of a second, different resolution. The fixture for a resolution change |
| `quad-under-cage` | A part meshed as two triangles over four corner vertices only, beneath a cage of several cells, with a bend authored so the four corners take four different displacements |
| `chain-straight` | A straight chain of three joints at known spacing, over a part whose vertices sit at known fractions of each link. The fixture every chain expectation is worked out on by hand |
| `chain-frames-pair` | Two chains differing in every joint's angle **except** that one link's two joints end at identical posed frames, with identical art beneath. The fixture for *two joints and no others contribute* |
| `chain-overhang` | A chain with art extending beyond both the first and the last joint in arc length |
| `chain-strip` | A chain with a wide strip beneath it: vertices at equal arc-length positions and different perpendicular distances from the centre line |
| `chain-length-driven` | A chain with a length binding on one joint at a known scale, and art at known fractions of the scaled link |
| `chain-ninety` | A chain of five joints driven through ninety degrees in total by five equal angle contributions, with the same bend also expressed as vertex offsets interpolated between two keypoints. The fixture for the claim a chain exists to make |
| `chain-last-joint` | A chain whose last joint carries an angle binding, with art before and past the last joint |
| `nested-rest-coords` | A cage containing a chain containing a part, both deformers driven, small enough to work by hand, with the inner displacement large enough that *summed from rest* and *carried through in turn* give measurably different answers |
| `nested-order-sensitive` | `nested-rest-coords` with three enclosing deformers whose displacements differ in their last bits by grouping — a large value, a small one and the large value's negation |
| `chain-nested` | A chain for a head of hair with a chain per strand inside it, both driven, with art beneath the inner one. The fixture for *chains sum, and neither blends the other's joints* |
| `chain-oblique` | A straight chain whose rest polyline runs in no axis direction, with every joint's angle at zero |
| `chain-folded` | A chain that doubles back so that two **non-adjacent** joints coincide at rest. Valid |
| `rigged:last-joint-length` | A length binding targeting a chain's **last** joint, which has no link leaving it. Rejected |
| `rigged:cage-regrid` | A file in which a cage deformation binding's stored grid disagrees with its cage — a different factorisation of the same point count — with no operation having produced it. The disagreement nobody witnessed |
| `rigged:cage-binding-count` | A cage deformation binding whose value count disagrees with **its own** stored grid. Malformed, not stale |
| `rigged:joint-multi` | Three joint bindings on one joint, with angle contributions chosen so the sum differs by grouping, and two length bindings on another joint with known scales |
| `rigged:chain-insert` | `rigged` with the operation of inserting a joint mid-chain applied, its neighbours carrying length bindings |
| `rigged:chain-from-channel` | `rigged` with a channel mapping onto a parameter a joint binding reads |
| `rigged:chain-from-physics` | `rigged` with a physics node driving a parameter a joint binding reads |
| `rigged:cage-singular` | `rigged` with a cage whose own transform is not invertible — a zero scale on one axis |
| `rigged:replace-art` | `rigged` with a cage over two parts, one of which has its artwork replaced at different dimensions; a variant whose replacement extends past the cage's extent and a variant whose does not |
| `rigged:chain-root` | A chain deformer as the root. Rejected |
| `rigged:part-contains` | A part carrying a child node. Rejected |
| `one-cage-root` | A cage as the root, containing one part and one texture. The smallest puppet rooted at a deformer |
| `rigged:future-minor-deformer-kind` | `rigged:future-minor`'s shape with an unknown **deformer node kind** inside a recognised cage, carrying a part, a composite and a physics node of its own — so the fixture tests *any kind* rather than *a part* |
| `rigged:future-minor-binding-kind` | The same with an unknown **binding kind** on a recognised deformer |
| `superseded-part-deformer` | A file in the stored shape this model replaces — a part carrying a deformer of its own — declaring the version that wrote it. The fixture for the clean break |
| `install-work-worst-case` | Deformers nested to the declared cap with every vertex beneath all of them, inside every memory limit. A variant one past the install-work limit |
| `cage-fine-few`, `cage-coarse-many` | A fine cage over few points and a coarse cage over many, with equal totals on the other term. The counter fixtures for the cage half of the per-frame cost |
| `chain-short-equal`, `chain-long-equal` | A short chain and a long one with equal points beneath. The counter fixtures for the chain half |
| `relax-ugly` | A mesh with a known offset field at a keypoint whose neutral is elsewhere, and a known one-ring neighbourhood per vertex |
| `rigged:<defect>` | `rigged` with exactly one degenerate change, named per row in [section H](#h-nothing-degenerate-and-nothing-non-finite-reaches-geometry-proposed) |

## A. Two deformer node kinds, and the tree shows two **[decided]**

Traces to [There are two deformer node
kinds](deformation.md#there-are-two-deformer-node-kinds-and-the-tree-shows-two-decided).

| ID | Operation and assertion | How |
|---|---|---|
| **DEF-1** | **Two kinds, not one kind with a mode.** The kind table carries a cage row and a chain deformer row, each with its own containment declaration and its own statement of what it deforms, and no kind carries a discriminant selecting between the two behaviours. Read at review against the format specification, because a file cannot express a kind the format does not define — [ID-7](puppet-acceptance.md#a-every-entity-has-a-stable-identity-proposed)'s shape. [DEF-2](#a-two-deformer-node-kinds-and-the-tree-shows-two-decided) is the behavioural half. **Wrong build:** one kind with a mode, after which the validator and the deletion cascade each need an exception for the kind that means two things | `judgment` |
| **DEF-2** | Load `rigged`. Assert its cage and its chain deformer are distinguishable **by kind** after reload, that each is reported under its own kind by the load log line, and that an operation available on one and not the other resolves from the kind alone with no field read | `test` |
| **DEF-3** | **A part is a leaf and carries no deformer of its own.** `rigged:part-contains` is rejected by the validator, naming the containment rule. Assert no part carries a deformer field in any fixture, and that two sibling parts beneath one chain deformer — a strand and its highlight — are both deformed by it, which a per-part form could not express. **Wrong build:** keeps a deformer on the part, and the highlight needs its own duplicate of the strand's chain | `test` |
| **DEF-4** | **A chain deformer may not be the root; a cage may.** `rigged:chain-root` is rejected naming the rule. `one-cage-root` validates, loads and evaluates, standalone and through the loader. **Wrong build:** permits a puppet-wide chain, which bends everything by a rule nobody can mean | `test` |
| **DEF-5** | **Neither kind draws.** Assert neither a cage nor a chain deformer contributes a draw to the command stream, that neither references a texture, and that both are subject to the existing rule for a node that renders nothing. Asserted headlessly, with no GPU ([testing.md](../testing.md#harness-proposed)) | `test` |
| **DEF-6** | **A cage nobody deforms is a plain container.** Take a cage carrying no deformation binding. Assert its contribution to every point beneath is exactly zero at every parameter value — **including points outside its extent**, where the identity map extrapolates to the identity — and that the per-frame deformer counter attributes no point-passes to it. **Wrong build:** special-cases inside and outside the extent, so an undeformed cage moves the art that overhangs it; or evaluates an identity grid as work, so grouping art costs frame time | `test` |
| **DEF-7** | **A deformer moves points, not only vertices.** Table-driven over both kinds: a deformer with a known deformation, containing a child node whose origin is offset from the deformer's centre and whose own transform rotates. Assert the child's evaluated **origin** is displaced by the hand-derived amount the map gives at that origin's rest position, and that the child's rotation then happens about the displaced origin. **Wrong build:** passes vertices through the map and leaves node origins behind, so a rotation nested under a bent cage stays put while the art around it moves — which reads as a rigging mistake rather than a bug. Traces to [A deformer moves points, not only vertices](deformation.md#a-deformer-moves-points-not-only-vertices-proposed), `[proposed]` | `test` |

## B. A cage is a regular grid at rest **[proposed]**

Traces to [A cage is a regular grid at rest](deformation.md#a-cage-is-a-regular-grid-at-rest-proposed).

| ID | Operation and assertion | How |
|---|---|---|
| **CAGE-1** | **Rest points are regular by construction and are not stored.** Assert a cage's stored form carries a resolution and an extent and **no** rest point positions; that the rest points reconstructed from them equal a hand-computed even spacing across the extent; and that changing the cage's own transform moves every rest point by it while the stored resolution and extent are unchanged. Assert the grid is **centred on the node's origin**, by reflecting each rest point across either axis of the node's own space and finding another rest point there — which is the property that makes a mirrored cage map points onto points ([AUTH-13](#n-authoring-the-operations-that-produce-a-deformation-proposed)). **Wrong build:** stores rest points, after which a file can carry a grid that is not regular and every division-based cell lookup is wrong for it; or anchors the extent at a corner, which passes every bilinear assertion and silently breaks mirroring, because a reflected point then lands between grid points | `test` |
| **CAGE-2** | **Bilinear reconstruction, hand-derived.** On `cage-one-cell`, move one corner of the deformed grid by a known amount. Assert each vertex beneath is displaced by the hand-derived bilinear weight of that corner times the corner's displacement, and that the displacement is the difference between the reconstruction from the deformed cell and the rest position. **Wrong build:** any other reconstruction — nearest corner, inverse distance, a mean — which agrees with bilinear at the corners and at the centre and nowhere else, so a fixture sampling only those places passes | `test` |
| **CAGE-3** | **A point on a cell boundary is reconstructed identically from either cell.** With a deformation that is not affine across the grid, assert a vertex lying exactly on an interior grid line lands in the same place whichever of the two cells it is attributed to, so cell attribution at a boundary cannot tear the art. **Wrong build:** reconstructs a boundary point from one cell's interior weights, which opens a visible seam along every grid line of a bent cage | `test` |
| **CAGE-4** | **Outside the cage the cell index is clamped and the coordinates are not.** On `cage-outside`, assert each point beyond the extent is reconstructed from the nearest edge cell with coordinates outside the unit range — linear extrapolation, hand-derived from the edge cell's deformed corners — that the map is continuous at the boundary, and that no point is pinned to the boundary. **Wrong build:** clamps the coordinates too, which pins everything outside the cage to its edge and tears the art exactly at the boundary. This is the most likely wrong build in the section, because clamping both looks like the safe thing to do | `test` |
| **CAGE-5** | **The rest grid cannot be pre-shaped to hug curved art.** No stored form and no operation writes a rest point position. Read at review; [CAGE-1](#b-a-cage-is-a-regular-grid-at-rest-proposed) is the behavioural half. **Wrong build:** an authoring operation that nudges a rest point, which puts a stored shape nothing derived has to agree with back into the file | `judgment` |
| **CAGE-6** | **A cage binding's validity is judged against shape, not count.** On `rigged:cage-regrid`, table-driven over **every** factorisation of one point count, assert the binding is marked **stale** each time, loads, renders as absent and saves unchanged — a disagreement preserving the product must not leave a count-derived rule silent. Assert separately that `rigged:cage-binding-count`, whose value count disagrees with its own stored grid, is **malformed** and rejected rather than marked stale: a file contradicting itself is not a rig whose subject moved. Carries [concerns/data.md](../concerns/data.md). **Wrong build:** compares counts, so three by four to four by three passes validation while every offset has re-attached to a different point, and the damage shows only when the parameter moves | `test` |
| **CAGE-7** | **A resolution change in Studio resamples the authored offsets bilinearly, and says so.** On `cage-offset-field`, change the resolution. Assert each new point's offset equals the hand-derived **bilinear** sample of the old field at the new point's position — the same interpolation the cage itself uses, so the expectation is computed with the same arithmetic as [CAGE-2](#b-a-cage-is-a-regular-grid-at-rest-proposed)'s — that the binding's stored grid now equals the cage's, that **no binding is marked stale**, and that the structured result names the cage and declares that it resampled. One undo step, restoring the serialisation exactly. **Wrong build:** discards the offsets; resamples silently, after which a lossy step is indistinguishable from a lossless one; or marks the resampled binding stale, which reports retained work as damaged | `test` |
| **CAGE-8** | **A cage holds its own grid and does not expose what is beneath it.** Assert a cage binding's value count is one per **grid point**, and is unchanged by adding a child, removing a child, reordering children ([`rigged:deep`](puppet-acceptance.md#the-fixtures-proposed) with its children reversed) and re-meshing a descendant; and that the evaluated geometry after a reorder is identical. **Wrong build:** indexes offsets by position in a concatenation derived from the tree, so reordering two children silently re-permutes every offset onto the wrong vertex — which is what [I3](../invariants.md#i3-every-reference-in-a-stored-puppet-or-scene-is-by-stable-identifier) is pointed at | `test` |
| **CAGE-10** | **Resampling and staleness answer different events, and neither path produces the other's outcome.** Reach one end state two ways: by the Studio resolution change on `cage-offset-field`, and by `rigged:cage-regrid`, whose grids disagree in a file with no operation behind them. Assert the first resamples and marks nothing stale, the second marks stale and resamples nothing, and that the stale binding's stored offsets are **unchanged** — there was no pair of grids to interpolate between, so inventing one would be a guess about a file a stranger wrote. **Wrong build:** one code path for both, which either silently rewrites a stranger's offsets against a grid it was never authored for, or reports the rigger's own resolution change as damage | `test` |
| **CAGE-9** | **A part meshed as a four-vertex quad bends.** On `quad-under-cage`, bend the cage and assert the four corners take four different hand-derived displacements, and that the two triangles' resulting affine maps differ — so the quad has bent rather than sheared. **Wrong build:** any model that can only apply one affine map to a part, which is the whole case this cage exists for: an audience that cuts art into simple repeated shapes | `test` |

## C. A chain deformer is parameterised by arc length **[proposed]**

Traces to [A chain deformer is parameterised by arc
length](deformation.md#a-chain-deformer-is-parameterised-by-arc-length-proposed).

| ID | Operation and assertion | How |
|---|---|---|
| **CHN-1** | **Joint order is the polyline and is never sorted by identifier.** Build a chain whose authored order differs from its identifier order, save, and assert the stored order is the authored one; insert a joint mid-chain, save and reload, and assert order survives; assert the canonical-ordering check exempts `joints` **by declaration** rather than by omission, so a collection added later cannot inherit the exemption. Carries [concerns/data.md](../concerns/data.md). **Wrong build:** sorts every stored collection uniformly, which rewires the chain into a different shape while every value in the file stays the same — a corruption no value comparison finds | `test` |
| **CHN-2** | **A point's displacement is the hand-derived smoothstep blend of its two bracketing joints.** On `chain-straight`, drive one joint's angle by a known amount. Assert each vertex's deformed position equals the hand-derived blend of the two bracketing joints' posed frames at that vertex's rest arc-length fraction, with the blend weights computed by hand from the **cubic** smoothstep `3t² − 2t³`, and with each joint's angle taken as a bend **relative to the previous link**. **Wrong build:** the quintic smoothstep, which agrees at both ends of every link and differs everywhere between — so a fixture sampling only joint positions passes; or absolute angles, which [CHN-10](#c-a-chain-deformer-is-parameterised-by-arc-length-proposed) catches directly | `test` |
| **CHN-3** | **Two joints contribute and no others.** On `chain-frames-pair`, assert the points inside the link whose two joints share posed frames across the pair land in **identical** positions, although every other joint differs. Assert separately, by counter, that the per-point joint-contribution count is exactly two for every point whatever the chain's length. **Wrong build:** blends over a window of joints, or over all of them, which is correct-looking on a short chain and makes a long strand mushy and the per-point cost grow with the joint count | `test` |
| **CHN-4** | **The blend is the cubic smoothstep, and is smooth across a joint.** Assert the blend weight at a committed set of within-link parameters equals `3t² − 2t³` evaluated by hand — the quarter, third and midpoint samples are what separate the cubic from the quintic, which agrees with it at both ends. Assert the weight is zero at one end of a link and one at the other, and that its first difference vanishes at a joint and does not vanish at the link's midpoint, so the test can fail. **Wrong build:** a linear blend, which satisfies the endpoint values and creases visibly at every joint of a bent strand; or the quintic, which is invisible to every assertion taken at an end | `test` |
| **CHN-5** | **Past either end the blend is clamped.** On `chain-overhang`, drive an interior joint and assert every point before the first joint is unmoved; drive the last joint and assert every point past it is moved by that joint's posed frame **rigidly** — pairwise distances among those points preserved exactly. So a strand's root stays pinned and its tip swings rigidly. **Wrong build:** extrapolates the blend past the ends, which stretches the tip and unpins the root | `test` |
| **CHN-6** | **Influence varies along the chain and not across it.** On `chain-strip`, bend the chain. Assert vertices sharing an arc-length position take the same blend whatever their perpendicular distance from the centre line, so a cross-section stays straight and the strip's width is preserved under a pure rotation of a joint. **Wrong build:** lets perpendicular distance enter the blend, which makes the edges of a strip lag its middle, and the strand reads as rubber rather than as hair | `test` |
| **CHN-7** | **A chain influences everything beneath it, with no threshold.** Assert two sibling parts at different distances from the chain's line are both deformed; that a part far from the line is deformed rather than ignored; and that no thickness, radius or threshold value exists in the stored form or in any operation. **Wrong build:** adds a radius, which is a knob whose effect nobody can predict and which the requirement answers with *split the part* | `test` |
| **CHN-8** | **A driven length re-maps arc-length positions proportionally within the link it scales.** On `chain-length-driven`, apply a known length scale. Assert a point at a given fraction of that link lands at the same fraction of the **scaled** link, hand-derived, so the art stretches with the link rather than sliding off its end; assert points in other links are unaffected except through the cumulative walk. **Wrong build:** scales the link and leaves arc-length positions fixed, so the art bunches at the joint and leaves the far end of the link bare | `test` |
| **CHN-9** | **The claim a chain exists to make.** On `chain-ninety`, assert at mid-swing that the chain's art retains its length to strictly better than the same bend expressed as vertex offsets interpolated between the two keypoints — whose shortening the test computes itself, and which the requirement puts at about thirteen per cent — and that a half-turn does not collapse the strand. **Wrong build:** bakes the bend into interpolated offsets at authoring time, which looks right at both keypoints and is wrong everywhere between them. **The requirement gives a figure for the rejected alternative and none for the chain** — see [Criteria not written](#criteria-not-written-open) — so the row asserts the comparison and not an absolute bound | `test` |

| **CHN-10** | **An angle is a bend at a joint, not a direction in the puppet.** On `chain-oblique` — a straight chain running in no axis direction, every joint's angle at zero — assert the posed geometry equals the rest geometry exactly, and that rotating the chain **node's own transform** moves the art without changing any composed angle. Then drive one joint by a known angle and assert the bend is that angle **between the two links meeting at it**, whatever direction the chain points. **Wrong build:** absolute angles, so a chain authored at any angle but zero is bent at rest, and a rigger's first oblique strand folds the moment they open the file | `test` |

## D. A parameter drives one joint's angle, and optionally its length **[decided]**

Traces to [A parameter drives one joint's angle, and optionally its
length](deformation.md#a-parameter-drives-one-joints-angle-and-optionally-its-length-decided).

| ID | Operation and assertion | How |
|---|---|---|
| **JNT-1** | **A binding targets one joint and names it by identifier.** Assert `rigged`'s joint binding names a joint identifier; that several driven joints on one chain are several bindings; that renaming and reordering joints leaves every joint binding resolving to the same joint ([ID-2](puppet-acceptance.md#a-every-entity-has-a-stable-identity-proposed) and [ID-3](puppet-acceptance.md#a-every-entity-has-a-stable-identity-proposed)'s shape applied to joints). That a binding carrying a value per joint is inexpressible is read at review. **Wrong build:** one binding over a whole chain, whose per-joint values can be matched to joints only by position — insert a joint and every angle silently moves to its neighbour | `test` |
| **JNT-2** | **Angles sum and length scales multiply, in ascending binding identifier.** On `rigged:joint-multi`, assert the composed angle equals the hand-derived sum taken in ascending binding identifier — the fixture's contributions differ by grouping, so a build summing in any other order fails — and that the composed length equals the hand-derived product. Assert a contribution that changes nothing is `0` for an angle and `1` for a length. **Wrong build:** sums in collection order, which reordering the file then changes, or treats a length as additive, after which an unset length contribution zeroes the link | `test` |
| **JNT-3** | **Length is drivable, and not driven is the default, with exactly one stored form.** Assert `rigged` carries a joint with a length binding and a joint without; that both round-trip; that **no** stored flag for drivability exists anywhere; that adding a length binding makes the length drivable with no other stored change; and that removing it returns the file to what it was. **Wrong build:** a flag beside the binding, which admits two states that contradict each other and a rig that is marked drivable and is not | `test` |
| **JNT-4** | **A length is a finite, strictly positive scale on the rest length.** Rejected fixtures for a stored length scale of zero, negative, non-finite and NaN, each refused by a named rule. Assert a length is a scale rather than an absolute, by scaling a chain's node transform and asserting the driven length follows it. **Wrong build:** stores an absolute length, which neither composes nor mirrors like every other scale; or admits a negative, which reverses a link and leaves the symmetry rules with a case to answer | `test` |
| **JNT-5** | **The composed scale is clamped after composition, not per contribution.** Assert many length bindings on one joint whose product overflows yield a finite, strictly positive composed scale, and that a fixture whose individual contributions each exceed the clamp but whose **product** is inside it comes out at the product. Assert the stage-2 parameter clamp did not do this job. **Wrong build:** clamps each contribution, so a rig composed of large and small scales lands nowhere near its hand-derived product. **The bounds are `[open]`** in the requirement, which states only that they must leave headroom above zero and that the stored rule — finite and strictly positive — cannot serve as the clamp. The row asserts the ordering and the finiteness, which is what is settled; the figures are owed, and [WORK-1](#g-work-is-bounded-before-any-of-it-runs-proposed) is the same shape | `test` |
| **JNT-6** | **Tracking data reaches a joint at no cost.** On `rigged:chain-from-channel`, assert a known channel value produces the hand-derived joint angle through the parameter, and that nothing binds a channel to a joint directly — the channel-to-parameter rule is untouched. On `rigged:chain-from-physics`, assert a physics node's bob offset reaches the joint through the parameter it already may drive, and that no physics node references a joint. **Wrong build:** a second path from a channel or a physics node to a joint, which is a mechanism the model deliberately does not need and which [vocabulary.md](../vocabulary.md)'s rule forbids | `test` |
| **JNT-7** | **Inserting or deleting a joint keeps its neighbours' length bindings and reports them.** On `rigged:chain-insert`, assert every length binding remains valid and **unmarked** — a joint binding does not go stale, because it names its joint by identifier — and that the operation's structured result names each joint whose rest length moved. Assert no rest length is stored anywhere in the file. Carries [concerns/data.md](../concerns/data.md) and [concerns/ux.md](../concerns/ux.md). **Wrong build:** marks them stale, which requires storing the rest length each binding was authored against — derived data in the file, invented to create a mismatch that could be detected | `test` |
| **JNT-8** | **Driving a joint by coordinates is out of scope.** No stored form and no operation takes a joint coordinate. Read at review. **Wrong build:** adds it as stored data rather than as a presentation of angle and length, which puts a second, redundant stored form of one thing in the file | `judgment` |

| **JNT-9** | **A length binding on a chain's last joint is invalid, not inert.** The last joint has no link leaving it, so a length binding on it scales nothing. On `rigged:last-joint-length`, assert the file is **refused** at validation by a named rule, standalone and through the loader. **Wrong build:** accepts it and ignores it, so the file means less than it appears to and the rigger's length never takes effect with nothing saying why; or treats it as inert, which is the rule for an *unrecognised* binding kind applied to a recognised one whose target is wrong. A third-party writer will produce this file | `test` |

## E. Influence is derived and never stored **[decided]**

Traces to [Influence is derived and never
stored](deformation.md#influence-is-derived-and-never-stored-decided).

| ID | Operation and assertion | How |
|---|---|---|
| **INF-1** | **Nothing per-point is in the file.** Save `rigged` and assert no deformer and no binding carries a per-point weight, a cell index or an arc-length value. Add a dense mesh beneath a deformer, save, and assert the deformer's stored bytes are unchanged — a deformer's stored size and its undo-step size do not grow with the points beneath it. Carries [concerns/data.md](../concerns/data.md). **Wrong build:** caches the derivation into the file, after which a stored weight can disagree with the geometry it applies to, which is the state this model exists to make unreachable | `test` |
| **INF-2** | **Editing a mesh beneath a deformer changes how it bends, and changes no byte of the deformer.** Move a vertex of a part beneath a cage. Assert its deformed position at a non-zero parameter value equals the hand-derived reconstruction for its **new** rest position, and that the cage and its bindings are byte-identical before and after. Carries [concerns/data.md](../concerns/data.md). **Wrong build:** keeps the old influence, so the vertex bends as though it were still where it was — a divergence nothing in the file records | `test` |
| **INF-3** | **Re-derivation is triggered by rest geometry and by nothing else.** Table-driven, with an influence-derivation counter. Re-derives: a mesh vertex moving; a cage's extent changing; a cage's resolution changing; a joint's rest position moving; a part reparented into a deformer; a part reparented out of one. Does not: posing, scrubbing a parameter, brushing deformation offsets, moving to another keypoint. Carries [concerns/performance.md](../concerns/performance.md). **Wrong build:** re-derives on a pose change, which is a search in the interactive loop and makes scrubbing a parameter cost what a load costs | `test` |
| **INF-4** | **A single rest-vertex drag re-derives that point, not its subtree.** Assert the derivation count after one rest-vertex drag is the number of deformers enclosing that point — one in the unnested case — and does not scale with the subtree's point count. Carries [concerns/performance.md](../concerns/performance.md). **Wrong build:** invalidates the subtree, which makes dragging one vertex of a dense mesh beneath a nested cage feel like a reload | `test` |
| **INF-5** | **Re-derivation is not silent.** Fixtures: edit a mesh vertex beneath a chain; reparent a part into a cage; move a joint's rest position. Assert each structured result names the deformers whose influence re-derived and the parts affected, and that an edit with no such effect reports nothing. Carries [concerns/ux.md](../concerns/ux.md). **Wrong build:** reports nothing, and the trade this model makes — deformation is no longer kept exactly as authored — becomes a thing the rigger discovers rather than a thing they were told | `test` |
| **INF-6** | **Nothing is painted.** No operation writes a per-point influence value, and no interface offers one. Read at review; [INF-1](#e-influence-is-derived-and-never-stored-decided) is the stored-form half. The per-vertex override is `[open]` in the requirement and is **not** assumed here: if one ever arrives, INF-1 and this row are restated to *an absent override means the derived value*, which is additive | `judgment` |
| **INF-7** | **Out-of-extent points and silent re-derivations are observable through a counter.** Install a fixture with points outside a cage's extent and assert the counter is non-zero; one with none and assert it is zero. The model deliberately flags neither to the author, so a counter is the only route by which a bug report could show it happened. Carries [concerns/analytics.md](../concerns/analytics.md) | `test` |

## F. Nesting composes displacements taken from rest coordinates **[proposed]**

Traces to [Nesting composes displacements taken from rest
coordinates](deformation.md#nesting-composes-displacements-taken-from-rest-coordinates-proposed).

| ID | Operation and assertion | How |
|---|---|---|
| **NEST-1** | **Each deformer's contribution is computed from the point's rest coordinates, and the contributions sum.** On `nested-rest-coords`, assert each point's deformed position equals its rest position plus the cage's hand-derived displacement **at that point's rest coordinates** plus the chain's, and not the result of carrying the point through the inner deformer and re-deriving its cell from the deformed position. The fixture's inner displacement is large enough that the two readings differ measurably. **Wrong build:** relocates each point between deformers, which is a search in the frame loop whose cost grows with nesting, and whose result a rigger cannot predict because an outer deformer's effect then depends on what the inner ones happened to do | `test` |
| **NEST-2** | **An outer deformer does not follow art an inner one has moved far across it, and that is the stated cost.** Second fixture of `nested-rest-coords`: a strongly varying outer cage and an inner displacement that crosses it. Assert the outer contribution is the one at the point's **rest** position, hand-derived. The row exists so that a later build "fixing" this fails rather than silently changing every rig authored against it. **Wrong build:** the relocating one, which is a defensible model and is not this one | `test` |
| **NEST-3** | **The order of the sum is fixed by data.** On `nested-order-sensitive`, assert the result equals the hand-derived sum taken **outermost-last** through the ancestor chain — the fixture's contributions differ in their last bits by grouping, so any other direction fails. [DET-4](puppet-acceptance.md#o-composition-is-deterministic-proposed)'s shape. **Wrong build:** sums root-to-leaf, or in whatever order the ancestor walk happens to produce, which agrees with the specified order on two contributions and diverges on three — and three enclosing deformers is a cage over a head with a chain over a strand inside it | `test` |
| **NEST-4** | **No influence derivation happens in the frame loop under nesting.** Assert the influence-derivation counter is zero per frame from the first presented frame, across posing, scrubbing and offset editing, at the deepest legal nesting. Carries [concerns/performance.md](../concerns/performance.md). **Wrong build:** the relocating one again, caught here as a counter rather than as a value | `test` |
| **NEST-5** | **Nested chains sum; neither blends the other's joints.** On `chain-nested` — a chain for a head of hair with a chain per strand inside it, both driven — assert each point's deformed position equals its rest position plus the outer chain's rest-derived displacement plus the inner chain's, hand-derived; that the per-chain joint-contribution counter is **two for each chain** rather than four pooled across both; and that both chains validate and load, since no containment rule forbids a chain inside a chain. **This is the behavioural half of the restated `CHAIN-4`** ([section P](puppet-acceptance.md#p-the-deformation-model-proposed)): summing is deformer stacking and is permitted, blending across the joints of two chains is the weight partition the model refuses. **Wrong build:** pools the joints of both chains into one blend, which is skinning arriving by the back door and which no containment rule can catch, because the tree is identical either way | `test` |

## G. Work is bounded before any of it runs **[proposed]**

Traces to [Work is bounded before any of it
runs](deformation.md#work-is-bounded-before-any-of-it-runs-proposed).

| ID | Operation and assertion | How |
|---|---|---|
| **WORK-1** | **The install bound is a closed-form function of stored counts, checked before any derivation runs.** On `install-work-worst-case`, assert install completes within the declared bound and the operation counter stays inside it; on the variant one past, assert the refusal is a clean load rejection naming the **install-work** limit and not a neighbour, and that the influence-derivation counter is zero at the moment of refusal. Carries [concerns/security.md](../concerns/security.md). **Wrong build:** starts deriving and stops when it has done too much, which is a load that neither failed nor succeeded — the state [I4](../invariants.md#i4-a-load-that-fails-never-replaces-what-is-already-displayed) does not reach and nothing reports. **The limit's figure and its basis are `[open]`** — see [Criteria not written](#criteria-not-written-open) | `test` |
| **WORK-2** | **Per-frame work is `O(points beneath + own control points + joints)`, each term counted separately.** On `cage-fine-few`, `cage-coarse-many`, `chain-short-equal` and `chain-long-equal`, assert each counter moves only with its own term — so a fine cage over a small mesh shows as mostly grid cost rather than being hidden inside a conflated total. Carries [concerns/performance.md](../concerns/performance.md). **Wrong build:** one counter for deformer work, which hides a cage whose grid dominates behind a vertex count that looks small | `test` |
| **WORK-3** | **Cumulative joint transforms are computed once per chain per frame, never per point.** Assert the joint-walk counter per frame equals the chain count and is independent of the points beneath. **Wrong build:** recomputes the prefix per point, which is the obvious implementation and makes the cost the product of joints and points — pleasant on a test strand, useless on real hair | `test` |
| **WORK-4** | **Per frame, influence derivations and heap allocations are zero from the first presented frame**, across posing, scrubbing and offset editing, at the deepest legal nesting — every scratch buffer a nested evaluation needs is sized at install. Carries [concerns/performance.md](../concerns/performance.md). **Wrong build:** sizes a scratch buffer on first use, which is first-use work after frame one | `test` |
| **WORK-5** | **Point-passes — the sum over points of the deformers enclosing each — stay within the committed ceiling, and the stress workload declares its nesting depth.** Scaled from reference to stress by point-passes rather than by vertices alone. Carries [concerns/performance.md](../concerns/performance.md). **Wrong build:** states the ceiling in vertices, which does not bound nesting and goes green while a nested rig gets slower every cycle | `test` |
| **WORK-6** | **Joint references resolve to handles at install.** Assert nothing in the frame loop resolves a joint by identifier; the behavioural half is [JNT-1](#d-a-parameter-drives-one-joints-angle-and-optionally-its-length-decided)'s rename-and-reorder assertion. [I3](../invariants.md#i3-every-reference-in-a-stored-puppet-or-scene-is-by-stable-identifier) | `judgment` |
| **WORK-7** | **Each new load limit has its own just-over fixture, refused by the rule it names.** Table-driven over a cage's rows, its columns, **their product**, joints per chain, deformer nesting depth, and the puppet-wide aggregate of stored deformer binding values. Each fixture clears every neighbouring limit — checked mechanically, as [LIM-1](puppet-acceptance.md#j-load-limits-proposed) requires. **Wrong build:** checks two factors and not the product, which is the unchecked `rows * columns` in a sizing expression that `scripts/allocation-bounded.sh` is being extended to catch. **The figures are owed** — see [Criteria not written](#criteria-not-written-open) — so until they exist these fixtures sit in LIM-1's `OWED` table | `test` |
| **WORK-8** | **A product of two file-derived counts in a sizing expression has its own limit check.** Extend `scripts/allocation-bounded.sh` to flag a multiplication of two file-derived names in a sizing expression unless the product itself appears in a limit check, with a self-test planting the shape. Carries [concerns/security.md](../concerns/security.md) | `script` |
| **WORK-9** | **The generated workloads carry deformers at declared counts, nesting depth, cage resolution and joint counts**, asserted by a counter sharing no code with the generator, and the workload dimension table gains a row for each. Carries [concerns/performance.md](../concerns/performance.md). **Wrong build:** measures every budget against a workload with no deformers, which is the failure that table has already recorded once | `test` |

## H. Nothing degenerate and nothing non-finite reaches geometry **[proposed]**

Traces to [Nothing degenerate and nothing non-finite reaches
geometry](deformation.md#nothing-degenerate-and-nothing-non-finite-reaches-geometry-proposed),
and asserts [I2](../invariants.md#i2-nothing-but-rendered-puppet-content-ever-reaches-the-render-surface).

| ID | Operation and assertion | How |
|---|---|---|
| **DEG-1** | **Each degenerate rest geometry is refused at validation by a named rule, with its own rejected fixture.** Table-driven, one defect per fixture: a cage below two rows; below two columns; a non-finite extent on either axis; a non-positive extent on either axis; a chain below two joints; **two adjacent** joints coincident at rest; a non-finite joint position; a stored length scale that is not finite and positive; a non-finite stored angle. Assert each is refused standalone and through the loader, and that the rejection names the rule that fired. Carries [concerns/security.md](../concerns/security.md). Assert the converse on `chain-folded`: a chain doubling back so that two **non-adjacent** joints coincide is **valid**, loads and evaluates, because arc length stays monotone along the polyline and no divisor is zero. **Wrong build:** lets a degenerate one through, and the derivation divides by a zero cell size or a zero link length at install; or refuses any coincident pair, which turns a legal folded strand into an unopenable file | `test` |
| **DEG-2** | **A deformer whose own transform is not invertible is inert.** On `rigged:cage-singular`, assert the file validates and loads; that the cage contributes exactly zero displacement to every point beneath; that the content beneath draws at rest with respect to **that** deformer while any other enclosing deformer still acts on it; and that nothing non-finite reaches geometry. **Wrong build:** refuses the file — a puppet with one bad transform is then unopenable — or inverts anyway and produces an undefined map that reaches the render surface | `test` |
| **DEG-3** | **Each stated fallback fires, and each is finite by construction.** Table-driven: a deformer whose composed output is non-finite contributes the identity and its content draws undeformed; a point whose deformed position overflows falls back as a vertex already does; a descendant origin passed through an overflowing deformer rests at its authored origin. Assert each fallback by provoking it and reading the resulting geometry, not by reading a flag. **Wrong build:** propagates a non-finite value into the vertex buffer, which is the cliff [I2](../invariants.md#i2-nothing-but-rendered-puppet-content-ever-reaches-the-render-surface) names | `test` |
| **DEG-4** | **Deformer evaluation is finite for every finite file.** Property test over extreme finite angles, composed length-scale products, extrapolation distance beyond a cell, and nested deformers; assert every point, every descendant origin and every composed scale is finite. Carries [concerns/security.md](../concerns/security.md). **Wrong build:** finite at every value a fixture happens to carry, and not in general — which is what a property test finds and a table does not | `test` |
| **DEG-5** | **A deformer binding's stored value count equals what its target implies, in both directions, and a stale binding is skipped before any index is taken.** Fixtures with too many values, too few, and a stale binding whose count disagrees with a resized cage or a shortened chain. Carries [concerns/security.md](../concerns/security.md). **Wrong build:** indexes first and checks after, which is an out-of-bounds read driven by a number in a file traded between strangers | `test` |
| **DEG-6** | **Nothing but rendered puppet content reaches the render surface in any of these states.** A structural assertion over the render surface in each degenerate and each fallback state above. [I2](../invariants.md#i2-nothing-but-rendered-puppet-content-ever-reaches-the-render-surface), [concerns/ux.md](../concerns/ux.md). **Wrong build:** surfaces a warning about the bad deformer where the stream shows it | `test` |

## I. Diagnostics **[proposed]**

Traces to the same section and to
[concerns/analytics.md](../concerns/analytics.md) and [concerns/ops.md](../concerns/ops.md).

| ID | Operation and assertion | How |
|---|---|---|
| **DLOG-1** | **Every deformer install or deformation-operation failure writes a local log entry carrying a cause code from a closed set.** Provoke each cause — cage resolution out of range, a chain below the minimum joint count, a degenerate link, a nesting cycle, an offset count not matching its target — and assert the entry and its code. Carries [concerns/analytics.md](../concerns/analytics.md). **Wrong build:** a free-text message, which no bug report can be grouped by | `test` |
| **DLOG-2** | **The load log line records deformer shape — kind counts, cage resolution, joint counts, nesting depth — by identifier and never by name.** Extends the existing animation-shape entry. Carries [concerns/ops.md](../concerns/ops.md). **Wrong build:** logs node names, which is a rigger's content in a diagnostics file | `test` |

## J. Deleting, dissolving, and what a deformer takes with it **[decided]**

Traces to [Deleting, dissolving, and what a deformer takes with
it](deformation.md#deleting-dissolving-and-what-a-deformer-takes-with-it-decided).

| ID | Operation and assertion | How |
|---|---|---|
| **DDEL-1** | **Delete takes the subtree, behind the confirmed cascade.** On [`rigged:deep`](puppet-acceptance.md#the-fixtures-proposed), delete the outer cage. Assert the report names every part, binding and track removed; that nothing is removed before confirmation; and that declining leaves the serialisation byte-identical. **Wrong build:** a deformer that deletes differently from every other container, which is a rule the rigger has to learn per kind | `test` |
| **DDEL-2** | **Dissolve is a separate operation.** Assert it removes the deformer and its own bindings, reparents its children with their identifiers, transforms and own bindings intact, and names the bindings it discards. Assert the children's evaluated geometry afterwards equals the geometry with that deformer's contribution removed, hand-derived. One undo step, restoring the serialisation exactly. **Wrong build:** no dissolve, so removing an unwanted cage is a way to delete a head of hair; or a dissolve that drops the children's own bindings along with the cage's | `test` |
| **DDEL-3** | **Deleting a joint removes the bindings that target it, names them, and leaves the chain and the art standing.** Assert the art beneath still evaluates, that influence re-derives and is reported ([INF-5](#e-influence-is-derived-and-never-stored-decided)), and that the neighbours whose rest length changed are named ([JNT-7](#d-a-parameter-drives-one-joints-angle-and-optionally-its-length-decided)). **Wrong build:** cascades to the art beneath, which is a deletion the rigger did not ask for | `test` |
| **DDEL-4** | **A chain cannot be reduced below the minimum joint count by an edit.** On a two-joint chain, delete a joint. Assert the operation is **refused at the edit** with a stated reason and the puppet is unchanged. **Wrong build:** permits it and lets the save-time validator reject, so the rigger discovers at save that the work since is unsaveable | `test` |
| **DDEL-5** | **Resizing, deleting or reordering a deformer's own structure reports what it takes and is one undo step.** Table-driven over a cage resolution change, a joint deletion, a joint reorder and a deformer deletion, with bindings, tracks and descendants present. Carries [concerns/ux.md](../concerns/ux.md) | `test` |
| **DDEL-6** | **Every operation an author performs yields a state the save-time validator accepts.** Property test over extremes of brush, relax, mirror, joint insertion and deletion, and resolution change, then run the validator. Carries [concerns/security.md](../concerns/security.md). **Wrong build:** a rigger can build an unsaveable puppet out of legal steps, and finds out at the save | `test` |

## K. Replacement art and a cage above it **[decided]**

Traces to [Replacement art and a cage above it](deformation.md#replacement-art-and-a-cage-above-it-decided).

| ID | Operation and assertion | How |
|---|---|---|
| **RART-1** | **The cage does not move.** On `rigged:replace-art`, assert the replaced part's mesh scales into the new coordinate space as the existing rule defines; that every stored value of the cage — resolution, extent, transform — is byte-identical before and after; and that the **other** child's evaluated deformation is unchanged. **Wrong build:** scales the cage with the child that was replaced, which moves every other child's deformation — and a cage usually covers more than one part | `test` |
| **RART-2** | **The result names every deformer with a point beneath it that now falls outside its extent.** That is what *no longer covers its content* means, since a cage extrapolates rather than clipping and has no visible boundary to judge by eye. Assert the variant whose replacement puts a point past the extent names that cage; the variant that still fits names none; and that a point lying exactly **on** the extent boundary counts as inside, so the report does not fire on art that merely reaches the edge. **Wrong build:** reports nothing, and a rigger whose new art hangs out of the cage finds out by looking; or judges by a bounding box, which fires on art that is inside the extent everywhere it actually has geometry | `test` |

## L. A deformer kind this build does not recognise **[decided]**

Traces to [A deformer kind this build does not
recognise](deformation.md#a-deformer-kind-this-build-does-not-recognise-decided).

| ID | Operation and assertion | How |
|---|---|---|
| **UNK-1** | **Its subtree draws at rest, undeformed.** On `rigged:future-minor-deformer-kind`, assert the part beneath the unknown kind draws; that its evaluated geometry equals its rest geometry under the node transforms, with no displacement from the unknown node; and that the recognised cage enclosing it still acts on it. **Wrong build:** drops the subtree, so on a stream the hair is missing rather than stiff — which is the trade the requirement makes explicitly | `test` |
| **UNK-2** | **The warning on open names the kind and what sits beneath it.** Assert the warning identifies the unrecognised kind and enumerates the nodes beneath it. Carries [concerns/ops.md](../concerns/ops.md). **Wrong build:** a generic *this file is newer* warning, which does not tell the streamer which part of the rig is inert | `test` |
| **UNK-3** | **The unrecognised data round-trips untouched**, byte-identically through load and save. Carries [concerns/ops.md](../concerns/ops.md) | `test` |
| **UNK-4** | **An unrecognised binding kind contributes nothing, with no default and no guess.** On `rigged:future-minor-binding-kind`, assert the evaluated geometry is identical to the same puppet with that binding absent, that nothing is substituted for it, and that it round-trips. **Wrong build:** guesses the nearest known kind, which silently moves geometry by a rule the file never asked for | `test` |
| **UNK-5** | **An unrecognised node kind may contain any kind.** `rigged:future-minor-deformer-kind` carries a part, a composite and a physics node beneath the unknown kind. Assert the file validates and loads with all three present, that each round-trips, and that the containment table declares this answer for the unknown-kind case rather than leaving it to a default — a build with no such declaration fails the check. **Wrong build:** refuses the children, which makes the subtree unloadable and contradicts *draws at rest*: the rule exists so that hair is stiff rather than missing, and a build refusing the subtree has deleted the hair instead | `test` |
| **UNK-6** | **Every node kind and binding kind the format defines has an unfamiliar inhabitant with a stated inert meaning.** Enumerate the kinds; each has a fixture and a stated meaning, so a kind added later cannot arrive without one. Carries [concerns/ops.md](../concerns/ops.md). **Wrong build:** adds a kind with no unfamiliar inhabitant, which [UNK-1](#l-a-deformer-kind-this-build-does-not-recognise-decided) … [UNK-5](#l-a-deformer-kind-this-build-does-not-recognise-decided) would pass by never reaching it | `script` |

## M. The format breaks cleanly **[decided]**

Traces to [The format breaks cleanly](deformation.md#the-format-breaks-cleanly-decided).

| ID | Operation and assertion | How |
|---|---|---|
| **BRK-1** | **A file in the superseded shape is refused by name.** On `superseded-part-deformer`, assert the refusal names which version wrote the file and which this build understands; that nothing opens partially; and that what was already displayed is unchanged ([I4](../invariants.md#i4-a-load-that-fails-never-replaces-what-is-already-displayed)). Carries [concerns/ops.md](../concerns/ops.md). **Wrong build:** a generic parse failure, which sends a rigger looking for a corrupt file rather than an old one | `test` |
| **BRK-2** | **No migration code is written.** No code path converts a superseded version into the current one. Read at review; [BRK-1](#m-the-format-breaks-cleanly-decided) is the behavioural half. **Wrong build:** a partial migration, which produces a file nobody authored and which cannot be told apart from one somebody did | `judgment` |
| **BRK-3** | **The version bumps, and the committed fixture asserts the outcome.** Assert every fixture at the current version declares the new major, and that a file at the superseded major is refused rather than read leniently by the *reader accepts more than the writer emits* rule. **Wrong build:** reads the old shape leniently because most of it still parses, which is a migration written by accident | `test` |

## N. Authoring: the operations that produce a deformation **[proposed]**

Traces to [Authoring: the operations that produce a
deformation](deformation.md#authoring-the-operations-that-produce-a-deformation-proposed).
**Every criterion asserts on the structured result of an operation, on the saved puppet, or on
the accessibility tree — never on an interface's appearance**, which is the position
[authoring-acceptance.md](authoring-acceptance.md#how-to-read-this-decided) takes and what makes
these writable before Studio's layout exists.

| ID | Operation and assertion | How |
|---|---|---|
| **AUTH-1** | **Creating a deformer is one operation and one undo step, and every default it picks is named as a default.** Table-driven over wrapping a selection in a cage and placing a chain's joints. Assert the undo stack grows by one and undo restores the serialisation exactly; that the result names the cage's extent and resolution and the chain's joint spacing, each marked as a default rather than as a choice; and that the placement is inspectable before it commits, with abandoning it changing nothing. **Wrong build:** several undo steps, so undoing a creation leaves half a cage; or silent defaults, so a rigger cannot tell what they chose from what was chosen for them. **A cage's default resolution is `[open]`** — the row asserts the default is named, not its value | `test` |
| **AUTH-2** | **Picking a vertex uses a fixed minimum tolerance with the nearest winning.** On a dense mesh with two vertices closer together than the tolerance, assert a pick between them selects the nearer; that a pick within the tolerance of exactly one selects it; and that no operation requires a pick finer than the tolerance. **Wrong build:** an exact hit test, after which a dense mesh is unusable and the rigger zooms to work. **The figure is not stated** — see [Criteria not written](#criteria-not-written-open) | `test` |
| **AUTH-3** | **One brush, with a radius and a falloff — not two tools.** Assert pencil and brush are one operation differing only in a falloff value; that the falloff set is enumerable; and that each member is a value of one parameter rather than a separate code path. Table-driven over whatever falloff set exists, which is `[open]`. **Wrong build:** two tools, after which a third falloff becomes a third code path and the three drift | `script` |
| **AUTH-4** | **The radius is screen-space; the offsets it produces are mesh-space.** Apply the same stroke at two zoom levels. Assert the screen-space footprint is identical at both and the mesh-space extent touched scales inversely with zoom; assert a drag of a given screen distance writes an offset equal to that distance converted to mesh space, hand-derived from the zoom factor. **Wrong build:** a mesh-space radius, so the brush changes size as the rigger zooms — which is the one thing a brush must not do | `test` |
| **AUTH-5** | **Radius, falloff and strength are named controls exposing their value as text and settable without dragging**, and nothing depends on pressure, tilt or hover. Assert each appears in the accessibility tree with a role and an accessible name, that its value is readable as text, and that it is settable by keyboard with the resulting brush state asserted; assert no input path reads pressure, tilt or hover. Carries [concerns/accessibility.md](../concerns/accessibility.md). **Wrong build:** a canvas gesture as the only route, which makes the brush unusable without a tablet | `test` |
| **AUTH-6** | **A brush never reaches a mesh the rigger did not select.** With two overlapping parts and one selected, stroke across both. Assert only the selected part's vertices changed, and that the per-sample vertex-visit counter is bounded by the selected meshes' vertices and does not grow with the unselected ones. **Wrong build:** brushes what is under the cursor, which edits a mesh the rigger cannot see they touched | `test` |
| **AUTH-7** | **Relax averages toward neighbours at the active keypoint, never toward the rest pose.** On `relax-ugly`, assert the result equals the hand-derived neighbour average taken at the **active keypoint's** positions; that relaxing at a different keypoint gives a different, hand-derived result; and that no vertex moves toward its rest position. **Wrong build:** relaxes toward the rest pose, which undoes the rigger's work rather than tidying it — and looks correct at the neutral keypoint. **Which neighbours, and how far per application, is not stated** — see [Criteria not written](#criteria-not-written-open) | `test` |
| **AUTH-8** | **A stroke is atomic.** Assert the undo stack grows by one however many input samples the stroke contains, and that the retained prior-offset count equals the touched-vertex count rather than the sample count. **Wrong build:** one undo step per sample, so undoing a stroke takes as many presses as the stroke took milliseconds | `test` |
| **AUTH-9** | **Pointer release anywhere ends the stroke, including outside the window**, and the stroke commits. **Wrong build:** a stroke left open when the pointer leaves, which the next click extends | `test` |
| **AUTH-10** | **Escape, focus loss or capture loss cancels the stroke exactly.** Table-driven over the three causes. Assert the serialisation is byte-identical to before the stroke, for **both** the stroked mesh and its mirror, and that the undo stack is unchanged. Carries [concerns/ux.md](../concerns/ux.md). **Wrong build:** cancels the stroked mesh and leaves the mirror written, which is a silent asymmetry the rigger finds much later | `test` |
| **AUTH-11** | **A symmetric stroke finds its partner by computed reflection at stroke time.** Assert no correspondence is written to the file, and that moving the mirror axis between two strokes changes which vertices pair. **Wrong build:** a stored correspondence, which the existing mirror rules rule out and which goes wrong the moment a mesh is edited | `test` |
| **AUTH-12** | **Nothing is silently skipped.** Fixtures: on-axis vertices, an unmatched vertex, an unresolved part, a partner edited since mirroring. Assert the result names the axis used and lists every one of them. Carries [concerns/ux.md](../concerns/ux.md). **Wrong build:** skips what has no partner, so half a rig is mirrored and nothing says which half | `test` |
| **AUTH-13** | **A mirrored chain negates a joint's angle on a bilateral axis and leaves its length scale alone; a mirrored cage reverses column order across the left–right axis and row order across the top–bottom one.** Assert the hand-derived values for each axis; that mirroring across one axis leaves the other's ordering untouched; that a unipolar axis is left alone under the existing mirror rules; and that either reversal maps grid points **onto** grid points, which is [CAGE-1](#b-a-cage-is-a-regular-grid-at-rest-proposed)'s centred extent doing its work. **Wrong build:** negates the length scale too, which reverses a link; or reverses columns for both axes, which is correct on half the rigs anyone tests | `test` |
| **AUTH-14** | **Editing a deformation between keypoints is refused, and the refusal offers the two actions.** Assert nothing is written; that the refusal names the keypoints on either side; that both offered actions exist — move to the nearer, add a keypoint here — and that each produces the stated state; and that **no snapping** happens. **Wrong build:** snaps, which moves the puppet under the rigger's hand mid-gesture; or adds a keypoint silently, which leaves a parameter carrying keypoints nobody meant | `test` |
| **AUTH-15** | **Every stroke, relax, move and symmetric stroke returns a structured result naming the node, the parameter, and the keypoint or the rest pose it wrote**, with each category present and empty rather than absent. Table-driven over the four. Extends [RES-1](authoring-acceptance.md#d-every-compound-edit-reports-what-it-did-decided). Carries [concerns/ux.md](../concerns/ux.md) | `test` |
| **AUTH-16** | **Which of a deformer's own data is being edited follows from its kind.** With a cage selected for editing, assert the registered hit targets are its grid points and not its descendants' vertices; with a chain selected, its joints; with a part selected, its mesh vertices. **Wrong build:** shows the geometry beneath, so the rigger drags a vertex while believing they are moving the cage | `test` |
| **AUTH-17** | **Every pairing of operation, node kind and mode is either available or carries a stated reason.** Enumerate the three-way product; each cell is available or carries a non-empty catalogue reason, so a new operation or a new kind with a blank cell fails. Carries [concerns/ux.md](../concerns/ux.md). **Wrong build:** an operation that is quietly inert on one kind, which the rigger reads as a bug in their rig | `script` |
| **AUTH-18** | **Every hit-test kind a canvas can return is classified — registered, keyboard-walked, or exempt — in one list.** An exhaustive match over the hit-target kind enum compared against the list, so a deformer point or a new gizmo kind cannot ship unclassified and silently inherit the vertex exemption. Assert a cage's grid points and a chain's joints are **exempt** and that brush controls are **registered** chrome rather than covered by the exemption. Carries [concerns/accessibility.md](../concerns/accessibility.md) | `test` |
| **AUTH-19** | A rigger bends a strand of hair with a chain deformer and a face region with a cage, then performs a cage resolution change and a joint deletion and reads both results. **Wrong looks like:** the strand reads as rubber rather than as hair; the strand visibly shortens or pinches at mid-swing; the art overhanging the cage tears at the extent boundary; a result that names a deformer or a binding the rigger cannot locate from what it says; a default they cannot tell apart from a choice they made. **This gate settles what no assertion reaches** — whether the model produces motion a rigger would ship — and [CHN-6](#c-a-chain-deformer-is-parameterised-by-arc-length-proposed), [CHN-9](#c-a-chain-deformer-is-parameterised-by-arc-length-proposed) and [CAGE-4](#b-a-cage-is-a-regular-grid-at-rest-proposed) are the mechanical halves of the first three | `gate` |

## Concern entries carried **[decided]**

The entries in [concerns/](../concerns/) seeded for this model, and where each lands.

| Concern entry | Criteria |
|---|---|
| data — a staleness derivation compares shape, not only count | CAGE-6 |
| data — derived deformation data is absent from the file | INF-1, INF-2 |
| data — an ordered collection whose order is its meaning is exempt by declaration | CHN-1 |
| data — a joint or point edit names every stored value whose meaning depended on it | JNT-7, DDEL-3 |
| performance — per-frame deformer work, each term counted separately | WORK-2, WORK-3 |
| performance — point-passes stay within the committed ceiling | WORK-5 |
| performance — influence derivation at install and on a rest-geometry edit only | INF-3, INF-4, NEST-4, WORK-4 |
| performance — the generated workloads contain deformers at declared dimensions | WORK-9 |
| security — install work bounded by a function of stored counts, checked first | WORK-1 |
| security — degenerate rest geometry refused or inert, never reaching a divisor | DEG-1, DEG-2 |
| security — deformer evaluation finite for every finite file | DEG-3, DEG-4 |
| security — a product of two file-derived counts has its own limit check | WORK-7, WORK-8 |
| security — a binding's value count matches its target, and a stale binding is skipped first | DEG-5, CAGE-6 |
| security — every author operation yields a state the save-time validator accepts | DDEL-6 |
| analytics — a closed set of cause codes for install and operation failures | DLOG-1 |
| analytics — silent re-derivation and out-of-extent points observable by counter | INF-7 |
| ux — an edit changing how a deformer bends something the rigger did not point at names it | INF-5 |
| ux — a brush stroke is atomic and has one declared target | AUTH-8, AUTH-9, AUTH-10, AUTH-15 |
| ux — every operation unavailable on a kind or in a mode carries a reason | AUTH-17 |
| ux — a symmetric stroke or a mirrored deformer names what had no partner | AUTH-12, AUTH-13 |
| ux — resizing, deleting or reordering a deformer's structure reports and is one undo step | DDEL-5, CAGE-7 |
| accessibility — every hit-test kind classified in one list | AUTH-18 |
| accessibility — every brush parameter a named control settable without dragging | AUTH-5 |
| ops — an unfamiliar inhabitant per kind, inert, round-tripping, warned about by name | UNK-1 … UNK-6 |
| ops — each superseded stored shape has a committed fixture refused by name | BRK-1, BRK-3 |
| ops — the load log line records deformer shape by identifier | DLOG-2 |

## Criteria not written **[open]**

Each is a figure or a decision the requirement has not settled, recorded rather than guessed and
routed as requirements work. **No unanswered question of meaning remains**: the ones that blocked
the first pass were settled on 2026-11-29 and their criteria are written. What is below is
arithmetic and judgement nobody has supplied yet, and in each case the row says which criterion
is standing as a shape with its figure owed.

| What could not be written | What it needs |
|---|---|
| **The clamp bounds on a composed length scale.** `[open]` in the requirement, which settles that the clamp is applied after composition, that the bounds must leave headroom above zero, and that the stored rule — *finite and strictly positive* — cannot serve as it, because a product approaching zero collapses a link without ever being invalid. [JNT-5](#d-a-parameter-drives-one-joints-angle-and-optionally-its-length-decided) asserts the ordering and the finiteness and nothing about the bound | A bound at each end, chosen against a real rig, after which JNT-5 gains a just-over case at each |
| **The install-work limit's figure and basis.** `[open]` in [format.md](../format.md#load-limits-proposed), which also says the deformer limits wait on the budget question. [WORK-1](#g-work-is-bounded-before-any-of-it-runs-proposed) and [WORK-7](#g-work-is-bounded-before-any-of-it-runs-proposed) are shapes with their figures owed, and each owed just-over fixture sits in [LIM-1](puppet-acceptance.md#j-load-limits-proposed)'s `OWED` table meanwhile | Whether a puppet may exceed a deformation-work **budget**, and whether exceeding it degrades, warns or refuses; then the limit figures, each with a fixture that clears its neighbours |
| **How much shortening a chain is allowed.** The requirement gives thirteen per cent for the rejected alternative and *stays small* for the chain. [CHN-9](#c-a-chain-deformer-is-parameterised-by-arc-length-proposed) asserts the chain is strictly better and cannot assert an absolute bound | A figure, or an explicit decision that the comparison is the whole claim and no absolute bound is wanted |
| **A cage's default resolution, the vertex-pick tolerance, and relax's neighbourhood and step.** Authoring figures the requirement names without giving. [AUTH-1](#n-authoring-the-operations-that-produce-a-deformation-proposed) asserts a default is named as a default, [AUTH-2](#n-authoring-the-operations-that-produce-a-deformation-proposed) that nearest wins within a tolerance, [AUTH-7](#n-authoring-the-operations-that-produce-a-deformation-proposed) relax's direction. None asserts a value | The figures. The resolution is `[open]` and wants a real rig; the other two are not open, merely unstated |
| **Whether relax also exists as a command over a selection, and whether the local diagnostics report carries a content-free deformation summary.** Both `[open]` | The decisions. The second is a privacy call, and it is the only route by which a bug report could inform the open questions above |
| **Whether a stored per-vertex influence override is added.** `[open]`, and additive if it arrives. [INF-1](#e-influence-is-derived-and-never-stored-decided) and [INF-6](#e-influence-is-derived-and-never-stored-decided) assert today's absence | If it arrives, both are restated to *an absent override means the derived value*. Nothing may assume it, and no criterion here does |
