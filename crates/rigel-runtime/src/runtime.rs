//! An installed puppet, and the pass over it.
//!
//! `docs/runtime.md` draws the boundary this type sits on: **the applications
//! own every decision a person makes; the runtime owns everything that follows
//! from one.** So there is no load here — [`rigel_format::load`] is a value
//! returning function and a caller installs what it produced — no window, no
//! dialog, and no interface.

use rigel_format::{Id, Puppet};

use crate::clamp::ClampReport;
use crate::counters::Counters;
use crate::handle::{AnimationHandle, ChannelHandle, NodeHandle, ParameterHandle};
use crate::input::{InputRefused, SceneEvent, Timestep};
use crate::pose::Pose;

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
pub struct Runtime {
    /// Private, so that the only route to a `Runtime` is an install, which is
    /// the moment every identifier resolves to a handle.
    ///
    /// `allow(dead_code)` because every body in this crate is
    /// `unimplemented!()` and so nothing reads it yet. The attribute goes with
    /// the first body that does.
    #[allow(dead_code)]
    pub(crate) embedding: Embedding,
}

impl Runtime {
    /// Installs a puppet, for an unnamed embedding.
    ///
    /// Equivalent to [`Runtime::install_for`] with [`Embedding::Live`]; the
    /// spelling most tests and both applications want, since the embedding
    /// selects nothing.
    pub fn install(_puppet: Puppet) -> Runtime {
        unimplemented!()
    }

    /// Installs a puppet, for a stated embedding (`DET-3`).
    pub fn install_for(_embedding: Embedding, _puppet: Puppet) -> Runtime {
        unimplemented!()
    }

    /// Which application this runtime was installed for.
    pub fn embedding(&self) -> Embedding {
        unimplemented!()
    }

    /// The installed puppet, unchanged by anything the pass did.
    ///
    /// **Evaluation never writes back.** A save of this is a save of what was
    /// loaded: `CLAMP-4` saves while a parameter is clamping and asserts the
    /// bytes, `PHYS-2` asserts no authored value was rewritten by a
    /// displacement, and `CHAIN-2` asserts a chain deformer never bakes itself
    /// into offsets.
    pub fn puppet(&self) -> &Puppet {
        unimplemented!()
    }

    /// What this runtime has counted since it was installed.
    pub fn counters(&self) -> Counters {
        unimplemented!()
    }

    // ---------------------------------------------------------- resolution

    /// Every node, in the tree's own preorder — which is draw order, the one
    /// thing order is allowed to decide (`docs/format.md`).
    pub fn nodes(&self) -> Vec<NodeHandle> {
        unimplemented!()
    }

    /// Every parameter, in **identifier** order.
    ///
    /// Not presentation order, which is the rigger's and is
    /// [`Runtime::mapping_targets`]'s (`ORD-1`). This is the order the stored
    /// collection is in, and the order a test walks when it has to say
    /// *everything else was unchanged* (`TRACK-2`).
    pub fn parameters(&self) -> Vec<ParameterHandle> {
        unimplemented!()
    }

    /// Every animation, in identifier order.
    pub fn animations(&self) -> Vec<AnimationHandle> {
        unimplemented!()
    }

    /// The handle for a stored node identifier, or `None` if the puppet has no
    /// such node.
    ///
    /// Resolution, which happens at install and whenever a caller comes in
    /// from the outside with an identifier — never inside the pass.
    pub fn node(&self, _id: Id) -> Option<NodeHandle> {
        unimplemented!()
    }

    /// The handle for a stored parameter identifier.
    pub fn parameter(&self, _id: Id) -> Option<ParameterHandle> {
        unimplemented!()
    }

    /// The handle for a stored animation identifier.
    pub fn animation(&self, _id: Id) -> Option<AnimationHandle> {
        unimplemented!()
    }

    /// The identifier a node handle resolved from.
    ///
    /// For a report or a message, which names an entity by identifier and
    /// never by name. Not frame-loop work.
    pub fn node_id(&self, _node: NodeHandle) -> Id {
        unimplemented!()
    }

    /// The identifier a parameter handle resolved from.
    pub fn parameter_id(&self, _parameter: ParameterHandle) -> Id {
        unimplemented!()
    }

    /// The identifier an animation handle resolved from.
    pub fn animation_id(&self, _animation: AnimationHandle) -> Id {
        unimplemented!()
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
    pub fn connect_channel(&mut self, _name: &str) -> Option<ChannelHandle> {
        unimplemented!()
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
    pub fn set_channel(
        &mut self,
        _channel: ChannelHandle,
        _value: f64,
    ) -> Result<(), InputRefused> {
        unimplemented!()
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
        unimplemented!()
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
        _parameter: ParameterHandle,
        _value: &[f64],
    ) -> Result<(), InputRefused> {
        unimplemented!()
    }

    /// Releases a parameter Studio was driving, leaving its declared base
    /// driver to it again — or nothing, in which case it rests at its neutral
    /// keypoint.
    pub fn release_parameter(&mut self, _parameter: ParameterHandle) {
        unimplemented!()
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
        unimplemented!()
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
    pub fn play(&mut self, _animation: AnimationHandle) {
        unimplemented!()
    }

    /// Stops an animation, which then blends out over **each track's own**
    /// `blend_duration` and contributes nothing after that (`END-2`).
    pub fn stop(&mut self, _animation: AnimationHandle) {
        unimplemented!()
    }

    /// Whether an animation is playing.
    ///
    /// `false` for an animation whose end behaviour this build does not
    /// understand, which **never starts** — not even when its trigger fires
    /// (`UNF-1`, `docs/format.md`).
    pub fn is_playing(&self, _animation: AnimationHandle) -> bool {
        unimplemented!()
    }

    /// Moves a playing animation's playhead to a stated time.
    ///
    /// A **time jump never scans** (`docs/concerns/performance.md`): seeking
    /// is logarithmic in the worst case, so scrubbing a minute-long timeline
    /// costs what seeking one keyframe costs. The sampling route for a
    /// criterion with committed times — seek, then advance by a zero timestep
    /// to evaluate exactly there (`INTERP-1`, `LONG-1`, `LONG-2`).
    pub fn seek(&mut self, _animation: AnimationHandle, _seconds: f64) {
        unimplemented!()
    }

    /// Where a playing animation's playhead is, or `None` when it is not
    /// playing.
    ///
    /// **Wrapped, not accumulated** (`docs/concerns/performance.md`): a
    /// looping playhead that accumulated elapsed time would drift in float
    /// after hours, and the drift appears only hours into a stream.
    pub fn playhead(&self, _animation: AnimationHandle) -> Option<f64> {
        unimplemented!()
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
    pub fn raise(&mut self, _event: &SceneEvent) {
        unimplemented!()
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
    pub fn advance(&mut self, _timestep: Timestep) -> &Pose {
        unimplemented!()
    }

    /// The last pose produced, or the installed rest state before the first
    /// [`Runtime::advance`].
    pub fn pose(&self) -> &Pose {
        unimplemented!()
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
        unimplemented!()
    }
}
