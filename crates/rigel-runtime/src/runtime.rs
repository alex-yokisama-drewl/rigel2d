//! An installed puppet, and the pass over it.
//!
//! `docs/runtime.md` draws the boundary this type sits on: **the applications
//! own every decision a person makes; the runtime owns everything that follows
//! from one.** So there is no load here — [`rigel_format::load`] is a value
//! returning function and a caller installs what it produced — no window, no
//! dialog, and no interface.

use rigel_format::{Id, Puppet};

use crate::clamp::ClampReport;
use crate::composing;
use crate::counters::Counters;
use crate::deforming::{self, JointFrame};
use crate::driving::{self, Playback};
use crate::handle::{AnimationHandle, ChannelHandle, NodeHandle, ParameterHandle};
use crate::input::{InputRefused, SceneEvent, Timestep};
use crate::physics::{self, Simulation};
use crate::pose::Pose;
use crate::resolve::Resolved;
use crate::tree;

/// Which application a runtime is embedded in.
///
/// # Why this exists, given that the pass is one pass
///
/// `DET-3` evaluates the same puppet and inputs *through the runtime as
/// embedded in Studio and as embedded in Live* and asserts bit-identical
/// geometry — the disagreement the shared runtime exists to prevent. That
/// criterion needs two things to compare, and the honest way to give it two is
/// to name the embedding rather than to build a second code path for it to
/// find.
///
/// **It selects nothing in the pass**, and the test is what keeps that true.
/// `docs/evaluation.md` states the whole of the difference: Studio differs in
/// what drives stage 2 — a rigger dragging a parameter rather than a tracker,
/// which is [`Runtime::drive_parameter`] rather than
/// [`Runtime::set_channel`] — and in drawing gizmos **outside** the render
/// surface, which is not this crate's at all
/// ([I2](../../../docs/invariants.md)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Embedding {
    Studio,
    Live,
}

/// A puppet installed for evaluation.
///
/// # Installing is separate from loading, and cannot fail
///
/// `docs/runtime.md`: a load produces a complete, validated puppet or it
/// produces nothing, and only then is it installed. That is why
/// [`Runtime::install`] takes a [`Puppet`] by value and returns a `Runtime`
/// rather than a `Result` — there is no partially constructed puppet for
/// [I4](../../../docs/invariants.md) to be broken by, because the failure
/// happened before anything here was reached (`PHYS-8`).
///
/// # What install does that the frame loop therefore does not
///
/// Every stored identifier resolves to a handle **once, here**
/// ([I3](../../../docs/invariants.md)), the previous-frame transform store is
/// allocated here, and every playback state a puppet can reach exists here —
/// so that issuing a playback command allocates nothing
/// (`docs/concerns/performance.md`, *The frame loop* and *Physics timing*).
///
/// A playing animation remembers **whether it is playing and where its
/// playhead is**, which is what stage 2 needs to add a track's contribution
/// and all it needs. Task 8 of `docs/wip/s4-evaluation-pass.md` owns what
/// playing *over time* costs — the blend a release and a stop declare, and a
/// seek that is logarithmic rather than a scan — and may want more state than
/// two fields; what it must not do is allocate it when a command is issued.
pub struct Runtime {
    /// Private throughout, so that the only route to a `Runtime` is an
    /// install, which is the moment every identifier resolves to a handle.
    embedding: Embedding,
    /// The puppet as it was installed. **Evaluation never writes back**, so
    /// this is what a save of a running puppet saves.
    puppet: Puppet,
    /// Every stored identifier, resolved. Built once, here, and read by every
    /// stage — never rebuilt, and never searched by identifier in a frame.
    resolved: Resolved,
    /// The posed tree, allocated at install and reset per frame.
    pose: Pose,
    /// Every chain deformer's posed joint frames, laid out by
    /// [`crate::resolve::ResolvedChain::at`].
    ///
    /// Stage 6's own scratch, written whole by the walk each frame and read
    /// by the blend immediately after. Allocated here for the reason the
    /// simulation's store is: a buffer sized on first use is first-use work
    /// inside the frame loop (`WORK-4`). It is not part of the [`Pose`]
    /// because nothing outside the pass reads it — what a caller sees of a
    /// posed chain is the geometry beneath it.
    joint_frames: Vec<JointFrame>,
    /// Every physics node's running state, the **anchor each one reads a
    /// frame late**, and what the last frame's simulation produced.
    ///
    /// The previous-frame transform store physics needs lives in here rather
    /// than beside the pose, because what a physics node reads is its own
    /// anchor — its origin after its *ancestors'* transforms — and not the
    /// accumulated transform stage 5 produced for it, which already carries
    /// its own displacement. [`crate::physics`] says what that distinction
    /// costs when it is got wrong.
    ///
    /// Allocated here rather than on the frame that wants it, because a store
    /// created lazily is first-use work inside the frame loop
    /// (`docs/concerns/performance.md`, *Physics timing*). It is written once
    /// per frame and read once per frame, so nothing is ever copied or
    /// swapped. **Never written back into the puppet** (`PHYS-8`).
    simulation: Simulation,
    /// The clamp edges this frame crossed, cleared at the start of each one.
    ///
    /// At most one edge per axis per frame, so the capacity reserved at
    /// install is the bound and a frame never grows it (`CLAMP-5`).
    clamp_reports: Vec<ClampReport>,
    /// Whether each parameter **axis** was clamping at the end of the last
    /// frame, laid out by [`Resolved::parameter_spans`].
    ///
    /// The whole of what makes the reporting edge-triggered: a report is
    /// emitted where this disagrees with what the frame found, and nowhere
    /// else (`CLAMP-5`).
    clamping: Vec<bool>,
    /// Stage 1's input: the latest value of every channel a source is
    /// sending, or `None` for a channel with no data.
    ///
    /// **Latest value wins and the queue never grows** — a source sending
    /// faster than the frame rate has its intermediate values discarded
    /// rather than buffered (`docs/evaluation.md`).
    channels: Vec<Option<f64>>,
    /// Studio's drive, flat, one run per parameter and laid out like the
    /// pose's own parameter buffer.
    drive: Vec<f32>,
    /// Which parameters Studio is holding.
    driven: Vec<bool>,
    /// One playback state per animation, allocated here so that issuing a
    /// playback command allocates nothing (`docs/concerns/performance.md`).
    playback: Vec<Playback>,
    counters: Counters,
}

impl Runtime {
    /// Installs a puppet, for an unnamed embedding.
    ///
    /// Equivalent to [`Runtime::install_for`] with [`Embedding::Live`]; the
    /// spelling most tests and both applications want, since the embedding
    /// selects nothing.
    pub fn install(puppet: Puppet) -> Runtime {
        Runtime::install_for(Embedding::Live, puppet)
    }

    /// Installs a puppet, for a stated embedding (`DET-3`).
    pub fn install_for(embedding: Embedding, puppet: Puppet) -> Runtime {
        let (resolved, name_resolutions) = Resolved::of(&puppet);
        let mut pose = Pose::at_rest(&resolved);
        // Every scratch buffer a frame needs, sized **here**: sizing one on
        // first use is first-use work after frame one (`WORK-4`).
        let mut joint_frames = vec![JointFrame::default(); resolved.joints];
        let mut counters = Counters {
            name_resolutions,
            // Install's, every one of them: the frame loop derives no
            // influence, so these never move again.
            influence_derivations: resolved.influence.derivations,
            origin_derivations: resolved.influence.origin_derivations,
            points_outside_a_cage: resolved.influence.outside,
            joint_walks: 0,
            joint_contributions: 0,
            // Install's pass over the rest state fills this below, exactly as
            // it fills `joint_walks`: stage 6 runs here so that the installed
            // pose is the one the first `advance` reproduces.
            vertices_deformed: 0,
            // Stages 3 and 4 do not run at install, so no binding has been
            // evaluated yet.
            binding_evaluations: 0,
        };
        // The installed rest state is a **posed** tree, not a half-filled
        // buffer: stage 5 and the geometry it feeds run once here, so that
        // `Runtime::pose` before the first `advance` is the puppet at rest
        // rather than every vertex at the origin.
        tree::tree_transform(&resolved, &mut pose);
        tree::geometry(&resolved, &mut pose);
        // Stage 6 over the rest state too, so that the installed pose is the
        // one the first `advance` reproduces: at rest every deformer
        // contributes exactly zero, and asserting that it does is `DEF-6`.
        // It walks each chain once, which is why `joint_walks` starts at the
        // chain count rather than at zero.
        deforming::deforming(&resolved, &mut pose, &mut joint_frames, &mut counters);
        Runtime {
            embedding,
            // Every bob at rest on its own arm, read off the transforms stage
            // 5 has just produced — so a puppet that has never been advanced
            // hangs where it was authored rather than at the origin, and two
            // loads give an identical first frame (`PHYS-8`).
            simulation: Simulation::at_rest(&resolved, pose.accumulated()),
            clamp_reports: Vec::with_capacity(resolved.rest_parameters.len()),
            clamping: vec![false; resolved.rest_parameters.len()],
            channels: vec![None; resolved.channels.len()],
            drive: vec![0.0; resolved.rest_parameters.len()],
            driven: vec![false; resolved.parameters.len()],
            playback: vec![Playback::default(); resolved.animations.len()],
            counters,
            joint_frames,
            pose,
            resolved,
            puppet,
        }
    }

    /// Which application this runtime was installed for.
    pub fn embedding(&self) -> Embedding {
        self.embedding
    }

    /// The installed puppet, unchanged by anything the pass did.
    ///
    /// **Evaluation never writes back.** A save of this is a save of what was
    /// loaded: `CLAMP-4` saves while a parameter is clamping and asserts the
    /// bytes, `PHYS-2` asserts no authored value was rewritten by a
    /// displacement, and `CHAIN-2` asserts a chain deformer never bakes itself
    /// into offsets.
    pub fn puppet(&self) -> &Puppet {
        &self.puppet
    }

    /// What this runtime has counted since it was installed.
    pub fn counters(&self) -> Counters {
        self.counters
    }

    // ---------------------------------------------------------- resolution

    /// Every node, in the tree's own preorder — which is draw order, the one
    /// thing order is allowed to decide (`docs/format.md`).
    ///
    /// Borrowed rather than cloned: draw order is what the render stage walks
    /// **every frame**, and returning an owned vector would put one allocation
    /// per frame against a budget that is zero
    /// (`docs/concerns/performance.md`). `concern_the_frame_loop_allocates_nothing`
    /// measures [`Runtime::advance`] alone, so it would not have caught it.
    pub fn nodes(&self) -> &[NodeHandle] {
        &self.resolved.preorder
    }

    /// Every parameter, in **identifier** order.
    ///
    /// Not presentation order, which is the rigger's and is
    /// [`Runtime::mapping_targets`]'s (`ORD-1`). This is the order the stored
    /// collection is in, and the order a test walks when it has to say
    /// *everything else was unchanged* (`TRACK-2`).
    pub fn parameters(&self) -> Vec<ParameterHandle> {
        self.resolved.parameters_by_identifier()
    }

    /// Every animation, in identifier order.
    pub fn animations(&self) -> Vec<AnimationHandle> {
        self.resolved.animations_by_identifier()
    }

    /// The handle for a stored node identifier, or `None` if the puppet has no
    /// such node.
    ///
    /// Resolution, which happens at install and whenever a caller comes in
    /// from the outside with an identifier — never inside the pass.
    pub fn node(&self, id: Id) -> Option<NodeHandle> {
        self.resolved.node(id)
    }

    /// The handle for a stored parameter identifier.
    pub fn parameter(&self, id: Id) -> Option<ParameterHandle> {
        self.resolved.parameter(id)
    }

    /// The handle for a stored animation identifier.
    pub fn animation(&self, id: Id) -> Option<AnimationHandle> {
        self.resolved.animation(id)
    }

    /// Everything this install resolved, for the stages that read it.
    ///
    /// Crate-internal, and it must stay so: a public route to the resolved
    /// form would be a public route to the indices
    /// [I3](../../../docs/invariants.md) exists to keep out of a file. What
    /// reads it from outside this module is [`crate::render`], which builds
    /// its draw plan from the tree, the masks and the textures as they were
    /// resolved here rather than resolving them a second time.
    pub(crate) fn resolved(&self) -> &Resolved {
        &self.resolved
    }

    /// The identifier a node handle resolved from.
    ///
    /// For a report or a message, which names an entity by identifier and
    /// never by name. Not frame-loop work.
    pub fn node_id(&self, node: NodeHandle) -> Id {
        self.resolved.nodes[node.0].id
    }

    /// The identifier a parameter handle resolved from.
    pub fn parameter_id(&self, parameter: ParameterHandle) -> Id {
        self.resolved.parameters[parameter.0].id
    }

    /// The identifier an animation handle resolved from.
    pub fn animation_id(&self, animation: AnimationHandle) -> Id {
        self.resolved.animations[animation.0].id
    }

    // --------------------------------------------------------------- input

    /// Resolves a channel name to a handle, **when a source connects**.
    ///
    /// `None` when the puppet carries no channel mapping of that name: a
    /// source may send channels a puppet does not use, and that is ordinary
    /// rather than an error.
    ///
    /// Takes `&mut self` because resolving is the thing being counted
    /// ([`Counters::name_resolutions`]) and because this is the moment the
    /// name stops being used: everything after it carries the handle.
    pub fn connect_channel(&mut self, name: &str) -> Option<ChannelHandle> {
        // Counted whether or not the puppet knows the name: what the
        // counter measures is the work of resolving one, and a source sending
        // a channel this puppet does not use did that work too.
        self.counters.name_resolutions += 1;
        self.resolved.channel(name)
    }

    /// Sets a channel's current value. Latest wins; nothing is buffered.
    ///
    /// **The value is already normalised.** Stage 1 is: finite check,
    /// normalisation, response curve, clamp — and normalisation is *per
    /// machine*, held in Live's configuration, never puppet data
    /// (`docs/requirements/performing.md`). It is applied before anything here
    /// sees a value, so what arrives is on the channel's specified range and
    /// what this crate owns is the finite check, the mapping's response curve
    /// and the clamp.
    ///
    /// The finite check is here, at the boundary, and the clamp is not: a
    /// value is clamped to the *parameter's* range, which is reached only
    /// after the curve (`docs/runtime.md`, *The input boundary*).
    pub fn set_channel(&mut self, channel: ChannelHandle, value: f64) -> Result<(), InputRefused> {
        if !value.is_finite() {
            return Err(InputRefused::NotFinite);
        }
        if self.channels.get(channel.0).is_none() {
            return Err(InputRefused::NoSuchChannel);
        }
        // **The base-driver slot is held by whoever claimed it first**, and
        // the other claimant is told. Without this, which driver wins is
        // decided by call order: driving first and then sending would take
        // the `driven` branch in stage 1 and discard this value in silence,
        // while sending first and then driving is refused by
        // [`Runtime::drive_parameter`]. Deciding by call order is precedence,
        // which `docs/evaluation.md` *2. Driving* says this project does not
        // use.
        //
        // A channel reaches its parameter through the mappings resolved at
        // install, so this is an indexed read and no name resolution.
        for mapping in &self.resolved.channels[channel.0].mappings {
            if let Some(parameter) = self.resolved.mappings[*mapping].parameter
                && self.driven[parameter.0]
            {
                return Err(InputRefused::AlreadyDriven {
                    parameter: self.resolved.parameters[parameter.0].id,
                });
            }
        }
        self.channels[channel.0] = Some(value);
        Ok(())
    }

    /// Every channel has no data from the next frame on.
    ///
    /// **A parameter whose base driver has no data rests at its neutral
    /// keypoint** — not at whatever a channel value of zero maps to, because a
    /// response curve need not be centred on zero (`LOST-1`).
    ///
    /// Separate from raising [`SceneEvent::SOURCE_LOST`] deliberately: the
    /// scene decides what counts as a lost source and the puppet decides what
    /// to do about it, and whether loss is per source or per puppet is
    /// `[open]` (`docs/requirements/puppet.md`). This is the data stopping;
    /// [`Runtime::raise`] is the scene saying so.
    pub fn lose_sources(&mut self) {
        self.channels.fill(None);
    }

    /// Studio's drive: a rigger holding a parameter at a value.
    ///
    /// The one place Studio and Live differ in stage 2
    /// (`docs/evaluation.md`). The value occupies the parameter's **base
    /// driver** slot, which is why it is refused with
    /// [`InputRefused::AlreadyDriven`] when that slot has data — a physics
    /// node driving the parameter, or a channel that is sending. *Two base
    /// drivers on one parameter is a validation failure, not a precedence
    /// question*, and the same rule has to hold for a driver that arrives from
    /// an application rather than from the file.
    ///
    /// One coordinate per axis, or [`InputRefused::WrongArity`].
    pub fn drive_parameter(
        &mut self,
        parameter: ParameterHandle,
        value: &[f64],
    ) -> Result<(), InputRefused> {
        let declared = &self.resolved.parameters[parameter.0];
        let (id, axes, mapping, by_physics) = (
            declared.id,
            declared.axes,
            declared.mapping,
            declared.driven_by_physics,
        );
        if value.len() != axes {
            return Err(InputRefused::WrongArity {
                parameter: id,
                axes,
                found: value.len(),
            });
        }
        // The finite check, which is stage 1's first step and applies to a
        // value arriving from an application exactly as to one arriving from
        // a source.
        //
        // **Judged after narrowing to `f32`**, which is the precision the
        // pass evaluates in (`docs/evaluation.md`), and which subsumes the
        // check on the `f64` that arrived. A finite `f64` of 1e300 narrows
        // to infinity, and stage 2's clamp would then park the parameter on
        // a **range edge** — where `CLAMP-3` requires a non-finite value to
        // rest at the **neutral** keypoint, because an edge is a value
        // somebody might have meant and neutral is the one value every
        // parameter declares as rest.
        if value
            .iter()
            .any(|coordinate| !(*coordinate as f32).is_finite())
        {
            return Err(InputRefused::NotFinite);
        }
        // Studio's drive takes the **whole** parameter's base-driver slot, so
        // a mapping sending on any one of its axes occupies it: a drive that
        // took the axes nothing was sending on would be two base drivers on
        // one parameter, decided per axis and per frame.
        let occupied = by_physics
            || mapping.is_some_and(|at| {
                self.resolved.mappings[at]
                    .channels
                    .iter()
                    .any(|channel| self.channels[channel.0].is_some())
            });
        if occupied {
            return Err(InputRefused::AlreadyDriven { parameter: id });
        }

        let start = self.resolved.parameter_spans[parameter.0];
        for (axis, coordinate) in value.iter().enumerate() {
            self.drive[start + axis] = *coordinate as f32;
        }
        self.driven[parameter.0] = true;
        Ok(())
    }

    /// Releases a parameter Studio was driving, leaving its declared base
    /// driver to it again — or nothing, in which case it rests at its neutral
    /// keypoint.
    pub fn release_parameter(&mut self, parameter: ParameterHandle) {
        self.driven[parameter.0] = false;
    }

    /// The parameters Live offers as mapping targets, **in the rigger's
    /// order**.
    ///
    /// Three rules meet here and all three are asserted on this one function:
    ///
    /// - the order is the stored presentation order, ties broken by
    ///   identifier, a parameter with none sorting after those with one
    ///   (`ORD-1`, `docs/format.md`);
    /// - `mappable: false` **hides and does not forbid** — presentation, never
    ///   validation (`MAP-1`);
    /// - **a parameter carrying a channel mapping is offered whatever the flag
    ///   says**, so there is no state in which a file calls a parameter
    ///   unmappable while something is in fact mapped to it (`MAP-2`). The
    ///   derived value is never written back (`MAP-3`).
    pub fn mapping_targets(&self) -> Vec<ParameterHandle> {
        self.resolved.mapping_targets.clone()
    }

    // ------------------------------------------------------------ playback

    /// Starts an animation.
    ///
    /// **Allocates nothing** — every playing state a puppet can reach exists
    /// from install, because a command issued at the moment a source drops is
    /// a command issued in the frame loop
    /// (`docs/concerns/performance.md`).
    ///
    /// Starting one that is already playing restarts nothing and is not an
    /// error: there is no precedence between animations and no replacing mode,
    /// so an animation is playing or it is not.
    pub fn play(&mut self, animation: AnimationHandle) {
        if !self.resolved.animations[animation.0].startable {
            return;
        }
        let state = &mut self.playback[animation.0];
        if state.playing {
            return;
        }
        state.playing = true;
        state.playhead = 0.0;
        // Entering the sum, which is the moment a blend-in is measured from
        // (`docs/evaluation.md`, `BLEND-2`).
        state.since_entry = 0.0;
    }

    /// Stops an animation, which then contributes nothing (`END-2`).
    ///
    /// **A stop takes effect at once, and does not ramp.** `END-2` asks that
    /// a stopped animation contribute nothing *once any blend it declares has
    /// completed*, which a stop taking effect immediately satisfies.
    ///
    /// **A stop is not a release**, which is why it does not use
    /// `blend_out_duration`. `docs/format.md`, *How an animation ends*, settles
    /// that the duration is measured from the moment a track leaves the sum,
    /// and names the two things that release a track: the playhead reaching
    /// the last keyframe under the `release` end behaviour, and a **clearing
    /// event**. Stopping is neither — it is what a person does, and
    /// `requirements/performing.md` has it as the recovery path that never
    /// decides what plays next.
    ///
    /// The clearing-event release is **not built**: it needs a scene raising
    /// events, which this phase does not reach. When it arrives it carries
    /// its own clock, because its release begins at a playhead position
    /// nothing else records; `driving::blend_weight` reads the ramp off
    /// `playhead - length` only because that *is* the elapsed time in the one
    /// case where the end behaviour started the release.
    pub fn stop(&mut self, animation: AnimationHandle) {
        self.playback[animation.0].playing = false;
    }

    /// Whether an animation is playing.
    ///
    /// `false` for an animation whose end behaviour this build does not
    /// understand, which **never starts** — not even when its trigger fires
    /// (`UNF-1`, `docs/format.md`).
    pub fn is_playing(&self, animation: AnimationHandle) -> bool {
        self.playback[animation.0].playing
    }

    /// Moves a playing animation's playhead to a stated time.
    ///
    /// A **time jump never scans** (`docs/concerns/performance.md`): seeking
    /// is logarithmic in the worst case, so scrubbing a minute-long timeline
    /// costs what seeking one keyframe costs. The sampling route for a
    /// criterion with committed times — seek, then advance by a zero timestep
    /// to evaluate exactly there (`INTERP-1`, `LONG-1`, `LONG-2`).
    ///
    /// **The seek itself is this task's only because stage 2 needs a
    /// playhead to sample at.** That it is logarithmic rather than a scan is
    /// `LONG-3`'s and task 8's; what makes it one here is that the
    /// bracketing keyframe is found by binary search on every sample rather
    /// than by a cursor walked forward.
    pub fn seek(&mut self, animation: AnimationHandle, seconds: f64) {
        self.playback[animation.0].playhead = if seconds.is_finite() { seconds } else { 0.0 };
    }

    /// Where a playing animation's playhead is, or `None` when it is not
    /// playing.
    ///
    /// **Wrapped, not accumulated** (`docs/concerns/performance.md`): a
    /// looping playhead that accumulated elapsed time would drift in float
    /// after hours, and the drift appears only hours into a stream.
    pub fn playhead(&self, animation: AnimationHandle) -> Option<f64> {
        let state = &self.playback[animation.0];
        state.playing.then_some(state.playhead)
    }

    /// The scene says something happened.
    ///
    /// Starts **exactly the animations whose own triggers name this event**,
    /// and nothing else — a trigger carries no target, because the animation
    /// that owns it is the target, and no command, because the command is
    /// always *start* (`LOST-4`). Matching a name against the events raised is
    /// a lookup and not evaluation, so [I1](../../../docs/invariants.md) is
    /// untouched: nothing a trigger carries is interpreted.
    ///
    /// An event nothing in the puppet waits on does nothing, and an event name
    /// the puppet carries that no scene raises never fires (`LOST-3`).
    pub fn raise(&mut self, event: &SceneEvent) {
        for at in 0..self.puppet.animations.len() {
            // Comparing two strings already held, which is why firing a
            // trigger allocates nothing (`docs/concerns/performance.md`).
            let waits = self.puppet.animations[at]
                .triggers
                .iter()
                .any(|trigger| trigger.event == event.name);
            if !waits || !self.resolved.animations[at].startable {
                continue;
            }
            let state = &mut self.playback[at];
            if !state.playing {
                state.playing = true;
                state.playhead = 0.0;
                // The same entry as [`Runtime::play`]'s, and `BLEND-2`
                // asserts the two routes are one moment rather than two
                // mechanisms.
                state.since_entry = 0.0;
            }
        }
    }

    // -------------------------------------------------------------- frames

    /// Runs one pass — stages 1 to 6 — and returns what it produced.
    ///
    /// **Stage 7 is not here.** This feature produces a posed tree and draws
    /// nothing; the command stream and the backend are S5's.
    ///
    /// Physics takes whole fixed steps out of this interval and **discards the
    /// excess beyond the catch-up cap**: a two-second stall must not produce
    /// two seconds of catch-up motion, which is a visible lurch and unbounded
    /// work inside the frame loop ([I5](../../../docs/invariants.md)). Hair
    /// that did not move is the right failure.
    ///
    /// Allocates nothing (`docs/concerns/performance.md`; a budget, not an
    /// invariant — see [I5](../../../docs/invariants.md)).
    pub fn advance(&mut self, timestep: Timestep) -> &Pose {
        // The frame's own bookkeeping, which is all of the loop that does not
        // belong to a stage: what a caller reads about this frame is cleared,
        // and every buffer goes back to the rest state for the stages to write
        // over.
        self.clamp_reports.clear();
        self.pose.begin_frame(&self.resolved);

        // Every playhead moves before any stage samples one, so that a seek
        // followed by a zero timestep evaluates exactly where the seek left
        // it.
        driving::advance_playheads(&self.resolved, &mut self.playback, timestep.as_seconds());

        // Physics, which is the one stage that reads backwards: each node
        // reads the previous frame's accumulated transform of **its own**
        // node, once, and takes whole fixed steps out of this interval,
        // discarding the excess beyond the catch-up cap. It runs before
        // stage 1 because a physics output is a **base driver**
        // (`docs/evaluation.md`), and its displacement waits until after the
        // bindings at stage 4.
        physics::simulate(&self.resolved, &mut self.simulation, timestep.as_seconds());
        physics::drive(&self.resolved, &self.simulation, &mut self.pose);

        // Stage 1, input: the response curve and the clamp, the finite check
        // having happened at the boundary.
        driving::input(
            &self.resolved,
            &self.channels,
            &self.drive,
            &self.driven,
            &mut self.pose,
        );

        // Stage 2, driving: one base driver, every playing track added, one
        // clamp.
        driving::driving(
            &self.puppet,
            &self.resolved,
            &self.playback,
            &mut self.pose,
            &mut self.clamping,
            &mut self.clamp_reports,
        );

        // Stages 3 and 4, binding evaluation and composition: each binding
        // interpolated against its parameter's current value, and the
        // bindings on one node summed into that node's own composed transform
        // and its accumulated deformation, in ascending binding identifier.
        composing::composing(
            &self.puppet,
            &self.resolved,
            &mut self.pose,
            &mut self.counters,
        );

        // The tail of stage 4: a physics node's own simulated displacement
        // joins the sum on its own node **after** the bindings, having no
        // identifier of its own to sort by (`docs/evaluation.md`, section 4).
        physics::displace(&self.resolved, &mut self.simulation, &mut self.pose);

        // Stage 5, the tree transform: each node's own composed transform
        // composed with every ancestor's, root down, as an affine matrix.
        tree::tree_transform(&self.resolved, &mut self.pose);

        // The tail of stage 5: the ancestors' half of each physics node's
        // **anchor**, for the next frame's one backward read. **Here, and not
        // after stage 6**, because the transform it composes with has to be
        // the one stage 5 built this node's own matrix from — stage 6
        // displaces each origin at its own rest position and does not
        // cascade, so a parent whose origin it had already moved would carry
        // that move down a second time.
        physics::anchors(&self.resolved, &self.pose, &mut self.simulation);

        // The geometry stage 7 draws: rest vertices, stage 4's deformation and
        // stage 5's transform.
        tree::geometry(&self.resolved, &mut self.pose);

        // Stage 6, deformer evaluation: every chain's joints walked once,
        // then each deformer's displacement — taken from a point's **rest**
        // coordinates — added into everything beneath it, outermost-last.
        deforming::deforming(
            &self.resolved,
            &mut self.pose,
            &mut self.joint_frames,
            &mut self.counters,
        );

        // The tail of stage 6: what a deformer did to a physics node's own
        // origin joins that node's anchor. A deformer's displacement is not
        // the node's own output, so reading it is not the self-reference the
        // anchor exists to avoid — and a node whose anchor left it out hangs
        // straight off a bent cage (`docs/evaluation.md`, *Physics reads
        // backwards, once*).
        physics::anchor_origins(&self.resolved, &self.pose, &mut self.simulation);

        &self.pose
    }

    /// The last pose produced, or the installed rest state before the first
    /// [`Runtime::advance`].
    pub fn pose(&self) -> &Pose {
        &self.pose
    }

    /// The clamp edges this frame crossed.
    ///
    /// Cleared at the start of every [`Runtime::advance`], so a caller reads
    /// what this frame produced and nothing accumulates: the reporting is
    /// **edge-triggered and coalesced**, one when a parameter starts clamping
    /// and one when it stops, never per frame (`CLAMP-5`). At most one edge
    /// per axis per frame, which is what makes the storage bounded by the
    /// puppet rather than by how long it has been running.
    pub fn clamp_reports(&self) -> &[ClampReport] {
        &self.clamp_reports
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};

    use rigel_format::NodeBody;

    use super::*;
    use crate::pose::PosedTransform;

    /// A directory outside the repository, removed however the test leaves.
    ///
    /// `docs/concerns/performance.md` carries what a suite that removed its
    /// directories only on the success path cost once, which is why the guard
    /// is a `Drop` and not a line at the end of the test.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(label: &str) -> Scratch {
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let dir = std::env::temp_dir().join(format!(
                "rigel2d-runtime-unit-{}-{}-{label}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::Relaxed),
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("a scratch directory");
            Scratch(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A generated puppet, through the archive and the decoder.
    ///
    /// Generated rather than hand-built, because what this task owes is that
    /// *a generated puppet loads to a handle graph with no name lookup*, and
    /// the generator shares no code with this crate — so the subject is one
    /// from outside rather than one shaped by what the resolution expects.
    fn generated(scratch: &Scratch) -> Puppet {
        let declared = rigel_workload::Dimensions::probe();
        let built = rigel_workload::build(&declared).expect("the declaration builds");
        let path = built
            .write_into(scratch.path())
            .expect("the workload is written");
        rigel_format::load(&path)
            .expect("a generated workload loads")
            .puppet
    }

    /// One frame at the rate the budgets are stated at.
    ///
    /// Built through the private constructor because
    /// [`Timestep::seconds`] is stage 1's finite check and stage 1 is task 4
    /// of `docs/wip/s4-evaluation-pass.md`.
    fn frame() -> Timestep {
        Timestep(1.0 / 60.0)
    }

    #[test]
    fn every_stored_reference_in_a_generated_puppet_resolves_to_a_handle() {
        let scratch = Scratch::new("resolution");
        let puppet = generated(&scratch);
        let runtime = Runtime::install(puppet.clone());

        for node in &puppet.nodes {
            let handle = runtime.node(node.id).expect("every node resolves");
            assert_eq!(runtime.node_id(handle), node.id, "a handle lost its node");
            match &node.body {
                NodeBody::Part(part) => {
                    assert!(
                        runtime
                            .puppet()
                            .textures
                            .iter()
                            .any(|t| t.id == part.texture),
                        "a part references a texture the puppet does not carry"
                    );
                    for mask in part.masks.iter() {
                        assert!(runtime.node(mask.source).is_some(), "a mask resolves");
                    }
                }
                NodeBody::Physics(physics) if physics.output != rigel_format::Id::NONE => {
                    assert!(
                        runtime.parameter(physics.output).is_some(),
                        "the parameter a physics node drives resolves"
                    );
                }
                _ => {}
            }
            if node.parent != rigel_format::Id::NONE {
                assert!(runtime.node(node.parent).is_some(), "a parent resolves");
            }
        }
        for binding in &puppet.bindings {
            assert!(runtime.parameter(binding.parameter).is_some());
            assert!(runtime.node(binding.target).is_some());
        }
        for animation in &puppet.animations {
            let handle = runtime
                .animation(animation.id)
                .expect("every animation resolves");
            assert_eq!(runtime.animation_id(handle), animation.id);
            for track in &animation.tracks {
                assert!(runtime.parameter(track.parameter).is_some());
            }
        }
        for mapping in &puppet.channel_mappings {
            assert!(runtime.parameter(mapping.parameter).is_some());
        }

        assert_eq!(
            runtime.nodes().len(),
            puppet.nodes.len(),
            "the pass would walk a different set of nodes from the one the file carries"
        );
        assert_eq!(
            runtime
                .parameters()
                .iter()
                .map(|parameter| runtime.parameter_id(*parameter))
                .collect::<Vec<_>>(),
            {
                let mut ids: Vec<_> = puppet.parameters.iter().map(|p| p.id).collect();
                ids.sort_unstable();
                ids
            },
        );
    }

    /// `docs/concerns/performance.md`, *The frame loop* — **nothing in the
    /// frame loop resolves by name.**
    ///
    /// The enforcement of [I3](../../../docs/invariants.md) rather than a
    /// performance measurement: a non-zero difference is a defect and not a
    /// regression. The acceptance suite asserts this over a committed fixture
    /// with animations playing and a channel sending; what is here is the
    /// same claim over a generated puppet, which is the subject the task's
    /// own criterion names.
    #[test]
    fn the_name_resolution_counter_does_not_move_across_a_frame() {
        let scratch = Scratch::new("counter");
        let puppet = generated(&scratch);
        let mut names: Vec<String> = puppet
            .channel_mappings
            .iter()
            .flat_map(|mapping| mapping.channel.iter().cloned())
            .collect();
        // A mapping names one channel per axis, and two mappings may name
        // one channel: what a source connects is the distinct names.
        names.sort();
        names.dedup();
        assert!(
            !names.is_empty(),
            "the subject must carry a channel to connect"
        );

        let mut runtime = Runtime::install(puppet);
        let at_install = runtime.counters().name_resolutions;
        assert!(
            at_install > 0,
            "installing resolved no name, so the counter cannot show that a frame resolves none"
        );
        for name in &names {
            assert!(
                runtime.connect_channel(name).is_some(),
                "a channel the puppet maps does not resolve"
            );
        }
        assert_eq!(
            runtime.counters().name_resolutions,
            at_install + names.len() as u64,
            "connecting a source is where a name is resolved"
        );

        // Everything that resolves a name has now happened.
        let before = runtime.counters().name_resolutions;
        for _ in 0..120 {
            runtime.advance(frame());
        }
        assert_eq!(
            runtime.counters().name_resolutions,
            before,
            "something in the frame loop resolved a name"
        );
    }

    #[test]
    fn resolving_a_name_nothing_maps_is_counted_and_refused() {
        let scratch = Scratch::new("unknown-channel");
        let mut runtime = Runtime::install(generated(&scratch));
        let before = runtime.counters().name_resolutions;
        assert_eq!(runtime.connect_channel("nothing_sends_this"), None);
        assert_eq!(runtime.counters().name_resolutions, before + 1);
    }

    #[test]
    fn the_pose_an_install_produces_is_the_rest_state() {
        let scratch = Scratch::new("rest");
        let puppet = generated(&scratch);
        let runtime = Runtime::install(puppet.clone());

        assert_eq!(runtime.pose().frame(), 0, "frame 0 is the installed rest");
        for parameter in &puppet.parameters {
            let handle = runtime.parameter(parameter.id).expect("the parameter");
            let neutral = parameter
                .keypoints
                .iter()
                .find(|keypoint| keypoint.neutral)
                .expect("a validated puppet has exactly one neutral keypoint");
            assert_eq!(
                runtime.pose().parameter(handle),
                neutral
                    .position
                    .iter()
                    .map(|coordinate| *coordinate as f32)
                    .collect::<Vec<_>>(),
                "a parameter with no driver rests somewhere other than its neutral keypoint"
            );
        }
        for node in &puppet.nodes {
            let handle = runtime.node(node.id).expect("the node");
            assert_eq!(
                runtime.pose().composed_transform(handle),
                PosedTransform::of(&node.transform),
                "a node with no contribution is somewhere other than where it was authored"
            );
            let vertices = match &node.body {
                NodeBody::Part(part) => part.mesh.vertices.len(),
                NodeBody::Cage(cage) => cage.points() as usize,
                _ => 0,
            };
            assert_eq!(
                runtime.pose().deformation(handle),
                vec![[0.0, 0.0]; vertices],
                "a node with no deformation binding carries an offset anyway"
            );
        }
    }

    /// A frame counts itself, and **resets completely**: with nothing playing
    /// and no input arriving, three frames leave every node that is not
    /// simulated exactly where the first one did.
    ///
    /// The reset is what makes that true. Stage 4 composes in place, onto the
    /// authored transform a frame's reset puts back, so a frame that reset
    /// only part of the pose would accumulate its own contributions and drift
    /// — which is invisible on the first frame and visible on the second.
    ///
    /// **A physics node is excluded, and the exclusion is asserted rather than
    /// assumed.** Task 7 made a frame a thing that moves: a pendulum released
    /// at rest falls, so repeating itself is exactly what it must not do, and
    /// a version of this test that let a physics node into the comparison
    /// would fail for the right behaviour. The drift this test exists to catch
    /// shows on every other kind, and the clause below is what keeps the
    /// exclusion from quietly swallowing the whole tree.
    #[test]
    fn a_frame_counts_itself_and_repeats_itself() {
        let scratch = Scratch::new("frames");
        let mut runtime = Runtime::install(generated(&scratch));
        let simulated: Vec<NodeHandle> = runtime
            .puppet()
            .nodes
            .iter()
            .filter(|node| matches!(node.body, NodeBody::Physics(_)))
            .map(|node| runtime.node(node.id).expect("the node"))
            .collect();
        let still: Vec<NodeHandle> = runtime
            .nodes()
            .iter()
            .copied()
            .filter(|node| !simulated.contains(node))
            .collect();
        assert!(
            !simulated.is_empty() && !still.is_empty(),
            "the generated puppet is all physics or none, so this compares nothing"
        );

        let nodes_without_bindings: Vec<(NodeHandle, PosedTransform)> = {
            let bound: Vec<Id> = runtime
                .puppet()
                .bindings
                .iter()
                .map(|binding| binding.target)
                .collect();
            runtime
                .puppet()
                .nodes
                .iter()
                .filter(|node| !bound.contains(&node.id))
                .filter(|node| !matches!(node.body, NodeBody::Physics(_)))
                .map(|node| {
                    (
                        runtime.node(node.id).expect("the node"),
                        PosedTransform::of(&node.transform),
                    )
                })
                .collect()
        };
        assert!(
            !nodes_without_bindings.is_empty(),
            "the generated puppet binds every node, so the clause below asserts nothing"
        );

        let transforms = |runtime: &Runtime, nodes: &[NodeHandle]| -> Vec<PosedTransform> {
            nodes
                .iter()
                .map(|node| runtime.pose().composed_transform(*node))
                .collect()
        };

        runtime.advance(frame());
        assert_eq!(runtime.pose().frame(), 1);
        let first = transforms(&runtime, &still);
        let first_simulated = transforms(&runtime, &simulated);

        for expected in 2..=3 {
            runtime.advance(frame());
            assert_eq!(runtime.pose().frame(), expected);
            assert_eq!(
                transforms(&runtime, &still),
                first,
                "frame {expected} differs from frame 1 although nothing changed between them"
            );
        }
        assert_ne!(
            transforms(&runtime, &simulated),
            first_simulated,
            "no physics node moved over three frames, so the exclusion above hid nothing"
        );

        for (node, authored) in nodes_without_bindings {
            assert_eq!(
                runtime.pose().composed_transform(node),
                authored,
                "a node no binding targets is somewhere other than where it was authored"
            );
        }
        assert!(
            runtime.clamp_reports().is_empty(),
            "a frame reported a clamp edge although nothing clamps yet"
        );
    }

    #[test]
    fn installing_leaves_the_puppet_exactly_as_it_arrived() {
        let scratch = Scratch::new("no-write-back");
        let puppet = generated(&scratch);
        let mut runtime = Runtime::install(puppet.clone());
        for _ in 0..10 {
            runtime.advance(frame());
        }
        assert_eq!(
            *runtime.puppet(),
            puppet,
            "evaluation wrote back into the puppet"
        );
    }

    // ------------------------------------------------- stages 1 and 2
    //
    // Over a hand-built puppet rather than the corpus, because what these
    // assert is arithmetic with known operands: the acceptance suite reads
    // the committed expectations out of the fixtures, and a unit test that
    // did the same would be the same test twice.

    mod driving {
        use rigel_format::{
            Animation, Axis, AxisPolarity, ChannelMapping, CompositionMode, EndBehaviour,
            Extensions, Interpolation, Keyframe, Keypoint, Node, OutputSource, Parameter,
            PhysicsNode, Preserved, ResponseCurve, Track, Transform, Trigger,
        };

        use super::*;
        use crate::clamp::ClampState;

        /// The large value and the small one, chosen so that the sum differs
        /// by grouping at the precision the pass evaluates in: `1e8 + 1.0`
        /// rounds straight back to `1e8` in `f32` and does not in `f64`.
        const LARGE: f64 = 1.0e8;
        /// Finite in `f32`, where the maximum is about `3.4028e38`, and two
        /// of them are not.
        const NEAR_LIMIT: f64 = 3.0e38;

        const BASE: Id = Id(20);
        const ORDER: Id = Id(21);
        const WIDE: Id = Id(22);
        const PHYSICS_DRIVEN: Id = Id(23);
        const TWO_D: Id = Id(24);
        /// A second two-dimensional parameter, this one fed by a channel
        /// mapping, so that stage 1's per-axis path has a subject in-crate.
        const TWO_D_MAPPED: Id = Id(25);

        const UP: Id = Id(60);
        const SMALL: Id = Id(64);
        const NEGATE: Id = Id(66);
        const OVERFLOW_A: Id = Id(68);
        const OVERFLOW_B: Id = Id(70);
        const UNFAMILIAR_END: Id = Id(72);
        const UNFAMILIAR_MODE: Id = Id(74);
        const TRIGGERED: Id = Id(76);
        const RELEASED: Id = Id(80);

        /// The two blend durations of [`releasing`]'s one animation.
        ///
        /// Different deliberately: `blend_out_duration` is the **track's**, and
        /// the format defines no duration for an animation, so two tracks of
        /// one animation release at different rates
        /// (`docs/format.md`, *How an animation ends*).
        const SLOW_BLEND: f64 = 0.75;
        const QUICK_BLEND: f64 = 0.2;

        fn axis(low: f64, high: f64) -> Axis {
            Axis {
                range: [low, high],
                polarity: AxisPolarity::Bilateral,
            }
        }

        fn parameter(id: Id, axes: Vec<Axis>, neutral: Vec<f64>) -> Parameter {
            Parameter {
                id,
                name: format!("parameter-{}", id.0),
                axes,
                keypoints: vec![Keypoint {
                    id: Id(id.0 * 100),
                    position: neutral,
                    neutral: true,
                }],
                order: None,
                mappable: true,
            }
        }

        /// A track holding one value for a second, so that a contribution
        /// does not move while a test reads it.
        fn flat(id: Id, parameter: Id, value: Vec<f64>, mode: Interpolation) -> Track {
            Track {
                id,
                parameter,
                blend_in_duration: 0.0,
                blend_out_duration: 0.0,
                keyframes: vec![
                    Keyframe {
                        time: 0.0,
                        value: value.clone(),
                        interpolation: mode,
                        control_points: None,
                    },
                    Keyframe {
                        time: 1.0,
                        value,
                        interpolation: Interpolation::Linear,
                        control_points: None,
                    },
                ],
            }
        }

        fn animation(id: Id, track: Track, end_behaviour: EndBehaviour) -> Animation {
            Animation {
                id,
                name: format!("animation-{}", id.0),
                tracks: vec![track],
                end_behaviour,
                triggers: Vec::new(),
            }
        }

        /// A mapping onto a **one-dimensional** parameter: one channel and
        /// one curve, which is one per axis.
        fn mapping(id: Id, channel: &str, parameter: Id, points: Vec<[f64; 2]>) -> ChannelMapping {
            ChannelMapping {
                id,
                channel: vec![channel.to_owned()],
                parameter,
                source: String::new(),
                response_curve: vec![ResponseCurve { points }],
            }
        }

        /// A puppet carrying one of everything stages 1 and 2 have to do.
        fn subject() -> Puppet {
            let mut triggered = animation(
                TRIGGERED,
                flat(Id(77), TWO_D, vec![0.25, 0.25], Interpolation::Linear),
                EndBehaviour::Hold,
            );
            triggered.triggers = vec![Trigger {
                event: "on_load".to_owned(),
            }];

            Puppet {
                id: Id(1),
                name: "driving".to_owned(),
                high_water_mark: 10_000,
                root: Id(10),
                gravity: 1.0,
                composition_mode: CompositionMode::Sum,
                declared_version: None,
                nodes: vec![
                    Node {
                        id: Id(10),
                        parent: Id::NONE,
                        name: "root".to_owned(),
                        transform: Transform {
                            translation: [0.0, 0.0],
                            rotation: 0.0,
                            scale: [1.0, 1.0],
                        },
                        body: NodeBody::Composite(rigel_format::Composite::default()),
                        extensions: Extensions::default(),
                    },
                    Node {
                        id: Id(12),
                        parent: Id(10),
                        name: "pendulum".to_owned(),
                        transform: Transform {
                            translation: [0.0, 0.0],
                            rotation: 0.0,
                            scale: [1.0, 1.0],
                        },
                        body: NodeBody::Physics(PhysicsNode {
                            length: 1.0,
                            gravity: 1.0,
                            frequency: 1.0,
                            angle_damping: 0.5,
                            length_damping: 0.5,
                            output: PHYSICS_DRIVEN,
                            // **One entry per axis**, which is what
                            // `one-entry-per-axis` requires of a base driver
                            // and what a validated file carries. Both lists
                            // were empty here until task 7, which is the
                            // defect that rule exists to refuse: a one-axis
                            // parameter declared driven by a node that named
                            // no quantity to drive it with.
                            output_source: vec![OutputSource::Angle],
                            output_scale: vec![1.0],
                        }),
                        extensions: Extensions::default(),
                    },
                ],
                parameters: vec![
                    parameter(BASE, vec![axis(0.0, 1.0)], vec![0.25]),
                    parameter(ORDER, vec![axis(-1.0e9, 1.0e9)], vec![0.0]),
                    parameter(WIDE, vec![axis(-NEAR_LIMIT, NEAR_LIMIT)], vec![0.0]),
                    parameter(PHYSICS_DRIVEN, vec![axis(-1.0, 1.0)], vec![0.0]),
                    parameter(TWO_D, vec![axis(-1.0, 1.0), axis(0.0, 1.0)], vec![0.0, 0.0]),
                    parameter(
                        TWO_D_MAPPED,
                        vec![axis(-1.0, 1.0), axis(0.0, 1.0)],
                        vec![0.0, 0.0],
                    ),
                ],
                bindings: Vec::new(),
                animations: vec![
                    animation(
                        UP,
                        flat(Id(61), BASE, vec![0.5], Interpolation::Linear),
                        EndBehaviour::Hold,
                    ),
                    animation(
                        SMALL,
                        flat(Id(65), ORDER, vec![1.0], Interpolation::Linear),
                        EndBehaviour::Hold,
                    ),
                    animation(
                        NEGATE,
                        flat(Id(67), ORDER, vec![-LARGE], Interpolation::Linear),
                        EndBehaviour::Hold,
                    ),
                    animation(
                        OVERFLOW_A,
                        flat(Id(69), WIDE, vec![NEAR_LIMIT], Interpolation::Linear),
                        EndBehaviour::Hold,
                    ),
                    animation(
                        OVERFLOW_B,
                        flat(Id(71), WIDE, vec![NEAR_LIMIT], Interpolation::Linear),
                        EndBehaviour::Hold,
                    ),
                    animation(
                        UNFAMILIAR_END,
                        flat(Id(73), BASE, vec![1.0], Interpolation::Linear),
                        EndBehaviour::Unfamiliar("spin".to_owned()),
                    ),
                    animation(
                        UNFAMILIAR_MODE,
                        flat(
                            Id(75),
                            BASE,
                            vec![1.0],
                            Interpolation::Unfamiliar("ease".to_owned()),
                        ),
                        EndBehaviour::Hold,
                    ),
                    triggered,
                ],
                // The curve leaves the parameter's range deliberately, so
                // that stage 1's own clamp has something to do.
                channel_mappings: vec![
                    mapping(Id(30), "in", BASE, vec![[0.0, 0.0], [0.5, 0.5], [1.0, 3.0]]),
                    mapping(Id(31), "order_in", ORDER, vec![[0.0, 0.0], [1.0, LARGE]]),
                    // One channel and one curve **per axis**: the shape a
                    // physics node's `output_source` and `output_scale`
                    // already take, and what lets one mapping drive both
                    // axes where *at most one base driver per parameter*
                    // forbids a second mapping.
                    ChannelMapping {
                        id: Id(32),
                        channel: vec!["lean_x".to_owned(), "lean_y".to_owned()],
                        parameter: TWO_D_MAPPED,
                        source: String::new(),
                        response_curve: vec![
                            ResponseCurve {
                                points: vec![[0.0, -1.0], [0.5, 0.25], [1.0, 1.0]],
                            },
                            // Stored over part of the channel only, so the
                            // hold outside the domain is visible.
                            ResponseCurve {
                                points: vec![[0.25, 0.4], [0.75, 0.9]],
                            },
                        ],
                    },
                ],
                textures: Vec::new(),
                extensions: Extensions::default(),
                preserved: Preserved::default(),
            }
        }

        /// The subject carrying one **released** animation and nothing
        /// else, its two tracks declaring different blend durations.
        ///
        /// Every other animation is dropped rather than added to, so that
        /// what the parameters read is the blend and nothing else.
        fn releasing() -> Puppet {
            let mut puppet = subject();
            let mut slow = flat(Id(81), BASE, vec![1.0], Interpolation::Linear);
            slow.blend_out_duration = SLOW_BLEND;
            let mut quick = flat(Id(82), ORDER, vec![1.0], Interpolation::Linear);
            quick.blend_out_duration = QUICK_BLEND;
            let mut animation = animation(RELEASED, slow, EndBehaviour::Release);
            animation.tracks.push(quick);
            puppet.animations = vec![animation];
            puppet
        }

        /// A runtime over the subject, with a list of animations playing.
        fn playing(animations: &[Id]) -> Runtime {
            let mut runtime = Runtime::install(subject());
            for animation in animations {
                let handle = runtime.animation(*animation).expect("the animation");
                runtime.play(handle);
            }
            runtime
        }

        fn value(runtime: &Runtime, parameter: Id) -> Vec<f32> {
            let handle = runtime.parameter(parameter).expect("the parameter");
            runtime.pose().parameter(handle).to_vec()
        }

        /// A released animation goes on being played while it blends out,
        /// and stops once the **slowest** of its tracks has finished — not at
        /// its last keyframe, which is the cut-off `END-3` names as the wrong
        /// build.
        ///
        /// The sampling route is a seek and a zero timestep, which is the one
        /// the blend has to answer to: the ramp is a function of the playhead
        /// and of nothing else, so there is no clock to step through.
        #[test]
        fn a_released_animation_goes_on_playing_while_it_blends_out() {
            let mut runtime = Runtime::install(releasing());
            let handle = runtime.animation(RELEASED).expect("the animation");
            runtime.play(handle);
            let still = || Timestep::seconds(0.0).expect("a zero interval");

            let resting = {
                let mut other = Runtime::install(releasing());
                other.advance(frame());
                (value(&other, BASE), value(&other, ORDER))
            };

            // At the last keyframe, both tracks are at full contribution:
            // the blend starts here rather than having already happened.
            runtime.seek(handle, 1.0);
            runtime.advance(still());
            assert!(runtime.is_playing(handle));
            let full = (value(&runtime, BASE), value(&runtime, ORDER));
            assert_ne!(full.0, resting.0, "the slow track contributes nothing");
            assert_ne!(full.1, resting.1, "the quick track contributes nothing");

            // A quick blend duration past it, the quick track has finished
            // and the slow one is partway down. **This is the whole of the
            // criterion**: one playhead, two rates.
            runtime.seek(handle, 1.0 + QUICK_BLEND);
            runtime.advance(still());
            assert!(
                runtime.is_playing(handle),
                "the animation stopped when its quickest track finished"
            );
            assert_eq!(
                value(&runtime, ORDER),
                resting.1,
                "the quick track still contributed after its own blend duration"
            );
            let partway = value(&runtime, BASE)[0];
            assert!(
                partway > resting.0[0] && partway < full.0[0],
                "the slow track is at {partway}, not partway between {} and {}",
                resting.0[0],
                full.0[0]
            );

            // Once the slowest has finished, the animation stops — leaving it
            // playing would be per-frame work that no playing state accounts
            // for (`docs/concerns/performance.md`, *The frame loop*).
            runtime.seek(handle, 1.0 + SLOW_BLEND);
            runtime.advance(still());
            assert!(
                !runtime.is_playing(handle),
                "the animation went on playing after its slowest track had finished"
            );
            assert_eq!((value(&runtime, BASE), value(&runtime, ORDER)), resting);
        }

        #[test]
        fn a_timestep_refuses_what_is_not_an_interval() {
            assert_eq!(Timestep::seconds(0.0).map(Timestep::as_seconds), Ok(0.0));
            assert_eq!(
                Timestep::seconds(1.0 / 60.0).map(Timestep::as_seconds),
                Ok(1.0 / 60.0)
            );
            for refused in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                assert_eq!(
                    Timestep::seconds(refused),
                    Err(InputRefused::NotFinite),
                    "{refused} was accepted as an interval"
                );
            }
        }

        #[test]
        fn a_mapped_channel_reaches_its_parameter_through_the_curve_and_the_clamp() {
            let mut runtime = playing(&[]);
            let channel = runtime.connect_channel("in").expect("the channel");
            runtime.set_channel(channel, 0.5).expect("accepted");
            runtime.advance(frame());
            assert_eq!(value(&runtime, BASE), vec![0.5], "the curve's value there");

            // The curve's own output leaves the parameter's range, and the
            // last step of stage 1 brings it back.
            runtime.set_channel(channel, 1.0).expect("accepted");
            runtime.advance(frame());
            assert_eq!(value(&runtime, BASE), vec![1.0]);
        }

        /// Stage 1 drives **every axis** of a two-dimensional parameter, each
        /// from its own channel through its own curve.
        ///
        /// A build that feeds the one value to axis zero reads `[_, 0.0]`
        /// here, which no one-dimensional subject can tell from correct.
        #[test]
        fn each_axis_of_a_two_dimensional_parameter_takes_its_own_channel() {
            let mut runtime = playing(&[]);
            let x = runtime.connect_channel("lean_x").expect("the channel");
            let y = runtime.connect_channel("lean_y").expect("the channel");

            runtime.set_channel(x, 0.5).expect("accepted");
            runtime.set_channel(y, 0.25).expect("accepted");
            runtime.advance(frame());
            assert_eq!(value(&runtime, TWO_D_MAPPED), vec![0.25, 0.4]);

            // One channel moves, one axis moves.
            runtime.set_channel(y, 0.75).expect("accepted");
            runtime.advance(frame());
            assert_eq!(value(&runtime, TWO_D_MAPPED), vec![0.25, 0.9]);
        }

        /// An axis whose channel is sending nothing rests at its **neutral
        /// coordinate** while its neighbour is driven — the per-axis reading
        /// of *a parameter whose base driver has no data rests at its neutral
        /// keypoint*.
        #[test]
        fn an_axis_with_no_data_rests_while_its_neighbour_is_driven() {
            let mut runtime = playing(&[]);
            let y = runtime.connect_channel("lean_y").expect("the channel");
            runtime.set_channel(y, 0.75).expect("accepted");
            runtime.advance(frame());
            assert_eq!(
                value(&runtime, TWO_D_MAPPED),
                vec![0.0, 0.9],
                "the first axis is its neutral coordinate and the second its curve's value"
            );
        }

        /// Outside a curve's stored domain the first and last values are
        /// held, which is the rule a track's keyframes already follow.
        #[test]
        fn a_curve_holds_its_end_values_outside_its_stored_domain() {
            let mut runtime = playing(&[]);
            let x = runtime.connect_channel("lean_x").expect("the channel");
            let y = runtime.connect_channel("lean_y").expect("the channel");

            runtime.set_channel(x, 0.0).expect("accepted");
            runtime.set_channel(y, 0.0).expect("accepted");
            runtime.advance(frame());
            assert_eq!(
                value(&runtime, TWO_D_MAPPED),
                vec![-1.0, 0.4],
                "below the stored domain the curve did not hold its first value"
            );

            runtime.set_channel(y, 1.0).expect("accepted");
            runtime.advance(frame());
            assert_eq!(
                value(&runtime, TWO_D_MAPPED),
                vec![-1.0, 0.9],
                "above the stored domain the curve did not hold its last value"
            );
        }

        /// Studio's drive takes the **whole** parameter's base-driver slot, so
        /// a mapping sending on any one axis refuses it. Deciding it per axis
        /// would be two base drivers on one parameter, settled per frame.
        #[test]
        fn a_mapping_sending_on_one_axis_refuses_studios_drive_on_the_parameter() {
            let mut runtime = playing(&[]);
            let handle = runtime.parameter(TWO_D_MAPPED).expect("the parameter");
            assert_eq!(runtime.drive_parameter(handle, &[0.5, 0.5]), Ok(()));
            runtime.release_parameter(handle);

            let y = runtime.connect_channel("lean_y").expect("the channel");
            runtime.set_channel(y, 0.5).expect("accepted");
            assert_eq!(
                runtime.drive_parameter(handle, &[0.5, 0.5]),
                Err(InputRefused::AlreadyDriven {
                    parameter: TWO_D_MAPPED
                })
            );
        }

        /// The finite check is the **first** step of stage 1 and happens at
        /// the boundary, so a non-finite value never reaches a curve.
        #[test]
        fn a_non_finite_channel_value_is_refused_where_it_arrives() {
            let mut runtime = playing(&[]);
            let channel = runtime.connect_channel("in").expect("the channel");
            for refused in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                assert_eq!(
                    runtime.set_channel(channel, refused),
                    Err(InputRefused::NotFinite)
                );
            }
            runtime.advance(frame());
            assert_eq!(value(&runtime, BASE), vec![0.25], "the neutral keypoint");
        }

        /// **Latest value wins. The queue never grows** — a source sending
        /// faster than the frame rate has its intermediate values discarded.
        #[test]
        fn the_latest_channel_value_is_the_one_a_frame_sees() {
            let mut runtime = playing(&[]);
            let channel = runtime.connect_channel("in").expect("the channel");
            for value in [0.0, 1.0, 0.5] {
                runtime.set_channel(channel, value).expect("accepted");
            }
            runtime.advance(frame());
            assert_eq!(value(&runtime, BASE), vec![0.5]);
        }

        /// `LOST-1`'s claim in the small: the parameter rests at its neutral
        /// keypoint, **not at what a channel value of zero maps to**. The
        /// curve here takes zero to zero and the neutral keypoint is `0.25`,
        /// so the two are distinguishable.
        #[test]
        fn a_lost_source_rests_its_parameter_at_the_neutral_keypoint() {
            let mut runtime = playing(&[]);
            let channel = runtime.connect_channel("in").expect("the channel");
            runtime.set_channel(channel, 0.0).expect("accepted");
            runtime.advance(frame());
            assert_eq!(
                value(&runtime, BASE),
                vec![0.0],
                "zero's image under the curve"
            );

            runtime.lose_sources();
            runtime.advance(frame());
            assert_eq!(value(&runtime, BASE), vec![0.25]);
        }

        /// A track's contribution is its value **less the neutral keypoint**,
        /// so a track resting at neutral contributes a true zero.
        #[test]
        fn a_track_contributes_its_value_less_the_neutral_keypoint() {
            let mut runtime = playing(&[UP]);
            let channel = runtime.connect_channel("in").expect("the channel");
            runtime.set_channel(channel, 0.5).expect("accepted");
            runtime.advance(frame());
            assert_eq!(value(&runtime, BASE), vec![0.75], "0.5 + (0.5 - 0.25)");
        }

        /// The order is the base driver, then tracks **by animation
        /// identifier and then by track identifier** — never the order the
        /// animations were started in, nor the order they sit in the file.
        #[test]
        fn the_sum_is_taken_in_the_order_the_data_fixes() {
            let specified = {
                let mut runtime = playing(&[SMALL, NEGATE]);
                let channel = runtime.connect_channel("order_in").expect("the channel");
                runtime.set_channel(channel, 1.0).expect("accepted");
                runtime.advance(frame());
                value(&runtime, ORDER)
            };
            assert_eq!(
                specified,
                vec![0.0],
                "the sum was not `(1e8 + 1.0) - 1e8`; 1.0 is what pairing the two large \
                 values first gives"
            );

            let reversed = {
                let mut runtime = playing(&[NEGATE, SMALL]);
                let channel = runtime.connect_channel("order_in").expect("the channel");
                runtime.set_channel(channel, 1.0).expect("accepted");
                runtime.advance(frame());
                value(&runtime, ORDER)
            };
            assert_eq!(reversed, specified, "the start order reached the sum");

            let shuffled = {
                let mut puppet = subject();
                puppet.animations.reverse();
                let mut runtime = Runtime::install(puppet);
                for animation in [SMALL, NEGATE] {
                    let handle = runtime.animation(animation).expect("the animation");
                    runtime.play(handle);
                }
                let channel = runtime.connect_channel("order_in").expect("the channel");
                runtime.set_channel(channel, 1.0).expect("accepted");
                runtime.advance(frame());
                value(&runtime, ORDER)
            };
            assert_eq!(shuffled, specified, "the stored order reached the sum");
        }

        /// **A non-finite sum rests the parameter at its neutral keypoint**,
        /// not at a range edge: an edge is a value somebody might have meant.
        #[test]
        fn a_non_finite_sum_rests_at_neutral_rather_than_at_an_edge() {
            let mut runtime = playing(&[OVERFLOW_A, OVERFLOW_B]);
            runtime.advance(frame());
            let found = value(&runtime, WIDE);
            assert_eq!(
                found,
                vec![0.0],
                "two finite contributions overflowed to an edge"
            );
            assert_ne!(
                found,
                vec![NEAR_LIMIT as f32],
                "the range edge is not the rest"
            );
            assert!(
                runtime.clamp_reports().is_empty(),
                "a sum that was rested rather than clamped reported a clamp"
            );
        }

        /// Edge-triggered and coalesced: once when an axis starts clamping,
        /// once when it stops, never per frame.
        #[test]
        fn clamp_reporting_is_edge_triggered_and_names_the_parameter_by_identifier() {
            let mut runtime = playing(&[UP]);
            let channel = runtime.connect_channel("in").expect("the channel");

            runtime.set_channel(channel, 0.0).expect("accepted");
            for _ in 0..5 {
                runtime.advance(frame());
                assert!(runtime.clamp_reports().is_empty());
            }

            // The curve gives 3.0 and the track adds a quarter, against a
            // range ending at 1.0.
            runtime.set_channel(channel, 1.0).expect("accepted");
            let mut edges = Vec::new();
            for _ in 0..20 {
                runtime.advance(frame());
                edges.extend_from_slice(runtime.clamp_reports());
            }
            assert_eq!(
                edges.len(),
                1,
                "a clamp held for twenty frames reported {edges:?}"
            );
            assert_eq!(edges[0].parameter, BASE);
            assert_eq!(edges[0].axis, 0);
            assert_eq!(edges[0].state, ClampState::Started);
            assert!(
                !edges[0].to_string().contains("parameter-20"),
                "a report carried the parameter's name, which is puppet content"
            );

            runtime.set_channel(channel, 0.0).expect("accepted");
            runtime.advance(frame());
            assert_eq!(runtime.clamp_reports().len(), 1);
            assert_eq!(runtime.clamp_reports()[0].state, ClampState::Stopped);
            runtime.advance(frame());
            assert!(
                runtime.clamp_reports().is_empty(),
                "the trailing edge repeated"
            );
        }

        /// A value exactly at the edge is not clamping: the clamp changed
        /// nothing, and a report there would be an edge nobody crossed.
        #[test]
        fn a_value_at_the_edge_is_not_clamping() {
            let mut runtime = playing(&[]);
            let handle = runtime.parameter(BASE).expect("the parameter");
            runtime.drive_parameter(handle, &[1.0]).expect("accepted");
            runtime.advance(frame());
            assert_eq!(value(&runtime, BASE), vec![1.0]);
            assert!(runtime.clamp_reports().is_empty());
        }

        /// **The base-driver slot is held by whoever claimed it first, in
        /// either order**, and the other claimant is told.
        ///
        /// Asserting only one order is what let the two disagree: driving and
        /// then sending used to return `Ok` from both calls and discard the
        /// channel value in silence, while sending and then driving was
        /// refused. Which driver won was decided by call order, and deciding
        /// by call order is precedence — which `docs/evaluation.md`
        /// *2. Driving* says this project does not use.
        #[test]
        fn studios_drive_and_a_sending_channel_each_refuse_the_other_in_either_order() {
            let mut runtime = playing(&[]);
            let physics = runtime.parameter(PHYSICS_DRIVEN).expect("the parameter");
            assert_eq!(
                runtime.drive_parameter(physics, &[0.5]),
                Err(InputRefused::AlreadyDriven {
                    parameter: PHYSICS_DRIVEN
                }),
                "a second base driver on a parameter a physics node drives"
            );

            // Sending first: the drive is refused.
            let base = runtime.parameter(BASE).expect("the parameter");
            let channel = runtime.connect_channel("in").expect("the channel");
            assert_eq!(runtime.set_channel(channel, 0.5), Ok(()));
            assert_eq!(
                runtime.drive_parameter(base, &[0.5]),
                Err(InputRefused::AlreadyDriven { parameter: BASE }),
                "a drive was accepted onto a parameter whose channel is sending"
            );

            // Driving first: the channel is refused, rather than being
            // accepted at the boundary and discarded by stage 1.
            let mut runtime = playing(&[]);
            let base = runtime.parameter(BASE).expect("the parameter");
            assert_eq!(
                runtime.drive_parameter(base, &[0.5]),
                Ok(()),
                "a mapped parameter whose channel is not sending has no data in its slot"
            );
            let channel = runtime.connect_channel("in").expect("the channel");
            assert_eq!(
                runtime.set_channel(channel, 0.5),
                Err(InputRefused::AlreadyDriven { parameter: BASE }),
                "a channel value was accepted onto a parameter Studio is driving, \
                 and stage 1 would have discarded it in silence"
            );

            // Releasing the drive hands the slot back.
            runtime.release_parameter(base);
            assert_eq!(runtime.set_channel(channel, 0.5), Ok(()));
        }

        #[test]
        fn a_drive_declares_one_coordinate_per_axis_and_each_one_finite() {
            let mut runtime = playing(&[]);
            let two_d = runtime.parameter(TWO_D).expect("the parameter");
            assert_eq!(
                runtime.drive_parameter(two_d, &[0.5]),
                Err(InputRefused::WrongArity {
                    parameter: TWO_D,
                    axes: 2,
                    found: 1
                })
            );
            assert_eq!(
                runtime.drive_parameter(two_d, &[0.5, f64::NAN]),
                Err(InputRefused::NotFinite)
            );
            assert_eq!(runtime.drive_parameter(two_d, &[0.5, 0.5]), Ok(()));
        }

        /// Each axis clamps against its own declared range, and releasing
        /// leaves the parameter at its neutral keypoint again.
        #[test]
        fn a_driven_two_dimensional_parameter_clamps_per_axis_and_is_released() {
            let mut runtime = playing(&[]);
            let two_d = runtime.parameter(TWO_D).expect("the parameter");
            runtime
                .drive_parameter(two_d, &[0.5, 9.0])
                .expect("accepted");
            runtime.advance(frame());
            assert_eq!(value(&runtime, TWO_D), vec![0.5, 1.0]);

            runtime.release_parameter(two_d);
            runtime.advance(frame());
            assert_eq!(value(&runtime, TWO_D), vec![0.0, 0.0]);
        }

        /// **An animation whose end behaviour this build has never heard of
        /// never starts**, not even when a trigger fires: treating it as
        /// loop, hold or release is the guess the rule forbids.
        #[test]
        fn an_animation_with_an_unfamiliar_end_behaviour_never_starts() {
            let mut runtime = playing(&[UNFAMILIAR_END]);
            let handle = runtime.animation(UNFAMILIAR_END).expect("the animation");
            assert!(!runtime.is_playing(handle));
            runtime.raise(&SceneEvent::on_load());
            assert!(!runtime.is_playing(handle));
            runtime.advance(frame());
            assert_eq!(value(&runtime, BASE), vec![0.25], "it contributed anyway");
        }

        /// Where a segment's mode is unfamiliar the **whole track**
        /// contributes nothing, because a track vanishing across part of its
        /// timeline would pop at the boundary.
        #[test]
        fn a_track_carrying_an_unfamiliar_mode_contributes_nothing_anywhere() {
            let mut runtime = playing(&[UNFAMILIAR_MODE]);
            let handle = runtime.animation(UNFAMILIAR_MODE).expect("the animation");
            assert!(
                runtime.is_playing(handle),
                "the animation itself still plays"
            );
            for seconds in [0.0, 0.25, 0.5, 1.0, 2.0] {
                runtime.seek(handle, seconds);
                runtime.advance(Timestep(0.0));
                assert_eq!(value(&runtime, BASE), vec![0.25], "at {seconds}s");
            }
        }

        /// A trigger starts **exactly the animation it lives on**, and an
        /// event nothing in the puppet waits on does nothing.
        #[test]
        fn a_trigger_starts_its_own_animation_and_no_other() {
            let mut runtime = playing(&[]);
            runtime.raise(&SceneEvent::named("plugin_ribbon_snapped"));
            for animation in runtime.animations() {
                assert!(
                    !runtime.is_playing(animation),
                    "an unraised event started one"
                );
            }

            runtime.raise(&SceneEvent::on_load());
            for animation in runtime.animations() {
                assert_eq!(
                    runtime.is_playing(animation),
                    runtime.animation_id(animation) == TRIGGERED,
                    "the load event started the wrong set"
                );
            }
            runtime.advance(frame());
            assert_eq!(value(&runtime, TWO_D), vec![0.25, 0.25]);
        }

        /// Playing an animation that is already playing restarts nothing.
        #[test]
        fn playing_what_is_already_playing_leaves_the_playhead_where_it_was() {
            let mut runtime = playing(&[UP]);
            let handle = runtime.animation(UP).expect("the animation");
            runtime.seek(handle, 0.5);
            runtime.play(handle);
            assert_eq!(runtime.playhead(handle), Some(0.5));
            runtime.stop(handle);
            assert_eq!(
                runtime.playhead(handle),
                None,
                "a stopped animation has no playhead"
            );
        }
    }

    #[test]
    fn the_embedding_selects_nothing_and_is_reported_back() {
        let scratch = Scratch::new("embedding");
        let puppet = generated(&scratch);
        let studio = Runtime::install_for(Embedding::Studio, puppet.clone());
        let live = Runtime::install_for(Embedding::Live, puppet);
        assert_eq!(studio.embedding(), Embedding::Studio);
        assert_eq!(live.embedding(), Embedding::Live);
        assert_eq!(
            studio.nodes(),
            live.nodes(),
            "the embedding changed what the pass walks"
        );
    }
}
