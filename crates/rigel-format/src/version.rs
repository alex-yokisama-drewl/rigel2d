//! The format version, which `rigel2d.json` carries on its own.

/// The format name `rigel2d.json` declares beside the version.
///
/// `docs/format.md`: that entry carries *the format name and version, and
/// nothing else*. A reader checks it so that a zip which happens to hold a
/// `rigel2d.json` is refused for what it is rather than part-way through the
/// parse.
pub const FORMAT_NAME: &str = "rigel2d-puppet";

/// The two numbers `rigel2d.json` holds.
///
/// `docs/format.md`, *The version is readable on its own*: a major that differs
/// is refused, a higher minor opens with a warning and stays editable, a lower or
/// equal minor opens normally.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FormatVersion {
    /// A difference here is a declared break in compatibility (`VER-2`).
    pub major: u32,
    /// A higher minor than [`FormatVersion::CURRENT`] licenses unmarked data,
    /// unknown node kinds and unfamiliar enumerated values (`EXT-7`, `EXT-8`,
    /// `VAL-20`).
    pub minor: u32,
}

impl FormatVersion {
    /// The version this build writes, and the one every fixture declares unless
    /// its name says otherwise.
    ///
    /// `docs/format.md` states it, and
    /// `crates/rigel-format/tests/fixtures/catalogue.json` repeats it; the
    /// acceptance suite asserts the two agree, because a corpus authored against
    /// one version and a build writing another would make every version criterion
    /// silently vacuous.
    ///
    /// **The major is 3** for the blend fields, which renamed a track's
    /// `blend_duration` to `blend_out_duration` and added a
    /// `blend_in_duration` beside it. A file at an earlier major is refused by
    /// [`crate::Rejection::IncompatibleVersion`] and never migrated — there is
    /// no code path from any superseded major to this one anywhere in this
    /// crate, and there must not be one (`BRK-2`).
    ///
    /// **The minor is 2** for opacity, blend modes and the mask array — three
    /// additions, one bump, because a version number says what a build must
    /// understand and not how many changes were made to reach it. The mask
    /// array *replaces* the single `mask` field and this is still a minor: the
    /// reader accepts a 3.1 `mask` as a one-entry uninverted array and the
    /// canonical writer emits only `masks`, so no file this build can read
    /// becomes unreadable (`MASK-6`, `docs/format.md`, *Masks*).
    ///
    /// It has never been 0, for the reason it was 1 at both previous majors:
    /// `VER-4` needs a fixture declaring "an earlier version this build
    /// upgrades", and an earlier *minor* only exists if the current one is not
    /// the first. `crates/rigel-fixtures/src/puppet.rs` carries the same note
    /// beside the figure the corpus is built from.
    pub const CURRENT: FormatVersion = FormatVersion { major: 3, minor: 2 };

    /// The majors this build refuses by name, each with the break that
    /// superseded it.
    ///
    /// Nothing in the loader branches on these — a major that differs is
    /// refused, and none of them is special among the majors that differ. They
    /// exist so that a test asserting a superseded shape is refused names its
    /// own break rather than a literal, and so that the next major bump cannot
    /// leave that test asserting about the wrong number.
    ///
    /// **A list, because there is more than one.** It was a single constant
    /// while there had been one break, and the wording that came with it — *the*
    /// superseded major — stopped being true at the second. A fixture belongs
    /// to the break that produced it and not to whichever break was most
    /// recent: `superseded-part-deformer` is a major-1 file forever, whatever
    /// this build's major becomes.
    pub const SUPERSEDED: &'static [Superseded] = &[
        Superseded {
            major: 1,
            because: "the deformation model reshaped the node tree",
        },
        Superseded {
            major: 2,
            because: "a track's blend_duration became blend_out_duration",
        },
    ];
}

/// A major this build refuses, and what broke away from it.
///
/// The reason is carried so that a test, a message or a reader can say which
/// break a refused file belongs to. Nothing reads it to decide anything: the
/// decision is *the major differs*, and that is made without this table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Superseded {
    pub major: u32,
    pub because: &'static str,
}
