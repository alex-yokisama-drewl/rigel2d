//! The committed workload generator.
//!
//! Declared dimensions in, a valid `.rigel2d` archive out, deterministically.
//!
//! ```no_run
//! let declared = rigel_workload::Dimensions::probe();
//! let built = rigel_workload::build(&declared).expect("the declaration is buildable");
//! built.write_into(std::path::Path::new("target/workloads")).expect("written");
//! ```
//!
//! # It uses no project code, and that is the whole point
//!
//! This crate depends on **no other crate in this workspace**, the same rule
//! `crates/rigel-fixtures` carries and for the same reason: a workload produced
//! by our writer and read back by our reader proves only that we agree with
//! ourselves. `TOOL-1` in `docs/requirements/puppet-acceptance.md` exists to
//! prove a third party can write a valid puppet without our code, and the
//! generated workloads double as the conformance fixture for it. Reaching for a
//! `rigel-format` type here is the one failure this crate exists to prevent.
//!
//! Everything it writes is encoded from `docs/format.md`. Where this crate and
//! that document disagree, the document is right.
//!
//! # It is deterministic
//!
//! The same dimensions produce the same bytes. That is what lets the generated
//! workloads be regenerated rather than committed — several hundred megabytes
//! of file for a program that reproduces them exactly — and what makes drift
//! visible as a changed digest.
//!
//! Two things that would break it are therefore excluded. Nothing reads the
//! clock, a path or an environment variable; and the pseudo-random sequence is
//! [`rng::Rng`], written out here, rather than a crate whose algorithm is not a
//! stability guarantee.
//!
//! # What it does not do
//!
//! It does not know what `reference` or `stress` is. Those are declarations,
//! committed elsewhere, and a generator that could only emit two fixed puppets
//! could not emit a third. See [`Dimensions`] for how the declaration maps onto
//! the table in `docs/requirements/platform.md`, and for the rows that are not
//! a writer's to emit at all.

mod archive;
pub mod dimensions;
pub mod distribution;
pub mod image;
pub mod mesh;
mod puppet;
pub mod rng;

#[cfg(test)]
mod tests;

pub use dimensions::{AnimationShape, Dimensions, EndBehaviour, KeyframeShape, Problem, Textures};
pub use puppet::{Achieved, AchievedAnimation, Workload, build};
pub use rng::DEFAULT_SEED;
