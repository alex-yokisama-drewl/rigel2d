//! Writing a puppet file: canonical bytes, through one atomic path.
//!
//! # The order the three jobs happen in
//!
//! **Canonicalise, then validate, then write**, and the first two are the way
//! round that is easy to get wrong.
//!
//! `docs/format.md` states ordering twice — its *Validation* list requires a
//! parameter's keypoints ordered, and its *Canonical serialisation* section
//! makes ordering part of the canonical form. The first reads as a rule about a
//! value and the second is a rule about **writing**, and `ID-3` is what settles
//! which: it reverses a puppet's nodes, parameters, textures, bindings and every
//! parameter's keypoints *in memory*, then expects the save to succeed and the
//! reload to come back canonically ordered. That holds only if the writer puts
//! the puppet in canonical order **before** handing it to the validator. See
//! `docs/wip/s2-format.md`, task 6's *Traps*.
//!
//! # Where the atomicity comes from
//!
//! [I7](../../../docs/invariants.md) — *a failed save never damages the previous
//! file* — is structural here rather than careful: the whole archive is built in
//! memory, written to a temporary **in the destination directory**, flushed, and
//! only then renamed over the destination. Nothing truncates or appends to the
//! file being replaced, so there is no window in which it is half a puppet.
//! [`SaveStep`] names each step and [`save_with_injected_failure`] fails at one,
//! which is how `VER-5` asserts it rather than inspecting it.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::containment::NodeKind;
use crate::json::Json;
use crate::puppet::{
    Animation, Binding, BindingValues, BlendMode, ChannelMapping, CompositionMode, DEFAULT_OPACITY,
    Extensions, Id, Mask, Mesh, Node, NodeBody, OutputSource, Parameter, Part, PhysicsNode,
    Preserved, Puppet, TextureFlip, TextureRecord, Track, Transform,
};
use crate::validate::Violation;
use crate::version::{FORMAT_NAME, FormatVersion};

/// What a successful save produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveOutcome {
    /// The file written.
    pub path: PathBuf,
    /// The sibling holding the pre-upgrade bytes, when the file being replaced
    /// declared a lower minor version. Named by appending
    /// `.bak-<major>.<minor>` — the version the backup **holds** (`VER-4`,
    /// `docs/format.md`).
    ///
    /// `None` for every save that is not an upgrade, which is what lets `FILE-2`
    /// assert the directory afterwards holds the puppet and nothing else.
    pub backup: Option<PathBuf>,
    /// What this save cost, per operation and attributed to it.
    ///
    /// On the outcome rather than anywhere accumulated, for the reason
    /// [`crate::Loaded`] carries its own: the quantity is per operation and
    /// `CNT-6` asks for it attributed to the one that produced it. A **refused**
    /// save has no outcome and so no figure, which is the honest shape — under
    /// [I7](../../../docs/invariants.md) it has also left nothing behind to
    /// count.
    pub counters: crate::counters::SaveCounters,
}

/// Why a save was refused.
#[derive(Clone, Debug, PartialEq)]
pub enum SaveError {
    /// The validator rejected the puppet. The **same** validator that gates a
    /// load: a save never writes a puppet a load would refuse (`VAL-13`,
    /// `EDIT-1`).
    Invalid(Vec<Violation>),
    /// The write failed. The previous file is intact
    /// ([I7](../../../docs/invariants.md)).
    Io(String),
    /// The puppet's high-water mark leaves no identifier to issue, so the
    /// fresh one [`save_as`] needs cannot be had (`ID-4`).
    ///
    /// Reachable from a **file**: `docs/format.md` requires a writer to take
    /// the mark from the file it read, so a stranger declaring it at the
    /// maximum hands this build a puppet that can issue nothing. Nothing is
    /// written and the previous file is untouched.
    IdentifiersExhausted,
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Invalid(violations) => {
                write!(f, "refused: the puppet is invalid")?;
                for broken in violations {
                    write!(f, "\n  {}: {}", broken.rule.as_str(), broken.detail)?;
                }
                Ok(())
            }
            SaveError::Io(detail) => write!(f, "refused: {detail}"),
            SaveError::IdentifiersExhausted => write!(
                f,
                "refused: the puppet's high-water mark is at its maximum, so no \
                 identifier is left to issue"
            ),
        }
    }
}

impl std::error::Error for SaveError {}

/// One step of the write, for the failure injection `VER-5` and
/// [I7](../../../docs/invariants.md) require.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SaveStep {
    /// Writing the version-upgrade backup sibling.
    WriteBackup,
    /// Writing the new bytes to a temporary in the destination directory.
    WriteTemporary,
    /// Flushing that temporary to the filesystem.
    FlushTemporary,
    /// Renaming it over the destination.
    Rename,
}

impl SaveStep {
    /// Every step a save goes through. `VER-5` injects a failure at each, and a
    /// step added later is covered by being added here.
    ///
    /// This is also the order they happen in: the previous bytes are secured
    /// before anything else begins, because an upgrade is the one save that
    /// cannot be undone by saving again.
    pub const ALL: &'static [SaveStep] = &[
        SaveStep::WriteBackup,
        SaveStep::WriteTemporary,
        SaveStep::FlushTemporary,
        SaveStep::Rename,
    ];

    fn as_str(self) -> &'static str {
        match self {
            SaveStep::WriteBackup => "writing the version-upgrade backup",
            SaveStep::WriteTemporary => "writing the temporary",
            SaveStep::FlushTemporary => "flushing the temporary",
            SaveStep::Rename => "renaming the temporary over the destination",
        }
    }
}

/// Writes `puppet` to `path`, canonically and atomically.
///
/// Canonical means the same puppet produces the same bytes: JSON keys sorted,
/// collections in their stated order, numbers in one format, and every zip
/// default pinned — entry order, modification times, compression per entry kind,
/// external attributes (`CANON-1`, `CANON-3`, `docs/format.md`). Nothing about
/// the machine that wrote it reaches the file: no username, no hostname, no path
/// (`CANON-2`).
///
/// Material this build does not understand is written back **verbatim**,
/// positioned by its marker. Re-emitting a stranger's values through our own
/// number formatter would damage values we by definition do not understand
/// (`EXT-4`, `VER-1`).
///
/// Validates first, and refuses rather than writing a puppet a load would reject
/// (`VAL-13`). Atomic: a failure at any step leaves the previous file intact
/// ([I7](../../../docs/invariants.md), `VER-5`).
///
/// When the file being replaced declares a lower minor version, the bytes read
/// are kept as a sibling before anything is replaced (`VER-4`).
pub fn save(puppet: &Puppet, path: &Path) -> Result<SaveOutcome, SaveError> {
    write_file(puppet, path, None)
}

/// Writes `puppet` to `path` as a **different puppet**.
///
/// Issues a fresh identifier for the puppet itself before writing, because the
/// identifier identifies the puppet rather than the file: copying a file is not
/// a new puppet, and deliberately making a different one is (`ID-9`).
pub fn save_as(puppet: &mut Puppet, path: &Path) -> Result<SaveOutcome, SaveError> {
    // Refused rather than asserted: the mark is file-derived, so a puppet with
    // none left to issue is a file a stranger wrote and not a bug here.
    // Nothing has been written at this point, so the previous file is intact
    // either way ([I7](../../../docs/invariants.md)).
    let fresh = puppet
        .issue_identifier()
        .ok_or(SaveError::IdentifiersExhausted)?;
    puppet.id = fresh;
    write_file(puppet, path, None)
}

/// [`save`], failing deliberately at one step.
///
/// Exists for `VER-5` and [I7](../../../docs/invariants.md): *a failed save never
/// damages the previous file* is a claim about every step of the write, and the
/// only way to assert it is to make each step fail. Production code never calls
/// this; it is part of the public surface because the acceptance suite is a
/// separate crate target and I7 is not a thing to assert by inspection.
pub fn save_with_injected_failure(
    puppet: &Puppet,
    path: &Path,
    fail_at: SaveStep,
) -> Result<SaveOutcome, SaveError> {
    write_file(puppet, path, Some(fail_at))
}

// --------------------------------------------------------------- the write

fn io(detail: impl Into<String>) -> SaveError {
    SaveError::Io(detail.into())
}

/// The one write path. [`save`], [`save_as`] and [`save_with_injected_failure`]
/// differ only in what they do to the puppet first and where they fail.
fn write_file(
    puppet: &Puppet,
    path: &Path,
    fail_at: Option<SaveStep>,
) -> Result<SaveOutcome, SaveError> {
    // Canonical order first, so that the validator sees the puppet as it will
    // be written rather than as the caller happened to assemble it. See the
    // module header.
    let canonical = canonicalise(puppet);
    crate::validate::validate(&canonical).map_err(SaveError::Invalid)?;

    let version = canonical.declared_version.unwrap_or(FormatVersion::CURRENT);
    let bytes = archive(&canonical, version)?;

    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    let upgrading = upgrade_from(path, version);

    // **Bytes written per save**: what this save puts on disk, the
    // version-upgrade backup included. `docs/runtime.md`'s definition table
    // owns the quantity and the reason the backup is in it.
    let mut bytes_written: u64 = 0;

    // Step 1: the previous bytes, before anything else begins.
    let mut backup: Option<PathBuf> = None;
    let mut backup_is_ours = false;
    if fail_at == Some(SaveStep::WriteBackup) {
        return Err(injected(SaveStep::WriteBackup));
    }
    if let Some(held) = upgrading {
        let sibling = backup_path(path, held);
        // **An existing backup is never replaced.** The backup exists because
        // an upgrade is the one save that saving again cannot undo, so
        // overwriting an older one takes away the thing it was kept for. The
        // save continues: the puppet is still written, and the backup already
        // on disk still holds a readable file at the version its name claims.
        if sibling.exists() {
            backup = Some(sibling);
        } else {
            backup_is_ours = true;
            let previous =
                fs::read(path).map_err(|e| io(format!("{path:?} is not readable: {e}")))?;
            // Through a temporary of its own, so that a half-written backup
            // never stands in for the file it exists to preserve.
            put(directory, &sibling, &previous, None)?;
            bytes_written += previous.len() as u64;
            backup = Some(sibling);
        }
    }

    // Steps 2 to 4: the file itself. Nothing touches `path` until the new bytes
    // are complete on disk, which is where [I7] comes from.
    let undo = |error: SaveError| -> SaveError {
        if backup_is_ours && let Some(sibling) = &backup {
            let _ = fs::remove_file(sibling);
        }
        error
    };
    match put(directory, path, &bytes, fail_at) {
        Ok(()) => Ok(SaveOutcome {
            path: path.to_path_buf(),
            backup,
            counters: crate::counters::SaveCounters {
                bytes_written: bytes_written + bytes.len() as u64,
            },
        }),
        Err(error) => Err(undo(error)),
    }
}

fn injected(step: SaveStep) -> SaveError {
    io(format!("a failure was injected while {}", step.as_str()))
}

/// Writes `bytes` to `target` without the destination ever holding a partial
/// file: a temporary beside it, flushed, then renamed over.
///
/// `fail_at` is the acceptance suite's injection point and is `None` everywhere
/// else; a step it names is not performed, and the temporary is removed.
fn put(
    directory: &Path,
    target: &Path,
    bytes: &[u8],
    fail_at: Option<SaveStep>,
) -> Result<(), SaveError> {
    let temporary = temporary_beside(directory, target);
    let clean = |error: SaveError| -> SaveError {
        let _ = fs::remove_file(&temporary);
        error
    };

    if fail_at == Some(SaveStep::WriteTemporary) {
        return Err(clean(injected(SaveStep::WriteTemporary)));
    }
    // **Exclusive create, not `File::create`.** `create` truncates whatever is
    // at the path and follows a symlink to wherever it points, so a name
    // already taken — by a leftover from a killed save, or by something
    // planted in a directory the user chose — would be written through.
    // `create_new` refuses instead, which is also what keeps a save touching
    // nothing outside the file's own directory.
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|e| clean(io(format!("{temporary:?} is not writable: {e}"))))?;
    file.write_all(bytes)
        .map_err(|e| clean(io(format!("{temporary:?} is not written: {e}"))))?;

    if fail_at == Some(SaveStep::FlushTemporary) {
        drop(file);
        return Err(clean(injected(SaveStep::FlushTemporary)));
    }
    file.sync_all()
        .map_err(|e| clean(io(format!("{temporary:?} is not flushed: {e}"))))?;
    drop(file);

    if fail_at == Some(SaveStep::Rename) {
        return Err(clean(injected(SaveStep::Rename)));
    }
    fs::rename(&temporary, target).map_err(|e| {
        clean(io(format!(
            "{temporary:?} is not renamed over {target:?}: {e}"
        )))
    })?;
    Ok(())
}

/// A name no puppet file has, in the directory the destination sits in — the
/// same filesystem, because a rename across one is not atomic.
///
/// Removed by the rename on the way out, which is what `FILE-2` asserts: a save
/// leaves the puppet and nothing else.
fn temporary_beside(directory: &Path, target: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let stem = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("puppet"));
    directory.join(format!(".{stem}.saving-{}-{n}", std::process::id()))
}

/// The version the file being replaced declares, when replacing it is an
/// **upgrade** — the same major, a lower minor (`docs/format.md`, *The upgrading
/// save keeps the previous bytes*).
///
/// A destination that is not there, is not a puppet, or declares the version
/// being written is not an upgrade and gets no backup.
fn upgrade_from(path: &Path, writing: FormatVersion) -> Option<FormatVersion> {
    if !path.exists() {
        return None;
    }
    let found = crate::load::read_version(path).ok()?;
    (found.major == writing.major && found.minor < writing.minor).then_some(found)
}

/// The backup's name: the original with `.bak-<major>.<minor>` appended, the
/// version the backup **holds** rather than the one being written (`VER-4`).
fn backup_path(path: &Path, held: FormatVersion) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from("puppet"));
    name.push_str(&format!(".bak-{}.{}", held.major, held.minor));
    path.with_file_name(name)
}

// -------------------------------------------------------- canonical order

/// The puppet as it will be written: every collection in the order
/// `docs/format.md`'s *Canonical serialisation* states.
///
/// `nodes` depth-first preorder with siblings in draw order; every collection
/// carrying identifiers ordered by identifier; an animation's triggers by
/// event name, since a trigger carries no identifier; keypoints by position,
/// **with each binding's values permuted alongside them**, because the stored
/// form indexes a binding's values positionally by keypoint and reordering one
/// without the other is a change of meaning rather than a reorder (`ID-3`).
///
/// **Every collection's canonical order is established here and nowhere else.**
/// [`crate::decode`] sorts nothing: a `Puppet` built or edited in memory — a
/// trigger added in Studio — has never been near the decoder, and an order it
/// could only inherit from a read would make one puppet have two spellings.
///
/// **A chain deformer's `joints` is the one collection carrying identifiers
/// that is deliberately absent from the list above** (`CHN-1`,
/// `docs/format.md`). Its order *is* the polyline, so sorting it by identifier
/// would rewire the chain into a different shape with every value in the file
/// unchanged — a corruption no value comparison finds, and one a rigger meets
/// as the rig bending somewhere else after inserting a joint mid-chain. A
/// per-axis list is positional for the same kind of reason and is likewise
/// never sorted. What is still owed is making the exemption a **declaration**
/// rather than this absence, so a collection added later cannot inherit it.
fn canonicalise(puppet: &Puppet) -> Puppet {
    let mut out = puppet.clone();

    out.textures.sort_by_key(|texture| texture.id);
    out.parameters.sort_by_key(|parameter| parameter.id);
    out.bindings.sort_by_key(|binding| binding.id);
    // A binding of a kind this build cannot read is still a binding in the
    // stored collection, and the collection's canonical order is ascending
    // identifier. Sorted here so that the writer's merge of the two has one
    // ascending run to walk whatever order the file carried them in.
    out.preserved
        .opaque_bindings
        .sort_by_key(|binding| binding.id);
    out.animations.sort_by_key(|animation| animation.id);
    // Triggers by event name, and the preserved material sitting on them with
    // them — a trigger has no identifier, so its preserved path names a
    // position, exactly as a binding's values do below.
    let mut triggers_moved: Vec<(Id, Vec<usize>)> = Vec::new();
    for animation in &mut out.animations {
        animation.tracks.sort_by_key(|track| track.id);

        let order = trigger_permutation(&animation.triggers);
        if order.iter().enumerate().all(|(at, from)| at == *from) {
            continue;
        }
        animation.triggers = order
            .iter()
            .map(|from| animation.triggers[*from].clone())
            .collect();
        triggers_moved.push((animation.id, order));
    }
    for (animation, order) in &triggers_moved {
        repath(&mut out.preserved, *animation, "triggers", order);
    }
    out.channel_mappings.sort_by_key(|mapping| mapping.id);

    // Keypoints by position, and the values stored against them with them.
    let mut permutations: Vec<(Id, Vec<usize>)> = Vec::new();
    for parameter in &mut out.parameters {
        let order = sorting_permutation(parameter);
        if order.iter().enumerate().all(|(at, from)| at == *from) {
            continue;
        }
        parameter.keypoints = order
            .iter()
            .map(|from| parameter.keypoints[*from].clone())
            .collect();
        permutations.push((parameter.id, order));
    }
    for (parameter, order) in &permutations {
        for binding in &mut out.bindings {
            if binding.parameter != *parameter || binding.values.len() != order.len() {
                continue;
            }
            binding.values = permute(&binding.values, order);
            repath(&mut out.preserved, binding.id, "values", order);
        }
    }

    // The tree, and with it the opaque entries that sit in it.
    let order = node_order(&out);
    let nodes = std::mem::take(&mut out.nodes);
    let opaque = std::mem::take(&mut out.preserved.opaque_nodes);
    for slot in &order {
        match slot {
            Slot::Typed(at) => out.nodes.push(nodes[*at].clone()),
            Slot::Opaque(at) => out.preserved.opaque_nodes.push(opaque[*at].clone()),
        }
    }

    out.extensions
        .entries
        .sort_by(|a, b| a.namespace.cmp(&b.namespace));
    for node in &mut out.nodes {
        node.extensions
            .entries
            .sort_by(|a, b| a.namespace.cmp(&b.namespace));
        // **Masks by `source`.** The entries union, so their order cannot
        // matter to the result and a reordering is not a different puppet —
        // which is exactly why it must not survive into the file (`MASK-3`).
        //
        // Nothing is repathed for this one, unlike the keypoint and trigger
        // sorts above: a mask entry's preserved members are keyed by the
        // `source` they sit on rather than by a position, so a sort cannot
        // move them (`crate::decode`, *Why an entry's preserved members are
        // keyed by `source`*).
        if let Some(masks) = node.body.masks_mut() {
            masks.sort_by_key(|mask| mask.source);
        }
    }
    out.preserved
        .members
        .sort_by(|a, b| a.owner.cmp(&b.owner).then_with(|| a.path.cmp(&b.path)));
    out
}

/// The indices of a parameter's keypoints in position order.
///
/// Lexicographic over the position vector, which is the order the corpus
/// carries and the one [`crate::validate`] enforces — a parameter may declare
/// two axes, so *along their axis* names no order for a two-dimensional one.
/// Stable, so two keypoints at one position keep the order they were in; that
/// pair is invalid and the validator is what says so.
fn sorting_permutation(parameter: &Parameter) -> Vec<usize> {
    let mut order: Vec<usize> = (0..parameter.keypoints.len()).collect();
    order.sort_by(|a, b| {
        let (left, right) = (
            &parameter.keypoints[*a].position,
            &parameter.keypoints[*b].position,
        );
        for (held, next) in left.iter().zip(right) {
            match held.partial_cmp(next) {
                Some(std::cmp::Ordering::Equal) | None => {}
                Some(other) => return other,
            }
        }
        left.len().cmp(&right.len())
    });
    order
}

fn permute(values: &BindingValues, order: &[usize]) -> BindingValues {
    match values {
        BindingValues::Transform(held) => {
            BindingValues::Transform(order.iter().map(|from| held[*from]).collect())
        }
        BindingValues::Deformation(held) => {
            BindingValues::Deformation(order.iter().map(|from| held[*from].clone()).collect())
        }
        BindingValues::Opacity(held) => {
            BindingValues::Opacity(order.iter().map(|from| held[*from]).collect())
        }
        BindingValues::Joint(held) => {
            BindingValues::Joint(order.iter().map(|from| held[*from]).collect())
        }
    }
}

/// The indices of an animation's triggers in event-name order.
///
/// A trigger carries no identifier — nothing refers to one — so the name is
/// what orders them (`docs/format.md`, *A trigger*). Stable, so two triggers
/// naming one event keep the order they were in; that pair is invalid and
/// [`crate::Rule::TriggerEventsUnique`] is what says so.
fn trigger_permutation(triggers: &[crate::puppet::Trigger]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..triggers.len()).collect();
    order.sort_by(|a, b| triggers[*a].event.cmp(&triggers[*b].event));
    order
}

/// Moves preserved members with the entries they sit on, when a collection
/// addressed by position is reordered.
///
/// Two collections are in that position. A later-version file's unknown member
/// on one of a transform binding's values is located at
/// `["values", "<position>"]`, and one on a trigger at
/// `["triggers", "<position>"]`. Everything else a puppet holds is keyed on an
/// identifier and survives a reorder untouched.
///
/// `head` is the first step of the path, and `order[at]` is where the entry now
/// at `at` came *from*.
fn repath(preserved: &mut Preserved, owner: Id, head: &str, order: &[usize]) {
    // `order[at]` is where the value at `at` came *from*, so the inverse is
    // what rewrites an old position into a new one.
    let mut moved_to: BTreeMap<String, usize> = BTreeMap::new();
    for (at, from) in order.iter().enumerate() {
        moved_to.insert(from.to_string(), at);
    }
    for row in &mut preserved.members {
        if row.owner != owner || row.path.len() != 2 || row.path[0] != head {
            continue;
        }
        if let Some(at) = moved_to.get(&row.path[1]) {
            row.path[1] = at.to_string();
        }
    }
}

/// One entry of the stored `nodes` array: a node this build reads, or one of a
/// kind it does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Typed(usize),
    Opaque(usize),
}

/// The stored order of `nodes`: depth-first preorder, siblings in draw order.
///
/// Opaque entries sit in it too — the writer has to put a node of a kind it
/// cannot read back in the tree, which is why [`crate::OpaqueNode`] carries the
/// `id` and `parent` it declares.
///
/// **An opaque entry goes back where it was among its siblings.** Order among
/// siblings is draw order — the one thing order is allowed to decide — and
/// `EXT-7` asks that unrecognised material change none of it, so an entry
/// stored *before* a typed sibling must come back before it. The two
/// collections arrive separately, and
/// [`crate::OpaqueNode::typed_siblings_before`] is what records the
/// interleaving: an entry is spliced in after that many of its parent's typed
/// children. Appending the opaque ones afterwards instead is correct only for
/// the arrangement where every one of them was already last.
///
/// Tolerant of a tree that is not one: this runs **before** the validator, so a
/// cycle or a second root must come out as some order rather than as a hang.
fn node_order(puppet: &Puppet) -> Vec<Slot> {
    let opaque = &puppet.preserved.opaque_nodes;
    let mut children: BTreeMap<Id, Vec<Slot>> = BTreeMap::new();
    for (at, node) in puppet.nodes.iter().enumerate() {
        children
            .entry(node.parent)
            .or_default()
            .push(Slot::Typed(at));
    }
    for (at, node) in opaque.iter().enumerate() {
        let siblings = children.entry(node.parent).or_default();
        // Just before the typed sibling that followed it, which is the one
        // that many typed siblings along. Opaque entries already spliced in
        // sit *after* this position when they had the same count, so the two
        // of them keep their stored order.
        let at_slot = siblings
            .iter()
            .enumerate()
            .filter(|(_, slot)| matches!(slot, Slot::Typed(_)))
            .nth(node.typed_siblings_before)
            .map(|(position, _)| position)
            .unwrap_or(siblings.len());
        siblings.insert(at_slot, Slot::Opaque(at));
    }

    let mut seen_typed = vec![false; puppet.nodes.len()];
    let mut seen_opaque = vec![false; opaque.len()];
    let mut out: Vec<Slot> = Vec::with_capacity(puppet.nodes.len() + opaque.len());
    let mut stack: Vec<Slot> = children.get(&Id::NONE).cloned().unwrap_or_default();
    stack.reverse();
    while let Some(slot) = stack.pop() {
        let id = match slot {
            Slot::Typed(at) => {
                if std::mem::replace(&mut seen_typed[at], true) {
                    continue;
                }
                puppet.nodes[at].id
            }
            Slot::Opaque(at) => {
                if std::mem::replace(&mut seen_opaque[at], true) {
                    continue;
                }
                opaque[at].id
            }
        };
        out.push(slot);
        if let Some(below) = children.get(&id) {
            for child in below.iter().rev() {
                stack.push(*child);
            }
        }
    }
    // Anything the walk did not reach — a second root, a cycle, a parent that
    // resolves to nothing. All three are rules the validator names, and all
    // three still have to be written somewhere for it to name them.
    for (at, seen) in seen_typed.iter().enumerate() {
        if !seen {
            out.push(Slot::Typed(at));
        }
    }
    for (at, seen) in seen_opaque.iter().enumerate() {
        if !seen {
            out.push(Slot::Opaque(at));
        }
    }
    out
}

// --------------------------------------------------------- the archive

/// The default a field is absent at, per `docs/format.md`.
const DEFAULT_GRAVITY: f64 = 1.0;
const DEFAULT_LENGTH: f64 = 100.0;
const DEFAULT_FREQUENCY: f64 = 1.0;
const DEFAULT_DAMPING: f64 = 0.5;

/// Where a texture payload's entry name begins and ends.
const TEXTURE_PREFIX: &str = "textures/";
const TEXTURE_SUFFIX: &str = ".png";

/// The whole archive, in memory.
///
/// Built before anything is written, so the one thing the filesystem sees is a
/// complete file ([I7](../../../docs/invariants.md)).
fn archive(puppet: &Puppet, version: FormatVersion) -> Result<Vec<u8>, SaveError> {
    let mut entries: Vec<(String, Vec<u8>)> = vec![
        (
            String::from("puppet.json"),
            Writer { puppet }.document().to_canonical_bytes(),
        ),
        (String::from("rigel2d.json"), manifest(version)),
    ];
    for texture in &puppet.textures {
        entries.push((
            format!("{TEXTURE_PREFIX}{}{TEXTURE_SUFFIX}", texture.id.0),
            texture.payload.clone(),
        ));
    }
    // Entry order fixed, sorted by path.
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    // The pinned modification time: the earliest a zip date field expresses, so
    // there is no question of it having come from a clock.
    let fixed = zip::DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0)
        .map_err(|e| io(format!("1980-01-01 is not a zip date: {e}")))?;

    let mut buffer = std::io::Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut buffer);
        for (name, data) in &entries {
            // Compression fixed per entry kind: a PNG is already deflated inside
            // its own container, and storing it keeps the payload extractable in
            // one step, which is what `TOOL-3` rests on. The deflate level is
            // whatever the locked dependency set defaults to, which is what
            // fixes it.
            let method = if name.ends_with(TEXTURE_SUFFIX) {
                zip::CompressionMethod::Stored
            } else {
                zip::CompressionMethod::Deflated
            };
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(method)
                .last_modified_time(fixed)
                .large_file(false)
                // Pinned, so no umask of the writing machine reaches the file.
                .unix_permissions(0o644);
            writer
                .start_file(name.clone(), options)
                .map_err(|e| io(format!("{name} is not started: {e}")))?;
            writer
                .write_all(data)
                .map_err(|e| io(format!("{name} is not written: {e}")))?;
        }
        writer
            .finish()
            .map_err(|e| io(format!("the archive is not finished: {e}")))?;
    }
    Ok(buffer.into_inner())
}

/// `rigel2d.json`: the format name and the version, and nothing else.
fn manifest(version: FormatVersion) -> Vec<u8> {
    let mut numbers = Object::new();
    numbers.integer("major", u64::from(version.major));
    numbers.integer("minor", u64::from(version.minor));
    let mut out = Object::new();
    out.text("format", FORMAT_NAME);
    out.put("version", numbers.into_json());
    out.into_json().to_canonical_bytes()
}

// ------------------------------------------------------------ the document

/// A JSON object under construction.
///
/// Members go in in whatever order the code finds them and come out sorted:
/// [`Json::write_canonical`] is the one place the canonical member order lives.
struct Object(Vec<(String, Json)>);

impl Object {
    fn new() -> Self {
        Object(Vec::new())
    }

    fn put(&mut self, key: &str, value: Json) {
        self.0.push((key.to_owned(), value));
    }

    fn number(&mut self, key: &str, value: f64) {
        self.put(key, number(value));
    }

    fn integer(&mut self, key: &str, value: u64) {
        self.put(key, Json::Number(value.to_string()));
    }

    /// A whole number that may be negative — a parameter's order is the one
    /// the format defines.
    fn signed(&mut self, key: &str, value: i64) {
        self.put(key, Json::Number(value.to_string()));
    }

    fn text(&mut self, key: &str, value: &str) {
        self.put(key, Json::String(value.to_owned()));
    }

    /// A reference, written only when it names something. The reserved zero
    /// means *no reference*, and an absent member reads back as it.
    fn reference(&mut self, key: &str, id: Id) {
        if id != Id::NONE {
            self.integer(key, id.0);
        }
    }

    fn into_json(self) -> Json {
        Json::Object(self.0)
    }
}

/// One number, in the one format the whole file uses.
///
/// The shortest decimal that reads back as the same `f64`, which is what the
/// corpus was authored with — a unit test below holds the two against each
/// other, because a writer that disagrees with the specification's own corpus
/// about how to spell a number produces a file that churns for no reason.
///
/// Only ever reached for a finite value: [`crate::validate`] runs first, and
/// between them [`crate::Rule::NumbersFinite`] and
/// [`crate::Rule::BezierControlValueFinite`] refuse every number this build
/// interprets that is not one. **Two rules and not one**, because a Bézier
/// control point is deliberately outside the `NumbersFinite` walk so that one
/// defect names one rule — which also means a change to either rule's reach is
/// a change to this comment. Preserved material is not interpreted and is
/// written back as the bytes it arrived as, so it never comes through here.
fn number(value: f64) -> Json {
    Json::Number(if value.is_finite() {
        decimal(value)
    } else {
        // Unreachable: the save was validated. JSON cannot spell a non-finite
        // number, so there is nothing better to write than a finite one.
        debug_assert!(false, "a non-finite number reached the writer");
        String::from("0.0")
    })
}

/// The shortest decimal that reads back as the same `f64`, spelled the way the
/// corpus spells it.
///
/// Rust's own shortest-round-trip formatter and the one `rigel-fixtures` writes
/// through differ in exactly one place: a positive exponent carries a `+` there
/// and no sign here. Everything else — where the exponential form begins, how
/// many digits it carries, the trailing `.0` on an integral value — is the same
/// shortest representation, and the unit test below holds the two against each
/// other over the corpus's values, the edges of the type and a seeded sample.
fn decimal(value: f64) -> String {
    let rendered = format!("{value:?}");
    match rendered.split_once('e') {
        Some((mantissa, exponent)) if !exponent.starts_with('-') => {
            format!("{mantissa}e+{exponent}")
        }
        _ => rendered,
    }
}

/// Material kept as the bytes it arrived as.
fn raw(bytes: &[u8]) -> Json {
    Json::Raw(String::from_utf8_lossy(bytes).into_owned())
}

fn pair(value: [f64; 2]) -> Json {
    Json::Array(value.iter().map(|held| number(*held)).collect())
}

fn pairs(values: &[[f64; 2]]) -> Json {
    Json::Array(values.iter().map(|held| pair(*held)).collect())
}

fn composition_mode(mode: &CompositionMode) -> &str {
    match mode {
        CompositionMode::Sum => "sum",
        CompositionMode::Unfamiliar(token) => token,
    }
}

fn output_source(source: &OutputSource) -> &str {
    match source {
        OutputSource::Angle => "angle",
        OutputSource::Length => "length",
        OutputSource::X => "x",
        OutputSource::Y => "y",
        OutputSource::Unfamiliar(token) => token,
    }
}

fn end_behaviour(behaviour: &crate::puppet::EndBehaviour) -> &str {
    use crate::puppet::EndBehaviour;
    match behaviour {
        EndBehaviour::Loop => "loop",
        EndBehaviour::Hold => "hold",
        EndBehaviour::Release => "release",
        EndBehaviour::Unfamiliar(token) => token,
    }
}

/// The mode of the segment a keyframe opens, or `None` where the writer stores
/// nothing: **linear is the absent form**, so an all-linear track stores no
/// mode anywhere.
fn interpolation(mode: &crate::puppet::Interpolation) -> Option<&str> {
    use crate::puppet::Interpolation;
    match mode {
        Interpolation::Linear => None,
        Interpolation::Stepped => Some("stepped"),
        Interpolation::InverseStepped => Some("inverse_stepped"),
        Interpolation::Bezier => Some("bezier"),
        Interpolation::Unfamiliar(token) => Some(token),
    }
}

fn axis_polarity(polarity: &crate::puppet::AxisPolarity) -> &str {
    use crate::puppet::AxisPolarity;
    match polarity {
        AxisPolarity::Bilateral => "bilateral",
        AxisPolarity::Unipolar => "unipolar",
        // A value the format defines, written rather than left to be inferred
        // from an absence (`VAL-21`).
        AxisPolarity::Unknown => "unknown",
        AxisPolarity::Unfamiliar(token) => token,
    }
}

/// `puppet.json`, from a puppet already in canonical order.
struct Writer<'a> {
    puppet: &'a Puppet,
}

impl Writer<'_> {
    fn document(&self) -> Json {
        let puppet = self.puppet;
        let mut out = Object::new();
        out.integer("id", puppet.id.0);
        out.text("name", &puppet.name);
        out.integer("high_water_mark", puppet.high_water_mark);
        out.integer("root", puppet.root.0);
        // Absent when it holds its default, which is the whole of the
        // stored-form rule (`PHYS-10`).
        if puppet.gravity != DEFAULT_GRAVITY {
            out.number("gravity", puppet.gravity);
        }
        // Written even holding the only value the format defines, which is the
        // single stated exception to that rule (`DET-6`).
        out.text(
            "composition_mode",
            composition_mode(&puppet.composition_mode),
        );

        let order = node_order(puppet);
        if !order.is_empty() {
            out.put(
                "nodes",
                Json::Array(order.iter().map(|slot| self.slot(*slot)).collect()),
            );
        }
        if !puppet.parameters.is_empty() {
            out.put(
                "parameters",
                Json::Array(
                    puppet
                        .parameters
                        .iter()
                        .map(|parameter| self.parameter(parameter))
                        .collect(),
                ),
            );
        }
        let bindings = self.bindings();
        if !bindings.is_empty() {
            out.put("bindings", Json::Array(bindings));
        }
        if !puppet.animations.is_empty() {
            out.put(
                "animations",
                Json::Array(
                    puppet
                        .animations
                        .iter()
                        .map(|animation| self.animation(animation))
                        .collect(),
                ),
            );
        }
        if !puppet.channel_mappings.is_empty() {
            out.put(
                "channel_mappings",
                Json::Array(
                    puppet
                        .channel_mappings
                        .iter()
                        .map(|mapping| self.mapping(mapping))
                        .collect(),
                ),
            );
        }
        if !puppet.textures.is_empty() {
            out.put(
                "textures",
                Json::Array(
                    puppet
                        .textures
                        .iter()
                        .map(|texture| self.texture(texture))
                        .collect(),
                ),
            );
        }
        self.extensions(&mut out, puppet.id, &[], &puppet.extensions);
        self.preserve(&mut out, puppet.id, &[]);
        out.into_json()
    }

    // ---------------------------------------------------- preservation

    /// Every member this build has no typed slot for, back where its marker
    /// puts it.
    ///
    /// Contents verbatim, position canonical — the pair `EXT-4` asserts. Each
    /// value is the text it arrived as, and where it is written is set by the
    /// canonical member order rather than by where it was found.
    ///
    /// Reads **every** row matching the owner and path rather than the first:
    /// an object can carry both an `x` marker the reader had nowhere typed to
    /// put and unmarked members a later version licensed, and those arrive as
    /// two rows.
    fn preserve(&self, object: &mut Object, owner: Id, path: &[&str]) {
        for row in &self.puppet.preserved.members {
            if row.owner != owner || row.path.len() != path.len() {
                continue;
            }
            if !row.path.iter().zip(path).all(|(held, want)| held == want) {
                continue;
            }
            for (name, text) in &row.members {
                object.put(name, raw(text));
            }
        }
    }

    /// Whether anything was preserved at one place, which is what keeps an
    /// object that would otherwise be omitted from taking its contents with it.
    fn preserved_at(&self, owner: Id, path: &[&str]) -> bool {
        self.puppet.preserved.members.iter().any(|row| {
            row.owner == owner
                && row.path.len() == path.len()
                && row.path.iter().zip(path).all(|(held, want)| held == want)
        })
    }

    /// The `x` marker: namespaced values the core format does not define,
    /// ordered by namespace, which is the canonical position — keyed on the
    /// marker, which a build can read without understanding the contents.
    fn extensions(&self, object: &mut Object, owner: Id, path: &[&str], held: &Extensions) {
        if held.entries.is_empty() {
            return;
        }
        let mut marker = Object::new();
        for entry in &held.entries {
            let mut body = Object::new();
            body.text("name", &entry.name);
            body.text("version", &entry.version);
            body.put("data", raw(&entry.data));
            let mut inside: Vec<&str> = path.to_vec();
            inside.push("x");
            inside.push(&entry.namespace);
            self.preserve(&mut body, owner, &inside);
            marker.put(&entry.namespace, body.into_json());
        }
        object.put("x", marker.into_json());
    }

    // ----------------------------------------------------------- nodes

    fn slot(&self, slot: Slot) -> Json {
        match slot {
            Slot::Typed(at) => self.node(&self.puppet.nodes[at]),
            // A node of a kind this build does not know, back exactly as it
            // arrived and placed by the `id` and `parent` it declares (`EXT-7`).
            Slot::Opaque(at) => raw(&self.puppet.preserved.opaque_nodes[at].source),
        }
    }

    fn node(&self, node: &Node) -> Json {
        let mut out = Object::new();
        out.integer("id", node.id.0);
        // Written even for the root, whose parent is the reserved zero: the
        // tree is a flat array and `parent` is how it is read back.
        out.integer("parent", node.parent.0);
        out.text("name", &node.name);
        out.put(
            "transform",
            self.transform(node.id, &["transform"], &node.transform),
        );
        match &node.body {
            NodeBody::Composite(composite) => {
                out.text("kind", NodeKind::Composite.as_str());
                self.drawing(
                    &mut out,
                    node.id,
                    composite.opacity,
                    &composite.blend_mode,
                    &composite.masks,
                );
            }
            NodeBody::Cage(cage) => {
                out.text("kind", NodeKind::Cage.as_str());
                // All three always written: `docs/format.md`'s absent-when-
                // default rule binds exactly the fields that document gives a
                // default, and it gives none of these one. A cage's rest
                // points are **not** here — they are regular by construction
                // and derived from these three numbers.
                out.integer("rows", cage.rows);
                out.integer("columns", cage.columns);
                out.put("extent", pair(cage.extent));
            }
            NodeBody::ChainDeformer(chain) => {
                out.text("kind", NodeKind::ChainDeformer.as_str());
                // **In authored order.** `joints` is the one collection whose
                // order is the polyline rather than a sort, so `canonicalise`
                // leaves it alone and so does this (`CHN-1`).
                out.put(
                    "joints",
                    Json::Array(
                        chain
                            .joints
                            .iter()
                            .map(|joint| {
                                let mut held = Object::new();
                                held.integer("id", joint.id.0);
                                held.put("position", pair(joint.position));
                                self.preserve(&mut held, joint.id, &[]);
                                held.into_json()
                            })
                            .collect(),
                    ),
                );
            }
            NodeBody::Part(part) => {
                out.text("kind", NodeKind::Part.as_str());
                self.part(&mut out, node.id, part);
            }
            NodeBody::Physics(physics) => {
                out.text("kind", NodeKind::Physics.as_str());
                self.physics(&mut out, physics);
            }
        }
        self.extensions(&mut out, node.id, &[], &node.extensions);
        self.preserve(&mut out, node.id, &[]);
        out.into_json()
    }

    /// The three members a node that draws carries: its `opacity`, its
    /// `blend_mode` and its `masks`.
    ///
    /// **Each is absent at its default**, which is the whole stored form of a
    /// default here — a reader accepts one written out and this writer never
    /// emits one, so one puppet has one canonical file (`OPA-3`, `MASK-2`).
    /// The entries are already in `source` order, which
    /// [`canonicalise`] put them in.
    ///
    /// `mask`, the spelling a 3.1 file used, is **never** written: the array
    /// replaced it, and emitting both would give one state two stored forms.
    fn drawing(
        &self,
        out: &mut Object,
        owner: Id,
        opacity: f64,
        blend_mode: &BlendMode,
        masks: &[Mask],
    ) {
        if opacity != DEFAULT_OPACITY {
            out.number("opacity", opacity);
        }
        if blend_mode != &BlendMode::Normal {
            out.text("blend_mode", blend_mode.as_str());
        }
        if masks.is_empty() {
            return;
        }
        out.put(
            "masks",
            Json::Array(
                masks
                    .iter()
                    .map(|mask| {
                        let mut held = Object::new();
                        held.integer("source", mask.source.0);
                        if mask.invert {
                            held.put("invert", Json::Bool(true));
                        }
                        let key = mask.source.0.to_string();
                        self.preserve(&mut held, owner, &["masks", key.as_str()]);
                        held.into_json()
                    })
                    .collect(),
            ),
        );
    }

    fn part(&self, out: &mut Object, owner: Id, part: &Part) {
        self.mesh(out, owner, &part.mesh);
        out.integer("texture", part.texture.0);
        self.drawing(out, owner, part.opacity, &part.blend_mode, &part.masks);
        if part.texture_flip != TextureFlip::default()
            || self.preserved_at(owner, &["texture_flip"])
        {
            let mut flip = Object::new();
            flip.put("left_right", Json::Bool(part.texture_flip.left_right));
            flip.put("top_bottom", Json::Bool(part.texture_flip.top_bottom));
            self.preserve(&mut flip, owner, &["texture_flip"]);
            out.put("texture_flip", flip.into_json());
        }
        if let Some(provenance) = &part.provenance {
            let mut record = Object::new();
            record.text("source_id", &provenance.source_id);
            record.text("content_hash", &provenance.content_hash);
            self.preserve(&mut record, owner, &["provenance"]);
            out.put("provenance", record.into_json());
        }
    }

    /// Every constant absent when it holds the default `docs/format.md`'s *A
    /// physics node* table gives it, and nothing simulated ever (`PHYS-8`).
    fn physics(&self, out: &mut Object, physics: &PhysicsNode) {
        if physics.length != DEFAULT_LENGTH {
            out.number("length", physics.length);
        }
        if physics.gravity != DEFAULT_GRAVITY {
            out.number("gravity", physics.gravity);
        }
        if physics.frequency != DEFAULT_FREQUENCY {
            out.number("frequency", physics.frequency);
        }
        if physics.angle_damping != DEFAULT_DAMPING {
            out.number("angle_damping", physics.angle_damping);
        }
        if physics.length_damping != DEFAULT_DAMPING {
            out.number("length_damping", physics.length_damping);
        }
        out.reference("output", physics.output);
        if !physics.output_source.is_empty() {
            out.put(
                "output_source",
                Json::Array(
                    physics
                        .output_source
                        .iter()
                        .map(|source| Json::String(output_source(source).to_owned()))
                        .collect(),
                ),
            );
        }
        if !physics.output_scale.is_empty() {
            out.put(
                "output_scale",
                Json::Array(
                    physics
                        .output_scale
                        .iter()
                        .map(|gain| number(*gain))
                        .collect(),
                ),
            );
        }
    }

    /// A node's transform, **always written whole**: the document gives its
    /// rotation and scale no default, so an identity one is written like any
    /// other (`docs/format.md`, *Canonical serialisation*).
    fn transform(&self, owner: Id, path: &[&str], transform: &Transform) -> Json {
        let mut out = Object::new();
        out.put("translation", pair(transform.translation));
        out.number("rotation", transform.rotation);
        out.put("scale", pair(transform.scale));
        self.preserve(&mut out, owner, path);
        out.into_json()
    }

    /// The geometry a part carries. **Absent is an empty mesh**: a part with
    /// no geometry yet carries none, which is what the containment fixtures'
    /// added leaves are built from. A cage holds no mesh at all.
    fn mesh(&self, out: &mut Object, owner: Id, mesh: &Mesh) {
        if mesh.vertices.is_empty()
            && mesh.uvs.is_empty()
            && mesh.triangles.is_empty()
            && !self.preserved_at(owner, &["mesh"])
        {
            return;
        }
        let mut held = Object::new();
        held.put("vertices", pairs(&mesh.vertices));
        held.put("uvs", pairs(&mesh.uvs));
        held.put(
            "triangles",
            Json::Array(
                mesh.triangles
                    .iter()
                    .map(|corners| {
                        Json::Array(
                            corners
                                .iter()
                                .map(|corner| Json::Number(corner.to_string()))
                                .collect(),
                        )
                    })
                    .collect(),
            ),
        );
        self.preserve(&mut held, owner, &["mesh"]);
        out.put("mesh", held.into_json());
    }

    // ------------------------------------------------------ parameters

    fn parameter(&self, parameter: &Parameter) -> Json {
        let mut out = Object::new();
        out.integer("id", parameter.id.0);
        out.text("name", &parameter.name);
        out.put(
            "axes",
            Json::Array(
                parameter
                    .axes
                    .iter()
                    .enumerate()
                    .map(|(at, axis)| {
                        let mut held = Object::new();
                        held.put("range", pair(axis.range));
                        held.text("polarity", axis_polarity(&axis.polarity));
                        let step = at.to_string();
                        self.preserve(&mut held, parameter.id, &["axes", step.as_str()]);
                        held.into_json()
                    })
                    .collect(),
            ),
        );
        out.put(
            "keypoints",
            Json::Array(
                parameter
                    .keypoints
                    .iter()
                    .map(|keypoint| {
                        let mut held = Object::new();
                        held.integer("id", keypoint.id.0);
                        held.put(
                            "position",
                            Json::Array(
                                keypoint
                                    .position
                                    .iter()
                                    .map(|coordinate| number(*coordinate))
                                    .collect(),
                            ),
                        );
                        if keypoint.neutral {
                            held.put("neutral", Json::Bool(true));
                        }
                        self.preserve(&mut held, keypoint.id, &[]);
                        held.into_json()
                    })
                    .collect(),
            ),
        );
        // The rigger's arrangement, which is a stored field rather than the
        // order of the collection. Absent is legal and sorts last.
        if let Some(order) = parameter.order {
            out.signed("order", order);
        }
        // Absent when true, so absent means *offered* — the direction that
        // fails safely. The derived `true` a channel mapping implies is never
        // written back (`MAP-3`).
        if !parameter.mappable {
            out.put("mappable", Json::Bool(false));
        }
        self.preserve(&mut out, parameter.id, &[]);
        out.into_json()
    }

    // -------------------------------------------------------- bindings

    /// The stored `bindings` array: every binding this build reads and every
    /// entry of a kind it does not, in **one ascending run of identifiers**.
    ///
    /// The two arrive in separate collections — an unfamiliar kind is opaque
    /// material rather than a binding ([`crate::OpaqueBinding`]) — and the
    /// canonical order for the collection is the identifier, so the merge is
    /// the whole of putting one back where it came from. A binding this build
    /// cannot read is written back **exactly as it arrived** (`UNK-3`): nothing
    /// re-formats its numbers, because values we by definition do not
    /// understand would be damaged silently.
    fn bindings(&self) -> Vec<Json> {
        let mut rows: Vec<(Id, Json)> = self
            .puppet
            .bindings
            .iter()
            .map(|binding| (binding.id, self.binding(binding)))
            .collect();
        rows.extend(
            self.puppet
                .preserved
                .opaque_bindings
                .iter()
                .map(|binding| (binding.id, raw(&binding.source))),
        );
        rows.sort_by_key(|(id, _)| *id);
        rows.into_iter().map(|(_, written)| written).collect()
    }

    fn binding(&self, binding: &Binding) -> Json {
        let mut out = Object::new();
        out.integer("id", binding.id.0);
        out.text("kind", binding.kind.as_str());
        out.integer("parameter", binding.parameter.0);
        out.integer("target", binding.target.0);
        out.put(
            "values",
            match &binding.values {
                BindingValues::Transform(values) => Json::Array(
                    values
                        .iter()
                        .enumerate()
                        .map(|(at, held)| {
                            let step = at.to_string();
                            self.transform(binding.id, &["values", step.as_str()], held)
                        })
                        .collect(),
                ),
                BindingValues::Deformation(values) => {
                    Json::Array(values.iter().map(|offsets| pairs(offsets)).collect())
                }
                BindingValues::Opacity(values) => {
                    Json::Array(values.iter().map(|held| number(*held)).collect())
                }
                BindingValues::Joint(values) => Json::Array(
                    values
                        .iter()
                        .enumerate()
                        .map(|(at, held)| {
                            let step = at.to_string();
                            self.joint_drive(binding.id, &["values", step.as_str()], held)
                        })
                        .collect(),
                ),
            },
        );
        // Written only when set (`docs/format.md`, *Stale bindings are a state*).
        if binding.stale {
            out.put("stale", Json::Bool(true));
        }
        // A conditional member: the rows and columns a cage binding was
        // authored against, **never their product**. Written back exactly as
        // it was read, because it is the record a re-grid is judged against
        // rather than anything derived from the cage now.
        if let Some([rows, columns]) = binding.grid {
            out.put(
                "grid",
                Json::Array(vec![
                    Json::Number(rows.to_string()),
                    Json::Number(columns.to_string()),
                ]),
            );
        }
        self.preserve(&mut out, binding.id, &[]);
        out.into_json()
    }

    /// One entry of a `joint` binding's values.
    ///
    /// **`angle` is always written and `length` only when it is driven.** The
    /// absence of a length *is* the stored form of *not driven*, so writing a
    /// scale of `1` in its place would invent the second spelling `JNT-3`
    /// exists to forbid; and an angle of `0` is a contribution that changes
    /// nothing rather than an absent member, so it is written as the number it
    /// is.
    fn joint_drive(&self, owner: Id, path: &[&str], drive: &crate::puppet::JointDrive) -> Json {
        let mut out = Object::new();
        out.number("angle", drive.angle);
        if let Some(length) = drive.length {
            out.number("length", length);
        }
        self.preserve(&mut out, owner, path);
        out.into_json()
    }

    // ------------------------------------------------------ animations

    fn animation(&self, animation: &Animation) -> Json {
        let mut out = Object::new();
        out.integer("id", animation.id.0);
        out.text("name", &animation.name);
        out.put(
            "tracks",
            Json::Array(
                animation
                    .tracks
                    .iter()
                    .map(|track| self.track(track))
                    .collect(),
            ),
        );
        // Always written: `docs/format.md` states no default for it, and a
        // field with no stated default is written whatever it holds.
        out.text("end_behaviour", end_behaviour(&animation.end_behaviour));
        // Canonically ordered by event name — established by `canonicalise`,
        // which this writer runs behind, not assumed of what it was handed —
        // and absent when empty.
        if !animation.triggers.is_empty() {
            out.put(
                "triggers",
                Json::Array(
                    animation
                        .triggers
                        .iter()
                        .enumerate()
                        .map(|(at, trigger)| {
                            let mut held = Object::new();
                            held.text("event", &trigger.event);
                            let step = at.to_string();
                            self.preserve(&mut held, animation.id, &["triggers", step.as_str()]);
                            held.into_json()
                        })
                        .collect(),
                ),
            );
        }
        self.preserve(&mut out, animation.id, &[]);
        out.into_json()
    }

    fn track(&self, track: &Track) -> Json {
        let mut out = Object::new();
        out.integer("id", track.id.0);
        out.integer("parameter", track.parameter.0);
        // Both are written whatever they hold. *Absent is zero* is the
        // reader's rule and not the writer's (`docs/format.md`,
        // *Canonical serialisation*), so neither is omitted at zero.
        out.number("blend_in_duration", track.blend_in_duration);
        out.number("blend_out_duration", track.blend_out_duration);
        out.put(
            "keyframes",
            Json::Array(
                track
                    .keyframes
                    .iter()
                    .enumerate()
                    .map(|(at, keyframe)| {
                        let mut held = Object::new();
                        held.number("time", keyframe.time);
                        held.put(
                            "value",
                            Json::Array(
                                keyframe
                                    .value
                                    .iter()
                                    .map(|coordinate| number(*coordinate))
                                    .collect(),
                            ),
                        );
                        let step = at.to_string();
                        // The mode of the segment this keyframe opens. Linear
                        // is the absent form and the last keyframe opens no
                        // segment, so neither stores anything.
                        if let Some(mode) = interpolation(&keyframe.interpolation) {
                            held.text("interpolation", mode);
                        }
                        if let Some(controls) = &keyframe.control_points {
                            held.put(
                                "control_points",
                                Json::Array(
                                    controls
                                        .iter()
                                        .enumerate()
                                        .map(|(which, control)| {
                                            let mut point = Object::new();
                                            point.number("time", control.time);
                                            point.put(
                                                "value",
                                                Json::Array(
                                                    control
                                                        .value
                                                        .iter()
                                                        .map(|coordinate| number(*coordinate))
                                                        .collect(),
                                                ),
                                            );
                                            let slot = which.to_string();
                                            self.preserve(
                                                &mut point,
                                                track.id,
                                                &[
                                                    "keyframes",
                                                    step.as_str(),
                                                    "control_points",
                                                    slot.as_str(),
                                                ],
                                            );
                                            point.into_json()
                                        })
                                        .collect(),
                                ),
                            );
                        }
                        self.preserve(&mut held, track.id, &["keyframes", step.as_str()]);
                        held.into_json()
                    })
                    .collect(),
            ),
        );
        self.preserve(&mut out, track.id, &[]);
        out.into_json()
    }

    // ------------------------------------------------ channel mappings

    fn mapping(&self, mapping: &ChannelMapping) -> Json {
        let mut out = Object::new();
        out.integer("id", mapping.id.0);
        // A channel is named, not identified: it is supplied by a source the
        // puppet has never met ([I3](../../../docs/invariants.md)).
        // One entry per axis, in axis order: positional like a keypoint's
        // coordinates and like a physics node's `output_source`, never sorted.
        out.put(
            "channel",
            Json::Array(
                mapping
                    .channel
                    .iter()
                    .map(|name| Json::String(name.clone()))
                    .collect(),
            ),
        );
        out.integer("parameter", mapping.parameter.0);
        // The document gives `source` no default, so it is written whether or
        // not it is empty — which it is in almost every puppet.
        out.text("source", &mapping.source);
        out.put(
            "response_curve",
            Json::Array(
                mapping
                    .response_curve
                    .iter()
                    .enumerate()
                    .map(|(at, held)| {
                        let mut curve = Object::new();
                        curve.put("points", pairs(&held.points));
                        let step = at.to_string();
                        self.preserve(&mut curve, mapping.id, &["response_curve", step.as_str()]);
                        curve.into_json()
                    })
                    .collect(),
            ),
        );
        self.preserve(&mut out, mapping.id, &[]);
        out.into_json()
    }

    // --------------------------------------------------------- textures

    fn texture(&self, texture: &TextureRecord) -> Json {
        let mut out = Object::new();
        out.integer("id", texture.id.0);
        out.text("name", &texture.name);
        out.put(
            "authored_size",
            Json::Array(
                texture
                    .authored_size
                    .iter()
                    .map(|pixels| Json::Number(pixels.to_string()))
                    .collect(),
            ),
        );
        out.put(
            "crop",
            Json::Array(
                texture
                    .crop
                    .iter()
                    .map(|pixels| Json::Number(pixels.to_string()))
                    .collect(),
            ),
        );
        self.preserve(&mut out, texture.id, &[]);
        out.into_json()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puppet::{
        Axis, AxisPolarity, BindingKind, Cage, ChainDeformer, Joint, Keypoint, OpaqueBinding,
        OpaqueNode,
    };

    fn transform() -> Transform {
        Transform {
            translation: [0.0, 0.0],
            rotation: 0.0,
            scale: [1.0, 1.0],
        }
    }

    fn node(id: u64, parent: u64) -> Node {
        Node {
            id: Id(id),
            parent: Id(parent),
            name: format!("n{id}"),
            transform: transform(),
            body: NodeBody::Cage(Cage {
                rows: 2,
                columns: 2,
                extent: [64.0, 64.0],
            }),
            extensions: Extensions::default(),
        }
    }

    fn subject() -> Puppet {
        Puppet {
            id: Id(1),
            name: String::from("subject"),
            high_water_mark: 100,
            root: Id(10),
            gravity: 1.0,
            composition_mode: CompositionMode::Sum,
            declared_version: None,
            nodes: vec![node(10, 0), node(11, 10), node(12, 11), node(13, 10)],
            parameters: Vec::new(),
            bindings: Vec::new(),
            animations: Vec::new(),
            channel_mappings: Vec::new(),
            textures: Vec::new(),
            extensions: Extensions::default(),
            preserved: Preserved::default(),
        }
    }

    fn ids(puppet: &Puppet) -> Vec<u64> {
        puppet.nodes.iter().map(|node| node.id.0).collect()
    }

    /// A directory outside the repository, removed however the test leaves.
    fn scratch(label: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "rigel2d-save-counters-{}-{}-{label}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch directory");
        dir
    }

    /// **`CNT-7`, hand-derived: *bytes written per save*.**
    ///
    /// `docs/runtime.md`'s definition is what a save puts on disk, so the
    /// figure is derivable without running the writer: it is the **size of the
    /// file afterwards**. Asserted as an equality, which it can be — unlike
    /// *bytes read*, nothing here is anybody else's read pattern.
    ///
    /// **The route this closes** is a counter taken from a buffer length
    /// somewhere upstream of the write: it agrees with the file for as long as
    /// the two are the same bytes, and stops agreeing the first time a save
    /// writes anything the buffer does not hold — which is exactly what the
    /// version-upgrade backup is.
    #[test]
    fn bytes_written_is_what_the_save_left_on_disk() {
        let dir = scratch("plain");
        let path = dir.join("subject.rigel2d");
        let outcome = save(&subject(), &path).expect("the subject saves");
        let on_disk = fs::metadata(&path).expect("the file is there").len();
        assert_eq!(
            outcome.counters.bytes_written, on_disk,
            "the figure is not the size of the file the save produced"
        );
        assert!(
            outcome.backup.is_none(),
            "this save is not an upgrade, so nothing else was written"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// **The backup is in the figure**, which is the clause of the definition
    /// an ordinary save never reaches.
    ///
    /// A save that upgrades a file's minor version writes the previous bytes
    /// to a sibling first (`VER-4`), and those bytes are bytes the save wrote.
    /// A counter taken from the archive buffer agrees with the file on every
    /// other save and understates this one by the whole of the old file.
    ///
    /// **The previous file is built here rather than taken from the corpus**,
    /// because the corpus carries nothing below the current minor — every
    /// fixture declares the current version unless its name says otherwise,
    /// and the ones that say otherwise are all *later*.
    #[test]
    fn an_upgrade_counts_the_backup_it_wrote() {
        let dir = scratch("upgrade");
        let path = dir.join("subject.rigel2d");
        let subject = subject();
        let behind = FormatVersion {
            major: FormatVersion::CURRENT.major,
            minor: FormatVersion::CURRENT.minor - 1,
        };
        let previous = archive(&canonicalise(&subject), behind).expect("the older archive");
        fs::write(&path, &previous).expect("the previous file is written");

        let outcome = save(&subject, &path).expect("the subject saves over it");
        let backup = outcome.backup.clone().expect("an upgrade writes a backup");
        let written = fs::metadata(&path).expect("the file is there").len();
        let kept = fs::metadata(&backup).expect("the backup is there").len();
        assert_eq!(
            outcome.counters.bytes_written,
            written + kept,
            "the figure leaves out the backup the save wrote"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    /// A node of a kind this build cannot read is written back **where it
    /// was** among its siblings.
    ///
    /// Sibling order is draw order, and `EXT-7` asks that unrecognised
    /// material change none of it. A writer that emitted a parent's typed
    /// children and then appended its opaque ones is right only where every
    /// opaque entry was already last — which is the arrangement every fixture
    /// happened to carry, so nothing stood guard over the others. Here the
    /// unfamiliar entries sit first, between and last under one parent, and a
    /// second unfamiliar pair sits adjacent so their own relative order is
    /// pinned too.
    #[test]
    fn an_unreadable_node_is_written_back_between_the_siblings_it_arrived_between() {
        let mut subject = subject();
        // 10 is the root; 11 and 13 are its typed children, 12 is 11's.
        let opaque = |id: u64, parent: u64, before: usize| OpaqueNode {
            id: Id(id),
            parent: Id(parent),
            kind: String::from("warp_deformer"),
            typed_siblings_before: before,
            source: format!(r#"{{"id":{id},"kind":"warp_deformer","parent":{parent}}}"#)
                .into_bytes(),
        };
        subject.preserved.opaque_nodes = vec![
            opaque(20, 10, 0), // before 11
            opaque(21, 10, 1), // between 11 and 13
            opaque(22, 10, 1), // and immediately after 21, not before it
            opaque(23, 10, 2), // after 13
        ];

        let written = canonicalise(&subject);
        let text = String::from_utf8(Writer { puppet: &written }.document().to_canonical_bytes())
            .expect("UTF-8");
        let at = |id: u64| {
            text.find(&format!(r#""id":{id},"#))
                .unwrap_or_else(|| panic!("node {id} is not written: {text}"))
        };
        // 12 hangs beneath 11, so preorder puts it between 11 and the rest.
        let places: Vec<usize> = [20, 11, 12, 21, 22, 13, 23].into_iter().map(at).collect();
        assert!(
            places.windows(2).all(|pair| pair[0] < pair[1]),
            "the written tree is not in the stored order: {places:?}"
        );
    }

    /// A binding of a kind this build cannot read is written back **among** the
    /// ones it can, in the collection's canonical order.
    ///
    /// The two arrive in separate collections — an unfamiliar kind is opaque
    /// material rather than a binding — so a writer that simply appended the
    /// opaque ones would move every one whose identifier is not the highest,
    /// and `UNK-3`'s byte-identical round trip would fail on exactly the
    /// fixtures it exists for.
    #[test]
    fn an_unreadable_binding_is_written_back_in_identifier_order() {
        let mut subject = subject();
        for id in [20u64, 40] {
            subject.bindings.push(Binding {
                id: Id(id),
                kind: BindingKind::Transform,
                parameter: Id(99),
                target: Id(10),
                values: BindingValues::Transform(Vec::new()),
                stale: false,
                grid: None,
            });
        }
        // Deliberately out of order, and deliberately not both at the end: the
        // merge is what this is about.
        for id in [50u64, 30] {
            subject.preserved.opaque_bindings.push(OpaqueBinding {
                id: Id(id),
                kind: String::from("warp"),
                source: format!(r#"{{"id":{id},"kind":"warp","values":[]}}"#).into_bytes(),
            });
        }

        let written = canonicalise(&subject);
        let text = String::from_utf8(Writer { puppet: &written }.document().to_canonical_bytes())
            .expect("UTF-8");
        // Read off the written text rather than the tree: an opaque entry is
        // raw bytes by construction and has no members to look at, which is the
        // whole reason the merge has to happen before serialisation.
        let at = |id: u64| {
            text.find(&format!(r#""id":{id},"#))
                .unwrap_or_else(|| panic!("binding {id} is not written: {text}"))
        };
        let places: Vec<usize> = [20, 30, 40, 50].into_iter().map(at).collect();
        assert!(
            places.windows(2).all(|pair| pair[0] < pair[1]),
            "the written bindings are not in ascending identifier order: {places:?}"
        );
    }

    /// The number format is the corpus's.
    ///
    /// `rigel-fixtures` writes every fixture through `serde_json`, and
    /// `CANON-1`'s sharper form asserts that a save of an unmodified puppet
    /// reproduces the file it came from — which it cannot if the two spell a
    /// number differently. The two are different implementations of *the
    /// shortest decimal that reads back as the same double*, so this holds them
    /// against each other rather than trusting that they agree.
    ///
    /// **Where they do not agree**, and the reason the sweep below is bounded:
    /// where two shortest decimals are equidistant from the value, the two pick
    /// different last digits — `-1149636667324797.3` here against
    /// `-1149636667324797.2` there, both of which read back as the same double.
    /// Over two million doubles drawn uniformly from `-10_000..10_000`, which is
    /// every magnitude a puppet's coordinates, gains and times occupy, they
    /// never disagree; the ties are at magnitudes past `2^53` and at the edges
    /// of the exponent. `docs/wip/s2-format.md` reports it: `docs/format.md`
    /// asks for *a fixed number format* and names none.
    #[test]
    fn a_number_is_spelled_the_way_the_corpus_spells_it() {
        for held in [
            0.0f64,
            -0.0,
            1.0,
            -1.0,
            1.6,
            0.25,
            -0.08,
            0.5,
            0.7,
            0.1,
            120.0,
            0.8,
            1.4,
            0.35,
            0.6,
            0.75,
            60.0,
            0.4,
            2.0,
            0.3,
            0.55,
            64.0,
            -64.0,
            128.0,
            -8.0,
            -40.0,
            18.0,
            -36.0,
            24.0,
            12.0,
            -6.0,
            -0.12,
            13.5,
            -4.25,
            3.5e38,
            1e-7,
            1e16,
            1.0 / 3.0,
            0.1 + 0.2,
            1e100,
            -1e-100,
        ] {
            agree(held);
        }

        // A sample across the magnitudes a puppet actually carries, because the
        // corpus's own values exercise none of the places the two formatters
        // could differ — the exponential form, a long mantissa, a negative
        // exponent.
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..50_000 {
            agree((next() as f64 / u64::MAX as f64) * 20_000.0 - 10_000.0);
        }
    }

    /// And whatever the value, what is written reads back as itself. Holds for
    /// the magnitudes the test above excludes as well.
    #[test]
    fn a_number_always_reads_back_as_itself() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        for _ in 0..50_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let held = f64::from_bits(seed);
            if !held.is_finite() {
                continue;
            }
            let Json::Number(text) = number(held) else {
                panic!("a number is not a number");
            };
            assert_eq!(text.parse::<f64>().expect("it reads back"), held);
            assert!(
                crate::json::parse(text.as_bytes()).is_ok(),
                "{text} is not JSON"
            );
        }
    }

    fn agree(held: f64) {
        let ours = match number(held) {
            Json::Number(text) => text,
            other => panic!("a number is not {other:?}"),
        };
        assert_eq!(
            ours,
            serde_json::to_string(&held).expect("a finite number serialises"),
            "{held:?} is spelled differently from the way the corpus spells it"
        );
        assert_eq!(
            ours.parse::<f64>().expect("it reads back"),
            held,
            "and it reads back as itself"
        );
    }

    /// Preorder, siblings in the order the array carried them. `ID-3` rests on
    /// this: reversing the array reverses sibling order and nothing else.
    #[test]
    fn nodes_come_out_in_depth_first_preorder() {
        let ordered = canonicalise(&subject());
        assert_eq!(ids(&ordered), vec![10, 11, 12, 13]);

        let mut reversed = subject();
        reversed.nodes.reverse();
        let ordered = canonicalise(&reversed);
        assert_eq!(
            ids(&ordered),
            vec![10, 13, 11, 12],
            "the children of each parent come back in the order they were put in"
        );
    }

    /// A tree that is not one still comes out as some order: canonicalisation
    /// runs **before** the validator, so a cycle has to be written for the
    /// validator to be able to name it.
    #[test]
    fn a_cycle_is_ordered_rather_than_walked_for_ever() {
        let mut cyclic = subject();
        cyclic.nodes[0].parent = Id(12);
        let ordered = canonicalise(&cyclic);
        let mut found = ids(&ordered);
        found.sort_unstable();
        assert_eq!(found, vec![10, 11, 12, 13], "every node is still written");

        let mut itself = subject();
        itself.nodes[1].parent = Id(11);
        let ordered = canonicalise(&itself);
        assert_eq!(ordered.nodes.len(), 4);
    }

    /// Keypoints come out in position order and each binding's values come with
    /// them, which is the half of `ID-3` the writer owns.
    #[test]
    fn keypoints_sort_and_take_their_binding_values_with_them() {
        let mut puppet = subject();
        puppet.parameters.push(Parameter {
            order: None,
            mappable: true,
            id: Id(20),
            name: String::from("p"),
            axes: vec![Axis {
                range: [-1.0, 1.0],
                polarity: AxisPolarity::Bilateral,
            }],
            keypoints: vec![
                Keypoint {
                    id: Id(23),
                    position: vec![1.0],
                    neutral: false,
                },
                Keypoint {
                    id: Id(22),
                    position: vec![0.0],
                    neutral: true,
                },
                Keypoint {
                    id: Id(21),
                    position: vec![-1.0],
                    neutral: false,
                },
            ],
        });
        let mark = |x: f64| Transform {
            translation: [x, 0.0],
            rotation: 0.0,
            scale: [1.0, 1.0],
        };
        puppet.bindings.push(Binding {
            id: Id(30),
            kind: BindingKind::Transform,
            parameter: Id(20),
            target: Id(11),
            values: BindingValues::Transform(vec![mark(1.0), mark(0.0), mark(-1.0)]),
            stale: false,
            grid: None,
        });

        let ordered = canonicalise(&puppet);
        assert_eq!(
            ordered.parameters[0]
                .keypoints
                .iter()
                .map(|keypoint| keypoint.id.0)
                .collect::<Vec<_>>(),
            vec![21, 22, 23]
        );
        match &ordered.bindings[0].values {
            BindingValues::Transform(values) => assert_eq!(
                values
                    .iter()
                    .map(|held| held.translation[0])
                    .collect::<Vec<_>>(),
                vec![-1.0, 0.0, 1.0],
                "the value against each keypoint moved with it"
            ),
            other => panic!("the wrong shape: {other:?}"),
        }
    }

    /// The backup is named for the version it **holds**, not the one written.
    #[test]
    fn the_backup_is_named_for_the_version_it_holds() {
        assert_eq!(
            backup_path(
                Path::new("/rigs/hero.rigel2d"),
                FormatVersion { major: 1, minor: 0 }
            ),
            PathBuf::from("/rigs/hero.rigel2d.bak-1.0")
        );
    }

    /// The manifest is the format name and two numbers, and nothing a reader
    /// must interpret.
    #[test]
    fn the_manifest_carries_the_name_and_the_version() {
        // The *shape* is the literal and the numbers are derived. Spelling the
        // numbers out too made this the one unit test a version bump breaks,
        // which teaches whoever bumps it that the assertion is about the
        // version rather than about the encoding — it is not.
        assert_eq!(
            manifest(FormatVersion::CURRENT),
            format!(
                r#"{{"format":"rigel2d-puppet","version":{{"major":{},"minor":{}}}}}"#,
                FormatVersion::CURRENT.major,
                FormatVersion::CURRENT.minor
            )
            .into_bytes()
        );
    }

    /// **A chain deformer's `joints` are written as authored and never
    /// sorted** — the one collection carrying identifiers that the canonical
    /// order leaves alone (`CHN-1`, `docs/format.md`).
    ///
    /// The order *is* the polyline, so a sort by identifier would rewire the
    /// chain into a different shape with every value in the file unchanged,
    /// which is a corruption no value comparison finds. The subject's joints
    /// are therefore in an order that is **not** their identifier order, and
    /// the written bytes are asserted to carry that order back: a writer that
    /// sorted them would produce the ascending one.
    #[test]
    fn a_chains_joints_are_written_as_authored_and_never_sorted() {
        let mut subject = subject();
        let authored = vec![
            Joint {
                id: Id(81),
                position: [0.0, 0.0],
            },
            Joint {
                id: Id(83),
                position: [0.0, 6.0],
            },
            Joint {
                id: Id(82),
                position: [0.0, 12.0],
            },
        ];
        let ascending: Vec<u64> = {
            let mut out: Vec<u64> = authored.iter().map(|joint| joint.id.0).collect();
            out.sort_unstable();
            out
        };
        assert_ne!(
            ascending,
            authored.iter().map(|joint| joint.id.0).collect::<Vec<_>>(),
            "the premise: authored order differs from identifier order, or a \
             writer that sorted would be indistinguishable from one that did not"
        );
        subject.nodes[1].body = NodeBody::ChainDeformer(ChainDeformer {
            joints: authored.clone(),
        });

        let canonical = canonicalise(&subject);
        let text = String::from_utf8(
            Writer { puppet: &canonical }
                .document()
                .to_canonical_bytes(),
        )
        .expect("UTF-8");
        let at = |id: u64| {
            text.find(&format!(r#"{{"id":{id},"position""#))
                .expect("every joint is written")
        };
        assert!(at(81) < at(83), "the authored order survives the writer");
        assert!(at(83) < at(82), "and the out-of-order pair with it");
    }

    /// **A joint binding's `angle` is always written and its `length` only
    /// when it is driven** (`JNT-3`, `docs/format.md`, *A binding*).
    ///
    /// *Drivable* has exactly one stored form, and that form is the presence
    /// of the member. A writer putting a scale of `1` where the author drives
    /// no length invents the second spelling; one dropping an angle of `0`
    /// drops the contribution that changes nothing, which an angle composing
    /// by addition is entitled to carry.
    #[test]
    fn a_joint_binding_writes_its_angle_always_and_its_length_only_when_driven() {
        let mut subject = subject();
        subject.bindings.push(Binding {
            id: Id(31),
            kind: crate::puppet::BindingKind::Joint,
            parameter: Id(20),
            target: Id(81),
            values: BindingValues::Joint(vec![
                crate::puppet::JointDrive {
                    angle: 0.0,
                    length: None,
                },
                crate::puppet::JointDrive {
                    angle: 0.5,
                    length: Some(1.0),
                },
            ]),
            stale: false,
            grid: None,
        });
        let canonical = canonicalise(&subject);
        let text = String::from_utf8(
            Writer { puppet: &canonical }
                .document()
                .to_canonical_bytes(),
        )
        .expect("UTF-8");
        assert!(
            text.contains(r#""values":[{"angle":0.0},{"angle":0.5,"length":1.0}]"#),
            "the angle is written at both keypoints and the length at one: {text}"
        );
    }

    /// An animation's triggers are put in event-name order **by the writer**,
    /// and the preserved material sitting on one goes with it.
    ///
    /// `docs/format.md`, *A trigger*: canonically ordered by event name. The
    /// decoder reads them in file order like every other collection, so a
    /// `Puppet` built in memory — Studio's first *add a trigger* — reaches here
    /// in whatever order it was built in, and this is the only thing standing
    /// between that and one puppet having two spellings.
    ///
    /// A trigger has no identifier, deliberately, so its preserved path names a
    /// **position**; sorting without moving that material would put a
    /// stranger's unknown member on a different trigger.
    #[test]
    fn an_animations_triggers_are_sorted_by_event_name_with_what_sits_on_them() {
        use crate::puppet::{PreservedMembers, Trigger};

        let mut puppet = subject();
        puppet.animations.push(crate::puppet::Animation {
            id: Id(40),
            name: String::from("idle"),
            end_behaviour: crate::puppet::EndBehaviour::Hold,
            triggers: vec![
                Trigger {
                    event: String::from("source_lost"),
                },
                Trigger {
                    event: String::from("plugin_ribbon_snapped"),
                },
                Trigger {
                    event: String::from("on_load"),
                },
            ],
            tracks: Vec::new(),
        });
        // A later version's unknown member, on the trigger at position 1.
        puppet.preserved.members.push(PreservedMembers {
            owner: Id(40),
            path: vec![String::from("triggers"), String::from("1")],
            members: vec![(String::from("fade"), b"0.25".to_vec())],
        });

        let canonical = canonicalise(&puppet);
        let events: Vec<&str> = canonical.animations[0]
            .triggers
            .iter()
            .map(|trigger| trigger.event.as_str())
            .collect();
        assert_eq!(
            events,
            ["on_load", "plugin_ribbon_snapped", "source_lost"],
            "the writer did not establish the canonical order"
        );
        assert_eq!(
            canonical.preserved.members[0].path,
            ["triggers", "1"],
            "the preserved member did not follow plugin_ribbon_snapped to its new seat"
        );

        // And the bytes say it too, with the member back on its own trigger.
        // The writer runs behind `canonicalise`, never instead of it — the one
        // save entry point above calls the two in that order.
        let text = String::from_utf8(
            Writer { puppet: &canonical }
                .document()
                .to_canonical_bytes(),
        )
        .expect("UTF-8");
        let at = |event: &str| text.find(event).expect("every event is written");
        assert!(at("on_load") < at("plugin_ribbon_snapped"));
        assert!(at("plugin_ribbon_snapped") < at("source_lost"));
        assert!(
            text.contains(r#"{"event":"plugin_ribbon_snapped","fade":0.25}"#),
            "the unknown member sits on the wrong trigger: {text}"
        );
    }

    /// The absent forms the new fields take, and the one that is always
    /// written.
    ///
    /// Linear is the absent interpolation, `mappable` is absent when true, an
    /// absent `order` is legal, and an empty `triggers` is not written — while
    /// `end_behaviour` is written whatever it holds, because `docs/format.md`
    /// states no default for it.
    #[test]
    fn the_new_fields_are_absent_in_their_default_form_except_the_ending() {
        let text = |puppet: &Puppet| {
            String::from_utf8(Writer { puppet }.document().to_canonical_bytes()).expect("UTF-8")
        };

        // `subject()` carries no parameters and no animations, so the fields
        // need something to sit on before their absence says anything.
        let mut animated = subject();
        animated.parameters.push(Parameter {
            order: None,
            mappable: true,
            id: Id(20),
            name: String::from("head_turn"),
            axes: vec![Axis {
                range: [-1.0, 1.0],
                polarity: AxisPolarity::Bilateral,
            }],
            keypoints: vec![Keypoint {
                id: Id(21),
                position: vec![0.0],
                neutral: true,
            }],
        });
        animated.animations.push(crate::puppet::Animation {
            id: Id(40),
            name: String::from("idle"),
            end_behaviour: crate::puppet::EndBehaviour::Loop,
            triggers: Vec::new(),
            tracks: vec![Track {
                id: Id(41),
                parameter: Id(20),
                blend_in_duration: 0.0,
                blend_out_duration: 0.0,
                keyframes: vec![
                    crate::puppet::Keyframe {
                        interpolation: crate::puppet::Interpolation::Linear,
                        control_points: None,
                        time: 0.0,
                        value: vec![0.0],
                    },
                    crate::puppet::Keyframe {
                        interpolation: crate::puppet::Interpolation::Linear,
                        control_points: None,
                        time: 1.0,
                        value: vec![1.0],
                    },
                ],
            }],
        });

        let plain = text(&animated);
        for absent in [
            "interpolation",
            "control_points",
            "triggers",
            "mappable",
            "order",
        ] {
            assert!(!plain.contains(absent), "{absent} was written: {plain}");
        }
        assert!(
            plain.contains(r#""end_behaviour":"loop""#),
            "a field with no stated default is always written: {plain}"
        );

        // And each one appears the moment it holds anything else.
        let mut set = animated.clone();
        set.parameters[0].order = Some(-3);
        set.parameters[0].mappable = false;
        set.animations[0].end_behaviour = crate::puppet::EndBehaviour::Release;
        set.animations[0].triggers = vec![crate::puppet::Trigger {
            event: String::from("source_lost"),
        }];
        set.animations[0].tracks[0].keyframes[0].interpolation =
            crate::puppet::Interpolation::Stepped;
        let written = text(&set);
        for present in [
            r#""order":-3"#,
            r#""mappable":false"#,
            r#""end_behaviour":"release""#,
            r#""event":"source_lost""#,
            r#""interpolation":"stepped""#,
        ] {
            assert!(written.contains(present), "{present} is missing: {written}");
        }
    }

    /// Empty is absent, because the corpus's smallest valid puppet writes no
    /// `parameters`, `bindings`, `animations` or `channel_mappings` key at all
    /// and a save of it has to reproduce the file it came from.
    #[test]
    fn an_empty_collection_is_not_written() {
        let document = Writer { puppet: &subject() }
            .document()
            .to_canonical_bytes();
        let text = String::from_utf8(document).expect("UTF-8");
        for absent in [
            "parameters",
            "bindings",
            "animations",
            "channel_mappings",
            "textures",
            "gravity",
        ] {
            assert!(!text.contains(absent), "{absent} was written: {text}");
        }
        assert!(text.contains("composition_mode"), "{text}");
    }
}
