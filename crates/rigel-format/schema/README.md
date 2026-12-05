# The committed JSON Schema, and where it stops

`docs/format.md`, *Validation*, requires the validator to be runnable against the specification
**without our code**: a JSON Schema for what a schema can express, plus the structural rules it
cannot. These files are the first half. This document is the boundary between them, written down
so that a third party who runs the schema knows exactly what they have and have not checked.

| File | Describes |
|---|---|
| `rigel2d.schema.json` | the `rigel2d.json` archive entry |
| `puppet.schema.json` | the `puppet.json` archive entry |

Both are JSON Schema draft 2020-12, and both describe **format version 3.2**. Neither describes
the archive around them — entry names, compression, ordering and the load limits are the
container's rules and are in `docs/format.md`.

## The boundary

A schema states what one value may be, and what members one object may carry. Everything in the
format that is a **relation between two values** is outside it, and that is most of the
validation list — because most of what makes a puppet invalid is a reference, a count or an
order rather than a shape.

Each rule the validator names, and which side of the line it falls on. The rule names are
`Rule`'s in `../src/validate.rs`, so a rule added there and not here is visible as a missing row.

| Rule | In the schema | Why |
|---|---|---|
| `identifier-zero-reserved` | yes | `entity_identifier` has a minimum of one; the reserved zero is admitted only where a *reference* may be empty |
| `axis-polarity-declared` | yes | the member is required, which is the whole rule: an absence is not the value `unknown` |
| `enumerated-value-known` | partly | every enumerated field carries its list. What a schema cannot express is the **version gate** — an unfamiliar value is legal in a file declaring a later minor, and a schema pinned to 3.2 has no way to say so |
| `unmarked-data` | yes | `additionalProperties: false`, and `unevaluatedProperties: false` on a node, whose members depend on its kind. The same gate applies: a later minor licenses the material |
| `extension-declares-version`, `extension-declares-name` | yes | both are required members of an `x` entry |
| `numbers-finite` | yes | every interpreted number is bounded at the single-precision limits, which is the rule stated rather than approximated: finiteness is judged at the precision evaluation uses, so a value finite as a double and infinite as a single is out of range here too |
| `blend-duration-within-bounds` | yes | a minimum of zero and a maximum of `1.25`, which is the whole rule. The ceiling is arbitrary and bounds a behaviour rather than a resource — a duration above it makes a released animation outlast any stream |
| `response-curve-at-least-two-points` | yes | `minItems: 2` on a curve's `points`, which is the whole rule: fewer is not a function over a domain |
| `cage-resolution-at-least-two` | yes | `rows` and `columns` each carry a minimum of two, which is the whole rule: below it the cell size the install derivation divides by is zero |
| `cage-extent-positive` | partly | `exclusiveMinimum: 0` on both members of a cage's `extent` catches a zero and a negative one. What it cannot catch is the **floor**: the quantity install divides by is the cell size, `extent / (rows − 1)`, measured in single precision — so an extent of `1e-300` is a perfectly positive number whose whole derived grid collapses onto one point. That is an arithmetic relation between the extent and the resolution, which is outside a schema whatever the bound. Its *finite* half is `numbers-finite`'s, above, and the three stay apart because a non-finite extent, a zero one and one that collapses the cells are different defects |
| `chain-at-least-two-joints` | yes | `minItems: 2` on a chain deformer's `joints`, which is the whole rule: one joint bounds no link, so there is nothing to parameterise by arc length |
| `chain-link-above-floor` | no | the distance between two **adjacent** entries of an array, against a floor in single precision. Non-adjacent joints may coincide, so it is not a uniqueness constraint either |
| `joint-length-positive` | partly | a `joint` binding's `length` is `above_zero`, which is exclusive at zero and catches a zero and a negative scale. What it cannot catch is the **floor**: the scale multiplies a rest length the arc-length parameterisation then divides by, so a scale that is positive as a double and zero in single precision collapses the link — and a schema has no bound that says *normal in another precision*. Its *finite* half is `numbers-finite`'s, above, for the reason a cage extent's is: a negative scale and a non-finite one are different defects |
| `joint-length-not-on-a-last-joint` | no | reads the **position** of the joint `target` names within the `joints` of the chain that holds it — a reference followed into another array, and then an index compared against that array's length |
| `binding-target-kind-admits` | no | compares a binding's `kind` with the kind of the entity its `target` names, which is a reference the schema cannot follow. The same wall `cage-binding-declares-its-grid` meets, below |
| `cage-binding-declares-its-grid` | no | whether `grid` belongs on a binding depends on the **kind of the node its `target` names**, which is a reference the schema cannot follow |
| `cage-binding-values-match-its-own-grid` | no | compares the length of each entry of `values` against the product of the two numbers in `grid` — an arithmetic relation between two members |
| `physics-constant-within-range` | lower bounds | `length` and `frequency` above zero, `gravity` and the dampings at or above it. There are no upper bounds — settled 2026-11-30: the stability frontier is a property of the runtime's fixed step, not of the file, so a figure here would pin a rig's validity to a constant invisible from the file. See `docs/format.md`. Pending the integrator-stability sweep, so neither the schema nor the validator states one |
| `identifiers-unique` | no | identifiers are unique across every kind of entity at once, which is a relation over the whole document |
| `identifier-within-high-water-mark` | no | compares each identifier against a value stored elsewhere in the file |
| `tree-acyclic` | no | the tree is a flat array with parent references, so acyclicity is a walk |
| `exactly-one-root` | no | counts the nodes with no parent and compares against what the puppet names |
| `root-is-a-kind-that-contains` | no | reads the root's `kind` through a reference |
| `containment` | no | compares a node's kind with its parent's, through a reference |
| `reference-resolves` | no | every stored reference is an integer the schema cannot follow |
| `keypoints-ordered`, `keyframes-ordered` | no | an order over array elements, not a constraint on one |
| `keypoint-within-declared-range`, `keyframe-within-declared-range` | no | the range is declared by the parameter, elsewhere in the document |
| `exactly-one-neutral-keypoint` | no | a count over a sibling array |
| `one-coordinate-per-axis` | no | compares the length of one array against the length of another — a keypoint's `position`, a keyframe's `value` or a control point's `value` against the `axes` of a parameter, which a track reaches through a reference |
| `one-entry-per-axis` | no | compares the length of one array against the length of another — a channel mapping's `channel` and its `response_curve` against the `axes` of the parameter it reaches through a reference |
| `response-curve-points-ordered` | no | an order over array elements, not a constraint on one |
| `at-most-one-base-driver` | no | counts channel mappings and physics outputs that name one parameter |
| `binding-value-count-agrees-with-stale-mark` | no | compares a count against a mesh reached through a reference, in both directions |
| `at-most-one-track-per-parameter` | no | a uniqueness rule over a referenced value |
| `end-behaviour-declared` | yes | the member is required, which is the whole rule: `docs/format.md` states no default for it, so an animation meeting it absent has nothing to fall back on |
| `bezier-segment-carries-control-points` | no | a member required by the *value* of a sibling member, which this schema expresses nowhere else and which the validator already walks the segment to reach |
| `bezier-control-value-finite` | yes | a control point's values are bounded at the single-precision limits like every other interpreted number |
| `interpolation-opens-a-segment` | no | names a position in an array — the **last** keyframe — which is not a constraint on an element |
| `bezier-control-time-inside-segment` | no | compares a control time against the keyframe after the one carrying it |
| `trigger-events-unique` | no | a uniqueness rule over array elements |
| `opacity-within-range` | yes | `opacity` is bounded at zero and one, which is the whole rule. Its *finite* half is `numbers-finite`'s, above, and the two stay apart because a non-finite opacity and an out-of-range one are different defects |
| `opacity-binding-value-within-range` | yes | an `opacity` binding's `values` are bounded at zero and one by the same definition the node's own field uses, which is the whole rule. What the schema bounds is what the **file states**; the clamp the composition applies to a factor the separable extension completed is not a rule about a stored value and is nowhere here |
| `field-on-a-kind-that-draws-nothing` | partly | the three drawing members appear only on the `part` and `composite` branches, and `unevaluatedProperties: false` on a node is what refuses them elsewhere. Two things the schema cannot say: **which rule** refused it — a reader running it learns that a cage carried an unexpected member, not that the member was an opacity and that a cage draws nothing of its own — and that the rule is **gated on the declared version**, which is the same gate the row for `enumerated-value-known` above names |
| `mask-source-is-a-part` | partly | `source` is a required member, which is the half about an absence. Whether it names a **part**, and whether it names the node carrying it, are references the schema cannot follow |
| `mask-sources-distinct` | no | a uniqueness rule over one member of array elements. `uniqueItems` compares whole entries, which is the reading this rule exists to refuse: two entries differing only in `invert` are distinct items and name one source |
| `never-both-mask-and-masks` | no | a member forbidden by the presence of a sibling. Both are legal where they stand, so neither can be refused there |

**A file this schema accepts is not yet a valid puppet.** It is a file whose *shapes* are right.

## The load limits are not here either

Every size and count the loader trusts is limited, in one place, and checked **before
allocating** — `limits::FIGURES` in `../src/limits.rs`. Some of those would fit a `maxItems`,
and they are deliberately not written here: a limit is enforced against bytes and entries
actually produced, several figures are still provisional, and a second copy in a file nothing
checks would be the drift this project keeps scripts to prevent.

## Where the schema is stricter than this build's reader

Each is a question for `docs/format.md` rather than a decision taken here. They were recorded in
`docs/wip/s2-format.md`, which was deleted when S2 merged — a working document does not outlive
its branch, so `docs/format.md` is the only standing record.

- **`composition_mode` is required.** `docs/format.md` says it is always written, and every
  fixture writes it. The reader defaults it to `sum` when it is absent, which is the lenient
  reading and which no fixture exercises.
- **An `x` entry requires `data`.** `EXT-3` names `version` and `name`; the document names no
  third required member, and the reader requires `data` as well.
- **A node's `kind` is one of the kinds the table in `docs/format.md` declares, and a binding's
  `kind` one of the kinds *A binding* declares, and a `blend_mode` one of the tokens *Opacity
  and blend mode* lists.** That is the rule at version 3.2. A file
  declaring a later minor may carry a value this build has never heard of in any of the three,
  which
  loads and is preserved opaquely (`UNK-1`, `UNK-4`) — so running this schema over such a file
  reports material the format expects it to carry. It is the version gate the row for
  `enumerated-value-known` above already names, reaching the two **kind** fields as much as the
  value fields.

The schema is **not** stricter about extension `data`: its contents are deliberately
unconstrained. *Structured values only, never a string that is executed, resolved or interpreted
as a path or URL* binds what reads the data, not what a file may hold — [I1](../../../docs/invariants.md)
is a promise about our code. `rigged:ext-hostile` is a valid puppet carrying path-, URL- and
command-shaped strings in every string-bearing field, and it must stay one.

## Keeping it from drifting

`../src/validate.rs` carries a unit test holding each object's member list in `puppet.schema.json`
against the key sets in `../src/decode.rs`, which are what the reader accepts. A member added to
one and not the other fails that test rather than being found by whoever runs the schema next
year.

What no test here covers is the schema being *run*: validating a document against it needs a
JSON Schema implementation, and adding one to the locked dependency graph to check a file the
acceptance suite already loads would buy very little. Running it is `VAL-14`'s human gate, where
a person writes a validator from the specification and sees whether they reach the same verdict.
