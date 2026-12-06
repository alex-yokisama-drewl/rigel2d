//! What a stored identifier resolves to at load, for the frame loop.
//!
//! `docs/vocabulary.md`: a **handle** is what an identifier resolves to once,
//! at load or when a source connects; the in-memory reference the frame loop
//! uses, because nothing in it may resolve by name. **Never written to a
//! file** — the stored form and the in-memory form are deliberately different
//! things, which is the whole of [I3](../../../docs/invariants.md).
//!
//! # Every handle here is opaque, and that is the point
//!
//! None of them exposes what it resolved to. A handle carrying a public index
//! or a public [`rigel_format::Id`] is one somebody can store in a file, which
//! is the state I3 exists to make unreachable. Going the other way —
//! identifier to handle — is [`crate::Runtime::node`] and its siblings, and it
//! happens at load rather than per frame; going back, for a report or a
//! message, is [`crate::Runtime::node_id`] and [`crate::Runtime::parameter_id`]
//! and is equally not frame-loop work.
//!
//! A handle is only valid for the [`crate::Runtime`] that issued it. Handles
//! from two runtimes are not interchangeable and nothing here makes them
//! comparable across one: the index is private, so the only way to obtain one
//! is resolution.

/// One node of the installed puppet's tree.
///
/// Ordered, and the order is the tree's own preorder, which is draw order —
/// see [`crate::Runtime::nodes`]. `Ord` is derived so that a test or a caller
/// can hold a set of them deterministically, never so that anything in the
/// pass sorts by it: every sum in the pass is ordered by stored identifier
/// (`docs/evaluation.md`), never by a handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeHandle(pub(crate) usize);

/// One parameter of the installed puppet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ParameterHandle(pub(crate) usize);

/// One animation of the installed puppet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AnimationHandle(pub(crate) usize);

/// One channel the installed puppet has a mapping for.
///
/// **Resolved when a source connects, never per frame**
/// (`docs/evaluation.md`, *What the frame loop may not do*). A channel is named
/// outward — it is supplied by a source the puppet has never met — so the name
/// is the contract and [I3](../../../docs/invariants.md) does not bind it;
/// what I3 binds is that the name is resolved once and the frame loop then
/// carries this instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChannelHandle(pub(crate) usize);

/// One **texture** the installed puppet carries.
///
/// A part *references* a texture and never owns one (`docs/vocabulary.md`), and
/// several parts may reference the same one — which is why this is a handle of
/// its own rather than something read off a part. *One bind per distinct
/// texture* is measurable only because two parts sharing artwork yield the same
/// handle here (`docs/runtime.md`, *Textures reach the GPU however the counters
/// say*; `LOOP-2`).
///
/// Opaque, for the reason every handle in this module is: a handle carrying a
/// public index is one somebody can write into a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextureHandle(pub(crate) usize);
