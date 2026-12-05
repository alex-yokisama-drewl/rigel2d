# Requirements — the player

What Live must do. What a puppet *is* belongs to [puppet.md](puppet.md).

The player renders a puppet driven by live input and delivers the result to streaming software.
Everything here is in service of one sitting: start it, have it already set up, stream.

## Transparent output is native and on by default **[decided]**

The player outputs with an alpha channel on every supported platform, and transparency is on by
default rather than configured.

**Because:** the alternative in practice is a chroma key filter in OBS, which constrains what
colours a puppet may contain and degrades edges — a limitation about output plumbing landing on
the artwork, which is the wrong place for it. Inochi Session's transparency is a Windows-only
plugin with no Linux equivalent, which makes this a gap rather than a preference.

### Which platforms need an OBS plugin **[decided]**

**We write our own plugin, Linux first, built to extend.** Settled on 2026-11-27 against the
measurements in
[2026-11-27-transparency-spike.md](../research/2026-11-27-transparency-spike.md), which is the
spike this section previously deferred to.

| Platform | Route | State |
|---|---|---|
| Linux | **Our own plugin** | To be built. Stock window capture **does** carry alpha under X11, observed 2026-12-05, so the plugin is not a precondition for transparent output there. Unmeasured on Wayland, which the intended audience runs |
| Windows | Stock OBS **Game Capture** | Observed working on one machine, with two caveats below |
| macOS | Stock OBS **Syphon client** `[proposed]` | **Unmeasured** — no Mac was reachable, so this row rests on reading source, as the whole section once did |

**Because a host that guesses our encoding is the actual risk, and a plugin stops it guessing.**
Alpha turned out to survive every route measured. What does not survive is colour: each host
silently assumes an encoding, and the two measured hosts assume *different* ones, so a renderer
correct for one is wrong for the other by an amount that reads as a plausible picture rather than
a fault. A plugin of our own controls the import and declares what it is being sent. That
argument did not exist when this section was written, because the behaviour was unknown.

The supporting reasons are the ones already recorded, **less one that turned out to be false**:
`libobs` has one texture-import call per platform so extending later is open without being
committed to now, and the plugin is the *small* half of the work — the sender is per-platform
under every option, so owning the plugin adds less than it appears to.

**What has gone is "on Linux no stock route carries alpha at all".** OBS's own window capture
does, observed under X11 on 2026-12-05
([2026-12-05-stock-window-capture-and-the-tether.md](../research/2026-12-05-stock-window-capture-and-the-tether.md)).
The spike did not miss this by error: the Linux routes it measured were `obs-vkcapture` and the
desktop compositor, and OBS's XComposite window capture was not among the routes it set out to
measure.

**That changes the ordering and not the decision.** Live can emit transparent output on X11
before any plugin exists, so the plugin is scheduling rather than a precondition. The primary
reason above is untouched — this route's colour behaviour is **unmeasured**, which makes it a
fresh instance of the hazard the plugin exists to remove rather than an exception to it. Wayland
is unmeasured in both halves, and it is what Ubuntu's default desktop runs.

**The alternatives and why they lost are in [decisions.md](../decisions.md)**, with the date.
The short of it: `obs-vkcapture` works today but would put the route carrying our output in
someone else's hands, and writing our own everywhere still fails the test *uniformity is not
worth an install step where none is needed* — though less clearly than it did, which is why the
plugin is built to extend.

#### What Windows costs us, having chosen stock Game Capture **[decided]**

- **The player converts its frame for this route**, as it does for every route.
  [runtime.md](../runtime.md) owns that rule and carries what each host assumes; this document
  does not restate the encodings, so that a re-measurement changes one place.
- **Game Capture fails silently when the player and OBS are on different GPUs.** Its hook shares
  a texture, which cannot cross GPUs; the window lists, the source stays blank, and nothing
  reports an error. Observed on one dual-GPU laptop, where it was also the owner's existing
  experience with unrelated games. **The player must detect and explain it** — a beginner cannot
  tell it apart from a broken application, and this is the one place where choosing the stock
  route puts a diagnosis on us that a plugin of our own would not.

#### The Game Capture capability question, answered **[decided]**

[The clean-surface rule](#the-render-surface-carries-nothing-but-the-puppet-including-when-things-fail-decided)
says the player requests no screen-capture or window-capture capability. Game Capture works by
hooking the player's swapchain — which is how it reads a frame before the desktop composites it,
and is consistent with everything the spike measured.

**It does not breach the rule.** The player enumerates nothing, captures nothing, and requests no
capability; it presents its own window and OBS reaches into it. The rule exists to prevent the
player becoming a route by which *another* window's contents reach a live stream, and a hook into
our own process creates no such route.

What it does mean is that a third party injects code into the player's process on Windows, which
is worth stating plainly rather than discovering later. On Linux, where we hand frames over
deliberately, that does not arise — which is a further point in favour of the plugin.

**Settled regardless, and unchanged:** output sits behind a narrow interface that can host more
than one backend, because the candidates differ in maturity and any of them may fail.

## Nothing stops the puppet rendering **[decided]**

No dialog, error, file picker or interface state in the control surface stalls the render loop.
A puppet frozen on stream is the worst outcome this application can produce, and it is worse
than whatever error caused it.

Consequences that follow:

- **A failed load changes nothing visible.** A puppet or scene is fully parsed and validated
  before it replaces what is displayed. A failure leaves the previous puppet rendering —
  never a partial puppet, a placeholder, or an error texture.
- **The same applies to a puppet changing on disk.** If the editor saves while streaming, the
  player validates the new file and keeps the last good puppet if the new one is invalid.
- **A missing output device falls back rather than failing.** Output configuration is application
  configuration rather than scene content, so this is not a scene-load concern — but a device that
  has gone away since last launch must not stop Live starting or stop the puppet rendering.
- **One broken item never blocks a scene.** A missing puppet, a channel mapping that resolves to nothing, or an
  absent channel loads as a dormant entry, flagged in the control surface; the rest of the scene renders. A dormant
  entry survives the next save, because the user may yet restore what is missing.
- **Recovery is offered, never demanded.** Pointing a dormant entry at a moved file happens in the control surface,
  at the user's pace, while the scene renders. It is not a modal asked during load, and there is no "cancel the scene
  load" — by the time anyone could answer, the scene is already up, which is the point. A stream does not wait for a
  file dialog.

## The render surface carries nothing but the puppet, including when things fail **[decided]**

Extending the clean-surface requirement to the failure paths, which is where it is most likely
to be violated and most expensive when it is: errors, dialogs, notifications, tooltips and debug
output never reach the render surface.

**The player requests no screen-capture or window-capture capability.** Output plumbing that
works by capturing a window or the desktop creates the route by which another window's contents
appear on a live stream. This constrains the Linux transparency research above, and is a reason
to prefer a mechanism where the player hands over its own frames.

## Two windows, and the user knowing which is which **[proposed]**

The render surface and the control surface are separate windows
([stack.md](../stack.md)). That is a design decision taken for
[I2](../invariants.md) and for the frame budget, and it lands a requirement here: **two windows
is a thing the user has to understand, not merely tolerate.**

- **Both are visible on first open**, positioned so neither is hidden behind the other. A first
  run that appears to show one window is a first run where the other is presumed broken.
- **It is unmistakable which window the stream shows.** The render surface is the one OBS
  captures and the control surface is never captured; a user who has these the wrong way round
  puts their interface on stream, which is the failure [I2](../invariants.md) exists to prevent
  — arrived at from the user's side rather than the code's.
- **Each window says what it is for**, at the point of first use rather than in documentation.
- **Losing one behind the other is recoverable** from the other, without restarting and without
  the file system. A window that cannot be found again is a window that is gone.
- **Placement is remembered** between runs, as application configuration rather than scene
  content ([scene.md](../scene.md)).

**Because** the split is invisible in a feature list and obvious in use, and the audience is
beginners. The whole reason for two windows is a property the user never sees — that nothing but
the puppet can reach the captured surface — so the cost of the split falls entirely on them
unless it is designed for. Inochi Session's single window is the thing to beat here, and it is
easier to understand on opening than two windows will be by default.

What form any of this takes is Studio and Live interface design and is not settled here.

**A constraint that design must satisfy, not a defect in the requirement:** the render surface
cannot say what it is for. [I2](../invariants.md) admits nothing but puppet content, and
[stack.md](../stack.md) makes it an undecorated window no toolkit owns. Its identity can only
come from its OS window title and from the control surface describing it.

## How a streamer learns something broke **[open]**

The render surface must stay clean and the control surface may be behind a full-screen game. So
the question of how a live failure — a source dropping, an output failing — reaches a person who
is not looking at the player is a requirement and not a detail. Candidates include a sound, an
OS notification, and a tray state. Undecided.

**Other things now wait on the answer.** A parameter whose summed contributions are being
clamped, and a trigger that cannot fire, are mid-stream faults in the same class, and neither has
anywhere to be reported until this is settled. Whatever the answer, a clamp report is
edge-triggered — once when a parameter starts clamping and once when it stops, never per frame —
and names the parameter by identifier, never by name, because a name is puppet content. Until
this is decided nothing may assume how either reaches a person; it is never the render surface.

## What the puppet does when its source drops is a scene setting **[decided]**

A scene chooses what happens when a source stops sending, from a fixed set: **hold the last
pose**, **ease to a neutral pose**, or **play an idle animation**. It is a scene setting because
the right answer depends on the puppet and on what the streamer is doing — a rig with no
authored idle cannot offer the idle animation, and a streamer who steps away wants something
different from one whose tracker glitched mid-sentence.

Constraints on every one of them:

- **It never freezes mid-expression, jumps, or crashes.** Whichever behaviour is selected, the
  transition into it is continuous.
- **Reconnection is automatic and needs no restart**, and the transition back out is continuous
  too.
- **An idle animation that the puppet does not carry falls back to easing to neutral**, rather
  than failing the scene load. A scene is a file strangers share, so it may name a behaviour the
  puppet it is pointed at cannot perform.
- **Easing to neutral means each parameter returning to its own authored neutral keypoint**, not
  to zero.

**A new scene defaults to easing to neutral.** It is unambiguous on stream, and it is the one
behaviour every puppet can perform without carrying authored content for it.

**How these three relate to a parameter resting at neutral** is stated in
[Losing a source, and scene events](#losing-a-source-and-scene-events-proposed) below: resting
is what *ease to neutral* means, and *hold the last pose* suppresses it. None of them is
deleted or replaced there.

## Losing a source, and scene events **[proposed]**

**The scene decides what losing a source means; the puppet decides what to do about it.** The
scene owns sources, so interpreting their absence is its job. The puppet owns its animations, so
reacting is the puppet's.

**A parameter whose base driver has no data rests at its neutral keypoint** — not at whatever a
channel value of zero maps to. A response curve need not be centred on zero, so resting every
channel at zero would leave a puppet subtly off-pose. This is what the scene's drop behaviours
sit on:

| Scene setting | Relationship to resting at neutral |
|---|---|
| **Ease to a neutral pose** | *Is* resting at neutral, reached continuously |
| **Hold the last pose** | Suppresses it: the parameters keep their last values |
| **Play an idle animation** | The puppet reacts to the loss with its own animation, over the resting parameters; additive composition is what lets the idle layer on top without blocking tracking when the source returns |

**The scene event is raised on every loss, whatever the setting, and the setting governs only
the base drivers.** A puppet's *source lost* trigger therefore fires under *ease* and under
*hold* as well, and the animation it starts adds on top of whichever resting behaviour the
scene chose. This is the only reading consistent with additive composition: a trigger does not
compete with the setting, it composes with it. Without the rule stated, a reader of the decided
section above builds a scene-level idle picker and a reader of this one builds a puppet-level
trigger, and the two do not compose.

**`[open]`: whether *play an idle* survives as a separate setting.** Once a trigger starts the
idle, that row is no longer a third base-driver behaviour — it is *ease* or *hold* plus a puppet
that happens to carry a trigger, and the scene has no animation to name. The two genuinely
distinct settings are *ease* and *hold*. Collapsing the third is a change to a `[decided]`
section and a product call, so it is recorded here rather than made. The sentence in
[what a source may do](#a-source-can-drive-the-puppet-and-nothing-else-decided) about a source
"triggering animations" waits on the same answer.

**Losing a source is a scene event.** A scene event is a named occurrence the scene raises, which
an animation may listen for ([vocabulary.md](../vocabulary.md)). **It carries no payload** — no
source name, no port, no address, no scene identity — because a puppet file must not be able to
learn which trackers or ports a person has, and that is far cheaper to settle before files exist.

**Scene events are named outward, which carries the weight here.** A plugin may one day wire into
a scene and raise events of its own, so the set of names is **open**. Two things follow:

- **A puppet references a scene event by name**, as it does a channel. [I3](../invariants.md)
  binds references to what the file contains; a channel and a scene event are both named outward,
  which is the case that rule already sets aside.
- **An unrecognised event name never fires, and is not a validation failure.** The scene that
  raises it may not be loaded, or the plugin may not be installed. A puppet carrying triggers for
  events nothing raises is an ordinary puppet.

**This does not reopen [I1](../invariants.md).** Matching a name against the events that were
raised is a lookup, not evaluation. What would cross the line is a condition, comparison or
expression attached to the match, and none exists.

**`[open]`: with several sources, whether loss is per source or per puppet.** The puppet never
learns which source, so the scene must decide what counts as lost.

## An animation is started by a trigger, and triggers are puppet data **[proposed]**

**Animation configuration lives in the puppet**, beside channel mappings and for the same
reason: it is how this puppet behaves, and it should not be redone per scene or per machine.
These are kept separate, because conflating them is how a format grows a state machine:

| | What it is | Where |
|---|---|---|
| **Commands** | Play, pause, stop, seek — the verbs | Runtime |
| **End behaviour** | What an animation does on reaching its last keyframe ([puppet.md](puppet.md)) | Puppet |
| **Triggers** | What issues a command, and when | Puppet |

**A trigger lives on the animation it starts and is only a start event.** It carries no target,
because the animation that owns it is the target, and no command, because the command is always
*start*. It names the **scene event** it waits for; *on load* and *source lost* are the two with a
use today, and the set is open. **Because the shape enforces the scope:** a trigger that cannot
name another animation cannot sequence one, so a state machine is inexpressible rather than
forbidden by a sentence someone later reads as advice.

**Stopping is a rule, not a trigger.** An animation started by an event that can clear is
released when it clears, blending out over each track's own blend-out duration, **measured from
the clear** — one clock, started by whichever thing released the track
([format.md](../format.md#how-an-animation-ends-proposed)). *Source regained* therefore
needs no trigger of its own, and a tracker that recovers never leaves an idle layered over live
tracking. *On load* does not clear, so what it starts runs to its end behaviour.

**Entering is the same rule read the other way: a track enters the sum over its own blend-in
duration, measured from the moment it enters.** Without it the animation a *source lost* trigger
starts appears at full strength on the frame the source dropped — the pop this mechanism already
exists to prevent at the other end, arriving at the worse moment of the two, because a dropped
tracker is when a streamer is least able to do anything about it. The duration is the **track's**,
as the blend-out duration is, so the parts of one idle may fade up at different rates.

**Nothing else covers it.** *Ease to a neutral pose* governs the base drivers only, and a
triggered animation composes on top of whichever resting behaviour the scene chose — so easing
the drivers smooths what the idle is added to and never the idle itself.

**Absent is zero**, as at the other end: a track that declares no blend-in enters at full
strength, and nothing fades in unless the file asks for it. **A wrap is not an entry, and neither
is a seek** — the track never left the sum, so there is nothing to re-enter. A looping idle fades
up once, when it starts, and never again.

**A person can always stop a playing animation**, and for an animation started *on load* and
held, that is the only exit — one started by an event that can clear is released when it
clears, so only *on load* leaves nothing to release it. The control surface lists what is playing and
what started it, and can stop any of them or all of them, by keyboard, without reloading. This
is a recovery path and not a state machine: it issues *stop* and never decides what plays next.
**It is also what stops an animation held after an *on load* start**, which is the one case with nothing else to release it.

**A trigger selects an event by name from an open set, and nothing it carries is evaluated.** No condition,
no comparison, no delay expression, no free string looked up at run time. The first of those
turns a puppet into a program, which [I1](../invariants.md) forbids.

**`[open]`: whether a source may issue commands over its port, and how it would name an
animation.** [A source can drive the puppet and nothing else](#a-source-can-drive-the-puppet-and-nothing-else-decided)
says a source may start animations, which this section does not reconcile with triggers being
puppet data started by scene events. Whatever the answer, a source addresses an animation by an
outward name, as it does a channel, never by a stored identifier ([I3](../invariants.md)).

## The input protocol is ours, and the channel vocabulary with it **[decided]**

Rigel2D defines the protocol and the set of channel names it carries. OpenSeeFace is **one
source implementation behind it**, an adapter like any other, not the native protocol.

**Because:** channel mappings live in the puppet (below), so a mapping is only worth storing if
a channel means the same thing whoever is sending it. **A name is not enough for that, and the
vocabulary therefore pins more than names.** Per channel it fixes the unit, the numeric range,
the zero point, the sign, and the channel's [semantic class](../vocabulary.md) — whether the
number is an absolute measurement, a modelled activation, or a value already relative to the
sender's own running baseline.

Each of those is a thing widely used trackers disagree on today, for the same quantity, in ways
that invert or rescale a rig rather than merely degrade it
([2026-11-26-tracker-interchange.md](../research/2026-11-26-tracker-interchange.md)). Eye
openness alone is emitted with three different zero points and two different signs across
common sources, and one of them emits two mutually incompatible eye values itself. Pinning only
the name is what VMC does, and it is why a VMC adapter cannot be a pass-through.

**And pinning all of that is still not sufficient**, which is the part most easily assumed away.
A specified range is not the range a person produces: a real user's hardest squint reads 0.80
against a nominal maximum of 1, and natural head movement reaches about two-thirds of a nominal
angular range. That residual gap is per person and per camera, not per tracker, and it is
closed by normalisation rather than by specification — below.

It also fits the extensibility story: anything that can open a socket can speak this protocol,
and adapting a tracker that speaks something else is writing a small program, not loading code
into ours.

**The transport is a tech-design question, not a requirement.** One consequence is worth
carrying into it: a transport a web page can reach needs origin checks, and one it cannot
removes that concern entirely rather than mitigating it.

### Channels have default names, and those names are what travels **[proposed]**

Every channel in Rigel2D's vocabulary has a **default name**, and a source's channels can be
**renamed in Live**, per source. Almost nothing renames anything, and that is the point: two
machines running different trackers both present `head_yaw` under its default name, so a
delivered puppet's mappings resolve on arrival without being touched. Portability comes from
the defaults being standard rather than from the puppet knowing anything about the source.

Renaming exists for the narrow case it is needed for — two sources of the same kind, which is
an experiment rather than a setup. The ordinary multi-source case is a tracker and something
else, an emote feed say, whose names do not collide in the first place.

**A mapping names a channel per axis of its parameter, and may name a source.** The channels
are per axis so that a two-dimensional parameter can be driven from two channels — eye
direction from an x and a y — which is the case such a parameter exists for. The source half is
one per mapping rather than per axis, is optional, and is the niche case; absent, the mapping
takes each channel from whichever source supplies it.

### Normalisation is the recipient's, shaping is the rigger's **[proposed]**

One word — "range" — covers two transformations, and putting them in one place is what makes a
delivered puppet need re-tuning. They are split here.

| | Varies with | Lives in |
|---|---|---|
| **Normalisation** | The person, the camera, the tracker | The source, in Live's configuration |
| **Response curve** | The puppet, and taste | The mapping, in the puppet |

**Normalisation is per machine and belongs to the source**, because the variance it corrects is
a person's face at a person's desk. Storing it per puppet would make the recipient redo it for
every puppet they own — the same cost this document cites against putting mappings in a scene.
Calibrated once, it applies to everything they are ever handed.

**Response curves are authored work and travel with the puppet.** A mapping carries one per axis
of its parameter. A rigger deciding this eye shuts fully at seven tenths of the axis, or that
this parameter should read dramatically rather than faithfully, is expressing intent about
*this rig*, and it is exactly what a recipient should not have to recreate.

**Each curve is defined over its normalised channel, never over raw values.** This is what makes
it portable: its input is a calibrated axis rather than whatever the rigger's webcam happened
to produce. **Its stored points need not span that channel**: a curve may be stored over part
of it and holds its first and last value outside what it stores, so *defined over the
normalised channel* describes the domain the curve answers for and not the extent of what is
written down ([evaluation.md](../evaluation.md)). Without the normalisation layer beneath it a stored curve would be as unportable as
a stored raw range, and would be better not stored at all.

**Calibration is offered, never required.** An uncalibrated source uses the channel's specified
range and works; the puppet moves on first run. Nothing about calibration may block a source
connecting, a scene loading, or a frame rendering — the rule in
[Nothing stops the puppet rendering](#nothing-stops-the-puppet-rendering-decided) does not have
an exception here. What calibration buys is the last of a person's range, and a beginner should
reach it by being offered it rather than by being stopped until they do it.

**Live shows which source each mapped channel is arriving from.** A collision is a thing the
user should see rather than deduce: where two connected sources supply one name and the mapping
does not say which is meant, Live reports it and the user resolves it by renaming one source's
channel or by qualifying the mapping. It is reported, never silently resolved by an ordering —
a puppet that reacts to the wrong tracker is indistinguishable, on stream, from one that is
broken.

**`[open]`: whether a mapping carries damping**, so that a parameter settles into a new value
rather than following its input instantly. A tracker that drops a frame, or recovers one, moves
a channel abruptly, and smoothing that is the recipient's job by the same argument the rest of
this section makes. It belongs to the mapping rather than to the parameter, because what needs
smoothing is the *input*: a parameter is also driven by animation tracks and by physics, and
neither wants a filter between it and its own evaluation. Nothing in the evaluation pass assumes
either answer — damping here would shape the base driver at stage 1 and change no other stage —
so this waits on Live's design rather than blocking it.

## A source can drive the puppet and nothing else **[decided]**

The input port is the application's only network surface and it is treated as untrusted.

- **It binds to loopback, and the first release does nothing else.** Off-machine sources —
  which phone-based tracking needs — are **not rejected, only deferred**; the design must not
  preclude them. When they arrive the shape is already settled: an explicit opt-in made in the
  running application, never on by default, with a visible indication while it is on. Whether
  that indicator is sufficient on its own, or wants an address allow-list or a pairing step, is
  decided then and not now.
- **A scene never enables off-machine listening.** Scenes are files that strangers share, and
  "open my port to the network" must not be able to arrive inside one.
- **A source may set channel values and start animations. It may do nothing else** — not load
  a puppet, not change the scene, not touch the filesystem, not reconfigure output.
- **Channel values are finite and clamped to the parameter's range before any binding is
  evaluated.** A source cannot deform a puppet past its authored extremes, and a NaN never
  reaches the renderer.
- **The port is bounded** — message size, the number of distinct channel names, and the length
  of a name. Channel names being an open vocabulary is the point of the design and also the way
  a flood exhausts memory, so the cap is what makes the openness safe.

## Channel mappings are puppet data, and Live writes them **[decided]**

The mapping from a channel to a parameter is stored **in the puppet**, not in the scene, and it
is **edited in Live** rather than in Studio.

**Why it is in the puppet:** mapping a tracker onto a rig is real work, done once. Storing it
with the puppet means a delivered puppet moves and reacts for whoever receives it, which is the
whole beginner story. Storing it in a scene would mean redoing it for every scene, and losing it
when a puppet is handed on.

**Why Live edits it:** mapping is tuned by watching yourself move, which only Live can show.
Live receives the tracking data and renders the result, so it is the only place the feedback
loop is closed.

**Live does not need to understand the whole puppet format to do this.** It loads what it
renders and what it maps, and carries everything else through untouched — the same rule that
lets any build open a file carrying data it does not recognise
([puppet.md](puppet.md#a-build-works-with-what-it-understands-and-preserves-the-rest-decided)). The
mechanism was built for format versions and extensions; Live writing mappings is the same
problem and gets the same answer for free.

Consequences that follow:

- **Live writes puppet files, so [I7](../invariants.md#i7-a-failed-save-never-damages-the-previous-file) binds Live too.** Every write goes through the one atomic-write path. Live is not a read-only application and must not be built as though saving were Studio's problem.
- **It must be unmistakable what saving does.** Inochi Session's equivalent is confusing — "save to file" does not make clear *what* is written or *where*, and a user can reasonably think they are saving a scene when they are modifying a puppet. The interface names the puppet being changed, and what in it changes, before it changes.
- **Two mapping setups for one puppet is not supported**, and is expected to be rare. If it is wanted later, the answer is named mapping profiles in the puppet, or a plugin — not moving mappings back into the scene.

### A puppet changed on disk since it was loaded **[proposed]**

Live writes mappings into a puppet file while Studio may hold that same puppet open, so a save
must not silently discard the other application's work. **There is no locking.** The file is the
user's and a text editor can change it too, so a lock would be a promise the system cannot keep.

A save compares a content hash against the one recorded at load or last save. Where the only
difference is channel mappings, the mappings are re-read from disk and the rest is kept. That
merge is tractable because mappings are a bounded part of the format and every reference is by
stable identifier ([I3](../invariants.md)). Where a targeted merge is not possible, the user is
warned and chooses to overwrite or cancel. Nothing is ever silently discarded. The checks are in
[ops.md](../concerns/ops.md).

**A second running instance is not a special case.** Nothing prevents one, for the same reason
nothing locks the file: the rule above is written against *anything* having changed the file,
including another copy of the same application, and a mechanism that recognised our own second
instance would still not recognise the text editor. The hash comparison is the whole answer.

## What a scene is, and what it is not **[decided]**

A scene holds a background, the puppets and images in it, and where each one sits. That is all,
deliberately.

**Nothing about the machine is scene content.** The output device, window placement and the
input port are application configuration. Two reasons: a scene stays portable, so the file being
findable and shareable costs nothing; and *a scene never enables off-machine listening* becomes
true by construction rather than by a check that could be forgotten.

**Anything more elaborate than placement is a puppet.** An animated or interactive background is
a puppet with its own rig, and the scene merely places it. This is a workaround in form and the
right shape in substance: Live gets exactly one thing it knows how to render, and scene
complexity has somewhere to go that is already specified and already validated.

**Live accepts plain image files in a scene**, without the user having to make a puppet first.
Whether an image is internally a one-part puppet or its own kind of scene item is a tech-design
question and deliberately left there — it does not change what the user does.

### Where scenes live **[decided]**

Scenes are stored in a directory Live manages, and the user reaches them through Live's
interface rather than through a file dialog. They are not documents in the sense a puppet is
one: nobody is expected to curate a folder of them.

The file is still findable, still a plain validated file, and can still be shared by hand. That
is a property of being honest about storage, not an invitation — and a scene that arrives from
elsewhere is untrusted input like any other file.

## A scene survives being interrupted **[proposed]**

Scene changes are written as they happen, not only on exit, and written atomically — a crash or
a kill mid-stream cannot corrupt a scene. After a crash, relaunching restores the scene and
resumes with no setup.

A scene refers to a puppet by an **absolute path together with the puppet's own identifier**
([puppet.md](puppet.md#every-entity-has-a-stable-identity-proposed)), so that editing a puppet does not
break the scene that uses it. Absolute rather than relative, because a scene lives in a
directory Live manages while puppets live wherever the user keeps them, and a relative path
between those two is long and snaps the moment anything is reorganised.

The cost is that a moved or renamed puppet breaks the reference — the common case, far more
than a scene moving between machines. **Recovery is how that is handled, and the exact mechanism
is `[open]`.** What is settled is the shape: the scene still loads, the missing item is dormant,
and the control surface offers to locate it, skip it, or skip all like it. It cannot be a modal
asked during load, for the reason in
[Nothing stops the puppet rendering](#nothing-stops-the-puppet-rendering-decided) above.

### A scene that crashes Live **[proposed]**

A relaunch after a crash during a load restores the scene, **except** the item that was being
loaded when the last launch died, which comes back **dormant** — the state this document already
defines for an item that cannot be loaded. Recovering the rest of the setup is the point;
retrying the item that killed it is how a loop starts on stream day.

Once a crash has happened there is no stream left to save, so the goal is recovering the setup
rather than continuity. The mechanism and its checks are in [ops.md](../concerns/ops.md).

## Editing a scene while streaming **[open]**

Whether a scene can be changed while Live is performing it, and whether there is a locked state
that prevents it, is undecided. Nothing may assume either answer.

Off-machine sources are **deferred rather than open** — the position is settled above, under
*A source can drive the puppet and nothing else*.

