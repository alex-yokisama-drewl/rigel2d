//! Section H — `DEG-1`, and `DEG-5`'s validation half.
//!
//! Written from `docs/requirements/deformation-acceptance.md` **without sight
//! of any implementation**: not `crates/rigel-format/src/`, not the existing
//! `deformation.rs`, not a unit test. `DEG-1`'s cage rows were implemented
//! before this module was commissioned, so the cage half re-derives something
//! that already exists — and a cage row that fails here is the finding, not an
//! obstacle (`docs/testing.md`).
//!
//! **Why rule tokens are barely named here.** A rejection's rule is local
//! output; it does not travel in a file and is no part of any wire contract.
//! So this module asserts the *structure* of an attribution — that one defect
//! names one rule, that the rejection names an offender, that two defects the
//! requirement lists as different defects name different rules, and that a
//! degenerate deformer is not refused by whatever rule a catch-all validator
//! would reach for — rather than a spelling.
//!
//! **Why some assertions build their own input.** `DEG-1` says *a non-finite
//! extent on either axis* and *a non-positive extent on either axis*;
//! `DEG-5` says *in both directions*. The committed corpus carries each
//! extent defect on one axis — the non-finite one on the first, the
//! non-positive one on the second — and each count defect in one direction,
//! too few. A test that read only the corpus would therefore assert half of
//! each clause, which is the failure
//! `docs/requirements/puppet-acceptance.md` names when it says a fixture must
//! be able to catch the clause its criterion states. The missing cases are
//! derived here from `rigged` by rewriting `puppet.json` and repacking, and
//! each is specified as a committed fixture in the return that accompanies
//! this module.
//!
//! **What is not here.** `DEG-5`'s *a stale binding is skipped before any
//! index is taken* needs deformer evaluation and is S4c's. `DEG-1`'s
//! *`chain-folded` … loads and evaluates* holds its loading half here; the
//! evaluating half is S4c's too. The chain and joint rows are `#[ignore]`d
//! against fixtures the corpus does not carry, each named in its own reason.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use rigel_format::{Id, Rule, load, validate_file};

use crate::support::{entry_bytes, entry_names, fixture, scratch};

// ---------------------------------------------------------------- derivation

/// Writes a fixture back out with one entry replaced.
///
/// Entry order and every other payload are the source's, so the only
/// difference between the derived file and the fixture is the defect under
/// test. `derivation_repacks_without_changing_a_verdict` is what keeps a
/// failure here from being a failure of this function.
fn repack(source: &Path, puppet: Vec<u8>, label: &str) -> PathBuf {
    let target = scratch(label).join("derived.rigel2d");
    let file = std::fs::File::create(&target).expect("the derived archive is created");
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for name in entry_names(source) {
        let payload = if name == "puppet.json" {
            puppet.clone()
        } else {
            entry_bytes(source, &name)
        };
        writer.start_file(&name, options).expect("an entry starts");
        writer.write_all(&payload).expect("an entry is written");
    }
    writer.finish().expect("the derived archive closes");
    target
}

/// `rigged` with its `puppet.json` edited as a parsed document.
fn derive_json(label: &str, edit: impl FnOnce(&mut serde_json::Value)) -> PathBuf {
    let source = fixture("rigged");
    let mut doc: serde_json::Value =
        serde_json::from_slice(&entry_bytes(&source, "puppet.json")).expect("puppet.json is JSON");
    edit(&mut doc);
    let bytes = serde_json::to_vec(&doc).expect("the edited puppet serialises");
    repack(&source, bytes, label)
}

/// `rigged` with its `puppet.json` edited **as text**.
///
/// The route a non-finite number needs: `1e400` is strict JSON that overflows
/// on parse, so it cannot survive a parsed round trip — which is why the
/// committed non-finite fixtures carry it as a raw token too.
fn derive_text(label: &str, edit: impl FnOnce(&str) -> String) -> PathBuf {
    let source = fixture("rigged");
    let text =
        String::from_utf8(entry_bytes(&source, "puppet.json")).expect("puppet.json is UTF-8 text");
    repack(&source, edit(&text).into_bytes(), label)
}

/// `rigged`'s one cage extent, rewritten to the given pair of literals.
fn with_extent(text: &str, replacement: &str) -> String {
    const KEY: &str = "\"extent\":[";
    let start = text
        .find(KEY)
        .expect("rigged carries a cage with an extent");
    let rest = &text[start + KEY.len()..];
    assert!(
        !rest.contains(KEY),
        "rigged carries one extent, or this edit is not one defect"
    );
    let end = start + KEY.len() + rest.find(']').expect("the extent array closes");
    format!("{}{}{}{}", &text[..start], KEY, replacement, &text[end..])
}

/// The index of the `deformation` binding whose target is a node of this kind.
///
/// Found by walking rather than by naming an identifier, so the corpus can be
/// regenerated without this module silently stopping to test anything.
fn deformation_binding_on(doc: &serde_json::Value, target_kind: &str) -> usize {
    let nodes = doc["nodes"].as_array().expect("a nodes array").clone();
    let kind_of = |id: u64| -> String {
        nodes
            .iter()
            .find(|n| n["id"].as_u64() == Some(id))
            .and_then(|n| n["kind"].as_str())
            .unwrap_or_default()
            .to_owned()
    };
    doc["bindings"]
        .as_array()
        .expect("a bindings array")
        .iter()
        .position(|b| {
            b["kind"].as_str() == Some("deformation")
                && kind_of(b["target"].as_u64().unwrap_or_default()) == target_kind
        })
        .unwrap_or_else(|| panic!("rigged carries a deformation binding on a {target_kind}"))
}

/// One offset too many, at every keypoint — the mirror of the corpus's
/// *one offset short*, which drops one at every keypoint.
fn push_one_offset(binding: &mut serde_json::Value) {
    for per_keypoint in binding["values"]
        .as_array_mut()
        .expect("a values array")
        .iter_mut()
    {
        let offsets = per_keypoint.as_array_mut().expect("one keypoint's offsets");
        let extra = offsets.last().cloned().expect("at least one offset");
        offsets.push(extra);
    }
}

/// One offset short, at every keypoint.
fn pop_one_offset(binding: &mut serde_json::Value) {
    for per_keypoint in binding["values"]
        .as_array_mut()
        .expect("a values array")
        .iter_mut()
    {
        per_keypoint
            .as_array_mut()
            .expect("one keypoint's offsets")
            .pop()
            .expect("at least one offset");
    }
}

// ---------------------------------------------------------------- assertions

/// Asserts a file is refused **standalone and through the loader**, that the
/// two agree, and that the rejection is attributable: one rule for one defect,
/// and at least one offending identifier.
///
/// Returns the rules named, so a caller can assert two defects are
/// distinguished without this module spelling either rule.
fn refused_both_ways(label: &str, path: &Path) -> Vec<Rule> {
    assert!(
        validate_file(path).is_err(),
        "{label} must be refused by the standalone validator"
    );
    let rejection = load(path)
        .err()
        .unwrap_or_else(|| panic!("{label} must be refused through the loader"));
    let violations = rejection.violations();
    assert_eq!(
        violations.len(),
        1,
        "{label} carries one defect and must name one rule: {violations:?}"
    );
    assert!(
        !violations[0].offenders.is_empty(),
        "{label}'s rejection must name the offending entity"
    );
    violations.iter().map(|v| v.rule).collect()
}

/// The same, by catalogue name.
fn refused_fixture(name: &str) -> Vec<Rule> {
    refused_both_ways(name, &fixture(name))
}

fn shares_a_rule(left: &[Rule], right: &[Rule]) -> bool {
    left.iter().any(|rule| right.contains(rule))
}

// ------------------------------------------------- the derivation is trusted

/// Not a criterion: the guard that makes every derived case above mean
/// something.
///
/// A repack that changed a verdict would make every assertion below a test of
/// this file's zip writing. Both derivation routes are exercised, because the
/// text route and the parsed route can fail differently.
#[test]
fn derivation_repacks_without_changing_a_verdict() {
    let untouched = derive_text("derivation-text", str::to_owned);
    assert!(
        load(&untouched).is_ok() && validate_file(&untouched).is_ok(),
        "repacking rigged unchanged as text must leave it loadable"
    );
    let reparsed = derive_json("derivation-json", |_| {});
    assert!(
        load(&reparsed).is_ok() && validate_file(&reparsed).is_ok(),
        "repacking rigged through a JSON round trip must leave it loadable"
    );

    // **And the edits themselves are innocent.** A splice that mangled the
    // document, or a binding edit that disturbed something other than a count,
    // would make every refusal below a refusal of the edit rather than of the
    // defect. So each edit is also made in a form the format admits, and the
    // result must still load.
    let resized = derive_text("derivation-extent", |text| with_extent(text, "64.0,48.0"));
    assert!(
        load(&resized).is_ok() && validate_file(&resized).is_ok(),
        "a cage extent rewritten to another finite, positive pair is legal, so \
         the extent edit refuses nothing on its own"
    );
    let restated = derive_json("derivation-offsets", |doc| {
        let index = deformation_binding_on(doc, "cage");
        push_one_offset(&mut doc["bindings"][index]);
        pop_one_offset(&mut doc["bindings"][index]);
    });
    assert!(
        load(&restated).is_ok() && validate_file(&restated).is_ok(),
        "an offset list rewritten at its own length is legal, so the binding \
         edit refuses nothing on its own"
    );
}

// ------------------------------------------------------ DEG-1, the cage rows

/// DEG-1 — a cage below two rows, and a cage below two columns.
///
/// One cell is the floor on each axis; below it the cell size the derivation
/// divides by is zero.
#[test]
fn deg_1_a_cage_below_two_rows_or_columns_is_refused() {
    refused_fixture("rigged:cage-rows-below-two");
    refused_fixture("rigged:cage-columns-below-two");
}

/// DEG-1 — a non-positive extent, **on either axis**, and negative as much as
/// zero.
///
/// The committed fixture carries a zero on the second axis only, so the first
/// axis and the negative case are derived. A build checking one axis, or
/// comparing with `== 0.0` rather than `<= 0.0`, passes the corpus and fails
/// here — and that asymmetry is precisely what *on either axis* is in the
/// criterion to forbid.
#[test]
fn deg_1_a_non_positive_cage_extent_is_refused_on_either_axis() {
    let committed = refused_fixture("rigged:cage-extent-nonpositive");

    for (label, extent) in [
        ("extent-zero-width", "0.0,96.0"),
        ("extent-zero-height", "128.0,0.0"),
        ("extent-negative-width", "-128.0,96.0"),
        ("extent-negative-height", "128.0,-96.0"),
    ] {
        let derived = derive_text(label, |text| with_extent(text, extent));
        let named = refused_both_ways(label, &derived);
        // **Not merely refused.** A derived file refused for some artefact of
        // its own repacking would satisfy the line above and establish
        // nothing, so each case must be refused by the rule the committed
        // first-axis fixture is refused by.
        assert_eq!(
            named, committed,
            "{label} must be refused by the extent rule, as the committed \
             fixture is"
        );
    }
}

/// DEG-1 — a non-finite extent, **on either axis**.
///
/// The committed fixture carries the defect on the first axis, so the second
/// is derived.
#[test]
fn deg_1_a_non_finite_cage_extent_is_refused_on_either_axis() {
    let committed = refused_fixture("rigged:cage-extent-nonfinite");

    for (label, extent) in [
        ("extent-nonfinite-width", "1e400,96.0"),
        ("extent-nonfinite-height", "128.0,1e400"),
    ] {
        let derived = derive_text(label, |text| with_extent(text, extent));
        let named = refused_both_ways(label, &derived);
        assert_eq!(
            named, committed,
            "{label} must be refused by the rule the committed first-axis \
             fixture is refused by"
        );
    }
}

/// DEG-1 — *the rejection names the rule that fired*, for the cage rows.
///
/// Two halves, and the second is the one a catch-all validator fails.
///
/// **Non-finite and non-positive are different defects.** One is a number
/// this format refuses anywhere it appears; the other is a number the format
/// admits and a cage does not. A build that collapsed them would report a
/// cage with an extent of zero as a finiteness fault, which sends the rigger
/// looking for a number that is not there.
///
/// **And a degenerate cage is not refused by whatever rule refuses
/// everything.** Asserted against two rejections with nothing to do with a
/// cage: a cycle in the tree, and a part carrying a child.
#[test]
fn deg_1_a_degenerate_cage_rejection_is_attributable() {
    let non_finite = refused_fixture("rigged:cage-extent-nonfinite");
    let non_positive = refused_fixture("rigged:cage-extent-nonpositive");
    assert!(
        !shares_a_rule(&non_finite, &non_positive),
        "a non-finite extent and a non-positive one are different defects and \
         must name different rules: {non_finite:?} against {non_positive:?}"
    );

    let unrelated: Vec<Rule> = ["rigged:cycle", "rigged:part-with-child"]
        .into_iter()
        .flat_map(refused_fixture)
        .collect();
    for name in [
        "rigged:cage-rows-below-two",
        "rigged:cage-columns-below-two",
        "rigged:cage-extent-nonfinite",
        "rigged:cage-extent-nonpositive",
    ] {
        let named = refused_fixture(name);
        assert!(
            !shares_a_rule(&named, &unrelated),
            "{name} must be refused by a rule about its own defect, not by one \
             that also refuses an unrelated file: {named:?}"
        );
    }
}

/// DEG-1 — the rejection names the cage, not merely some identifier.
///
/// Held apart from the attribution test because it is the half a rigger acts
/// on: a file with one bad cage among forty needs to say which.
///
/// The non-finite fixture is absent from the table deliberately — `1e400`
/// does not survive a parsed round trip, so the degenerate node cannot be
/// located from the document to compare against.
#[test]
fn deg_1_a_degenerate_cage_rejection_names_the_cage() {
    for name in [
        "rigged:cage-rows-below-two",
        "rigged:cage-columns-below-two",
        "rigged:cage-extent-nonpositive",
    ] {
        let path = fixture(name);
        let doc: serde_json::Value = serde_json::from_slice(&entry_bytes(&path, "puppet.json"))
            .expect("the fixture's puppet.json parses");
        let degenerate: Vec<Id> = doc["nodes"]
            .as_array()
            .expect("a nodes array")
            .iter()
            .filter(|n| n["kind"].as_str() == Some("cage"))
            .filter(|n| {
                let below_two = |key: &str| n[key].as_u64().unwrap_or_default() < 2;
                let non_positive = n["extent"]
                    .as_array()
                    .map(|axes| axes.iter().any(|a| a.as_f64().unwrap_or_default() <= 0.0))
                    .unwrap_or(false);
                below_two("rows") || below_two("columns") || non_positive
            })
            .map(|n| Id(n["id"].as_u64().expect("a node identifier")))
            .collect();
        assert_eq!(
            degenerate.len(),
            1,
            "{name} must carry exactly one degenerate cage, or it is not one defect"
        );

        let rejection = load(&path).expect_err("the cage is degenerate");
        let offenders = &rejection.violations()[0].offenders;
        assert!(
            offenders.contains(&degenerate[0]),
            "{name}'s rejection must name the degenerate cage {:?}, not {offenders:?}",
            degenerate[0]
        );
    }
}

// ------------------------------------------- DEG-1, the chain and joint rows

/// DEG-1 — a chain below two joints.
///
/// One joint bounds no link, so there is no polyline to parameterise by arc
/// length and nothing for a point beneath to sit between.
#[test]
#[ignore = "needs rigged:chain-joints-below-two — see DEG-1"]
fn deg_1_a_chain_below_two_joints_is_refused() {
    refused_fixture("rigged:chain-joints-below-two");
}

/// DEG-1 — **two adjacent** joints coincident at rest.
///
/// A zero-length link is the divisor the arc-length parameterisation divides
/// by.
#[test]
#[ignore = "needs rigged:chain-joints-coincident — see DEG-1"]
fn deg_1_two_adjacent_coincident_joints_are_refused() {
    refused_fixture("rigged:chain-joints-coincident");
}

/// DEG-1 — the converse, and the clause a *refuse every coincident pair*
/// build fails: a chain doubling back so that two **non-adjacent** joints
/// coincide is valid, because arc length stays monotone along the polyline
/// and no link has zero length.
///
/// The loading half only. *And evaluates* needs the evaluation pass and is
/// S4c's.
#[test]
#[ignore = "needs chain-folded — see DEG-1"]
fn deg_1_a_folded_chain_is_valid() {
    let path = fixture("chain-folded");
    assert!(
        validate_file(&path).is_ok(),
        "a chain whose non-adjacent joints coincide is valid standalone"
    );
    assert!(
        load(&path).is_ok(),
        "a chain whose non-adjacent joints coincide loads"
    );
}

/// DEG-1 — a non-finite joint position.
#[test]
#[ignore = "needs rigged:chain-joint-position-nonfinite — see DEG-1"]
fn deg_1_a_non_finite_joint_position_is_refused() {
    refused_fixture("rigged:chain-joint-position-nonfinite");
}

/// DEG-1 — a stored length scale that is not finite **and** positive.
///
/// Two fixtures for one clause, on the cage extent's precedent: a non-finite
/// scale and a non-positive one are different defects, and a rejection that
/// cannot tell them apart tells the rigger to look for the wrong thing. A
/// negative scale reverses a link; a zero one collapses it.
#[test]
#[ignore = "needs rigged:joint-length-nonfinite and rigged:joint-length-nonpositive — see DEG-1"]
fn deg_1_a_length_scale_that_is_not_finite_and_positive_is_refused() {
    let non_finite = refused_fixture("rigged:joint-length-nonfinite");
    let non_positive = refused_fixture("rigged:joint-length-nonpositive");
    assert!(
        !shares_a_rule(&non_finite, &non_positive),
        "a non-finite length scale and a non-positive one are different \
         defects: {non_finite:?} against {non_positive:?}"
    );
}

/// DEG-1 — a non-finite stored angle.
#[test]
#[ignore = "needs rigged:joint-angle-nonfinite — see DEG-1"]
fn deg_1_a_non_finite_stored_angle_is_refused() {
    refused_fixture("rigged:joint-angle-nonfinite");
}

/// DEG-1 — a degenerate chain is distinguished from a degenerate cage.
///
/// The chain family's rules against the cage family's. A validator naming one
/// rule for *something about a deformer is wrong* satisfies every row above
/// on its own and fails this one.
#[test]
#[ignore = "needs the chain and joint fixtures — see DEG-1"]
fn deg_1_a_degenerate_chain_is_not_refused_as_a_degenerate_cage() {
    let cage: Vec<Rule> = [
        "rigged:cage-rows-below-two",
        "rigged:cage-columns-below-two",
        "rigged:cage-extent-nonpositive",
    ]
    .into_iter()
    .flat_map(refused_fixture)
    .collect();
    for name in [
        "rigged:chain-joints-below-two",
        "rigged:chain-joints-coincident",
        "rigged:joint-length-nonpositive",
    ] {
        let named = refused_fixture(name);
        assert!(
            !shares_a_rule(&named, &cage),
            "{name} is a chain defect and must not be refused by a cage's rule: {named:?}"
        );
    }
}

/// DEG-1 — *with its own rejected fixture*, for every row of the table.
///
/// The completeness half. Without it a row can be satisfied by a test that
/// never runs, and the corpus can lose a fixture without anything noticing.
#[test]
#[ignore = "needs the chain and joint fixtures — see DEG-1"]
fn deg_1_every_row_of_the_table_has_its_own_rejected_fixture() {
    for name in [
        "rigged:cage-rows-below-two",
        "rigged:cage-columns-below-two",
        "rigged:cage-extent-nonfinite",
        "rigged:cage-extent-nonpositive",
        "rigged:chain-joints-below-two",
        "rigged:chain-joints-coincident",
        "rigged:chain-joint-position-nonfinite",
        "rigged:joint-length-nonfinite",
        "rigged:joint-length-nonpositive",
        "rigged:joint-angle-nonfinite",
    ] {
        refused_fixture(name);
    }
    assert!(
        validate_file(&fixture("chain-folded")).is_ok(),
        "the converse fixture is accepted"
    );
}

// --------------------------------------------- DEG-5, the validation half

/// DEG-5 — a deformation binding's value count must equal what its target
/// implies, **in both directions**.
///
/// Two targets and two directions. The corpus carries one direction on each
/// target — one offset short — so the surplus half is derived. A build that
/// compared with `<` rather than `!=`, or that trusted a count it had already
/// allocated against, passes the corpus and fails here; and a surplus is the
/// shape that an out-of-bounds read is driven by, which is why
/// `concerns/security.md` is on this row.
#[test]
fn deg_5_a_deformation_binding_value_count_is_refused_in_both_directions() {
    // A mesh target: the count against the vertices the part owns.
    let deficit_on_a_mesh = refused_fixture("rigged:binding-count-mismatch-unmarked");
    let surplus_on_a_mesh = derive_json("binding-count-surplus-unmarked", |doc| {
        let index = deformation_binding_on(doc, "part");
        push_one_offset(&mut doc["bindings"][index]);
    });
    let surplus_on_a_mesh = refused_both_ways("a surplus against a mesh", &surplus_on_a_mesh);
    assert_eq!(
        deficit_on_a_mesh, surplus_on_a_mesh,
        "too many offsets and too few are one rule in two directions"
    );

    // A cage target: the count against the grid the binding itself declares.
    let deficit_on_a_grid = refused_fixture("rigged:cage-binding-count");
    let surplus_on_a_grid = derive_json("cage-binding-count-surplus", |doc| {
        let index = deformation_binding_on(doc, "cage");
        push_one_offset(&mut doc["bindings"][index]);
    });
    let surplus_on_a_grid = refused_both_ways("a surplus against a grid", &surplus_on_a_grid);
    assert_eq!(
        deficit_on_a_grid, surplus_on_a_grid,
        "too many offsets and too few are one rule in two directions"
    );
}

/// DEG-5 — a count that disagrees with a **mesh** is staleness, and a count
/// that disagrees with the binding's **own grid** is malformed.
///
/// The pairing `VAL-5`/`VAL-9` has for a mesh, carried into the surplus
/// direction and onto a cage. `format.md` is explicit that a cage binding
/// whose value count disagrees with its own `grid` is a file contradicting
/// itself rather than a rig whose subject moved — so the stale mark cannot
/// rescue it, where on a mesh it must.
///
/// A build that reached for the stale mark first would accept the second half
/// and keep a binding whose offsets outnumber the points they index.
#[test]
fn deg_5_a_stale_mark_rescues_a_mesh_mismatch_and_never_a_grid_one() {
    let stale = serde_json::Value::Bool(true);

    let surplus_marked_stale = derive_json("binding-count-surplus-stale", |doc| {
        let index = deformation_binding_on(doc, "part");
        push_one_offset(&mut doc["bindings"][index]);
        doc["bindings"][index]["stale"] = stale.clone();
    });
    assert!(
        load(&surplus_marked_stale).is_ok() && validate_file(&surplus_marked_stale).is_ok(),
        "a mesh that lost vertices leaves a binding with too many offsets, and \
         marked stale that is the valid case VAL-9 defines"
    );

    for (label, edit) in [
        (
            "a surplus against a grid, marked stale",
            &push_one_offset as &dyn Fn(&mut serde_json::Value),
        ),
        ("a deficit against a grid, marked stale", &pop_one_offset),
    ] {
        let derived = derive_json(label, |doc| {
            let index = deformation_binding_on(doc, "cage");
            edit(&mut doc["bindings"][index]);
            doc["bindings"][index]["stale"] = stale.clone();
        });
        assert!(
            load(&derived).is_err() && validate_file(&derived).is_err(),
            "{label} is a file contradicting itself, which the stale mark does \
             not make legal"
        );
    }
}

/// DEG-5 — the count rule is the validator's, so it fires standalone as much
/// as through the loader, and on a file nothing has loaded.
///
/// `refused_both_ways` carries this for every case above; this is the row that
/// says so out loud, because *checked before any index is taken* is what the
/// criterion is for and a check reachable only from the loader is a check an
/// embedder can skip.
#[test]
fn deg_5_the_count_rule_fires_standalone() {
    for name in [
        "rigged:binding-count-mismatch-unmarked",
        "rigged:cage-binding-count",
    ] {
        assert!(
            validate_file(&fixture(name)).is_err(),
            "{name} is refused without the loader"
        );
    }
}

/// DEG-5 — a `joint` binding's stored value count against the joint it names.
///
/// The third target kind. A `joint` binding stores an angle and, where the
/// author drives one, a length scale — one entry per keypoint of its
/// parameter — so the count rule has a target on this kind too, in both
/// directions.
#[test]
#[ignore = "needs rigged:joint-binding-count-surplus and …-deficit — see DEG-5"]
fn deg_5_a_joint_binding_value_count_is_refused_in_both_directions() {
    let deficit = refused_fixture("rigged:joint-binding-count-deficit");
    let surplus = refused_fixture("rigged:joint-binding-count-surplus");
    assert_eq!(
        deficit, surplus,
        "too many entries and too few are one rule in two directions"
    );
}
