//! The separable extension, over the committed corpus.
//!
//! **Not an acceptance test, and deliberately not in `tests/acceptance/`.**
//! Written by the implementer of the rule it judges, which is why it is not
//! one (`docs/testing.md`): tests written by the author of the code encode the
//! code's assumptions. The criterion that was owed when this was written now
//! exists — section S of `docs/requirements/puppet-acceptance.md`, commissioned
//! design-blind, with `GRID-1` asserting the same thing over the same fixture
//! and the same two alternatives. This survives as the implementer's own
//! check, and section S is what actually accepts the rule.
//!
//! What this is instead is the reader `rigged:sparse-grid` needs. That fixture
//! commits, at three positions, what the separable extension gives and what
//! each of the two rules it replaced gives there — the identity rule that
//! shipped at task 5, and dropping the unstored position and renormalising
//! over the three that are stored. This asserts which of the three the build
//! agrees with, so that the corpus can tell them apart at all: before the
//! fixture existed every two-dimensional parameter in it was a complete grid,
//! where all three rules agree.

#[path = "acceptance/support.rs"]
mod support;

/// `docs/evaluation.md` section 3, over a file rather than over a hand-built
/// subject: an unstored grid position takes the value the stored ones imply if
/// the two axes do not interact.
#[test]
fn an_unstored_grid_position_takes_the_separable_extension() {
    let puppet = support::puppet("rigged:sparse-grid");
    let committed = support::expectations(&puppet);
    let parameter = support::id(&committed, "parameter");
    let node = support::id(&committed, "node");

    let mut runtime = rigel_runtime::Runtime::install(puppet);
    let parameter = support::parameter_handle(&runtime, parameter);
    let node = support::node_handle(&runtime, node);

    let cases = committed["cases"]
        .as_array()
        .expect("the fixture commits its cases");
    assert!(!cases.is_empty(), "the fixture commits no case");
    for case in cases {
        let name = case["name"].as_str().expect("a case names itself");
        let at: Vec<f64> = case["at"]
            .as_array()
            .expect("a case names where it drives the parameter")
            .iter()
            .map(|coordinate| coordinate.as_f64().expect("a coordinate"))
            .collect();

        runtime
            .drive_parameter(parameter, &at)
            .expect("the pupil parameter has no other base driver");
        runtime.advance(support::frame());
        let evaluated = runtime.pose().deformation(node).to_vec();

        assert_eq!(
            evaluated,
            support::offsets(case, "expected"),
            "{name}: the unstored grid position is not the separable extension"
        );
        for superseded in ["identity", "renormalised"] {
            if case[superseded].is_null() {
                continue;
            }
            assert_ne!(
                evaluated,
                support::offsets(case, superseded),
                "{name}: this build agrees with {superseded}, which is the rule the \
                 extension replaced"
            );
        }
    }
}
