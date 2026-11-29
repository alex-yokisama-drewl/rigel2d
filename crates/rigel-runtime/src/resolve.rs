//! Every stored identifier, resolved to a handle **once, at install**.
//!
//! This is [I3](../../../docs/invariants.md)'s other half. The invariant binds
//! what is written to a file — every stored reference is by stable identifier
//! — and says in the same breath that in memory the opposite is required:
//! *resolving identifiers down to handles or indices once at load is required,
//! because nothing in the frame loop may resolve by name.* What is here is that
//! resolution, and [`crate::Counters::name_resolutions`] is what proves the
//! frame loop does none of its own.
//!
//! # What a handle is an index into
//!
//! A [`NodeHandle`] indexes [`rigel_format::Puppet::nodes`] in its **stored**
//! order, and so do the per-node rows here. Draw order is a separate list,
//! [`Resolved::preorder`], because the stored order and the tree's preorder are
//! the same thing only in a canonical file and this type is built from whatever
//! a caller installed. The same holds for parameters and animations: the handle
//! is the stored position, and the orders anything presents are their own
//! lists.
//!
//! # Tolerant of a puppet nothing validated
//!
//! [`crate::Runtime::install`] cannot fail ([I4](../../../docs/invariants.md),
//! `docs/runtime.md`), and it takes a [`rigel_format::Puppet`] a caller may
//! have built or edited rather than loaded. So a reference that resolves to
//! nothing becomes `None` rather than a panic, and the preorder walk is
//! cycle-tolerant in the way `rigel_format`'s canonical writer already has to
//! be — a tree that is not one must come out as some order rather than as a
//! hang. A file that came through [`rigel_format::load`] cannot reach any of
//! those branches, because `reference-resolves`, `tree-acyclic` and
//! `exactly-one-root` are validation rules.
//!
//! # Why so much of this is not read yet
//!
//! The pass is built one stage per task (`docs/wip/s4-evaluation-pass.md`), and
//! this is the resolution every stage reads **through**. Stages 1 and 2 read
//! the response curves, the ranges, the base drivers and the track order; the
//! masks, the textures, the binding values and the physics outputs are stages
//! 3 to 6's. A row that nothing reads today is a reference that would
//! otherwise be resolved inside the frame loop by the task that needs it,
//! which is the thing the counter exists to catch. The module-wide `allow`
//! goes when the last stage lands.

#![allow(dead_code)]

use rigel_format::{BindingKind, EndBehaviour, Id, Interpolation, NodeBody, Puppet};

use crate::handle::{AnimationHandle, ChannelHandle, NodeHandle, ParameterHandle};
use crate::pose::PosedTransform;

/// One node, with every identifier it carries already resolved.
pub(crate) struct ResolvedNode {
    pub(crate) id: Id,
    /// The containing node, or `None` for a root.
    pub(crate) parent: Option<NodeHandle>,
    /// How many vertices this node's own mesh has. Zero for a kind that has
    /// none, which is what makes a composite's or a physics node's deformation
    /// an empty slice rather than a special case.
    pub(crate) vertices: usize,
    /// The part this one is masked by, resolved from `Part::mask`.
    pub(crate) mask: Option<NodeHandle>,
    /// Which texture a part references, as a position in
    /// [`rigel_format::Puppet::textures`]. A part **references** a texture and
    /// never owns one, so this is a reference like any other and is resolved
    /// like one.
    pub(crate) texture: Option<usize>,
    /// The one parameter a physics node drives, resolved from
    /// `PhysicsNode::output`. `None` for every other kind, and for a physics
    /// node driving nothing (`PHYS-4`).
    pub(crate) drives: Option<ParameterHandle>,
    /// The bindings whose target is this node, **in ascending binding
    /// identifier** — the order `docs/evaluation.md` fixes every sum at stage 4
    /// in, so that the order is the file's and never a collection's iteration.
    pub(crate) bindings: Vec<usize>,
}

/// One parameter, with what the pass needs of it.
pub(crate) struct ResolvedParameter {
    pub(crate) id: Id,
    /// One or two. Every value this parameter carries has exactly this many
    /// coordinates (`docs/format.md`, `one-coordinate-per-axis`).
    pub(crate) axes: usize,
    /// Each axis's declared range, narrowed to the precision the pass
    /// evaluates in and **ordered low to high**, so stage 2's clamp needs no
    /// guard against a file that stored them the other way round.
    pub(crate) ranges: Vec<[f32; 2]>,
    /// The channel mapping that feeds this parameter, as a position in
    /// [`Resolved::mappings`].
    ///
    /// `at-most-one-base-driver` makes this at most one for a validated file;
    /// where a caller installed a puppet carrying two, the last one stored
    /// wins and nothing panics, because install cannot fail.
    pub(crate) mapping: Option<usize>,
    /// The keypoint grid stage 3 interpolates over, **derived here**.
    ///
    /// `docs/evaluation.md` section 3: the grid is derived rather than
    /// declared, and deriving it is exactly the kind of work that may not
    /// happen in the frame loop (`docs/concerns/performance.md`).
    pub(crate) grid: Grid,
    /// Whether a physics node drives this parameter, which is the other kind
    /// of base driver the format defines (`docs/evaluation.md`).
    pub(crate) driven_by_physics: bool,
}

/// A parameter's keypoints, as the grid stage 3 interpolates over.
///
/// **Derived, never declared** (`docs/evaluation.md`, section 3): each axis's
/// coordinate set is the distinct coordinates the stored keypoints carry on
/// that axis, and the grid is their cross product. Nothing in the file states
/// it and the validator refuses no parameter for the shape of it — *four
/// bilinearly* is satisfiable only because of this, since nothing else made
/// four keypoints exist around a value.
///
/// **A grid position with no stored keypoint is legal**, and
/// [`Grid::keypoints`] holds `None` there. Bilinear always has four corners;
/// the ones nothing is stored at contribute nothing.
///
/// # Why the coordinates stay at the stored precision
///
/// The pass evaluates in `f32` and the stored form is `f64`, and the narrowing
/// happens **where a stored number becomes an evaluated one** — which for a
/// binding is its interpolated contribution, not the grid it was interpolated
/// over. Deriving the coordinate set after narrowing would also merge two
/// stored coordinates that differ only below `f32`, which is a grid the file
/// does not describe.
pub(crate) struct Grid {
    /// Per axis, in axis order: the distinct coordinates the stored keypoints
    /// carry on that axis, **ascending**. Empty for a parameter with no
    /// keypoints, which makes every binding on it contribute nothing.
    pub(crate) coordinates: Vec<Vec<f64>>,
    /// Which stored keypoint sits at each grid position, as a position in
    /// `Parameter::keypoints` — which is the position a binding's values are
    /// indexed by (`docs/format.md`: one entry per keypoint of the parameter).
    ///
    /// Ordered by grid position: axis zero major, so that ascending position
    /// here is ascending keypoint position lexicographically, which is the
    /// order the file already stores its keypoints in.
    pub(crate) keypoints: Vec<Option<u32>>,
}

impl Grid {
    /// How many coordinates the last axis carries, which is the stride
    /// between two grid rows. One for a one-dimensional parameter.
    pub(crate) fn stride(&self) -> usize {
        match self.coordinates.len() {
            0 | 1 => 1,
            _ => self.coordinates[1].len(),
        }
    }
}

/// One binding, with its parameter and its target resolved.
pub(crate) struct ResolvedBinding {
    pub(crate) id: Id,
    pub(crate) kind: BindingKind,
    /// The parameter this binding reads.
    pub(crate) parameter: Option<ParameterHandle>,
    /// The node this binding drives.
    pub(crate) target: Option<NodeHandle>,
    /// Skipped at stage 3, contributing nothing, while remaining in the file
    /// and in the interface (`docs/evaluation.md`, *What a stale binding
    /// does*).
    pub(crate) stale: bool,
    /// Where this binding sits in [`rigel_format::Puppet::bindings`], so a
    /// stage reaches its stored values without searching for it.
    pub(crate) stored: usize,
}

/// One animation, with each of its tracks' parameters resolved.
pub(crate) struct ResolvedAnimation {
    pub(crate) id: Id,
    pub(crate) tracks: Vec<ResolvedTrack>,
    /// Whether [`crate::Runtime::play`] may start it.
    ///
    /// `false` for an animation whose end behaviour this build has never heard
    /// of: it **never starts**, not even when its trigger fires, because
    /// treating it as loop, hold or release is the guess the rule forbids
    /// (`UNF-1`, `docs/format.md`).
    pub(crate) startable: bool,
    /// What happens at the last keyframe.
    pub(crate) end_behaviour: EndBehaviour,
    /// The time of the last keyframe of any of its tracks — the animation's
    /// own length, which a looping playhead is wrapped by and a holding one
    /// stops at. Zero for an animation whose tracks carry one keyframe or
    /// none, which is the zero-duration loop the security sweep names.
    pub(crate) length: f64,
}

/// One track: the part of an animation that drives one parameter.
pub(crate) struct ResolvedTrack {
    pub(crate) id: Id,
    pub(crate) parameter: Option<ParameterHandle>,
    /// Where this track sits in its animation's stored `tracks`.
    pub(crate) stored: usize,
    /// Whether this track contributes nothing at every time.
    ///
    /// **The whole track, not the segment**: where a segment's interpolation
    /// mode is one this build has never heard of, a track contributing across
    /// part of its timeline and vanishing across the rest would pop at the
    /// boundary (`UNF-1`, `docs/format.md`). Decided here so that the frame
    /// loop never walks a track's keyframes looking for one.
    pub(crate) inert: bool,
}

/// One channel the installed puppet has a mapping for.
///
/// A channel is **named outward** — it is supplied by a source the puppet has
/// never met — so the name is the contract and I3 does not bind it. What I3
/// binds is that the name is resolved once, here and at
/// [`crate::Runtime::connect_channel`], and that the frame loop carries the
/// handle instead.
pub(crate) struct ResolvedChannel {
    pub(crate) name: String,
    /// The mappings that read this channel. Several may: a channel is one
    /// named value and nothing says one puppet reads it once.
    pub(crate) mappings: Vec<usize>,
}

/// One channel mapping, with its channels and its parameter resolved.
///
/// **Per axis of the parameter it feeds**, as the stored form is: a channel
/// and a curve each, so that stage 1 reaches every axis without a second
/// mapping, which *at most one base driver per parameter* forbids.
pub(crate) struct ResolvedMapping {
    pub(crate) id: Id,
    /// One per axis, in axis order. Shorter than the parameter's axes only
    /// for a puppet nothing validated — `one-entry-per-axis` — and stage 1
    /// leaves an axis this does not reach resting at its neutral coordinate.
    pub(crate) channels: Vec<ChannelHandle>,
    pub(crate) parameter: Option<ParameterHandle>,
    /// Where this mapping sits in [`rigel_format::Puppet::channel_mappings`],
    /// so a report reaches the stored mapping without searching for it.
    pub(crate) stored: usize,
    /// Per axis, that axis's response curve points, **sorted by input**.
    ///
    /// `response-curve-points-ordered` makes a validated file's points
    /// already ascend, so the sort is defensive rather than required: install
    /// cannot fail ([I4](../../../docs/invariants.md)) and takes a puppet a
    /// caller may have built or edited, while stage 1 finds the bracketing
    /// pair by binary search, which answers unordered points wrongly rather
    /// than failing on them.
    pub(crate) curves: Vec<Vec<[f64; 2]>>,
}

/// A puppet's identifiers, resolved.
pub(crate) struct Resolved {
    pub(crate) nodes: Vec<ResolvedNode>,
    /// Depth-first preorder, siblings in their stored order — which is draw
    /// order, the one thing order is allowed to decide (`docs/format.md`).
    /// Root-down accumulation walks this.
    pub(crate) preorder: Vec<NodeHandle>,
    pub(crate) parameters: Vec<ResolvedParameter>,
    pub(crate) bindings: Vec<ResolvedBinding>,
    pub(crate) animations: Vec<ResolvedAnimation>,
    pub(crate) channels: Vec<ResolvedChannel>,
    pub(crate) mappings: Vec<ResolvedMapping>,
    /// The parameters Live offers as mapping targets, in the rigger's order
    /// (`ORD-1`, `MAP-1`, `MAP-2`). Derived here rather than per call, because
    /// it is derived data and the derivation is never written back (`MAP-3`).
    pub(crate) mapping_targets: Vec<ParameterHandle>,
    /// Each parameter's value at rest: its neutral keypoint.
    ///
    /// Flat, one run of [`ResolvedParameter::axes`] per parameter, in handle
    /// order. A parameter whose base driver has no data rests here, which is
    /// not what a channel value of zero maps to (`docs/evaluation.md`,
    /// `LOST-1`).
    pub(crate) rest_parameters: Vec<f32>,
    /// Where each parameter's run of coordinates starts in a flat per-axis
    /// buffer, with the total at the end. [`crate::Pose`] is laid out by it,
    /// and so are the rest values and the clamp states, so there is one
    /// definition of the layout rather than three that must agree.
    pub(crate) parameter_spans: Vec<usize>,
    /// Every track that drives a parameter, as `(animation, track)` positions
    /// in [`Resolved::animations`], **in the order stage 2 sums them**:
    /// grouped by parameter, and within a parameter by animation identifier
    /// and then by track identifier (`docs/evaluation.md`, *The order of the
    /// sum is fixed by data*; `ADD-4`).
    pub(crate) parameter_tracks: Vec<(u32, u32)>,
    /// Where each parameter's run of [`Resolved::parameter_tracks`] starts.
    pub(crate) parameter_track_spans: Vec<usize>,
    /// Each node's authored local transform, narrowed to the precision the
    /// pass evaluates in. What stage 4 sums its contributions onto.
    pub(crate) rest_transforms: Vec<PosedTransform>,
    nodes_by_id: Vec<(Id, usize)>,
    parameters_by_id: Vec<(Id, usize)>,
    animations_by_id: Vec<(Id, usize)>,
}

impl Resolved {
    /// Resolves a whole puppet, and counts the names it resolved.
    ///
    /// The count is of **names**, not identifiers: an identifier resolved to a
    /// handle is the thing this module does everywhere and counting it would
    /// make the counter a measure of puppet size. What the counter is for is
    /// that nothing resolves a *name* after install
    /// (`docs/concerns/performance.md`, *The frame loop*), and the names a
    /// puppet carries that anything resolves are its channel mappings'.
    pub(crate) fn of(puppet: &Puppet) -> (Resolved, u64) {
        let nodes_by_id = index_by_id(puppet.nodes.iter().map(|node| node.id));
        let parameters_by_id = index_by_id(puppet.parameters.iter().map(|p| p.id));
        let animations_by_id = index_by_id(puppet.animations.iter().map(|a| a.id));
        let textures_by_id = index_by_id(puppet.textures.iter().map(|t| t.id));

        let node_of = |id: Id| find(&nodes_by_id, id).map(NodeHandle);
        let parameter_of = |id: Id| find(&parameters_by_id, id).map(ParameterHandle);

        // Bindings, in ascending binding identifier. The stored collection is
        // already in it for a canonical file; sorting is what makes the order
        // the data's rather than the file's.
        let mut order: Vec<usize> = (0..puppet.bindings.len()).collect();
        order.sort_by_key(|at| puppet.bindings[*at].id);
        let bindings: Vec<ResolvedBinding> = order
            .iter()
            .map(|at| {
                let binding = &puppet.bindings[*at];
                ResolvedBinding {
                    id: binding.id,
                    kind: binding.kind,
                    parameter: parameter_of(binding.parameter),
                    target: node_of(binding.target),
                    stale: binding.stale,
                    stored: *at,
                }
            })
            .collect();

        let mut nodes: Vec<ResolvedNode> = puppet
            .nodes
            .iter()
            .map(|node| {
                let (vertices, mask, texture, drives) = match &node.body {
                    NodeBody::Part(part) => (
                        part.mesh.vertices.len(),
                        node_of(part.mask),
                        find(&textures_by_id, part.texture),
                        None,
                    ),
                    NodeBody::MeshGroup(group) => (group.mesh.vertices.len(), None, None, None),
                    NodeBody::Composite => (0, None, None, None),
                    NodeBody::Physics(physics) => (0, None, None, parameter_of(physics.output)),
                };
                ResolvedNode {
                    id: node.id,
                    parent: node_of(node.parent),
                    vertices,
                    mask,
                    texture,
                    drives,
                    bindings: Vec::new(),
                }
            })
            .collect();
        for (at, binding) in bindings.iter().enumerate() {
            if let Some(target) = binding.target {
                nodes[target.0].bindings.push(at);
            }
        }

        let mut parameters: Vec<ResolvedParameter> = puppet
            .parameters
            .iter()
            .map(|parameter| ResolvedParameter {
                id: parameter.id,
                axes: parameter.axes.len(),
                ranges: parameter
                    .axes
                    .iter()
                    .map(|axis| {
                        let [low, high] = axis.range;
                        [low.min(high) as f32, low.max(high) as f32]
                    })
                    .collect(),
                mapping: None,
                grid: grid(parameter),
                driven_by_physics: false,
            })
            .collect();
        for node in &nodes {
            if let Some(driven) = node.drives {
                parameters[driven.0].driven_by_physics = true;
            }
        }

        let animations: Vec<ResolvedAnimation> = puppet
            .animations
            .iter()
            .map(|animation| ResolvedAnimation {
                id: animation.id,
                tracks: animation
                    .tracks
                    .iter()
                    .enumerate()
                    .map(|(at, track)| ResolvedTrack {
                        id: track.id,
                        parameter: parameter_of(track.parameter),
                        stored: at,
                        inert: track.keyframes.iter().any(|keyframe| {
                            matches!(keyframe.interpolation, Interpolation::Unfamiliar(_))
                        }),
                    })
                    .collect(),
                startable: !matches!(animation.end_behaviour, EndBehaviour::Unfamiliar(_)),
                end_behaviour: animation.end_behaviour.clone(),
                length: animation
                    .tracks
                    .iter()
                    .filter_map(|track| track.keyframes.last().map(|keyframe| keyframe.time))
                    .fold(0.0f64, f64::max),
            })
            .collect();

        let (channels, mappings, name_resolutions) = resolve_channels(puppet, &parameter_of);
        for (at, mapping) in mappings.iter().enumerate() {
            if let Some(parameter) = mapping.parameter {
                parameters[parameter.0].mapping = Some(at);
            }
        }

        let (parameter_tracks, parameter_track_spans) = parameter_tracks(&parameters, &animations);

        let resolved = Resolved {
            preorder: preorder(&nodes),
            mapping_targets: mapping_targets(puppet),
            rest_parameters: rest_parameters(puppet),
            parameter_spans: spans(parameters.iter().map(|parameter| parameter.axes)),
            parameter_tracks,
            parameter_track_spans,
            rest_transforms: puppet
                .nodes
                .iter()
                .map(|node| PosedTransform::of(&node.transform))
                .collect(),
            nodes,
            parameters,
            bindings,
            animations,
            channels,
            mappings,
            nodes_by_id,
            parameters_by_id,
            animations_by_id,
        };
        (resolved, name_resolutions)
    }

    pub(crate) fn node(&self, id: Id) -> Option<NodeHandle> {
        find(&self.nodes_by_id, id).map(NodeHandle)
    }

    pub(crate) fn parameter(&self, id: Id) -> Option<ParameterHandle> {
        find(&self.parameters_by_id, id).map(ParameterHandle)
    }

    pub(crate) fn animation(&self, id: Id) -> Option<AnimationHandle> {
        find(&self.animations_by_id, id).map(AnimationHandle)
    }

    /// A channel's handle, by name. The one name resolution the runtime does
    /// after install, and it happens when a source connects.
    pub(crate) fn channel(&self, name: &str) -> Option<ChannelHandle> {
        self.channels
            .binary_search_by(|channel| channel.name.as_str().cmp(name))
            .ok()
            .map(ChannelHandle)
    }

    /// Every parameter, in identifier order.
    pub(crate) fn parameters_by_identifier(&self) -> Vec<ParameterHandle> {
        by_identifier(&self.parameters_by_id)
            .map(ParameterHandle)
            .collect()
    }

    /// Every animation, in identifier order.
    pub(crate) fn animations_by_identifier(&self) -> Vec<AnimationHandle> {
        by_identifier(&self.animations_by_id)
            .map(AnimationHandle)
            .collect()
    }
}

/// The distinct channel names a puppet's mappings carry, and the mappings
/// resolved onto them.
///
/// Sorted by name, so the handle a given puppet issues for a given channel is
/// the same on every install — a handle whose value depended on the order a
/// collection happened to iterate would be one more thing between two runs and
/// bit-exactness.
fn resolve_channels(
    puppet: &Puppet,
    parameter_of: &impl Fn(Id) -> Option<ParameterHandle>,
) -> (Vec<ResolvedChannel>, Vec<ResolvedMapping>, u64) {
    let mut names: Vec<&str> = puppet
        .channel_mappings
        .iter()
        .flat_map(|mapping| mapping.channel.iter().map(String::as_str))
        .collect();
    names.sort_unstable();
    names.dedup();
    let mut channels: Vec<ResolvedChannel> = names
        .iter()
        .map(|name| ResolvedChannel {
            name: (*name).to_owned(),
            mappings: Vec::new(),
        })
        .collect();

    let mut resolutions = 0;
    let mut mappings = Vec::with_capacity(puppet.channel_mappings.len());
    for (at, mapping) in puppet.channel_mappings.iter().enumerate() {
        let mut resolved_channels = Vec::with_capacity(mapping.channel.len());
        for name in &mapping.channel {
            // One name resolution **per axis**, here at install, so that
            // nothing resolves this name again for the life of the puppet. Per
            // axis rather than per mapping because each axis names its own
            // channel and each name is a separate resolution.
            resolutions += 1;
            let channel = names
                .binary_search(&name.as_str())
                .expect("every mapping's channel name is in the deduplicated list");
            // A mapping reading one channel on both axes is one entry here:
            // this list is *which mappings read this channel*, not how often.
            if !channels[channel].mappings.contains(&at) {
                channels[channel].mappings.push(at);
            }
            resolved_channels.push(ChannelHandle(channel));
        }
        let curves = mapping
            .response_curve
            .iter()
            .map(|curve| {
                let mut points = curve.points.clone();
                points.sort_by(|a, b| a[0].total_cmp(&b[0]));
                points
            })
            .collect();
        mappings.push(ResolvedMapping {
            id: mapping.id,
            channels: resolved_channels,
            parameter: parameter_of(mapping.parameter),
            stored: at,
            curves,
        });
    }
    (channels, mappings, resolutions)
}

/// The parameters Live offers as mapping targets, in the rigger's order.
///
/// Three rules meet here. The order is the stored presentation order, ties
/// broken by identifier, a parameter carrying none sorting after those with one
/// (`ORD-1`). `mappable: false` **hides and does not forbid** (`MAP-1`). And a
/// parameter something is in fact mapped to is offered whatever the flag says
/// (`MAP-2`), because the state where a file calls a parameter unmappable while
/// a channel feeds it is the one a streamer cannot get out of without opening
/// Studio.
fn mapping_targets(puppet: &Puppet) -> Vec<ParameterHandle> {
    let mut offered: Vec<usize> = (0..puppet.parameters.len())
        .filter(|at| {
            let parameter = &puppet.parameters[*at];
            parameter.mappable
                || puppet
                    .channel_mappings
                    .iter()
                    .any(|mapping| mapping.parameter == parameter.id)
        })
        .collect();
    offered.sort_by_key(|at| {
        let parameter = &puppet.parameters[*at];
        (parameter.order.is_none(), parameter.order, parameter.id.0)
    });
    offered.into_iter().map(ParameterHandle).collect()
}

/// Every parameter's value at rest, flat, one run per parameter.
///
/// The neutral keypoint is *the keypoint on a parameter's axis that is its
/// authored resting value* (`docs/vocabulary.md`), and
/// `exactly-one-neutral-keypoint` is a validation rule — so the fallback below
/// is unreachable for a puppet that came through a load, and exists because
/// install cannot fail. Zero is the fallback, brought inside the declared
/// range, because a parameter with nothing authored as its rest has no rest
/// anybody stated.
fn rest_parameters(puppet: &Puppet) -> Vec<f32> {
    let mut rest = Vec::with_capacity(puppet.parameters.iter().map(|p| p.axes.len()).sum());
    for parameter in &puppet.parameters {
        let neutral = parameter.keypoints.iter().find(|keypoint| keypoint.neutral);
        for (axis, declared) in parameter.axes.iter().enumerate() {
            let [low, high] = declared.range;
            let value = match neutral.and_then(|keypoint| keypoint.position.get(axis)) {
                Some(position) => *position,
                None => 0.0f64.clamp(low.min(high), high.max(low)),
            };
            rest.push(value as f32);
        }
    }
    rest
}

/// A parameter's derived keypoint grid.
///
/// Tolerant throughout, because install cannot fail
/// ([I4](../../../docs/invariants.md)): a keypoint whose position is short of
/// a coordinate — which `one-coordinate-per-axis` refuses, so only a puppet
/// nothing validated carries one — sits at no grid position and is simply not
/// placed, and two keypoints at one position, which `keypoints-ordered`
/// refuses, leave the later one in the cell.
fn grid(parameter: &rigel_format::Parameter) -> Grid {
    let coordinates: Vec<Vec<f64>> = (0..parameter.axes.len())
        .map(|axis| {
            let mut found: Vec<f64> = parameter
                .keypoints
                .iter()
                .filter_map(|keypoint| keypoint.position.get(axis).copied())
                .collect();
            // `total_cmp` rather than `partial_cmp`: a non-finite coordinate
            // is `numbers-finite`'s to refuse, and a sort that panicked on one
            // would be an install that failed.
            found.sort_by(f64::total_cmp);
            found.dedup_by(|a, b| a.total_cmp(b).is_eq());
            found
        })
        .collect();

    let cells = if coordinates.is_empty() {
        0
    } else {
        coordinates.iter().map(Vec::len).product()
    };
    let mut keypoints = vec![None; cells];
    for (at, keypoint) in parameter.keypoints.iter().enumerate() {
        let mut cell = 0usize;
        let mut placed = true;
        for (axis, along) in coordinates.iter().enumerate() {
            match keypoint
                .position
                .get(axis)
                .and_then(|position| along.binary_search_by(|c| c.total_cmp(position)).ok())
            {
                Some(found) => cell = cell * along.len() + found,
                None => {
                    placed = false;
                    break;
                }
            }
        }
        if placed && cell < keypoints.len() {
            keypoints[cell] = Some(at as u32);
        }
    }
    Grid {
        coordinates,
        keypoints,
    }
}

/// The tree's depth-first preorder, siblings in their stored order.
///
/// Tolerant of a tree that is not one, for the reason the module comment gives:
/// a node reachable from no root, and a cycle, both have to come out as some
/// order. Anything the walk did not reach is appended in stored order, so that
/// the preorder is a permutation of the nodes however malformed the tree is —
/// a node missing from it would be a node the pass never evaluated.
fn preorder(nodes: &[ResolvedNode]) -> Vec<NodeHandle> {
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let mut roots: Vec<usize> = Vec::new();
    for (at, node) in nodes.iter().enumerate() {
        match node.parent {
            Some(parent) if parent.0 != at => children[parent.0].push(at),
            _ => roots.push(at),
        }
    }

    let mut seen = vec![false; nodes.len()];
    let mut out = Vec::with_capacity(nodes.len());
    let mut stack: Vec<usize> = roots.into_iter().rev().collect();
    while let Some(at) = stack.pop() {
        if std::mem::replace(&mut seen[at], true) {
            continue;
        }
        out.push(NodeHandle(at));
        stack.extend(children[at].iter().rev());
    }
    for (at, reached) in seen.iter().enumerate() {
        if !reached {
            out.push(NodeHandle(at));
        }
    }
    out
}

/// Every track driving each parameter, in the order stage 2 sums them.
///
/// Grouped by parameter, and within a parameter by **animation identifier and
/// then track identifier** — the order `docs/evaluation.md` fixes, derived
/// once here so that a frame neither sorts nor searches for it. A track whose
/// parameter resolves to nothing drives nothing and is not in the list.
fn parameter_tracks(
    parameters: &[ResolvedParameter],
    animations: &[ResolvedAnimation],
) -> (Vec<(u32, u32)>, Vec<usize>) {
    let mut per_parameter: Vec<Vec<(Id, Id, u32, u32)>> = Vec::with_capacity(parameters.len());
    per_parameter.resize_with(parameters.len(), Vec::new);
    for (at, animation) in animations.iter().enumerate() {
        for (track_at, track) in animation.tracks.iter().enumerate() {
            if let Some(parameter) = track.parameter {
                per_parameter[parameter.0].push((
                    animation.id,
                    track.id,
                    at as u32,
                    track_at as u32,
                ));
            }
        }
    }

    let mut flat = Vec::new();
    let mut spans = vec![0];
    for mut tracks in per_parameter {
        tracks.sort_by_key(|(animation, track, _, _)| (*animation, *track));
        flat.extend(tracks.iter().map(|(_, _, at, track_at)| (*at, *track_at)));
        spans.push(flat.len());
    }
    (flat, spans)
}

/// Where each entity's run starts in a flat buffer, with the total at the end.
///
/// One more entry than there are entities, so that a span is a pair of
/// neighbours and the last entity needs no special case.
pub(crate) fn spans(lengths: impl Iterator<Item = usize>) -> Vec<usize> {
    let mut at = 0;
    let mut spans = vec![0];
    for length in lengths {
        at += length;
        spans.push(at);
    }
    spans
}

/// An identifier-to-position table, sorted so a lookup is a binary search.
fn index_by_id(ids: impl Iterator<Item = Id>) -> Vec<(Id, usize)> {
    let mut table: Vec<(Id, usize)> = ids.enumerate().map(|(at, id)| (id, at)).collect();
    table.sort_unstable();
    table
}

/// Where an identifier sits, or `None` when the puppet carries no such entity.
fn find(table: &[(Id, usize)], id: Id) -> Option<usize> {
    table
        .binary_search_by_key(&id, |(stored, _)| *stored)
        .ok()
        .map(|found| table[found].1)
}

/// The positions in a table, in identifier order.
fn by_identifier(table: &[(Id, usize)]) -> impl Iterator<Item = usize> + '_ {
    table.iter().map(|(_, at)| *at)
}

#[cfg(test)]
mod tests {
    use rigel_format::{
        Animation, Axis, AxisPolarity, Binding, BindingValues, ChannelMapping, CompositionMode,
        EndBehaviour, Extensions, Keyframe, Keypoint, Mesh, Node, Parameter, Part, PhysicsNode,
        Preserved, ResponseCurve, TextureFlip, Track, Transform,
    };

    use super::*;

    fn transform(x: f64) -> Transform {
        Transform {
            translation: [x, 0.0],
            rotation: 0.0,
            scale: [1.0, 1.0],
        }
    }

    fn mesh(vertices: usize) -> Mesh {
        Mesh {
            vertices: vec![[0.0, 0.0]; vertices],
            uvs: vec![[0.0, 0.0]; vertices],
            triangles: Vec::new(),
        }
    }

    fn part(mask: Id, vertices: usize) -> NodeBody {
        NodeBody::Part(Part {
            mesh: mesh(vertices),
            texture: Id(40),
            texture_flip: TextureFlip::default(),
            mask,
            provenance: None,
            chain_deformer: None,
        })
    }

    fn node(id: u64, parent: u64, body: NodeBody) -> Node {
        Node {
            id: Id(id),
            parent: Id(parent),
            name: format!("node-{id}"),
            transform: transform(id as f64),
            body,
            extensions: Extensions::default(),
        }
    }

    fn parameter(id: u64, order: Option<i64>, mappable: bool, neutral: f64) -> Parameter {
        Parameter {
            id: Id(id),
            name: format!("parameter-{id}"),
            axes: vec![Axis {
                range: [-1.0, 1.0],
                polarity: AxisPolarity::Bilateral,
            }],
            keypoints: vec![
                Keypoint {
                    id: Id(id * 10),
                    position: vec![-1.0],
                    neutral: false,
                },
                Keypoint {
                    id: Id(id * 10 + 1),
                    position: vec![neutral],
                    neutral: true,
                },
            ],
            order,
            mappable,
        }
    }

    /// A mapping onto a **one-dimensional** parameter: one channel and one
    /// curve, which is one per axis.
    fn mapping(id: u64, channel: &str, parameter: u64) -> ChannelMapping {
        ChannelMapping {
            id: Id(id),
            channel: vec![channel.to_owned()],
            parameter: Id(parameter),
            source: "tracker".to_owned(),
            response_curve: vec![ResponseCurve {
                points: vec![[0.0, 0.0], [1.0, 1.0]],
            }],
        }
    }

    fn binding(id: u64, parameter: u64, target: u64, stale: bool) -> Binding {
        Binding {
            id: Id(id),
            kind: BindingKind::Transform,
            parameter: Id(parameter),
            target: Id(target),
            values: BindingValues::Transform(vec![transform(0.0), transform(1.0)]),
            stale,
        }
    }

    /// A puppet with one of everything this module resolves, and **stored out
    /// of canonical order on purpose**: the nodes are not in preorder and the
    /// bindings are not in identifier order, so an implementation that trusted
    /// the collection's order would be visible here rather than only on a file
    /// somebody hand-edited.
    fn subject() -> Puppet {
        Puppet {
            id: Id(1),
            name: "subject".to_owned(),
            high_water_mark: 1_000,
            root: Id(10),
            gravity: 1.0,
            composition_mode: CompositionMode::Sum,
            declared_version: None,
            nodes: vec![
                node(11, 10, part(Id(13), 3)),
                node(10, Id::NONE.0, NodeBody::Composite),
                node(
                    12,
                    10,
                    NodeBody::Physics(PhysicsNode {
                        length: 1.0,
                        gravity: 1.0,
                        frequency: 1.0,
                        angle_damping: 0.5,
                        length_damping: 0.5,
                        output: Id(21),
                        output_source: Vec::new(),
                        output_scale: Vec::new(),
                    }),
                ),
                node(13, 10, part(Id::NONE, 2)),
            ],
            parameters: vec![
                parameter(20, Some(2), true, 0.25),
                parameter(21, None, false, -0.5),
                parameter(22, Some(1), false, 0.0),
                parameter(23, Some(0), false, 0.0),
            ],
            bindings: vec![
                binding(51, 20, 13, true),
                binding(50, 20, 11, false),
                binding(52, 20, 999, false),
            ],
            animations: vec![Animation {
                id: Id(60),
                name: "idle".to_owned(),
                tracks: vec![Track {
                    id: Id(61),
                    parameter: Id(22),
                    blend_duration: 0.0,
                    keyframes: vec![Keyframe {
                        time: 0.0,
                        value: vec![0.0],
                        interpolation: rigel_format::Interpolation::Linear,
                        control_points: None,
                    }],
                }],
                end_behaviour: EndBehaviour::Hold,
                triggers: Vec::new(),
            }],
            channel_mappings: vec![
                mapping(30, "head_x", 22),
                mapping(31, "head_x", 21),
                mapping(32, "a_blink", 20),
            ],
            textures: Vec::new(),
            extensions: Extensions::default(),
            preserved: Preserved::default(),
        }
    }

    /// The handle a stored identifier resolved to, for an assertion that wants
    /// to name the entity rather than its position.
    fn at(resolved: &Resolved, id: u64) -> NodeHandle {
        resolved.node(Id(id)).expect("the node resolves")
    }

    #[test]
    fn the_preorder_is_the_trees_and_not_the_stored_order() {
        let resolved = Resolved::of(&subject()).0;
        assert_eq!(
            resolved
                .preorder
                .iter()
                .map(|node| resolved.nodes[node.0].id)
                .collect::<Vec<_>>(),
            vec![Id(10), Id(11), Id(12), Id(13)],
            "the walk followed the stored order rather than the tree"
        );
    }

    #[test]
    fn every_node_appears_in_the_preorder_exactly_once() {
        let mut puppet = subject();
        // A node whose parent is nobody, which no validated file carries and
        // which install cannot refuse.
        puppet.nodes.push(node(14, 777, NodeBody::Composite));
        let resolved = Resolved::of(&puppet).0;
        let mut seen: Vec<usize> = resolved.preorder.iter().map(|node| node.0).collect();
        seen.sort_unstable();
        assert_eq!(
            seen,
            (0..resolved.nodes.len()).collect::<Vec<_>>(),
            "a node the pass would never evaluate is missing from the preorder"
        );
    }

    #[test]
    fn a_cycle_comes_out_as_an_order_rather_than_a_hang() {
        let mut puppet = subject();
        puppet.nodes[1].parent = Id(13);
        let resolved = Resolved::of(&puppet).0;
        assert_eq!(resolved.preorder.len(), resolved.nodes.len());
    }

    #[test]
    fn every_reference_a_node_carries_is_resolved() {
        let resolved = Resolved::of(&subject()).0;
        let part = &resolved.nodes[at(&resolved, 11).0];
        assert_eq!(part.parent, Some(at(&resolved, 10)));
        assert_eq!(part.mask, Some(at(&resolved, 13)), "a mask is a reference");
        assert_eq!(part.vertices, 3);
        let physics = &resolved.nodes[at(&resolved, 12).0];
        assert_eq!(
            physics.drives,
            resolved.parameter(Id(21)),
            "the one parameter a physics node drives is a reference"
        );
        assert_eq!(resolved.nodes[at(&resolved, 10).0].parent, None);
    }

    #[test]
    fn a_reference_to_nothing_resolves_to_none_rather_than_panicking() {
        let resolved = Resolved::of(&subject()).0;
        let dangling = resolved
            .bindings
            .iter()
            .find(|binding| binding.id == Id(52))
            .expect("the binding is there");
        assert_eq!(dangling.target, None);
        assert!(
            resolved
                .nodes
                .iter()
                .all(|node| !node.bindings.contains(&2)),
            "a binding targeting nothing was attached to a node anyway"
        );
        assert_eq!(resolved.node(Id(999)), None);
    }

    #[test]
    fn bindings_are_in_ascending_binding_identifier() {
        let resolved = Resolved::of(&subject()).0;
        assert_eq!(
            resolved
                .bindings
                .iter()
                .map(|binding| binding.id)
                .collect::<Vec<_>>(),
            vec![Id(50), Id(51), Id(52)],
            "the stored order reached the pass"
        );
        let stale = &resolved.bindings[1];
        assert!(stale.stale, "a stale binding keeps its mark");
        assert_eq!(stale.target, Some(at(&resolved, 13)));
        assert_eq!(resolved.nodes[at(&resolved, 11).0].bindings, vec![0]);
    }

    #[test]
    fn a_tracks_parameter_is_resolved() {
        let resolved = Resolved::of(&subject()).0;
        let track = &resolved.animations[0].tracks[0];
        assert_eq!(track.parameter, resolved.parameter(Id(22)));
        assert_eq!(resolved.animation(Id(60)), Some(AnimationHandle(0)));
    }

    #[test]
    fn the_mapping_list_is_in_presentation_order_and_hiding_is_not_forbidding() {
        let resolved = Resolved::of(&subject()).0;
        assert_eq!(
            resolved
                .mapping_targets
                .iter()
                .map(|parameter| resolved.parameters[parameter.0].id)
                .collect::<Vec<_>>(),
            // 22 before 20 by stored order; 21 last because it carries none;
            // 23 absent because it is neither mappable nor mapped.
            vec![Id(22), Id(20), Id(21)],
        );
    }

    #[test]
    fn a_channel_name_is_resolved_once_per_mapping_and_the_distinct_names_are_the_channels() {
        let (resolved, resolutions) = Resolved::of(&subject());
        assert_eq!(
            resolutions, 3,
            "one name resolution per mapping, at install and never again"
        );
        assert_eq!(
            resolved
                .channels
                .iter()
                .map(|channel| channel.name.as_str())
                .collect::<Vec<_>>(),
            vec!["a_blink", "head_x"],
            "two mappings reading one channel are one channel"
        );
        let head = resolved.channel("head_x").expect("the channel resolves");
        assert_eq!(resolved.channels[head.0].mappings, vec![0, 1]);
        assert_eq!(resolved.channel("nothing_sends_this"), None);
        assert_eq!(resolved.mappings[0].channels, vec![head]);
        assert_eq!(resolved.mappings[0].parameter, resolved.parameter(Id(22)));
    }

    #[test]
    fn a_parameter_rests_at_its_neutral_keypoint() {
        let resolved = Resolved::of(&subject()).0;
        assert_eq!(resolved.rest_parameters, vec![0.25, -0.5, 0.0, 0.0]);
    }

    #[test]
    fn a_parameter_with_no_neutral_keypoint_rests_inside_its_declared_range() {
        let mut puppet = subject();
        puppet.parameters[0].keypoints.clear();
        puppet.parameters[1].axes[0].range = [2.0, 4.0];
        puppet.parameters[1].keypoints.clear();
        let resolved = Resolved::of(&puppet).0;
        assert_eq!(
            &resolved.rest_parameters[..2],
            &[0.0, 2.0],
            "a parameter with nothing authored as its rest left its own range"
        );
    }

    #[test]
    fn parameters_and_animations_come_back_in_identifier_order() {
        let mut puppet = subject();
        puppet.parameters.reverse();
        let resolved = Resolved::of(&puppet).0;
        assert_eq!(
            resolved
                .parameters_by_identifier()
                .iter()
                .map(|parameter| resolved.parameters[parameter.0].id)
                .collect::<Vec<_>>(),
            vec![Id(20), Id(21), Id(22), Id(23)],
        );
        assert_eq!(
            resolved.animations_by_identifier(),
            vec![AnimationHandle(0)]
        );
    }
}
