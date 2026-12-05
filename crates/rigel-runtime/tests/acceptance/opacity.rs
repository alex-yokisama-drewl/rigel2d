//! Section O's opacity rows — `OPA-6` … `OPA-9`, the composition half.
//!
//! Written from `docs/requirements/puppet-acceptance.md` section O and
//! `docs/evaluation.md` stage 4's *Opacity multiplies* bullet and the two
//! beneath it, **without sight of an implementation**: nothing evaluates an
//! opacity yet, which is why every test here fails on
//! [`support::opacity_of`]. A criterion is confirmed by a test that is written
//! and fails for the stated reason.
//!
//! **The stored half is elsewhere.** That a node and a binding carry an
//! opacity, what the validator refuses, and that the fields round-trip are
//! `OPA-1` … `OPA-5` and `VAL-34`/`VAL-39`, asserted in
//! `crates/rigel-format/tests/acceptance/drawing.rs`. This module carries the
//! half that needs a pass to have run.
//!
//! # The rule, in four clauses
//!
//! - opacity **multiplies**, and the node's **stored** opacity is one of the
//!   factors;
//! - a contribution that changes nothing is **`1`**;
//! - **each factor is clamped to `[0, 1]` as it enters the product**, not the
//!   product afterwards;
//! - a **non-finite** factor resolves to **`1`**.
//!
//! # Why the third clause needs a fixture nobody would think to build
//!
//! A *stored* factor is bounded by the validator at both ends. A **completed**
//! one is not: an unstored grid position is the separable extension of the
//! stored ones, and the extension of corners `1`, `1` and `0` is `2`. So a
//! lawful file reaches a factor outside the range, and where the clamp sits
//! decides the picture. `rigged:opacity-sparse-overshoot` and
//! `…-undershoot` are built for exactly that, and their arithmetic is derived
//! by hand on the fixture builder.
//!
//! Criteria tagged `judgment` or `gate` have no test anywhere. Section O has
//! none among the `OPA-` rows, so this module asserts all four.

use rigel_format::{BindingValues, Id, Puppet};

use crate::support;

/// One frame at a stated parameter position, and the opacity it left on a
/// node.
///
/// A fresh install per sample, for `grid.rs`'s reason: the pass never
/// iterates and nothing here plays an animation, so one frame is the whole of
/// it, and a fresh runtime keeps one case from inheriting the last one's
/// physics state.
fn opacity_at(puppet: &Puppet, parameters: &[Id], at: &[f64], node: Id) -> f32 {
    let mut runtime = rigel_runtime::Runtime::install(puppet.clone());
    for (index, parameter) in parameters.iter().enumerate() {
        let handle = support::parameter_handle(&runtime, *parameter);
        runtime
            .drive_parameter(handle, &at[index..index + 1])
            .expect("the fixture's fade parameters have no other base driver");
    }
    runtime.advance(support::frame());
    let node = support::node_handle(&runtime, node);
    support::opacity_of(runtime.pose(), node)
}

/// The same, for a fixture whose parameters are two-dimensional: one position
/// per parameter rather than one coordinate.
fn opacity_at_position(puppet: &Puppet, parameters: &[Id], at: &[f64], node: Id) -> f32 {
    let mut runtime = rigel_runtime::Runtime::install(puppet.clone());
    for parameter in parameters {
        let handle = support::parameter_handle(&runtime, *parameter);
        runtime
            .drive_parameter(handle, at)
            .expect("the fixture's grid parameters have no other base driver");
    }
    runtime.advance(support::frame());
    let node = support::node_handle(&runtime, node);
    support::opacity_of(runtime.pose(), node)
}

/// `OPA-6`: opacity multiplies, and the node's own stored opacity is one of
/// the factors.
///
/// `rigged:opacity-multi` gives the hair part a stored opacity of `0.5` and
/// two `opacity` bindings on two parameters. Its committed cases carry, beside
/// the expected product, what the two wrong readings give — the sum, and the
/// product taken over the bindings alone. Three different numbers at every
/// case, so each wrong build lands where the others do not.
///
/// **Wrong build:** sums, under which a contribution that changes nothing
/// would have to be `-1` to fade anything and two half-opacities annihilate;
/// or ignores the stored opacity, which agrees with the rule on every node
/// whose stored value is `1` — every other node in the corpus.
#[test]
fn opa_6_opacity_multiplies_over_the_stored_value_and_every_contribution() {
    let puppet = support::puppet("rigged:opacity-multi");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let parameters = support::ids(&expected, "parameters");

    let cases = expected["cases"].as_array().expect("the committed cases");
    assert!(
        cases.len() >= 2,
        "the fixture commits the two-halves case and the identity case"
    );
    for case in cases {
        let name = case["name"].as_str().expect("a case is named");
        let at: Vec<f64> = case["at"]
            .as_array()
            .expect("a case names where to drive")
            .iter()
            .map(|v| v.as_f64().expect("a coordinate"))
            .collect();
        let got = opacity_at(&puppet, &parameters, &at, node);
        let want = support::number(case, "expected") as f32;
        assert_eq!(
            got, want,
            "{name}: the product of the stored value and every contribution"
        );

        // Each wrong reading, named by the fixture, asserted against
        // separately — so a failure says *which* rule the build used rather
        // than only that the number was wrong.
        if case.get("summed").is_some() {
            let summed = support::number(case, "summed") as f32;
            assert_ne!(got, summed, "{name}: opacity is not additive");
        }
        if case.get("bindings_alone").is_some() {
            let alone = support::number(case, "bindings_alone") as f32;
            assert_ne!(
                got, alone,
                "{name}: the node's own stored opacity is one of the factors"
            );
        }
    }
}

/// `OPA-7`: a contribution that changes nothing is `1`.
///
/// Driven to the keypoints at which both bindings store `1`, the node's
/// opacity is its **stored** value, bit for bit.
///
/// **Wrong build:** carries the additive identity over and treats `0` as *no
/// change*, so a binding a rigger authored to do nothing blanks the part — a
/// failure invisible until someone authors a neutral keypoint, which is the
/// first thing a rigger does.
#[test]
fn opa_7_a_contribution_that_changes_nothing_is_one() {
    let puppet = support::puppet("rigged:opacity-multi");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let parameters = support::ids(&expected, "parameters");
    let stored = support::number(&expected, "stored_opacity") as f32;

    let case = expected["cases"]
        .as_array()
        .expect("the committed cases")
        .iter()
        .find(|case| case["name"] == "both_contributions_change_nothing")
        .expect("the fixture commits the identity case");
    let at: Vec<f64> = case["at"]
        .as_array()
        .expect("a case names where to drive")
        .iter()
        .map(|v| v.as_f64().expect("a coordinate"))
        .collect();

    let got = opacity_at(&puppet, &parameters, &at, node);
    assert_eq!(
        got.to_bits(),
        stored.to_bits(),
        "two contributions of `1` leave the stored opacity exactly"
    );
}

/// `OPA-7`, second half: a binding whose every value is `1` leaves the node
/// bit-identical to a control puppet with that binding absent.
///
/// Stronger than the first half, which a build that special-cased *all
/// contributions are 1* would also pass. Here one binding is the identity and
/// the other is not, so the identity one has to vanish from a product that
/// still has work to do.
#[test]
fn opa_7_an_all_identity_binding_is_the_same_as_no_binding() {
    let puppet = support::puppet("rigged:opacity-multi");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let parameters = support::ids(&expected, "parameters");

    // The second parameter stays at its neutral keypoint, where its binding
    // stores `1`; the first is driven away from its own.
    let at = [1.0, 0.0];
    let with = opacity_at(&puppet, &parameters, &at, node);

    // The control: the same puppet with the second binding removed. The
    // parameter stays, so nothing else about the file changes.
    let mut control = puppet.clone();
    let second = parameters[1];
    control
        .bindings
        .retain(|binding| binding.parameter != second);
    let without = opacity_at(&control, &parameters[..1], &at[..1], node);

    assert_eq!(
        with.to_bits(),
        without.to_bits(),
        "a binding contributing `1` everywhere is the same as no binding at all"
    );
}

/// `OPA-8`: each factor is clamped as it enters the product, and the two
/// clamping points are two different pictures from one file.
///
/// On `rigged:opacity-sparse-overshoot` the completed factor is `1.625`, from
/// a file in which every stored number is inside `[0, 1]`. Clamping each
/// factor gives `1 × 0.5`; clamping the product gives `1.625 × 0.5 = 0.8125`,
/// **which is in range already** — so the result-clamping build is not caught
/// by its own clamp, and the part the rigger faded to half comes back at four
/// fifths.
///
/// The fixture also commits what completing the corner from its own cell
/// gives, which is a third number: this grid is two cells wide and two cells
/// tall precisely so that the per-cell build is separable from the correct one
/// here as well.
#[test]
fn opa_8_a_completed_factor_above_one_is_clamped_before_it_multiplies() {
    let puppet = support::puppet("rigged:opacity-sparse-overshoot");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let parameters = support::ids(&expected, "parameters");
    let at: Vec<f64> = expected["at"]
        .as_array()
        .expect("the committed position")
        .iter()
        .map(|v| v.as_f64().expect("a coordinate"))
        .collect();

    let got = opacity_at_position(&puppet, &parameters, &at, node);
    assert_eq!(
        got,
        support::number(&expected, "expected") as f32,
        "the completed factor is clamped to `[0, 1]` before it multiplies"
    );
    assert_ne!(
        got,
        support::number(&expected, "result_clamped") as f32,
        "the product is not what is clamped — an overshoot would eat the authored value"
    );
    assert_ne!(
        got,
        support::number(&expected, "completed_per_cell") as f32,
        "the completion is the whole parameter's fit, not the holding cell's shortcut"
    );
}

/// `OPA-8`, the sign case: two completed factors each below zero.
///
/// **Two negatives multiply to a positive**, so this is where clamping last
/// brings back a part the rigger hid rather than merely brightening a faded
/// one. A single negative factor would not separate the two readings — clamped
/// either way it gives zero — which is why `rigged:opacity-sparse-undershoot`
/// carries two bindings.
#[test]
fn opa_8_two_completed_factors_below_zero_do_not_multiply_to_a_positive() {
    let puppet = support::puppet("rigged:opacity-sparse-undershoot");
    let expected = support::expectations(&puppet);
    let node = support::id(&expected, "node");
    let parameters = support::ids(&expected, "parameters");
    let at: Vec<f64> = expected["at"]
        .as_array()
        .expect("the committed position")
        .iter()
        .map(|v| v.as_f64().expect("a coordinate"))
        .collect();

    let got = opacity_at_position(&puppet, &parameters, &at, node);
    assert_eq!(
        got,
        support::number(&expected, "expected") as f32,
        "each factor is clamped to zero, so the part stays hidden"
    );
    assert_ne!(
        got,
        support::number(&expected, "result_clamped") as f32,
        "two negative factors must not multiply back into a visible part"
    );
    assert!(got == 0.0, "the part the rigger hid is hidden: got {got}");
}

/// `OPA-8`, the range half: whatever the validator admits, the evaluated
/// opacity is inside `[0, 1]`.
///
/// Over every fixture in the corpus that carries an opacity binding, at every
/// stored keypoint position of the parameter it reads. A property test in the
/// sense that matters here — it ranges over the corpus rather than over
/// generated numbers, because what the validator admits is what the corpus's
/// accepted files carry.
///
/// **The corpus is enumerated rather than listed.** The first version of this
/// named four fixtures and said *every*, which was false the moment a fifth
/// opacity fixture landed — and since `rigged` itself carries an opacity
/// binding, every `rigged:` variant is one. Found at review, 2026-12-05; the
/// assertion is unchanged and what it runs over is now what the sentence above
/// says.
///
/// A parameter another **base driver** owns — a channel mapping, a physics
/// output — cannot be driven through this surface at all, which is
/// `at-most-one-base-driver` working as specified rather than a gap here. Such
/// a parameter is covered at its rest position with every other node.
#[test]
fn opa_8_the_evaluated_opacity_is_always_within_range() {
    let mut carried = 0;
    for fixture in support::catalogue() {
        if !fixture.accepted {
            continue;
        }
        let name = fixture.name.as_str();
        let puppet = support::puppet(name);
        let driven: Vec<Id> = puppet
            .bindings
            .iter()
            .filter(|binding| matches!(binding.values, BindingValues::Opacity(_)))
            .map(|binding| binding.parameter)
            .collect();
        if driven.is_empty() {
            continue;
        }
        carried += 1;

        // Every stored keypoint position of every parameter an opacity
        // binding reads, and the rest position each puppet starts at.
        let mut positions: Vec<(Id, Vec<f64>)> = Vec::new();
        for parameter in &driven {
            for keypoint in &puppet
                .parameters
                .iter()
                .find(|held| held.id == *parameter)
                .expect("a binding names a parameter of its own puppet")
                .keypoints
            {
                positions.push((*parameter, keypoint.position.clone()));
            }
        }

        let mut runtime = rigel_runtime::Runtime::install(puppet.clone());
        for (parameter, at) in positions {
            let handle = support::parameter_handle(&runtime, parameter);
            // Refused where another base driver owns the parameter, which is
            // a fact about the fixture rather than a case to assert around.
            let _ = runtime.drive_parameter(handle, &at);
            runtime.advance(support::frame());
            let pose = runtime.pose();
            for &node in runtime.nodes() {
                let opacity = support::opacity_of(pose, node);
                assert!(
                    (0.0..=1.0).contains(&opacity),
                    "{name} at {at:?}: every evaluated opacity is within `[0, 1]`, \
                     got {opacity}"
                );
            }
        }
    }
    assert!(
        carried > 1,
        "the corpus carries opacity bindings on more than one fixture, so a walk \
         finding one has stopped finding them"
    );
}

/// `OPA-9`: a non-finite factor resolves to `1`, not to `0`.
///
/// **An injection test, permanently.** No lawful file is known to reach a
/// non-finite factor — the completion is finite arithmetic over values the
/// validator has already bounded — so this guards a stage boundary rather than
/// a case a fixture can exhibit, and a later reader should not file it as
/// owing one. `docs/evaluation.md` stage 4 says so in terms.
///
/// **Wrong build:** resolves to `0`, under which a transient non-finite value
/// makes a part vanish on stream and come back, which reads as a rendering
/// fault and is unreproducible. It is also the value a build reaches by
/// initialising an accumulator to zero, which is why the direction is worth a
/// test of its own.
#[test]
fn opa_9_a_non_finite_factor_resolves_to_one() {
    let stored = 0.5f32;
    for factor in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let got = support::opacity_from_factors(stored, &[factor]);
        assert_eq!(
            got, stored,
            "a non-finite factor contributes `1`, leaving the stored opacity"
        );
        assert_ne!(got, 0.0, "it does not resolve to zero and hide the art");
    }

    // And beside a finite one, so that a build which returns the stored value
    // whenever anything is non-finite is caught too: the finite factor still
    // has to apply.
    let got = support::opacity_from_factors(stored, &[f32::NAN, 0.5]);
    assert_eq!(
        got, 0.25,
        "the non-finite factor contributes `1`; the finite one still multiplies"
    );
}
