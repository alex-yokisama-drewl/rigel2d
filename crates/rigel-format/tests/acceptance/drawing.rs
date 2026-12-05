//! Section T — opacity, blend mode and masks are stored data.
//!
//! Plus the rows the rest of the document gained with them: `VAL-34` … `VAL-37`
//! in section H, `LIM-10` in section J and `MSG-3` in section G. They sit here
//! rather than beside their neighbours because every one of them is about the
//! three members format 3.2 added, and a reader checking the criteria against
//! the suite wants them in one place.
//!
//! **What a blend mode does to pixels is not here.** That is the render stage's,
//! in `docs/requirements/platform-acceptance.md`. This module is the file: what
//! is stored, what is refused, what survives a round trip, and what a later
//! version's token does to a load.
//!
//! # Where these came from
//!
//! The criteria were written design-blind in task 2 of
//! `docs/wip/s4e-opacity-blend-and-masks.md`; the tests were not — no
//! `acceptance-planner` run produced them, and task 3 wrote them from the
//! criteria text. That is a departure from `.claude/rules/testing.md`'s
//! separation and it is reported in the feature document's handoff rather than
//! papered over here. Every assertion below is the criterion's own words turned
//! into code, and where a criterion could not be satisfied as written the
//! comment says so instead of the test quietly asserting something weaker.

use rigel_format::{
    BindingKind, BindingValues, BlendMode, Id, LimitKind, Mask, NodeBody, Rejection, Rule,
    declared_limit, load, save, validate,
};

use crate::support::{assert_rejected_naming, bytes, fixture, json_node, puppet_json, scratch};

/// The nodes `rigged` carries that this module names.
///
/// Spelled here rather than reached by searching for a key, because the
/// criteria are about *which node carries which pair* — `OPA-1`'s wrong build
/// is one that holds a single opacity per puppet, and a test that found the
/// node by looking for an `opacity` key could not see it.
const ROOT: u64 = 10;
const FACE: u64 = 12;
const HAIR: u64 = 13;
const HAIR_BACK: u64 = 16;
const FACE_MASK: u64 = 17;
const HIGHLIGHT: u64 = 18;
const MOUTH_OPEN: u64 = 31;
const OPACITY_BINDING: u64 = 57;

fn puppet(name: &str) -> rigel_format::Puppet {
    load(&fixture(name))
        .unwrap_or_else(|e| panic!("{name} is valid and must load: {e}"))
        .puppet
}

fn round_trip(name: &str, label: &str) -> rigel_format::Puppet {
    let subject = puppet(name);
    let dir = scratch(label);
    let written = dir.join("round-trip.rigel2d");
    save(&subject, &written).unwrap_or_else(|e| panic!("{name} saves: {e:?}"));
    load(&written)
        .unwrap_or_else(|e| panic!("what we wrote loads: {e}"))
        .puppet
}

/// The bytes a fixture saves to, and the parsed structure entry beside them.
fn saved(name: &str, label: &str) -> (Vec<u8>, serde_json::Value) {
    let subject = puppet(name);
    let dir = scratch(label);
    let written = dir.join("saved.rigel2d");
    save(&subject, &written).unwrap_or_else(|e| panic!("{name} saves: {e:?}"));
    (bytes(&written), puppet_json(&written))
}

fn node_of(puppet: &rigel_format::Puppet, id: u64) -> &rigel_format::Node {
    puppet
        .nodes
        .iter()
        .find(|node| node.id == Id(id))
        .unwrap_or_else(|| panic!("the fixture carries node {id}"))
}

/// OPA-1 — an opacity and a blend mode are stored **per node**, on a part and
/// on a composite.
///
/// The fixture gives no two nodes the same pair, so a build holding one opacity
/// or one blend mode per puppet has nowhere to put what the file carries.
#[test]
fn opa_1_an_opacity_and_a_blend_mode_are_stored_per_node() {
    let before = puppet("rigged");
    let after = round_trip("rigged", "opa-1");

    for subject in [&before, &after] {
        let part = node_of(subject, FACE);
        let composite = node_of(subject, ROOT);
        assert!(
            matches!(part.body, NodeBody::Part(_)),
            "the opacity below one sits on a part"
        );
        assert!(
            matches!(composite.body, NodeBody::Composite(_)),
            "the other opacity sits on the root composite"
        );

        let (part_opacity, composite_opacity) = (
            part.body.opacity().expect("a part carries an opacity"),
            composite
                .body
                .opacity()
                .expect("a composite carries an opacity"),
        );
        assert!(part_opacity < 1.0, "the part's opacity is below one");
        assert_ne!(
            part_opacity, composite_opacity,
            "the two nodes carry different opacities, so a build holding one per \
             puppet has nowhere to put the second"
        );
        assert_eq!(part.body.blend_mode(), Some(&BlendMode::Multiply));
        assert_eq!(composite.body.blend_mode(), Some(&BlendMode::Screen));
    }

    assert_eq!(
        node_of(&before, FACE).body.opacity(),
        node_of(&after, FACE).body.opacity(),
        "each value is still against its own node after load, save, load"
    );
    assert_eq!(
        node_of(&before, ROOT).body.opacity(),
        node_of(&after, ROOT).body.opacity(),
        "each value is still against its own node after load, save, load"
    );
}

/// OPA-2 — absence is the stored form of the default, and no flag sits beside
/// it.
///
/// A part carrying neither field loads fully opaque and `normal`; and
/// `rigged:defaults-written-out`, which spells all three out, loads to a state
/// **indistinguishable** from the absent form. There is no third *unset* state
/// to reach: the stored form is a value, and the type carries no flag beside it
/// — which is the assertion, since a build with a presence flag could not make
/// the two puppets compare equal.
#[test]
fn opa_2_absence_is_the_stored_form_of_the_default() {
    let plain = puppet("rigged");
    let back = node_of(&plain, HAIR_BACK);
    assert_eq!(
        back.body.opacity(),
        Some(1.0),
        "a part carrying no opacity is fully opaque"
    );
    assert_eq!(
        back.body.blend_mode(),
        Some(&BlendMode::Normal),
        "a part carrying no blend mode is normal"
    );
    assert!(
        json_node(&puppet_json(&fixture("rigged")), HAIR_BACK)
            .get("opacity")
            .is_none(),
        "the fixture really does carry neither field on that node"
    );

    let written_out = puppet("rigged:defaults-written-out");
    assert_eq!(
        written_out, plain,
        "a default written out and a default absent load to one state"
    );
}

/// OPA-3 — the writer omits a field at its default; the reader accepts one
/// written out.
///
/// **This asymmetry is the design.** A row asserting the writer emits a
/// default-valued field would assert the opposite of *the reader accepts more
/// than the writer emits*.
#[test]
fn opa_3_the_writer_omits_a_default_and_the_reader_accepts_one() {
    let (written_out_bytes, doc) = saved("rigged:defaults-written-out", "opa-3-written-out");
    let (absent_bytes, _) = saved("rigged", "opa-3-absent");

    let back = json_node(&doc, HAIR_BACK);
    assert!(
        back.get("opacity").is_none(),
        "an opacity at its default is not written: {back}"
    );
    assert!(
        back.get("blend_mode").is_none(),
        "a blend mode at its default is not written: {back}"
    );
    let hair = json_node(&doc, HAIR);
    for entry in hair["masks"].as_array().expect("a masks array") {
        assert!(
            entry.get("invert").is_none(),
            "an uninverted mask is not written as invert: false: {entry}"
        );
    }

    assert_eq!(
        written_out_bytes, absent_bytes,
        "one puppet has one canonical file, whichever of the two spellings it \
         arrived in"
    );
}

/// OPA-4 — neither field sits on a kind that draws nothing of its own.
///
/// **Which rule fires is deliberately not asserted**: `docs/format.md` states
/// the restriction in prose and the criterion says the catalogue's
/// *rejected-by-a-different-rule* check has nothing to check against. What is
/// asserted is the criterion's own words — a rejection naming a rule and an
/// identifier.
#[test]
fn opa_4_neither_field_sits_on_a_kind_that_draws_nothing() {
    for name in [
        "rigged:opacity-on-a-cage",
        "rigged:blend-mode-on-a-chain-deformer",
        "rigged:opacity-on-a-physics-node",
    ] {
        let rejection = load(&fixture(name))
            .err()
            .unwrap_or_else(|| panic!("{name} carries a defect and must be refused"));
        assert!(
            !rejection.rule_name().is_empty(),
            "{name}'s rejection names a rule"
        );
        assert!(
            !rejection.offenders().is_empty(),
            "{name}'s rejection names an offending identifier"
        );
    }
}

/// OPA-5 — an `opacity` binding targets a node that draws, and carries one
/// opacity per keypoint.
///
/// **What this does not assert is what the binding's value means** against the
/// node's stored opacity. Nothing in this subsystem composes one; that is the
/// evaluation task's, and `docs/evaluation.md` stage 4 is where the rule lives.
#[test]
fn opa_5_an_opacity_binding_targets_a_node_that_draws() {
    let after = round_trip("rigged", "opa-5");
    let binding = after
        .bindings
        .iter()
        .find(|binding| binding.id == Id(OPACITY_BINDING))
        .expect("rigged carries an opacity binding");

    assert_eq!(binding.kind, BindingKind::Opacity);
    assert_eq!(binding.parameter, Id(MOUTH_OPEN));
    assert_eq!(binding.target, Id(HIGHLIGHT));
    let BindingValues::Opacity(values) = &binding.values else {
        panic!(
            "an opacity binding stores opacities, not {:?}",
            binding.values
        )
    };
    assert_eq!(values, &vec![1.0, 0.4], "the values survive the round trip");

    let parameter = after
        .parameters
        .iter()
        .find(|parameter| parameter.id == binding.parameter)
        .expect("the binding names a parameter of this puppet");
    assert_eq!(
        values.len(),
        parameter.keypoints.len(),
        "one value per keypoint of the parameter it reads"
    );
    assert!(
        matches!(node_of(&after, HIGHLIGHT).body, NodeBody::Part(_)),
        "its target is a node that draws"
    );

    assert_rejected_naming(
        "rigged:opacity-binding-on-a-cage",
        Rule::BindingTargetKindAdmits,
    );
    assert_rejected_naming(
        "rigged:opacity-binding-values-too-many",
        Rule::BindingValueCountAgreesWithStaleMark,
    );
}

/// MASK-1 — a node carries an **array** of masks, and the array holds more than
/// one.
///
/// Every one-mask fixture in the catalogue reads back correctly from a build
/// that keeps one mask per node — the shape the format carried before 3.2 —
/// which is why this row needs a fixture carrying two.
#[test]
fn mask_1_a_node_carries_an_array_of_masks() {
    let after = round_trip("rigged:masked-pair", "mask-1");
    let masked = node_of(&after, HAIR);
    assert_eq!(
        masked.body.masks(),
        &[
            Mask {
                source: Id(HAIR_BACK),
                invert: true,
            },
            Mask {
                source: Id(FACE_MASK),
                invert: false,
            },
        ],
        "both entries survive with their source and their invert, against the \
         right entry"
    );
    for source in [HAIR_BACK, FACE_MASK] {
        assert!(
            node_of(&after, source).body.masks().is_empty(),
            "the node carrying the masks is the masked one, not either source"
        );
    }
}

/// MASK-2 — `invert` is written only when true, and its absence means not
/// inverted.
///
/// The one field 3.2 added where a boolean makes *absent* and *false* look like
/// different things.
#[test]
fn mask_2_invert_is_written_only_when_true() {
    let (_, doc) = saved("rigged:masked-pair", "mask-2");
    let entries = json_node(&doc, HAIR)["masks"]
        .as_array()
        .expect("a masks array")
        .clone();
    for entry in &entries {
        let source = entry["source"].as_u64().expect("a source");
        match source {
            HAIR_BACK => assert_eq!(
                entry.get("invert").and_then(serde_json::Value::as_bool),
                Some(true),
                "the inverted entry carries invert"
            ),
            FACE_MASK => assert!(
                entry.get("invert").is_none(),
                "the uninverted entry carries no invert"
            ),
            other => panic!("an unexpected mask source {other}"),
        }
    }

    let written_out = puppet("rigged:defaults-written-out");
    assert_eq!(
        node_of(&written_out, HAIR).body.masks(),
        &[Mask {
            source: Id(FACE_MASK),
            invert: false,
        }],
        "invert: false loads as not inverted"
    );
    let (_, doc) = saved("rigged:defaults-written-out", "mask-2-written-out");
    for entry in json_node(&doc, HAIR)["masks"]
        .as_array()
        .expect("a masks array")
    {
        assert!(
            entry.get("invert").is_none(),
            "and saves without the field: {entry}"
        );
    }
}

/// MASK-3 — the array sorts by `source`, and a reordering is not a different
/// puppet.
///
/// The pair is authored in **each** of the two orders. `rigged:masked-pair`
/// carries the order that is not `source` order and
/// `rigged:masked-pair-sorted` carries the one that is; the corpus is files
/// rather than a builder a test can call, which is why the second order is a
/// second file.
#[test]
fn mask_3_the_array_sorts_by_source() {
    let authored = puppet("rigged:masked-pair");
    let sorted = puppet("rigged:masked-pair-sorted");
    assert_eq!(
        authored, sorted,
        "two orders of a unioning collection are one puppet"
    );

    let (authored_bytes, doc) = saved("rigged:masked-pair", "mask-3-authored");
    let (sorted_bytes, _) = saved("rigged:masked-pair-sorted", "mask-3-sorted");
    assert_eq!(
        authored_bytes, sorted_bytes,
        "both save to the same bytes, so the authored order does not survive"
    );

    let sources: Vec<u64> = json_node(&doc, HAIR)["masks"]
        .as_array()
        .expect("a masks array")
        .iter()
        .map(|entry| entry["source"].as_u64().expect("a source"))
        .collect();
    let mut ascending = sources.clone();
    ascending.sort_unstable();
    assert_eq!(
        sources, ascending,
        "the bytes carry the entries in source order"
    );
}

/// MASK-4 — what may mask is narrower than what may be masked.
///
/// Both halves in one test, because a build that got the asymmetry backwards
/// passes either half alone.
#[test]
fn mask_4_what_may_mask_is_narrower_than_what_may_be_masked() {
    // A composite may be masked. `rigged`'s root carries no mask of its own, so
    // the masked composite is built here and put through the same gate a file
    // meets: the validator, then a save, then a load.
    let mut subject = puppet("rigged");
    let root = subject
        .nodes
        .iter_mut()
        .find(|node| node.id == Id(ROOT))
        .expect("the root");
    root.body
        .masks_mut()
        .expect("a composite carries masks")
        .push(Mask {
            source: Id(FACE_MASK),
            invert: false,
        });
    validate(&subject).expect("a masked composite is valid");
    let dir = scratch("mask-4");
    let written = dir.join("masked-composite.rigel2d");
    save(&subject, &written).expect("it saves");
    let reloaded = load(&written).expect("it loads").puppet;
    assert_eq!(
        node_of(&reloaded, ROOT).body.masks(),
        &[Mask {
            source: Id(FACE_MASK),
            invert: false,
        }],
        "a composite loads with the mask it carries"
    );

    // And what may not mask.
    for name in [
        "rigged:mask-source-is-a-composite",
        "rigged:mask-source-is-a-cage",
        "rigged:mask-source-is-self",
        "rigged:mask-source-missing",
    ] {
        assert_rejected_naming(name, Rule::MaskSourceIsAPart);
    }
}

/// MASK-5 — a node's masks name distinct sources.
///
/// The second fixture is the one worth having: the two entries differ only in
/// `invert`, which a build deduplicating on the whole entry accepts and then
/// resolves by read order.
#[test]
fn mask_5_a_nodes_masks_name_distinct_sources() {
    for name in [
        "rigged:mask-duplicate-source",
        "rigged:mask-duplicate-source-differing-invert",
    ] {
        assert_rejected_naming(name, Rule::MaskSourcesDistinct);
    }
}

/// MASK-6 — a 3.1 file's single `mask` reads as a one-entry uninverted array,
/// and is **not refused**.
///
/// What holds it apart from `superseded-blend-duration`, a break `VER-7`
/// refuses by name: 3.2 is a minor, and this is a field the reader still
/// accepts.
#[test]
fn mask_6_an_earlier_minors_single_mask_reads_as_a_one_entry_array() {
    let name = "rigged:single-mask-3.1";
    let loaded = load(&fixture(name)).unwrap_or_else(|e| {
        panic!("{name} is a file every 3.1 build could write and must not be refused: {e}")
    });
    let subject = loaded.puppet;

    assert_eq!(
        node_of(&subject, HAIR).body.masks(),
        &[Mask {
            source: Id(FACE_MASK),
            invert: false,
        }],
        "the single field reads as one uninverted entry naming the same part"
    );

    let dir = scratch("mask-6");
    let written = dir.join("upgraded.rigel2d");
    save(&subject, &written).expect("it saves");
    let doc = puppet_json(&written);
    let hair = json_node(&doc, HAIR);
    assert!(hair.get("masks").is_some(), "saving emits masks: {hair}");
    assert!(hair.get("mask").is_none(), "and no mask: {hair}");

    let reloaded = load(&written).expect("what we wrote loads").puppet;
    assert_eq!(
        reloaded.nodes, subject.nodes,
        "loading the saved file gives the same state"
    );
}

/// UNF-2 — an unfamiliar `blend_mode` in a later-version file loads, is inert
/// as though the field were absent, and is reported.
///
/// **Inert is tested by removal**, as `EXT-7` tests it. The control is the same
/// puppet with the field deleted, which here is `rigged` with the face's own
/// blend mode taken off: what the comparison establishes is that the unfamiliar
/// token changed that one field and nothing else — no entity gained or lost, no
/// geometry moved, no draw order changed.
///
/// **The warning is the one thing removal does not reproduce** and is asserted
/// separately, at `MSG-3`. The drawn half is `platform-acceptance.md`'s.
#[test]
fn unf_2_an_unfamiliar_blend_mode_loads_and_is_inert() {
    let name = "rigged:future-minor-blend-unfamiliar";
    let loaded = load(&fixture(name))
        .unwrap_or_else(|e| panic!("a later minor licenses the token, so {name} must open: {e}"));
    let mut subject = loaded.puppet;
    assert_eq!(
        node_of(&subject, FACE).body.blend_mode(),
        Some(&BlendMode::Unfamiliar(String::from("overlay"))),
        "the token is carried verbatim"
    );

    // Written back verbatim.
    let dir = scratch("unf-2");
    let written = dir.join("round-trip.rigel2d");
    save(&subject, &written).expect("it saves");
    assert_eq!(
        json_node(&puppet_json(&written), FACE)["blend_mode"],
        serde_json::json!("overlay"),
        "the token is written back verbatim"
    );

    // Inert by removal: the control is the same puppet with the field deleted.
    let mut control = puppet("rigged");
    for subject in [&mut subject, &mut control] {
        subject.declared_version = None;
        let face = subject
            .nodes
            .iter_mut()
            .find(|node| node.id == Id(FACE))
            .expect("the face part");
        if let NodeBody::Part(part) = &mut face.body {
            part.blend_mode = BlendMode::Normal;
        }
    }
    assert_eq!(
        subject.identifiers(),
        control.identifiers(),
        "no reported entity differs"
    );
    assert_eq!(
        subject.nodes.iter().map(|n| n.id).collect::<Vec<_>>(),
        control.nodes.iter().map(|n| n.id).collect::<Vec<_>>(),
        "draw order is unchanged"
    );
    assert_eq!(
        subject, control,
        "with the field removed the two puppets are one, so the token touched \
         nothing else"
    );
}

/// MSG-3 — the load outcome **names the part** carrying the unfamiliar
/// `blend_mode`, and reads as a warning rather than as an error.
#[test]
fn msg_3_an_unfamiliar_blend_mode_is_reported_naming_the_part() {
    let name = "rigged:future-minor-blend-unfamiliar";
    let loaded = load(&fixture(name)).expect("it opens");
    let said = loaded.report.warnings.join("\n");
    assert!(
        said.contains(&FACE.to_string()),
        "the report names the part carrying the token: {said:?}"
    );
    assert!(
        said.contains("overlay"),
        "and the token itself, so neither is a bare count: {said:?}"
    );
}

/// VAL-34 — an `opacity` is finite, at or above zero and at or below one.
///
/// Refused rather than clamped. The **finite** half is `numbers-finite`'s, as a
/// cage extent's is: a non-finite opacity and an out-of-range one are different
/// defects, and a rejection names one.
#[test]
fn val_34_an_opacity_is_finite_and_within_zero_and_one() {
    assert_rejected_naming("rigged:opacity-nonfinite", Rule::NumbersFinite);
    for name in ["rigged:opacity-above-one", "rigged:opacity-below-zero"] {
        assert_rejected_naming(name, Rule::OpacityWithinRange);
        let subject = load(&fixture(name));
        assert!(
            subject.is_err(),
            "{name} is refused rather than clamped on load"
        );
    }
}

/// VAL-35 — a `blend_mode` names one of the tokens the declared version lists,
/// at the **current** version, where a writer had the whole list.
///
/// The later-declared-version counterpart is licensed and is `UNF-2`; the pair
/// is `VAL-20`'s differential shape on a new field, and the two fixtures carry
/// the same token.
#[test]
fn val_35_a_blend_mode_is_known_at_the_current_version() {
    assert_rejected_naming("rigged:blend-mode-unfamiliar", Rule::EnumeratedValueKnown);

    let refused = json_node(&puppet_json(&fixture("rigged:blend-mode-unfamiliar")), FACE);
    let accepted = json_node(
        &puppet_json(&fixture("rigged:future-minor-blend-unfamiliar")),
        FACE,
    );
    assert_eq!(
        refused["blend_mode"], accepted["blend_mode"],
        "the same token either side of the version gate, so what differs is the \
         declared version and nothing else"
    );
}

/// VAL-36 — every mask's `source` resolves to a part, and never to the node
/// carrying the mask.
#[test]
fn val_36_a_masks_source_is_a_part_and_not_the_node_carrying_it() {
    for name in [
        "rigged:mask-source-is-a-composite",
        "rigged:mask-source-is-a-cage",
        "rigged:mask-source-is-self",
        "rigged:mask-source-missing",
    ] {
        assert_rejected_naming(name, Rule::MaskSourceIsAPart);
    }
}

/// VAL-37 — no two of a node's masks name the same `source`.
#[test]
fn val_37_a_nodes_masks_name_distinct_sources() {
    for name in [
        "rigged:mask-duplicate-source",
        "rigged:mask-duplicate-source-differing-invert",
    ] {
        assert_rejected_naming(name, Rule::MaskSourcesDistinct);
    }
}

/// LIM-10 — masks are bounded per node and in aggregate, and the per-node limit
/// is the one that names the node.
///
/// **The aggregate's just-over fixture is owed.** A puppet inside the per-node
/// figure on every node and over the aggregate is a generated artifact of
/// hundreds of parts, which `LIM-10` licenses sitting in the completeness
/// walk's `OWED` table meanwhile — `tests/limits_completeness.rs` is where that
/// debt is carried, and this test asserts the half that has a fixture plus that
/// the aggregate is declared and binds.
#[test]
fn lim_10_masks_are_bounded_per_node_and_in_aggregate() {
    let name = "rigged:masks-over-node-limit";
    let per_node = declared_limit(LimitKind::MaskCountPerNode).expect("a declared figure");
    let aggregate = declared_limit(LimitKind::TotalMaskCount).expect("a declared figure");

    let rejection = load(&fixture(name))
        .err()
        .unwrap_or_else(|| panic!("{name} sits over the per-node limit and must be refused"));
    match &rejection {
        Rejection::LimitExceeded {
            limit,
            declared,
            detail,
        } => {
            assert_eq!(
                *limit,
                LimitKind::MaskCountPerNode,
                "refused by the per-node limit and not by a neighbour"
            );
            assert_eq!(
                *declared, per_node,
                "the figure reported is the one declared"
            );
            assert!(
                detail.contains(&HAIR.to_string()),
                "the rejection names the node, which is why the per-node limit \
                 stands beside the aggregate: {detail}"
            );
        }
        other => panic!("{name} was refused as {other:?} rather than as a limit"),
    }

    // The aggregate exists and bounds what the per-node figure does not: a
    // per-node figure multiplied by a node count permits a quantity no per-node
    // limit describes.
    let nodes = declared_limit(LimitKind::NodeCount).expect("a declared figure");
    assert!(
        aggregate < per_node.saturating_mul(nodes),
        "the aggregate binds tighter than the product the per-node figure permits"
    );
}
