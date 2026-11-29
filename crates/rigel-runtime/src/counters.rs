//! The one counter this feature owes.
//!
//! `docs/runtime.md`: counters are the requirement, because there is no
//! reference machine for routine testing and wall-clock figures are targets
//! nothing checks day to day. **The counter set and its committed baseline are
//! S6's** (`docs/wip/plan.md`), and this struct is deliberately not that set.
//!
//! Name resolutions are here because they are not a performance measurement:
//! identifiers resolve to handles once, at load and at source connection, and
//! **a non-zero count is a defect rather than a regression**. It is the
//! enforcement of [I3](../../../docs/invariants.md) in the frame loop, which
//! is this feature's to deliver.

/// What the runtime has counted since it was installed.
///
/// A snapshot, taken by [`crate::Runtime::counters`]. S6 adds the rest —
/// draw calls, offscreen passes, allocations, track evaluations — and this
/// struct is non-exhaustive in spirit rather than in attribute: a field added
/// here later is not a breaking change nobody wants.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Counters {
    /// How many times a name has been resolved to a handle.
    ///
    /// Rises when a source connects ([`crate::Runtime::connect_channel`]) and
    /// at install. **Zero across a frame** is the assertion
    /// (`docs/concerns/performance.md`, *The frame loop*): nothing in the pass
    /// resolves by name, so a difference across [`crate::Runtime::advance`] is
    /// an I3 violation.
    pub name_resolutions: u64,
}
