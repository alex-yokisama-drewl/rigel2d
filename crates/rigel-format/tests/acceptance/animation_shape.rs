//! Section R — the **format half**: per-segment interpolation, an animation's
//! end behaviour, its triggers, and a parameter's stored order and `mappable`
//! flag.
//!
//! Written from `docs/requirements/puppet-acceptance.md` section R and
//! `docs/format.md` by `acceptance-planner`, for subsystem S2b, **without sight
//! of `decode.rs`, `validate.rs`, `save.rs`, `load.rs`, `json.rs` or
//! `archive.rs`**. These assert what the requirement asks for, not what the
//! reader happens to do.
//!
//! # What is here and what is not
//!
//! S2b **stores and restores; it does not compute**. Every criterion in section
//! R that needs a curve sampled, a sum composed, a clamp applied or a trigger
//! dispatched is **S4's**, and the ones split between the two say so where they
//! are implemented here. In particular `ADD-*`, `CLAMP-*`, `INTERP-1`,
//! `INTERP-5`, `END-1`, `END-2`, `END-3`, `LOST-1`, `LONG-*` and `MAP-2` are
//! not here at all.
//!
//! `ORD-1`'s *Live's mapping list presents the parameters in it* and `MAP-1`'s
//! *the targets Live offers* are **Live's**, and Live does not exist. What a
//! file can answer is asserted; what an application must do with it is named in
//! the test that carries the other half.
//!
//! # Every rejection here names its rule
//!
//! [`crate::support::assert_rejected_naming`] pins a rejection to the rule it
//! must name, which is what makes a one-defect corpus worth having, and every
//! defect fixture in this module is asserted through it.
//!
//! Six of them were not when this file was written: no `Rule` variant existed
//! for an absent end behaviour, a mode on a last keyframe, a duplicated trigger
//! event or any of the three Bézier control-point defects, and inventing a name
//! would have been designing the validator from the test. The variants exist
//! now, so the weaker form is gone — and why it had to go is on this branch's
//! own record: `a_mode_on_the_last_keyframe_opens_no_segment_and_is_refused`
//! passed before the rule landed, because its fixture was refused for
//! `unmarked-data [interpolation]`, which is the wrong reason entirely. *Some
//! rejection* cannot tell a rule from its neighbour.
//!
//! The standalone validator's verdict is **not** re-asserted fixture by fixture
//! here. `VAL-13` in `validation.rs` holds `validate_file` against `load` over
//! **every** row of the catalogue, which is the stronger claim and already
//! covers each fixture named below.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use rigel_format::{
    Animation, Basis, EndBehaviour, Id, Interpolation, Keyframe, LimitKind, NodeBody, Parameter,
    PreservedMembers, Puppet, Rejection, Rule, Track, Trigger, declared_limit, limits::FIGURES,
    load, save, validate, validate_file,
};

use crate::counting::peak_bytes;
use crate::support::{
    Expect, assert_rejected_naming, bytes, catalogue, fixture, puppet_json, scratch,
};

// ---------------------------------------------------------------- scaffolding

fn puppet(name: &str) -> Puppet {
    load(&fixture(name))
        .unwrap_or_else(|e| panic!("{name} is valid and must load: {e}"))
        .puppet
}

/// Saves a puppet into a scratch directory of its own and returns the path.
fn save_to(subject: &Puppet, label: &str) -> std::path::PathBuf {
    let dir = scratch(label);
    let written = dir.join("written.rigel2d");
    save(subject, &written).unwrap_or_else(|e| panic!("{label} saves: {e:?}"));
    written
}

fn round_trip(name: &str, label: &str) -> Puppet {
    let written = save_to(&puppet(name), label);
    load(&written)
        .unwrap_or_else(|e| panic!("what we wrote loads: {e}"))
        .puppet
}

/// The one animation of a puppet carrying triggers.
fn triggered_animation(subject: &Puppet) -> &Animation {
    subject
        .animations
        .iter()
        .find(|a| !a.triggers.is_empty())
        .expect("the fixture carries an animation with triggers")
}

/// The track in this puppet whose segments do not all interpolate the same way.
///
/// Found by shape rather than by identifier, so the corpus can be regenerated
/// without this test quietly ceasing to find the material it is about.
fn mixed_track(subject: &Puppet) -> &Track {
    subject
        .animations
        .iter()
        .flat_map(|a| &a.tracks)
        .find(|t| {
            t.keyframes
                .iter()
                .map(|k| &k.interpolation)
                .collect::<HashSet<_>>()
                .len()
                > 1
        })
        .expect("the fixture carries a track mixing interpolation modes")
}

/// Every keyframe object anywhere in a parsed `puppet.json`.
fn json_keyframes(doc: &serde_json::Value) -> Vec<serde_json::Value> {
    doc["animations"]
        .as_array()
        .expect("an animations array")
        .iter()
        .flat_map(|a| a["tracks"].as_array().expect("a tracks array"))
        .flat_map(|t| t["keyframes"].as_array().expect("a keyframes array"))
        .cloned()
        .collect()
}

/// Every trigger object anywhere in a parsed `puppet.json`.
fn json_triggers(doc: &serde_json::Value) -> Vec<serde_json::Value> {
    doc["animations"]
        .as_array()
        .expect("an animations array")
        .iter()
        .filter_map(|a| a.get("triggers"))
        .flat_map(|t| t.as_array().expect("triggers is an array"))
        .cloned()
        .collect()
}

/// Every reference a puppet stores, as a set of triples, so that *nothing
/// moved* can be asserted over all of them at once rather than field by field.
fn references(subject: &Puppet) -> BTreeSet<(&'static str, u64, u64)> {
    let mut out = BTreeSet::new();
    out.insert(("root", subject.id.0, subject.root.0));
    for node in &subject.nodes {
        out.insert(("node.parent", node.id.0, node.parent.0));
        match &node.body {
            NodeBody::Part(part) => {
                out.insert(("part.texture", node.id.0, part.texture.0));
            }
            NodeBody::Physics(physics) => {
                out.insert(("physics.output", node.id.0, physics.output.0));
            }
            _ => {}
        }
        // A node's masks, which are references and which a composite carries
        // as well as a part since format 3.2.
        for mask in node.body.masks() {
            out.insert(("node.mask", node.id.0, mask.source.0));
        }
    }
    for binding in &subject.bindings {
        out.insert(("binding.parameter", binding.id.0, binding.parameter.0));
        out.insert(("binding.target", binding.id.0, binding.target.0));
    }
    for mapping in &subject.channel_mappings {
        out.insert(("mapping.parameter", mapping.id.0, mapping.parameter.0));
    }
    for animation in &subject.animations {
        for track in &animation.tracks {
            out.insert(("track.parameter", track.id.0, track.parameter.0));
        }
    }
    out
}

/// Every identifier a puppet carries.
fn identifiers(subject: &Puppet) -> BTreeSet<u64> {
    let mut out: BTreeSet<u64> = BTreeSet::new();
    out.insert(subject.id.0);
    out.extend(subject.nodes.iter().map(|n| n.id.0));
    out.extend(subject.textures.iter().map(|t| t.id.0));
    out.extend(subject.bindings.iter().map(|b| b.id.0));
    out.extend(subject.channel_mappings.iter().map(|m| m.id.0));
    for parameter in &subject.parameters {
        out.insert(parameter.id.0);
        out.extend(parameter.keypoints.iter().map(|k| k.id.0));
    }
    for animation in &subject.animations {
        out.insert(animation.id.0);
        out.extend(animation.tracks.iter().map(|t| t.id.0));
    }
    out
}

/// The parameter a channel mapping feeds.
fn mapped_parameter(subject: &Puppet) -> &Parameter {
    let fed: BTreeSet<Id> = subject
        .channel_mappings
        .iter()
        .map(|m| m.parameter)
        .collect();
    subject
        .parameters
        .iter()
        .find(|p| fed.contains(&p.id))
        .expect("the fixture carries a channel mapping")
}

// ------------------------------------------------------------- interpolation

/// INTERP-2 — **a mode belongs to a segment, not a track.**
///
/// The half this subsystem owns: the modes **round-trip per segment**, and a
/// track whose segments are all linear **stores no mode anywhere**. *Each
/// segment evaluates under its own mode* needs a curve sampled and is S4's.
///
/// The storage rule is `docs/format.md`'s: the mode sits on the **earlier**
/// keyframe of its segment, the last keyframe carries none, and linear is the
/// absent form. The wrong build this catches is one mode per track, which
/// cannot express or import a track that mixes them.
#[test]
fn interp_2_modes_round_trip_per_segment_and_a_linear_track_stores_none() {
    let subject = puppet("rigged:mixed-interpolation");
    let track = mixed_track(&subject);

    let modes: Vec<&Interpolation> = track.keyframes.iter().map(|k| &k.interpolation).collect();
    assert_eq!(
        modes,
        vec![
            &Interpolation::Stepped,
            &Interpolation::InverseStepped,
            &Interpolation::Linear,
            &Interpolation::Bezier,
            &Interpolation::Bezier,
            &Interpolation::Linear,
        ],
        "one mode per segment, on the earlier keyframe of each"
    );
    let last = track.keyframes.last().expect("a last keyframe");
    assert_eq!(
        last.interpolation,
        Interpolation::Linear,
        "the last keyframe opens no segment and carries no mode — the absent form"
    );
    assert!(
        last.control_points.is_none(),
        "and no control points either"
    );
    for keyframe in &track.keyframes {
        assert_eq!(
            keyframe.control_points.is_some(),
            keyframe.interpolation == Interpolation::Bezier,
            "control points ride on the Bézier segments and on nothing else"
        );
    }

    // The same file carries an all-linear track, which must store no mode.
    let linear_track = subject
        .animations
        .iter()
        .flat_map(|a| &a.tracks)
        .find(|t| t.id != track.id)
        .expect("the fixture carries a second track");
    assert!(
        linear_track
            .keyframes
            .iter()
            .all(|k| k.interpolation == Interpolation::Linear),
        "the second track is all linear, or this asserts nothing"
    );

    let after = round_trip("rigged:mixed-interpolation", "interp-2");
    assert_eq!(
        subject.animations, after.animations,
        "every mode round-trips with its own segment"
    );
    assert_eq!(
        bytes(&fixture("rigged:mixed-interpolation")),
        bytes(&save_to(&subject, "interp-2-bytes")),
        "and a save of the unmodified puppet reproduces the file"
    );

    // `rigged` is the control: every segment in it is linear, so no keyframe
    // anywhere in the file stores a mode.
    for keyframe in json_keyframes(&puppet_json(&fixture("rigged"))) {
        assert!(
            keyframe.get("interpolation").is_none(),
            "an all-linear track stores no mode anywhere: {keyframe}"
        );
    }
    let written = save_to(&puppet("rigged"), "interp-2-linear");
    for keyframe in json_keyframes(&puppet_json(&written)) {
        assert!(
            keyframe.get("interpolation").is_none(),
            "and the writer stores none either — linear is the absent form"
        );
    }
}

/// INTERP-3, the **stored** half — a mode follows **its own segment**, keyed by
/// the keyframe that opens it rather than by position in the list.
///
/// The half over *every operation that inserts or deletes a keyframe* needs
/// editing operations that do not exist and is **Studio's**. What can be
/// asserted from the file alone is that the pairing of segment start time to
/// mode survives a round trip — a writer that emitted modes positionally from a
/// collection it had re-sorted would break this and pass `INTERP-2`'s sequence
/// check only by luck.
#[test]
fn interp_3_the_stored_half_pairs_each_mode_with_its_own_segment() {
    let before = puppet("rigged:mixed-interpolation");
    let after = round_trip("rigged:mixed-interpolation", "interp-3");

    let by_time = |subject: &Puppet| -> BTreeMap<String, String> {
        mixed_track(subject)
            .keyframes
            .iter()
            .map(|k| (format!("{:?}", k.time), format!("{:?}", k.interpolation)))
            .collect()
    };
    assert_eq!(
        by_time(&before),
        by_time(&after),
        "each mode is still on the keyframe that opens its own segment"
    );

    let controls = |subject: &Puppet| -> Vec<(String, String)> {
        mixed_track(subject)
            .keyframes
            .iter()
            .filter_map(|k| {
                k.control_points
                    .as_ref()
                    .map(|c| (format!("{:?}", k.time), format!("{c:?}")))
            })
            .collect()
    };
    assert_eq!(
        controls(&before),
        controls(&after),
        "and so are the control points of each Bézier segment"
    );
}

/// INTERP-4, the format half — **a parameter carries no interpolation field.**
///
/// Interpolation between a parameter's keypoints is linear only, so there is
/// nothing to store: the field exists on a keyframe and nowhere else. *A
/// binding evaluates linearly between keypoints, unaffected by any track's
/// modes* is evaluation's and is S4's. The wrong build lets a track's mode
/// setting leak to keypoint interpolation, which needs somewhere to be written
/// down first — this test is what removes that somewhere.
#[test]
fn interp_4_a_parameter_carries_no_interpolation_field() {
    for name in ["rigged", "rigged:mixed-interpolation"] {
        let doc = puppet_json(&fixture(name));
        for parameter in doc["parameters"].as_array().expect("a parameters array") {
            assert!(
                parameter.get("interpolation").is_none(),
                "{name}: a parameter carries no interpolation field"
            );
            for axis in parameter["axes"].as_array().expect("an axes array") {
                assert!(
                    axis.get("interpolation").is_none(),
                    "{name}: nor does one of its axes"
                );
            }
            for keypoint in parameter["keypoints"].as_array().expect("keypoints") {
                assert!(
                    keypoint.get("interpolation").is_none(),
                    "{name}: nor does one of its keypoints"
                );
            }
        }
    }
}

/// A Bézier segment's control points are validated: times inside the segment,
/// values finite, and a mode that needs them does not arrive without them.
///
/// **The two rules are gated differently and that is the point.** A control
/// *time* names the segment it must lie inside, so a keyframe declaring no
/// Bézier segment has no interval to be judged against. A control *value* is a
/// number this build reads whatever its keyframe declares, so the finiteness
/// rule reaches it unconditionally — which is what
/// `rigged:control-value-nonfinite-without-bezier` pins, and what a reader
/// checking control points only under the Bézier branch gets wrong.
///
/// Carries the `security` concern entry *a track's keyframe times are finite
/// and strictly ordered, its values finite and within its parameter's range,
/// and its blend durations finite and non-negative* — already enforced for the
/// keyframes themselves, and new for the control points.
///
/// **The interval is closed.** `docs/format.md` says control times *lie inside
/// the segment* and does not settle the endpoints; they must be admitted, or
/// the degenerate curve the corpus carries and `INTERP-5` sweeps is
/// inexpressible — there is no other way to produce the zero derivative. The
/// accepted half of this test is what pins that reading.
#[test]
fn a_bezier_segments_control_points_are_validated() {
    for (name, rule) in [
        (
            "rigged:bezier-without-control-points",
            Rule::BezierSegmentCarriesControlPoints,
        ),
        (
            "rigged:bezier-control-time-outside-segment",
            Rule::BezierControlTimeInsideSegment,
        ),
        (
            "rigged:bezier-control-value-nonfinite",
            Rule::BezierControlValueFinite,
        ),
        (
            "rigged:control-value-nonfinite-without-bezier",
            Rule::BezierControlValueFinite,
        ),
    ] {
        assert_rejected_naming(name, rule);
    }

    let subject = puppet("rigged:mixed-interpolation");
    let track = mixed_track(&subject);
    let degenerate = track
        .keyframes
        .iter()
        .find(|k| {
            k.control_points
                .as_ref()
                .is_some_and(|c| c[0].time == k.time && c[1].time == k.time)
        })
        .expect("the fixture carries a degenerate Bézier, both controls on the keyframe");
    let segment_end = track
        .keyframes
        .iter()
        .find(|k| k.time > degenerate.time)
        .expect("the degenerate segment has a later keyframe");
    for control in degenerate.control_points.as_ref().expect("control points") {
        assert!(
            control.time >= degenerate.time && control.time <= segment_end.time,
            "a control time lies in the closed interval of its segment"
        );
        assert!(
            control.value.iter().all(|v| v.is_finite()),
            "and every control value is finite"
        );
    }
    assert!(
        validate(&subject).is_ok(),
        "a control point sitting on a keyframe is admitted, or the degenerate curve \
         cannot be written at all"
    );
}

// -------------------------------------------------------------- end behaviour

/// END-4 — **end behaviour is not a type.**
///
/// `judgment` in the criteria, and the half of it a file can answer is
/// asserted: the puppet carries **no animation kind alongside the end
/// behaviour**, and a looping, a holding and a releasing animation are the same
/// entity with a different answer to one question — the same key set, differing
/// in that one member's value.
///
/// The wrong build gives an animation a `kind`, after which looping becomes a
/// species and a rigger has to choose it before authoring anything.
#[test]
fn end_4_end_behaviour_is_one_field_and_not_a_kind_of_animation() {
    // Everything `docs/format.md` defines on an animation, plus the extension
    // marker. Nothing here names a species of animation.
    const ANIMATION_KEYS: &[&str] = &["id", "name", "tracks", "end_behaviour", "triggers", "x"];

    let doc = puppet_json(&fixture("rigged:endings"));
    let animations = doc["animations"].as_array().expect("an animations array");
    let mut behaviours = BTreeSet::new();
    let mut shapes = BTreeSet::new();
    for animation in animations {
        let keys: BTreeSet<&str> = animation
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        for key in &keys {
            assert!(
                ANIMATION_KEYS.contains(key),
                "an animation carries {key:?}, which the format does not define for it"
            );
        }
        behaviours.insert(
            animation["end_behaviour"]
                .as_str()
                .expect("an end behaviour")
                .to_owned(),
        );
        shapes.insert(keys);
    }
    assert_eq!(
        behaviours.len(),
        3,
        "the fixture carries one animation per end behaviour"
    );
    assert_eq!(
        shapes.len(),
        1,
        "and they are one entity with one field differing, not three kinds: {shapes:?}"
    );
}

/// An animation's end behaviour is **always written**, round-trips, and its
/// absence is a defect.
///
/// `docs/format.md` states no default for the field, so the absent-when-default
/// rule does not reach it and a reader meeting it absent has nothing to fall
/// back on. The three values are `END-1`, `END-2` and `END-3`'s subject; what
/// is asserted here is only that the file carries them and gives them back.
#[test]
fn an_end_behaviour_is_always_written_and_round_trips() {
    let doc = puppet_json(&fixture("rigged"));
    for animation in doc["animations"].as_array().expect("an animations array") {
        assert!(
            animation.get("end_behaviour").is_some(),
            "a field with no stated default is always written, even in the base fixture"
        );
    }

    let subject = puppet("rigged:endings");
    let carried: HashSet<EndBehaviour> = subject
        .animations
        .iter()
        .map(|a| a.end_behaviour.clone())
        .collect();
    assert!(
        carried.contains(&EndBehaviour::Loop)
            && carried.contains(&EndBehaviour::Hold)
            && carried.contains(&EndBehaviour::Release),
        "all three behaviours the format defines are expressible: {carried:?}"
    );

    assert_eq!(
        subject.animations,
        round_trip("rigged:endings", "endings").animations,
        "and each round-trips with its own animation"
    );
    assert_eq!(
        bytes(&fixture("rigged:endings")),
        bytes(&save_to(&subject, "endings-bytes")),
        "byte-stably, through our writer"
    );

    assert_rejected_naming("rigged:end-behaviour-absent", Rule::EndBehaviourDeclared);
}

// ------------------------------------------------------------------ triggers

/// LOST-3 — **an event name nothing raises never fires and is not invalid.**
///
/// The format half: `rigged:triggered` **validates, loads and saves
/// byte-stably**, and nothing about the unraised name is reported as a defect.
/// *The animation behind it never starts* needs dispatch and is **S4's**.
///
/// The wrong build rejects the puppet for an event it has not heard of, so a
/// puppet made for a scene or a plugin the recipient lacks will not open.
#[test]
fn lost_3_an_event_name_nothing_raises_is_valid_and_saves_byte_stably() {
    let path = fixture("rigged:triggered");
    assert!(
        validate_file(&path).is_ok(),
        "the standalone validator accepts an event name it has never heard of"
    );
    let loaded = load(&path).expect("and so does the loader");
    let subject = &loaded.puppet;
    let animation = triggered_animation(subject);

    let events: Vec<&str> = animation
        .triggers
        .iter()
        .map(|t| t.event.as_str())
        .collect();
    assert_eq!(
        events.len(),
        3,
        "the fixture waits on three events: one raised on load, one for a lost \
         source, and one nothing raises"
    );
    assert_eq!(
        events.iter().collect::<BTreeSet<_>>().len(),
        events.len(),
        "each named once — one animation naming one event twice is invalid"
    );
    let unraised = events
        .iter()
        .find(|e| !["on_load", "source_lost"].contains(e))
        .expect("one name nothing raises");
    assert!(
        !loaded
            .report
            .warnings
            .iter()
            .any(|w| w.contains(unraised) || w.contains(&animation.name)),
        "nothing about the unraised name is reported as a defect"
    );
    assert!(
        validate(subject).is_ok(),
        "and it is not a validation failure at any version"
    );

    assert_eq!(
        subject.animations,
        round_trip("rigged:triggered", "lost-3").animations,
        "every trigger round-trips, the unraised one included"
    );
    assert_eq!(
        bytes(&path),
        bytes(&save_to(subject, "lost-3-bytes")),
        "and a save of the unmodified puppet reproduces the file"
    );
}

/// LOST-4, the **rejection** half — a trigger carrying any field beyond an
/// event name is **unmarked data** at the current version.
///
/// *A trigger starts exactly the animation it lives on* needs dispatch and is
/// **S4's**. The criterion names the rule — `EXT-2`'s shape — so it is pinned
/// here rather than left open.
///
/// Carries the `security` concern entry *a trigger is data selecting from a
/// set, and no field of it is evaluated*, and asserts **I1**: a condition, a
/// delay or a target is where a puppet would stop being data, and the shape is
/// what keeps it out.
#[test]
fn lost_4_a_trigger_carrying_more_than_an_event_name_is_unmarked_data() {
    assert_rejected_naming("rigged:trigger-extra-field", Rule::UnmarkedData);
    assert_rejected_naming("rigged:duplicate-trigger-event", Rule::TriggerEventsUnique);

    // The accepted half: an event name shaped like a condition is a **name**.
    // The set of names is open at every version, so this is an ordinary puppet
    // — and the string is carried verbatim, never parsed into the comparison it
    // looks like.
    let path = fixture("rigged:trigger-expression-shaped-event");
    assert!(
        validate_file(&path).is_ok(),
        "an unrecognised event name is never a validation failure, whatever its shape"
    );
    let subject = load(&path).expect("it loads").puppet;
    let event = &triggered_animation(&subject)
        .triggers
        .first()
        .expect("a trigger")
        .event;
    assert!(
        event.contains('>') && event.contains("and"),
        "the fixture carries an expression-shaped name, or this asserts nothing"
    );
    assert_eq!(
        bytes(&path),
        bytes(&save_to(&subject, "lost-4-bytes")),
        "and it is written back unchanged, as the string it is"
    );

    // No trigger in the corpus's accepted fixtures carries anything but an
    // event name. The surface has nowhere to put one; this is the same claim
    // read off the stored form, where a later field would first appear.
    for name in [
        "rigged:triggered",
        "rigged:trigger-expression-shaped-event",
        "rigged:triggers-unsorted",
    ] {
        for trigger in json_triggers(&puppet_json(&fixture(name))) {
            let keys: Vec<&String> = trigger.as_object().expect("an object").keys().collect();
            assert_eq!(
                keys,
                vec!["event"],
                "{name}: a trigger carries one thing — the name of the event it waits for"
            );
        }
    }
}

// ------------------------------------------------- an unfamiliar value, again

/// UNF-1, the format half — an unfamiliar value in a **later-version** file
/// **loads and is written back verbatim**.
///
/// The *equals the control puppet with that track deleted / with that animation
/// absent* halves need evaluation and are **S4's**; so does *even when its
/// trigger fires*. What a file can answer is that the token survives: a build
/// with no code for a value must carry it, and must not fall back to linear or
/// to loop, which is the guess the rule forbids.
///
/// Carries the `data` concern entry *every enumerated field declares what a
/// build that does not know its value does, and carries a fixture of one*: both
/// new enumerated fields have a pair of fixtures, one each side of the version
/// gate.
#[test]
fn unf_1_an_unfamiliar_mode_and_end_behaviour_load_and_are_written_back_verbatim() {
    let subject = puppet("rigged:future-minor-interpolation-unfamiliar");
    let token = subject
        .animations
        .iter()
        .flat_map(|a| &a.tracks)
        .flat_map(|t| &t.keyframes)
        .find_map(|k| match &k.interpolation {
            Interpolation::Unfamiliar(token) => Some(token.clone()),
            _ => None,
        })
        .expect("the unfamiliar mode loads, carrying its token");
    assert!(!token.is_empty(), "and the token is the file's, verbatim");
    let track = subject
        .animations
        .iter()
        .flat_map(|a| &a.tracks)
        .find(|t| {
            t.keyframes
                .iter()
                .any(|k| matches!(k.interpolation, Interpolation::Unfamiliar(_)))
        })
        .expect("the track carrying it");
    let at = track
        .keyframes
        .iter()
        .position(|k| matches!(k.interpolation, Interpolation::Unfamiliar(_)))
        .expect("its position");
    assert!(
        at > 0 && at + 1 < track.keyframes.len(),
        "the mode sits on a segment in the **middle** of the track, so a build \
         dropping only the segment can be told from one dropping the track"
    );

    let ending = puppet("rigged:future-minor-end-behaviour-unfamiliar");
    assert!(
        ending
            .animations
            .iter()
            .any(|a| matches!(a.end_behaviour, EndBehaviour::Unfamiliar(_))),
        "the unfamiliar end behaviour loads, carrying its token"
    );

    for (name, label) in [
        ("rigged:future-minor-interpolation-unfamiliar", "unf-1-mode"),
        ("rigged:future-minor-end-behaviour-unfamiliar", "unf-1-end"),
    ] {
        let loaded = puppet(name);
        assert_eq!(
            bytes(&fixture(name)),
            bytes(&save_to(&loaded, label)),
            "{name} is written back verbatim"
        );
    }
}

/// The same two tokens at the **current** version are invalid, which is the
/// gate the whole unfamiliar-value rule hangs on.
///
/// A writer at this version had the whole list and used something else, so a
/// typo and an addition are indistinguishable — the same argument that makes
/// unmarked data outside `x` invalid. The rule is the one `VAL-7` and `VAL-17`
/// already name for the polarity pair.
#[test]
fn an_unfamiliar_mode_or_ending_is_invalid_at_the_current_version() {
    assert_rejected_naming(
        "rigged:interpolation-value-unfamiliar",
        Rule::EnumeratedValueKnown,
    );
    assert_rejected_naming(
        "rigged:end-behaviour-value-unfamiliar",
        Rule::EnumeratedValueKnown,
    );
}

/// A mode on a track's **last** keyframe names a segment that does not exist.
///
/// The storage rule and the defect it makes expressible: the mode belongs to
/// the earlier keyframe of a segment, and the last keyframe opens none.
#[test]
fn a_mode_on_the_last_keyframe_opens_no_segment_and_is_refused() {
    assert_rejected_naming(
        "rigged:interpolation-on-last-keyframe",
        Rule::InterpolationOpensASegment,
    );
}

// ------------------------------------------------ order and the mappable flag

/// ORD-1, the format half — **a parameter's presentation order is stored, and
/// resolves nothing.**
///
/// The rigger's order round-trips; the collection itself stays in **identifier
/// order**, because a canonical sort by the arrangement would erase it and a
/// position would start deciding something (**I3**); and reordering changes
/// **no identifier and no reference**. *Live's mapping list presents the
/// parameters in it* is **Live's**, and Live does not exist.
///
/// The wrong build presents in identifier order, which is the order nobody
/// chose — and the one this test's *differs from identifier order* assertion
/// exists to keep distinguishable.
#[test]
fn ord_1_the_parameter_order_is_stored_round_trips_and_resolves_nothing() {
    let subject = puppet("rigged:ordered-parameters");

    let stored: Vec<(u64, Option<i64>)> = subject
        .parameters
        .iter()
        .map(|p| (p.id.0, p.order))
        .collect();
    assert!(
        stored.iter().any(|(_, order)| order.is_some()),
        "the fixture carries a rigger's order"
    );
    assert!(
        stored.iter().any(|(_, order)| order.is_none()),
        "and one parameter with none, which is legal and sorts last"
    );
    assert!(
        subject.parameters.windows(2).all(|w| w[0].id < w[1].id),
        "the collection itself stays in identifier order, whatever the arrangement"
    );

    // The presentation order: by the stated order, absent last, ties by
    // identifier. It differs from identifier order, or the fixture could not
    // tell a build presenting in identifier order from a correct one.
    let mut presented: Vec<(bool, Option<i64>, u64)> = subject
        .parameters
        .iter()
        .map(|p| (p.order.is_none(), p.order, p.id.0))
        .collect();
    presented.sort();
    let presented: Vec<u64> = presented.into_iter().map(|(_, _, id)| id).collect();
    let by_identifier: Vec<u64> = subject.parameters.iter().map(|p| p.id.0).collect();
    assert_ne!(
        presented, by_identifier,
        "the rigger's arrangement is not identifier order"
    );

    let after = round_trip("rigged:ordered-parameters", "ord-1");
    assert_eq!(
        after
            .parameters
            .iter()
            .map(|p| (p.id.0, p.order))
            .collect::<Vec<_>>(),
        stored,
        "the order round-trips, on the parameter it was set on"
    );
    assert_eq!(
        bytes(&fixture("rigged:ordered-parameters")),
        bytes(&save_to(&subject, "ord-1-bytes")),
        "byte-stably"
    );

    // Identifier order is the **writer's** doing, asserted on a puppet whose
    // parameters are out of that order in memory. Reading it off a loaded
    // fixture would not separate a writer that orders the collection from one
    // that emits whatever order it was handed, since the file already arrives
    // ordered.
    let mut shuffled = subject.clone();
    shuffled.parameters.reverse();
    assert_ne!(
        shuffled
            .parameters
            .iter()
            .map(|p| p.id.0)
            .collect::<Vec<_>>(),
        subject
            .parameters
            .iter()
            .map(|p| p.id.0)
            .collect::<Vec<_>>(),
        "the two puppets hold the same parameters in different orders, or this \
         asserts nothing about the writer"
    );
    assert_eq!(
        bytes(&save_to(&shuffled, "ord-1-shuffled")),
        bytes(&save_to(&subject, "ord-1-unshuffled")),
        "the collection's order is canonical and set by the writer, so the order it \
         was assembled in makes no difference to the file"
    );

    // Reordering changes no identifier and no reference. ID-3 is the broader
    // half; this is the half that belongs to the arrangement.
    let mut reordered = subject.clone();
    let highest = reordered
        .parameters
        .iter()
        .filter_map(|p| p.order)
        .max()
        .expect("an order");
    for parameter in &mut reordered.parameters {
        parameter.order = parameter.order.map(|order| highest - order);
    }
    let written = save_to(&reordered, "ord-1-reordered");
    let reloaded = load(&written).expect("a reordered puppet loads").puppet;
    assert_eq!(
        identifiers(&subject),
        identifiers(&reloaded),
        "reordering changes no identifier"
    );
    assert_eq!(
        references(&subject),
        references(&reloaded),
        "and no reference — nothing resolves through the order"
    );
}

/// MAP-1, the format half — **`mappable: false` hides, and does not forbid.**
///
/// A parameter declared not mappable **and carrying no channel mapping**
/// validates: the flag is presentation, never a validation rule. *It is absent
/// from the targets Live offers* is **Live's**.
///
/// The wrong build rejects the file, or treats the flag as a rule — after which
/// a rigger hiding a parameter from a streamer's list has made the puppet
/// invalid.
#[test]
fn map_1_a_parameter_declared_not_mappable_validates() {
    let path = fixture("rigged:ordered-parameters");
    assert!(
        validate_file(&path).is_ok(),
        "the standalone validator accepts a parameter declared not mappable"
    );
    let subject = load(&path).expect("and so does the loader").puppet;

    let mapped: BTreeSet<Id> = subject
        .channel_mappings
        .iter()
        .map(|m| m.parameter)
        .collect();
    let hidden_and_unmapped = subject
        .parameters
        .iter()
        .find(|p| !p.mappable && !mapped.contains(&p.id))
        .expect("the fixture carries a parameter not mappable and carrying no mapping");
    assert!(
        !hidden_and_unmapped.mappable,
        "the flag is false as the file declares it"
    );
    assert!(validate(&subject).is_ok(), "and the puppet is valid");

    // Absent means offered, which is the direction that fails safely: an older
    // or third-party puppet hides nothing.
    let base = puppet("rigged");
    assert!(
        base.parameters.iter().all(|p| p.mappable),
        "a puppet declaring nothing offers every parameter"
    );
    let base_doc = puppet_json(&fixture("rigged"));
    for parameter in base_doc["parameters"].as_array().expect("parameters") {
        assert!(
            parameter.get("mappable").is_none(),
            "and stores nothing — the flag is absent when true"
        );
    }

    // Setting or clearing the flag on any parameter is never what makes a
    // puppet valid or invalid.
    let mut flipped = subject.clone();
    for parameter in &mut flipped.parameters {
        parameter.mappable = !parameter.mappable;
    }
    assert!(
        validate(&flipped).is_ok(),
        "the flag is not a validation rule in either direction"
    );
}

/// MAP-3 — **the derived value is never written back.**
///
/// A parameter declaring `mappable: false` that *does* carry a channel mapping
/// is offered by Live anyway (`MAP-2`, **Live's**), and that derived `true`
/// must never reach the file: the moment the mapping is removed, the rigger's
/// intent is what has to be left. So the flag stays `false` through a save, and
/// stays `false` through a save with the mapping removed.
#[test]
fn map_3_the_derived_mappable_value_is_never_written_back() {
    let subject = puppet("rigged:ordered-parameters");
    let mapped = mapped_parameter(&subject);
    assert!(
        !mapped.mappable,
        "the fixture's mapped parameter declares `mappable: false`, or this asserts nothing"
    );
    let mapped_id = mapped.id;

    let stored_flag = |path: &std::path::Path, id: Id| -> Option<bool> {
        puppet_json(path)["parameters"]
            .as_array()
            .expect("a parameters array")
            .iter()
            .find(|p| p["id"].as_u64() == Some(id.0))
            .expect("the parameter is in the file")
            .get("mappable")
            .map(|v| v.as_bool().expect("a boolean"))
    };

    let written = save_to(&subject, "map-3");
    assert_eq!(
        stored_flag(&written, mapped_id),
        Some(false),
        "a save leaves the stored flag false, not the derived true"
    );

    let mut without_mapping = subject.clone();
    without_mapping
        .channel_mappings
        .retain(|m| m.parameter != mapped_id);
    let written = save_to(&without_mapping, "map-3-unmapped");
    assert_eq!(
        stored_flag(&written, mapped_id),
        Some(false),
        "and removing the mapping leaves the rigger's intent where it was"
    );
    assert!(
        !load(&written)
            .expect("it loads")
            .puppet
            .parameters
            .iter()
            .find(|p| p.id == mapped_id)
            .expect("the parameter")
            .mappable,
        "so the parameter is hidden again, rather than silently offered for ever"
    );
}

/// MAP-4 — **the flag is not inferred from animation.**
///
/// A parameter both mapped and animated keeps the flag it was given, and
/// setting the flag changes nothing about whether it may be animated. Under
/// additive composition a parameter may legitimately be both, so deriving the
/// flag from *is it animated* answers the wrong question.
#[test]
fn map_4_a_parameter_both_mapped_and_animated_keeps_the_flag_it_was_given() {
    let subject = puppet("rigged:ordered-parameters");
    let mapped = mapped_parameter(&subject);
    let id = mapped.id;
    assert!(
        subject
            .animations
            .iter()
            .flat_map(|a| &a.tracks)
            .any(|t| t.parameter == id),
        "the fixture's mapped parameter is also animated, or this asserts nothing"
    );
    assert!(!mapped.mappable, "and declares `mappable: false`");

    let after = round_trip("rigged:ordered-parameters", "map-4");
    let kept = after
        .parameters
        .iter()
        .find(|p| p.id == id)
        .expect("the parameter");
    assert!(
        !kept.mappable,
        "being mapped and animated at once does not change the flag it was given"
    );

    // And the flag decides nothing about whether a parameter may be animated.
    let mut offered = subject.clone();
    offered
        .parameters
        .iter_mut()
        .find(|p| p.id == id)
        .expect("the parameter")
        .mappable = true;
    assert!(
        validate(&offered).is_ok(),
        "setting the flag leaves the track exactly where it was"
    );
    let reloaded = load(&save_to(&offered, "map-4-offered"))
        .expect("it loads")
        .puppet;
    assert_eq!(
        reloaded
            .animations
            .iter()
            .flat_map(|a| &a.tracks)
            .filter(|t| t.parameter == id)
            .count(),
        1,
        "the parameter is animated whatever the flag says"
    );
}

/// A parameter's `order` and `mappable` flag are **presentation**, and change
/// nothing else about what is stored.
///
/// The `ux` concern entry *a parameter's order and `mappable` flag never change
/// what the puppet evaluates to*, in the half a format crate can answer:
/// shuffle every order, flip every flag, and assert that what the file carries
/// beyond those two members is identical. The evaluated half is **S4's**, and
/// needs an evaluator.
///
/// Also the `data` entry *presentation data is stored as a field, never as a
/// collection's order* — asserted at `ORD-1` by the collection staying in
/// identifier order.
#[test]
fn presentation_state_does_not_leak_into_what_is_stored() {
    let subject = puppet("rigged:ordered-parameters");

    let mut shuffled = subject.clone();
    let count = shuffled.parameters.len() as i64;
    for (at, parameter) in shuffled.parameters.iter_mut().enumerate() {
        parameter.order = Some(count - at as i64);
        parameter.mappable = !parameter.mappable;
    }

    let before = puppet_json(&save_to(&subject, "presentation-before"));
    let after = puppet_json(&save_to(&shuffled, "presentation-after"));

    let strip = |doc: &serde_json::Value| -> serde_json::Value {
        let mut doc = doc.clone();
        for parameter in doc["parameters"].as_array_mut().expect("parameters") {
            let object = parameter.as_object_mut().expect("an object");
            object.remove("order");
            object.remove("mappable");
        }
        doc
    };
    assert_eq!(
        strip(&before),
        strip(&after),
        "an arrangement and a flag change themselves and nothing else"
    );
}

// ---------------------------------- marked extension data, entity by entity

/// Which entity of the animation shape a preserved member sits on, or `None`
/// for somewhere this module is not about.
///
/// Marked extension data on an entity with no `extensions` field of its own is
/// carried in [`rigel_format::Preserved`], keyed by the **owner's identifier**
/// and a path inside that entity's object — which is what makes it findable
/// without naming a fixture's identifiers here.
/// One place inside one entity that carried marked extension data.
struct Located {
    /// What it sits on, for a failure message.
    what: &'static str,
    owner: Id,
    path: Vec<String>,
    members: Vec<(String, Vec<u8>)>,
}

fn carrier(subject: &Puppet, owner: Id, path: &[String]) -> Option<&'static str> {
    let steps: Vec<&str> = path.iter().map(String::as_str).collect();
    let on_animation = subject.animations.iter().any(|a| a.id == owner);
    let on_track = subject
        .animations
        .iter()
        .flat_map(|a| &a.tracks)
        .any(|t| t.id == owner);
    let on_parameter = subject.parameters.iter().any(|p| p.id == owner);
    match (on_animation, on_track, on_parameter, steps.as_slice()) {
        (true, _, _, []) => Some("an animation"),
        (true, _, _, ["triggers", _]) => Some("a trigger"),
        (_, true, _, ["keyframes", _]) => Some("a keyframe"),
        (_, true, _, ["keyframes", _, "control_points", _]) => Some("a control point"),
        (_, _, true, []) => Some("a parameter"),
        _ => None,
    }
}

/// The `data` concern entry *unmarked data the core format does not define is
/// rejected; marked extension data round-trips untouched*, on the entities this
/// subsystem added.
///
/// The **rejected** half is asserted per defect elsewhere in this module —
/// `rigged:trigger-extra-field` naming [`Rule::UnmarkedData`] in `LOST-4`. This
/// is the **preserved** half, driven off the corpus rather than off a list of
/// fixture names: every accepted fixture is loaded, every preserved member
/// landing on an animation, a trigger, a keyframe, a control point or a
/// parameter is collected, and each is required to survive a save and a reload
/// byte for byte. A fixture added later is picked up without an edit here.
///
/// **The corpus carries all five**, so the final assertion names all five: a
/// fixture deleted, or a code path that stops preserving one of them, fails
/// here rather than passing while claiming the coverage it no longer has.
///
/// **This test's scope is round-trip by path** — the material found at
/// `(owner, path)` on the first load is required at the same `(owner, path)`
/// after a save. That is the whole property only while the writer's ordering
/// leaves the path alone, which is true of every carrier here: the fixtures'
/// triggers arrive in canonical order, so the sort moves nothing. The property
/// that the material follows its **entity** rather than its seat when the
/// writer does reorder lives in
/// [`a_triggers_preserved_material_follows_its_event_through_the_writers_sort`],
/// which builds the out-of-order state in memory and re-resolves by event name.
#[test]
fn marked_extension_data_round_trips_on_the_entities_of_the_animation_shape() {
    let mut covered: BTreeSet<&'static str> = BTreeSet::new();
    let mut seen_fixtures = 0usize;

    for entry in &catalogue().fixtures {
        if entry.expect != Expect::Accepted {
            continue;
        }
        let subject = puppet(&entry.name);
        let located: Vec<Located> = subject
            .preserved
            .members
            .iter()
            .filter_map(|held| {
                carrier(&subject, held.owner, &held.path).map(|what| Located {
                    what,
                    owner: held.owner,
                    path: held.path.clone(),
                    members: held.members.clone(),
                })
            })
            .collect();
        if located.is_empty() {
            continue;
        }
        seen_fixtures += 1;

        let written = save_to(&subject, &format!("ext-{}", entry.name));
        let reloaded = load(&written)
            .unwrap_or_else(|e| panic!("{} saves and loads again: {e}", entry.name))
            .puppet;
        for held in located {
            let what = held.what;
            covered.insert(what);
            let steps: Vec<&str> = held.path.iter().map(String::as_str).collect();
            assert_eq!(
                reloaded.preserved.at(held.owner, &steps),
                held.members.as_slice(),
                "{}: the material on {what} is carried untouched through a save",
                entry.name
            );
            assert!(
                held.members
                    .iter()
                    .all(|(name, value)| name == "x" && !value.is_empty()),
                "{}: the material on {what} is marked, which is what licenses it at \
                 this version",
                entry.name
            );
        }

        let again = save_to(&reloaded, &format!("ext-again-{}", entry.name));
        assert_eq!(
            bytes(&written),
            bytes(&again),
            "{}: and a second save reproduces the first",
            entry.name
        );
    }

    let wanted: BTreeSet<&'static str> = [
        "an animation",
        "a trigger",
        "a keyframe",
        "a control point",
        "a parameter",
    ]
    .into_iter()
    .collect();
    let missing: Vec<&&str> = wanted.difference(&covered).collect();
    assert!(
        missing.is_empty(),
        "every entity of the animation shape that can carry marked extension data has a \
         fixture that does, and this test reaches it: nothing found on {missing:?}, over \
         {seen_fixtures} fixtures carrying material on {covered:?}"
    );
}

// --------------------- a preserved path into a collection the writer reorders

/// The `data` concern entry *a preserved member's path may name a position in a
/// collection, and any operation that reorders that collection must repath its
/// preserved members in the same step*, on the first collection the format has
/// one for: an animation's triggers, which the writer orders by event name and
/// a preserved member addresses as `triggers/<n>`.
///
/// **The material is re-resolved by event name, never by the seat it arrived
/// in.** The sibling test above collects each preserved member's path on the
/// first load and asks for the same `(owner, path)` after a save, which is the
/// property wanted only when the writer's sort is the identity permutation.
/// `rigged:ext-on-trigger`'s triggers arrive in canonical order, so the sort
/// moves nothing and a writer that sorted without repathing would pass it. Here
/// the trigger carrying the material is moved to the front of a list it does
/// not sort to the front of, and the material is moved with it — the repath
/// this entry requires of *any* operation that reorders the collection, the
/// test's own edit included. The writer's sort then has to put the two back
/// together itself.
///
/// Built in memory rather than read from a fixture, for the reason
/// `the_writer_canonicalises_what_the_reader_accepts` gives and the `data`
/// entry *a canonical-writer rule is tested against a puppet built in memory*
/// states: a non-canonical order that reaches the writer through the reader
/// proves nothing, because whatever establishes the order may already have run.
///
/// Three claims, each failing against a different wrong writer: the saved list
/// is in canonical order — a writer that does not sort at all; the material
/// sits on the trigger carrying the event name it arrived on and on no other —
/// a writer that sorts and does not repath; and the moved and unmoved puppets
/// save to the same bytes — either.
#[test]
fn a_triggers_preserved_material_follows_its_event_through_the_writers_sort() {
    let arrived = puppet("rigged:ext-on-trigger");
    let animation = triggered_animation(&arrived).id;

    let on_a_trigger = |subject: &Puppet| -> Vec<PreservedMembers> {
        subject
            .preserved
            .members
            .iter()
            .filter(|held| {
                held.owner == animation && held.path.first().map(String::as_str) == Some("triggers")
            })
            .cloned()
            .collect()
    };
    let held = match on_a_trigger(&arrived).as_slice() {
        [one] => one.clone(),
        other => panic!(
            "the fixture carries marked extension data on exactly one trigger, or this \
             test is not about what it says it is: found {}",
            other.len()
        ),
    };
    assert_eq!(
        held.path.len(),
        2,
        "a trigger's preserved material is addressed as triggers/<n>, and nothing \
         deeper: {:?}",
        held.path
    );
    let seat: usize = held.path[1]
        .parse()
        .expect("a trigger's path names a position, spelled in decimal");

    let events = |subject: &Puppet| -> Vec<String> {
        subject
            .animations
            .iter()
            .find(|a| a.id == animation)
            .expect("the triggered animation")
            .triggers
            .iter()
            .map(|t| t.event.clone())
            .collect()
    };
    let as_arrived = events(&arrived);
    let event = as_arrived
        .get(seat)
        .unwrap_or_else(|| panic!("seat {seat} names a trigger of {as_arrived:?}"))
        .clone();
    assert!(
        seat > 0,
        "the material arrives on a trigger the move below actually moves, or the \
         permutation under test is the identity and this asserts nothing: {event} sits \
         first in {as_arrived:?}"
    );

    // The edit: the carrying trigger to the front of the list, and its
    // preserved material to the front with it. Everything after the seat it
    // vacated stays where it is; everything before it shifts one along.
    let mut moved = arrived.clone();
    {
        let target = moved
            .animations
            .iter_mut()
            .find(|a| a.id == animation)
            .expect("the triggered animation");
        let carried = target.triggers.remove(seat);
        target.triggers.insert(0, carried);
    }
    for entry in &mut moved.preserved.members {
        if entry.owner != animation || entry.path.first().map(String::as_str) != Some("triggers") {
            continue;
        }
        let was: usize = entry.path[1].parse().expect("a position");
        let now = if was == seat {
            0
        } else if was < seat {
            was + 1
        } else {
            was
        };
        entry.path[1] = now.to_string();
    }

    let as_moved = events(&moved);
    assert!(
        as_moved.windows(2).any(|pair| pair[0] > pair[1]),
        "the moved list is out of canonical order, or the writer is handed nothing to \
         sort: {as_moved:?}"
    );
    assert_eq!(
        on_a_trigger(&moved)
            .first()
            .map(|held| held.path.clone())
            .expect("the material is still on a trigger"),
        vec!["triggers".to_owned(), "0".to_owned()],
        "the test's own edit repathed the material with the trigger it moved"
    );

    let written = save_to(&moved, "ext-on-trigger-moved");
    let reloaded = load(&written)
        .unwrap_or_else(|e| panic!("what we wrote loads: {e}"))
        .puppet;

    // A writer that does not sort at all fails here, which is what makes the
    // assertion below mean anything: on an unsorted file the material would
    // still be found beside its own event, having never been asked to move.
    let as_written = events(&reloaded);
    let mut canonical = as_written.clone();
    canonical.sort();
    assert_eq!(
        as_written, canonical,
        "the writer orders an animation's triggers by event name"
    );

    // A writer that sorts and does not repath fails here: the material would
    // stay at triggers/0, which after the sort is a different trigger.
    let now_at = as_written
        .iter()
        .position(|name| *name == event)
        .unwrap_or_else(|| panic!("{event} is still a trigger of the animation: {as_written:?}"));
    assert_eq!(
        reloaded
            .preserved
            .at(animation, &["triggers", &now_at.to_string()]),
        held.members.as_slice(),
        "the material is attached to the trigger carrying {event}, the event name it \
         arrived on, wherever the writer's order put it"
    );
    for (index, name) in as_written.iter().enumerate() {
        if index == now_at {
            continue;
        }
        assert!(
            reloaded
                .preserved
                .at(animation, &["triggers", &index.to_string()])
                .is_empty(),
            "and to no other trigger: material also sits on {name} at triggers/{index}"
        );
    }

    // The same claim in the form that needs no knowledge of where anything
    // landed: the puppet as it arrived and the puppet with that one trigger
    // moved are the same puppet, so they are the same file.
    assert_eq!(
        bytes(&save_to(&arrived, "ext-on-trigger-arrived")),
        bytes(&written),
        "moving a trigger and its material together changes nothing about the puppet, \
         so it changes nothing about the bytes"
    );
}

// ----------------------------------------- what the writer canonicalises away

/// The reader accepts more than the writer emits, for each of the new fields.
///
/// Carries the `data` concern entry on the canonical writer binding no reader:
/// an explicit `linear`, an explicit `mappable: true` and an unsorted
/// `triggers` list are each **accepted**, and each is written back in the one
/// canonical form. The first two name puppets indistinguishable from `rigged`,
/// so the bytes a save produces are `rigged`'s own — which is the sharpest form
/// the claim takes.
///
/// **The triggers case is built in memory, not read from the fixture.** A
/// non-canonical file reaching the writer through the reader proves nothing
/// about the writer: whatever establishes the order may already have run by the
/// time the writer is handed the puppet, and the assertion passes with the
/// writer doing nothing at all. So the out-of-order state is assembled on a
/// loaded puppet — a trigger pushed at the end of a list it sorts to the front
/// of — and the two orders are required to save to the same bytes. The
/// fixture is still asserted to be **accepted**, which is the reader's half of
/// the same entry.
#[test]
fn the_writer_canonicalises_what_the_reader_accepts() {
    for name in [
        "rigged:interpolation-linear-explicit",
        "rigged:mappable-true-explicit",
    ] {
        let path = fixture(name);
        assert!(validate_file(&path).is_ok(), "{name} is accepted");
        assert_eq!(
            bytes(&fixture("rigged")),
            bytes(&save_to(&puppet(name), name)),
            "{name} is the base puppet spelled out, so it saves to the base puppet's bytes"
        );
    }

    let path = fixture("rigged:triggers-unsorted");
    assert!(
        validate_file(&path).is_ok(),
        "an unsorted triggers list is accepted — ordering binds the writer"
    );

    // The writer's half, built in memory so that the reader cannot have done
    // the work first. One event name that sorts before every one the fixture
    // carries, appended last and inserted first; the two puppets differ in
    // nothing else.
    let arrived = puppet("rigged:triggered");
    let animation = triggered_animation(&arrived).id;
    let early = Trigger {
        event: "a_event_nothing_raises".to_owned(),
    };
    assert!(
        triggered_animation(&arrived)
            .triggers
            .iter()
            .all(|t| t.event > early.event),
        "the added event sorts before every trigger the fixture carries, or the two \
         puppets below are not in different orders"
    );

    let with_trigger = |at: usize| -> Puppet {
        let mut subject = arrived.clone();
        let target = subject
            .animations
            .iter_mut()
            .find(|a| a.id == animation)
            .expect("the triggered animation");
        target.triggers.insert(at, early.clone());
        subject
    };
    let appended = with_trigger(triggered_animation(&arrived).triggers.len());
    let in_order = with_trigger(0);
    assert_ne!(
        appended, in_order,
        "the two puppets hold the same triggers in different orders, or this asserts \
         nothing about the writer"
    );

    let from_appended = save_to(&appended, "triggers-appended");
    let from_in_order = save_to(&in_order, "triggers-in-order");
    assert_eq!(
        bytes(&from_appended),
        bytes(&from_in_order),
        "the writer establishes the order, so where a trigger was added makes no \
         difference to the file"
    );

    // **Per animation**, which is the unit the rule binds: `docs/format.md`
    // orders *an animation's triggers* by event name, so a document carrying
    // two animations with triggers is not sorted end to end and never was.
    // Read across the whole document this passed only while exactly one
    // animation in the fixture had any.
    let written = puppet_json(&from_appended);
    let per_animation: Vec<Vec<String>> = written["animations"]
        .as_array()
        .expect("an animations array")
        .iter()
        .filter_map(|a| a.get("triggers"))
        .map(|t| {
            t.as_array()
                .expect("triggers is an array")
                .iter()
                .map(|t| t["event"].as_str().expect("an event name").to_owned())
                .collect()
        })
        .collect();
    for events in &per_animation {
        let mut sorted = events.clone();
        sorted.sort();
        assert_eq!(
            events, &sorted,
            "and an animation's triggers are written ordered by event name"
        );
    }
    assert_eq!(
        per_animation
            .first()
            .and_then(|events| events.first())
            .map(String::as_str),
        Some(early.event.as_str()),
        "with the one appended last written first, where its name puts it"
    );

    // And the fixture that arrives out of order saves to the same bytes as the
    // puppet it is: the reader's half of the entry, which the in-memory case
    // above does not cover.
    let from_fixture = save_to(&puppet("rigged:triggers-unsorted"), "triggers-unsorted");
    let fixture_events: Vec<String> = json_triggers(&puppet_json(&from_fixture))
        .iter()
        .map(|t| t["event"].as_str().expect("an event name").to_owned())
        .collect();
    let mut fixture_sorted = fixture_events.clone();
    fixture_sorted.sort();
    assert_eq!(
        fixture_events, fixture_sorted,
        "a list that arrived out of order is written ordered too"
    );
}

// --------------------------------------------------------- the two new limits

/// The one row in `limits.rs` whose figure is this one, or a failure naming
/// what was looked for.
///
/// The **kind's name** is deliberately not asserted: naming it here would be
/// choosing it for the implementation. What this feature settled is the
/// **figure** and what it bounds, and those are what this pins — so task 3 is
/// free to name the kinds and is not free to move the figures unnoticed.
fn figure_for(limit: u64, what: &str) -> LimitKind {
    let rows: Vec<&rigel_format::Figure> =
        FIGURES.iter().filter(|f| f.limit == Some(limit)).collect();
    assert_eq!(
        rows.len(),
        1,
        "exactly one row in the one place limits are declared carries the {what} \
         limit of {limit} (LIM-1)"
    );
    let row = rows[0];
    assert!(
        row.note.contains(what),
        "{:?}'s note must say it bounds {what}, or the figure is a coincidence: {}",
        row.kind,
        row.note
    );
    row.kind
}

/// LIM-1 and LIM-8 for the **aggregate keyframe limit** — declared in the one
/// place, and exercised by a fixture just over it.
///
/// `LIM-9` is the criterion that requires the aggregate to exist at all; the
/// figure is `docs/format.md`'s, **262,144 over the whole puppet**, set from
/// memory and not from the workload. The fixture keeps every per-animation,
/// per-track and per-keyframe count inside its own limit, so a refusal naming
/// any other rule means the aggregate is not what refused it.
///
/// *Checked before allocating* is asserted here as a **bound on what the
/// refusal holds**, and deliberately not as a bound below the payload text.
///
/// A fixture one keyframe over an **aggregate** has to be read almost to its
/// end before any running count can exceed, so a reader that counts as it goes
/// and one that counts a finished collection differ at this fixture by a single
/// keyframe: on the order of the 458 bytes `docs/format.md` *Load limits*
/// charges a parsed keyframe, against the ~120 MB the 262,144 permitted ones
/// cost. **No peak threshold separates those two readers here** — that is a gap
/// on record, not something a tighter figure would reach. An assertion below
/// `DecompressedPayloadBytes` does not separate them either: what it separates
/// is a reader that builds a parse tree at all from one that pre-scans the
/// payload text, which `LimitKind::ParseTreeBytes` states in terms is not how
/// collection limits in the decode path work, and it would require a refused
/// load to hold a quarter of what the lawful file one keyframe smaller must
/// hold.
///
/// What is asserted is the property the limit exists for
/// (`docs/requirements/puppet.md`, *A limit stops a hostile file*): the refusal
/// stays inside the whole load's budget, and inside the budget that bounds the
/// structure this payload builds — the ceiling `docs/format.md` names as the
/// real constraint, and the one the aggregate was set below with more than
/// double the margin.
///
/// # Why this is `ParseTreeBytes` and not twice it
///
/// `a_payload_whose_parsed_tree_exceeds_the_budget_is_refused_before_it_is_
/// built` in `limits.rs` asserts `peak < 2 * ParseTreeBytes`, and the doubling
/// there is earned: that fixture's tree is **at** the budget by construction,
/// so the peak is the budget plus whatever transient a growing collection
/// holds, and an undoubled assertion would fail on the transient rather than on
/// anything the criterion is about. This fixture is a different shape. Its tree
/// is the 262,144 keyframes the aggregate admits, roughly half the budget, so
/// the single-budget bound already clears the measured peak by about four
/// fifths of itself — the slack the doubling exists to buy is here without it,
/// and doubling on top would be slack for its own sake.
///
/// The retuning `docs/format.md` warns about does not reach this either: the
/// 458-byte charge is the **accounting** figure, which decides how many
/// keyframes `ParseTreeBytes` admits, not what this fixture allocates. For this
/// assertion to start flapping, a keyframe's real cost would have to go from
/// the measured ~556 bytes to over a kibibyte, which is a finding in its own
/// right and should fail here. Raising the aggregate figure would also break
/// it, and that edit passes through the `AGGREGATE` constant below anyway.
#[test]
fn lim_1_the_aggregate_keyframe_limit_is_declared_once_and_bites_before_allocating() {
    const AGGREGATE: u64 = 262_144;
    let kind = figure_for(AGGREGATE, "keyframe");
    let row = FIGURES.iter().find(|f| f.kind == kind).expect("the row");
    assert_eq!(
        row.basis,
        Basis::Memory,
        "the aggregate is set from memory, not as a multiple of a workload — \
         re-deriving it from the workload table is the error KeyframesPerTrack \
         already carries a note about"
    );

    let total = declared_limit(LimitKind::TotalLoadMemory).expect("a figure");
    let tree = declared_limit(LimitKind::ParseTreeBytes).expect("a figure");
    let mut outcome = None;
    let peak = peak_bytes(|| outcome = Some(load(&fixture("rigged:keyframes-over-aggregate"))));
    assert!(
        peak < total,
        "a file refused by the aggregate held {peak} bytes, which is not below the \
         whole load's budget of {total} — the aggregate exists so that a file \
         traded between strangers cannot exhaust memory"
    );
    assert!(
        peak < tree,
        "the aggregate sits below the parse-tree budget of {tree} with more than \
         double the margin, so a load refused by it must still be inside that \
         budget; it held {peak}"
    );

    match outcome
        .expect("the load ran")
        .expect_err("one over is refused")
    {
        Rejection::LimitExceeded {
            limit, declared, ..
        } => {
            assert_eq!(
                limit, kind,
                "a puppet one keyframe over the aggregate is refused by the aggregate, \
                 not by a neighbouring limit"
            );
            assert_eq!(
                declared, AGGREGATE,
                "the figure reported is the one declared"
            );
        }
        other => panic!("refused as {other:?} rather than as a limit"),
    }
}

/// LIM-8 for an animation's **triggers** — a new stored collection, so it needs
/// a declared limit, and `LIM-1` then needs a fixture just over it.
///
/// The figure is 64, provisional in `limits.rs`'s sense: no `stress` dimension
/// counts triggers and none will, because an animation waits on a handful of
/// scene events. It must match the figure `rigged:triggers-over-limit` was
/// built against, or that fixture is just over nothing.
#[test]
fn lim_8_an_animations_triggers_are_a_collection_with_a_declared_limit() {
    const TRIGGERS: u64 = 64;
    let kind = figure_for(TRIGGERS, "trigger");

    let mut outcome = None;
    let _ = peak_bytes(|| outcome = Some(load(&fixture("rigged:triggers-over-limit"))));
    match outcome
        .expect("the load ran")
        .expect_err("one over is refused")
    {
        Rejection::LimitExceeded {
            limit, declared, ..
        } => {
            assert_eq!(
                limit, kind,
                "refused by the limit on an animation's triggers"
            );
            assert_eq!(
                declared, TRIGGERS,
                "the figure reported is the one declared"
            );
        }
        other => panic!("refused as {other:?} rather than as a limit"),
    }

    // And the accepted fixtures stay well inside it, or the limit is refusing
    // the corpus rather than a hostile file.
    let subject = puppet("rigged:triggered");
    assert!(
        triggered_animation(&subject).triggers.len() < TRIGGERS as usize,
        "an authored animation waits on a handful of events"
    );
}

/// LIM-1 and LIM-8 for the limit on a **stored coordinate list** — declared in
/// the one place, and exercised by a fixture just over it.
///
/// The limit bounds the numbers inside one keypoint position, keyframe value or
/// control-point value, which is the allocation each of those is sized from.
/// It is asserted in this module because the fixture puts its extra coordinate
/// on a **keyframe**: the collection this subsystem added a reader for.
///
/// The figure is deliberately far above what the keypoint/keyframe arity rule
/// admits, so that it bounds an allocation without standing in for that rule:
/// the limit is the reader's, reached before any parameter is resolved, and
/// the arity rule is the validator's. That is why the accepted corpus is
/// required to sit orders of magnitude inside this figure rather than near it.
#[test]
fn lim_1_a_stored_coordinate_list_has_a_declared_limit_and_a_fixture_just_over_it() {
    const COORDINATES: u64 = 1024;
    let kind = figure_for(COORDINATES, "coordinate");

    let mut outcome = None;
    let _ = peak_bytes(|| outcome = Some(load(&fixture("rigged:coordinates-over-limit"))));
    match outcome
        .expect("the load ran")
        .expect_err("one over is refused")
    {
        Rejection::LimitExceeded {
            limit, declared, ..
        } => {
            assert_eq!(
                limit, kind,
                "a keyframe one coordinate over is refused by the limit on a stored \
                 coordinate list, not by a neighbouring limit"
            );
            assert_eq!(
                declared, COORDINATES,
                "the figure reported is the one declared"
            );
        }
        other => panic!("refused as {other:?} rather than as a limit"),
    }

    // An authored rig is nowhere near it: a parameter is one- or
    // two-dimensional, so every coordinate list in the accepted corpus is a
    // handful of numbers.
    let subject = puppet("rigged:mixed-interpolation");
    let longest = subject
        .animations
        .iter()
        .flat_map(|a| &a.tracks)
        .flat_map(|t| &t.keyframes)
        .flat_map(|k| {
            std::iter::once(k.value.len()).chain(
                k.control_points
                    .iter()
                    .flatten()
                    .map(|control| control.value.len()),
            )
        })
        .max()
        .expect("the fixture carries keyframes");
    assert!(
        (longest as u64) * 100 < COORDINATES,
        "the declared limit bounds an allocation rather than standing in for the \
         arity rule; the longest authored list is {longest}"
    );
}

/// The `security` concern entry *an aggregate limit exists wherever per-item
/// limits multiply*.
///
/// Keyframes are the generating case: the animation, track and keyframe figures
/// multiply into hundreds of millions, bounded only by the parse-tree cap. This
/// asserts the condition that makes an aggregate necessary **and** that one
/// exists below the product — so a later build raising a per-item figure
/// without revisiting the aggregate fails here rather than quietly permitting
/// the product again.
#[test]
fn an_aggregate_limit_exists_where_the_per_item_limits_multiply() {
    let animations = declared_limit(LimitKind::AnimationCount).expect("a figure");
    let tracks = declared_limit(LimitKind::TracksPerAnimation).expect("a figure");
    let keyframes = declared_limit(LimitKind::KeyframesPerTrack).expect("a figure");
    let product = animations
        .checked_mul(tracks)
        .and_then(|n| n.checked_mul(keyframes))
        .expect("the product is representable");

    let aggregate = declared_limit(figure_for(262_144, "keyframe")).expect("a figure");
    assert!(
        aggregate < product,
        "the per-item limits multiply to {product} keyframes, so an aggregate below \
         that is what actually bounds a load; this one is {aggregate}"
    );
    assert!(
        aggregate >= keyframes,
        "and it admits a single track at its own full figure, or the per-track limit \
         could never be reached and one of the two is wrong"
    );
}

/// A keyframe has nowhere to carry a composition mode, and a track has no field
/// saying it composes additively.
///
/// `docs/format.md` is explicit: a track composes additively and carries **no
/// field that says so**. A replacing mode, if one is ever needed, arrives later
/// with absent meaning additive — so a field written today would be the thing
/// that stops that working.
#[test]
fn a_track_carries_no_field_saying_how_it_composes() {
    const TRACK_KEYS: &[&str] = &[
        "id",
        "parameter",
        "blend_in_duration",
        "blend_out_duration",
        "keyframes",
        "x",
    ];
    const KEYFRAME_KEYS: &[&str] = &["time", "value", "interpolation", "control_points", "x"];

    for name in ["rigged", "rigged:mixed-interpolation", "rigged:endings"] {
        let doc = puppet_json(&fixture(name));
        for animation in doc["animations"].as_array().expect("animations") {
            for track in animation["tracks"].as_array().expect("tracks") {
                for key in track.as_object().expect("an object").keys() {
                    assert!(
                        TRACK_KEYS.contains(&key.as_str()),
                        "{name}: a track carries {key:?}, which the format does not define for it"
                    );
                }
            }
        }
        for keyframe in json_keyframes(&doc) {
            for key in keyframe.as_object().expect("an object").keys() {
                assert!(
                    KEYFRAME_KEYS.contains(&key.as_str()),
                    "{name}: a keyframe carries {key:?}, which the format does not define \
                     for it"
                );
            }
        }
    }

    // The same claim on the surface a test would reach for: a keyframe is a
    // time, a value, the mode of the segment it opens, and that segment's
    // control points.
    let _ = |k: Keyframe| (k.time, k.value, k.interpolation, k.control_points);
}

// ------------------------------------------------- a track's two blend durations

/// BLEND-1 — **both durations are the track's, and they are two numbers.**
///
/// The evaluated halves — `BLEND-2` … `BLEND-6` — are `rigel-runtime`'s, and
/// need a pass to have run. What a file can answer is here: each track carries
/// its own `blend_in_duration` and `blend_out_duration`, each comes back
/// holding the value authored, and **the animation carries neither**.
///
/// # Why the fixture's numbers are what make this able to fail
///
/// `rigged:blending` gives no track two equal values and no two tracks the
/// same pair. A fixture whose durations happened to agree would be read back
/// correctly by all three shapes — two numbers per track, one number per track
/// serving both ends, and one pair per animation — so the assertions below
/// would hold of a build with nowhere to put what the file carries. The two
/// wrong shapes are not hypothetical: one of them is what this format carried
/// until major 3, and a rename that reached one end and not the other still
/// compiles.
#[test]
fn blend_1_each_track_carries_its_own_two_durations_and_the_animation_neither() {
    let doc = puppet_json(&fixture("rigged:blending"));
    let animations = doc["animations"].as_array().expect("an animations array");

    let mut pairs: Vec<(Id, f64, f64)> = Vec::new();
    for animation in animations {
        for key in animation.as_object().expect("an object").keys() {
            assert!(
                !key.contains("blend"),
                "an animation carries {key:?}: a duration is the track's, and one pair per \
                 animation denies that the parts of one idle may fade up at different rates"
            );
        }
        for track in animation["tracks"].as_array().expect("a tracks array") {
            let id = Id(track["id"].as_u64().expect("a track identifier"));
            let blend_in = track["blend_in_duration"]
                .as_f64()
                .unwrap_or_else(|| panic!("track {id:?} carries no blend_in_duration"));
            let blend_out = track["blend_out_duration"]
                .as_f64()
                .unwrap_or_else(|| panic!("track {id:?} carries no blend_out_duration"));
            assert_ne!(
                blend_in, blend_out,
                "track {id:?} carries two equal durations, and a build holding one number \
                 per track would read it back correctly"
            );
            pairs.push((id, blend_in, blend_out));
        }
    }

    assert!(
        pairs.len() >= 5,
        "the fixture carries the five tracks the BLEND rows are written against: {pairs:?}"
    );
    for (first, second) in pairs
        .iter()
        .enumerate()
        .flat_map(|(i, a)| pairs[i + 1..].iter().map(move |b| (a, b)))
    {
        assert!(
            (first.1, first.2) != (second.1, second.2),
            "tracks {:?} and {:?} carry the same pair, so one pair per animation would \
             read them back correctly",
            first.0,
            second.0
        );
    }

    // The values come back as authored, and survive a save and a load.
    let subject = puppet("rigged:blending");
    let reloaded = round_trip("rigged:blending", "blending");
    for (id, blend_in, blend_out) in &pairs {
        for (where_from, carried) in [("the load", &subject), ("the round trip", &reloaded)] {
            let track = carried
                .animations
                .iter()
                .flat_map(|a| a.tracks.iter())
                .find(|t| t.id == *id)
                .unwrap_or_else(|| panic!("{where_from} dropped track {id:?}"));
            assert_eq!(
                (track.blend_in_duration, track.blend_out_duration),
                (*blend_in, *blend_out),
                "{where_from}: track {id:?} does not hold the pair the file authored"
            );
        }
    }
    assert_eq!(
        bytes(&fixture("rigged:blending")),
        bytes(&save_to(&subject, "blending-bytes")),
        "and the pair is written back byte-stably"
    );
}
