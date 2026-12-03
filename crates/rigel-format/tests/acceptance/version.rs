//! Sections D and E — version, compatibility, and what the user is told.
//!
//! `TOOL-2` and `TOOL-3` are this subsystem's **human gate** and are not here:
//! a person inspects `rigged` with `unzip`, a text editor and an image viewer,
//! changes one parameter's name and one keypoint value, repacks it, and extracts
//! one texture payload on its own. `MSG-2` is the other gate — a person reads the
//! message for `rigged:future-minor` and `rigged:ext-unknown`. Both are set out
//! in `docs/wip/s2-format.md`, task 9.

use rigel_format::{
    FormatVersion, Rejection, SaveStep, load, read_version, save, save_with_injected_failure,
};

use crate::support::{
    all_strings, bytes, catalogue, fixture, fixture_copy, modified, puppet_json, scratch,
    version_json,
};

/// The corpus and the build must agree about what *the current version* is.
///
/// Not a criterion of its own: it is the premise every version criterion rests
/// on. A corpus authored at one version against a build writing another makes
/// `VER-1` … `VER-6`, `EXT-7`, `EXT-8` and `VAL-20` silently vacuous, because the
/// gate those criteria test is the declared version.
#[test]
fn the_corpus_and_the_build_agree_on_the_current_version() {
    let (major, minor) = catalogue().version;
    assert_eq!(
        FormatVersion { major, minor },
        FormatVersion::CURRENT,
        "catalogue.json and FormatVersion::CURRENT must name one version"
    );
    assert_eq!(
        version_json(&fixture("rigged"))["version"]["major"].as_u64(),
        Some(u64::from(FormatVersion::CURRENT.major))
    );
    assert_eq!(
        version_json(&fixture("rigged"))["version"]["minor"].as_u64(),
        Some(u64::from(FormatVersion::CURRENT.minor))
    );
}

/// VER-1 — a later-version file is edited and saved with the unfamiliar material
/// coming back as it arrived, unmarked as much as marked, and stays editable.
///
/// *Where* that material sits is `EXT-4`'s question and a different one. Whole-
/// file byte stability across a save is `VER-6`.
#[test]
fn ver_1_unfamiliar_material_survives_an_edit_to_a_value_we_understand() {
    let source = fixture("rigged:future-minor");
    let arrived = puppet_json(&source);
    let mut subject = load(&source).expect("a later minor opens").puppet;

    // A value this build understands, changed to something it is not.
    let edited_node = subject
        .nodes
        .iter()
        .position(|n| n.transform.translation != [7.0, 11.0])
        .expect("a node to edit");
    let edited_id = subject.nodes[edited_node].id;
    subject.nodes[edited_node].transform.translation = [7.0, 11.0];

    let dir = scratch("ver-1");
    let written = dir.join("edited.rigel2d");
    save(&subject, &written).expect("a later-version file stays editable");
    let saved = puppet_json(&written);

    // The edit is present.
    let reloaded = load(&written).expect("the saved file still loads").puppet;
    assert_eq!(
        reloaded
            .nodes
            .iter()
            .find(|n| n.id == edited_id)
            .expect("the edited node")
            .transform
            .translation,
        [7.0, 11.0],
        "the edit this build understands is present"
    );

    // The unfamiliar material — the unmarked core field, the unknown node kind
    // and the unfamiliar enumerated value — comes back as it arrived.
    let unfamiliar = |doc: &serde_json::Value| -> Vec<serde_json::Value> {
        let nodes = doc["nodes"].as_array().expect("a nodes array");
        let mut out: Vec<serde_json::Value> = nodes
            .iter()
            .filter(|n| {
                n.get("wiggle").is_some()
                    || n["kind"].as_str() == Some("warp_field")
                    || n.get("output_source").is_some()
            })
            .cloned()
            .collect();
        out.sort_by_key(|n| n["id"].as_u64().unwrap_or_default());
        out
    };
    let arrived_unfamiliar = unfamiliar(&arrived);
    assert!(
        !arrived_unfamiliar.is_empty(),
        "the fixture carries unfamiliar material, or this asserts nothing"
    );
    assert_eq!(
        arrived_unfamiliar,
        unfamiliar(&saved),
        "the contents of the unfamiliar material are what arrived"
    );
}

/// VER-2 — a declared break in compatibility is refused, naming the version, and
/// the file is untouched.
///
/// The other half — *the puppet already loaded still renders unchanged*,
/// [I4](../../../../docs/invariants.md) — needs a render surface and is S5's. It
/// holds structurally here because a load produces a value rather than mutating
/// one: there is no partial-replacement path to assert against.
#[test]
fn ver_2_a_breaking_version_is_refused_naming_the_version() {
    let path = fixture_copy("rigged:breaking-version");
    let before = bytes(&path);
    let before_modified = modified(&path);

    let rejection = load(&path).expect_err("a differing major is refused");
    match rejection {
        Rejection::IncompatibleVersion { found, known } => {
            assert_ne!(found.major, known.major, "the break is in the major number");
            assert_eq!(known, FormatVersion::CURRENT);
            assert!(
                rejection_text(&load(&path).expect_err("still refused"))
                    .contains(&found.major.to_string()),
                "the message names the version"
            );
        }
        other => panic!("refused for the wrong reason: {other:?}"),
    }

    assert_eq!(before, bytes(&path), "a refused load never writes");
    assert_eq!(before_modified, modified(&path));
}

fn rejection_text(rejection: &Rejection) -> String {
    rejection.to_string()
}

/// VER-3 — opening never writes. Every fixture in the catalogue, accepted and
/// rejected alike.
#[test]
fn ver_3_opening_never_writes() {
    for entry in &catalogue().fixtures {
        let path = fixture_copy(&entry.name);
        let before = bytes(&path);
        let before_modified = modified(&path);
        let _ = load(&path);
        assert_eq!(before, bytes(&path), "{} changed on open", entry.name);
        assert_eq!(
            before_modified,
            modified(&path),
            "{}'s modification time changed on open",
            entry.name
        );
    }
}

/// VER-4 — an upgrading save keeps the previous bytes as a sibling, and the
/// saved file declares the current version.
///
/// Byte-identity with the pre-upgrade file necessarily breaks here, and that is
/// not a canonical-serialisation failure: `CANON-1` is scoped to one build.
#[test]
fn ver_4_an_upgrading_save_keeps_the_previous_bytes() {
    let path = fixture_copy("rigged:old-version");
    let arrived = bytes(&path);
    let arrived_version = version_json(&path);
    assert_eq!(
        arrived_version["version"]["major"].as_u64(),
        Some(u64::from(FormatVersion::CURRENT.major)),
        "the fixture is an earlier minor, not a different major"
    );

    let subject = load(&path).expect("an earlier minor opens").puppet;
    let outcome = save(&subject, &path).expect("the upgrading save succeeds");

    let backup = outcome
        .backup
        .as_ref()
        .expect("an upgrading save names the backup it wrote");
    let expected_name = format!(
        "{}.bak-{}.{}",
        path.file_name().expect("a file name").to_string_lossy(),
        arrived_version["version"]["major"].as_u64().unwrap_or(0),
        arrived_version["version"]["minor"].as_u64().unwrap_or(0),
    );
    assert_eq!(
        backup.file_name().expect("a file name").to_string_lossy(),
        expected_name,
        "the suffix is the version the backup holds, not the version written"
    );
    assert_eq!(
        backup.parent(),
        path.parent(),
        "the backup is a sibling, because the person has to be able to find it"
    );
    assert_eq!(
        arrived,
        bytes(backup),
        "the backup holds the pre-upgrade bytes exactly"
    );
    assert_eq!(
        version_json(&path)["version"]["minor"].as_u64(),
        Some(u64::from(FormatVersion::CURRENT.minor)),
        "the saved file declares the current version"
    );
}

/// VER-5 — a failure injected at each step of the upgrading save leaves the
/// original intact. [I7](../../../../docs/invariants.md).
#[test]
fn ver_5_a_failed_upgrading_save_damages_nothing() {
    for step in SaveStep::ALL {
        let path = fixture_copy("rigged:old-version");
        let arrived = bytes(&path);
        let subject = load(&path).expect("an earlier minor opens").puppet;

        let outcome = save_with_injected_failure(&subject, &path, *step);
        assert!(
            outcome.is_err(),
            "a failure injected at {step:?} must fail the save"
        );
        assert_eq!(
            arrived,
            bytes(&path),
            "the original is intact after a failure at {step:?}"
        );
        assert!(
            load(&path).is_ok(),
            "the original still loads after a failure at {step:?}"
        );
    }
}

/// VER-6 — carrying someone else's data does not make the file churn.
#[test]
fn ver_6_a_later_version_file_round_trips_byte_stably() {
    let dir = scratch("ver-6");
    let first = dir.join("first.rigel2d");
    let second = dir.join("second.rigel2d");

    let subject = load(&fixture("rigged:future-minor"))
        .expect("a later minor opens")
        .puppet;
    save(&subject, &first).expect("the first save succeeds");
    let reloaded = load(&first).expect("the saved file loads").puppet;
    save(&reloaded, &second).expect("the second save succeeds");

    assert_eq!(
        bytes(&first),
        bytes(&second),
        "two serialisations of a file carrying unfamiliar material are identical"
    );
}

// --------------------------------------------- the break the rename cost

/// The fixtures that declare a major this build does not implement.
///
/// **A stated list, not a derived one** (`VER-9`): a fixture that joined it by
/// accident has left every criterion that loads one, and a derivation from
/// *whatever declares an old major* could not tell that apart. It grows by one
/// per break.
///
/// `rigged:breaking-version` is here and is **not** in the list `VER-9`
/// states. It declares major 4 — a version ahead of this build rather than
/// behind it — because that is the whole of what `VER-2` asserts, and a row
/// saying *the superseded fixtures are the only exceptions* cannot be true of
/// a corpus that also has to carry a file declaring a break. Reported as a
/// defect in the criterion rather than worked around silently.
const NOT_AT_THE_CURRENT_MAJOR: &[&str] = &[
    "superseded-blend-duration",
    "superseded-unreadable-body",
    "superseded-part-deformer",
    "rigged:breaking-version",
];

/// VER-7 — **a file at the superseded major is refused by name**, naming the
/// version that wrote it *and* the version this build implements, opening
/// nothing and writing nothing.
///
/// A **sibling** of `BRK-1` rather than the same row: that one's fixture is in
/// the shape the deformation model replaced, at a major this break supersedes
/// in turn, and a break needs a file in the shape *it* replaced or it asserts
/// nothing about itself. The two fixtures therefore declare different majors,
/// which is asserted here so that this row cannot quietly become a second
/// reading of `BRK-1`.
///
/// `I4`'s half — *a puppet already displayed still renders unchanged* — holds
/// structurally here, as it does for `VER-2`: a load produces a value rather
/// than mutating one, so there is no partial-replacement path. The half that
/// needs a pass to have run is in `rigel-runtime`'s acceptance suite.
#[test]
fn ver_7_a_file_at_the_superseded_major_is_refused_naming_both_versions() {
    let path = fixture_copy("superseded-blend-duration");
    let before = bytes(&path);
    let before_modified = modified(&path);

    let declared = read_version(&path).expect("the manifest is readable on its own");
    assert_ne!(
        declared.major,
        FormatVersion::CURRENT.major,
        "the fixture is at a superseded major, or this row asserts nothing"
    );
    assert!(
        FormatVersion::SUPERSEDED
            .iter()
            .any(|superseded| superseded.major == declared.major),
        "the major the fixture declares is one this build records as superseded"
    );
    assert_ne!(
        declared.major,
        read_version(&fixture("superseded-part-deformer"))
            .expect("the manifest is readable")
            .major,
        "a break needs a file in the shape it replaced: this fixture and BRK-1's must not \
         be at one major, or one of the two breaks has no fixture of its own"
    );

    let rejection = load(&path).expect_err("a superseded major is refused");
    match &rejection {
        Rejection::IncompatibleVersion { found, known } => {
            assert_eq!(*found, declared, "the refusal names what wrote the file");
            assert_eq!(
                *known,
                FormatVersion::CURRENT,
                "and the version this build implements"
            );
            let text = rejection.to_string();
            assert!(
                text.contains(&format!("{}.{}", found.major, found.minor)),
                "the message names the version that wrote the file: {text}"
            );
            assert!(
                text.contains(&format!("{}.{}", known.major, known.minor)),
                "and the version this build understands, or the person holding the file \
                 cannot tell what wrote it: {text}"
            );
        }
        other => panic!(
            "refused for the wrong reason — a generic parse failure sends a rigger looking \
             for a corrupt file rather than an old one: {other:?}"
        ),
    }
    assert!(
        rejection.offenders().is_empty() && rejection.violations().is_empty(),
        "nothing opened partially: a refusal by the version rule names no entity"
    );

    assert_eq!(before, bytes(&path), "a refused load never writes");
    assert_eq!(before_modified, modified(&path));
}

/// VER-8 — **no migration path exists, not even a partial one.**
///
/// The pair is what makes this able to fail. Both fixtures declare the same
/// superseded major; one is well-formed at it and one has a body that is
/// readable at no version. A build that reads the superseded field and fills
/// the new one from it has to treat them differently, because only one of them
/// has a body to read — so *identical refusals* is the assertion, and it is
/// stronger than either file on its own.
///
/// The negative over all code stays `BRK-2`'s, which is written over *a
/// superseded version* rather than over one of them.
#[test]
fn ver_8_neither_superseded_fixture_is_migrated_and_neither_body_is_read() {
    let readable = fixture("superseded-blend-duration");
    let unreadable = fixture("superseded-unreadable-body");
    assert_eq!(
        read_version(&readable).expect("a manifest"),
        read_version(&unreadable).expect("a manifest"),
        "the pair declares one version, or they are not the same case"
    );

    let first = load(&readable).expect_err("a superseded major is refused");
    let second = load(&unreadable).expect_err("a superseded major is refused");

    for (name, rejection) in [
        ("superseded-blend-duration", &first),
        ("superseded-unreadable-body", &second),
    ] {
        assert!(
            matches!(rejection, Rejection::IncompatibleVersion { .. }),
            "{name} must be refused by the version rule and not as a parse failure: \
             {rejection:?}"
        );
        assert!(
            rejection.violations().is_empty() && rejection.offenders().is_empty(),
            "{name}'s refusal reports an entity taken from the body, so the body was read"
        );
    }

    assert_eq!(
        first, second,
        "the two refusals differ in something other than the file named, so something read \
         the body to decide — which is a migration arriving as a default"
    );
    assert_eq!(
        first.to_string(),
        second.to_string(),
        "and the messages differ, which is the same finding read by a person"
    );

    // Nothing of the readable fixture's body reaches its refusal. The parameter
    // names are read out of the file rather than written down here, because the
    // corpus is regenerated.
    let body = puppet_json(&readable);
    let message = first.to_string();
    for name in all_strings(&body) {
        if name.len() >= 4 {
            assert!(
                !message.contains(&name),
                "the refusal carries {name:?}, which is a value out of the body"
            );
        }
    }
}

/// VER-9 — **every current fixture declares the new major, and the minor is
/// not zero.**
///
/// The two failures this guards are opposite and both silent. Bumping the
/// writer and leaving the minor at zero strands `VER-4`: there is then no
/// earlier version at the current major to upgrade from, and the upgrading
/// save ships behind a criterion nothing can instantiate. Bumping the fixtures
/// and not the writer makes a load-save round trip rewrite every fixture's
/// declared version, and `CANON-1` then fails for a reason nobody looks for in
/// a version number.
#[test]
fn ver_9_every_current_fixture_declares_the_new_major_and_the_minor_is_not_zero() {
    assert_ne!(
        FormatVersion::CURRENT.minor,
        0,
        "the minor is never zero: VER-4 needs an earlier minor at this major to upgrade from"
    );

    for entry in &catalogue().fixtures {
        let path = fixture(&entry.name);
        // An archive this build cannot open has no declared version to read,
        // and whether it is refused is its own criterion's. `rigel2d.json` is
        // a bounded read before anything else, so this is the whole of the
        // skip.
        let Ok(declared) = read_version(&path) else {
            continue;
        };
        if NOT_AT_THE_CURRENT_MAJOR.contains(&entry.name.as_str()) {
            assert_ne!(
                declared.major,
                FormatVersion::CURRENT.major,
                "{} is on the stated exception list and declares the current major, so the \
                 criterion it exists for is asserting nothing",
                entry.name
            );
            continue;
        }
        assert_eq!(
            declared.major,
            FormatVersion::CURRENT.major,
            "{} declares major {}, and only the stated exceptions may — a fixture that \
             joined that list by accident has left every criterion that loads one",
            entry.name,
            declared.major
        );
    }

    // The later-minor and earlier-minor fixtures, named, because a minor is the
    // only thing their names vary and they are the two the rule above is
    // easiest to get wrong on.
    let later = read_version(&fixture("rigged:future-minor")).expect("a manifest");
    assert_eq!(later.major, FormatVersion::CURRENT.major);
    assert!(later.minor > FormatVersion::CURRENT.minor);

    let earlier = read_version(&fixture("rigged:old-version")).expect("a manifest");
    assert_eq!(
        earlier.major,
        FormatVersion::CURRENT.major,
        "VER-4's fixture declares the same major, since a differing one is refused rather \
         than upgraded"
    );
    assert!(
        earlier.minor < FormatVersion::CURRENT.minor,
        "with a lower minor, or there is nothing to upgrade"
    );

    // What the writer emits.
    let dir = scratch("ver-9");
    let written = dir.join("written.rigel2d");
    let subject = load(&fixture("rigged"))
        .expect("the base fixture loads")
        .puppet;
    save(&subject, &written).expect("the save succeeds");
    assert_eq!(
        read_version(&written).expect("the written manifest is readable"),
        FormatVersion::CURRENT,
        "the writer emits the current major and a non-zero minor"
    );
}

/// TOOL-4 — a later-version file loads, its unmarked core field, unknown node
/// kind and unfamiliar enumerated value notwithstanding, and every entity this
/// build **does** know is present and correct.
///
/// Asserted differentially against `rigged`, which is the same puppet without
/// the later-version material. The physics node carrying the unfamiliar
/// enumerated value is excluded: the specification does not say what an
/// unfamiliar value in a known enumerated field becomes in memory — reported as a
/// gap in `docs/wip/s2-format.md`.
#[test]
fn tool_4_a_later_version_file_loads_with_every_known_entity_intact() {
    let known = load(&fixture("rigged"))
        .expect("the base fixture loads")
        .puppet;
    let later = load(&fixture("rigged:future-minor"))
        .expect("a later minor opens")
        .puppet;

    assert_eq!(
        known.parameters, later.parameters,
        "parameters this build knows are present and correct"
    );
    assert_eq!(known.bindings, later.bindings, "bindings");
    assert_eq!(known.animations, later.animations, "animations");
    assert_eq!(
        known.channel_mappings, later.channel_mappings,
        "channel mappings"
    );
    assert_eq!(known.textures, later.textures, "textures");
    assert_eq!(known.root, later.root, "the root");
    assert_eq!(known.gravity, later.gravity, "the puppet's gravity");

    let known_ids: Vec<_> = known.nodes.iter().map(|n| n.id).collect();
    let later_ids: Vec<_> = later.nodes.iter().map(|n| n.id).collect();
    assert_eq!(
        known_ids, later_ids,
        "a node of a kind this build does not know is preserved opaquely, not \
         reported as an entity (EXT-7)"
    );
}

/// MSG-1 — the reported load outcome names the version gap, names each
/// unrecognised extension by its **human-readable name** and declared version,
/// and warns that the features behind them may not work in this build.
///
/// Asserted on the load outcome the runtime reports, not on any interface:
/// neither application's interface is designed, and
/// [I2](../../../../docs/invariants.md) binds where it may surface in Live.
#[test]
fn msg_1_the_load_outcome_names_the_version_gap_and_each_extension() {
    let later = load(&fixture("rigged:future-minor")).expect("a later minor opens");
    let gap = later
        .report
        .version_gap
        .expect("a later minor is reported as a version gap");
    assert_eq!(gap.known, FormatVersion::CURRENT);
    assert!(
        gap.found > gap.known,
        "the gap is that the file is ahead of this build"
    );
    assert!(
        !later.report.warnings.is_empty(),
        "a version gap carries a warning for a person to read"
    );

    let unknown = load(&fixture("rigged:ext-unknown")).expect("an unknown extension opens");
    assert!(
        unknown.report.version_gap.is_none(),
        "the fixture declares the current version"
    );
    let notices = &unknown.report.unrecognised_extensions;
    assert!(
        !notices.is_empty(),
        "an extension no build understands is reported"
    );
    for notice in notices {
        assert!(
            !notice.name.is_empty(),
            "an extension is named by its human-readable name, not its identifier"
        );
        assert_ne!(
            notice.name, notice.namespace,
            "the internal identifier is not what a person is shown"
        );
        assert!(!notice.version.is_empty(), "with the version it expects");
    }
    assert!(
        notices.iter().any(|n| n.namespace == "com.example.ribbon"),
        "the namespace this fixture adds is among them"
    );
    assert!(
        !unknown.report.warnings.is_empty(),
        "with the warning that the features behind them may not work here"
    );
}
