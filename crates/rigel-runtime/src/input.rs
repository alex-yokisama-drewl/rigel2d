//! The input boundary: a timestep, a scene event, and what the boundary
//! refuses.
//!
//! `docs/runtime.md`, *The input boundary*: a source may set channel values and
//! start animations, and the runtime exposes nothing else to it. **The finite
//! check happens here. The clamp does not** — a value is clamped to the
//! parameter's range, which the port cannot know, and that clamp is the last
//! step of stage 1.

use std::fmt;

use rigel_format::Id;

/// How much time one frame advances the pass by.
///
/// A value rather than a bare `f64` because the pass is claimed deterministic
/// **given a fixed timestep** and not under a variable frame interval
/// (`docs/requirements/puppet.md`; `DET-5`), so the quantity a test injects and
/// the quantity an application measures are the same named thing. The physics
/// timestep itself is fixed and is a **runtime constant a file cannot raise**
/// (`docs/evaluation.md`, *Physics cannot run away*); this is the wall-clock
/// interval a frame consumed, out of which the simulation takes whole fixed
/// steps and **discards the excess beyond the catch-up cap**.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Timestep(pub(crate) f64);

impl Timestep {
    /// A timestep of a stated number of seconds.
    ///
    /// Refuses a negative or non-finite interval: the finite check is the first
    /// step of stage 1 and a clock is input like any other
    /// (`docs/evaluation.md`). Zero is legal and is what a paused Studio
    /// scrubbing a timeline advances by — see [`crate::Runtime::seek`].
    ///
    /// A negative interval is refused as [`InputRefused::NotFinite`], which is
    /// the nearest this enumeration has: it carries no variant meaning *out of
    /// range for a clock*, and adding one would be surface nothing asserts.
    /// Reported as a gap in `docs/wip/s4-evaluation-pass.md`.
    pub fn seconds(seconds: f64) -> Result<Timestep, InputRefused> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(InputRefused::NotFinite);
        }
        Ok(Timestep(seconds))
    }

    /// The interval, in seconds.
    pub fn as_seconds(self) -> f64 {
        self.0
    }
}

/// Something the scene says happened.
///
/// `docs/vocabulary.md`: **named outward, like a channel** — a puppet
/// references one by name and never by identifier, so
/// [I3](../../../docs/invariants.md) does not bind it, and the set of names is
/// open, so an unrecognised one never fires and is not a validation failure
/// (`LOST-3`).
///
/// # It carries a name and nothing else
///
/// `LOST-2` asserts this **over the type** as well as over what it serialises
/// to: no source name, no port, no address, no scene identity, so a puppet file
/// cannot learn which trackers a person has. The single public field is what
/// makes that assertable — a test destructures `SceneEvent { name }` with no
/// `..`, and a field added later fails to compile there rather than slipping
/// through.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SceneEvent {
    /// The event's name. The whole of it.
    pub name: String,
}

impl SceneEvent {
    /// The event a scene raises when a puppet is loaded.
    ///
    /// The name, not a variant: the set is open at every version
    /// (`docs/format.md`, *A trigger*), so an enumeration here would close what
    /// the format deliberately leaves open.
    pub const ON_LOAD: &'static str = "on_load";

    /// The event a scene raises when it decides a source is lost.
    ///
    /// **What counts as lost is the scene's** and is `[open]` — whether loss is
    /// per source or per puppet is undecided (`docs/requirements/puppet.md`).
    /// The puppet side is all this crate has: the event starts whatever waits
    /// on it, and [`crate::Runtime::lose_sources`] is the separate act of the
    /// channel data stopping.
    pub const SOURCE_LOST: &'static str = "source_lost";

    /// An event of a stated name.
    pub fn named(name: &str) -> SceneEvent {
        SceneEvent {
            name: name.to_owned(),
        }
    }

    /// [`SceneEvent::ON_LOAD`].
    pub fn on_load() -> SceneEvent {
        SceneEvent::named(SceneEvent::ON_LOAD)
    }

    /// [`SceneEvent::SOURCE_LOST`].
    pub fn source_lost() -> SceneEvent {
        SceneEvent::named(SceneEvent::SOURCE_LOST)
    }
}

impl fmt::Display for SceneEvent {
    /// The name, and nothing else. `LOST-2` serialises an event and asserts
    /// that what comes out carries no payload, so this is the serialised form
    /// and there is no other.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

/// Why the input boundary refused a value.
///
/// Refusing rather than clamping or substituting: a value that cannot be
/// interpreted must not reach stage 2, because
/// [I2](../../../docs/invariants.md) binds every failure path and a
/// substituted value is a guess nobody asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputRefused {
    /// Not a finite number. **The first step of stage 1**, and first because a
    /// NaN entering normalisation propagates through everything after it and
    /// arrives as geometry (`docs/evaluation.md`).
    NotFinite,
    /// The puppet knows no channel of that name, so nothing would receive the
    /// value.
    NoSuchChannel,
    /// A parameter already has a base driver with data this frame, and
    /// **every parameter has at most one** (`docs/evaluation.md`; `ADD-5`).
    /// What Studio's drive meets when it reaches a parameter a physics node
    /// drives, or one whose channel is sending.
    AlreadyDriven {
        /// The parameter, by identifier — never by name, which is puppet
        /// content (`CLAMP-5`'s rule, applied to every report this crate
        /// makes).
        parameter: Id,
    },
    /// A value whose coordinate count disagrees with the parameter's axes.
    ///
    /// The in-memory half of `one-coordinate-per-axis`
    /// (`docs/format.md`, *Validation*; `VAL-30`), which the validator enforces
    /// on the stored form. A driven value arrives from an application rather
    /// than from a file, so nothing has validated it.
    WrongArity {
        parameter: Id,
        /// What the parameter declares.
        axes: usize,
        /// What arrived.
        found: usize,
    },
}

impl fmt::Display for InputRefused {
    /// Names a parameter by identifier and never by name.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputRefused::NotFinite => f.write_str("the value is not a finite number"),
            InputRefused::NoSuchChannel => f.write_str("the puppet maps no channel of that name"),
            InputRefused::AlreadyDriven { parameter } => write!(
                f,
                "parameter {} already has a base driver with data",
                parameter.0
            ),
            InputRefused::WrongArity {
                parameter,
                axes,
                found,
            } => write!(
                f,
                "parameter {} declares an axis count of {axes} against a coordinate count of \
                 {found}",
                parameter.0
            ),
        }
    }
}

impl std::error::Error for InputRefused {}
