# The runtime

What the runtime owns, where its boundaries are, and how it is measured. The runtime is the
library both applications embed, so that Studio's viewport and Live's output are one code path
and a rig cannot look right while being authored and wrong while being performed.

The evaluation pass itself is [evaluation.md](evaluation.md); this is about ownership, the
boundaries and the counters.

## What it owns **[proposed]**

| Owns | Does not own |
|---|---|
| Parsing, validating and holding a puppet | Where the file came from, or the dialog that chose it |
| The evaluation pass and the render | The window, the control surface, any interface |
| GPU resources for a loaded puppet, and their lifetime | Which GPU, or how the surface is presented |
| The atomic write path for puppets and scenes | When to save, or what the user was asked |
| The counters | What CI does with them |

**The applications own every decision a person makes; the runtime owns everything that follows
from one.** That line is what keeps the two applications from diverging: Studio and Live differ
in what they ask the user and in what they do with the result, not in how a puppet evaluates or
draws.

## The frame has one convention, and every consumer converts from it **[proposed]**

The runtime renders in **one** colour and alpha convention, never varied per platform. Every
output path converts from it at its own boundary, and **each conversion is established by
measurement rather than assumed**.

**The convention is linear light with premultiplied alpha** — settled 2026-12-05, and recorded
in [decisions.md](decisions.md) because the surface format that stores it is the thing a
newcomer would "fix". The rule above binds it as it would have bound any other.

**It was chosen rather than deferred**, because the deferral rested on a reason this section
contradicted two paragraphs below. [decisions.md](decisions.md) carries that reasoning. What is
not reachable by conversion is the third row below — the editor's viewport, which is Studio's and
which this phase does not build.

Linear premultiplied costs no conversion on the Linux capture route, and it is the space in which
a GPU blends correctly; Windows converts at its own boundary by the identity measured below.
**It is not the surface format.** The surface stays `Bgra8Unorm` with its colour space pinned
explicitly, because an sRGB surface applies the transfer function a second time — see
[stack.md](stack.md).

**Because two hosts were measured and neither assumed what the other did**
([2026-11-27-transparency-spike.md](research/2026-11-27-transparency-spike.md)):

| Consumer | Reads the buffer as |
|---|---|
| OBS on Linux, via `obs-vkcapture` | Linear light, already premultiplied |
| OBS on Windows, via Game Capture | sRGB-encoded, straight alpha |
| An X11 compositor, for the editor's viewport | Encoded values, blended in encoded space |

**The two capture routes agree once each is fed what it expects**, and not by coincidence of
three measurements: Linux stores `L·a` and emits `E(L·a)`, Windows stores `E(L)` and emits
`E(D(E(L))·a) = E(L·a)`. Equal for every `L` and `a`.

Fed the other's convention, each is wrong by an amount that reads as a plausible picture rather
than a fault — and the size of it is easy to understate. A half-transparent white measured 92
where it should have been 188, a factor of two in luminance, and feeding either route the other's
convention also shifts **opaque** mid-tones, so it is not confined to edges. **Neither host
documents its assumption, and neither reports a mismatch.**

**The compositor row is the exception, and it cannot be converted away.** A capture route is
handed our buffer and composites it itself; a desktop compositor blends our window over a
background we neither control nor see, and it does so in *encoded* space where OBS works in
linear. White at half alpha over black reaches the desktop as 128 and the stream as 188; over
mid-grey, 192 and 205. No single stored value satisfies both, for the structural reason that one
expression is linear in the encoded background and the other is not.

What follows:

- **The convention is the runtime's and is single.** A renderer that varies by platform cannot be
  reasoned about, and it would put the divergence this document exists to prevent back inside the
  frame loop.
- **The conversion lives at the output boundary**, which is the application's — consistent with
  *how the surface is presented* already sitting outside what the runtime owns.
- **A plugin of our own does not remove the conversion; it makes it ours and explicit.** The
  conversion still happens, at a point we choose, against a format we define, instead of a host
  inferring one from a buffer that carries no colour-space tag. That is the difference, and it is
  the whole of the argument for writing one.
- **A new output route is not integrated until its conversion has been measured.** A route added
  on the strength of its documentation is a route whose colour is wrong in a way no test covers:
  both hazards above were invisible by eye and were caught only by asserting on pixel values
  written down in advance.
- **Anything that must match the output composites inside the frame.** Studio's viewport, and
  any preview meant to show what the stream will show, draws the puppet against its own
  background in our own code rather than letting the host compositor do it. A window left
  transparent for the desktop to fill in is showing a *different* composite from the one going to
  the stream, by the measured amounts above. This is a constraint on Studio's viewport and on
  Live's own window, and neither is designed yet.
- **This is the mechanism behind the guarantee in this document's opening**, that a rig cannot
  look right while authored and wrong while performed. The viewport and the output reach the
  screen through different hosts with different assumptions, so that guarantee holds only if the
  conversions are right and the comparison is made where we control the blend.

**The evidence is narrow and the rule is not.** One Windows machine, one Linux compositor, no
Mac. The rule is written to bind regardless, because its value is in forbidding the assumption,
not in the particular numbers measured.

## Loading never disturbs what is already there **[proposed]**

A load produces a complete, validated puppet or it produces nothing. There is no partially
constructed puppet reachable from anywhere, and no stage at which a caller holds half of one.

This is [I4](invariants.md), and the design that satisfies it is that **loading and installing
are separate steps with a complete puppet between them**. The caller loads — which may fail, at
any point, for any reason — and only then installs. An install cannot fail.

Consequences that are easy to miss:

- **The peak cost of a reload is two puppets resident**, because the new one is complete before
  the old one is released. The resident-bytes budget in
  [platform.md](requirements/platform.md) is stated against one puppet, so a reload transiently
  exceeds it. That is accepted and is the price of the invariant.
- **Loading an additional puppet is not a replace** and is outside the rule entirely.
- **Validation is not a pre-pass over the file followed by a trusting parse.** The same
  validator gates both, and the load limits are checked before allocating rather than after
  reading.

## One write path **[proposed]**

Every write to a puppet, a scene or an autosave goes through one function: write beside the
target, fsync, rename over. [I7](invariants.md) is checked by a script asserting that no write
happens anywhere else, which is why it is one function and not a convention.

**Live writes puppets**, for channel mappings, so this binds Live as much as Studio. A build
that writes a puppet must also carry through everything it did not parse — extension data,
authoring data, a higher minor version's additions — which makes the write path and the
preserve-what-you-do-not-understand rule the same mechanism rather than two.

**Application configuration goes through the same path**, with a version and preservation of
keys it does not understand. **A local log does not**: it is append-only and cannot go through
write-beside-then-rename, so the I7 script carries an explicit allow-list for it. This settles
what the rule covers; [I7](invariants.md) itself is unchanged.

## Counters are the requirement **[proposed]**

[platform.md](requirements/platform.md#how-this-is-verified-proposed) explains why: there is no reference
machine for routine testing, so wall-clock figures are targets that nothing checks day to day
and the counters carry the budget on their own. That makes headless counting a constraint on
the runtime's design rather than an instrumentation detail added later.

**The runtime must be able to produce and count a frame without a GPU present.** The design that
delivers this is that the render stage emits an explicit command stream, which a backend then
submits — so counting is reading the stream, and CI needs no device. The alternative, calling a
graphics API directly from the evaluation pass and counting through the API, ties every counter
to a backend that hosted CI cannot run.

Counted quantities are listed in
[platform.md](requirements/platform.md#how-this-is-verified-proposed) and not repeated here. Two carry
rules rather than merely numbers:

- **Name resolutions must be zero.** Identifiers resolve to handles once, at install and at source
  connection. A non-zero count is a defect, not a regression. **A frame, for this rule, spans
  the input delivered to that frame and the advance that consumes it** — not the advance alone.
  A packet arrives between advances, so a count taken across the advance only reads zero under
  exactly the build that resolves a channel name per packet; `CNT-4` names that build as wrong
  and was measured where it does not show until 2026-12-06.
- **GPU resource creations must be zero from the first presented frame onward.** This is
  [I5](invariants.md), and it is asserted as *no first-use work*: every render state any puppet
  can reach is prepared during load.

**Every counted quantity needs a definition before any figure means anything** (`CNT-7`), and
each is written beside the counter that produces it. **The ones below are the ones a comment
beside a field could not carry**: what they count follows from how the stream, the pass, the load
and the save are built, which is this document's subject rather than
[platform.md](requirements/platform.md)'s, and each of them has a reading somebody could take
that would be wrong. **This table is their single owner** — a second definition of one of these
anywhere else is a defect, whichever of the two is right. Each is written so a fixture's expected count can be derived
**by hand**, which is what stops a ceiling from enshrining whatever the first build happened to
count.

| Quantity | Counts |
|---|---|
| **State changes** | Taking a frame's draws in stream order, each of the **pipeline**, the **bound texture** and the **render target** that differs from the preceding draw's; the first draw of a frame counts all three. **Compositing an offscreen pass back is a draw** for this and for the draw-call counter — it binds a pipeline, a texture and a target exactly as any other does, and a counter that omitted it would fall as a rig moved work into composites, which is the direction the budget most needs to see. A run of draws sharing a pipeline and a texture therefore costs nothing, and interleaving two textures costs one per draw — which is what makes *one bind per distinct texture* a measurable claim rather than a hope |
| **Estimated shaded pixels** | Per draw, the area in target pixels of the axis-aligned bounding box of the geometry it submits, after the transform that places it — **plus an offscreen target's used region, once, when that pass is composited back** — *used* meaning the bounding box of what was drawn into it, not the extent it was allocated at, so the figure follows the work rather than an allocation strategy. It is an estimate and says so: an exact per-triangle area would cost more to compute than the draw it describes, and the figure's job is to move with the work rather than to be true |
| **Vertices deformed** | One per **vertex** per enclosing deformer that contributed a displacement to it, per frame. A deformer that is inert — its own transform not invertible (`DEG-2`) — displaces nothing and is counted for nothing, which is what makes this a measure of work done rather than of what the tree holds. **A node's own origin is not a vertex here**: everything beneath a deformer passes through its map, origins included, but an origin count grows with the **tree** while this one grows with the art, and a single number would hide which of them moved. Install's own pass over the rest state is in the running total, as the chain walk's is, so what a frame cost is the **difference** across an advance |
| **Binding evaluations** | One per binding whose contribution stage 3 computed, per frame — whatever that binding drives, and however many vertices a deformation binding's one contribution then covers. **Not the binding count in the file**: a stale binding contributes nothing, a binding reading no parameter contributes nothing, and a binding over a parameter with no grid to interpolate over contributes nothing, so none of the three is evaluated and none is counted. A joint binding is evaluated like any other, off the list of its own that stage 4 sums it from |
| **GPU resource creations** | Every **durable** device object a backend creates: a texture, a buffer, a sampler, a bind group, a pipeline, an offscreen target. **A command encoder, its command buffer, and the view of an acquired swapchain image are not durable and are not counted** — each is made per submission and no design avoids it, so a counter including them would make zero unreachable and [I5](invariants.md) unassertable. The test is whether the object outlives the submission that used it; what the invariant forbids is first-use work that stalls a frame, which is the durable kind. **The view was added to this exemption on 2026-12-06**, having been left out while meeting the test: a swapchain image cannot be viewed before it is acquired and acquisition is inside the frame, so counting the view makes `WARM-1`'s *zero on the first presented frame* unsatisfiable on the presenting path by construction. The exemption is what makes that criterion assertable there at all, which is the opposite of an exemption that hides something — and a view is a descriptor over a texture that already exists, not the allocation this invariant is about. **Caching it does not substitute**: an acquired texture exists only within a frame, so even a cache keyed on the image's identity creates one on the first presented frame of each image |
| **Puppet load steps** | One unit of work on the path from file to puppet: an archive entry read, a payload decoded, or an entity constructed — a node, texture, parameter, binding, animation, track or mask. A **node** here is any entry of the stored tree, including one of a kind this build has never heard of and keeps opaquely: that is not a *reported entity* in `EXT-7`'s sense, which is what the puppet contains, but it was read, parsed and kept like any other and a load step is what the load did. **Install derivations are not load steps**; install is bounded separately, by `Basis::Work`. The list is exhaustive, and work added to the load path without a line here is the defect this definition exists to make visible |
| **Bytes read** | Every byte one load took **off disk**: the central directory and the local headers the container reader walks, and each entry's stored bytes. **Not the decompressed size** — that is what the load *produced* and is what the total-load-memory limit bounds — and not the puppet's size in memory. Observed where the bytes leave the file rather than tallied at the places that ask for them, so a read added to the load path arrives counted. The figure is a file's size give or take what a zip reader spends finding the end of its central directory, and it is pinned as a band for that reason: the exact read pattern belongs to the `zip` crate and a figure fixed to it would move on a version bump for a reason that says nothing about this project |
| **Bytes written per save** | Every byte one save put on disk, **the version-upgrade backup included**. A save that upgrades a file's minor writes the previous bytes to a sibling first (`VER-4`), and those are bytes the save wrote; a figure taken from the archive buffer agrees with the file on every other save and understates that one by the whole of the old file. A **refused** save has no figure, which is the honest shape: under [I7](invariants.md) it has also left nothing behind to count |

**Why an offscreen pass contributes its target's area.** Offscreen passes are the dominant cost on
the reference machine's integrated graphics. An estimate counting only the draws inside a pass
would understate precisely what the budget exists to bound, and would *fall* as a rig moved work
into composites.

The second of those rules has a sharp edge worth stating. *Every state a puppet can reach* means every
combination of blend mode, mask and composite the loaded puppet actually uses, **enumerated from
the puppet during load** rather than discovered when something first needs it.

**Two decisions on 2026-12-05 made that obligation easier to keep and easier to catch**, and the
example this paragraph used to carry is now unreachable. With [nothing
culled](evaluation.md#7-render-proposed) and a composite flattened at install or never, every
configuration the puppet can reach **is reached on the first presented frame** — so there is no
rarely-used expression that first needs a pipeline minutes into a stream. The rule is unchanged
and the guarantee is stronger: a build that prepares lazily now hitches on frame one, where a
test sees it, instead of on a frame nobody is measuring. What the warm-up still has to do, and
what no other rule covers, is prepare the set **before** that frame rather than during it.

## Textures reach the GPU however the counters say **[proposed]**

One bind per distinct texture, until the counters show that binds matter. This is already
settled in
[requirements/puppet.md](requirements/puppet.md#how-textures-are-stored-is-not-how-they-reach-the-gpu-proposed)
and is repeated here only to name where the question gets answered: it is a runtime decision,
invisible in the file, and the file format does not depend on the answer — so settling it later
by measurement costs nothing.

## The render surface boundary **[proposed]**

**Puppet space reaches the surface through a transform the application supplies**, together with
the extent it is drawing into. The runtime owns no camera: it does not decide where the origin
sits, what part of the puppet is visible, or how a pan or a zoom works. Settled 2026-12-05.

**Because framing is a product decision, and the runtime is embedded in two applications that
frame differently.** [scene.md](scene.md) already makes *where each puppet sits* Live's, and
Studio's viewport is its own; a camera inside the library would put one answer inside both. It
also makes the mapping **data rather than convention**, which is what lets a test assert that a
known puppet point lands on a known surface point — without it, every structural assertion about
a frame passes unchanged if the puppet renders upside down.

The runtime draws puppet content and nothing else, into a surface it is handed. It has no
capability to draw anything else — that is the runtime's half of making [I2](invariants.md)
structural rather than observed. The other half is that the window itself belongs to no UI
toolkit, which is [stack.md](stack.md)'s and not restated here.

Studio's gizmos are drawn by Studio, outside the render surface, over a viewport that contains
the same rendered content Live would produce.

**A non-finite framing transform is refused, and the frame is not begun.** Settled 2026-12-05.
The evaluation pass guarantees finite vertices, so a transform the application supplies is the
only remaining route by which a non-finite value can reach a command. The runtime neither trusts
one nor substitutes an identity for it: a substitution would present the puppet at a framing
nobody asked for, silently, which is a rule invented rather than a rule followed — the same
objection this document makes to a fallback surface format.

Two things are at stake, and the second is the one that is easy to miss:

- **[I2](invariants.md).** A non-finite transform places every vertex nowhere, and what reaches
  the render surface on that path is not rendered puppet content.
- **It poisons the counters, and a NaN poisons them silently.** The bounding box an offscreen
  target's *used region* is defined over accumulates placed vertices, so a non-finite framing
  makes that box non-finite. *Estimated shaded pixels* is an integer taken from it, and **the
  cast saturates**: a NaN becomes **zero** and an infinity becomes the integer's maximum. So the
  two cases are not symmetric and the dangerous one is the NaN — it reports *nothing was shaded*,
  every ceiling holds, and a reader sees a healthy figure rather than a poisoned one. The
  infinity fails loudly and is the harmless case. A counter gate built to catch growth therefore
  passes rather than fails exactly where it is least able to notice.

**A refusal costs the application a frame, never the one on screen.** Nothing is cleared and the
frame number does not advance, so what was last recorded stays whole and presentable. That is
[I4](invariants.md)'s shape applied to a frame rather than to a load, and for the same reason:
what is already displayed is rendered puppet content, and something that cannot be recorded
correctly must not replace it.

**And a frame cannot be recorded into except through what beginning it returns**, which is what
makes the paragraph above true of every caller rather than of a careful one. Stated as behaviour
alone it was satisfiable by a refusal nobody read, and that is not a hypothetical: while
recording was a second call on the stage, a discarded refusal followed by an ordinary recording
**appended to the frame that was supposed to stay whole** — six commands became twelve on the
reference rig — under a version of this paragraph that was already written and already correct.
So the rule is structural: beginning a frame yields the only thing that can record into one, and
it borrows the stage, so it cannot be kept across a later refusal and used again. A build that
simplifies back to a bare refusal passes every behavioural test in the suite, which is why
`SURF-7` is a script and why this sentence is here rather than only in the code.

**A frame number frozen by repeated refusals is the application failing, not an error state of
the runtime's**, so it does not contradict *a frozen stream and a wrong stream are different
failures*. The framing is a value the application computed and handed in; the runtime holds no
error state, raises no dialog and keeps the last good frame presentable. A build whose framing is
non-finite every frame has a bug in its own arithmetic, and the counter standing still is how
that becomes visible rather than something the runtime should paper over.

**Keeping the last finite framing was considered and rejected.** It is not open to the objection
that a substituted identity is — that framing is one somebody did ask for — and it would keep the
stream moving. It is still wrong, because the runtime would then hold framing state across
frames, which is a camera by another name, and a camera inside a library embedded in two
applications that frame differently is what this whole section exists to prevent.

**The extent is not checked with it**, and that question is not settled here. A zero dimension
poisons nothing. It does not make the frame empty, though — nothing is culled, so the stream
still carries every draw and still reports shaded pixels for geometry placed outside the
surface.

## The input boundary **[proposed]**

A source may set channel values and start animations. The runtime exposes nothing else to it
— no load, no scene change, no filesystem, no output reconfiguration — and the port's bounds on
message size, channel-name count and name length are enforced at the boundary rather than
deeper in.

**The finite check happens here, at the boundary. The clamp does not.** A value is clamped to
the *parameter's* range, which the port cannot know — it is reached only after the mapping,
normalisation and the response curve. Clamping here would protect raw input and nothing else.
The full order is in [evaluation.md](evaluation.md#1-input-proposed).

## What the stack settled **[proposed]**

The choice is in [stack.md](stack.md), and what it is still exposed to is there too. Three
points in this document were waiting on it and are now answered.

**Counting above the abstraction is forced, not chosen.** wgpu has a noop backend, but its own
documentation says render and compute passes are not executed and textures store no texels — so
draw calls, offscreen passes and shaded pixels cannot be recovered from it, and the same holds
for every candidate's null device
([research/2026-11-26-stack.md](research/2026-11-26-stack.md)). The command stream above the
backend is therefore the only place these counters can come from. The noop backend stays useful
as the *device* for headless runs, so the load path and the resource-creation counter exercise
real code without a GPU.

**Zero CPU allocation in the frame loop is natural, and exactly countable.** A counting global
allocator makes the per-frame heap-allocation counter exact rather than approximated. It stays a
budget rather than becoming an invariant, and [invariants.md](invariants.md) under I5 carries
why — the short form is that an allocation without a collector behind it is a slope, and
invariants are for cliffs.

**The warm-up pass is now a named obligation rather than a precaution.** wgpu creates pipelines
and compiles shaders when asked, which is why it satisfies [I5](invariants.md) at all — but it
creates render passes and framebuffers lazily, on first use, which lands inside the frame loop
on the first frame that reaches a given configuration. They are cheap metadata objects and not
shader compiles, and they are **not** counted as GPU resource creations, which the definition
table above owns; the warm-up still has to begin every attachment-and-load-op configuration the
loaded puppet can reach, and the pipelines-prepared count is where that shows. So the load path
must begin every such configuration, and *every state a puppet can reach* has the sharp edge
named above: it is enumerated from puppet data **before** the first presented frame, not
discovered by the frames that reach it.
