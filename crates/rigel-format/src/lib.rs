//! Parsing, validation and canonical writing of a puppet file.
//!
//! No GPU, no window, no toolkit — see `docs/stack.md`.
//!
//! # This was a contract, and it is filled in
//!
//! The surface was declared by `acceptance-planner` from the criteria in
//! `docs/requirements/puppet-acceptance.md`, before any implementation existed and
//! without sight of one, so that the acceptance tests in `tests/acceptance/` have
//! something to compile against. Tasks 4 to 7 of `docs/wip/s2-format.md` filled
//! it in, and nothing in it is `unimplemented!()` any more.
//!
//! Each item says what it must do and names the criterion that drives it. Where
//! this surface and a criterion disagree, **the criterion wins** — this crate is
//! derived from it, not the other way round.
//!
//! # The shape of a load
//!
//! [`load`] takes a path and **returns a value**. It never mutates anything the
//! caller already holds, which is how
//! [I4](../../../docs/invariants.md) — *a load that fails never replaces what is
//! already displayed* — is met structurally rather than by care: a caller that
//! holds a puppet and asks for another cannot have lost the first, because the
//! failing call had nothing to lose it through.
//!
//! # The two error families
//!
//! [`Rejection`] is why a file was refused: a malformed container, a major
//! version this build does not implement, a load limit, unparsable JSON, or a
//! list of [`Violation`]s. [`SaveError`] is why a save was refused, and the
//! validation half of it carries the same [`Violation`]s — the validator is one
//! validator, gating load and save alike (`VAL-13`).

#![forbid(unsafe_code)]

mod archive;
pub mod containment;
pub mod counters;
mod decode;
mod derived_influence;
mod install_work;
mod json;
pub mod limits;
pub mod load;
pub mod puppet;
pub mod save;
pub mod validate;
pub mod version;

pub use counters::{LoadCounters, SaveCounters};

pub use containment::{
    NodeKind, StoredKind, draws, draws_stored, may_be_root, may_be_root_stored, may_contain,
    may_contain_stored,
};
pub use limits::{
    Basis, CAGE_GRID_POINT_RESIDENT_BYTES, DERIVED_INFLUENCE_ENTRY_BYTES,
    DERIVED_INFLUENCE_NODE_PASS_BYTES, Figure, LimitKind, declared_limit,
};
pub use load::{
    ArchiveFault, ExtensionNotice, LoadReport, Loaded, Rejection, VersionGap, load, read_version,
};
pub use puppet::{
    Animation, Axis, AxisPolarity, Binding, BindingKind, BindingValues, BlendMode, Cage,
    ChainDeformer, ChannelMapping, Composite, CompositionMode, ControlPoint, DEFAULT_OPACITY,
    EndBehaviour, ExtensionEntry, Extensions, Id, Interpolation, Joint, JointDrive, Keyframe,
    Keypoint, Mask, Mesh, Node, NodeBody, OpaqueNode, OutputSource, Parameter, Part, PhysicsNode,
    Preserved, PreservedMembers, Provenance, Puppet, ResponseCurve, TextureFlip, TextureRecord,
    Track, Transform, Trigger,
};
pub use save::{SaveError, SaveOutcome, SaveStep, save, save_as, save_with_injected_failure};
pub use validate::{
    PhysicsConstant, Rule, ValidRange, Violation, declared_range, validate, validate_file,
};
pub use version::FormatVersion;
