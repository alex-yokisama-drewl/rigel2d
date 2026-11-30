//! Section S — a binding interpolates over its parameter's grid, and that
//! grid may be sparse. `GRID-1` … `GRID-8`.
//!
//! **Why this module exists.** Every two-dimensional parameter in the corpus
//! but `rigged:sparse-grid` is a complete grid, and over a complete grid every
//! rule anyone has proposed for an unstored position agrees. So a wrong rule
//! passed the whole suite, and did: *an unstored position contributes the
//! identity* shipped and was caught by inspection rather than by a test
//! (`docs/evaluation.md` section 3, corrected 2026-11-29).
//!
//! **What a criterion here must therefore do is sample where the candidates
//! disagree.** On `rigged:sparse-grid` that is the unstored corner and the
//! inside of its cell; it is **not** the two stored edges, where the separable
//! extension, the identity rule and drop-and-renormalise all coincide. A test
//! sampling only there passes for every build and asserts nothing.
//!
//! **Why `rigged:sparse-grid` is not the fixture for most of these.** With
//! three stored positions on a two-by-two grid the least-squares fit is
//! **exact**, so it cannot tell *the stored values are used as stored* from
//! *everything is the fit*; and its declared range is its stored span, so it
//! cannot reach outside its own stored coordinates either. `GRID-3` to
//! `GRID-7` therefore read the fixtures built for them —
//! `rigged:sparse-grid-nonseparable`, `…-diagonal` and the `…-transform`
//! pair — each specified in `docs/requirements/puppet-acceptance.md`
//! section S and hand-derived from `docs/evaluation.md` section 3.

use rigel_format::{Id, Puppet};

use crate::support;

/// One frame of the pass at a stated parameter value, and the deformation it
/// produced on one node.
///
/// A fresh install per sample. The pass never iterates and nothing here plays
/// an animation, so one frame is the whole of it; a fresh runtime keeps one
/// case from inheriting the physics state of the last.
fn deformation_at(puppet: &Puppet, parameter: Id, node: Id, at: &[f64]) -> Vec<[f32; 2]> {
    let mut runtime = rigel_runtime::Runtime::install(puppet.clone());
    let handle = support::parameter_handle(&runtime, parameter);
    runtime
        .drive_parameter(handle, at)
        .expect("the fixture's grid parameter has no other base driver");
    runtime.advance(support::frame());
    let node = support::node_handle(&runtime, node);
    runtime.pose().deformation(node).to_vec()
}

/// The accumulated transform of one node after a frame at a stated parameter
/// value, **over the bits** — the two linear columns and the translation.
///
/// Over the bits for `digest`'s reason: the claim is that an unstored position
/// behaves exactly as an authored one would, and `==` on floats admits a
/// difference of sign of zero that the claim does not.
fn transform_bits_at(puppet: &Puppet, parameter: Id, node: Id, at: &[f64]) -> [u32; 6] {
    let mut runtime = rigel_runtime::Runtime::install(puppet.clone());
    let handle = support::parameter_handle(&runtime, parameter);
    runtime
        .drive_parameter(handle, at)
        .expect("the fixture's grid parameter has no other base driver");
    runtime.advance(support::frame());
    let node = support::node_handle(&runtime, node);
    let transform = runtime.pose().transform(node);
    [
        transform.linear[0][0].to_bits(),
        transform.linear[0][1].to_bits(),
        transform.linear[1][0].to_bits(),
        transform.linear[1][1].to_bits(),
        transform.translation[0].to_bits(),
        transform.translation[1].to_bits(),
    ]
}

/// A parameter value out of a committed case.
fn at(case: &serde_json::Value) -> Vec<f64> {
    case["at"]
        .as_array()
        .expect("a committed case names where it samples")
        .iter()
        .map(|v| v.as_f64().expect("a coordinate is a number"))
        .collect()
}

/// Two offset lists subtracted, offset by offset.
fn difference(left: &[[f32; 2]], right: &[[f32; 2]]) -> Vec<[f32; 2]> {
    assert_eq!(
        left.len(),
        right.len(),
        "two poses of different point counts"
    );
    left.iter()
        .zip(right)
        .map(|(l, r)| [l[0] - r[0], l[1] - r[1]])
        .collect()
}

/// The rows of a committed list of cases, or a panic naming the key.
fn cases<'a>(expected: &'a serde_json::Value, key: &str) -> &'a Vec<serde_json::Value> {
    let rows = expected[key]
        .as_array()
        .unwrap_or_else(|| panic!("the fixture commits no {key:?} list"));
    assert!(
        !rows.is_empty(),
        "the fixture commits an empty {key:?} list"
    );
    rows
}

/// GRID-1 — an unstored grid position contributes the **separable extension**
/// of the stored ones, and neither the identity nor a renormalised average of
/// what happens to be there.
///
/// Every figure is the fixture's own, hand-derived and committed with it. The
/// two inequalities are the criterion rather than decoration: the fixture
/// commits what each wrong rule would give at each case precisely so that a
/// build matching one of them fails by name.
#[test]
fn grid_1_an_unstored_position_contributes_the_separable_extension() {
    let puppet = support::puppet("rigged:sparse-grid");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let parameter = support::id(&expected, "parameter");

    for case in cases(&expected, "cases") {
        let name = case["name"].as_str().expect("a case names itself");
        let found = deformation_at(&puppet, parameter, node, &at(case));
        assert_eq!(
            found,
            support::offsets(case, "expected"),
            "{name}: the unstored position is not the separable extension of the stored ones"
        );
        assert_ne!(
            found,
            support::offsets(case, "identity"),
            "{name}: the unstored position contributed the identity — the pupil returns to \
             dead centre at full diagonal"
        );
        if !case["renormalised"].is_null() {
            assert_ne!(
                found,
                support::offsets(case, "renormalised"),
                "{name}: the unstored position was dropped and the stored ones renormalised"
            );
        }
    }
}

/// GRID-2 — the extension is **additive**: the increment along one axis is the
/// same at every coordinate of the other, which is what *these two axes do not
/// interact* means and what distinguishes it from a bilinear surface carrying
/// an interaction term.
///
/// **Where this deliberately does not sample.** Along the two stored edges —
/// `u = 0` and `v = 0` — the separable extension, the identity rule and
/// drop-and-renormalise give the same answer, because the unstored corner
/// carries no weight there. Moving these samples onto an edge would leave a
/// test that passes for every build, which is the defect this whole section
/// exists to repair.
#[test]
fn grid_2_the_extension_is_additive_so_the_two_axes_do_not_interact() {
    let puppet = support::puppet("rigged:sparse-grid");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let parameter = support::id(&expected, "parameter");
    let corner = |u: f64, v: f64| deformation_at(&puppet, parameter, node, &[u, v]);

    let at_origin = corner(0.0, 0.0);
    let across = corner(1.0, 0.0);
    let up = corner(0.0, 1.0);
    let both = corner(1.0, 1.0);

    // The fixture authors movement on both axes. Without this a build that
    // deformed nothing at all would satisfy both identities below.
    assert_ne!(
        across, at_origin,
        "the fixture's across axis moves nothing, so this criterion is vacuous"
    );
    assert_ne!(
        up, at_origin,
        "the fixture's up axis moves nothing, so this criterion is vacuous"
    );

    assert_eq!(
        difference(&across, &at_origin),
        difference(&both, &up),
        "the across increment differs between the two rows, so the axes interact at the \
         unstored corner"
    );
    assert_eq!(
        difference(&up, &at_origin),
        difference(&both, &across),
        "the up increment differs between the two columns, so the axes interact at the \
         unstored corner"
    );
}

/// GRID-3 — a **stored** position is never refitted: evaluating at a stored
/// keypoint's own coordinates returns that keypoint's own binding values.
///
/// The fit is used to fill what is unstored and for nothing else. On
/// `rigged:sparse-grid` this is unobservable — three stored positions on a
/// two-by-two grid are fitted exactly, so the fit and the stored values agree
/// — which is why the fixture this needs carries stored values that **no**
/// separable surface reproduces.
#[test]
fn grid_3_a_stored_position_is_never_refitted() {
    let puppet = support::puppet("rigged:sparse-grid-nonseparable");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let parameter = support::id(&expected, "parameter");

    let mut refitted = 0;
    for case in cases(&expected, "stored") {
        let found = deformation_at(&puppet, parameter, node, &at(case));
        assert_eq!(
            found,
            support::offsets(case, "expected"),
            "a stored keypoint's own coordinates returned something other than its own \
             binding values"
        );
        if found != support::offsets(case, "fit") {
            refitted += 1;
        }
    }
    assert!(
        refitted > 0,
        "no stored position differs from the separable fit of the stored data, so this \
         fixture cannot tell a refitting build from a correct one"
    );
}

/// GRID-4 — the fit is **global over the parameter's stored positions**, not
/// local to the cell the unstored position sits in.
///
/// `f(1, 0) + f(0, 1) − f(0, 0)` over the corners of its own cell is the case
/// riggers meet and is what the specification names, but it is a consequence
/// of the fit rather than the rule: where the stored data is not separable the
/// two differ, and the fixture commits both.
#[test]
fn grid_4_the_fit_is_global_over_the_stored_positions_not_local_to_the_cell() {
    let puppet = support::puppet("rigged:sparse-grid-nonseparable");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let parameter = support::id(&expected, "parameter");

    for case in cases(&expected, "cases") {
        let name = case["name"].as_str().expect("a case names itself");
        let found = deformation_at(&puppet, parameter, node, &at(case));
        assert_eq!(
            found,
            support::offsets(case, "expected"),
            "{name}: not the least-squares separable fit over every stored position"
        );
        assert_ne!(
            found,
            support::offsets(case, "local"),
            "{name}: the unstored position was completed from its own cell's three corners"
        );
        assert_ne!(
            found,
            support::offsets(case, "identity"),
            "{name}: the unstored position contributed the identity"
        );
        if !case["renormalised"].is_null() {
            assert_ne!(
                found,
                support::offsets(case, "renormalised"),
                "{name}: the unstored position was dropped and the stored ones renormalised"
            );
        }
    }

    // And where every candidate agrees, they agree: a cell whose four corners
    // are all stored evaluates to the plain bilinear interpolation of them,
    // whatever rule a build uses for what is unstored elsewhere.
    for case in cases(&expected, "agrees") {
        let name = case["name"].as_str().expect("a case names itself");
        assert_eq!(
            deformation_at(&puppet, parameter, node, &at(case)),
            support::offsets(case, "expected"),
            "{name}: a cell with four stored corners stopped being plain bilinear"
        );
    }
}

/// GRID-5 — outside a parameter's stored coordinates the behaviour **holds**,
/// per axis, and holding is a clamp on the **coordinate** rather than a lookup
/// of a stored value.
///
/// The distinction is only visible on a sparse grid: where the held coordinate
/// lands on an unstored position, the value held is that position's separable
/// extension. A build holding *the last stored keypoint's* value instead
/// agrees everywhere else and differs here.
#[test]
fn grid_5_outside_the_stored_coordinates_each_axis_holds() {
    let puppet = support::puppet("rigged:sparse-grid-nonseparable");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let parameter = support::id(&expected, "parameter");

    for case in cases(&expected, "held") {
        let name = case["name"].as_str().expect("a case names itself");
        let found = deformation_at(&puppet, parameter, node, &at(case));
        assert_eq!(
            found,
            support::offsets(case, "expected"),
            "{name}: outside the stored coordinates the value did not hold"
        );
        for other in ["extrapolated", "identity"] {
            if case[other].is_null() {
                continue;
            }
            assert_ne!(
                found,
                support::offsets(case, other),
                "{name}: outside the stored coordinates the build {other}"
            );
        }
    }
}

/// GRID-6 — an unstored position under a **transform** binding behaves exactly
/// as an authored one would, and the identity it is **not** given is `1` for
/// scale rather than `0`.
///
/// A literal zero in the scale slot is not a non-contribution: it collapses
/// the node the first time the parameter reaches the corner. The pair of
/// fixtures differ in one thing — whether the fourth keypoint is authored at
/// the separable value — so any build that treats the unstored corner as
/// anything else separates them.
#[test]
fn grid_6_an_unstored_position_under_a_transform_binding_is_the_authored_one() {
    let unstored = support::puppet("rigged:sparse-grid-transform");
    let authored = support::puppet("rigged:sparse-grid-transform-authored");
    let expected = support::expectations(&unstored);
    let node = support::id(&expected, "node");
    let parameter = support::id(&expected, "parameter");
    let corner = at(&expected);

    let authored_parameter = support::id(&support::expectations(&authored), "parameter");
    assert_eq!(
        transform_bits_at(&unstored, parameter, node, &corner),
        transform_bits_at(&authored, authored_parameter, node, &corner),
        "the unstored corner does not behave as the same corner authored at the separable \
         value"
    );

    // Non-vacuity, as `GRID-2` guards itself: the two puppets differ only in
    // the fourth keypoint, so a build that applies no transform binding at all
    // returns the node's rest transform for both and satisfies the equality
    // above — and the determinant below, which is then `1`. Asserting the
    // corner differs from the parameter's origin position is what makes the
    // binding observable, and so what makes this criterion able to fail.
    let origin = vec![0.0; corner.len()];
    assert_ne!(
        transform_bits_at(&unstored, parameter, node, &corner),
        transform_bits_at(&unstored, parameter, node, &origin),
        "the transform binding contributes nothing at the unstored corner, so the equality \
         above holds vacuously and this criterion asserts nothing"
    );

    // The named disaster, asserted on its own so that it fails by its own
    // name: a scale slot extended to a literal zero has no inverse.
    let mut runtime = rigel_runtime::Runtime::install(unstored.clone());
    let handle = support::parameter_handle(&runtime, parameter);
    runtime
        .drive_parameter(handle, &corner)
        .expect("the fixture's grid parameter has no other base driver");
    runtime.advance(support::frame());
    let handle = support::node_handle(&runtime, node);
    let linear = runtime.pose().transform(handle).linear;
    let determinant = linear[0][0] * linear[1][1] - linear[0][1] * linear[1][0];
    assert!(
        determinant != 0.0 && determinant.is_finite(),
        "the node collapsed at the unstored corner — a zero in the scale slot is not a \
         non-contribution"
    );
}

/// GRID-7 — where the stored positions leave the fit **underdetermined** the
/// minimum-norm one is taken, which puts each unstored position at the mean of
/// what the stored ones imply.
///
/// Two stored positions on a diagonal are the case: each has its row fitted
/// from one of them and its column from the other, with nothing relating the
/// two halves. The minimum-norm fit is the one choice symmetric between the
/// axes, which is the whole of its justification and is why the expectation is
/// the plain mean.
#[test]
fn grid_7_an_underdetermined_fit_takes_the_minimum_norm_one() {
    let puppet = support::puppet("rigged:sparse-grid-diagonal");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let parameter = support::id(&expected, "parameter");

    for case in cases(&expected, "cases") {
        let name = case["name"].as_str().expect("a case names itself");
        let found = deformation_at(&puppet, parameter, node, &at(case));
        assert_eq!(
            found,
            support::offsets(case, "expected"),
            "{name}: the underdetermined fit is not the minimum-norm one"
        );
        assert_ne!(
            found,
            support::offsets(case, "identity"),
            "{name}: the unstored position contributed the identity"
        );
        assert_ne!(
            found,
            support::offsets(case, "nearest"),
            "{name}: the unstored position took the value its own row implies rather than \
             the mean of the two, which is not symmetric between the axes"
        );
    }
}

/// GRID-8 — a sparse grid is **legal**, and installing and evaluating one
/// writes nothing back.
///
/// A derived grid means an absence is an absence rather than a violation, so
/// no completeness rule exists to repair it. The loading-and-validating half
/// is `crates/rigel-format/tests/acceptance/`'s; what is here is that the pass
/// does not materialise the position it filled.
#[test]
fn grid_8_a_sparse_grid_is_legal_and_evaluating_one_writes_nothing_back() {
    let scratch = support::Scratch::new("grid-8");
    let puppet = support::puppet("rigged:sparse-grid");
    let before = support::saved_bytes(&puppet, &scratch, "before.rigel2d");

    let expected = support::expectations(&puppet);
    let parameter = support::id(&expected, "parameter");
    let mut runtime = rigel_runtime::Runtime::install(puppet);
    let handle = support::parameter_handle(&runtime, parameter);
    runtime
        .drive_parameter(handle, &[1.0, 1.0])
        .expect("the pupil parameter has no other base driver");
    for _ in 0..4 {
        runtime.advance(support::frame());
    }

    assert_eq!(
        before,
        support::saved_bytes(runtime.puppet(), &scratch, "after.rigel2d"),
        "evaluating a sparse grid left the filled position in the file"
    );
}
