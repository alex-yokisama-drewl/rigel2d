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
    fn fmt(&self, _f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        unimplemented!()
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
pub fn predicted_clamps(_puppet: &Puppet) -> Vec<ClampPrediction> {
    unimplemented!()
}
