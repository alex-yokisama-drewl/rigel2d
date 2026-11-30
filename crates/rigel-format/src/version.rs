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
    /// **The major is 2** for the deformation model, which reshaped the node
    /// tree. A file at major 1 is refused by
    /// [`crate::Rejection::IncompatibleVersion`] and never migrated — there is
    /// no code path from 1.x to 2.x anywhere in this crate, and there must not
    /// be one (`BRK-2`).
    ///
    /// **The minor is 1 rather than 0** for the reason it was 1 at the previous
    /// major: `VER-4` needs a fixture declaring "an earlier version this build
    /// upgrades", and an earlier *minor* only exists if the current one is not
    /// the first. `crates/rigel-fixtures/src/puppet.rs` carries the same note
    /// beside the figure the corpus is built from.
    pub const CURRENT: FormatVersion = FormatVersion { major: 2, minor: 1 };

    /// The major this build refuses by name: the one the deformation model
    /// superseded.
    ///
    /// Nothing in the loader branches on this value — a major that differs is
    /// refused, and `1` is not special among the majors that differ. It exists
    /// so that a test asserting the superseded shape is refused names the
    /// version rather than a literal, and so that the next major bump cannot
    /// leave that test asserting about the wrong number.
    pub const SUPERSEDED_MAJOR: u32 = 1;
}
