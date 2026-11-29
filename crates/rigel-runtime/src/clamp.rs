//! Clamping: what is reported while performing, and what can be predicted
//! from the file alone.
//!
//! The clamp itself is stage 2's last step and is in [`crate::Pose`]. What is
//! here is the two things a *person* is told about it, which
//! `docs/requirements/puppet.md` separates deliberately: Live reports a clamp
//! as it happens, and Studio predicts what the file alone determines.
//!
//! **How the runtime surfaces a clamp to a streamer mid-stream is `[open]`**,
//! and nothing here assumes an answer. What is settled is that it is never on
//! the render surface ([I2](../../../docs/invariants.md)) and that the report
//! names the parameter by identifier.

use rigel_format::{Id, Puppet};

/// Whether a parameter has started clamping or stopped.
///
/// **Edge-triggered**: these are the two edges and there is no third state
/// meaning *still clamping*. Reporting per frame allocates in the frame loop
/// and floods a log meant to stay bounded (`CLAMP-5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClampState {
    /// This axis began clamping on this frame.
    Started,
    /// This axis stopped clamping on this frame.
    Stopped,
}

/// One edge of one parameter axis clamping.
///
/// Carries the parameter's **identifier and never its name**, because a name
/// is puppet content and a puppet is a stranger's file — `CLAMP-5` renames a
/// parameter to a string shaped like a path and a command and asserts the
/// string reaches nothing this crate emits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClampReport {
    pub parameter: Id,
    /// Which axis of it. A parameter is one- or two-dimensional and each axis
    /// clamps against its own declared range, so a two-dimensional parameter
    /// can be clamping on one axis and free on the other.
    pub axis: usize,
    pub state: ClampState,
}

impl std::fmt::Display for ClampReport {
    /// By identifier. Never the parameter's name (`CLAMP-5`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "parameter {} axis {} {} clamping",
            self.parameter.0,
            self.axis,
            match self.state {
                ClampState::Started => "started",
                ClampState::Stopped => "stopped",
            }
        )
    }
}

/// A parameter whose own data says it can be driven past its range.
///
/// What Studio can say with **no tracking input**: the animation's extent plus
/// the declared range of the parameter's base driver, against the range the
/// parameter declares (`CLAMP-6`). The live case is Live's and is
/// [`ClampReport`].
#[derive(Clone, Debug, PartialEq)]
pub struct ClampPrediction {
    pub parameter: Id,
    /// The reachable extent, per axis, as the file determines it — the
    /// smallest and largest value the sum could take. In the stored precision,
    /// `f64`, because this is a statement about the file rather than about an
    /// evaluated frame.
    pub reach: Vec<[f64; 2]>,
}

/// Every parameter a puppet's own data can drive past its declared range.
///
/// **A pure function of the file** (`CLAMP-6`): the same puppet gives the same
/// answer, it reads no input and no clock, and it is deliberately not a method
/// on [`crate::Runtime`] — Studio asks it of a file it has loaded, with
/// nothing installed and nothing playing.
///
/// Empty for a puppet whose contributions cannot reach an edge, which is what
/// `rigged` is and what makes the criterion's other half worth asserting.
///
/// # What the file alone determines
///
/// Per axis, the smallest and largest the sum stage 2 takes could reach:
///
/// - the **base driver**'s own extent — that axis's response curve's stored
///   output range for a channel mapping, the parameter's declared range for a
///   physics output, which is what the simulation's own clamp bounds it to,
///   and the neutral keypoint for a parameter with neither. **Per axis for
///   both**, since a physics node names a source and a gain per axis exactly
///   as a mapping carries a channel and a curve per axis (`one-entry-per-axis`,
///   `docs/format.md`); reading only the first would predict against the
///   neutral coordinate on every axis after it;
/// - plus, for **every track on that parameter in every animation**, the
///   extent of its keyframe values less the neutral keypoint, because that is
///   a track's contribution.
///
/// Every animation counts, not only a playing one: which animations play is
/// exactly the live knowledge the prediction is defined to do without.
pub fn predicted_clamps(puppet: &Puppet) -> Vec<ClampPrediction> {
    let mut predicted = Vec::new();
    for parameter in &puppet.parameters {
        let axes = parameter.axes.len();
        let neutral = parameter.keypoints.iter().find(|keypoint| keypoint.neutral);
        let at = |axis: usize| {
            neutral
                .and_then(|keypoint| keypoint.position.get(axis).copied())
                .unwrap_or(0.0)
        };

        let mut reach: Vec<[f64; 2]> = (0..axes).map(|axis| [at(axis), at(axis)]).collect();
        if let Some(mapping) = puppet
            .channel_mappings
            .iter()
            .find(|mapping| mapping.parameter == parameter.id)
        {
            // Per axis, because a mapping carries a curve per axis: the extent
            // of axis one's curve says nothing about axis two's, and reading
            // only the first would predict against the neutral coordinate on
            // every axis after it.
            for (axis, span) in reach.iter_mut().enumerate() {
                let Some(curve) = mapping.response_curve.get(axis) else {
                    continue;
                };
                if let Some(found) = extent(curve.points.iter().map(|point| point[1])) {
                    *span = found;
                }
            }
        } else if drives(puppet, parameter.id) {
            // The simulation clamps its output to the axis's own declared
            // range, so that range *is* the reach — on every axis the node
            // drives, which is all of them.
            for (axis, span) in reach.iter_mut().enumerate() {
                let [low, high] = parameter.axes[axis].range;
                *span = [low.min(high), low.max(high)];
            }
        }

        for animation in &puppet.animations {
            for track in &animation.tracks {
                if track.parameter != parameter.id {
                    continue;
                }
                for (axis, span) in reach.iter_mut().enumerate() {
                    let Some([low, high]) = extent(
                        track
                            .keyframes
                            .iter()
                            .filter_map(|keyframe| keyframe.value.get(axis).copied()),
                    ) else {
                        continue;
                    };
                    span[0] += low - at(axis);
                    span[1] += high - at(axis);
                }
            }
        }

        let beyond = reach.iter().enumerate().any(|(axis, [low, high])| {
            let [declared_low, declared_high] = parameter.axes[axis].range;
            *low < declared_low.min(declared_high) || *high > declared_low.max(declared_high)
        });
        if beyond {
            predicted.push(ClampPrediction {
                parameter: parameter.id,
                reach,
            });
        }
    }
    predicted
}

/// Whether a physics node drives this parameter, which is the other base
/// driver the format defines.
fn drives(puppet: &Puppet, parameter: Id) -> bool {
    puppet.nodes.iter().any(|node| match &node.body {
        rigel_format::NodeBody::Physics(physics) => physics.output == parameter,
        _ => false,
    })
}

/// The smallest and largest of a sequence, or `None` when it is empty.
fn extent(values: impl Iterator<Item = f64>) -> Option<[f64; 2]> {
    values.fold(None, |found, value| match found {
        None => Some([value, value]),
        Some([low, high]) => Some([low.min(value), high.max(value)]),
    })
}
