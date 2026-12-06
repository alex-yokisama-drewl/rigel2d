//! Physics: the one stage that reads backwards, and the bounds that stop it
//! running away.
//!
//! `docs/evaluation.md`, *Physics reads backwards, once*: a physics node reads
//! the previous frame's **anchor** — its ancestors' accumulated transform as
//! stage 5 produced it, composed with its own composed transform including a
//! deformer's displacement of its origin and excluding its own simulation —
//! which is what makes hair follow a head turn. That read is backward in
//! *time* rather than within the pass, it is a frame old deliberately, and it
//! is why the pass never iterates. A physics node reads no node by reference,
//! so physics adds no reference kind and a deletion has nothing to dangle
//! (`PHYS-1`).
//!
//! # Where the three pieces of a frame go
//!
//! | | Reads | Writes |
//! |---|---|---|
//! | [`simulate`] | the **previous** frame's anchor, once per node | this frame's displacement and output |
//! | [`drive`] | that output | stage 1's base-driver slot, clamped to the parameter's range |
//! | [`displace`] | that displacement | each node's own composed transform, **after** the bindings |
//! | [`anchors`] | this frame's stage-5 transforms | the anchor the **next** frame reads |
//! | [`anchor_origins`] | stage 6's displacement of that node's own origin | the same anchor, finished |
//!
//! The anchor is written in two pieces because it is built out of two
//! stages' output: [`anchors`] runs between stage 5 and stage 6, where the
//! ancestors' accumulated transforms are the ones stage 5 produced, and
//! [`anchor_origins`] runs after stage 6, which is the stage that knows what
//! a deformer did to this node's own origin.
//!
//! The displacement joins the componentwise sum at stage 4 after every
//! binding, because it is the one contribution that is computed rather than
//! stored and so has no identifier of its own to sort by
//! (`docs/evaluation.md`, section 4).
//!
//! **A chain lags by one frame however long it is.** Each node reads a
//! previous frame in which its parent's displacement had already been applied
//! — stage 5 accumulates root-down within the frame — so the delay does not
//! accumulate down the chain (`PHYS-3`). The implementation that reads the
//! *current* frame's parent is the one that looks correct on a single
//! pendulum and swings long hair visibly late.
//!
//! # What the anchor is, and why it is not simply the accumulated transform
//!
//! `docs/vocabulary.md` names the **anchor** — *that node's own origin, after
//! its ancestors' transforms have been applied* — and `docs/evaluation.md`,
//! *Physics reads backwards, once*, owns the full rule. The ancestors'
//! transforms, not the node's own simulation's. The accumulated transform stage 5 produces for a physics node
//! already carries that node's own displacement, so reading the anchor
//! straight out of it is self-referential, and the self-reference is a
//! runaway the clamps do not catch: the node sinks by the stretch, next frame
//! measures the arm from the sunken origin, finds it at rest, and sinks again.
//!
//! So what a frame leaves behind for the next one is the **anchor**, one per
//! physics node — this frame's parent accumulated transform composed with this
//! node's own composed transform *as the bindings left it*, before [`displace`]
//! touched it, **plus whatever a deformer above it did to its own origin**.
//! [`anchors`] writes the first part after stage 5, [`anchor_origins`] adds
//! the second after stage 6, and [`simulate`] reads the result at the start of
//! the next frame — so the read is a frame old without anything being swapped
//! or copied.
//!
//! **`Undisplaced` means undisplaced by that node's own simulation, and
//! nothing else** (`docs/evaluation.md`, *Physics reads backwards, once*). The
//! word was doing two jobs until stage 6 existed, and only the self-reference
//! justifies either: a **deformer's** displacement of this node's origin is
//! not this node's output, so reading it cannot run away, and a node whose
//! anchor excluded it would hang straight off a bent cage while the art
//! around it moved.
//!
//! **And it does not cascade**, which is the rule stage 6 already takes for
//! an origin (`docs/evaluation.md`, *A deformer contributes a displacement
//! taken from rest coordinates*). Each origin takes one contribution per
//! enclosing deformer **at its own rest position**, so the ancestors' part of
//! an anchor is the accumulated transform **stage 5** produced — the one a
//! child's own matrix was composed from. Taking stage 6's instead would carry
//! the parent's own origin displacement down as well, which is one point
//! passed through one deformer twice. It is also what an install already
//! does: [`Simulation::at_rest`] seeds the anchor from the installed
//! accumulated transform, stage 6 included and nothing cascaded.
//!
//! # The bob is simulated in puppet space
//!
//! The anchor's translation column is where the arm hangs from, and the arm
//! rests along the node's own **down-axis**, which is that matrix's second
//! linear column normalised (`docs/format.md`, *A physics node*: the arm rests
//! along the node's own down-axis, so a pendulum's neutral direction is simply
//! the node's own rotation). Puppet space is the inertial frame: the bob
//! carries velocity there, the anchor moves under it, and the lag falls out
//! rather than being modelled.
//!
//! **The displacement is expressed in the node's own local terms**, because
//! that is the form stage 4 sums: a rotation added to the node's own rotation,
//! and a translation along the arm whose direction is taken from that rotation.
//! An ancestor's *scale* is therefore not undone — `length` is in puppet
//! pixels and the stretch is applied in the parent's units — which is a known
//! gap, recorded in `docs/wip/s4-evaluation-pass.md`. It is exact for every
//! ancestor chain that only rotates and translates.
//!
//! # Every bound here is a runtime constant a file cannot raise
//!
//! `docs/evaluation.md`, *Physics cannot run away*: a simulation described by
//! a file that strangers trade is a differential equation with arbitrary
//! coefficients, and the only honest assumption is that some of them diverge.
//! A rigger never sets one of these and a file cannot raise one
//! ([I1](../../../docs/invariants.md)).
//!
//! What they buy is the **severity** of a bad rig rather than its absence: a
//! node whose constants are unstable at the fixed step still buzzes against
//! its clamp. It cannot produce a non-finite transform, it cannot reach the
//! render surface ([I2](../../../docs/invariants.md)), and it cannot cost
//! unbounded time ([I5](../../../docs/invariants.md)).
//!
//! # Nothing here allocates
//!
//! Every buffer is sized at install, the step loop is bounded by
//! [`MAX_STEPS`], and nothing resolves a name or searches by identifier
//! (`docs/concerns/performance.md`, *Physics timing*).

use rigel_format::OutputSource;

use crate::pose::{AccumulatedTransform, Pose, PosedTransform};
use crate::resolve::{Resolved, ResolvedPhysics};
use crate::tree;

/// The fixed simulation step, in seconds.
///
/// **Fixed and independent of the output rate**, because determinism is
/// claimed only under a fixed step (`docs/requirements/puppet.md`, `DET-5`).
/// 240 Hz, which is above the output rate of anything this project targets, so
/// that every frame takes at least one step and *a physics node responds
/// exactly one frame after its input* holds at every rate a person will run at
/// (`docs/concerns/performance.md`, *Physics timing*). Above 240 frames a
/// second some frames take no step and the response is a frame late, which is
/// recorded as a gap rather than hidden.
const STEP: f64 = 1.0 / 240.0;

/// The same figure, in the precision the integrator advances by.
///
/// Narrowed from [`STEP`] rather than written again. The two are not the same
/// number — `f32` cannot hold a 240th exactly — and the accumulator is the one
/// that has to be exact: a frame interval of a 240th that came out a hair
/// under a step would take **no** step, which is a visible stall at the
/// commonest rate there is. A 240th of a second's worth of rounding in the
/// integrator is not observable.
const DT: f32 = STEP as f32;

/// The most steps one frame may take: the **catch-up cap**.
///
/// Twelve steps is a twentieth of a second, so a frame interval down to 20 Hz
/// is caught up whole and anything beyond it is **discarded, never simulated**
/// (`docs/evaluation.md`). A two-second stall must not produce two seconds of
/// catch-up motion: that is a visible lurch, and it is unbounded work inside
/// the frame loop. Hair that did not move is the right failure.
const MAX_STEPS: u32 = 12;

/// Puppet pixels per second squared at a gravity of one.
///
/// The puppet carries a *multiplier* along puppet-down and never an
/// acceleration (`docs/format.md`), so the magnitude it multiplies is the
/// runtime's. Chosen so that a hair strand of the reference puppet's length
/// sags by about a tenth of its length at the default stiffness, which is what
/// makes the default rig read as hair rather than as rope or as rubber.
const GRAVITY: f32 = 980.0;

/// Which way puppet-down points.
///
/// The y axis increases downward, which is what `rigged`'s own tree says: the
/// hair sits at a *smaller* y than the face it hangs in front of, and the
/// physics subtree's tip hangs at a larger one than its anchor.
const DOWN: [f32; 2] = [0.0, 1.0];

/// How far the bob may be from the anchor, **in multiples of `length`**.
///
/// `docs/evaluation.md`: bob distance clamped to a multiple of that node's
/// length. Four is far past any pose a rigger would author and near enough to
/// keep a divergent node on screen rather than at the edge of the float range.
const MAX_DISTANCE_IN_LENGTHS: f32 = 4.0;

/// How fast the bob may travel, in multiples of `length` **per second**.
///
/// `docs/evaluation.md`: bob velocity clamped to a multiple of length per
/// second. Stated per second rather than per step so that the bound is a
/// statement about the simulation and not about [`DT`].
const MAX_SPEED_IN_LENGTHS: f32 = 8.0;

/// The most axes one parameter can have.
///
/// A parameter is one- or two-dimensional and stays that way (settled
/// 2026-11-29, `docs/wip/s4-evaluation-pass.md`), which is the same figure
/// `rigel_format`'s `AxisCount` limit carries. Holding the output inline at
/// this width is what keeps a frame from allocating.
const MAX_AXES: usize = 2;

/// What one physics node's simulation did to its own node this frame.
///
/// **In the node's own local terms**, because that is the form stage 4 sums:
/// `docs/format.md`, *What the simulation drives* — the node's own transform
/// is rotated about its anchor by the bob's angle, and translated along the
/// arm by the difference between the current length and `length`. The anchor
/// *is* the node's own origin, so the rotation moves nothing and only the
/// stretch translates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Displacement {
    /// The bob's angle from rest, in radians.
    pub(crate) rotation: f32,
    /// The current arm length less `length`, in puppet pixels.
    pub(crate) stretch: f32,
}

/// A node that is not displaced at all: what a reset leaves behind.
const REST: Displacement = Displacement {
    rotation: 0.0,
    stretch: 0.0,
};

/// Every physics node's running state, and what this frame produced.
///
/// Allocated at install, because a store created lazily on the frame that
/// wants it is first-use work inside the frame loop
/// (`docs/concerns/performance.md`, *Physics timing*).
///
/// **Nothing here is ever written back into the puppet** (`PHYS-8`): a save
/// mid-simulation is a save at rest, and two loads give an identical first
/// frame because this is derived from the installed rest pose and nothing
/// else.
pub(crate) struct Simulation {
    /// Each bob's position, in puppet space.
    bob: Vec<[f32; 2]>,
    /// Each bob's velocity, in puppet pixels per second.
    velocity: Vec<[f32; 2]>,
    /// What the **last** frame's stage 5 made of each node's anchor: its own
    /// composed transform as the bindings left it, carried down by its
    /// ancestors, with its own displacement left out.
    ///
    /// The one backward read. Written once per frame by [`anchors`] and read
    /// once per frame by [`simulate`], which runs first — so it is a frame old
    /// by construction, with nothing swapped and nothing copied
    /// (`docs/concerns/performance.md`, *Physics timing*).
    anchor: Vec<AccumulatedTransform>,
    /// Each node's own composed transform as stage 4's bindings left it,
    /// stashed by [`displace`] for [`anchors`] to build the next frame's
    /// anchor out of.
    undisplaced: Vec<PosedTransform>,
    /// This frame's displacement, one per physics node.
    displacement: Vec<Displacement>,
    /// This frame's output, one run of coordinates per physics node. `None`
    /// where nothing drives that axis — no parameter, no entry, or a source
    /// this build has never heard of.
    output: Vec<[Option<f32>; MAX_AXES]>,
    /// Simulated time a frame left over, carried to the next one.
    ///
    /// The whole of what makes the step fixed: a frame spends whole steps out
    /// of this and the remainder waits, so the integrator never sees a wall
    /// clock.
    residual: f64,
}

impl Simulation {
    /// The state an install produces: every bob at rest on its own arm.
    ///
    /// Read off the **installed** accumulated transforms, which
    /// [`crate::Runtime::install_for`] has already run stage 5 over, so a bob
    /// starts where the authored rig puts it rather than at the origin.
    pub(crate) fn at_rest(resolved: &Resolved, accumulated: &[AccumulatedTransform]) -> Simulation {
        let nodes = resolved.physics.len();
        let mut simulation = Simulation {
            bob: vec![[0.0, 0.0]; nodes],
            velocity: vec![[0.0, 0.0]; nodes],
            // Nothing is displaced yet, so the installed accumulated transform
            // **is** the anchor. This is what the first frame reads, which is
            // `docs/evaluation.md`'s *on the first frame after a load there is
            // no previous frame, and every physics node reads its rest
            // transform*.
            anchor: resolved
                .physics
                .iter()
                .map(|physics| accumulated[physics.node.0])
                .collect(),
            undisplaced: resolved
                .physics
                .iter()
                .map(|physics| resolved.rest_transforms[physics.node.0])
                .collect(),
            displacement: vec![REST; nodes],
            output: vec![[None; MAX_AXES]; nodes],
            residual: 0.0,
        };
        for (at, physics) in resolved.physics.iter().enumerate() {
            let hangs = Arm::of(&simulation.anchor[at], physics.length);
            simulation.bob[at] = hangs.map_or([0.0, 0.0], |arm| arm.rest);
        }
        simulation
    }

    /// Whole fixed steps out of a frame's interval, with the excess beyond the
    /// cap **discarded**.
    ///
    /// Bounded by [`MAX_STEPS`] however long the interval, which is what keeps
    /// a stalled frame from being unbounded work inside the frame loop
    /// ([I5](../../../docs/invariants.md)).
    fn take_steps(&mut self, seconds: f64) -> u32 {
        // A timestep is already finite and non-negative at the boundary
        // (`Timestep::seconds`); the residual cannot be anything else either,
        // and this is the guard that makes that true rather than assumed.
        let mut residual = self.residual + seconds;
        if !residual.is_finite() {
            residual = 0.0;
        }
        let mut steps = 0;
        while residual >= STEP && steps < MAX_STEPS {
            residual -= STEP;
            steps += 1;
        }
        // Whatever is left over a whole step is the stall, and it is thrown
        // away rather than carried: carrying it would simulate it one frame
        // later, which is the lurch this bound exists to prevent.
        if residual >= STEP {
            residual = 0.0;
        }
        self.residual = residual;
        steps
    }
}

/// The arm a physics node hangs by: where it hangs from, and which way it
/// rests.
#[derive(Clone, Copy)]
struct Arm {
    /// The node's own origin in puppet space — its
    /// [anchor](../../../docs/vocabulary.md).
    anchor: [f32; 2],
    /// The node's own down-axis in puppet space, as a unit vector.
    direction: [f32; 2],
    /// Where the bob sits with the arm at rest.
    rest: [f32; 2],
}

impl Arm {
    /// The arm an accumulated transform describes, or `None` where that
    /// transform has nothing usable in it.
    ///
    /// `None` is a node that **resets to rest for the frame**, which is the
    /// rule `docs/evaluation.md` already states for a non-finite physics
    /// state.
    fn of(accumulated: &AccumulatedTransform, length: f32) -> Option<Arm> {
        let anchor = accumulated.translation;
        if !anchor[0].is_finite() || !anchor[1].is_finite() || !length.is_finite() {
            return None;
        }
        // The second linear column is where the node's own y basis vector
        // lands, which is its down-axis once the length is taken out of it.
        let direction = unit(accumulated.linear[1])?;
        Some(Arm {
            anchor,
            direction,
            rest: [
                anchor[0] + direction[0] * length,
                anchor[1] + direction[1] * length,
            ],
        })
    }
}

/// Stage 0 of the frame: every physics node simulated, from the previous
/// frame's transforms.
///
/// **The backward read happens once per node per frame**, here, and the anchor
/// it found is what every fixed step of this frame hangs from — a node that
/// re-read it per step would be reading a transform no stage has written.
pub(crate) fn simulate(resolved: &Resolved, simulation: &mut Simulation, seconds: f64) {
    let steps = simulation.take_steps(seconds);
    for (at, physics) in resolved.physics.iter().enumerate() {
        // The one backward read: this node's own anchor, as the previous
        // frame left it.
        let Some(arm) = Arm::of(&simulation.anchor[at], physics.length) else {
            rest(simulation, at, None);
            continue;
        };
        for _ in 0..steps {
            if !step(physics, &arm, resolved.gravity, simulation, at) {
                rest(simulation, at, Some(&arm));
                break;
            }
        }
        report(physics, &arm, simulation, at);
    }
}

/// Stage 1's slot: every parameter a physics node drives takes this frame's
/// output.
///
/// The **base driver**, which is why a parameter a physics node drives refuses
/// Studio's drive and carries no channel mapping — *every parameter has at
/// most one base driver* (`docs/evaluation.md`; `ADD-5`).
///
/// **Clamped to the driven parameter's declared axis range**, which is the
/// last of the runaway bounds and the one that makes the feedback loop through
/// an ancestor's binding bounded by construction: the gain around that loop
/// has a ceiling the data model already carries.
pub(crate) fn drive(resolved: &Resolved, simulation: &Simulation, pose: &mut Pose) {
    for (at, physics) in resolved.physics.iter().enumerate() {
        let Some(parameter) = physics.drives else {
            continue;
        };
        let declared = &resolved.parameters[parameter.0];
        let run = pose.parameter_mut(parameter);
        for (axis, held) in run.iter_mut().enumerate() {
            // An axis with no output is left where the frame's reset put it,
            // which is its neutral coordinate — the same per-axis treatment a
            // channel mapping's axes take when one of them is sending nothing.
            let Some(value) = simulation.output[at].get(axis).copied().flatten() else {
                continue;
            };
            let [low, high] = declared.ranges[axis];
            *held = value.clamp(low, high);
        }
    }
}

/// The tail of stage 4: each physics node's displacement joins the sum on its
/// own node.
///
/// **After the bindings**, because the displacement is computed rather than
/// stored and so has no binding identifier to sort by
/// (`docs/evaluation.md`, section 4).
///
/// The arm's direction is taken from the node's own rotation *after* the bob's
/// angle has been added to it, which is what *translated along the arm* means:
/// the node's own down-axis, swung by the bob.
pub(crate) fn displace(resolved: &Resolved, simulation: &mut Simulation, pose: &mut Pose) {
    for (at, physics) in resolved.physics.iter().enumerate() {
        let moved = simulation.displacement[at];
        let composed = pose.composed_mut(physics.node);
        // Stashed before the displacement goes on, because the **anchor** is
        // this node's origin after its ancestors' transforms and not after its
        // own simulation. See the module documentation for the runaway this
        // prevents.
        simulation.undisplaced[at] = *composed;
        composed.rotation += moved.rotation;
        let (sin, cos) = composed.rotation.sin_cos();
        // The node's own down-axis in the frame its translation lives in,
        // which is the second column of the rotation `AccumulatedTransform::of`
        // builds. At rest the stretch is exactly zero and this adds nothing.
        composed.translation[0] += -sin * moved.stretch;
        composed.translation[1] += cos * moved.stretch;
    }
}

/// The tail of stage 5: the ancestors' half of the anchor each physics node
/// will read **next** frame.
///
/// Its ancestors' accumulated transform, as this frame's stage 5 produced it,
/// composed with its own composed transform *before* its displacement went on.
/// [`anchor_origins`] then adds the half stage 6 owns.
///
/// **Between stage 5 and stage 6, and the position is the point.** The
/// ancestors' transform this composes with has to be the one stage 5 built a
/// child's own matrix from: stage 6 displaces each node's origin at **its
/// own** rest position and does not cascade, so composing with a parent
/// whose origin stage 6 had already moved would carry that move down a second
/// time.
///
/// **A chain lags by one frame however long it is**, because stage 5 has
/// already carried every ancestor's displacement down to this node by the time
/// this runs — so a twelve-link chain and a single pendulum see the same move
/// on the same frame (`PHYS-3`).
pub(crate) fn anchors(resolved: &Resolved, pose: &Pose, simulation: &mut Simulation) {
    for (at, physics) in resolved.physics.iter().enumerate() {
        let own = AccumulatedTransform::of(&simulation.undisplaced[at]);
        let anchor = match resolved.nodes[physics.node.0].parent {
            Some(parent) if parent != physics.node => {
                let above = pose.transform(parent);
                let product = tree::compose(&above, &own);
                // The same fallback stage 5 takes for a composition that
                // overflows: the node collapses onto its parent rather than
                // carrying a non-finite anchor into the next frame.
                if product.finite() { product } else { above }
            }
            _ => own,
        };
        simulation.anchor[at] = anchor;
    }
}

/// The tail of stage 6: a deformer's displacement of a physics node's **own
/// origin** joins that node's anchor.
///
/// `docs/evaluation.md`, *Physics reads backwards, once*: the anchor is the
/// ancestors' accumulated transform composed with the node's own composed
/// transform **including any deformer displacement of its origin and
/// excluding its own physics displacement**. [`anchors`] built everything but
/// the first of those, because stage 6 had not run yet; this is the rest of
/// it.
///
/// **No self-reference, so no runaway.** What is added is a *deformer's*
/// output and not this node's, so the loop the module documentation describes
/// — the node sinks by its own stretch, measures the arm from the sunken
/// origin, and sinks again — cannot close through it.
///
/// The displacement is taken from [`Pose::origin_displacement`] rather than
/// from the accumulated translation it was added to, because that column also
/// carries this node's own simulated displacement, which is the one thing an
/// anchor must leave out.
///
/// A sum that overflows contributes nothing, which is the fallback
/// [`Pose::displace_origin`] already takes for the geometry this parallels: a
/// non-finite anchor rests the node for the whole of the next frame.
pub(crate) fn anchor_origins(resolved: &Resolved, pose: &Pose, simulation: &mut Simulation) {
    for (at, physics) in resolved.physics.iter().enumerate() {
        let by = pose.origin_displacement(physics.node);
        // **A deformer nobody deformed contributes exactly zero** (`DEF-6`),
        // and so does a node no deformer encloses — this skip is what keeps
        // that exactly true of an anchor as well, rather than true up to the
        // sign of a zero.
        if by == [0.0, 0.0] {
            continue;
        }
        let anchor = &mut simulation.anchor[at];
        let placed = [anchor.translation[0] + by[0], anchor.translation[1] + by[1]];
        if placed[0].is_finite() && placed[1].is_finite() {
            anchor.translation = placed;
        }
    }
}

/// One fixed step of one node's simulation. `false` where the state stopped
/// being usable, which rests the node for the frame.
fn step(
    physics: &ResolvedPhysics,
    arm: &Arm,
    puppet_gravity: f32,
    simulation: &mut Simulation,
    at: usize,
) -> bool {
    let bob = simulation.bob[at];
    let mut velocity = simulation.velocity[at];
    let reach = [bob[0] - arm.anchor[0], bob[1] - arm.anchor[1]];
    let distance = magnitude(reach);
    // A bob sitting on its own anchor has an arm with no direction, so there
    // is no angle to restore it along and nothing the next step could mean.
    if !distance.is_finite() || distance <= f32::EPSILON * physics.length {
        return false;
    }
    let out = [reach[0] / distance, reach[1] / distance];
    // The tangent, a quarter turn from the arm, which is the direction the
    // bob swings in.
    let along = [-out[1], out[0]];

    // The restoring spring, as a resonant frequency: an angular frequency of
    // `2πf` gives a stiffness of its square, so a node's `frequency` is the
    // rate it would oscillate at with no damping and no gravity.
    let resonance = std::f32::consts::TAU * physics.frequency;
    let stiffness = resonance * resonance;
    let radial = -stiffness * (distance - physics.length);
    // A linear restoring torque, so that the swing's own frequency is the one
    // the field names rather than one that falls out of the geometry.
    let tangential = -stiffness * angle(arm.direction, out) * distance;

    // Damping, per component, each with its own field: swinging is damped
    // along the tangent and stretch along the arm (`docs/format.md` — both are
    // stored, and whether a rigger sees one or two is Studio's question).
    let radial_velocity = dot(velocity, out);
    let tangential_velocity = dot(velocity, along);
    let radial = radial - 2.0 * physics.length_damping * resonance * radial_velocity;
    let tangential = tangential - 2.0 * physics.angle_damping * resonance * tangential_velocity;

    // **The product of the puppet's gravity and this node's multiplier, taken
    // first.** Grouping is load-bearing: `PHYS-6` quadruples one and quarters
    // the other and asserts the result is bit-identical, which holds for
    // `G * (puppet * node)` and does not for `(G * puppet) * node`.
    let pull = GRAVITY * (puppet_gravity * physics.gravity);

    let acceleration = [
        radial * out[0] + tangential * along[0] + DOWN[0] * pull,
        radial * out[1] + tangential * along[1] + DOWN[1] * pull,
    ];
    velocity = [
        velocity[0] + acceleration[0] * DT,
        velocity[1] + acceleration[1] * DT,
    ];

    // **Bob velocity, clamped to a multiple of `length` per second.** A speed
    // that is not a finite number has no direction to scale back along, so
    // the node rests rather than being given one.
    let speed = magnitude(velocity);
    if !speed.is_finite() {
        return false;
    }
    let fastest = MAX_SPEED_IN_LENGTHS * physics.length;
    if speed > fastest && speed > 0.0 {
        let scale = fastest / speed;
        velocity = [velocity[0] * scale, velocity[1] * scale];
    }

    let mut moved = [bob[0] + velocity[0] * DT, bob[1] + velocity[1] * DT];

    // **Bob distance, clamped to a multiple of that node's `length`.**
    let reach = [moved[0] - arm.anchor[0], moved[1] - arm.anchor[1]];
    let distance = magnitude(reach);
    if !distance.is_finite() {
        return false;
    }
    let furthest = MAX_DISTANCE_IN_LENGTHS * physics.length;
    if distance > furthest && distance > 0.0 {
        let scale = furthest / distance;
        moved = [
            arm.anchor[0] + reach[0] * scale,
            arm.anchor[1] + reach[1] * scale,
        ];
    }

    // **A non-finite state rests that node for the frame**, which is the cliff
    // [I2](../../../docs/invariants.md) guards: geometry is built from this
    // and a `NaN` must never reach it.
    if !moved[0].is_finite()
        || !moved[1].is_finite()
        || !velocity[0].is_finite()
        || !velocity[1].is_finite()
    {
        return false;
    }
    simulation.bob[at] = moved;
    simulation.velocity[at] = velocity;
    true
}

/// Puts one node back on its own arm, standing still.
fn rest(simulation: &mut Simulation, at: usize, arm: Option<&Arm>) {
    if let Some(arm) = arm {
        simulation.bob[at] = arm.rest;
    }
    simulation.velocity[at] = [0.0, 0.0];
    simulation.displacement[at] = REST;
    simulation.output[at] = [None; MAX_AXES];
}

/// What the simulation drives, from the state the frame's steps left: the
/// node's own displacement, and the parameter it may drive.
///
/// Every quantity is read **relative to rest**, so a pendulum standing still
/// displaces nothing and drives its parameter to zero rather than to wherever
/// in puppet space it happens to hang.
fn report(physics: &ResolvedPhysics, arm: &Arm, simulation: &mut Simulation, at: usize) {
    let bob = simulation.bob[at];
    let reach = [bob[0] - arm.anchor[0], bob[1] - arm.anchor[1]];
    let distance = magnitude(reach);
    let Some(out) = unit(reach) else {
        rest(simulation, at, Some(arm));
        return;
    };
    let swing = angle(arm.direction, out);
    let stretch = distance - physics.length;
    let offset = [
        reach[0] - arm.direction[0] * physics.length,
        reach[1] - arm.direction[1] * physics.length,
    ];
    if !swing.is_finite() || !stretch.is_finite() {
        rest(simulation, at, Some(arm));
        return;
    }
    simulation.displacement[at] = Displacement {
        rotation: swing,
        stretch,
    };

    simulation.output[at] = [None; MAX_AXES];
    if physics.drives.is_none() {
        return;
    }
    for axis in 0..MAX_AXES {
        let Some(source) = physics.sources.get(axis) else {
            continue;
        };
        let Some(gain) = physics.scales.get(axis).copied() else {
            continue;
        };
        // A source this build has never heard of drives **nothing**: it does
        // not fall back to `angle`, because guessing is the one thing a build
        // with no code for a value must not do (`docs/format.md`, `EXT-7`).
        let quantity = match source {
            OutputSource::Angle => swing,
            OutputSource::Length => stretch,
            OutputSource::X => offset[0],
            OutputSource::Y => offset[1],
            OutputSource::Unfamiliar(_) => continue,
        };
        let driven = quantity * gain;
        if driven.is_finite() {
            simulation.output[at][axis] = Some(driven);
        }
    }
}

/// The signed angle from one unit vector to another, in radians.
///
/// Exactly zero where the two agree, which is what lets a pendulum at rest
/// under no gravity displace its node by a bit-exact nothing (`PHYS-10`).
fn angle(from: [f32; 2], to: [f32; 2]) -> f32 {
    let cross = from[0] * to[1] - from[1] * to[0];
    let along = from[0] * to[0] + from[1] * to[1];
    cross.atan2(along)
}

fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

fn magnitude(value: [f32; 2]) -> f32 {
    (value[0] * value[0] + value[1] * value[1]).sqrt()
}

/// A vector scaled to unit length, or `None` where it has no direction.
fn unit(value: [f32; 2]) -> Option<[f32; 2]> {
    let length = magnitude(value);
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    Some([value[0] / length, value[1] / length])
}

#[cfg(test)]
mod tests {
    use rigel_format::{
        Axis, AxisPolarity, Binding, BindingKind, BindingValues, Cage, CompositionMode, Extensions,
        Id, Keypoint, Node, NodeBody, OutputSource, Parameter, PhysicsNode, Preserved, Puppet,
        Transform,
    };

    use super::*;
    use crate::counters::Counters;
    use crate::deforming::{self, JointFrame};
    use crate::{Runtime, Timestep, composing};

    const ROOT: Id = Id(10);
    const BOB: Id = Id(11);
    const DRIVEN: Id = Id(20);

    fn transform(rotation: f64) -> Transform {
        Transform {
            translation: [0.0, 0.0],
            rotation,
            scale: [1.0, 1.0],
        }
    }

    /// A root and one pendulum hanging from it, with the constants the caller
    /// names.
    ///
    /// The node is **unrotated**, so its arm rests along puppet-down and
    /// gravity is purely radial: the closed form below then has no angular
    /// term to account for.
    fn pendulum(frequency: f64, damping: f64, length: f64, gravity: f64) -> Puppet {
        Puppet {
            id: Id(1),
            name: String::from("pendulum"),
            high_water_mark: 1000,
            root: ROOT,
            gravity,
            composition_mode: CompositionMode::Sum,
            declared_version: None,
            nodes: vec![
                Node {
                    id: ROOT,
                    parent: Id::NONE,
                    name: String::from("root"),
                    transform: transform(0.0),
                    body: NodeBody::Composite(rigel_format::Composite::default()),
                    extensions: Extensions::default(),
                },
                Node {
                    id: BOB,
                    parent: ROOT,
                    name: String::from("bob"),
                    transform: transform(0.0),
                    body: NodeBody::Physics(PhysicsNode {
                        length,
                        gravity: 1.0,
                        frequency,
                        angle_damping: damping,
                        length_damping: damping,
                        output: Id::NONE,
                        output_source: Vec::new(),
                        output_scale: Vec::new(),
                    }),
                    extensions: Extensions::default(),
                },
            ],
            parameters: Vec::new(),
            bindings: Vec::new(),
            animations: Vec::new(),
            channel_mappings: Vec::new(),
            textures: Vec::new(),
            extensions: Extensions::default(),
            preserved: Preserved::default(),
        }
    }

    /// The same, with the pendulum driving a one-axis parameter over
    /// `[-1, 1]`.
    fn driving(source: OutputSource, gain: f64) -> Puppet {
        let mut puppet = pendulum(1.4, 0.5, 100.0, 1.0);
        if let NodeBody::Physics(node) = &mut puppet.nodes[1].body {
            node.output = DRIVEN;
            node.output_source = vec![source];
            node.output_scale = vec![gain];
        }
        puppet.parameters = vec![Parameter {
            order: None,
            mappable: true,
            id: DRIVEN,
            name: String::from("sway"),
            axes: vec![Axis {
                range: [-1.0, 1.0],
                polarity: AxisPolarity::Bilateral,
            }],
            keypoints: vec![Keypoint {
                id: Id(21),
                position: vec![0.0],
                neutral: true,
            }],
        }];
        puppet
    }

    fn frame() -> Timestep {
        Timestep::seconds(1.0 / 60.0).expect("a sixtieth of a second")
    }

    /// Where the pendulum ends up after twenty seconds, as a **stretch**: the
    /// node's own translation along its arm, which is the whole displacement
    /// of an unrotated node under purely radial gravity.
    fn settled(puppet: Puppet) -> f64 {
        let mut runtime = Runtime::install(puppet);
        let node = runtime.node(BOB).expect("the node");
        for _ in 0..(20 * 60) {
            runtime.advance(frame());
        }
        f64::from(runtime.pose().composed_transform(node).translation[1])
    }

    /// What a spring pendulum hangs at: gravity divided by the spring's
    /// stiffness, which is the square of its angular frequency.
    ///
    /// The closed form the sweep below measures against. It is the whole of
    /// the model at rest, which is what makes it worth comparing to — a build
    /// that invented its own stiffness would agree with itself and disagree
    /// with this.
    fn hangs_at(frequency: f64, gravity: f64) -> f64 {
        let resonance = std::f64::consts::TAU * frequency;
        f64::from(GRAVITY) * gravity / (resonance * resonance)
    }

    /// Whether a settled stretch agrees with the closed form.
    ///
    /// To a thousandth, **or to the resolution of the arm it sits on**,
    /// whichever is coarser: the pass evaluates in `f32`, so a stiff spring
    /// whose sag is a few ulps of its own length is at a precision floor and
    /// not at an instability. That floor is itself one of the sweep's
    /// findings.
    fn agrees(found: f64, want: f64, length: f64) -> bool {
        (found - want).abs() <= 1.0e-3 * want.abs() + 8.0 * f64::from(f32::EPSILON) * length
    }

    /// **The integrator-stability sweep, below the frontier.** A pendulum
    /// settles where the closed form says it does, over the range of
    /// frequency, damping, length and gravity a rig reaches.
    ///
    /// The figures and the method are in `docs/format.md`, *A physics node*.
    /// What makes this a measurement rather than a tautology is `hangs_at`:
    /// it is derived from the model's own statement — a resonant frequency,
    /// so a stiffness of its square — and not from this implementation.
    #[test]
    fn a_pendulum_settles_where_its_closed_form_says_below_the_frontier() {
        // Frequency, at the default damping. The frontier at this damping is
        // between 46 and 48 Hz; everything below it tracks.
        for frequency in [0.3, 0.5, 1.0, 1.4, 2.0, 4.0, 8.0, 16.0, 32.0, 46.0] {
            let want = hangs_at(frequency, 1.0);
            let found = settled(pendulum(frequency, 0.5, 100.0, 1.0));
            assert!(
                agrees(found, want, 100.0),
                "f={frequency}: settled at {found}, and the closed form says {want}"
            );
        }

        // Damping, which does not move the resting place and must not. The
        // frontier is the **product** of damping and frequency, at about 38.
        for damping in [0.05, 0.25, 0.5, 1.0, 4.0, 16.0] {
            let want = hangs_at(1.4, 1.0);
            let found = settled(pendulum(1.4, damping, 100.0, 1.0));
            assert!(
                ((found - want) / want).abs() < 1.0e-2,
                "damping {damping}: settled at {found}, and the closed form says {want}"
            );
        }

        // Length, which does not move the resting place either — the spring
        // is a frequency and the sag is a distance — until the arm is short
        // enough for the distance clamp to bind.
        for length in [10.0, 100.0, 1000.0, 1.0e5] {
            let want = hangs_at(1.4, 1.0);
            let found = settled(pendulum(1.4, 0.5, length, 1.0));
            assert!(
                ((found - want) / want).abs() < 1.0e-2,
                "length {length}: settled at {found}, and the closed form says {want}"
            );
        }

        // Gravity, proportionally, up to where the distance clamp binds.
        for gravity in [0.0, 0.5, 1.0, 10.0] {
            let want = hangs_at(1.4, gravity);
            let found = settled(pendulum(1.4, 0.5, 100.0, gravity));
            assert!(
                (found - want).abs() < 1.0e-2 * want.max(1.0),
                "gravity {gravity}: settled at {found}, and the closed form says {want}"
            );
        }
    }

    /// **The sweep, past the frontier.** Above it the simulation is bounded,
    /// finite and repeatable rather than right — which is what lets
    /// `docs/format.md` decline an upper bound on the constants themselves.
    ///
    /// The frontier is a property of the **fixed timestep**, not of the file:
    /// an explicit damping term is stable while `2ζ·2πf·h < 2` and the spring
    /// while `2πf·h < 2`, which at 240 Hz is a damping-frequency product of
    /// about 38 and a frequency of about 76. A bound in the validator would
    /// therefore make a file's validity depend on a runtime constant.
    #[test]
    fn past_the_frontier_the_simulation_stays_bounded_and_repeatable() {
        for (frequency, damping, length, gravity) in [
            (48.0, 0.5, 100.0, 1.0),
            (80.0, 0.0, 100.0, 1.0),
            (1.0e3, 1.0e3, 100.0, 1.0e3),
            (1.0e6, 0.0, 1.0, 1.0e6),
            (1.0e30, 1.0e30, 1.0e30, 1.0e30),
            (f64::MIN_POSITIVE, 0.0, f64::MAX, f64::MAX),
        ] {
            let reach = |()| -> [f32; 3] {
                let mut runtime = Runtime::install(pendulum(frequency, damping, length, gravity));
                let node = runtime.node(BOB).expect("the node");
                let mut furthest = [0.0f32; 3];
                for _ in 0..600 {
                    runtime.advance(frame());
                    let composed = runtime.pose().composed_transform(node);
                    assert!(
                        composed.translation[0].is_finite()
                            && composed.translation[1].is_finite()
                            && composed.rotation.is_finite(),
                        "f={frequency} d={damping} l={length} g={gravity}: not finite"
                    );
                    furthest = [
                        furthest[0].max(composed.translation[0].abs()),
                        furthest[1].max(composed.translation[1].abs()),
                        furthest[2].max(composed.rotation.abs()),
                    ];
                }
                furthest
            };
            let found = reach(());
            // The distance clamp bounds the arm at a multiple of `length`, so
            // the **stretch** it leaves on the transform is one less than
            // that multiple.
            let furthest = (MAX_DISTANCE_IN_LENGTHS - 1.0) * length as f32;
            assert!(
                found[0] <= furthest && found[1] <= furthest,
                "f={frequency} d={damping} l={length} g={gravity}: left its distance clamp \
                 at {found:?}"
            );
            assert_eq!(
                found,
                reach(()),
                "f={frequency} d={damping} l={length} g={gravity}: two runs disagreed"
            );
        }
    }

    /// The catch-up cap: a stalled frame produces **a capped amount of
    /// motion**, not a frame's worth of it, and the excess is discarded
    /// rather than carried.
    #[test]
    fn a_stalled_frame_simulates_the_cap_and_discards_the_rest() {
        let advance = |seconds: f64| -> f32 {
            let mut runtime = Runtime::install(pendulum(1.4, 0.5, 100.0, 1.0));
            let node = runtime.node(BOB).expect("the node");
            runtime.advance(Timestep::seconds(seconds).expect("a timestep"));
            runtime.pose().composed_transform(node).translation[1]
        };
        let capped = advance(f64::from(MAX_STEPS) * STEP);
        assert_eq!(
            advance(2.0),
            capped,
            "a two-second stall simulated more than the catch-up cap"
        );
        assert!(
            advance(1.0 / 60.0) < capped,
            "the cap is below an ordinary frame, so it caps nothing"
        );

        // And the discarded time does not come back on the frame after.
        let mut stalled = Runtime::install(pendulum(1.4, 0.5, 100.0, 1.0));
        let mut steady = Runtime::install(pendulum(1.4, 0.5, 100.0, 1.0));
        let node = stalled.node(BOB).expect("the node");
        stalled.advance(Timestep::seconds(2.0).expect("a timestep"));
        steady.advance(Timestep::seconds(f64::from(MAX_STEPS) * STEP).expect("a timestep"));
        for _ in 0..10 {
            stalled.advance(frame());
            steady.advance(frame());
        }
        assert_eq!(
            stalled.pose().composed_transform(node).translation,
            steady.pose().composed_transform(node).translation,
            "the discarded catch-up time was carried into the frames after the stall"
        );
    }

    /// The step is **fixed**, and the time a frame does not spend on a whole
    /// step **waits**: a frame shorter than a step moves nothing, and the
    /// halves add up to one.
    ///
    /// Splitting a span differently is not claimed in general, and must not
    /// be: the catch-up cap makes one long frame and several short ones
    /// genuinely different, which is the whole point of the cap. What is
    /// claimed is a fixed step and a residual that carries — `DET-5` injects
    /// a fixed *sequence* for exactly that reason.
    #[test]
    fn the_step_is_fixed_and_the_remainder_waits() {
        let over = |frames: u32, each: f64| -> [f32; 2] {
            let mut runtime = Runtime::install(pendulum(1.4, 0.5, 100.0, 1.0));
            let node = runtime.node(BOB).expect("the node");
            for _ in 0..frames {
                runtime.advance(Timestep::seconds(each).expect("a timestep"));
            }
            runtime.pose().composed_transform(node).translation
        };
        let still = over(1, 0.0);
        assert_eq!(
            over(1, STEP / 2.0),
            still,
            "a frame shorter than a step moved the simulation on"
        );
        assert_eq!(
            over(2, STEP / 2.0),
            over(1, STEP),
            "two half-steps did not add up to the step they make"
        );
        assert_ne!(over(1, STEP), still, "a whole step moved nothing");
    }

    /// Each output source drives its axis with the quantity it names, scaled
    /// by its gain and **clamped to the parameter's declared range**.
    #[test]
    fn an_output_source_drives_its_axis_with_the_quantity_it_names() {
        let drive = |source: OutputSource, gain: f64| -> f32 {
            let mut runtime = Runtime::install(driving(source, gain));
            let parameter = runtime.parameter(DRIVEN).expect("the parameter");
            for _ in 0..600 {
                runtime.advance(frame());
            }
            runtime.pose().parameter(parameter)[0]
        };

        // An unrotated pendulum under puppet-down gravity stretches and does
        // not swing, so `length` and `y` carry the sag and `angle` and `x`
        // carry nothing.
        let sag = hangs_at(1.4, 1.0) as f32;
        assert!((drive(OutputSource::Length, 0.01) - sag * 0.01).abs() < 1.0e-3);
        assert!((drive(OutputSource::Y, 0.01) - sag * 0.01).abs() < 1.0e-3);
        assert_eq!(drive(OutputSource::Angle, 1.0), 0.0);
        assert_eq!(drive(OutputSource::X, 1.0), 0.0);

        // The gain takes it past the parameter's range, and the clamp is what
        // bounds the feedback loop a binding on an ancestor would close.
        assert_eq!(drive(OutputSource::Length, 1.0), 1.0);
        assert_eq!(drive(OutputSource::Length, -1.0), -1.0);
    }

    /// A source this build has never heard of drives **nothing**, and the
    /// axis rests at its neutral coordinate rather than falling back to
    /// `angle`.
    #[test]
    fn an_unfamiliar_output_source_drives_nothing() {
        let unfamiliar = OutputSource::Unfamiliar(String::from("torque"));
        let mut runtime = Runtime::install(driving(unfamiliar, 1.0));
        let parameter = runtime.parameter(DRIVEN).expect("the parameter");
        for _ in 0..600 {
            runtime.advance(frame());
        }
        assert_eq!(
            runtime.pose().parameter(parameter),
            [0.0],
            "an unfamiliar output source fell back to a quantity it did not name"
        );
    }

    /// A pendulum with **no gravity anywhere** does not move at all, and the
    /// zero it leaves on its node is bit-exact.
    ///
    /// `PHYS-10`'s claim in miniature: one field at zero stops every
    /// pendulum. The exactness is what makes it an assertion about the
    /// arithmetic rather than about a tolerance.
    #[test]
    fn zero_gravity_leaves_a_pendulum_exactly_where_it_was_authored() {
        let mut runtime = Runtime::install(pendulum(1.4, 0.5, 100.0, 0.0));
        let node = runtime.node(BOB).expect("the node");
        let authored = runtime.pose().composed_transform(node);
        for _ in 0..600 {
            runtime.advance(frame());
        }
        assert_eq!(runtime.pose().composed_transform(node), authored);
    }

    // ------------------------------------------- a deformer above a physics node

    /// The cage the anchor tests below hang a pendulum inside.
    const CAGE: Id = Id(12);

    /// The parameter that bends it.
    const BEND: Id = Id(30);

    /// How far the cage's `deformation` binding moves every point beneath it
    /// at its far keypoint.
    const BENT_BY: [f64; 2] = [10.0, 0.0];

    /// A root, a cage beneath it, and one pendulum hanging **directly from
    /// the cage**.
    ///
    /// `rigged` does not isolate this shape: its two physics nodes sit one
    /// under the other, so the node whose parent *is* the cage is never the
    /// only one a test over that puppet reads, and the one below it moves for
    /// a reason of its own.
    ///
    /// The cage is one cell across a hundred units and its `deformation`
    /// binding moves **all four** grid points by the same offset at the far
    /// keypoint. Bilinear weights sum to one at every coordinate, so the map
    /// beneath it is a pure translation of exactly that offset — inside the
    /// cell and outside it — and what a point beneath takes is a figure
    /// rather than a reconstruction.
    fn cage_over_a_pendulum() -> Puppet {
        let mut puppet = pendulum(1.4, 0.5, 100.0, 1.0);
        puppet.nodes.insert(
            1,
            Node {
                id: CAGE,
                parent: ROOT,
                name: String::from("cage"),
                transform: transform(0.0),
                body: NodeBody::Cage(Cage {
                    rows: 2,
                    columns: 2,
                    extent: [100.0, 100.0],
                }),
                extensions: Extensions::default(),
            },
        );
        // The pendulum hangs from the cage rather than from the root, which
        // is the whole of the shape: its parent **is** a deformer, and its
        // own origin is the cage's centre.
        puppet.nodes[2].parent = CAGE;
        puppet.parameters = vec![Parameter {
            id: BEND,
            name: String::from("bend"),
            axes: vec![Axis {
                range: [0.0, 1.0],
                polarity: AxisPolarity::Unipolar,
            }],
            keypoints: vec![
                Keypoint {
                    id: Id(31),
                    position: vec![0.0],
                    neutral: true,
                },
                Keypoint {
                    id: Id(32),
                    position: vec![1.0],
                    neutral: false,
                },
            ],
            order: None,
            mappable: true,
        }];
        puppet.bindings = vec![Binding {
            id: Id(40),
            kind: BindingKind::Deformation,
            parameter: BEND,
            target: CAGE,
            values: BindingValues::Deformation(vec![vec![[0.0, 0.0]; 4], vec![BENT_BY; 4]]),
            stale: false,
            grid: Some([2, 2]),
        }];
        puppet
    }

    /// **A physics node whose parent *is* a deformer takes that deformer's
    /// displacement of its own origin into its anchor.**
    ///
    /// `docs/evaluation.md`, *Physics reads backwards, once*: `undisplaced`
    /// means undisplaced by **that node's own simulation**, and nothing else.
    /// A deformer's displacement of the node's own origin is not that node's
    /// output, so reading it cannot run away — and a node whose anchor
    /// excluded it hangs straight off the bend while the art around it moves,
    /// which is `DEF-7`'s own wrong build one level down.
    ///
    /// Read off the node's **own** composed transform, which is where its
    /// simulated displacement lands: a bend that reached the anchor changes
    /// what the arm is measured from, and one that did not leaves the
    /// simulation bit-identical.
    #[test]
    fn a_deformer_above_a_physics_node_moves_its_anchor() {
        let simulated = |held: f64| -> [u32; 3] {
            let mut runtime = Runtime::install(cage_over_a_pendulum());
            let parameter = runtime.parameter(BEND).expect("the parameter resolves");
            runtime
                .drive_parameter(parameter, &[held])
                .expect("nothing else drives it");
            // Enough frames for the moved anchor to be read — the backward
            // read is one frame old — and few enough that the bob has not
            // swung back onto its arm.
            for _ in 0..4 {
                runtime.advance(frame());
            }
            let node = runtime.node(BOB).expect("the node");
            let placed = runtime.pose().composed_transform(node);
            [
                placed.rotation.to_bits(),
                placed.translation[0].to_bits(),
                placed.translation[1].to_bits(),
            ]
        };

        assert_ne!(
            simulated(1.0),
            simulated(0.0),
            "bending the cage left the simulation of the node hanging straight \
             from it bit-identical: its own origin displacement never reached \
             its anchor"
        );
    }

    /// A second pendulum hanging from the first, which is `rigged`'s own
    /// shape: two physics nodes one under the other, both beneath the cage.
    const TIP: Id = Id(13);

    /// The same, with a second pendulum hanging from the first.
    ///
    /// Both nodes are beneath the cage, so each takes the map at **its own**
    /// rest origin and neither takes the other's.
    fn cage_over_a_pendulum_chain() -> Puppet {
        let mut puppet = cage_over_a_pendulum();
        let mut tip = puppet.nodes[2].clone();
        tip.id = TIP;
        tip.parent = BOB;
        tip.name = String::from("tip");
        tip.transform.translation = [0.0, 20.0];
        puppet.nodes.push(tip);
        puppet
    }

    /// One pass over a puppet with the parameter held at a stated value, in
    /// the frame loop's own order and with [`simulate`] left out.
    ///
    /// Every displacement therefore stays at rest, which is what makes the
    /// anchor and the node's posed origin comparable: the one quantity an
    /// anchor leaves out is exactly zero.
    fn evaluate(puppet: &Puppet, held: f32) -> (Resolved, Pose, Simulation) {
        let resolved = Resolved::of(puppet).0;
        let mut pose = Pose::at_rest(&resolved);
        let mut simulation = Simulation::at_rest(&resolved, pose.accumulated());
        let parameter = resolved.parameter(BEND).expect("the parameter resolves");
        pose.parameter_mut(parameter)[0] = held;
        composing::composing(
            puppet,
            &resolved,
            &mut pose,
            &mut crate::counters::Counters::default(),
        );
        displace(&resolved, &mut simulation, &mut pose);
        tree::tree_transform(&resolved, &mut pose);
        anchors(&resolved, &pose, &mut simulation);
        tree::geometry(&resolved, &mut pose);
        let mut frames = vec![JointFrame::default(); resolved.joints];
        deforming::deforming(&resolved, &mut pose, &mut frames, &mut Counters::default());
        anchor_origins(&resolved, &pose, &mut simulation);
        (resolved, pose, simulation)
    }

    /// One node's anchor and its posed origin, which an undisplaced physics
    /// node's are the same point.
    fn anchor_and_origin(
        resolved: &Resolved,
        pose: &Pose,
        simulation: &Simulation,
        id: Id,
    ) -> ([f32; 2], [f32; 2]) {
        let node = resolved.node(id).expect("the node resolves");
        let at = resolved
            .physics
            .iter()
            .position(|physics| physics.node == node)
            .expect("the node is a physics node");
        (
            simulation.anchor[at].translation,
            pose.transform(node).translation,
        )
    }

    /// With nothing simulated, a physics node's anchor is **exactly** the
    /// origin stage 6 placed it at.
    ///
    /// The two differ only by the node's own simulated displacement, so at
    /// rest they are one point and the equality is bit-exact rather than
    /// near. The figure is pinned as well, because *equal to the posed
    /// origin* is also true of a build in which neither moved.
    #[test]
    fn an_undisplaced_anchor_is_exactly_the_origin_stage_six_placed() {
        let puppet = cage_over_a_pendulum();
        let (resolved, pose, simulation) = evaluate(&puppet, 1.0);
        let bent = [BENT_BY[0] as f32, BENT_BY[1] as f32];

        let (anchor, origin) = anchor_and_origin(&resolved, &pose, &simulation, BOB);
        assert_eq!(
            (anchor, origin),
            (bent, bent),
            "a physics node hanging from a bent cage did not hang from where \
             the cage put it"
        );

        // And a cage nobody deformed moves neither: `DEF-6` asks for exactly
        // zero, which is what makes the anchor at rest the one an install
        // seeded.
        let (resolved, pose, simulation) = evaluate(&puppet, 0.0);
        let (anchor, origin) = anchor_and_origin(&resolved, &pose, &simulation, BOB);
        assert_eq!((anchor, origin), ([0.0, 0.0], [0.0, 0.0]));
    }

    /// **An origin displacement does not cascade into a descendant's
    /// anchor.**
    ///
    /// Stage 6 gives every node one contribution per enclosing deformer, at
    /// **its own** rest position (`docs/evaluation.md`, *A deformer
    /// contributes a displacement taken from rest coordinates*). A physics
    /// node beneath another therefore takes the cage's map once, and an
    /// anchor composed from a parent whose origin stage 6 had already moved
    /// would take it twice — which is invisible on a chain whose links sit
    /// close together, the map varying little between them.
    #[test]
    fn an_origin_displacement_does_not_cascade_into_a_descendants_anchor() {
        let (resolved, pose, simulation) = evaluate(&cage_over_a_pendulum_chain(), 1.0);
        let bent = [BENT_BY[0] as f32, BENT_BY[1] as f32];

        let (anchor, origin) = anchor_and_origin(&resolved, &pose, &simulation, TIP);
        assert_eq!(
            (anchor, origin),
            ([bent[0], bent[1] + 20.0], [bent[0], bent[1] + 20.0]),
            "the node below took its parent's origin displacement as well as \
             its own"
        );
    }
}
