//! Acceptance tests for `rigel-runtime`, subsystem S4 — the evaluation pass.
//!
//! Written from `docs/requirements/puppet-acceptance.md` and
//! `docs/evaluation.md` by `acceptance-planner`, **without sight of an
//! implementation** — there is none; `crates/rigel-runtime` is a declared
//! surface whose every body is `unimplemented!()`. These tests therefore fail,
//! and that is what confirms them: a criterion is confirmed by a test that is
//! written and fails for the stated reason (`.claude/rules/testing.md`).
//!
//! **An acceptance test that seems wrong is a finding, not an obstacle**
//! (`docs/testing.md`), and the implementer is the one person who must not be
//! the one to change it.
//!
//! # Reading this suite
//!
//! One module per group of criteria, and every test names in its own name and
//! in a comment above it the criterion it implements. Where a criterion has a
//! stored half and an evaluated half, the stored half is already asserted in
//! `crates/rigel-format/tests/acceptance/` and the comment here says so: this
//! suite carries the half that needs a pass to have run.
//!
//! Criteria tagged `judgment` or `gate` have no test anywhere, by definition.
//! They are listed in the module that would have carried them, so that reading
//! a module tells you what it does **not** assert.
//!
//! # Two things every test here depends on
//!
//! **A pose is read after the frame, not from it.** `advance` borrows the
//! runtime mutably, so the shape throughout is `runtime.advance(frame());`
//! and then `runtime.pose()`.
//!
//! **Expectations come out of the fixture.** Every hand-derived figure is
//! committed in the fixture as marked extension data and read back here, for
//! the reason `DET-4` gives: an expectation taken from the implementation
//! establishes only that the build agrees with itself.
//!
//! # This file exists so cargo runs the directory
//!
//! Cargo auto-discovers `tests/*.rs` and `tests/<dir>/main.rs` and nothing
//! else. A `tests/acceptance/` holding only test modules is **silently
//! skipped**, and a test directory nothing runs is worse than no test
//! directory (`docs/testing.md`).

mod support;

/// The counting allocator, shared with `rigel-format`'s acceptance suite.
///
/// Included rather than copied. A `#[global_allocator]` is a property of a
/// **binary**, so the file is written to be registered by each binary that
/// wants one — its own module comment says so — and a second copy would be a
/// second thing to keep in step. `rigel-runtime` does not know it exists, and
/// must not: a library that depended on one would impose it on both
/// applications.
#[path = "../../../rigel-format/tests/shared/counting_allocator.rs"]
mod counting;

#[global_allocator]
static ALLOCATOR: counting::Counting = counting::Counting;

mod animation;
mod blending;
mod concerns;
mod deformation;
mod determinism;
mod grid;
mod mapping;
mod opacity;
mod physics;
mod render;
mod workload_dimensions;
