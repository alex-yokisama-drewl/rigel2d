//! Channel mapping, parameter order, and what a lost source means.
//! `MAP-1` … `MAP-4`, `ORD-1`, `LOST-1` … `LOST-4`.
//!
//! Every one of these has a stored half already asserted in
//! `crates/rigel-format/tests/acceptance/`. What is here is the half that
//! needs the runtime: the list Live is offered, the value a mapping produces,
//! and what starts when a scene says something happened.

use rigel_format::{Id, Puppet};
use rigel_runtime::{Runtime, SceneEvent};

use crate::support;

/// The parameters Live offers, by identifier, in the order it offers them.
fn offered(runtime: &Runtime) -> Vec<Id> {
    runtime
        .mapping_targets()
        .into_iter()
        .map(|parameter| runtime.parameter_id(parameter))
        .collect()
}

/// Connects every channel a mapping names and sends `value` on each.
///
/// A mapping names one channel **per axis** of the parameter it feeds, so
/// *the channel the mapping names* is a list: driving the parameter means
/// driving all of them.
fn send(runtime: &mut Runtime, mapping: &rigel_format::ChannelMapping, value: f64) {
    for name in &mapping.channel {
        let channel = runtime
            .connect_channel(name)
            .expect("the channel the mapping names");
        runtime
            .set_channel(channel, value)
            .expect("a channel value on its own range is accepted");
    }
}

/// Every parameter a channel mapping feeds.
fn mapped(puppet: &Puppet) -> Vec<Id> {
    puppet
        .channel_mappings
        .iter()
        .map(|mapping| mapping.parameter)
        .collect()
}

/// The order the file asks for: by stored presentation order, ties by
/// identifier, a parameter carrying none after those that do.
///
/// Written here rather than read from the runtime, because this is the
/// expectation `ORD-1` is asserted against.
fn presentation_order(puppet: &Puppet, among: &[Id]) -> Vec<Id> {
    let mut parameters: Vec<&rigel_format::Parameter> = puppet
        .parameters
        .iter()
        .filter(|parameter| among.contains(&parameter.id))
        .collect();
    parameters
        .sort_by_key(|parameter| (parameter.order.is_none(), parameter.order, parameter.id.0));
    parameters.iter().map(|parameter| parameter.id).collect()
}

/// ORD-1 — **parameter order is stored and presented.**
///
/// The round-trip half is `crates/rigel-format/tests/acceptance/`'s. What is
/// here is that Live's mapping list is in the rigger's order and that nothing
/// resolves through it: reordering changes no identifier and no reference.
#[test]
fn ord_1_the_mapping_list_is_in_the_riggers_order() {
    let puppet = support::puppet("rigged:ordered-parameters");
    let runtime = Runtime::install(support::puppet("rigged:ordered-parameters"));
    let presented = offered(&runtime);
    assert!(
        presented.len() > 1,
        "the fixture must offer more than one parameter for an order to be visible"
    );
    assert_eq!(
        presented,
        presentation_order(&puppet, &presented),
        "the mapping list is not in the order the rigger set"
    );
    assert_ne!(
        presented,
        {
            let mut by_identifier = presented.clone();
            by_identifier.sort_by_key(|id| id.0);
            by_identifier
        },
        "the fixture's stored order equals identifier order, so this asserts nothing"
    );

    // Reordering resolves nothing differently.
    let mut reordered = support::puppet("rigged:ordered-parameters");
    for parameter in &mut reordered.parameters {
        parameter.order = parameter.order.map(|order| -order);
    }
    let after = Runtime::install(reordered.clone());
    assert_eq!(
        puppet.parameters.iter().map(|p| p.id).collect::<Vec<_>>(),
        reordered
            .parameters
            .iter()
            .map(|p| p.id)
            .collect::<Vec<_>>(),
        "reordering changed an identifier"
    );
    for binding in &puppet.bindings {
        let same = reordered
            .bindings
            .iter()
            .find(|b| b.id == binding.id)
            .expect("the binding survived");
        assert_eq!(
            (binding.parameter, binding.target),
            (same.parameter, same.target),
            "reordering changed what a binding refers to"
        );
    }
    assert_ne!(
        presented,
        offered(&after),
        "reversing every stored order left the presented order unchanged"
    );
}

/// MAP-1 — **`mappable: false` hides, and does not forbid.**
#[test]
fn map_1_an_unmappable_parameter_carrying_no_mapping_is_not_offered() {
    let puppet = support::puppet("rigged:ordered-parameters");
    let fed = mapped(&puppet);
    let hidden: Vec<Id> = puppet
        .parameters
        .iter()
        .filter(|parameter| !parameter.mappable && !fed.contains(&parameter.id))
        .map(|parameter| parameter.id)
        .collect();
    assert!(
        !hidden.is_empty(),
        "the fixture must carry a parameter declared not mappable and carrying no mapping"
    );

    let runtime = Runtime::install(support::puppet("rigged:ordered-parameters"));
    let offered = offered(&runtime);
    for parameter in hidden {
        assert!(
            !offered.contains(&parameter),
            "{parameter:?} declares itself unmappable and carries no mapping, and is offered"
        );
    }
}

/// MAP-2 — **a mapped parameter is mappable whatever the file says**, and its
/// mapping evaluates.
///
/// There is no state in which a file calls a parameter unmappable while
/// something is in fact mapped to it: that state is the one a streamer cannot
/// get out of without opening Studio.
#[test]
fn map_2_a_mapped_parameter_is_offered_whatever_the_flag_says() {
    let puppet = support::puppet("rigged:ordered-parameters");
    let fed = mapped(&puppet);
    let mapping = puppet
        .channel_mappings
        .iter()
        .find(|mapping| {
            puppet
                .parameters
                .iter()
                .any(|parameter| parameter.id == mapping.parameter && !parameter.mappable)
        })
        .expect("the fixture must carry a mapping onto a parameter declared unmappable")
        .clone();
    assert!(fed.contains(&mapping.parameter));

    let mut runtime = Runtime::install(support::puppet("rigged:ordered-parameters"));
    assert!(
        offered(&runtime).contains(&mapping.parameter),
        "a parameter something is mapped to was hidden"
    );

    let before = runtime
        .pose()
        .parameter(support::parameter_handle(&runtime, mapping.parameter))
        .to_vec();
    send(&mut runtime, &mapping, 1.0);
    runtime.advance(support::frame());
    assert_ne!(
        runtime
            .pose()
            .parameter(support::parameter_handle(&runtime, mapping.parameter))
            .to_vec(),
        before,
        "the mapping onto the unmappable parameter does not evaluate"
    );
}

/// MAP-3 — **the derived value is never written back.**
#[test]
fn map_3_the_derived_mappable_value_is_never_stored() {
    let puppet = support::puppet("rigged:ordered-parameters");
    let mapping = puppet
        .channel_mappings
        .iter()
        .find(|mapping| {
            puppet
                .parameters
                .iter()
                .any(|parameter| parameter.id == mapping.parameter && !parameter.mappable)
        })
        .expect("a mapping onto a parameter declared unmappable")
        .clone();

    let mut runtime = Runtime::install(support::puppet("rigged:ordered-parameters"));
    send(&mut runtime, &mapping, 1.0);
    runtime.advance(support::frame());

    let scratch = support::Scratch::new("map-3");
    let path = scratch.join("saved.rigel2d");
    rigel_format::save(runtime.puppet(), &path).expect("the puppet saves");
    let reloaded = rigel_format::load(&path).expect("it loads").puppet;
    assert!(
        !reloaded
            .parameters
            .iter()
            .find(|parameter| parameter.id == mapping.parameter)
            .expect("the parameter")
            .mappable,
        "the derived value was written back, destroying what the rigger set"
    );

    // Remove the mapping, and the parameter is hidden again.
    let mut without = reloaded;
    without
        .channel_mappings
        .retain(|other| other.id != mapping.id);
    let runtime = Runtime::install(without);
    assert!(
        !offered(&runtime).contains(&mapping.parameter),
        "removing the mapping left the parameter offered"
    );
}

/// MAP-4 — **the flag is not inferred from animation.**
///
/// Under additive composition a parameter may legitimately be both mapped and
/// animated, so *is it animated* answers the wrong question.
#[test]
fn map_4_the_flag_is_not_inferred_from_whether_a_parameter_is_animated() {
    let puppet = support::puppet("rigged:ordered-parameters");
    let animated: Vec<Id> = puppet
        .animations
        .iter()
        .flat_map(|animation| animation.tracks.iter())
        .map(|track| track.parameter)
        .collect();
    let both = puppet
        .parameters
        .iter()
        .find(|parameter| {
            animated.contains(&parameter.id) && mapped(&puppet).contains(&parameter.id)
        })
        .expect("the fixture must carry a parameter both mapped and animated")
        .clone();

    let runtime = Runtime::install(support::puppet("rigged:ordered-parameters"));
    assert_eq!(
        runtime
            .puppet()
            .parameters
            .iter()
            .find(|parameter| parameter.id == both.id)
            .expect("the parameter")
            .mappable,
        both.mappable,
        "installing a puppet changed the flag the author set"
    );

    // Setting the flag changes nothing about whether the parameter may be
    // animated: the track drives it identically either way.
    let driven_with = |mappable: bool| {
        let mut puppet = support::puppet("rigged:ordered-parameters");
        puppet
            .parameters
            .iter_mut()
            .find(|parameter| parameter.id == both.id)
            .expect("the parameter")
            .mappable = mappable;
        let animation = puppet
            .animations
            .iter()
            .find(|animation| {
                animation
                    .tracks
                    .iter()
                    .any(|track| track.parameter == both.id)
            })
            .expect("the animation")
            .id;
        let mut runtime = Runtime::install(puppet);
        let handle = runtime.animation(animation).expect("the animation");
        runtime.play(handle);
        runtime.seek(handle, 0.5);
        runtime.advance(support::step(0.0));
        runtime
            .pose()
            .parameter(support::parameter_handle(&runtime, both.id))
            .to_vec()
    };
    assert_eq!(
        driven_with(true),
        driven_with(false),
        "the mappable flag changed whether the parameter may be animated"
    );
}

/// LOST-1 — **a lost source rests its parameters at neutral, not at zero's
/// image.**
///
/// The fixture's response curve takes a channel value of zero to something
/// other than the parameter's neutral keypoint, which is what makes the two
/// distinguishable: a build feeding zeros through the curve leaves the puppet
/// subtly off-pose, and every other fixture would hide it.
#[test]
fn lost_1_a_lost_source_rests_its_parameters_at_the_neutral_keypoint() {
    let puppet = support::puppet("rigged:off-centre-curve");
    let expected = support::expectations(&puppet);
    let parameter = support::id(&expected, "parameter");
    let channel_name = expected["channel"].as_str().expect("a channel name");

    let mut runtime = Runtime::install(support::puppet("rigged:off-centre-curve"));
    let channel = runtime.connect_channel(channel_name).expect("the channel");
    runtime
        .set_channel(channel, support::number(&expected, "channel_value"))
        .expect("the fixture's own channel value is accepted");
    runtime.advance(support::frame());
    assert_eq!(
        runtime
            .pose()
            .parameter(support::parameter_handle(&runtime, parameter))
            .to_vec(),
        vec![support::number(&expected, "when_present") as f32],
        "with the source present at zero, the parameter is not the curve's value there"
    );

    runtime.lose_sources();
    runtime.advance(support::frame());
    assert_eq!(
        runtime
            .pose()
            .parameter(support::parameter_handle(&runtime, parameter))
            .to_vec(),
        vec![support::number(&expected, "when_lost") as f32],
        "with the source lost, the parameter is not its neutral keypoint"
    );
}

/// LOST-2 — **the signal carries no payload.**
///
/// Asserted over the type and by serialising it. The destructuring is the
/// half that lasts: a field added to [`SceneEvent`] stops this compiling,
/// where an assertion over today's serialised form would quietly start
/// carrying it.
#[test]
fn lost_2_a_scene_event_carries_no_payload() {
    let event = SceneEvent::source_lost();
    let SceneEvent { name } = &event;
    assert_eq!(name, SceneEvent::SOURCE_LOST);
    assert_eq!(
        event.to_string(),
        SceneEvent::SOURCE_LOST,
        "a scene event serialises to something other than its own name"
    );
    for forbidden in ["port", "address", "scene", "tracker", "127.0.0.1", "@"] {
        assert!(
            !event.to_string().contains(forbidden),
            "the serialised event carries {forbidden:?}"
        );
    }
}

/// The animations of `rigged:triggered`, by the event each waits on.
fn triggered_by(puppet: &Puppet, event: &str) -> Vec<Id> {
    puppet
        .animations
        .iter()
        .filter(|animation| {
            animation
                .triggers
                .iter()
                .any(|trigger| trigger.event == event)
        })
        .map(|animation| animation.id)
        .collect()
}

/// LOST-3 — **an event name nothing raises never fires and is not invalid.**
///
/// The validates-and-saves half is
/// `crates/rigel-format/tests/acceptance/`'s.
///
/// # Which animation is *the animation behind the unraised name*
///
/// The one whose triggers name **only** events nothing raises. An animation
/// that also waits on the load event is started by that, so it says nothing
/// about the unraised one — and `rigged:triggered`'s first animation is
/// exactly that, which is why the fixture now carries a second waiting on the
/// unraised name alone. Both halves of this criterion are asserted here: the
/// one nothing raised did not start, and *the other triggers are unaffected*
/// — the animations behind the raised events did.
#[test]
fn lost_3_an_event_nothing_raises_never_fires() {
    let puppet = support::puppet("rigged:triggered");
    let raised = [SceneEvent::ON_LOAD, SceneEvent::SOURCE_LOST];
    let waiting: Vec<Id> = puppet
        .animations
        .iter()
        .filter(|animation| {
            !animation.triggers.is_empty()
                && animation
                    .triggers
                    .iter()
                    .all(|trigger| !raised.contains(&trigger.event.as_str()))
        })
        .map(|animation| animation.id)
        .collect();
    assert!(
        !waiting.is_empty(),
        "the fixture must carry an animation waiting on an unraised name and nothing else,          or there is nothing here that a raised event does not already start"
    );

    let mut runtime = Runtime::install(support::puppet("rigged:triggered"));
    for event in [SceneEvent::on_load(), SceneEvent::source_lost()] {
        runtime.raise(&event);
    }
    for _ in 0..30 {
        runtime.advance(support::frame());
    }
    for animation in waiting {
        let handle = runtime.animation(animation).expect("the animation");
        assert!(
            !runtime.is_playing(handle),
            "{animation:?} waits on an event nothing raised and started anyway"
        );
    }
    // The other triggers are unaffected.
    for event in raised {
        for animation in triggered_by(&puppet, event) {
            let handle = runtime.animation(animation).expect("the animation");
            assert!(
                runtime.is_playing(handle),
                "{animation:?} waits on {event}, which was raised, and did not start"
            );
        }
    }
}

/// LOST-4 — **a trigger starts exactly the animation it lives on**, and
/// nothing is evaluated.
///
/// The rejection half — a trigger carrying any field beyond an event name is
/// unmarked data — is `crates/rigel-format/tests/acceptance/`'s.
#[test]
fn lost_4_a_trigger_starts_its_own_animation_and_no_other() {
    let puppet = support::puppet("rigged:triggered");
    for event in [SceneEvent::ON_LOAD, SceneEvent::SOURCE_LOST] {
        let its_own = triggered_by(&puppet, event);
        assert!(
            !its_own.is_empty(),
            "the fixture must carry a trigger for {event}"
        );

        let mut runtime = Runtime::install(support::puppet("rigged:triggered"));
        runtime.raise(&SceneEvent::named(event));
        runtime.advance(support::frame());

        for animation in &puppet.animations {
            let handle = runtime.animation(animation.id).expect("the animation");
            assert_eq!(
                runtime.is_playing(handle),
                its_own.contains(&animation.id),
                "raising {event} started the wrong set of animations"
            );
        }
    }
}

/// Every case `rigged:two-axis-mapping` commits: the values to send on each
/// of the parameter's channels, and what each axis must then read.
fn two_axis_cases(expected: &serde_json::Value) -> Vec<(String, Vec<f64>, Vec<f32>)> {
    expected["cases"]
        .as_array()
        .expect("the fixture commits its cases")
        .iter()
        .map(|case| {
            let name = case["name"].as_str().expect("a case name").to_owned();
            let sent: Vec<f64> = case["channel_values"]
                .as_array()
                .expect("a channel value per axis")
                .iter()
                .map(|v| v.as_f64().expect("a channel value"))
                .collect();
            let reads: Vec<f32> = case["expected"]
                .as_array()
                .expect("an expected value per axis")
                .iter()
                .map(|v| v.as_f64().expect("an expected value") as f32)
                .collect();
            (name, sent, reads)
        })
        .collect()
}

/// Installs `rigged:two-axis-mapping` and connects the channels it names, in
/// the order the fixture names them — which is axis order.
fn two_axis_runtime(expected: &serde_json::Value) -> (Runtime, Vec<rigel_runtime::ChannelHandle>) {
    let mut runtime = Runtime::install(support::puppet("rigged:two-axis-mapping"));
    let channels = expected["channels"]
        .as_array()
        .expect("the fixture names a channel per axis")
        .iter()
        .map(|name| {
            runtime
                .connect_channel(name.as_str().expect("a channel name"))
                .expect("the channel the mapping names")
        })
        .collect();
    (runtime, channels)
}

/// MAP-5 — **a channel reaches every axis of the parameter it feeds.**
///
/// A mapping carries a channel and a response curve per axis, as a physics
/// output already does, so one mapping drives a two-dimensional parameter
/// whole. Without that, *at most one base driver per parameter* leaves the
/// remaining axes with nothing that could reach them, and the case
/// two-dimensional parameters exist for is inexpressible from a tracker.
///
/// The rejection half — a mapping whose lists disagree with the parameter's
/// axes — is `crates/rigel-format/tests/acceptance/`'s, at `VAL-31`.
#[test]
fn map_5_each_axis_of_a_two_dimensional_parameter_takes_its_own_channel() {
    let puppet = support::puppet("rigged:two-axis-mapping");
    let expected = support::expectations(&puppet);
    let parameter = support::id(&expected, "parameter");
    assert_eq!(
        puppet
            .parameters
            .iter()
            .find(|p| p.id == parameter)
            .expect("the parameter")
            .axes
            .len(),
        2,
        "the fixture's parameter must declare two axes, or this asserts nothing"
    );

    let (mut runtime, channels) = two_axis_runtime(&expected);
    let handle = support::parameter_handle(&runtime, parameter);
    for (name, sent, reads) in two_axis_cases(&expected) {
        for (channel, value) in channels.iter().zip(&sent) {
            runtime.set_channel(*channel, *value).expect("accepted");
        }
        runtime.advance(support::frame());
        assert_eq!(
            runtime.pose().parameter(handle).to_vec(),
            reads,
            "{name}: the axes are not what the fixture commits"
        );
    }

    // Moving one channel moves one axis. A build feeding the one value to
    // axis zero passes nothing here, and a build feeding it to both fails on
    // the axis it did not move.
    let neutral: Vec<f32> = expected["neutral"]
        .as_array()
        .expect("the fixture commits the resting value")
        .iter()
        .map(|v| v.as_f64().expect("a coordinate") as f32)
        .collect();
    let (mut runtime, channels) = two_axis_runtime(&expected);
    let handle = support::parameter_handle(&runtime, parameter);
    let (_, sent, reads) = two_axis_cases(&expected)
        .into_iter()
        .next()
        .expect("the fixture commits at least one case");
    runtime.set_channel(channels[1], sent[1]).expect("accepted");
    runtime.advance(support::frame());
    let partial = runtime.pose().parameter(handle).to_vec();
    assert_eq!(
        partial[1], reads[1],
        "the second axis did not take the channel its own curve shapes"
    );
    assert_eq!(
        partial[0], neutral[0],
        "the first axis moved although nothing is sending on its channel"
    );
}

/// MAP-6 — **outside its stored domain a curve holds its first and last
/// value**, which is the rule a track already takes before its first
/// keyframe.
///
/// `rigged:two-axis-mapping`'s second axis carries a curve stored over part
/// of the normalised channel only, so the cases below and above it are the
/// ones that tell a holding build from an extrapolating one. The expectation
/// is read out of the fixture, so this test holds no copy of the arithmetic.
#[test]
fn map_6_a_curve_holds_its_end_values_outside_its_stored_domain() {
    let puppet = support::puppet("rigged:two-axis-mapping");
    let expected = support::expectations(&puppet);
    let parameter = support::id(&expected, "parameter");

    // The stored domain of the curve on each axis, read from the file.
    let mapping = puppet
        .channel_mappings
        .iter()
        .find(|mapping| mapping.parameter == parameter)
        .expect("the fixture's mapping");
    let domains: Vec<[f64; 2]> = mapping
        .response_curve
        .iter()
        .map(|curve| {
            [
                curve.points.first().expect("a first point")[0],
                curve.points.last().expect("a last point")[0],
            ]
        })
        .collect();

    let cases = two_axis_cases(&expected);
    let outside: Vec<&(String, Vec<f64>, Vec<f32>)> = cases
        .iter()
        .filter(|(_, sent, _)| {
            sent.iter()
                .zip(&domains)
                .any(|(value, [low, high])| value < low || value > high)
        })
        .collect();
    // **One below and one above**, counted separately. `outside.len() >= 2`
    // is satisfied by two cases below the domain, which would leave the
    // holding rule untested at the far end — and `MAP-6` asks for both.
    let below = cases.iter().filter(|(_, sent, _)| {
        sent.iter()
            .zip(&domains)
            .any(|(value, [low, _])| value < low)
    });
    let above = cases.iter().filter(|(_, sent, _)| {
        sent.iter()
            .zip(&domains)
            .any(|(value, [_, high])| value > high)
    });
    assert!(
        below.count() >= 1 && above.count() >= 1,
        "the fixture must commit a case below a stored domain and one above it, \
         or nothing here distinguishes holding from extrapolating"
    );

    let (mut runtime, channels) = two_axis_runtime(&expected);
    let handle = support::parameter_handle(&runtime, parameter);
    for (name, sent, reads) in outside {
        for (channel, value) in channels.iter().zip(sent) {
            runtime.set_channel(*channel, *value).expect("accepted");
        }
        runtime.advance(support::frame());
        assert_eq!(
            runtime.pose().parameter(handle).to_vec(),
            *reads,
            "{name}: outside its stored domain the curve did not hold its end value"
        );
    }
}
