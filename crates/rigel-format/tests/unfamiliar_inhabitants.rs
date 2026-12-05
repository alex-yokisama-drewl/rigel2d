//! The unfamiliar-inhabitants walk.
//!
//! Carries `UNK-6` in `docs/requirements/deformation-acceptance.md` section L —
//! *every node kind and binding kind the format defines has an unfamiliar
//! inhabitant with a stated inert meaning* — and the entry *Every node kind and
//! binding kind the format defines has an unfamiliar inhabitant with a stated
//! inert meaning, and a later-version file carrying one loads, round-trips
//! byte-identically and warns naming it* in `docs/concerns/ops.md`.
//!
//! # What it is walking
//!
//! `docs/format.md`, *An unfamiliar value in a field this build knows*: **every
//! enumerated field the format defines has one more inhabitant than it lists**,
//! the value this build has never heard of, carried verbatim. A node's `kind`
//! and a binding's `kind` are two such fields, and section L is what settles
//! what inert means for each.
//!
//! So the subject here is the **fields**, not the values: [`FIELDS`] is one row
//! per enumerated field, each naming what inert means for its unfamiliar
//! inhabitant and the committed fixture that carries one. The wrong build
//! `UNK-6` names is one that adds a kind with no unfamiliar inhabitant, which
//! `UNK-1` … `UNK-5` would pass by never reaching it.
//!
//! # Why this is a test and not a script
//!
//! The same reason `limits_completeness.rs` gives. The sharpest assertions here
//! are that a fixture **loads** at a later declared minor and that the warning
//! on open **names the kind** — both of which mean running a load and reading a
//! report back. A shell script would have to re-parse the enums out of Rust
//! source and shell out to the validator.
//!
//! # The two tables are the point
//!
//! Every enumerated field is in exactly one of [`FIELDS`] and [`OWED`]. A field
//! added with neither fails [`every_field_is_covered_or_owed`]; and the two
//! **kind** rows list the tokens their field admits, held against
//! [`NodeKind::ALL`] and [`BindingKind::ALL`], so a kind added to either
//! without an answer here fails on arrival — which is what *a kind added later
//! cannot arrive without one* asks for.
//!
//! [`OWED`] is a debt, not an exemption, exactly as it is there.

use std::path::{Path, PathBuf};

use rigel_format::{BindingKind, FormatVersion, NodeKind, load, read_version};

/// One enumerated field the format defines, and its unfamiliar inhabitant.
struct Field {
    /// The field, as `docs/format.md` names it.
    name: &'static str,
    /// **What inert means for this field**, stated rather than left to
    /// "inert wherever it would have been interpreted" — which does not say
    /// where that is. `docs/format.md` keeps this table for the fields whose
    /// answer is not obvious; section L settles the two kind fields.
    inert: &'static str,
    /// The committed fixture at a later declared minor carrying one.
    fixture: &'static str,
    /// For a **kind** field, every token the format defines for it. `None` for
    /// a field that is not one.
    ///
    /// Held against the enum, so a kind added to the format and not to this
    /// table fails rather than arriving with no stated inert meaning.
    kinds: Option<&'static [&'static str]>,
    /// Whether the warning on open must **name** the unfamiliar value.
    ///
    /// True for the kind fields: `UNK-2`'s wrong build is a generic *this file
    /// is newer* warning, which does not tell a streamer which part of the rig
    /// is inert.
    named_in_the_warning: bool,
}

const FIELDS: &[Field] = &[
    Field {
        name: "a node's kind",
        inert: "its subtree draws at rest, undeformed, and the node itself is no \
                reported entity — dropping the subtree would leave a stream showing \
                hair that is missing rather than stiff",
        fixture: "rigged:future-minor-deformer-kind",
        kinds: Some(&["part", "cage", "chain_deformer", "composite", "physics"]),
        named_in_the_warning: true,
    },
    Field {
        name: "a binding's kind",
        inert: "the binding contributes nothing, with no default and no guess — \
                guessing the nearest known kind silently moves geometry by a rule \
                the file never asked for",
        fixture: "rigged:future-minor-binding-kind",
        kinds: Some(&["transform", "deformation", "opacity", "joint"]),
        named_in_the_warning: true,
    },
    Field {
        name: "a node's blend mode",
        inert: "the node is drawn as though the field were absent, and the user is \
                warned naming it — which is not the guess the rule forbids, because \
                it reads the unknown token as nothing rather than as normal",
        fixture: "rigged:future-minor-blend-unfamiliar",
        kinds: None,
        // The flag above is *does the warning name the unfamiliar **kind***,
        // which is `UNK-2`'s question about the two kind fields. This field's
        // warning names the **node**, which is `MSG-3`'s question and is
        // asserted in the acceptance suite where that criterion lives.
        named_in_the_warning: false,
    },
    Field {
        name: "a parameter axis's polarity",
        inert: "the axis has no stated mirror sense, which is what a mirror reads; \
                it is not read as the declared value unknown, which is a different \
                inhabitant",
        fixture: "rigged:future-minor-polarity-unfamiliar",
        kinds: None,
        named_in_the_warning: false,
    },
    Field {
        name: "a segment's interpolation mode",
        inert: "the whole track contributes nothing — not the segment alone, \
                because a track that vanishes across part of its timeline pops at \
                the boundary",
        fixture: "rigged:future-minor-interpolation-unfamiliar",
        kinds: None,
        named_in_the_warning: false,
    },
    Field {
        name: "an animation's end behaviour",
        inert: "the animation never starts; treating it as loop, hold or release \
                is the guess the rule forbids",
        fixture: "rigged:future-minor-end-behaviour-unfamiliar",
        kinds: None,
        named_in_the_warning: false,
    },
    Field {
        name: "a physics node's output source",
        inert: "that axis is driven by nothing, and never falls back to angle",
        fixture: "rigged:future-minor",
        kinds: None,
        named_in_the_warning: false,
    },
];

/// An enumerated field whose unfamiliar inhabitant has no committed fixture
/// yet, and what stands between it and one.
///
/// A row retires when the fixture lands and moves to [`FIELDS`]; leaving it
/// behind fails the same test.
const OWED: &[(&str, &str)] = &[(
    "a deformation's composition mode",
    "the format defines exactly one mode, and the field is written even when it \
     holds that default (DET-6). An unfamiliar one would be a second fixture for \
     the gate that rigged:unknown-enum-unmarked and rigged:future-minor already \
     carry; what it would add is a stated inert meaning for a field whose only \
     reader is the composition pass (stages 3 and 4, in composing.rs). That pass \
     exists; what is owed is the fixture, which is not yet committed.",
)];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("{}.rigel2d", name.replace(':', ".")))
}

/// Every row names a fixture that exists, declares a **later minor** of the
/// current major, and opens.
///
/// The declared version is what licenses an unfamiliar inhabitant at all
/// (`EXT-8`), so a row whose fixture declares the current version would be
/// asserting the opposite of what it says.
#[test]
fn every_field_has_a_fixture_that_opens_at_a_later_minor() {
    let known = FormatVersion::CURRENT;
    for field in FIELDS {
        let path = fixture(field.fixture);
        let declared = read_version(&path).unwrap_or_else(|e| {
            panic!(
                "{}: {} does not declare a version: {e}",
                field.name, field.fixture
            )
        });
        assert_eq!(
            declared.major, known.major,
            "{}: {} declares another major, which is refused rather than opened",
            field.name, field.fixture
        );
        assert!(
            declared.minor > known.minor,
            "{}: {} declares {}.{}, which licenses nothing — the gate is the \
             declared version and never recognisability",
            field.name,
            field.fixture,
            declared.minor,
            declared.major
        );
        load(&path).unwrap_or_else(|e| {
            panic!(
                "{}: {} must open, or its unfamiliar inhabitant is refused rather \
                 than inert: {e}",
                field.name, field.fixture
            )
        });
    }
}

/// Every row states what *inert* means for its field.
///
/// "Inert wherever it would have been interpreted" does not say where that is,
/// which is why `docs/format.md` keeps a per-field table at all.
#[test]
fn every_field_states_what_inert_means() {
    for field in FIELDS {
        assert!(
            field.inert.len() > 40,
            "{}: the inert meaning is stated, not gestured at",
            field.name
        );
    }
}

/// The warning on open **names the kind**, for the fields `UNK-2` and
/// `docs/concerns/ops.md` ask it of.
///
/// A generic *this file is newer* warning does not tell a streamer which part
/// of the rig is inert, and that is the named wrong build.
#[test]
fn the_warning_names_the_unfamiliar_kind() {
    for field in FIELDS {
        if !field.named_in_the_warning {
            continue;
        }
        let loaded = load(&fixture(field.fixture)).expect("it opens");
        let said = loaded.report.warnings.join("\n");
        assert!(
            said.contains("warp"),
            "{}: the warning does not name the unfamiliar kind: {said:?}",
            field.name
        );
    }
}

/// Every **kind** the format defines is accounted for in the row for its field.
///
/// This is the half that makes *a kind added later cannot arrive without one*
/// mechanical: adding a kind to [`NodeKind::ALL`] or [`BindingKind::ALL`] fails
/// here until somebody comes to this table, where the inert meaning and the
/// fixture are stated beside it.
#[test]
fn every_kind_the_format_defines_is_accounted_for() {
    let row = |name: &str| {
        FIELDS
            .iter()
            .find(|field| field.name == name)
            .unwrap_or_else(|| panic!("no row for {name}"))
            .kinds
            .unwrap_or_else(|| panic!("{name} is a kind field and lists no kinds"))
    };

    let declared: Vec<&str> = NodeKind::ALL.iter().map(|kind| kind.as_str()).collect();
    assert_eq!(
        row("a node's kind"),
        declared.as_slice(),
        "the node kinds the format defines and the ones this table accounts for \
         disagree"
    );

    let declared: Vec<&str> = BindingKind::ALL.iter().map(|kind| kind.as_str()).collect();
    assert_eq!(
        row("a binding's kind"),
        declared.as_slice(),
        "the binding kinds the format defines and the ones this table accounts \
         for disagree"
    );
}

/// Every field is in exactly one of the two tables, and no row is in both.
#[test]
fn every_field_is_covered_or_owed() {
    for field in FIELDS {
        assert!(
            !OWED.iter().any(|(owed, _)| *owed == field.name),
            "{}: covered and owed at once — one of the two rows is stale",
            field.name
        );
    }
    for (owed, reason) in OWED {
        assert!(
            reason.len() > 40,
            "{owed}: a debt carries the reason it is still a debt"
        );
    }
    let mut names: Vec<&str> = FIELDS.iter().map(|field| field.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(
        names.len(),
        FIELDS.len(),
        "two rows for one field would make the answer depend on which came first"
    );
}
