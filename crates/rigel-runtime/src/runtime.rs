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
use crate::pose::{Pose, PosedTransform};
use crate::resolve::Resolved;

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
/// The playback half of that is **not built yet**: what a playing animation
/// has to remember is settled by the task that implements playing, which is
/// task 8 of `docs/wip/s4-evaluation-pass.md`, and allocating a shape nobody
/// has decided would be guessing at it. The resolution and the previous-frame
/// store are here.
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
    /// The previous frame's accumulated transforms, which physics reads and
    /// nothing else does (`docs/evaluation.md`, *Physics reads backwards,
    /// once*).
    ///
    /// Allocated here rather than on the first frame that wants it: a store
    /// created lazily is first-use work inside the frame loop
    /// (`docs/concerns/performance.md`, *Physics timing*). It is **swapped**
    /// with the pose's own buffer at the start of each frame, so neither is
    /// ever copied.
    previous: Vec<PosedTransform>,
    /// The clamp edges this frame crossed, cleared at the start of each one.
    ///
    /// At most one edge per axis per frame, so the capacity reserved at
    /// install is the bound and a frame never grows it (`CLAMP-5`).
    clamp_reports: Vec<ClampReport>,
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
        let pose = Pose::at_rest(&resolved);
        Runtime {
            embedding,
            // The rest transforms, because on the first frame after a load
            // there is no previous frame and every physics node reads its rest
            // transform (`docs/evaluation.md`).
            previous: resolved.rest_transforms.clone(),
            clamp_reports: Vec::with_capacity(resolved.rest_parameters.len()),
            counters: Counters { name_resolutions },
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
    pub fn nodes(&self) -> Vec<NodeHandle> {
        self.resolved.preorder.clone()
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
        // The frame's own bookkeeping, which is all of the loop that does not
        // belong to a stage: what a caller reads about this frame is cleared,
        // the previous frame's accumulated transforms are swapped out rather
        // than copied, and every buffer goes back to the rest state for the
        // stages to write over.
        self.clamp_reports.clear();
        self.pose.swap_accumulated(&mut self.previous);
        self.pose.begin_frame(&self.resolved);

        // Stages 1 to 6 are tasks 4 to 8 of
        // `docs/wip/s4-evaluation-pass.md`, in that order. Each writes into
        // the pose this frame has just reset, and none of them resolves a
        // name — which is what `Counters::name_resolutions` proves.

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
                    if part.mask != rigel_format::Id::NONE {
                        assert!(runtime.node(part.mask).is_some(), "a mask resolves");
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
        let names: Vec<String> = puppet
            .channel_mappings
            .iter()
            .map(|mapping| mapping.channel.clone())
            .collect();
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
                NodeBody::MeshGroup(group) => group.mesh.vertices.len(),
                _ => 0,
            };
            assert_eq!(
                runtime.pose().deformation(handle),
                vec![[0.0, 0.0]; vertices],
                "a node with no deformation binding carries an offset anyway"
            );
        }
    }

    #[test]
    fn a_frame_counts_itself_and_leaves_the_rest_state_where_no_stage_writes() {
        let scratch = Scratch::new("frames");
        let mut runtime = Runtime::install(generated(&scratch));
        let rest: Vec<_> = runtime
            .nodes()
            .into_iter()
            .map(|node| runtime.pose().composed_transform(node))
            .collect();
        for expected in 1..=3 {
            runtime.advance(frame());
            assert_eq!(runtime.pose().frame(), expected);
        }
        assert_eq!(
            runtime
                .nodes()
                .into_iter()
                .map(|node| runtime.pose().composed_transform(node))
                .collect::<Vec<_>>(),
            rest,
            "a frame moved a node although no stage that moves one exists yet"
        );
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
