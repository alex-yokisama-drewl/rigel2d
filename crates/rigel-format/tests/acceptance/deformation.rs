//! `docs/requirements/deformation-acceptance.md` — the deformation model.
//!
//! **Only section M is here**, *The format breaks cleanly*. Sections A to L and
//! N have no tests yet; they belong to tasks 2 to 5 of
//! `docs/wip/s4b-deformation-stored-form.md` and to whatever builds Studio.
//!
//! # Who wrote these, and what that costs
//!
//! `docs/testing.md` puts `tests/acceptance/` in `acceptance-planner`'s hands,
//! written from the requirements **without sight of an implementation**. These
//! four were not: the deformation criteria were published with no suite behind
//! them, and task 1 is *done when `BRK-1` and `BRK-3` pass*, so the implementer
//! wrote them from the criteria text. That is weaker than the arrangement the
//! rest of this directory enjoys and it is recorded here rather than left to be
//! discovered. Reported in the feature document's handoff; the rest of the
//! document's criteria want commissioning properly.

use std::io::Write as _;
use std::path::Path;

use rigel_format::{FormatVersion, Rejection, load};

use crate::support::{Expect, bytes, catalogue, entries, fixture, fixture_copy, modified, scratch};

/// The fixture carrying the stored shape format 2 replaced.
const SUPERSEDED: &str = "superseded-part-deformer";

/// A fixture whose **name** says it declares something other than the current
/// version, which is the catalogue's own exemption and the only one.
fn named_for_another_version(name: &str) -> bool {
    name.contains("future-minor")
        || name.contains("old-version")
        || name.contains("breaking-version")
        || name.contains("superseded")
}

/// The declared version of an archive, or `None` where the container is one
/// nothing can open — which several fixtures are on purpose.
fn declared_version(archive: &Path) -> Option<(u64, u64)> {
    use std::io::Read as _;
    let file = std::fs::File::open(archive).ok()?;
    let mut zip = zip::ZipArchive::new(file).ok()?;
    let mut found = Vec::new();
    zip.by_name("rigel2d.json")
        .ok()?
        .read_to_end(&mut found)
        .ok()?;
    let manifest: serde_json::Value = serde_json::from_slice(&found).ok()?;
    Some((
        manifest["version"]["major"].as_u64()?,
        manifest["version"]["minor"].as_u64()?,
    ))
}

/// BRK-1 — a file in the superseded shape is refused by name.
///
/// The refusal names which version wrote the file and which this build
/// understands, and nothing opens partially: the rejection carries no violation
/// and no offending identifier, because the loader refuses on the manifest and
/// never reaches the structure the file carries.
///
/// **Wrong build:** a generic parse failure, which sends a rigger looking for a
/// corrupt file rather than an old one. Asserted against directly — the
/// rejection must be the version one and not `Malformed`, not `Archive`, not
/// `Invalid`.
#[test]
fn brk_1_the_superseded_shape_is_refused_by_name() {
    let path = fixture(SUPERSEDED);
    let declared = declared_version(&path).expect("the fixture declares a version");

    let rejection = load(&path).expect_err("the superseded major is refused");
    let Rejection::IncompatibleVersion { found, known } = rejection else {
        panic!(
            "refused for the wrong reason — a rigger with an old puppet is sent \
             looking for a corrupt one: {rejection:?}"
        );
    };
    assert_eq!(
        (u64::from(found.major), u64::from(found.minor)),
        declared,
        "the version reported is the one the file declares"
    );
    assert_eq!(found.major, FormatVersion::SUPERSEDED_MAJOR);
    assert_eq!(known, FormatVersion::CURRENT);
    assert_ne!(found.major, known.major, "the break is in the major number");

    let rendered = rejection.to_string();
    for naming in [
        format!("{}.{}", found.major, found.minor),
        format!("{}.{}", known.major, known.minor),
    ] {
        assert!(
            rendered.contains(&naming),
            "the refusal names {naming}: {rendered}"
        );
    }

    // Nothing opens partially. The rejection says nothing about what is inside
    // the file, because nothing inside it was read.
    assert!(
        rejection.violations().is_empty(),
        "a version refusal judges no rule inside the file"
    );
    assert!(
        rejection.offenders().is_empty(),
        "a version refusal names no entity, because it reached none"
    );
}

/// BRK-1, the second clause — nothing inside the file is read at all.
///
/// The same fixture with its `puppet.json` replaced by bytes that are not JSON.
/// The refusal must be **identical**: a loader that had reached the structure
/// would report a malformed document instead, and a loader that reached it and
/// made something of it would be the accidental migration `BRK-3` names.
#[test]
fn brk_1_the_superseded_file_is_refused_before_its_structure_is_read() {
    let honest = load(&fixture(SUPERSEDED))
        .expect_err("the superseded major is refused")
        .to_string();

    let mut rewritten: Vec<(String, Vec<u8>)> = entries(&fixture(SUPERSEDED))
        .into_iter()
        .map(|(name, payload)| {
            if name == "puppet.json" {
                (name, b"this is not JSON and never was".to_vec())
            } else {
                (name, payload)
            }
        })
        .collect();
    rewritten.sort_by(|a, b| a.0.cmp(&b.0));

    let dir = scratch("brk-1-unread");
    let path = dir.join("superseded-unreadable-structure.rigel2d");
    std::fs::write(&path, pack(&rewritten)).expect("the archive writes");

    assert_eq!(
        honest,
        load(&path)
            .expect_err("still refused on the version")
            .to_string(),
        "the structure entry is never read, so replacing it changes nothing"
    );
}

/// BRK-1, the third clause — what was already displayed is unchanged
/// ([I4](../../../../docs/invariants.md)).
///
/// The rendered half needs a render surface and is S5's. Here it is asserted
/// where this crate can hold it: a caller holding a puppet and asking for the
/// superseded file still holds exactly what it held. That is structural —
/// `load` returns a value and has nothing of the caller's to replace — and the
/// test is what stops the structure being changed.
#[test]
fn brk_1_a_refused_superseded_load_leaves_what_is_held_unchanged() {
    let held = load(&fixture("rigged"))
        .expect("the base fixture loads")
        .puppet;
    let before = held.clone();

    let path = fixture_copy(SUPERSEDED);
    let file_before = bytes(&path);
    let modified_before = modified(&path);

    load(&path).expect_err("the superseded major is refused");

    assert_eq!(before, held, "the puppet already held is untouched");
    assert_eq!(file_before, bytes(&path), "a refused load never writes");
    assert_eq!(modified_before, modified(&path));
}

/// BRK-3 — the version bumps, and the committed fixture asserts the outcome.
///
/// Every fixture at the current version declares the new major, and a file at
/// the superseded major is refused rather than read leniently by the *reader
/// accepts more than the writer emits* rule.
///
/// That rule is scoped **within** a major. A fixture named for another version
/// is the catalogue's own exemption and the only one; a container nothing can
/// open declares nothing, and must then be one the catalogue expects refused.
#[test]
fn brk_3_every_fixture_at_the_current_version_declares_the_new_major() {
    assert_eq!(
        catalogue().version,
        (FormatVersion::CURRENT.major, FormatVersion::CURRENT.minor),
        "the corpus is authored at the version this build writes"
    );
    assert_ne!(
        FormatVersion::CURRENT.major,
        FormatVersion::SUPERSEDED_MAJOR,
        "the major moved, or every assertion below is about one version"
    );

    let mut checked = 0usize;
    for entry in &catalogue().fixtures {
        let path = catalogue().path(&entry.name);
        match declared_version(&path) {
            Some(declared) if named_for_another_version(&entry.name) => {
                assert_ne!(
                    declared,
                    (
                        u64::from(FormatVersion::CURRENT.major),
                        u64::from(FormatVersion::CURRENT.minor)
                    ),
                    "{} is named for another version and declares the current one",
                    entry.name
                );
            }
            Some((major, _)) => {
                assert_eq!(
                    major,
                    u64::from(FormatVersion::CURRENT.major),
                    "{} declares major {major}, not the current one",
                    entry.name
                );
                checked += 1;
            }
            None => assert_eq!(
                entry.expect,
                Expect::Rejected,
                "{} declares no readable version and is not a fixture expected to be refused",
                entry.name
            ),
        }
    }
    assert!(
        checked > 0,
        "no fixture was checked, so this asserts nothing"
    );
}

/// BRK-3, the second clause — the superseded major is refused, not read.
///
/// *The reader accepts more than the writer emits* is a rule **within** a major:
/// a later minor licenses an unmarked field, an unknown node kind and an
/// unfamiliar enumerated value. None of that crosses a major. The superseded
/// file carries a part that owns its deformer, which this build has a reader
/// for at this very moment — and is refused anyway, on the declared version
/// alone.
#[test]
fn brk_3_the_superseded_major_is_not_read_leniently() {
    let rejection = load(&fixture(SUPERSEDED)).expect_err("refused");
    assert_eq!(
        rejection.rule_name(),
        "version.major-differs",
        "refused by the version rule and by nothing else"
    );

    // The same lenient-reading machinery, exercised where it does apply, so
    // this test fails if leniency is removed altogether rather than correctly
    // scoped.
    let later = load(&fixture("rigged:future-minor")).expect("a later minor still opens");
    assert!(
        later.report.version_gap.is_some(),
        "a later minor is still read leniently, which is the rule a major break does not extend"
    );
}

/// BRK-2 — no migration code is written.
///
/// `BRK-2` is tagged `judgment` and is read at review; this is a mechanical aid
/// to that reading, not a replacement for it. The loader refuses **every**
/// differing major with one equality test and branches on no particular value,
/// so a migration would have to introduce a branch on the superseded major
/// somewhere. [`FormatVersion::SUPERSEDED_MAJOR`] exists only so tests can name
/// the number; a reference to it anywhere in the library is that branch.
#[test]
fn brk_2_no_library_code_branches_on_the_superseded_major() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut referenced = Vec::new();
    let mut walked = 0usize;
    walk(&src, &mut |path| {
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            return;
        }
        walked += 1;
        // version.rs is where the constant is declared, which is not a branch.
        if path.file_name().and_then(|n| n.to_str()) == Some("version.rs") {
            return;
        }
        let text = std::fs::read_to_string(path).expect("a source file reads");
        if text.contains("SUPERSEDED_MAJOR") {
            referenced.push(path.display().to_string());
        }
    });
    assert!(
        walked > 0,
        "no source file was walked, so this asserts nothing"
    );
    assert!(
        referenced.is_empty(),
        "the superseded major is named in library code, which is where a migration would \
         begin: {referenced:?}"
    );
}

fn walk(dir: &Path, visit: &mut impl FnMut(&Path)) {
    for entry in std::fs::read_dir(dir).expect("the directory reads") {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            walk(&path, visit);
        } else {
            visit(&path);
        }
    }
}

/// Writes entries back into an archive.
///
/// The compression level is left unset on purpose: with only the
/// `deflate-flate2` feature on, `compression_level(Some(6))` fails at runtime
/// with *Unsupported compression level* — `docs/wip/s2-format.md`'s task 1
/// traps.
fn pack(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, payload) in entries {
        writer.start_file(name, options).expect("an entry starts");
        writer.write_all(payload).expect("an entry writes");
    }
    writer
        .finish()
        .map(std::io::Cursor::into_inner)
        .expect("the archive finishes")
}
