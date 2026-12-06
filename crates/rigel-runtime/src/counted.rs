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
        /// In the table's order: the stream-pass-and-loader row, then the backend's,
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
    /// **The table used to put this in the backend's row**, and it was moved
    /// on 2026-12-06 because a save needs no backend: it is `rigel_format`'s
    /// and nothing graphical is on its path. `CNT-1` had always named the
    /// backend's exceptions as *GPU resource creations* and *bytes uploaded*,
    /// so the criterion and the table disagreed and the criterion was right.
    /// Transcribing the table into this type is what surfaced it.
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
    /// The stream, the evaluation pass and the loader — three sources, one
    /// row, because the table groups by *what has to be present* and for all
    /// of them that is nothing. The row was headed *the command stream* until
    /// 2026-12-06: the stream carries placed geometry and says nothing about
    /// how many points a deformer moved to place it, so *name resolutions*,
    /// *vertices deformed* and *binding evaluations* come from the pass, and
    /// the load and save quantities from the loader.
    TheStreamThePassAndTheLoader,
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

/// One row of `docs/requirements/platform.md`'s *The reference puppet and the
/// stress puppet*: a dimension of the workload, declared in both columns.
///
/// **The figures are not here and must not be.** That table is already
/// transcribed once, as `rigel_workload::Dimensions::reference` and
/// `::stress`, and a second transcription is two things to keep in step. What
/// this enum carries is the **name of the row**; what reads a figure out of a
/// declaration is one exhaustive `match` in the suite that needs it, which is
/// also the only place that may depend on the generator.
///
/// Only the rows something is driven by or held independent of are here. A row
/// arrives when a counted quantity names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dimension {
    /// *Parts* — drawn parts, the comparable figure across formats.
    Parts,
    /// *Parameters*.
    Parameters,
    /// *Vertices*, over the whole puppet.
    Vertices,
    /// *Bindings*.
    Bindings,
    /// *Masked composites* — the share of the mask references whose target is
    /// a composite, and the row that decides how many composites install
    /// cannot flatten.
    MaskedComposites,
    /// *Source artwork*, in authored pixels: the area the parts are drawn
    /// over.
    SourceArtwork,
    /// *Deformer nesting depth* — deformers on the longest root-to-node path,
    /// which is what `CNT-3` calls *tree depth*.
    DeformerNesting,
    /// How many distinct textures.
    ///
    /// **`platform.md`'s dimension table carries no row for this**, although
    /// `CNT-3` names *texture count* as a dimension and the generator declares
    /// one. The table's nearest row is *Source artwork*, which is pixels and
    /// not a count, and the two move independently — the same artwork split
    /// over twice as many textures is a different workload. Named here as the
    /// declaration's own figure, with the gap recorded rather than papered
    /// over.
    Textures,
}

impl Dimension {
    /// What the table calls this row, for a message that names it.
    pub fn row(self) -> &'static str {
        match self {
            Dimension::Parts => "Parts",
            Dimension::Parameters => "Parameters",
            Dimension::Vertices => "Vertices",
            Dimension::Bindings => "Bindings",
            Dimension::MaskedComposites => "Masked composites",
            Dimension::SourceArtwork => "Source artwork",
            Dimension::DeformerNesting => "Deformer nesting depth",
            Dimension::Textures => "textures (no row of the table)",
        }
    }
}

/// The second half of `CNT-3`'s pair: a row the counter must **not** move
/// with.
///
/// Two shapes, because one of them cannot be shown by raising a row of a
/// generated workload and saying nothing would leave that looking covered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Independence {
    /// Raise this row and the counter does not move at all.
    Unchanged(Dimension),
    /// Raise this row and the counter does move — for a reason about the
    /// **workload** rather than about the counter — so what is asserted is the
    /// claim `CNT-3` is actually about: the counter does not *scale* with the
    /// row, and a build wired to it would.
    ///
    /// `because` carries why the stronger claim is unreachable, at the variant
    /// where a reader meets it.
    DoesNotScaleWith {
        row: Dimension,
        because: &'static str,
    },
}

impl Independence {
    /// The row either way.
    pub fn row(self) -> Dimension {
        match self {
            Independence::Unchanged(row) | Independence::DoesNotScaleWith { row, .. } => row,
        }
    }
}

/// What drives a counter when no row of the dimension table does: a property
/// of the **stream's order**, or of something changing outside the puppet.
///
/// `CNT-3` names a pair for each of these in the same breath as the rows, and
/// neither half of either pair is a dimension with a reference and a stress
/// figure — which is why `CNT-8` can form no ratio for them and says so rather
/// than inventing one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Arrangement {
    /// *Transitions between consecutive draws*, against *the number of draws*.
    ///
    /// A run of draws sharing a pipeline and a texture costs nothing however
    /// long it is, and interleaving two textures costs one per draw. So the
    /// quantity follows the **order** two adjacent draws happen to be in, and
    /// two puppets agreeing on every row of the dimension table can disagree
    /// on it. That is the same property for which the owner settled on
    /// 2026-12-06 that this quantity gets no committed ceiling.
    TransitionsNotTheNumberOfDraws,
    /// *Texture content changing*, against *frame number*.
    ///
    /// Bytes reach the device when a payload does, which is the load, and a
    /// frame that changes no content uploads nothing however many frames have
    /// gone before. Nothing in the dimension table declares how often content
    /// changes, because the table describes a puppet rather than a stream.
    ContentChangingNotFrameNumber,
}

impl Arrangement {
    /// What the counter moves with, in `CNT-3`'s own words.
    pub fn grows_with(self) -> &'static str {
        match self {
            Arrangement::TransitionsNotTheNumberOfDraws => "transitions between consecutive draws",
            Arrangement::ContentChangingNotFrameNumber => "texture content changing",
        }
    }

    /// What it must not move with, in `CNT-3`'s own words.
    pub fn independent_of(self) -> &'static str {
        match self {
            Arrangement::TransitionsNotTheNumberOfDraws => "the number of draws",
            Arrangement::ContentChangingNotFrameNumber => "frame number",
        }
    }
}

/// What a counted quantity grows with — `CNT-3`'s pair, and the dimension
/// `CNT-8` takes a growth ratio from.
///
/// **One answer per quantity, as an exhaustive `match`**, for the reason
/// [`Counted::read`] is one: a quantity added to the counted set with no
/// driver does not compile, so the mapping cannot fall behind the set the way
/// the set fell behind the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Driver {
    /// Per frame, growing with one row of the dimension table and not with
    /// another. The only shape `CNT-8` can take a ratio from.
    Grows {
        with: Dimension,
        independent_of: Independence,
    },
    /// Per frame, and what drives it is not a row of the table.
    Arranged(Arrangement),
    /// Per frame, and its correct value on every frame is **zero**, so nothing
    /// drives it and nothing can: zero times any growth is zero.
    ///
    /// `asserted_by` names the criterion that asserts the zero. It is a link
    /// rather than a note, for the reason
    /// [`Reading::NoOperationYet::recorded_as`] is one — a quantity excused
    /// from a growth claim with nothing anywhere asserting the excuse is a gap
    /// wearing an answer's clothes.
    ZeroOnEveryFrame { asserted_by: &'static str },
    /// Counted per operation, so a per-frame growth ratio is not a claim about
    /// it at all. `CNT-6` is the row that is.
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
            | Counted::BytesRead
            | Counted::BytesWrittenPerSave => Group::TheStreamThePassAndTheLoader,
            Counted::ResourceCreations | Counted::BytesUploaded => Group::TheBackend,
            Counted::HeapAllocations
            | Counted::BytesRetainedPerUndoStep
            | Counted::PeakBytesDuringImport => Group::TheTestBinarysGlobalAllocator,
        }
    }

    /// The condition `CNT-1` asserts this quantity under.
    ///
    /// Taken from the criterion. The table and the criterion disagreed on
    /// [`Counted::BytesWrittenPerSave`] until the table was corrected on
    /// 2026-12-06; they now agree everywhere.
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

    /// What this quantity grows with, and what it must not grow with.
    ///
    /// **This is the second gate**, and it is the same mechanism as
    /// [`Counted::read`]: the `match` is exhaustive and has no wildcard arm,
    /// so a quantity added to the counted set does not compile until somebody
    /// has said what drives it. `CNT-3` and `CNT-8` are both driven by this
    /// one mapping — they ask the same question of the same table and building
    /// it twice is the defect with extra steps.
    ///
    /// The pairs come from `CNT-3`, which states one per quantity in its own
    /// words. Where its wording names something that is not a row of the
    /// dimension table, that is said rather than translated into a row that
    /// would then carry a ratio nobody derived.
    pub fn driver(self) -> Driver {
        match self {
            // `CNT-3`: drawn parts against parameter count. A composition back
            // is a draw too, so this also rises with the composites the puppet
            // keeps open — the *Parts* row is what it follows, and the
            // offscreen row is the other end of the same sentence.
            Counted::DrawCalls => Driver::Grows {
                with: Dimension::Parts,
                independent_of: Independence::Unchanged(Dimension::Parameters),
            },
            // `CNT-3`: transitions between consecutive draws against the
            // number of draws. Neither half is a row of the dimension table.
            Counted::StateChanges => Driver::Arranged(Arrangement::TransitionsNotTheNumberOfDraws),
            // `CNT-3`: composites and masks used against part count. The row
            // that decides how many composites install cannot flatten is
            // *Masked composites* — a mask is one of the three things that
            // keeps a composite open, and `platform.md` derives the offscreen
            // figure from it and from the few composites a blend mode or an
            // opacity keeps open beside it. The *Masks and composites* row is
            // the wider one and is not what the quantity follows: the share of
            // composites that stay open is what moves it.
            Counted::OffscreenPasses => Driver::Grows {
                with: Dimension::MaskedComposites,
                independent_of: Independence::Unchanged(Dimension::Parts),
            },
            // `CNT-3`: drawn area against vertex count. Drawn area is the
            // artwork the parts are drawn over, which is the *Source artwork*
            // row.
            Counted::EstimatedShadedPixels => Driver::Grows {
                with: Dimension::SourceArtwork,
                independent_of: Independence::DoesNotScaleWith {
                    row: Dimension::Vertices,
                    because: "a generated mesh is a disc whose outer ring is a polygon inscribed \
                              in its texture's rectangle, so a finer one covers more of that \
                              rectangle and the drawn area genuinely rises. The counter cannot \
                              be held still while vertices are added, and a build summing \
                              vertices would rise with them one for one",
                },
            },
            // `CNT-3`: vertices beneath deformers against texture count.
            Counted::VerticesDeformed => Driver::Grows {
                with: Dimension::Vertices,
                independent_of: Independence::Unchanged(Dimension::Textures),
            },
            // `CNT-3`: bindings read against tree depth.
            Counted::BindingEvaluations => Driver::Grows {
                with: Dimension::Bindings,
                independent_of: Independence::Unchanged(Dimension::DeformerNesting),
            },
            Counted::NameResolutions => Driver::ZeroOnEveryFrame {
                asserted_by: "CNT-4",
            },
            // Zero from the first presented frame onward is [I5], and the
            // whole of what a frame is entitled to: everything a puppet can
            // reach is created during load.
            Counted::ResourceCreations => Driver::ZeroOnEveryFrame {
                asserted_by: "WARM-1",
            },
            // `CNT-3`: texture content changing against frame number. Neither
            // half is a row of the dimension table.
            Counted::BytesUploaded => Driver::Arranged(Arrangement::ContentChangingNotFrameNumber),
            Counted::HeapAllocations => Driver::ZeroOnEveryFrame {
                asserted_by: "CNT-5",
            },
            Counted::PuppetLoadSteps
            | Counted::BytesRead
            | Counted::BytesWrittenPerSave
            | Counted::BytesRetainedPerUndoStep
            | Counted::PeakBytesDuringImport => Driver::PerOperation,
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

    /// A quantity counted per operation is driven as one, and a quantity
    /// counted per frame is not.
    ///
    /// The two columns are answered by two hand-written matches, so what this
    /// holds is that they were answered the same way. A per-frame quantity
    /// answered [`Driver::PerOperation`] would be silently skipped by `CNT-8`,
    /// which is the growth claim going quiet rather than failing.
    #[test]
    fn the_cadence_and_the_driver_agree_on_which_quantities_are_per_frame() {
        for quantity in Counted::ALL {
            let per_operation = matches!(quantity.driver(), Driver::PerOperation);
            assert_eq!(
                per_operation,
                quantity.cadence() == Cadence::PerOperation,
                "{} is counted {:?} and driven as {:?}",
                quantity.name(),
                quantity.cadence(),
                quantity.driver()
            );
        }
    }

    /// A quantity whose correct reading is zero is driven as one.
    ///
    /// The converse does not hold and must not: *GPU resource creations* is
    /// zero on a **frame** and rises during load, so it reads as counted and
    /// is driven as a zero.
    #[test]
    fn a_quantity_that_must_be_zero_has_no_driving_dimension() {
        let readings = Readings::default();
        for quantity in Counted::ALL {
            if !matches!(quantity.read(&readings), Reading::MustBeZero(_)) {
                continue;
            }
            assert!(
                matches!(quantity.driver(), Driver::ZeroOnEveryFrame { .. }),
                "{} must be zero and is driven by {:?}: a zero cannot grow, and a dimension \
                 against it would be a ratio nobody can fail",
                quantity.name(),
                quantity.driver()
            );
        }
    }

    /// Every quantity excused from a growth claim names what covers it
    /// instead, and names it as something a reader can go and find.
    #[test]
    fn an_excused_quantity_names_a_criterion() {
        for quantity in Counted::ALL {
            let Driver::ZeroOnEveryFrame { asserted_by } = quantity.driver() else {
                continue;
            };
            assert!(
                !asserted_by.is_empty(),
                "{} is excused from growth by nothing at all",
                quantity.name()
            );
        }
    }

    /// Nothing is held independent of the row it grows with.
    ///
    /// The pair would then be unfalsifiable in both halves at once, and the
    /// typo that produces it — two arms of one `match` reaching for the same
    /// variant — is the easiest one to make here.
    #[test]
    fn a_quantity_does_not_grow_with_the_row_it_is_independent_of() {
        for quantity in Counted::ALL {
            let Driver::Grows {
                with,
                independent_of,
            } = quantity.driver()
            else {
                continue;
            };
            assert_ne!(
                with,
                independent_of.row(),
                "{} grows with {} and is independent of it",
                quantity.name(),
                with.row()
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
