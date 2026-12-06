//! The per-operation counted quantities a load and a save report.
//!
//! `docs/requirements/platform.md`, *How this is verified*, names three
//! per-operation quantities this crate can produce — **puppet load steps**,
//! **bytes read** and **bytes written per save** — and this crate had no
//! counter of any kind until S6 task 4. `docs/runtime.md`'s definition table
//! owns what each counts; the comments here defer to it rather than stating a
//! second test, which is the duplication S5 gave that table a single owner to
//! prevent.
//!
//! # Per operation, and attributed to one
//!
//! Each of these is carried back by the call that did the work —
//! [`Loaded`](crate::Loaded) and [`SaveOutcome`](crate::SaveOutcome) — rather
//! than accumulated anywhere. There is nothing to reset, nothing to read at the
//! wrong moment, and no route by which a load's work can land in a frame's
//! counters, which is the build `CNT-6` names as wrong.
//!
//! # No counting mode
//!
//! `CNT-2`: there is deliberately nothing to turn on. A load reads the bytes it
//! reads and constructs the entities it constructs whether or not anybody asks
//! afterwards how many, so counting cannot perturb what it counts.

/// What one load of a puppet file cost.
///
/// Returned by [`load`](crate::load) on the load it describes. A refused load
/// returns a [`Rejection`](crate::Rejection) and no counters: the quantities
/// are *per operation*, and an operation that did not happen has none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct LoadCounters {
    /// Units of work on the path from file to puppet.
    ///
    /// **`docs/runtime.md`'s definition table owns what this counts**: an
    /// archive entry read, a payload decoded, or an entity constructed — a
    /// node, texture, parameter, binding, animation, track or mask — and
    /// **install derivations are not load steps**, install being bounded
    /// separately by [`Basis::Work`](crate::Basis). The list there is
    /// exhaustive, and work added to the load path without a line in it is the
    /// defect the definition exists to make visible.
    pub load_steps: u64,
    /// Bytes this load took off disk.
    ///
    /// Observed rather than tallied: the container wraps the file it opens in a
    /// reader that counts what it hands over, so the figure is what the file
    /// actually gave up — the central directory and the local headers included
    /// — rather than a sum somebody remembered to keep. `docs/runtime.md`
    /// carries the definition.
    pub bytes_read: u64,
}

/// What one save of a puppet file cost.
///
/// Returned by [`save`](crate::save) on the save it describes. A refused save
/// returns a [`SaveError`](crate::SaveError) and no counters, and under
/// [I7](../../../docs/invariants.md) it has also written nothing that outlives
/// it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SaveCounters {
    /// Bytes this save put on disk, the version-upgrade backup included.
    ///
    /// `docs/runtime.md` carries the definition and the reason the backup is
    /// in it: a save that writes one has written those bytes, and a figure
    /// leaving them out would report an upgrade as costing what an ordinary
    /// save costs.
    pub bytes_written: u64,
}
