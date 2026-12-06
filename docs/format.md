# The puppet file

What is in a puppet, how it is encoded, and what a reader must do with it. The requirements this
satisfies are in [requirements/puppet.md](requirements/puppet.md); this is the shape that
satisfies them.

A scene is a separate, much thinner file and is specified in [scene.md](scene.md).

## The container is an archive with a manifest **[proposed]**

A puppet is a zip archive. One entry carries the format version, one carries the whole
structure as JSON, and textures are separate entries. A puppet file's extension is **`.rigel2d`**.

| Entry | Holds |
|---|---|
| `rigel2d.json` | The format name and version, and nothing else |
| `puppet.json` | The node tree — parts, cages, chain deformers, composites and physics — with parameters, bindings, animations, channel mappings, texture records, and the data only Studio acts on |
| `textures/<identifier>.png` | One entry per distinct texture, cropped to its own content |

**Because** the requirement is that a third party can inspect, change and generate a puppet with
ordinary tooling. An archive delivers that literally: `unzip` gives a reader one JSON file a text
editor opens and images any viewer displays. It also delivers the structural requirement that
plain JSON does not — binary payloads addressable without parsing the whole file.

**There is no separate authoring entry.** An earlier draft of this table gave Studio-only data a
payload of its own for the player to skip.
[puppet.md](requirements/puppet.md#one-file-decided) withdraws that and
[decisions.md](decisions.md) carries why. One structural entry is also the stronger form of the
third-party claim: a reader opens one file rather than learning which of two holds what.

What lost, and why, is in [decisions.md](decisions.md).

### The reader accepts more than the writer emits **[proposed]**

**The rules under [Canonical serialisation](#canonical-serialisation-and-where-zip-fights-it-proposed)
bind the writer, not the reader.** A reader accepts an archive that is not canonical — any entry
order, any timestamps, any compression — as long as every entry carrying data is one the entry
table above defines.

**One departure from the canonical form is named because ordinary archivers produce it: a
zero-length `textures/` directory marker is accepted and ignored.** The tolerance depends on two
things — the entry is empty, and the directory is one the entry table names. A marker anywhere
else, or one carrying bytes, is an undefined entry like any other. The marker's compressed size
and compression method are irrelevant, because the entry is never read: one archiver stores it
and another deflates it, and a reader keyed on either refuses the other's puppet. The canonical
writer never emits one.

**Because** a third party must be able to repack a puppet with ordinary tooling, which is the
whole case for an archive, and a specification that promises it while the reader refuses the
result is wrong. [decisions.md](decisions.md) carries what was rejected. The reader's accepted
set is wider than the writer's output, so the two are tested separately.

### The version is readable on its own **[proposed]**

`rigel2d.json` exists so that deciding whether to refuse a file costs one small bounded read,
before any load limit is at risk and before the manifest is parsed. It carries a major and a
minor number and nothing a reader needs to interpret. The current format version is **3.2**.
**The minor is never zero**: `VER-4` needs a fixture at *an earlier version this build
upgrades*, a differing major is refused rather than upgraded, so the upgradeable earlier
version must share the current major — which the first minor of a major has none of. The
same rule held at 1.1 and at 2.1.

**There have been two breaks, and each keeps its own fixture.** A superseded major is refused
for the shape *it* carried, so a fixture belongs to the break that produced it and not to
whichever break was most recent.

| Major | What it carried that no later rule admits | Its fixture |
|---|---|---|
| 1 | A mesh group rather than a [cage](#a-cage-proposed); a chain deformer owned by a part rather than a [node kind of its own](#a-chain-deformer-proposed); a binding without a target kind | `superseded-part-deformer` |
| 2 | A track's `blend_duration`, which became `blend_out_duration` when `blend_in_duration` joined it — see [An animation and its tracks](#an-animation-and-its-tracks-proposed) | `superseded-blend-duration` |

Neither is migrated. There is no code path from any superseded major to the current one, and
there must not be one — **no puppet exists outside this repository's generated fixtures**, which
is what makes a clean break available and what it costs when it stops being true
([requirements/deformation.md](requirements/deformation.md#the-format-breaks-cleanly-decided)).
That second break is the whole price of the rename, and it was taken while the price was a
fixture regeneration rather than a migration path.

| | |
|---|---|
| Major differs | **Refuse**, with a message naming the version. Never open partially |
| Minor is higher than this build knows | **Open, warn, stay editable.** Everything unrecognised is preserved — see below |
| Minor is lower or equal | Open normally |

This is the whole of [the compatibility
rule](requirements/puppet.md#a-build-works-with-what-it-understands-and-preserves-the-rest-decided)
expressed as two numbers. A build must be able to render and save a structure it has no code
for, so *can I render this* and *can I save this* are one question here and not two.

### An unfamiliar value in a field this build knows **[proposed]**

The hard case, and the one that is not extension data. A later minor version may add a value to
an enumerated field the core format already defines — a physics node's `output_source`, a
parameter axis's polarity, a deformation's composition mode, a segment's interpolation, an animation's end behaviour. The
field is one this build interprets; the value is one it has never heard of.

**Every enumerated field the format defines therefore has one more inhabitant than it lists: the
unfamiliar value, carrying the token verbatim.** It is not a parse failure and not a repair.

| | |
|---|---|
| At the **current** version | **Invalid.** A writer at this version had the whole list and used something else, so a typo and an addition are indistinguishable — the same argument that makes unmarked data outside `x` invalid |
| At a **later declared** version | **Loads.** Inert wherever it would have been interpreted, and written back verbatim |

*Inert* is what [requirements/puppet-acceptance.md](requirements/puppet-acceptance.md)'s `EXT-7`
asserts by removal: deleting the material from the file must change no evaluated geometry, no
draw order and no reported entity. So a physics node whose `output_source` is unfamiliar drives
nothing on that axis — it does not fall back to a default, because guessing is the one thing a
build with no code for a value must not do.

**What inert means is stated per field**, because a build with no code for a value must not
guess, and "inert wherever it would have been interpreted" does not say where that is for a
field with a timeline:

| Field | Inert means |
|---|---|
| Interpolation mode | The **track** contributes nothing — not the segment alone. A track that contributes across part of its timeline and vanishes across the rest pops at the boundary, which looks like a bug rather than a missing feature |
| End behaviour | The animation **never starts**. Treating it as loop, hold or release is the guess the rule forbids |
| A node's `kind` | The node and its subtree are **kept and drawn at rest**, not dropped — on a stream, hair that is stiff beats hair that is missing, and the requirement makes that trade explicitly. The node deforms nothing, a recognised deformer enclosing it still acts on it, and **it may contain any kind** while never being the root. The whole entry round-trips untouched |
| A binding's `kind` | The binding **contributes nothing, with no default and no guess** — the kind selects the shape of `values`, so there is no typed binding to build and the entry is carried whole. Substituting the nearest known kind would move geometry by a rule the file never asked for |
| A `blend_mode` | The node is **drawn as `normal`**, and the user is warned on open naming the part. This looks like the guess the rule forbids and is not one: it is behaving as though the field were **absent**, which is what *inert* means and exactly what `EXT-7` tests by removal — *reported entity* there means what the puppet contains, not what the load said about it, so the warning below is not an entity EXT-7 counts. The trade is the one the `kind` row above makes — on a stream, a shaded cheek drawn plainly beats a cheek that is missing |

A trigger's event is not in this table because it is not an enumerated field: it names a scene
event outward, the set of names is open at every version, and a name nothing raises is a normal
puppet — see [a trigger](#an-animation-and-its-tracks-proposed).

**Because** the alternative is a closed enum, and a closed enum forces a reader to choose between
refusing a file a later build wrote and silently substituting a value nobody asked for. The first
breaks [the compatibility rule](requirements/puppet.md#a-build-works-with-what-it-understands-and-preserves-the-rest-decided),
which requires that a structure this build has no code for still renders and saves; the second
corrupts a puppet quietly, which is worse. Carrying the token costs one variant per field.

This is the same shape as extension data under `x` and is gated the same way — on the **declared
version**, never on recognisability. What differs is only that the core format named the field.

### The upgrading save keeps the previous bytes **[proposed]**

When a build opens a file declaring a lower minor and saves it, it writes the file at the current
version and preserves the bytes it read as a sibling file in the same directory, named by
appending `.bak-<major>.<minor>` to the original file name. The suffix is the version the backup
*holds*, not the version written: `hero.rigel2d` upgraded from 3.1 becomes `hero.rigel2d` at 3.2
beside `hero.rigel2d.bak-3.0`. **An `x.0` exists only as the earlier-version fixture `VER-4`
needs** — no build writes one, because *the minor is never zero* binds what this build emits and
not what it can open.

**Because** an upgrade is the one save that cannot be undone by saving again — the previous build
can no longer open what replaced it — and [I7](invariants.md) makes losing the puppet worse than
a bad frame. A sibling rather than a hidden location, because the person has to be able to find
it. It is also what `FILE-2` in [puppet-acceptance.md](requirements/puppet-acceptance.md) means
when it says the directory afterwards holds the puppet "and nothing else but the version-upgrade
backup".

### A save replaces what is at the path **[proposed]**

A save renames the new bytes over the puppet's path. A symlink there becomes a regular file and
its old target is left untouched; the save never writes through a link.

**Because** save and load touch nothing outside the file itself, and a saved file stays workable
if it is moved. [decisions.md](decisions.md) carries what was rejected and the cost.

## Identifiers are integers, not UUIDs **[proposed]**

Every entity carries an unsigned 64-bit integer, unique within the puppet. The puppet records a
high-water mark that never decreases, which is what makes an identifier never reused after a
deletion. Identifier zero is reserved and means *no reference*.

**A mark with nothing left to issue refuses the save**, rather than wrapping or panicking. The
mark comes from the file, not from a count of what this build issued, so a stranger's puppet may
declare it at the maximum — and a tool that treated the mark as its own tally would crash on the
first identifier it tried to issue, on a file it had just accepted.

**Because** the governing requirement is that tools which are not ours can write a valid
puppet. Emitting `1, 2, 3` needs nothing; emitting UUIDs needs a library in every tool that
touches the format. Integers also diff legibly, which matters for a format whose whole case is
that version control and third-party tooling work on it.

UUIDs are the obvious alternative; [decisions.md](decisions.md) carries why they lost.

**The trap this leaves.** Two tools editing one puppet without seeing each other's work can
both allocate from the same high-water mark and produce colliding identifiers. There is no
concurrent-editing story and no merge of divergent copies, so nothing exercises this today —
but a tool that writes a puppet must take the high-water mark from the file it read, never from
a count of what it found.

## Extension data **[proposed]**

Anything outside the core format lives under a reserved `x` key, present on any object, keyed by
the extension's own identifier:

```json
"x": {
  "com.example.wiggle": {
    "version": "1.2",
    "name": "Wiggle Deformer",
    "data": { }
  }
}
```

| Rule | Why |
|---|---|
| `name` is human-readable and is what a user without the extension is shown | The warning on open has to name something a person recognises |
| `data` is structured values only | Never a string that is executed, resolved or interpreted as a path or URL. [I1](invariants.md) |
| A key the core format does not define, outside `x`, is **invalid** | Without this a typo and an extension are indistinguishable and the validator can reject neither |
| `x` survives a save untouched, byte for byte | Including through Live, which writes puppets for channel mappings |

**A puppet that declares it carries data for a named extension does so with an ordinary `x`
entry.** The marker already carries the extension's identifier, the version it expects and a
human-readable name, and the format defines no second mechanism. [I6](invariants.md) permits a
file to declare what it needs and never to install it, so a declaration is exactly this and
nothing more.

The loader therefore keeps the parsed source alongside its typed structures rather than
discarding it. That is a cost paid on every load, and it is the mechanism the whole
preserve-what-you-do-not-understand rule rests on.

## Canonical serialisation, and where zip fights it **[proposed]**

The same puppet must save to the same bytes. JSON is the easy half: keys sorted, no insignificant
whitespace, a fixed number format, UTF-8.

**Ordering is part of the canonical form.** `nodes` is in depth-first preorder, and order among
siblings is draw order — the one thing order is allowed to decide. Every other collection is
ordered by identifier, with these exceptions: keypoints by position, **compared coordinate by
coordinate with the first axis major** — a parameter may declare two axes, so *along their axis*
would name no order for a two-dimensional one, and a writer choosing the other major order
produces a file this one's validator refuses by name (`VAL-4`) rather than a file that loads
with every binding value attached to the wrong keypoint. The comparison is **strict**: two
keypoints at one position are out of order as well, because interpolating between them has no
defined result. Then keyframes
by time, an animation's triggers by event name, because a trigger has no identifier, and **a
chain deformer's `joints`, which are not sorted at all**. **A per-axis list is positional**
and is never sorted either: its entries are matched to the parameter's axes by position, so a
sort would change which axis an entry belongs to. A channel mapping's channels and response
curves and a physics node's `output_source` and `output_scale` are such lists.

**`joints` is the second collection whose order is its meaning rather than a sort.** The order is
the polyline, so a canonical sort by identifier would rewire the chain into a different shape
with every value in the file unchanged — and a rigger inserting a joint mid-chain would find the
rig bend somewhere else on the next save. It is written as authored, like a segment's two control
points below and for the same reason.

**A segment's two control points are not in this list**, and the distinction matters: they are
not *sorted* by anything. The pair is the handle leaving the earlier keyframe and the handle
arriving at the later one, so their order is what each one **means** and a writer stores them as
authored. Sorting them — by time, or by anything else — would silently exchange two different
things.

**A parameter's presentation order is a stored field, not the order of the collection.** The
rigger arranges the parameters and Live presents them that way
([requirements/authoring.md](requirements/authoring.md)), but `parameters` stays in identifier
order like every other collection — otherwise a canonical sort would erase the arrangement, and
a position would start deciding something, which [I3](invariants.md) rules out. The field is a signed
integer, and a negative value is legal; equal and absent values are both legal, ties break by identifier, and a parameter
without one sorts after those with one, so a third-party file presents in a defined order.

**`mappable` is a boolean, absent when true.** Absent therefore means *offered*, which is the
direction that fails safely: an older or third-party puppet hides nothing. A reader that finds
it disagreeing with the puppet's channel mappings does not refuse the file — the effective value
is the flag **or** the presence of a mapping, and
[requirements/puppet.md](requirements/puppet.md) says why.

**A defaulted field is absent when it holds its default.** Without the rule a writer that omits a
default and one that spells it out produce different bytes for the same puppet. The one
deliberate exception is `composition_mode`, the **puppet's** own field, which is always written
even though it holds the only value the format defines. It concerns deformations and transforms
and not tracks, and the reason it is excepted is stated where the field is.

**The rule binds exactly the fields this document gives a default**, and no others — the physics
constants, the puppet's gravity. A field with no stated default is **always written**, even where
its value looks like one: a node's transform carries its rotation and scale whether or not they
are the identity, and a channel mapping carries its `source` whether or not it is empty.

**Because** "omit the default" is only a rule a stranger can follow if the defaults are written
down. Left to each writer's judgement about what looks default-ish, it produces exactly the
divergence it was introduced to prevent — and the divergence is invisible, because both files
load to the same puppet and only the bytes differ. Giving a field a default is therefore a
deliberate act with a cost: it is a statement about the stored form, not a convenience for the
reader.

**The archive is the half that goes wrong**, because a zip writer's defaults are all
non-canonical. Every one of these must be pinned, and a writer that forgets one produces a file
that churns in version control for no reason:

- entry order fixed, sorted by path;
- modification times fixed to 1980-01-01 00:00:00 — the earliest a zip date field expresses, so
  there is no question of it having come from a clock;
- no directory entries;
- compression fixed per entry kind: Deflate for JSON, Stored for PNG. A PNG is already deflated
  inside its own container, and storing it keeps the payload extractable in one step, which is
  what `TOOL-3` rests on. The Deflate level is fixed by the locked dependency set;
- no extra fields, and external attributes pinned to a fixed value, `0644`, which carries no
  umask — an entry written through a Unix version-made-by cannot have none;
- file names UTF-8, with no platform path separators.

The last two are also how a machine's identity leaks into a delivered file, which
[the requirement](requirements/puppet.md#the-same-puppet-saves-to-the-same-bytes-proposed) rules out for
its own reasons.

**These bind the writer.** What a reader accepts is wider; see
[the reader accepts more than the writer emits](#the-reader-accepts-more-than-the-writer-emits-proposed).

**Number spelling is `[open]`.** Nothing here states the textual form a number is written in, so
byte-identical round-tripping can be checked only against our own writer's choices, and a
stranger's writer has no rule to match.

## The node tree **[proposed]**

The kinds of node are **part**, **cage**, **chain deformer**, **composite** and **physics**.
Every node carries an identifier, a name and a local transform; a **part** and a **composite**
also carry an opacity, a blend mode and any masks that restrict them — all three below. What
separates the kinds is what each draws and what each may contain.

**Every angle in a puppet file is in radians** — a node transform's `rotation` and a `joint`
binding's `angle` alike. Settled 2026-12-05, after the render stage found that no document said
so and that the runtime and a test had each picked a different answer.

**Because every angle the runtime already carries is one**, and because the alternative is not a
preference but a reinterpretation: degrees would change what every file already written means,
silently, by a factor of about fifty-seven. A reader who finds radians in a hand-editable file
surprising is reading the right field — the file is a wire format with a canonical writer, not a
place to author numbers by hand, and a friendlier unit at the boundary is Studio's to offer.

**What a kind may contain is a property of the kind, declared in one table**, and the validator
reads that table rather than carrying rules that name kinds.

| Kind | Stored `kind` | Draws | May contain | Deforms what is beneath it |
|---|---|---|---|---|
| Part | `part` | A mesh with a texture | Nothing — a part is a leaf | No |
| Cage | `cage` | Nothing of its own | Any kind | With a grid of points |
| Chain deformer | `chain_deformer` | Nothing of its own | Any kind, but **never the root** | Along a sequence of joints |
| Composite | `composite` | Its children, to an offscreen buffer | Any kind | No |
| Physics | `physics` | Nothing | Physics only | No |
| *Unfamiliar* | anything else | Nothing of its own | Any kind, but **never the root** | No — it is inert |

**The unfamiliar inhabitant is a declared row, not a default.** `UNK-5` requires the answer to
be stated: a build that leaves it to a fallback passes by accident and the next reader cannot
tell which it did. It may contain any kind so that its subtree stays loadable, and it may not be
the root because a file whose whole tree this build cannot interpret has nothing to draw.

**The stored token is part of the wire contract**, unlike a rejection's rule name, which is
local output and never travels in a file. A third-party writer has to spell these exactly, so
they are stated here rather than left to be read off this repository's fixtures.

**The deformer kinds are two rows, not one row with a mode.** The tree a rigger reads shows two
things, and a validator and a deletion cascade that reason over kind would otherwise need an
exception for the one kind that means two things — which is what the per-kind declaration exists
to avoid ([requirements/deformation.md](requirements/deformation.md#there-are-two-deformer-node-kinds-and-the-tree-shows-two-decided)).

**Because** a containment rule spelled out in code has to be found and edited by whoever adds a
kind, and whoever forgets leaves a kind that may contain anything. A table turns that
omission into a missing row, which a check can refuse. It is the same shape as the
constitutive-or-incidental declaration carried per reference kind, and exists for the same reason
([requirements/puppet.md](requirements/puppet.md#deletion-is-report-then-a-confirmed-cascade-decided)):
a kind added later arrives with a stated answer instead of inheriting a default nobody chose.

**The tree is stored as a flat `nodes` array, each node carrying `parent`, with a top-level
`root` naming one node.** **Because** a nested tree cannot express a cycle or a second root, so
the acyclicity and one-root rules in [Validation](#validation-proposed) would have nothing to
reject and no file could carry the defect. Containment becomes a reference by identifier, which
is what [I3](invariants.md) asks for anyway.

**The root is a cage or a composite.** A chain deformer may not be the root: it bends geometry
along a line, and a puppet-wide one deforms everything by a rule nobody can mean. A cage may,
because an undeformed cage is the plain container art sits in under a shared transform, which is
the job the kind it replaced was doing as the root already. **Because** adding artwork to
a configured puppet must preserve its configuration
([requirements/puppet.md](requirements/puppet.md#one-file-decided)), and a puppet rooted at a part
would have to be re-rooted the moment a second part arrived. Refusing the one-node case costs a
rigger nothing and removes a re-rooting path from every import.

**Physics containing only physics is what keeps a deletion cascade off artwork.** A pendulum
chain is an ordinary subtree, so nesting supplies it with no new mechanism; and because no part
can sit beneath a physics node, no cascade that reaches one can reach a part through it.

### Opacity and blend mode **[proposed]**

Added at minor **3.2**. A part and a composite each carry an `opacity` and a `blend_mode`;
[requirements/puppet.md](requirements/puppet.md#a-part-carries-an-opacity-and-a-blend-mode-decided)
owns what they mean, and this says how they are stored and what the validator refuses.

| Field | Stored | Absent means |
|---|---|---|
| `opacity` | A number, finite, at or above zero and at or below one | Fully opaque |
| `blend_mode` | One of `normal`, `multiply`, `screen` | `normal` |

**Absence is the stored form of the default, and no flag sits beside it** — the rule a `joint`
binding's `length` already follows, so a state has exactly one stored form and cannot contradict
itself. The canonical writer therefore omits a field at its default, while the reader accepts it
written out, which is the asymmetry
[The reader accepts more than the writer emits](#the-reader-accepts-more-than-the-writer-emits-proposed)
already sets out.

**The stored tokens are part of the wire contract**, as the node kinds are: a third-party writer
spells them exactly as written above.

**Neither field is on a cage, a chain deformer or a physics node.** Those draw nothing of their
own, so an opacity on one would have to mean *everything beneath it*, which is the composite's
job and is a different thing — a group composited once, rather than each descendant faded
separately. Giving a deformer an opacity would offer two spellings of one intent and make the
cheaper-looking one wrong.

### Masks **[proposed]**

A part or a composite carries `masks`, an array. Each entry carries a `source` — the identifier
of the **part** whose evaluated geometry restricts — and `invert`, written only when true.

| Field | Stored | Absent means |
|---|---|---|
| `source` | The identifier of a part | Required; its absence is a defect |
| `invert` | `true` | Not inverted |

**The array replaces the single `mask` field, and this stays a minor rather than a break.** The
reader accepts a 3.1 file's `mask` and reads it as a one-entry array that is not inverted; the
canonical writer emits only `masks`. That is the documented asymmetry again, and it means no file
this build can read becomes unreadable. What a 3.1 build makes of a 3.2 file is governed by
[the compatibility rule](requirements/puppet.md#a-build-works-with-what-it-understands-and-preserves-the-rest-decided)
like any other minor: it opens, warns naming what it does not understand, preserves the array
untouched, and draws the node unmasked.

**What may be masked is wider than what may mask**: the target is the node carrying the array, a
part or a composite, while a `source` names a part. [Validation](#validation-proposed) carries the
rule and what a rejection names.

**Several entries union** and the order of the array does not matter to the result — so the
canonical writer sorts them by `source`, as it sorts every other collection, and a reordering is
not a different puppet.

### A part's mesh **[proposed]**

A part carries no deformer of its own. The field that used to hold one is gone at major 2, and the
art a chain used to bend sits beneath a chain deformer node instead — which is what lets a
strand drawn as two parts share one chain.

A part's mesh carries `vertices`, `uvs` and `triangles`. **`uvs` are in the texture's authored
pixel space**, not the cropped bitmap's. That is the statement about texture coordinates that
makes the paragraph on cropping in [Textures](#textures-proposed) do its work: the runtime
reconstructs the authored space from the crop rectangle and the authored dimensions, and these
coordinates are what it reconstructs it for.

### A cage **[proposed]**

A cage carries `rows`, `columns` and an `extent` — a width and a height in the cage's own node
space. **Its rest points are not stored.** They are regular by construction: evenly spaced across
the extent and **centred on the node's origin**, derived from those three numbers, and the node's own transform is what positions,
rotates and scales them.

**Points are indexed row-major**, and that index is what a deformation binding on a cage stores
values against. The index is stable under every edit to anything beneath the cage, which is the
property the stored form is chosen for — a point count derived from the tree would not have it
([requirements/deformation.md](requirements/deformation.md#why-not-expose-the-vertices-of-every-mesh-beneath-instead-decided)).

**Nothing stores how a point beneath the cage maps into it.** Each such point's cell and its
bilinear coordinates within that cell are derived from rest geometry at install
([Install derivation](evaluation.md#install-derivation-proposed)), so the file carries nothing that could
disagree with the geometry it describes. A cage's stored size does not grow with what sits
beneath it.

`rows` and `columns` are each at least 2 — one cell — and `extent` is finite and strictly
positive on both axes. Below either, the cell size a point is located against is zero and the
derivation divides by it.

### A chain deformer **[proposed]**

A chain deformer carries `joints`, an ordered array. Each joint carries an `id` and a `position`,
its rest position in the chain's own node space. Adjacent joints bound a **link**, and a joint's
length is the rest length of the link that leaves it — so the last joint has none, and nothing
stores a length.

**`joints` is in authored order and is never sorted.** It is the exception to the
identifier-ordering rule in
[Canonical serialisation](#canonical-serialisation-and-where-zip-fights-it-proposed), and the
reason is that the order *is* the polyline: sorting it by identifier would rewire the chain into
a different shape while every value in the file stayed the same. A joint still carries an
identifier, because that is what a binding names it by.

**Nothing stores per-point influence**, for the reason a cage stores no mapping. A point's
position along the chain in rest arc length is derived at install.

A chain carries at least 2 joints, every `position` is finite, and **every link is above the
floor**: adjacent joints lie far enough apart that the link length is a *normal* positive
number in the evaluation precision, which is what keeps its reciprocal finite — arc-length
parameterisation divides by it. **Not an equality against zero**: a link of `1e-300` is
finite, positive and not coincident, and its reciprocal overflows, so a rule written as
coincidence is evadable in a different spelling by a stranger's writer. A link too short to
have been *meant* is Studio's warning, not the validator's — the split this format already
makes for the physics frontier.

## A physics node **[proposed]**

One node is one anchor and one bob; a chain is nesting, so every constant here is **per node**.
The parameterisation is inochi2d's, pruned — what was taken, what was dropped, and the evidence
for each is in
[research/2026-11-27-physics-parameterisation.md](research/2026-11-27-physics-parameterisation.md).

| Field | Meaning | Unit | Default |
|---|---|---|---|
| `length` | Rest distance from the anchor to the bob | puppet pixels | 100 |
| `gravity` | Multiplier on the puppet's gravity; zero turns it off for this node alone | ratio | 1.0 |
| `frequency` | Resonant frequency of the restoring spring — the stiffness knob | Hz | 1.0 |
| `angle_damping` | Damping of swinging motion | ratio | 0.5 |
| `length_damping` | Damping of stretch | ratio | 0.5 |
| `output` | The parameter this node drives, or the reserved zero for none | identifier | 0 |
| `output_source` | Per axis of that parameter, which simulated quantity drives it — `angle`, `length`, `x` or `y` | enum, per axis | `angle` |
| `output_scale` | Gain from that quantity onto that axis | ratio, per axis | 1.0 |

**The puppet carries one gravity**, a magnitude along puppet-down, which every node's `gravity`
multiplies. It defaults to `1.0`, matching the per-node multiplier's default, and is absent when
it holds that, by [the stored-form rule](#canonical-serialisation-and-where-zip-fights-it-proposed).
**Because** a rigger sets the world once and then says only which strands are heavy;
and because one field at zero stops every pendulum in the puppet, which is what makes a physics
problem bisectable. A direction, and wind, are what a later minor version adds if they are ever
wanted.

**The arm rests along the node's own down-axis, so a pendulum's neutral direction is simply the
node's own rotation.** There is no neutral-angle field: every node already carries a local
transform, and a rigger already has a gizmo for it. The restoring spring pulls the arm back to
that direction, gravity pulls it toward puppet-down, and where the two disagree the pendulum
rests between them.

**This is what makes a spike.** Set `gravity` to zero and the node returns exactly to the
direction it was authored at — springing when its anchor moves, settling back where it started.
Short hair, spikes, antennae, anything meant to read as stiff. Leave `gravity` at one with the
node unrotated and the same model is ordinary long hair. Two rigging cases, one model, one knob
between them, which is why neither gets a mode of its own. If decoupling the rest direction from
the node's orientation is ever actually wanted, that is a field a later minor version adds.

**There is one model, a spring pendulum.** inochi2d also stores a rigid-pendulum switch, and its
rigid model ignores `frequency` and `length_damping` — a control that silently disables two
others, which is the clearest beginner trap in either incumbent's field set. A high `frequency`
approximates the rigid case closely enough.

**Both dampings are stored, although a hair rig rarely wants stretch.** Whether a rigger sees one
damping or two is Studio's question, and Studio may derive the radial one from the tangential
one. Whether the file carries both is this document's, and it carries both: removing a stored
field later is a format break, while hiding one in the editor is not.

### What the simulation drives **[proposed]**

Two outputs, and the first is what makes a chain work with no chain mechanism in the format.

- **The node's own transform is displaced** — rotated about its anchor by the bob's angle, and
  translated along the arm by the difference between the current length and `length`. A child
  physics node therefore hangs from a parent that is already swinging, which is the whole of
  chaining ([evaluation.md](evaluation.md)).
- **One parameter may be driven.** Each axis of that parameter names the quantity that drives it
  and the gain onto it. inochi2d spends an enum on the four orderings of angle, length, x and y;
  naming the source per axis covers every ordering, covers a one-dimensional parameter without a
  special case, and does not grow when a fifth quantity is wanted.

**Lower bounds are declared; no constant carries an upper one.** The validator requires `length`
and `frequency` above zero, `gravity` and both dampings at or above zero, and every value finite,
and nothing above that. Settled 2026-11-30 by the integrator-stability sweep this section had
been left open for, which answered the question by moving it: the frontier is real, and it
belongs to the runtime rather than to the file.

*What was measured, and how.* One pendulum, unrotated so that gravity acts along its arm and its
resting place has a closed form — gravity over the spring's stiffness, which is the square of
`2π·frequency`. Twenty seconds of frames at a sixtieth of a second each, with the settled stretch
compared against that closed form; frequency, damping, length and gravity swept in turn, each
across the representable range. The sweep is
`a_pendulum_settles_where_its_closed_form_says_below_the_frontier` and
`past_the_frontier_the_simulation_stays_bounded_and_repeatable`, both in
`crates/rigel-runtime/src/physics.rs`, so the figures below are
re-derived on every run rather than recorded once here.

| Swept | Where the simulation stops tracking the closed form |
|---|---|
| **Frequency**, undamped | about 76 Hz |
| **Frequency**, at the default damping | between 46 and 48 Hz |
| **Damping × frequency** | about 38 |
| **Length** | nowhere. Bounded below by the bob-distance clamp, where the sag would exceed three times `length`, and above at about 10⁷ puppet pixels, where a sag is finer than the last bit of the arm it sits on |
| **Gravity** | nowhere. Bounded by the bob-distance clamp |

**Each frontier is a property of the runtime's fixed step and not of the file.** Both are the
condition that one step of an explicitly damped spring not overshoot — `2π·f·h < 2` for the
spring and `2ζ·2π·f·h < 2` for the damping — so every figure above moves when the step does. A
figure like that written into the validator would make a file's validity depend on a runtime
constant nobody can see from the file, and a rig that loaded on one build would be refused by
the next. What a frontier is good for is a **warning in Studio**, where the rigger can see the
knob they are turning.

**Past the frontier the simulation is bounded, finite and repeatable rather than right**, which
is what makes declining an upper bound safe and is asserted to the float limit by
`past_the_frontier_the_simulation_stays_bounded_and_repeatable`. The runtime bounds the simulation itself rather than trusting the constants:
see [evaluation.md](evaluation.md#physics-cannot-run-away-proposed). A constant outside any range
we would have set produces an ugly rig, not a crash — which is what the open question turned out
to have been about.

## An animation and its tracks **[proposed]**

**An animation stores its tracks as a list, each naming the parameter it drives**, and two
tracks naming one parameter is a validation failure rather than a shape the format cannot
express. The alternative — keying the collection by parameter identifier, which makes the
duplicate inexpressible and needs no rule — loses on legibility: it makes the identifier serve as
both key and reference, and a third party reading the JSON is the case this format exists to
serve.

A track carries **two blend durations**: a **`blend_in_duration`**, over which it reaches full
strength after entering the sum, and a **`blend_out_duration`**, over which it falls to nothing
after leaving. [security.md](concerns/security.md), by way of `VAL-26`, requires a track's
keyframe times, values and blend durations to be validated, and nothing defined them until here.

**Two numbers and not one**, because a track released at the end of a long fade-in would
otherwise ramp down over the duration it ramped up with — an authoring constraint nobody asked
for. **Both are always written, even at zero.** *Absent is zero* is what a **reader** does with
a field a stranger's writer left out; it is not a licence for ours to omit one, because
[Canonical serialisation](#canonical-serialisation-and-where-zip-fights-it-proposed) binds omit-when-default to exactly
the fields this document gives a default, and these are not among them.

**A file carrying the old spelling meets no rule at the current major** and is refused as
unmarked core data rather than migrated;
[the version section](#the-version-is-readable-on-its-own-proposed) carries that break and what
it cost. An unqualified name sitting beside a qualified one would have been free, and is what
this format cannot afford: a third party reading the JSON is the case it exists to serve.

**A track composes additively and carries no field that says so.** Its contribution is a
keyframe-curve value less the parameter's neutral keypoint, summed with the parameter's base
driver and every other track in the order [evaluation.md](evaluation.md#the-order-of-the-sum-is-fixed-by-data-proposed)
fixes. A replacing mode, if a case ever appears that addition cannot express, is a later
addition where **absent means additive** — so no file written today has to change.

**A keyframe stores an absolute value, the way a keypoint does, and never a contribution.**
**Because** the alternative breaks four things at once: a track resting at the neutral pose would
add the neutral value on top of its base driver and shove the puppet permanently off-pose; a
rigger scrubbing to author a pose sees absolute values everywhere else in Studio; imported
Cubism curves are absolute and would need converting; and the rule that a track's keyframe
values sit inside its parameter's range would stop making sense, because a contribution's
natural range is not the parameter's.

### How a segment interpolates **[proposed]**

**A track's keyframes are ordered by time, and each segment between adjacent keyframes carries its own
interpolation mode**: linear, stepped (holds the earlier value until the later keyframe),
inverse stepped (takes the later value immediately) or Bézier (a cubic through control points).
The modes are Cubism's own, because importing animation that already exists is a case this
project serves — stepped is how discrete state swaps are expressed, and Bézier is what lets a
rigger author smooth motion without baking a keyframe per frame. **Per segment, not per track**,
because the corpus mixes modes within one track and a format that cannot say so cannot import one.

**The mode is stored on the earlier keyframe of its segment, and the last keyframe carries none.
Linear is the absent form**, so a linear track stores no modes at all. Storing a mode by
position is the trap this project already has an entry for: inserting or deleting a keyframe
must carry each segment's mode — and any preserved material a build does not understand — with
the right segment.

**A Bézier segment stores its control points on the segment's earlier keyframe, as
`control_points`: two entries, each shaped like a keyframe (a time and a `value`).** Their times
lie inside the segment, **endpoints included** — the closed interval, which is what makes the
degenerate segment, with a control point on an endpoint, legal. Outside, the curve stops being a function of time: the solve has several
roots and the iteration can leave the segment. Cubism guarantees this; a stranger's writer need
not, so the validator checks it, along with every control value being finite
([Validation](#validation-proposed)). How the curve is solved is in
[evaluation.md](evaluation.md#a-tracks-value-at-a-time-proposed).

### How an animation ends **[proposed]**

**An animation declares what happens at its last keyframe**: it loops (restarts), holds (keeps
contributing its final values until stopped), or releases (stops contributing, blending out over
**each track's own `blend_out_duration`** — so tracks within one animation may release at
different rates, deliberately). It is written
always, because no default is stated for it. **It is not a
type field**: looping is not a different kind of animation, it is one of the answers to the
question of what happens at the end, and that is the thing that actually differs between a
breathing idle, a one-off emote and a state a puppet moves into and stays in.

**What `blend_out_duration` is measured from: the moment the track leaves the sum.** One clock,
started by whichever thing released the track — the playhead reaching the last keyframe under
the `release` end behaviour, or a clearing event, whichever comes first. The ramp is a function
of how long ago the release began and of nothing else, and the playhead goes on running under
the animation's own end behaviour throughout: **a release changes a track's weight, never its
values.**

**This section was standing behind
[evaluation.md](evaluation.md#a-track-adds-to-its-parameter-proposed)**, which already says it —
*the factor is keyed to the moment a track enters or leaves the sum and never to the playhead* —
and settles it for the same reason the question is asked here. Keying to the playhead is not
available as an answer, because a clearing event releases a **looping** animation too, and a
loop has no region past its end for a playhead to measure into.

**The release at the last keyframe is the case where the two coincide**, which is why a build
measuring `playhead − length` is right there and needs no clock of its own: the release began
when the playhead reached the length, so the distance past it *is* the elapsed time. The
clearing-event release is the one that needs a clock, because it starts at a playhead position
nothing else records.

**A release that has begun is never restarted**, so an animation cleared mid-play and then
reaching its last keyframe goes on with the blend it already started. It stops being played once
the slowest of its tracks has finished blending — the same instant as `length + release_tail`
only when the end behaviour is what released it.

**A stop is not a release and still takes effect at once** (`END-2`): releasing is what an end
behaviour and a clearing event do, and stopping is what a person does.

### A trigger **[proposed]**

**An animation carries a list of triggers, and a trigger carries one thing: the name of the scene
event it waits for, stored as `{"event": "<name>"}`.** It names no target, because the animation that owns it is the target, and
no command, because the command is always *start*. *On load* and *source lost* are the
events a use has been named for; the set of names is open, because a plugin may one day raise
its own.

**Because the shape enforces the scope.** A trigger that cannot name another animation cannot
sequence one, so the state machine this project ruled out is structurally inexpressible rather
than forbidden by a sentence somebody later reads as advice. It also leaves no enumerated field
beyond the event name and no unfamiliar-value question beyond it.

**The name is outward, like a channel's.** [I3](invariants.md) binds references to what the file
contains; a scene event is raised by a scene the puppet has never met, so a shared name is the
only thing the two ends can agree on. **An unrecognised name never fires and is never a
validation failure**, at any version — the scene that raises it may not be loaded, or the plugin
not installed — and the other triggers on that animation are unaffected. Matching a name
against the events raised is a lookup, not evaluation, so [I1](invariants.md) is untouched. What
would cross the line is a condition, a comparison, a delay expression or a free string looked up
at run time, and a trigger has no field for any of them.

**A trigger carries no identifier, and that is deliberate.** Nothing refers to a trigger —
it is reached only through the animation that owns it, and deleting that animation takes its
triggers with it — so an identifier would be a value nothing resolves and
[I3](invariants.md) would have to bind for no purpose. Canonically, an animation's triggers are
ordered by event name — established by the writer, like every other ordered collection, so a
puppet assembled in memory saves canonically rather than depending on how it was read — and **one animation naming one event twice is invalid**: the second says
nothing the first did not, and this format refuses meaningless duplication wherever a reader
would have to decide what it meant.

**A trigger only starts; stopping is a rule outside the format.** An animation started by an
event that can clear is **released when it clears**, so *source regained* needs no trigger of its
own and a fallback idle never outlives the loss it answers. *On load* does not clear, so what it
starts runs to its end behaviour. No field stores any of this: the rule belongs to the event, not
to the trigger, and
[performing.md](requirements/performing.md#an-animation-is-started-by-a-trigger-and-triggers-are-puppet-data-proposed)
carries the argument.

**A scene event carries no payload**, so a puppet file cannot learn which trackers or ports a person
has. That is a property of the event the scene raises rather than of anything stored.

**`composition_mode` is the puppet's field and is always written, even though it holds the only
value the format defines.** It is the single exception to the absent-when-default rule, and
deliberate: a mode added in a later version must not change how a puppet authored before it
composes. It concerns deformations and transforms, not tracks. Further modes are [what the format
does not define yet](#what-the-format-does-not-define-yet-proposed), which owns that question.

## Textures **[proposed]**

One archive entry per distinct texture, PNG, cropped to its own content. PNG because it is
lossless, carries the alpha channel this project is built around, and is readable by everything.

**Cropping must not move anything.** A part's mesh coordinates are in the artwork's authored
space, not in the cropped bitmap's. The texture record therefore carries the crop rectangle and
the authored dimensions, and the runtime reconstructs the authored space on load. Getting this
wrong shifts every mesh built on that texture, and it would do so silently.

This is also what makes the
[dimension-change remap](requirements/puppet.md#adding-artwork-when-the-art-and-the-rig-disagree-proposed)
well-defined: a deformation is an offset in the authored space, so replacing artwork at a
different size is a scaling of a space the file already names.

How textures reach the GPU is not this document's concern and is deliberately not visible here —
see [runtime.md](runtime.md).

## A channel mapping **[proposed]**

A mapping stores the identifier of the parameter it feeds, and **per axis of that parameter, a
channel's name and a response curve**. It may also name a source, and that field is empty in
almost every puppet. See
[performing.md](requirements/performing.md#channels-have-default-names-and-those-names-are-what-travels-proposed).

**Per axis, because a curve takes one number to one number and a parameter may declare two.**
A mapping carrying one of each could drive only one axis, and *every parameter carrying at most
one base driver* — below, under [Validation](#validation-proposed) — forbids a second mapping
alongside it, so the remaining axis had nothing that could reach it: **a two-dimensional
parameter was not drivable from a tracker at all**, which is the case two-dimensional parameters
exist for. The shape is the one a physics node already uses for the other base driver the format
defines — `output_source` and `output_scale`, one entry each per axis of the parameter it drives
— so this is the format's existing answer to its own problem rather than a new idea. *At most
one base driver per parameter* is unchanged: one mapping still covers the whole parameter.

The alternative considered and rejected was moving the driver into the parameter's axis, so that
two drivers on one axis become unrepresentable. It is the better shape in the abstract and it
does not pay: physics drives per axis from the node, so the validation rule survives unless
physics inverts too, which reopens the deletion cascade and the rest of the node-side design.

**One entry per axis in each list, and anything else refused** — `one-entry-per-axis`, a
*sibling* of the coordinate rule rather than the same rule. `one-coordinate-per-axis` is about a
coordinate, a number in the parameter's own space, which is why one rule covers a keypoint's
position, a keyframe's value and a control point's value alike; a channel's name is neither a
number nor in that space. The two lists are positional, like a keypoint's coordinates: **never
sorted**, since position *is* which axis an entry belongs to.

**The source is one per mapping, not one per axis.** Taking two axes of one parameter from two
different sources is the niche case of a niche case — renaming a channel is already *an
experiment rather than a setup*
([performing.md](requirements/performing.md#channels-have-default-names-and-those-names-are-what-travels-proposed))
— and the field is cheap to split later if anything ever asks.

**A response curve carries at least two points, ascending strictly by input.** Fewer is not a
function over a domain, and two points at one input have no defined value between them — the
rule a parameter's keypoints already take along an axis. `response-curve-at-least-two-points`
and `response-curve-points-ordered`. Settled 2026-11-29; before that the validator required only
that each pair be finite, and the runtime sorted the points at load because nothing said a
writer ordered them, which silently turned a curve the rigger cannot have meant into one nobody
could see in the file.

**Between its stored points a curve is linear, and outside them it holds its first and last
value** — the rule a track already takes before its first keyframe
([evaluation.md](evaluation.md#1-input-proposed)).

**A channel is referenced by name, which is outside what [I3](invariants.md) binds rather than
an exception to it.** Everything *inside* a puppet is referenced by identifier; a channel is not
inside the puppet. It is supplied by a source the puppet has never met, on a machine the rigger
has never seen, and a shared name is the only thing the two ends can agree on in advance. That
is why the channel vocabulary is Rigel2D's own rather than a tracker's — the name *is* the
contract, and the requirement that mappings travel with the puppet rests on it entirely.

**The curve's input domain is the normalised channel, not raw values**, which is what makes a
delivered mapping behave on someone else's face. Normalisation itself is *not* in the puppet —
it is per machine and belongs to Live's configuration, for the reasons in
[performing.md](requirements/performing.md#normalisation-is-the-recipients-shaping-is-the-riggers-proposed).
A format that stored it would be storing the rigger's webcam.

Names resolve to handles when a source connects, so nothing resolves by name in the frame loop
([evaluation.md](evaluation.md)).

## A binding **[proposed]**

A binding carries the `parameter` it reads, a `kind`, a `target`, `values` — one entry per
keypoint of that parameter — and a `stale` mark written only when set.

**One binding targets one thing.** The kind says what the target is and what an entry of `values`
holds:

| Kind | Target | One entry of `values` |
|---|---|---|
| `transform` | A node | A translation, a rotation and a scale |
| `deformation` | A node that owns points — a part, or a cage | One offset per point the target owns |
| `opacity` | A node that draws — a part, or a composite | One opacity |
| `joint` | A **joint** of a chain deformer | `angle`, always written; and `length`, a scale on the link, written **only when the author drives one** — its absence *is* the stored form of *not driven*, and there is no flag beside it |

**A `joint` binding names one joint, not a chain.** A binding over a whole chain would carry a
value per joint per keypoint and could match them to joints only by position in a list, which is
a stored reference by position and is what [I3](invariants.md) forbids — insert a joint and every
angle silently moves to its neighbour. Several driven joints on one chain are several bindings,
and they compose under the rule that sums the bindings on a thing in ascending binding
identifier.

**There is no stored flag for whether a joint's length is drivable.** It is drivable when a
binding drives it, which gives the state exactly one stored form; a flag and a binding together
would admit two states that contradict each other.

**A `length` is a scale on the rest length**, finite and strictly positive. It composes by
multiplication and an angle composes by addition, so a contribution that changes nothing is `1`
for a length and `0` for an angle — the carve-out
[evaluation.md](evaluation.md#4-composition-is-additive-and-the-order-of-every-sum-is-fixed-proposed)
already makes for scale, for the same reason. A negative scale reverses a link, which nothing
wants and which the mirror rules would then have to answer for.

**A `deformation` binding on a cage also carries the `grid` it was authored against** — the rows
and columns, not their product. A re-grid that preserves the point count is the case this exists
for: three by four to four by three keeps twelve points, so a count tells the validator nothing
while every offset re-attaches to a different point. The file still loads, still renders and
still saves, and the damage shows only when the parameter moves. A mesh needs no equivalent,
because a vertex count has no factorisation that means anything.

## Stale bindings are a state, not a failure **[proposed]**

A binding carries enough to tell whether it still matches the mesh it applies to. When it does
not, it is marked stale and kept. A stale binding loads, renders as though absent, saves
unchanged, and is reported to the rigger.

The validator treats staleness as legal and a value-count mismatch *without* the mark as
malformed. That distinction is the whole reason the mark exists: without it, retained work and
a corrupt file look identical.

**Because** the value-count rule needs a count to exist before it can be compared, which is why
[a binding](#a-binding-proposed) carries one entry per keypoint whether or not it still matches.

**A cage binding's staleness is judged against its stored `grid`, not against a count.** Both
halves have to agree with the cage: a binding whose `grid` differs from the cage's rows and
columns is stale even where the product matches, and one whose value count disagrees with its own
`grid` is malformed rather than stale, because that is a file contradicting itself rather than a
rig whose subject moved.

**A joint binding does not go stale.** It names its joint by identifier, so a joint being
inserted, removed or reordered leaves the reference valid and the stored angle still meaningful.
What such an edit can change is the *link* a length scales, and that is reported to the rigger at
the edit rather than marked in the file — there is no count mismatch to derive a mark from, and
storing the rest length a binding was authored against would put derived data in the file to
create one.

**Those values are contributions, not absolutes.** A deformation binding's entry is a per-vertex
offset from the [rest pose](vocabulary.md); a transform binding's is a delta on each component of
the transform. **Because** [evaluation.md](evaluation.md#4-composition-is-additive-and-the-order-of-every-sum-is-fixed-proposed)
combines the bindings on one node by summation, and absolute transforms cannot be summed — two
bindings each storing a 10° rotation would give 20° rather than 10°. It is also what makes a
**grid position the binding stores nothing at** well defined: it is the **separable extension**
of the positions it does store — the value they imply if the parameter's two axes do not
interact, which for an unauthored fourth corner is `f(1, 0) + f(0, 1) − f(0, 0)`. Where there is
nothing stored to extend from, the contribution is the **identity**: zero for a deformation
offset and for translation and rotation, and `1` for scale, because scale multiplies where the
others sum. [evaluation.md](evaluation.md#3-binding-evaluation-proposed) carries the rule, why
the identity alone was wrong, and why a literal zero collapses the node. The deformation half of
*values are contributions* was already settled in [vocabulary.md](vocabulary.md); the transform
half was stated nowhere until here, and was found when something first tried to evaluate one.

**A keyframe is the opposite, and says so above**: it stores an absolute value, because a track's
contribution is derived by subtracting the parameter's neutral keypoint rather than stored. The
two are not inconsistent — one is indexed by a keypoint and sums with its siblings, the other is
indexed by time and is converted to a contribution before it sums with anything.

## Validation **[proposed]**

The same validator gates loading and saving, and it must be runnable against the specification
without our code — a committed JSON Schema for what a schema can express, plus the structural
rules it cannot:

- identifiers unique, and none above the high-water mark;
- the tree acyclic with one root, and that root a kind that contains;
- every node's children of a kind its parent's kind may contain, read from the table above;
- **none of `opacity`, `blend_mode` or `masks` on a kind that draws nothing of its own** — a
  cage, a chain deformer, a physics node, or an unfamiliar kind. A rule of its own rather than
  the unmarked-data rule, so that a rejection names the field and the kind instead of reporting
  an unexpected member, and so a defect fixture has a rule to be refused *for*. **All three
  fields, not only the two this minor adds to a drawing node**: a mask restricts where something
  draws, so it is as meaningless on a cage as an opacity is, and leaving it to the
  unmarked-data rule would make one of the three report differently from the others. **The rule
  fires at the current declared version only.** At a later declared version the field is
  preserved and inert, like any other thing this build has no code for: a 3.3 that gives a cage
  an opacity must not have its files refused here, and a node that draws nothing is inert in this
  respect already, so nothing has to be decided about what the value would have meant;
- **never both `mask` and `masks` on one node.** The reader accepts either — `mask` is how a 3.1
  file spells a single entry — and a file carrying both is a half-finished migration or a
  confused writer. Union, prefer-one and refuse are all defensible, and they are different files;
  refusing is the only one that cannot silently pick the wrong reading of someone's rig;
- **an `opacity` **binding's** values each finite, at or above zero and at or below one** — a
  rule of its own, separate from the node field's below, because a rejection sends a rigger to
  the binding or to the node and never to both, which is the split `joint-length-positive`
  already makes. The committed schema bounds them too, and the two must not disagree — a file
  this build accepts and the schema refuses is a conformance claim contradicting itself;
- **an `opacity` finite, at or above zero and at or below one.** A non-finite or out-of-range
  value is a defect in the file and is refused, which is distinct from the runtime's fallback for
  a value a *binding* composes to — the file states a rest value, and a rest value nobody can
  mean is not a pose that got away;
- **a `blend_mode` naming one of the tokens this version lists**, at the current declared
  version. At a later declared version an unfamiliar token loads and is inert, under
  [An unfamiliar value in a field this build knows](#an-unfamiliar-value-in-a-field-this-build-knows-proposed);
- **every mask's `source` resolving to a node that is a part**, and never to the node carrying
  it. A composite may be masked and may not mask; a node masking itself is circular and has no
  reading;
- **no two of a node's masks naming the same `source`.** A union with itself is the first entry,
  so a duplicate is at best redundant — and two entries differing only in `invert` state a
  contradiction the file has no way to resolve;
- every reference resolves, or is the reserved zero;
- keypoints ordered and within their parameter's range;
- **every parameter carrying at most one base driver** — a channel mapping, a physics output, or
  none. Two is the validation failure [evaluation.md](evaluation.md) relies on;
- **a channel mapping carrying one channel and one response curve per axis** of the parameter it
  feeds, and anything else refused, in both directions on both lists. Settled 2026-11-29 with
  the per-axis mapping itself — see [A channel mapping](#a-channel-mapping-proposed) for why
  it is a rule of its own and not the coordinate rule below. Like that one it is the
  validator's rather than the reader's, since it needs the parameter resolved;
- **a response curve carrying at least two points**, and **its points ascending strictly by
  input** — separate rules, because a one-point curve and a descending one are different
  defects and a rejection names one. Neither reaches a physics node's per-axis lists, which
  carry no curve;
- a track's keyframes ordered in time, with values within the parameter's range;
- **each of a track's two blend durations finite, at or above zero, and at or below one and a
  quarter seconds**, named separately in a rejection so a reader knows which end is wrong.
  Either may be **absent**, which reads as zero and is not a defect — unlike an animation's
  `end_behaviour` below, whose absence is one, because a missing duration has an answer every
  build agrees on and a missing end behaviour does not. **The ceiling is arbitrary**: it bounds
  no work and no memory, since a blend divides nothing unsafely and allocates nothing, but
  without one the largest **storable** duration is about `3.4e38` seconds — where
  `numbers-finite` stops, because it judges finiteness at the single precision evaluation uses —
  and a duration anywhere near it pins a *released* animation at near-full weight for longer
  than a stream lasts. Raising it is backward compatible and lowering it is a break,
  so it starts low on purpose. **Whether refusing the file is the right answer is `[open]`** — a
  three-second fade is unusual rather than dangerous, and the split this format makes for the
  link floor, validator for the divisor and Studio for *too short to have been meant*, probably
  belongs here too;
- **a Bézier segment's control times inside the segment, endpoints included.** The reader checks it because Cubism
  guarantees it and a stranger's writer need not. This rule is gated on the mode, deliberately: a
  control time means nothing without a segment to lie inside;
- **every control point's value finite, whatever mode its keyframe declares, and wherever the
  keyframe sits in its track.** Stated apart from the rule above because it is **not** gated
  on the mode, and a keyframe with no `interpolation` member, or last in its track, is checked
  all the same. [security.md](concerns/security.md) carries what happened when it was folded
  into the gated check;
- **a Bézier segment declares its control points**, and a segment of any other mode may carry
  them: the reader accepts them and the writer writes them back unchanged, since a stranger's
  file or a rigger's mode change can leave them behind and dropping them would alter the file;
- **an interpolation mode on a track's last keyframe is invalid**: it opens no segment, so it
  names nothing;
- **an animation declares its `end_behaviour`**; no default is stated, so an absence is invalid;
- **one animation names one scene event once**, as [a trigger](#a-trigger-proposed) says;
- binding value counts matching their mesh, or marked stale;
- **a binding's target resolving to something its kind admits** — a `deformation` binding to a
  part or a cage, a `joint` binding to a joint. A kind mismatch is refused as a dangling
  reference is, because a binding pointing at the wrong sort of thing has no reading;
- **a cage binding's stored `grid` agreeing with its own value count**, and agreeing with the
  cage's rows and columns or marked stale — see [a binding](#a-binding-proposed);
- **a cage's `rows` and `columns` at least 2, and its **cell size** — `extent` divided by one
  less than the points on that axis — above the floor**: a *normal* positive number in the
  evaluation precision, which is what the derivation divides by. Strict positivity is not the
  property this needs, for the reason the link floor gives: an extent of `1e-300` is finite and
  positive and its cell size is zero. The old wording said `extent` finite and strictly positive on
  both axes.** Below either, the cell size the derivation divides by is zero;
- **a chain deformer carrying at least 2 joints, every joint position finite, and every link
  above the floor** — a *normal* positive length in the evaluation precision, so that the
  reciprocal the arc-length parameterisation takes stays finite. Stated as a floor rather
  than as coincidence because `1e-300` is not coincident and still overflows;
- **every `length` scale above the floor** — normal and positive in the evaluation precision,
  not merely finite and strictly positive, because the scale multiplies a link that is then
  divided by, and `1e-300` survives the weaker test and narrows to zero — and every stored
  joint angle finite;
- **no `joint` binding driving a length on a chain's last joint.** That joint has no link leaving
  it, so the value scales nothing; a third-party writer will produce one, and accepting it
  silently makes the file mean less than it appears to;
- **a chain deformer not being the root**, which the root rule above states as a positive;
- every number finite;
- **a keypoint's `position`, a keyframe's `value` and a control point's `value` each carrying
  exactly one coordinate per axis of their parameter**, and anything else refused. Settled
  2026-11-29, closing the question this list carried open from the first draft. Refused in
  **both** directions, because the two failures are the same failure: every coordinate now has
  an axis to range-check against, where a surplus one was checked against no range and an absent
  one against nothing at all. **One rule over all three sites**, because a control point's value
  is a value in the same parameter space as a keyframe's. On a control point it is **not gated
  on the segment's mode**, for the reason the finiteness rule below is not — a reader reads
  `control_points` whatever the mode says — and for one of its own: a rigger changing a segment
  to Bézier would otherwise turn a valid file into one whose solve indexes past an array,
  without touching the control point. The rule is the validator's rather than the reader's,
  since it needs the parameter resolved — [`CoordinateCount`](#load-limits-proposed) is a
  separate figure doing a separate job;
- enumerated values known, or under `x`, or unfamiliar in a file declaring a later minor version
  — see [an unfamiliar value in a field this build knows](#an-unfamiliar-value-in-a-field-this-build-knows-proposed).

**Nothing has shipped, so a change to what a track means needs no migration.** No file exists
outside this repository's own fixtures, which are regenerated, and
[the version section](#the-version-is-readable-on-its-own-proposed) carries where the format has
got to and what each break cost. This licence expires at the first release.

A generated puppet doubles as the conformance fixture proving a third party can write a valid
one, which [platform.md](requirements/platform.md) already requires for its own reasons.

### Load limits **[proposed]**

Every size and count the loader trusts is limited, in one place, checked **before allocating**.
That place is `crates/rigel-format/src/limits.rs`, which owns every figure; this section states
each limit's quantity, basis and reason, and restates a figure only where an argument compares
limits against one another. The limits are generous multiples of the stress puppet and are not authoring limits — the
distinction, and the reason it matters, is in
[vocabulary.md](vocabulary.md) and
[requirements/puppet.md](requirements/puppet.md#a-puppet-that-fails-its-integrity-rules-is-rejected-not-repaired-proposed).

The archive makes one of these sharper than it would otherwise be: **a zip entry declares its
decompressed size, and that declaration is attacker-controlled.** The limit is enforced against
bytes actually decompressed, with the declared size used only to refuse early. A loader that
trusts the header has a decompression bomb.

A second sharpening is that a size inside its own limit can still cost many times itself once it
is held in memory, so what is bounded has to be the **held** quantity and not only the stored
one. A payload's bytes and the structure parsed out of them are therefore limited separately.

**Masks are a collection, so they are bounded here.** A node's
`masks` array is limited per node, and **a second limit bounds the total across the puppet**,
because a per-node figure multiplied by a node count permits a quantity no per-node limit
describes — the same shape that made `TotalKeyframeCount` necessary beside `KeyframesPerTrack`.
Both figures live in `limits.rs`, and their basis is a multiple of the stress puppet rather than
memory, because a mask is a reference rather than a payload. **Which row of the dimension table
that multiple is taken from needs settling**: [platform.md](requirements/platform.md) carries
*Masks and composites*, measured as mask references, and *Masked composites*, its share whose
target is a group. Neither counts masks **per node**, which is what is bounded here.
*Offscreen passes per frame* stood here as the second candidate until 2026-12-06 and is no
longer one in any reading — it is an outcome of what keeps a composite unflattened, not a count
of masks. **The aggregate is the one that
decides whether a load can exhaust memory**, and the per-node one exists so a rejection names the
node.

**Two limits on animation are set from memory and not from the workload**, because a limit
stops a hostile file and a budget describes what is tuned for
([requirements/puppet.md](requirements/puppet.md#a-limit-stops-a-hostile-file-a-budget-describes-what-is-tuned-for-decided)).
`KeyframesPerTrack` admits one keyframe per frame for about eighteen minutes at 60 fps, which
covers the minute-plus animations this format must carry.
**A total keyframe limit for the whole puppet** exists beside it
(`TotalKeyframeCount`). Per-track limits multiply — the animation, track and keyframe figures together
permit billions of keyframes — so an aggregate is needed, and this is the figure that decides
whether a load can exhaust memory.

**The figure is set by what a keyframe costs once parsed, not by what it costs resident**, and
that distinction is the whole of why it is this small. Resident, a keyframe is on the order of
**24 bytes** — a time, a value, a segment mode, and alignment. In the parse tree the reader
**charges** on the order of **458 bytes** for one: an object and an array each charged twice their own size, two member
names held once in order and once for duplicate detection, and every number kept as its own heap
string, because preserving a stranger's numbers verbatim means never passing them through
anybody's float formatter. By that charge the tree costs about **nineteen times** residency, and it
is the tree that fills first.

**The charge is an accounting estimate, not a measurement of live memory.** The live cost of a
keyframe's tree measures nearer **556 bytes**, so the `ParseTreeBytes` budget under-counts what
is really held by roughly a fifth. The total-keyframe figure stands, because its margin below the
ceiling still holds with the under-count; the point of stating it is that a reader retuning the
charge should retune it toward the measurement.

**Each ceiling below is in the unit it is enforced in, and the rows do not share one.** The
payload ceiling counts text bytes; the parse-tree ceiling counts **charge**, which is an estimate
of live memory and not a measurement of it. The parse-tree row was found by running files
through the reader rather than by dividing. So a file at that ceiling holds nearer 326 MB live
than the 256 MiB it is charged. Do not read the under-count above as an error in that row and
revise it downward: the two are different quantities, and conflating them sets the aggregate
figure wrong.

**Three ceilings sit above any figure here, and only the lowest one matters.** A reader setting
or revising this limit has to check it against all of them, not only the first: a figure set
against one ceiling can sit above the next and never fire, and a file just over it is then
refused for the wrong rule, so it cannot have the just-over fixture
[requirements/puppet-acceptance.md](requirements/puppet-acceptance.md)'s `LIM-1` wants of every
declared limit, and would sit in that walk's `OWED` table with no route out of it.
[decisions.md](decisions.md) carries the figures this lesson was learned on.

| Ceiling | Unit | Admits, in keyframes | Moves with number spelling? |
|---|---|---|---|
| `DecompressedPayloadBytes`, 64 MiB | text bytes | about 2.9 million | **Yes** — barely half that at full double precision |
| `ParseTreeBytes`, 256 MiB | charged | **about 586,000**, measured | No — structure is some 418 of the 458 bytes |
| `TotalKeyframeCount` | keyframes | The figure in `limits.rs`, set below both rows above | No |

**So the parse tree is the real constraint**, binding roughly five times tighter than the
payload limit, and tighter than residency by about nineteen times in charge and about
twenty-three by live cost. The figure sits below it with more than
double the margin deliberately: the per-keyframe charge above is an estimate that may be retuned
as the reader changes, and a limit set close under it would quietly stop firing when that
happened, with every completeness check still green.

**What it refuses is a workload nobody authors.** It admits a single track baked at one keyframe
per frame for over an hour at 60 fps, or four tracks at the full `KeyframesPerTrack` figure,
against a stress workload that carries some thirty thousand keyframes in all. What it turns away
is one animation driving every track a `stress` puppet has at that density for the eighteen
minutes `KeyframesPerTrack` permits — which is part of why
[platform.md](requirements/platform.md) makes the extreme density a workload of its own rather
than a property of `stress`. The per-track and aggregate figures therefore disagree about what a single animation may
hold, and **the aggregate wins**: it is the one bounding what is actually held.

**`CoordinateCount` bounds a keypoint's `position`, a keyframe's `value` and a control point's
`value`, `Provisional`.** The figure was chosen so as not to answer the arity question
[Validation](#validation-proposed) then carried open. That question is now answered — one
coordinate per axis — and the figure stands, for a reason the original wording did not give:
**the limit and the arity rule are enforced at different moments and neither can do the other's
job.** The limit is the reader's, checked before the list is allocated, where nothing has
resolved the parameter and no axis count is in hand; the arity rule is the validator's and needs
a whole puppet in memory. So the figure cannot be tightened onto the axis count, and it is not
slack to be tightened toward the stress workload either. What it keeps is the attribution:
every list it refuses is one the arity rule would refuse too — the two cover the same three sites — and
the reader runs first, which is why `rigged:coordinates-over-limit` is refused by this limit
rather than by that rule.

**The deformation model adds limits in two shapes, and only one of them is about memory.**

The ordinary shape first: a cage's `rows` and `columns` are each limited, **and so is their
product**, with its own check. Two checked factors do not bound a multiplication, and the product
is what gets allocated — an unchecked `rows * columns` in a sizing expression is the defect
`scripts/allocation-bounded.sh` is being extended to catch. Joints per chain is limited the same
way. **The puppet-wide total of stored deformer binding values is owed and not declared** — no
`LimitKind` carries it, and `WORK-7` names it as a just-over row that cannot be built until one
does. When it lands it is on a `Memory` basis rather than a workload multiple, because per-item
limits multiply: joints times keypoints times bindings reaches past the parse tree long before
any per-item figure looks unreasonable. Stated as owed rather than as settled, because a
third-party implementer reading it as settled would build a limit this build does not enforce.

**The puppet-wide total of cage grid points is declared**, on a `Memory`
basis, and it is the same shape over a different product — `total-cage-grid-point-count`, which
stands to the per-cage figure as total keyframes stands to keyframes per track. The per-cage
product bounds one cage and nothing bounded the puppet: a composite may be the root and may
contain cages, so a flat fan of them reaches the node limit times the per-cage limit, some 35
million points. **A cage's grid points are derived from its `rows` and `columns` rather than
stored**, so the file that owns them is a few kilobytes and neither the payload nor the
parse-tree figure sees them coming — a decompression bomb's amplification in a quantity measured
in neither. The runtime materialises every one of them into a rest buffer, with a deformation
and a geometry buffer beside it at 24 bytes a point, so the uncapped case is some 849 MB against
the 700 MB [platform.md](requirements/platform.md) budgets the player on a machine where RAM and
GPU memory are one pool. The figure admits some hundred and fifty times what the `stress`
workload carries. Charged as a running total across the node walk, as total keyframes is, and
**neither install limit below reaches it**: both of those are charges over *passes*, and a flat
tree has none. It does not discharge the binding-values aggregate above, which is a different
quantity — what the file states rather than what two of its numbers multiply out to.

**The second shape has no precedent here: a file can be inside every memory limit and still
take minutes to install.** Deformers nest, and the work of deriving influence is the sum over
deformers of the points beneath each — so a file nesting deformers to `TreeDepth` with every
vertex beneath all of them is of the order of ten billion operations were the tree unbounded — but `VertexCount` and
`TreeDepth` already hold point-passes near ten million, and `DeformerNestingDepth` well below
that, so **nesting is not the shape that trips this limit**. The fill solve is
([evaluation.md](evaluation.md#install-derivation-proposed)): cubic in a sparse
two-dimensional parameter's rows plus columns, which nothing else bounds. Nesting motivated the
limit; the solve is what it catches. No limit above can see it. A load that never finishes is
also neither a load that failed nor one that succeeded, so [I4](invariants.md) does not bite:
nothing replaces what is displayed, and nothing reports a failure either.

**The derivation allocates, and that is not what a work limit is for.** It is **kept** — being
able to read it back in the frame loop is the whole point of deriving once — so it holds one
entry per point-pass. What a work limit bounds is time, which no memory figure bounds; what the
derivation holds is a limit of its own, below.

So **install work is itself a declared limit**, computed as a closed-form function of stored
counts before any derivation runs, and a file over it is refused as a clean load rejection.
[Install derivation](evaluation.md#install-derivation-proposed) states the function; the deformer nesting
depth is limited alongside it, well below `TreeDepth`. **The basis is `Work`** — settled
2026-11-30 by adding one, rather than by stating the figure in charged units the way the parse
tree is. A byte figure standing for an operation count is a fiction the next reader has to
decode, and a workload multiple would be the wrong quantity outright: the dominant term is cubic
in a **derived** figure, a sparse grid's rows plus columns, which no `stress` dimension carries.
`Memory` exists for the same kind of reason and `Work` mirrors it — nothing is missing and no
measurement would replace it.

**The figure is a cube, and that is load-bearing rather than tidy.** A cubic charge moves in
jumps, so a limit set between two cubes has no file sitting *just* over it, and the just-over
fixture every limit owes becomes unbuildable. The figure answers *how long a load may take*
rather than *what it holds*, which is what separates it from every `Memory` row beside it.

**What that install *keeps* is a third shape and a limit of its own**, `derived-influence-bytes`,
on a `Memory` basis, its figure set from the player's budget. Influence is derived once at
install and held for the frame loop to read back, so the store is one entry per point-pass and
one more per node-pass — neither of them anything the file states. The work figure bounded it
only transitively, and at that figure a puppet wholly beneath cages would keep some 335 MB of
it, half of what [platform.md](requirements/platform.md) budgets the player for everything. It is charged at
**load** rather than at install, like the work figure and for the same reason: install cannot
fail ([I4](invariants.md)), so there is no refusal path once it has started. A pass under a
chain costs that chain's joints in *work* and **one entry** in memory, which is why this is a
second closed form over the same walk rather than the first one read in different units.

Both of these and the cage-grid aggregate above are limits a reader of the stored shape alone
would not think to build, and all of them refuse files a conforming writer never produces.
A third-party loader without them is not wrong about the format; it is open to a file whose
cost is in what the format *derives* rather than in what it carries.

**Whether a puppet may exceed a deformation *budget*, as against this *limit*, is `[open]`** and
belongs to [platform.md](requirements/platform.md)'s question about behaviour over budget. The
distinction is the one [vocabulary.md](vocabulary.md) already draws: a limit refuses a file that
could hurt the loader, and a budget is about a puppet that merely runs slowly. A downloaded
puppet can be slow without being large, which is what makes the second question sharper here than
elsewhere.

**Whether a texture has a limit on its pixel *area* is `[open]`.** Each side is capped, and
nothing caps the product, so a texture at the maximum on both sides is a gigabyte of pixels once
uploaded. The format reads only a payload's header, so the allocation belongs to whatever
uploads it rather than to the loader — which is why no figure is stated here yet, and why one is
owed before anything does.

## What the format does not define yet **[proposed]**

Each of these is a settled position rather than an open question — the format defines one thing
today and the addition, if it ever comes, is a higher minor version that older builds carry
through untouched. None of them changes [evaluation order](evaluation.md).

| | Today | If it is ever wanted |
|---|---|---|
| Interpolation between keypoints | Linear, and only linear | Another mode, as a format addition |
| Composition of tracks | Additive, with no field saying so | A replacing mode, as a format addition where absent means additive |
| Composition of deformations | Summation, the single mode | Deferred in [requirements/puppet.md](requirements/puppet.md#composition-is-deterministic-now-and-configurable-later-proposed), which owns that question |
| Channel-mapping setups per puppet | One | Named profiles, per [requirements/performing.md](requirements/performing.md) |
