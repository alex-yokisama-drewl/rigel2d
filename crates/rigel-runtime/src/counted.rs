//! The counted set, transcribed from the table that specifies it.
//!
//! `docs/requirements/platform.md`, *How this is verified*, names every
//! quantity this project counts, grouped by what has to be present to count
//! it. [`Counted`] is that table and nothing else: one variant per quantity,
//! in the table's own order, with each of the table's columns read back by a
//! method.
//!
//! # Why this is a type and not a list in a test
//!
//! `CNT-1` requires every counted quantity to be reported, **enumerated from
//! that table rather than from a list kept in the test, so that a quantity
//! added there and not to the code fails**. Its test was a hand-written run of
//! assertions over four draw-side quantities, and the table grew five the code
//! never gained — *vertices deformed*, *binding evaluations*, *puppet load
//! steps*, *bytes read* and *bytes written per save* — with nothing anywhere
//! saying so. That is the defect this module exists to close.
//!
//! The mechanism is the rung `docs/testing.md` ranks above a test: **adding a
//! variant here does not compile until a counter is behind it**, because
//! [`Counted::read`] is one exhaustive `match` with no wildcard arm and the
//! only way to answer for a new variant is to name a counter it comes from.
//! Transcribing a row of the table is therefore the whole of what an author
//! has to remember, and the compiler asks the rest.
//!
//! What this cannot do is notice a row nobody transcribed. Nothing in a
//! repository can read a sentence added to a requirements table; what it can
//! do is make the transcription cheap and the omission afterwards impossible,
//! which is where the failure actually was.
//!
//! # A quantity with no operation to measure is in the table and says so
//!
//! Two of the table's per-operation quantities have nothing to measure yet:
//! Studio has neither undo nor an importer. They are variants like any other
//! and read as [`Reading::NoOperationYet`], naming the row in
//! `docs/requirements/platform-acceptance.md`'s *Criteria not written* that
//! records them. **Leaving them out would be the same defect one level down** —
//! an enumeration that is the table minus the inconvenient rows is a list
//! again.

use rigel_format::{LoadCounters, SaveCounters};

use crate::Counters;
use crate::render::{DeviceCounters, FrameCounters};

/// Declares the counted set once: the enum, the list of every variant, and
/// the name the table gives each.
///
/// **A variant cannot exist outside [`Counted::ALL`]**, which is the half a
/// hand-written list gets wrong — one quantity transcribed into the type and
/// forgotten in the list is a quantity no enumerated test walks, which is the
/// original defect one level down. Everything else about a quantity is a
/// hand-written exhaustive `match`, so each of them has to be answered for
/// when a variant arrives.
macro_rules! counted {
    ( $( $(#[$about:meta])* $variant:ident = $name:literal ; )* ) => {
        /// One counted quantity, as `platform.md`'s *How this is verified*
        /// names it.
        ///
        /// In the table's order: the command-stream row, then the backend's,
        /// then the test binary's global allocator's, and within each row the
        /// per-frame column before the per-operation one.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Counted {
            $( $(#[$about])* $variant, )*
        }

        impl Counted {
            /// Every counted quantity, in the table's order.
            ///
            /// Generated beside the enum, so there is no way to add one and
            /// leave it out of here.
            pub const ALL: &'static [Counted] = &[ $( Counted::$variant, )* ];

            /// What the table calls this quantity, for a failure message that
            /// names the row rather than a variant.
            pub fn name(self) -> &'static str {
                match self { $( Counted::$variant => $name, )* }
            }
        }
    };
}

counted! {
    DrawCalls = "draw calls";
    StateChanges = "state changes";
    OffscreenPasses = "offscreen passes";
    EstimatedShadedPixels = "estimated shaded pixels";
    VerticesDeformed = "vertices deformed";
    BindingEvaluations = "binding evaluations";
    /// **Must be zero** across a frame. `CNT-4` asserts the zero; what this
    /// enumeration asserts is that the quantity is reported at all.
    NameResolutions = "name resolutions";
    PuppetLoadSteps = "puppet load steps";
    BytesRead = "bytes read";
    ResourceCreations = "GPU resource creations";
    BytesUploaded = "bytes uploaded";
    /// **The table puts this in the backend's row and `CNT-1` does not.** A
    /// save needs no backend — it is `rigel_format`'s, and nothing graphical is
    /// in its path — and `CNT-1` names the backend's exceptions as *GPU
    /// resource creations*, *bytes uploaded* and *heap allocations*, which
    /// leaves this one with the quantities counted from nothing. The two are
    /// transcribed as written, so [`Counted::group`] says the backend's row
    /// and [`Counted::condition`] says no backend at all, and the
    /// disagreement is visible rather than settled by whoever transcribed it.
    /// See `docs/wip/s6-counter-gate.md`, *Contradicts docs*.
    BytesWrittenPerSave = "bytes written per save";
    HeapAllocations = "heap allocations";
    /// No operation to measure: Studio has no undo.
    BytesRetainedPerUndoStep = "bytes retained per undo step";
    /// No operation to measure: Studio has no importer.
    PeakBytesDuringImport = "peak bytes during import";
}

/// A row of the table: **what a quantity is counted from**.
///
/// The table's first column. Descriptive — what decides where a quantity can
/// be asserted is [`Condition`], which is its second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// The command stream, which for *name resolutions*, *vertices deformed*
    /// and *binding evaluations* means the pass that produced it: the stream
    /// carries placed geometry and says nothing about how many points a
    /// deformer moved to place it. The table's row is *grouped by what has to
    /// be present*, and for all of them that is nothing.
    TheCommandStream,
    TheBackend,
    TheTestBinarysGlobalAllocator,
}

/// What has to be present for a quantity to be counted — the table's second
/// column, and the condition `CNT-1` asserts each quantity under.
///
/// The two conditions are **not the same claim**, which is the distinction
/// `CNT-1` is built on: *no real GPU* is what hosted CI runs under, and *no
/// backend in the process at all* is the stronger one the stream-derived
/// quantities meet because counting them is reading what is already there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Condition {
    /// Nothing: no backend, no device.
    NoBackendAtAll,
    /// A backend in the process, and **never a real GPU** — the noop device
    /// closes this.
    ABackendButNeverARealDevice,
    /// A binary that registers a `#[global_allocator]`. **The runtime must not
    /// know one exists**, so a row demanding the runtime report this would be
    /// demanding a defect.
    TheTestBinarysGlobalAllocator,
}

/// How often a quantity is counted — the table's last two columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cadence {
    PerFrame,
    PerOperation,
}

/// What one quantity reads, under the condition it is read under.
///
/// Produced by [`Counted::read`], whose `match` is the thing that makes a
/// counter compulsory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reading {
    /// The figure, from the counter behind the quantity.
    Counted(u64),
    /// The figure, and **zero is its correct value here**: a non-zero count is
    /// a defect rather than a regression. What proves such a counter is wired
    /// at all is a second reading, named by the criterion that asserts it
    /// rather than by this enumeration.
    MustBeZero(u64),
    /// Nothing performs the operation this quantity is about, so there is no
    /// figure and there is no counter.
    ///
    /// `recorded_as` is the phrase under which
    /// `docs/requirements/platform-acceptance.md`'s *Criteria not written*
    /// carries it. It is a link rather than a note: a quantity read this way
    /// with nothing recorded under that phrase leaves the table looking
    /// finished, which is the thing that row exists to prevent.
    NoOperationYet { recorded_as: &'static str },
}

/// Everything a reader can hold at once, for one frame and one operation.
///
/// Per-frame fields are **already per frame**: a difference across
/// [`Runtime::advance`](crate::Runtime::advance) for the cumulative ones, and a
/// frame's own stream for [`FrameCounters`]. Taking the difference is the
/// caller's, because only the caller knows which window it meant.
#[derive(Clone, Copy, Debug, Default)]
pub struct Readings {
    /// One frame's stream, read with no device present.
    pub frame: FrameCounters,
    /// What one [`Runtime::advance`](crate::Runtime::advance) added to the
    /// runtime's cumulative counters.
    pub advance: Counters,
    /// What a backend did over the same window.
    pub device: DeviceCounters,
    /// One load of a puppet file.
    pub load: LoadCounters,
    /// One save of a puppet file.
    pub save: SaveCounters,
    /// What the **test binary's** global allocator measured over the frame.
    /// `rigel-runtime` cannot produce this and must not: a library that
    /// depended on a `#[global_allocator]` would impose one on both
    /// applications.
    pub heap_allocations: u64,
}

impl Counted {
    /// The table's first column: what this quantity is counted from.
    pub fn group(self) -> Group {
        match self {
            Counted::DrawCalls
            | Counted::StateChanges
            | Counted::OffscreenPasses
            | Counted::EstimatedShadedPixels
            | Counted::VerticesDeformed
            | Counted::BindingEvaluations
            | Counted::NameResolutions
            | Counted::PuppetLoadSteps
            | Counted::BytesRead => Group::TheCommandStream,
            Counted::ResourceCreations | Counted::BytesUploaded | Counted::BytesWrittenPerSave => {
                Group::TheBackend
            }
            Counted::HeapAllocations
            | Counted::BytesRetainedPerUndoStep
            | Counted::PeakBytesDuringImport => Group::TheTestBinarysGlobalAllocator,
        }
    }

    /// The condition `CNT-1` asserts this quantity under.
    ///
    /// Taken from the criterion rather than from the table's row, which is the
    /// one place the two disagree — see [`Counted::BytesWrittenPerSave`].
    pub fn condition(self) -> Condition {
        match self {
            Counted::ResourceCreations | Counted::BytesUploaded => {
                Condition::ABackendButNeverARealDevice
            }
            Counted::HeapAllocations
            | Counted::BytesRetainedPerUndoStep
            | Counted::PeakBytesDuringImport => Condition::TheTestBinarysGlobalAllocator,
            Counted::DrawCalls
            | Counted::StateChanges
            | Counted::OffscreenPasses
            | Counted::EstimatedShadedPixels
            | Counted::VerticesDeformed
            | Counted::BindingEvaluations
            | Counted::NameResolutions
            | Counted::PuppetLoadSteps
            | Counted::BytesRead
            | Counted::BytesWrittenPerSave => Condition::NoBackendAtAll,
        }
    }

    /// Whether this quantity is counted per frame or per operation.
    ///
    /// The table's last two columns. `CNT-6` is the per-operation half, and a
    /// load's steps and bytes read must land against **that load and against
    /// no frame**.
    pub fn cadence(self) -> Cadence {
        match self {
            Counted::DrawCalls
            | Counted::StateChanges
            | Counted::OffscreenPasses
            | Counted::EstimatedShadedPixels
            | Counted::VerticesDeformed
            | Counted::BindingEvaluations
            | Counted::NameResolutions
            | Counted::ResourceCreations
            | Counted::BytesUploaded
            | Counted::HeapAllocations => Cadence::PerFrame,
            Counted::PuppetLoadSteps
            | Counted::BytesRead
            | Counted::BytesWrittenPerSave
            | Counted::BytesRetainedPerUndoStep
            | Counted::PeakBytesDuringImport => Cadence::PerOperation,
        }
    }

    /// This quantity's figure, out of the counters that carry it.
    ///
    /// **This is the gate.** The `match` is exhaustive and has no wildcard
    /// arm, so a variant added here — which is how a row added to
    /// `platform.md`'s table arrives — does not compile until there is a
    /// counter to read it from. A quantity named in the table with no counter
    /// behind it therefore fails at the build, before any test runs.
    ///
    /// The only answer that needs no counter is
    /// [`Reading::NoOperationYet`], which names the row recording the gap and
    /// which `CNT-1`'s test holds against that document.
    pub fn read(self, from: &Readings) -> Reading {
        match self {
            Counted::DrawCalls => Reading::Counted(from.frame.draw_calls),
            Counted::StateChanges => Reading::Counted(from.frame.state_changes),
            Counted::OffscreenPasses => Reading::Counted(from.frame.offscreen_passes),
            Counted::EstimatedShadedPixels => Reading::Counted(from.frame.estimated_shaded_pixels),
            Counted::VerticesDeformed => Reading::Counted(from.advance.vertices_deformed),
            Counted::BindingEvaluations => Reading::Counted(from.advance.binding_evaluations),
            // Zero across a frame is the whole of what this quantity says, and
            // `CNT-4` is where the zero is asserted over a window containing
            // every moment a name could be resolved.
            Counted::NameResolutions => Reading::MustBeZero(from.advance.name_resolutions),
            Counted::PuppetLoadSteps => Reading::Counted(from.load.load_steps),
            Counted::BytesRead => Reading::Counted(from.load.bytes_read),
            Counted::ResourceCreations => Reading::Counted(from.device.resource_creations),
            Counted::BytesUploaded => Reading::Counted(from.device.bytes_uploaded),
            Counted::BytesWrittenPerSave => Reading::Counted(from.save.bytes_written),
            // Zero in the frame loop is `CNT-5`, and the counter that produces
            // it is the test binary's own allocator — which carries a
            // self-test, because a peak of zero passes every bound vacuously
            // when nobody registered one.
            Counted::HeapAllocations => Reading::MustBeZero(from.heap_allocations),
            Counted::BytesRetainedPerUndoStep => Reading::NoOperationYet {
                recorded_as: "Bytes retained per undo step",
            },
            Counted::PeakBytesDuringImport => Reading::NoOperationYet {
                recorded_as: "Peak bytes during an import",
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The generated list and the generated names agree with each other.
    ///
    /// `ALL` cannot be short — the macro writes it from the same variants it
    /// writes the enum from — so what is left to check is that no two rows
    /// were transcribed under one name, which would hide one quantity behind
    /// another in every message an enumerated test prints.
    #[test]
    fn no_two_quantities_share_a_name() {
        let mut names: Vec<&str> = Counted::ALL.iter().map(|q| q.name()).collect();
        let total = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), total, "two quantities are named the same");
        assert!(
            names.iter().all(|name| !name.is_empty()),
            "every quantity names the table's row"
        );
    }

    /// Every condition has quantities under it, so a test written per
    /// condition cannot leave a group unasserted by filtering to nothing.
    #[test]
    fn every_condition_carries_at_least_one_quantity() {
        for condition in [
            Condition::NoBackendAtAll,
            Condition::ABackendButNeverARealDevice,
            Condition::TheTestBinarysGlobalAllocator,
        ] {
            assert!(
                Counted::ALL.iter().any(|q| q.condition() == condition),
                "{condition:?} has no quantity under it"
            );
        }
    }

    /// The two quantities with nothing to measure are the only ones that read
    /// as absent.
    #[test]
    fn only_the_unmeasurable_quantities_have_no_counter() {
        let readings = Readings::default();
        let absent: Vec<&str> = Counted::ALL
            .iter()
            .filter(|q| matches!(q.read(&readings), Reading::NoOperationYet { .. }))
            .map(|q| q.name())
            .collect();
        assert_eq!(
            absent,
            vec!["bytes retained per undo step", "peak bytes during import"],
            "a quantity reading as absent is one with no counter behind it"
        );
    }
}
