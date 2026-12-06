//! The parse: `puppet.json` into a [`Puppet`], preserving what it cannot read.
//!
//! # Two failures, deliberately kept apart
//!
//! A **shape** this build cannot read at all — `nodes` that is not an array, an
//! `id` that is not a number — is [`Rejection::Malformed`]. There is no rule to
//! name and often no identifier to blame, because the entity never came into
//! existence.
//!
//! A **rule** the file breaks is a [`Violation`]. Three families of them are
//! reachable only from here, because they are facts about the source text that a
//! [`Puppet`] cannot hold:
//!
//! | Rule | Why it cannot wait for the validator |
//! |---|---|
//! | [`Rule::UnmarkedData`] | A key outside `x` that the core format does not define. Once parsed, the key is either in a typed field or gone |
//! | [`Rule::EnumeratedValueKnown`] | Gated on the **declared version**, and a `Puppet` carries no version — deliberately, because a save decides whether it is upgrading by reading the file it replaces |
//! | [`Rule::AxisPolarityDeclared`], [`Rule::ExtensionDeclaresVersion`], [`Rule::ExtensionDeclaresName`] | Each is about a member that is **absent**, and an absence has no typed inhabitant to be found later (`VAL-21`) |
//!
//! Everything else — acyclicity, uniqueness, containment, ranges, finiteness —
//! is [`crate::validate`]'s, over the puppet this module produces.
//!
//! # What *licensed* means
//!
//! A file declaring a **later minor version** licenses material this build has
//! no code for: unmarked members, node and binding kinds it does not know, and
//! unfamiliar values in enumerated fields it does. The same material at this
//! version or an earlier one is a defect, because a writer at this version had
//! the whole list and used something else (`docs/format.md` — *An unfamiliar
//! value in a field this build knows*, `EXT-8`).

use std::collections::{BTreeMap, BTreeSet};

use crate::json::Json;
use crate::limits::LimitKind;
use crate::load::{ExtensionNotice, Rejection};
use crate::puppet::{
    Animation, Axis, AxisPolarity, Binding, BindingKind, BindingValues, BlendMode, Cage,
    ChainDeformer, ChannelMapping, Composite, CompositionMode, ControlPoint, DEFAULT_OPACITY,
    EndBehaviour, ExtensionEntry, Extensions, Id, Interpolation, Joint, JointDrive, Keyframe,
    Keypoint, Mask, Mesh, Node, NodeBody, OpaqueBinding, OpaqueNode, OutputSource, Parameter, Part,
    Preserved, PreservedMembers, Provenance, Puppet, ResponseCurve, TextureFlip, TextureRecord,
    Track, Transform, Trigger,
};
use crate::validate::{Rule, Violation};

/// The most violations one rejection carries.
///
/// `VAL-12` asks for bounded output, and a list that grows with the file is a
/// second denial-of-service route through the error path. A file breaking more
/// rules than this is refused on the first of them that fit.
const MAX_VIOLATIONS: usize = 64;

/// What the parse produced.
pub(crate) struct Decoded {
    pub puppet: Puppet,
    /// The rules broken that only the source text could show.
    pub violations: Vec<Violation>,
    /// Bindings carrying the stale mark, for the load report.
    pub stale_bindings: Vec<Id>,
    /// Every extension namespace in the file, in namespace order. This build
    /// implements none, so every one of them is unrecognised.
    pub unrecognised_extensions: Vec<ExtensionNotice>,
    /// The **entity** share of this load's step count: one per node, texture,
    /// parameter, binding, animation, track and mask constructed.
    ///
    /// The archive entries read and the payloads decoded are
    /// [`crate::load::read_file`]'s, because they happen outside the decoder.
    /// `docs/runtime.md`'s definition table owns the list and this is one of
    /// the two halves that add up to it.
    pub entity_steps: u64,
}

/// One kind of entity a decode constructs, as `docs/runtime.md`'s definition
/// of a **puppet load step** enumerates them.
///
/// Here so that each call site says which entity it constructed, and so the
/// definition's list can be read against the call sites by looking for this
/// name. **The list is exhaustive**: an entity kind the format gains later is a
/// variant here and a line in that table, or the step count silently stops
/// describing the load.
#[derive(Clone, Copy, Debug)]
enum Entity {
    Node,
    Texture,
    Parameter,
    Binding,
    Animation,
    Track,
    Mask,
}

/// Parses the structure entry into a puppet.
///
/// `declared` is the version `rigel2d.json` carried. A minor later than this
/// build's **licenses** material it has no code for, and is kept on the puppet
/// so the writer declares it again rather than demoting the file to this
/// version and invalidating what that declaration licensed.
pub(crate) fn decode(
    document: &Json,
    declared: crate::version::FormatVersion,
) -> Result<Decoded, Rejection> {
    let licensed = declared.minor > crate::version::FormatVersion::CURRENT.minor;
    let mut decoder = Decoder {
        licensed,
        violations: Vec::new(),
        keyframes_seen: 0,
        cage_points_seen: 0,
        masks_seen: 0,
        entity_steps: 0,
        preserved: Preserved::default(),
        stale_bindings: Vec::new(),
        notices: Vec::new(),
    };
    let puppet = decoder.puppet(document)?;
    decoder
        .preserved
        .members
        .sort_by(|a, b| a.owner.cmp(&b.owner).then_with(|| a.path.cmp(&b.path)));
    let mut puppet = puppet;
    puppet.preserved = std::mem::take(&mut decoder.preserved);
    puppet.declared_version = licensed.then_some(declared);
    decoder
        .notices
        .sort_by(|a, b| a.namespace.cmp(&b.namespace));
    decoder.notices.dedup_by(|a, b| a.namespace == b.namespace);
    Ok(Decoded {
        puppet,
        violations: decoder.violations,
        stale_bindings: decoder.stale_bindings,
        unrecognised_extensions: decoder.notices,
        entity_steps: decoder.entity_steps,
    })
}

/// A member path inside one entity's object, for [`Preserved`].
type Path = Vec<String>;

fn at(path: &[&str]) -> Path {
    path.iter().map(|step| (*step).to_owned()).collect()
}

struct Decoder {
    licensed: bool,
    violations: Vec<Violation>,
    /// Keyframes met so far, across every animation and every track.
    ///
    /// [`LimitKind::TotalKeyframeCount`] bounds the **whole puppet**, and
    /// *before allocating* means the count has to run across the decode path:
    /// a check over a finished collection has already paid for it.
    keyframes_seen: u64,
    /// Grid points met so far, across every cage in the puppet.
    ///
    /// [`LimitKind::TotalCageGridPointCount`] bounds the **whole puppet**, and
    /// it is a running total for the same reason [`Self::keyframes_seen`] is:
    /// a check over a finished collection has already been paid for. It bounds
    /// a quantity nothing in the file states — a cage's grid points are derived
    /// from its `rows` and `columns`, so the cheapest file that reaches the
    /// figure is a few kilobytes.
    cage_points_seen: u64,
    /// Mask entries met so far, across every node in the puppet.
    ///
    /// [`LimitKind::TotalMaskCount`] bounds the **whole puppet**, and it is a
    /// running total for the reason [`Self::cage_points_seen`] is: a check over
    /// a finished collection has already been paid for.
    masks_seen: u64,
    /// Entities constructed so far, for [`Decoded::entity_steps`].
    entity_steps: u64,
    preserved: Preserved,
    stale_bindings: Vec<Id>,
    notices: Vec<ExtensionNotice>,
}

// ------------------------------------------------------------ the key sets
//
// These are what [`Rule::UnmarkedData`] is judged against, and so they are also
// what the committed JSON Schema must list — `crates/rigel-format/schema/`.
// They are `pub(crate)` rather than private for exactly that: a unit test in
// `crate::validate` holds the schema's member lists against them, so a member
// added to one and not the other fails a test rather than waiting to be found
// by whoever runs the schema next. Nothing outside this crate reads them.

/// The members the core format defines on the puppet object.
pub(crate) const PUPPET_KEYS: &[&str] = &[
    "id",
    "name",
    "high_water_mark",
    "root",
    "gravity",
    "composition_mode",
    "nodes",
    "parameters",
    "bindings",
    "animations",
    "channel_mappings",
    "textures",
];
/// What every node carries, whatever its kind.
pub(crate) const NODE_KEYS: &[&str] = &["id", "parent", "name", "transform", "kind"];
pub(crate) const PART_KEYS: &[&str] = &[
    "mesh",
    "texture",
    "texture_flip",
    "provenance",
    "opacity",
    "blend_mode",
    "masks",
    "mask",
];
/// What a **composite** carries: the three drawing members and nothing else.
///
/// `mask` is here for the same reason it is on a part — the reader accepts the
/// spelling a 3.1 file used, and the writer emits only `masks`. A 3.1 composite
/// could not be masked at all, so this is the reader being wider than any file
/// that version could hold, which is the asymmetry `docs/format.md` licenses
/// rather than a second stored form.
pub(crate) const COMPOSITE_KEYS: &[&str] = &["opacity", "blend_mode", "masks", "mask"];
/// What one entry of a node's `masks` carries. `invert` is the conditional one:
/// absent is **not inverted**, which is that state's one stored form (`MASK-2`).
pub(crate) const MASK_KEYS: &[&str] = &["source", "invert"];
pub(crate) const CAGE_KEYS: &[&str] = &["rows", "columns", "extent"];
pub(crate) const PHYSICS_KEYS: &[&str] = &[
    "length",
    "gravity",
    "frequency",
    "angle_damping",
    "length_damping",
    "output",
    "output_source",
    "output_scale",
];
pub(crate) const TRANSFORM_KEYS: &[&str] = &["translation", "rotation", "scale"];
pub(crate) const MESH_KEYS: &[&str] = &["vertices", "uvs", "triangles"];
pub(crate) const FLIP_KEYS: &[&str] = &["left_right", "top_bottom"];
pub(crate) const PROVENANCE_KEYS: &[&str] = &["source_id", "content_hash"];
/// A chain deformer is a node, so its identifier is the node's and is in
/// [`NODE_KEYS`]. `joints` is the whole of what the kind adds.
pub(crate) const CHAIN_KEYS: &[&str] = &["joints"];
pub(crate) const JOINT_KEYS: &[&str] = &["id", "position"];
pub(crate) const PARAMETER_KEYS: &[&str] =
    &["id", "name", "axes", "keypoints", "order", "mappable"];
pub(crate) const AXIS_KEYS: &[&str] = &["range", "polarity"];
pub(crate) const KEYPOINT_KEYS: &[&str] = &["id", "position", "neutral"];
pub(crate) const BINDING_KEYS: &[&str] = &[
    "id",
    "kind",
    "parameter",
    "target",
    "values",
    "stale",
    "grid",
];
/// What one entry of a `joint` binding's `values` carries. `length` is the
/// conditional one: absent is **not driven**, which is the state's one stored
/// form (`JNT-3`).
pub(crate) const JOINT_DRIVE_KEYS: &[&str] = &["angle", "length"];
pub(crate) const ANIMATION_KEYS: &[&str] = &["id", "name", "tracks", "end_behaviour", "triggers"];
/// A trigger carries **one thing**: the name of the scene event it waits for.
/// Anything beside it is unmarked data, which is what keeps a trigger from
/// growing a condition or a target ([I1](../../../docs/invariants.md),
/// `LOST-4`).
pub(crate) const TRIGGER_KEYS: &[&str] = &["event"];
/// `blend_duration`, the superseded spelling of `blend_out_duration`, is
/// deliberately **not** here: at the current major it is unmarked core data
/// and is refused as such (`VAL-33`). That is the rename arriving through
/// the version rule rather than through a migration, which `BRK-2` forbids.
pub(crate) const TRACK_KEYS: &[&str] = &[
    "id",
    "parameter",
    "blend_in_duration",
    "blend_out_duration",
    "keyframes",
];
pub(crate) const KEYFRAME_KEYS: &[&str] = &["time", "value", "interpolation", "control_points"];
/// A control point is shaped like a keyframe — a time and a value per axis — so
/// a reader meets one shape rather than two.
pub(crate) const CONTROL_POINT_KEYS: &[&str] = &["time", "value"];
pub(crate) const MAPPING_KEYS: &[&str] =
    &["id", "channel", "parameter", "source", "response_curve"];
pub(crate) const CURVE_KEYS: &[&str] = &["points"];
pub(crate) const TEXTURE_KEYS: &[&str] = &["id", "name", "authored_size", "crop"];
pub(crate) const EXTENSION_KEYS: &[&str] = &["version", "name", "data"];

/// Whether a stored `kind` token names a node kind this build has code for.
///
/// Reads [`crate::NodeKind::ALL`] through [`crate::NodeKind::as_str`] rather
/// than holding a second list of the tokens, so a kind added to the format
/// cannot be known to the reader and absent from the containment declaration,
/// or the other way about.
fn known_node_kind(token: &str) -> bool {
    crate::NodeKind::from_token(token).is_some()
}

// ------------------------------------------------------------- the helpers

fn malformed(detail: impl Into<String>) -> Rejection {
    Rejection::Malformed {
        detail: detail.into(),
    }
}

/// Deformers stacked past [`LimitKind::DeformerNestingDepth`].
fn nested_too_deep(limit: u64) -> Rejection {
    Rejection::LimitExceeded {
        limit: LimitKind::DeformerNestingDepth,
        declared: limit,
        detail: format!("deformers nest more than {limit} deep over one node"),
    }
}

impl Decoder {
    /// One entity constructed: one **puppet load step**, by
    /// `docs/runtime.md`'s definition.
    ///
    /// Takes the kind so that a call site says what it made, and ignores it
    /// because the quantity is one number. A per-kind breakdown would be a
    /// second counted set with no row in `platform.md`'s table.
    fn constructed(&mut self, _entity: Entity) {
        self.entity_steps += 1;
    }

    fn violate(&mut self, rule: Rule, offenders: Vec<Id>, field: Option<&str>, detail: String) {
        if self.violations.len() >= MAX_VIOLATIONS {
            return;
        }
        self.violations.push(Violation {
            rule,
            offenders,
            field: field.map(str::to_owned),
            detail,
        });
    }

    fn object<'a>(&self, value: &'a Json, what: &str) -> Result<&'a [(String, Json)], Rejection> {
        value
            .as_object()
            .ok_or_else(|| malformed(format!("{what} is {}, not an object", value.kind())))
    }

    fn array<'a>(&self, value: &'a Json, what: &str) -> Result<&'a [Json], Rejection> {
        value
            .as_array()
            .ok_or_else(|| malformed(format!("{what} is {}, not an array", value.kind())))
    }

    fn number(&self, value: &Json, what: &str) -> Result<f64, Rejection> {
        value
            .as_f64()
            .ok_or_else(|| malformed(format!("{what} is {}, not a number", value.kind())))
    }

    /// One stored list of coordinates — a keypoint's `position`, a keyframe's
    /// `value`, a control point's `value` — **bounded before it is allocated**.
    ///
    /// The three sites share this one helper because they share one limit and
    /// because the allocation-check rule in `docs/concerns/security.md` is a
    /// rule about every such site, not about most of them: a length taken from
    /// the file reserving capacity with nothing checked first is the evasion
    /// load limits exist to close.
    ///
    /// [`LimitKind::CoordinateCount`] is deliberately **not**
    /// [`LimitKind::AxisCount`]. How a coordinate count relates to the
    /// parameter's axes is the arity rule, which is the validator's
    /// ([`crate::Rule::OneCoordinatePerAxis`]) and is reachable only once a
    /// whole puppet is in memory: here there is no parameter to resolve and no
    /// axis count to compare against. This bounds the allocation and decides
    /// nothing else.
    fn coordinate_list(
        &self,
        value: &Json,
        what: &str,
        element: &str,
    ) -> Result<Vec<f64>, Rejection> {
        let items = self.array(value, what)?;
        crate::archive::within(
            LimitKind::CoordinateCount,
            items.len() as u64,
            "coordinates",
        )?;
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            out.push(self.number(item, element)?);
        }
        Ok(out)
    }

    fn flag(&self, value: &Json, what: &str) -> Result<bool, Rejection> {
        value
            .as_bool()
            .ok_or_else(|| malformed(format!("{what} is {}, not a boolean", value.kind())))
    }

    /// A whole number that may be negative.
    ///
    /// `docs/format.md` says a parameter's `order` is *an integer* and does not
    /// forbid a negative one, so the reader admits everything the
    /// specification permits.
    fn signed(&self, value: &Json, what: &str) -> Result<i64, Rejection> {
        match value {
            Json::Number(text) => text
                .parse::<i64>()
                .map_err(|_| malformed(format!("{what} is not a whole number"))),
            _ => Err(malformed(format!(
                "{what} is {}, not a number",
                value.kind()
            ))),
        }
    }

    /// A whole number that counts something, so never negative.
    ///
    /// Distinct from [`Decoder::identifier`], which reads the same JSON shape
    /// and means something the format forbids arithmetic on.
    fn count(&self, value: &Json, what: &str) -> Result<u64, Rejection> {
        value
            .as_u64()
            .ok_or_else(|| malformed(format!("{what} is not a whole number")))
    }

    fn identifier(&self, value: &Json, what: &str) -> Result<Id, Rejection> {
        value
            .as_u64()
            .map(Id)
            .ok_or_else(|| malformed(format!("{what} is not an identifier")))
    }

    /// A string, refused against [`LimitKind::StringBytes`] before it is kept.
    fn text(&self, value: &Json, what: &str) -> Result<String, Rejection> {
        let text = value
            .as_str()
            .ok_or_else(|| malformed(format!("{what} is {}, not a string", value.kind())))?;
        crate::archive::within(LimitKind::StringBytes, text.len() as u64, what)?;
        Ok(text.to_owned())
    }

    fn required<'a>(
        &self,
        object: &'a [(String, Json)],
        key: &str,
        what: &str,
    ) -> Result<&'a Json, Rejection> {
        object
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
            .ok_or_else(|| malformed(format!("{what} carries no {key}")))
    }

    fn optional<'a>(&self, object: &'a [(String, Json)], key: &str) -> Option<&'a Json> {
        object
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    fn number_or(
        &self,
        object: &[(String, Json)],
        key: &str,
        default: f64,
    ) -> Result<f64, Rejection> {
        match self.optional(object, key) {
            Some(value) => self.number(value, key),
            None => Ok(default),
        }
    }

    fn flag_or(
        &self,
        object: &[(String, Json)],
        key: &str,
        default: bool,
    ) -> Result<bool, Rejection> {
        match self.optional(object, key) {
            Some(value) => self.flag(value, key),
            None => Ok(default),
        }
    }

    fn identifier_or_none(&self, object: &[(String, Json)], key: &str) -> Result<Id, Rejection> {
        match self.optional(object, key) {
            Some(value) => self.identifier(value, key),
            None => Ok(Id::NONE),
        }
    }

    /// `[x, y]`, the pair every coordinate in the format is.
    fn pair(&self, value: &Json, what: &str) -> Result<[f64; 2], Rejection> {
        let items = self.array(value, what)?;
        if items.len() != 2 {
            return Err(malformed(format!("{what} is not a pair")));
        }
        Ok([self.number(&items[0], what)?, self.number(&items[1], what)?])
    }

    fn dimensions(&self, value: &Json, what: &str) -> Result<[u32; 2], Rejection> {
        let items = self.array(value, what)?;
        if items.len() != 2 {
            return Err(malformed(format!("{what} is not a pair")));
        }
        let mut out = [0u32; 2];
        for (slot, item) in out.iter_mut().zip(items) {
            let found = item
                .as_u64()
                .ok_or_else(|| malformed(format!("{what} is not a whole number of pixels")))?;
            crate::archive::within(LimitKind::TextureDimension, found, what)?;
            *slot = u32::try_from(found)
                .map_err(|_| malformed(format!("{what} does not fit a pixel count")))?;
        }
        Ok(out)
    }

    // ------------------------------------------------- unknown members

    /// Records every member of `object` the core format does not define.
    ///
    /// Licensed, it is kept verbatim against the entity that carried it;
    /// unlicensed, it is [`Rule::UnmarkedData`] — without that rule a typo and
    /// an extension are indistinguishable and the validator can reject neither
    /// (`docs/format.md`, `EXT-2`).
    fn sweep(&mut self, owner: Id, path: &[&str], object: &[(String, Json)], known: &[&str]) {
        let mut kept: Vec<(String, Vec<u8>)> = Vec::new();
        for (name, value) in object {
            if known.contains(&name.as_str()) || name == "x" {
                continue;
            }
            if self.licensed {
                kept.push((name.clone(), value.to_canonical_bytes()));
            } else {
                self.violate(
                    Rule::UnmarkedData,
                    vec![owner],
                    Some(name),
                    format!("{name:?} is not a member the core format defines"),
                );
            }
        }
        if !kept.is_empty() {
            kept.sort_by(|a, b| a.0.cmp(&b.0));
            self.preserved.members.push(PreservedMembers {
                owner,
                path: at(path),
                members: kept,
            });
        }
    }

    /// Keeps a member this build has no typed slot for, at any declared version.
    ///
    /// Used for marked extension data on an object [`Extensions`] does not hang
    /// off, and for members inside an extension's own marker: both are legal
    /// wherever they appear, and dropping them would damage the file on save.
    fn keep(&mut self, owner: Id, path: &[&str], name: &str, value: &Json) {
        self.preserved.members.push(PreservedMembers {
            owner,
            path: at(path),
            members: vec![(name.to_owned(), value.to_canonical_bytes())],
        });
    }

    // --------------------------------------------------- extension data

    /// The `x` marker: namespaced values the core format does not define.
    ///
    /// Every namespace is reported as unrecognised, because this build
    /// implements none. Reporting is **all** that happens: declaring is not
    /// installing ([I6](../../../docs/invariants.md), `EXT-6`).
    fn extensions(
        &mut self,
        owner: Id,
        path: &[&str],
        object: &[(String, Json)],
    ) -> Result<Extensions, Rejection> {
        let Some(marker) = self.optional(object, "x") else {
            return Ok(Extensions::default());
        };
        let namespaces = self.object(marker, "x")?;
        // How many extensions wrote on this object, refused before the vector
        // sized from it is reserved. `scripts/allocation-bounded.sh` found this
        // reservation standing with no check and no kind to name — the shape
        // `docs/concerns/security.md` says cannot happen, and `LIM-8`'s *every
        // stored collection has a declared limit* is what it broke.
        //
        // Not [`LimitKind::ExtensionDataBytes`], which bounds what **one** of
        // these namespaces carries, below. The two multiply.
        crate::archive::within(
            LimitKind::ExtensionNamespaceCount,
            namespaces.len() as u64,
            "extension namespaces on one object",
        )?;
        let mut entries = Vec::with_capacity(namespaces.len());
        for (namespace, body) in namespaces {
            crate::archive::within(
                LimitKind::StringBytes,
                namespace.len() as u64,
                "an extension namespace",
            )?;
            let fields = self.object(body, "an extension's data")?;
            let version = match self.optional(fields, "version") {
                Some(value) => self.text(value, "an extension's version")?,
                None => {
                    self.violate(
                        Rule::ExtensionDeclaresVersion,
                        vec![owner],
                        Some(namespace),
                        format!("{namespace} declares no version"),
                    );
                    String::new()
                }
            };
            let name = match self.optional(fields, "name") {
                Some(value) => self.text(value, "an extension's name")?,
                None => {
                    self.violate(
                        Rule::ExtensionDeclaresName,
                        vec![owner],
                        Some(namespace),
                        format!("{namespace} declares no human-readable name"),
                    );
                    String::new()
                }
            };
            let data = self
                .required(fields, "data", &format!("the extension {namespace}"))?
                .to_canonical_bytes();
            crate::archive::within(
                LimitKind::ExtensionDataBytes,
                data.len() as u64,
                "extension data",
            )?;

            // Anything else inside the marker is somebody else's and stays.
            let mut inside = path.to_vec();
            inside.push("x");
            inside.push(namespace);
            for (member, value) in fields {
                if EXTENSION_KEYS.contains(&member.as_str()) {
                    continue;
                }
                self.keep(owner, &inside, member, value);
            }

            if !name.is_empty() && !version.is_empty() {
                self.notices.push(ExtensionNotice {
                    namespace: namespace.clone(),
                    name: name.clone(),
                    version: version.clone(),
                });
            }
            entries.push(ExtensionEntry {
                namespace: namespace.clone(),
                name,
                version,
                data,
            });
        }
        // Ordered by namespace, which is the canonical position: keyed on the
        // marker, which a build can read without understanding the contents
        // (`EXT-4`).
        entries.sort_by(|a, b| a.namespace.cmp(&b.namespace));
        Ok(Extensions { entries })
    }

    /// The same, for an object with no [`Extensions`] slot. The marker is kept
    /// verbatim instead, so it survives a save.
    fn extensions_preserved(
        &mut self,
        owner: Id,
        path: &[&str],
        object: &[(String, Json)],
    ) -> Result<(), Rejection> {
        if let Some(marker) = self.optional(object, "x") {
            let _ = self.extensions(owner, path, object)?;
            self.keep(owner, path, "x", marker);
        }
        Ok(())
    }

    // ------------------------------------------------ enumerated fields

    /// One value of an enumerated field the core format defines.
    ///
    /// Every such field has one more inhabitant than it lists — the unfamiliar
    /// value, carrying the token verbatim — and it is legal only in a file
    /// declaring a later minor version (`docs/format.md`, `VAL-7`, `VAL-20`).
    fn enumerated<T>(
        &mut self,
        owner: Id,
        field: &str,
        token: &str,
        known: &[(&str, T)],
        unfamiliar: impl FnOnce(String) -> T,
    ) -> T
    where
        T: Clone,
    {
        let found = known
            .iter()
            .find(|(name, _)| *name == token)
            .map(|(_, value)| value.clone());
        self.or_unfamiliar(owner, field, token, found, unfamiliar)
    }

    /// The **version gate** alone, for a field whose inhabitants carry their
    /// own tokens and so need no list of literals to be matched against.
    ///
    /// [`Self::enumerated`] is this with a slice in front of it. The two are
    /// split so that a caller deriving its accepted set from the enum — which
    /// is the only way the compiler can be made to notice a value added later
    /// — does not have to restate the gate, and so there is still exactly one
    /// place that decides what a declared version licenses.
    fn or_unfamiliar<T>(
        &mut self,
        owner: Id,
        field: &str,
        token: &str,
        found: Option<T>,
        unfamiliar: impl FnOnce(String) -> T,
    ) -> T {
        if let Some(value) = found {
            return value;
        }
        if !self.licensed {
            self.violate(
                Rule::EnumeratedValueKnown,
                vec![owner],
                Some(field),
                format!("{token:?} is not a value {field} takes at this version"),
            );
        }
        unfamiliar(token.to_owned())
    }

    // ------------------------------------------------------ the puppet

    fn puppet(&mut self, document: &Json) -> Result<Puppet, Rejection> {
        let object = self.object(document, "puppet.json")?;
        let id = self.identifier(
            self.required(object, "id", "the puppet")?,
            "the puppet's id",
        )?;
        let name = self.text(
            self.required(object, "name", "the puppet")?,
            "the puppet's name",
        )?;
        let high_water_mark = self
            .required(object, "high_water_mark", "the puppet")?
            .as_u64()
            .ok_or_else(|| malformed("the high-water mark is not a whole number"))?;
        let root = self.identifier(self.required(object, "root", "the puppet")?, "the root")?;
        let gravity = self.number_or(object, "gravity", 1.0)?;

        let composition_mode = match self.optional(object, "composition_mode") {
            Some(value) => {
                let token = self.text(value, "composition_mode")?;
                self.enumerated(
                    id,
                    "composition_mode",
                    &token,
                    &[("sum", CompositionMode::Sum)],
                    CompositionMode::Unfamiliar,
                )
            }
            None => CompositionMode::Sum,
        };

        let extensions = self.extensions(id, &[], object)?;
        self.sweep(id, &[], object, PUPPET_KEYS);

        let nodes = self.nodes(object)?;
        let parameters = self.parameters(object)?;
        let bindings = self.bindings(object)?;
        let animations = self.animations(object)?;
        let channel_mappings = self.channel_mappings(object)?;
        let textures = self.textures(object)?;

        // **The last limit, because it is the only one computed from the rest.**
        // Install work is a function of the tree and the parameters together, so
        // it cannot be charged while either is still being read — and it must
        // still be charged here, in the reader, because `install` cannot fail
        // ([I4]) and so has no refusal path once it starts. Nothing is derived:
        // the counts are read and the closed form is evaluated.
        crate::install_work::refuse_overlong_install(
            &nodes,
            &self.preserved.opaque_nodes,
            &parameters,
            &bindings,
        )?;

        // And what that install would **keep**, which is a different quantity
        // and a different limit: the work figure bounds how long deriving
        // takes, this one bounds the store it leaves behind. Charged after it,
        // so that a file over both is refused for the cost of installing it
        // before the cost of holding it — the order in which a person would
        // meet the two.
        crate::derived_influence::refuse_overlarge_influence_store(
            &nodes,
            &self.preserved.opaque_nodes,
        )?;

        Ok(Puppet {
            id,
            name,
            high_water_mark,
            root,
            gravity,
            composition_mode,
            nodes,
            parameters,
            bindings,
            animations,
            channel_mappings,
            textures,
            extensions,
            // Both filled by `decode` once the walk is done.
            declared_version: None,
            preserved: Preserved::default(),
        })
    }

    // -------------------------------------------------------- the tree

    fn nodes(&mut self, object: &[(String, Json)]) -> Result<Vec<Node>, Rejection> {
        let Some(value) = self.optional(object, "nodes") else {
            return Ok(Vec::new());
        };
        let items = self.array(value, "nodes")?;
        crate::archive::within(LimitKind::NodeCount, items.len() as u64, "nodes")?;

        let mut nodes = Vec::with_capacity(items.len());
        // How many **typed** children of each parent have been read so far, so
        // that an opaque entry records where it sat among them. The stored
        // array is the only record of sibling order, which is draw order
        // (`EXT-7`, `docs/format.md` — *Canonical serialisation*), and the two
        // collections a load splits it into otherwise lose the interleaving.
        let mut typed_siblings: BTreeMap<Id, usize> = BTreeMap::new();
        for item in items {
            let fields = self.object(item, "a node")?;
            let id = self.identifier(self.required(fields, "id", "a node")?, "a node's id")?;
            let kind = self.text(self.required(fields, "kind", "a node")?, "a node's kind")?;

            if !known_node_kind(&kind) {
                // A kind this build does not know is opaque material rather
                // than a tree entry: deleting it must change no reported
                // entity (`EXT-7`).
                if !self.licensed {
                    self.violate(
                        Rule::EnumeratedValueKnown,
                        vec![id],
                        Some("kind"),
                        format!("{kind:?} is not a node kind at this version"),
                    );
                    continue;
                }
                let parent = self.identifier_or_none(fields, "parent")?;
                // **A node of an unfamiliar kind is a node for the step
                // count.** It is not a *reported entity* — `EXT-7` and
                // `docs/format.md` settle that phrase as what the puppet
                // contains — but a load step is what the load *did*, and
                // this one was read, parsed and kept like any other entry.
                self.constructed(Entity::Node);
                self.preserved.opaque_nodes.push(OpaqueNode {
                    id,
                    parent,
                    kind,
                    typed_siblings_before: typed_siblings.get(&parent).copied().unwrap_or(0),
                    source: item.to_canonical_bytes(),
                });
                continue;
            }

            let node = self.node(id, &kind, fields)?;
            self.constructed(Entity::Node);
            *typed_siblings.entry(node.parent).or_default() += 1;
            nodes.push(node);
        }
        self.refuse_deep_trees(&nodes)?;
        Ok(nodes)
    }

    fn node(&mut self, id: Id, kind: &str, fields: &[(String, Json)]) -> Result<Node, Rejection> {
        let parent = self.identifier_or_none(fields, "parent")?;
        let name = self.text(self.required(fields, "name", "a node")?, "a node's name")?;
        let transform = self.transform(id, &["transform"], fields, "transform")?;
        let extensions = self.extensions(id, &[], fields)?;

        let (body, kind_keys): (NodeBody, &[&str]) = match kind {
            "composite" => (
                NodeBody::Composite(Composite {
                    opacity: self.opacity(fields)?,
                    blend_mode: self.blend_mode(id, fields)?,
                    masks: self.masks(id, fields)?,
                }),
                COMPOSITE_KEYS,
            ),
            "cage" => (NodeBody::Cage(self.cage(fields)?), CAGE_KEYS),
            "chain_deformer" => (NodeBody::ChainDeformer(self.chain(fields)?), CHAIN_KEYS),
            "part" => (NodeBody::Part(self.part(id, fields)?), PART_KEYS),
            "physics" => (NodeBody::Physics(self.physics(id, fields)?), PHYSICS_KEYS),
            other => return Err(malformed(format!("{other:?} is not a node kind"))),
        };
        // **What the rule claims is known on a kind that draws nothing**, so
        // that a cage carrying one of the three is refused by the rule naming
        // the field and the kind rather than reported as an unexpected member.
        // Empty at a later declared version, where the field is preserved
        // instead and the sweep is what keeps it (`docs/format.md`,
        // *Validation*; `OPA-4`).
        let claimed = self.draw_fields_only_where_a_kind_draws(id, &body, fields);

        let mut known: Vec<&str> = NODE_KEYS.to_vec();
        known.extend_from_slice(kind_keys);
        known.extend_from_slice(claimed);
        self.sweep(id, &[], fields, &known);

        Ok(Node {
            id,
            parent,
            name,
            transform,
            body,
            extensions,
        })
    }

    /// A cage: a resolution and an extent, and **no rest points**.
    ///
    /// The three figures are all required. `docs/format.md`'s *Canonical
    /// serialisation* gives a default only to the fields it names, and it names
    /// none of these, so an absent one has nothing to fall back on.
    ///
    /// # Why the product is checked as well as the factors
    ///
    /// `rows * columns` is what gets sized from — one stored offset per grid
    /// point in a binding, one derived influence per point beneath at install —
    /// and two checked factors do not bound a multiplication. The product check
    /// is therefore its own [`LimitKind`] rather than a consequence of the two
    /// (`docs/format.md`, *Load limits*; `docs/concerns/security.md`).
    ///
    /// The factors are checked **first**, so the multiplication below cannot
    /// overflow and so a cage over one axis alone is refused by that axis's
    /// limit rather than by the product's.
    ///
    /// # And why the puppet-wide total is charged as well
    ///
    /// The per-cage product bounds one cage; nothing bounded the puppet. A
    /// composite may be the root and may contain cages, so a flat fan of them
    /// reaches `NodeCount` times this product — tens of millions of points the
    /// runtime materialises into its rest buffer and its pose — while charging
    /// **zero** install work and zero derived influence, both of those being
    /// charges over *passes* that a flat tree has none of. The file is a few
    /// kilobytes, because a cage's grid points are derived from these two
    /// numbers rather than stored, so no payload or parse-tree figure sees it
    /// either (`docs/format.md`, *Load limits*).
    fn cage(&mut self, fields: &[(String, Json)]) -> Result<Cage, Rejection> {
        let rows = self.count(self.required(fields, "rows", "a cage")?, "a cage's rows")?;
        crate::archive::within(LimitKind::CageRowCount, rows, "a cage's rows")?;
        let columns = self.count(
            self.required(fields, "columns", "a cage")?,
            "a cage's columns",
        )?;
        crate::archive::within(LimitKind::CageColumnCount, columns, "a cage's columns")?;
        let points = rows.saturating_mul(columns);
        crate::archive::within(
            LimitKind::CageGridPointCount,
            points,
            "a cage's grid points",
        )?;
        // The aggregate, over the whole puppet rather than over this cage, and
        // after it: a single cage past the per-cage figure is refused by that
        // one rather than by this.
        self.cage_points_seen = self.cage_points_seen.saturating_add(points);
        crate::archive::within(
            LimitKind::TotalCageGridPointCount,
            self.cage_points_seen,
            "cage grid points over the whole puppet",
        )?;
        let extent = self.pair(
            self.required(fields, "extent", "a cage")?,
            "a cage's extent",
        )?;
        Ok(Cage {
            rows,
            columns,
            extent,
        })
    }

    /// A node's `opacity`, or [`DEFAULT_OPACITY`] where the file states none.
    ///
    /// **Absence is the stored form of the default and no flag sits beside
    /// it**, so there is nothing here to record that the field was missing: the
    /// two files are one puppet, and the writer emits neither (`OPA-2`,
    /// `OPA-3`). Whether the value is in range is the validator's — the file
    /// stating a rest value nobody can mean is a defect rather than a pose that
    /// got away (`VAL-34`).
    fn opacity(&mut self, fields: &[(String, Json)]) -> Result<f64, Rejection> {
        self.number_or(fields, "opacity", DEFAULT_OPACITY)
    }

    /// A node's `blend_mode`, with the unfamiliar inhabitant every enumerated
    /// field the format defines carries.
    ///
    /// At the current version an unfamiliar token is invalid, because a writer
    /// at this version had the whole list (`VAL-35`); at a later declared
    /// version it loads, is inert and is written back verbatim (`UNF-2`).
    fn blend_mode(&mut self, id: Id, fields: &[(String, Json)]) -> Result<BlendMode, Rejection> {
        let Some(value) = self.optional(fields, "blend_mode") else {
            return Ok(BlendMode::Normal);
        };
        let token = self.text(value, "a blend mode")?;
        // **The accepted set is the enum's**, read through
        // [`BlendMode::ALL`] and [`BlendMode::as_str`] rather than restated
        // here as literals. A mode added to the format breaks `as_str`, whose
        // match is exhaustive, and the test beside `ALL` is what sends the
        // author to the list — after which this reader accepts the new token
        // without being edited. A slice of literals here would compile and
        // stay green while refusing a value the format defines.
        let found = BlendMode::ALL
            .iter()
            .find(|mode| mode.as_str() == token)
            .cloned();
        Ok(self.or_unfamiliar(id, "blend_mode", &token, found, BlendMode::Unfamiliar))
    }

    /// A node's `masks`, bounded **before the array is allocated** and in two
    /// figures: this node's entries, and the running total over the puppet.
    ///
    /// The per-node check runs first, so a single node past that figure is
    /// refused by the limit that names the node rather than by the aggregate —
    /// the order a cage's grid points are charged in, for the same reason
    /// (`LIM-10`).
    ///
    /// # A 3.1 file's single `mask`
    ///
    /// Read as a **one-entry uninverted array**, which is what keeps the array
    /// a minor rather than a break: no file this build could read becomes
    /// unreadable, and the canonical writer emits only `masks` (`MASK-6`).
    /// Carrying **both** spellings is refused outright — union, prefer-one and
    /// refuse are all defensible and are different files, and refusing is the
    /// only one that cannot silently pick the wrong reading of someone's rig.
    ///
    /// # Why an entry's preserved members are keyed by `source`
    ///
    /// Every other indexed collection keys them by position. The canonical
    /// writer **sorts** masks by `source`, so a position would move between
    /// read and write and a later version's unknown member would reappear
    /// against a different entry. A `source` cannot move: it is required, and
    /// two entries naming one are refused (`VAL-36`, `VAL-37`).
    fn masks(&mut self, owner: Id, fields: &[(String, Json)]) -> Result<Vec<Mask>, Rejection> {
        let single = self.optional(fields, "mask");
        let Some(value) = self.optional(fields, "masks") else {
            // The earlier spelling, or nothing at all. `Id::NONE` is the
            // reserved zero and means no reference, so it is no mask.
            let source = self.identifier_or_none(fields, "mask")?;
            if source == Id::NONE {
                return Ok(Vec::new());
            }
            // **Charged against the aggregate like any other entry.** One
            // entry cannot reach the per-node figure, but a puppet spelling
            // every mask the older way would otherwise reach the aggregate
            // without being counted — a limit evadable by choosing a spelling
            // the reader still accepts is not a limit.
            self.masks_seen = self.masks_seen.saturating_add(1);
            crate::archive::within(
                LimitKind::TotalMaskCount,
                self.masks_seen,
                "masks over the whole puppet",
            )?;
            self.constructed(Entity::Mask);
            return Ok(vec![Mask {
                source,
                invert: false,
            }]);
        };
        if single.is_some() {
            self.violate(
                Rule::NeverBothMaskAndMasks,
                vec![owner],
                Some("mask"),
                String::from(
                    "carries both mask and masks, which is a half-finished migration \
                     and has no single reading",
                ),
            );
        }

        let items = self.array(value, "a node's masks")?;
        // **The refusal names the node**, which is the whole reason this limit
        // stands beside the aggregate: *too many masks* is not something a
        // rigger can act on, and an identifier is (`LIM-10`).
        let named = format!("node {}'s masks", owner.0);
        crate::archive::within(LimitKind::MaskCountPerNode, items.len() as u64, &named)?;
        // The aggregate, over the whole puppet rather than over this node, and
        // after it: a single node past the per-node figure is refused by that
        // one rather than by this.
        self.masks_seen = self.masks_seen.saturating_add(items.len() as u64);
        crate::archive::within(
            LimitKind::TotalMaskCount,
            self.masks_seen,
            "masks over the whole puppet",
        )?;

        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let entry = self.object(item, "a mask")?;
            let source = match self.optional(entry, "source") {
                Some(value) => self.identifier(value, "a mask's source")?,
                None => {
                    self.violate(
                        Rule::MaskSourceIsAPart,
                        vec![owner],
                        Some("source"),
                        String::from(
                            "a mask carries no source, and an absent source is a defect \
                             rather than a default",
                        ),
                    );
                    Id::NONE
                }
            };
            let key = source.0.to_string();
            let path = ["masks", key.as_str()];
            self.extensions_preserved(owner, &path, entry)?;
            self.sweep(owner, &path, entry, MASK_KEYS);
            self.constructed(Entity::Mask);
            out.push(Mask {
                source,
                invert: self.flag_or(entry, "invert", false)?,
            });
        }
        // **Read into `source` order**, which the canonical writer would put
        // them in anyway. The entries union, so the authored order is not part
        // of the state, and two files differing only in that order load to one
        // puppet rather than to two that save identically (`MASK-3`). Stable,
        // so two entries naming one source keep the order they arrived in —
        // that pair is invalid and [`Rule::MaskSourcesDistinct`] is what says
        // so.
        out.sort_by_key(|mask| mask.source);
        Ok(out)
    }

    /// The members only a kind that **draws** may carry, in the order
    /// `docs/format.md` lists them.
    ///
    /// All three, not only the two this minor adds to a drawing node: a mask
    /// restricts where something draws, so it is as meaningless on a cage as an
    /// opacity is, and leaving one of them to the unmarked-data rule would make
    /// it report differently from its siblings (`OPA-4`).
    const DRAW_FIELDS: &'static [&'static str] = &["opacity", "blend_mode", "masks"];

    /// None of [`Self::DRAW_FIELDS`] on a kind that draws nothing of its own
    /// (`docs/format.md`, *Validation*), and the members that answer for.
    ///
    /// **A rule of its own rather than the unmarked-data rule**, so that a
    /// rejection names the field and the kind instead of reporting an
    /// unexpected member, and so a defect fixture has a rule to be refused
    /// *for* (`OPA-4`).
    ///
    /// Read from [`crate::draws`], which is the declaration in the containment
    /// table rather than a list of kinds spelled out here: a kind added later
    /// arrives with a stated answer instead of inheriting one nobody chose.
    ///
    /// # The version gate, and why the returned list is what carries it
    ///
    /// **The rule fires at the current declared version only.** At a later
    /// declared version the field is preserved and inert, like any other thing
    /// this build has no code for: a 3.3 that gives a cage an opacity must not
    /// have its files refused here. The rule sat beside a sweep that was
    /// already gated this way, and one of the two was wrong about files from
    /// the future.
    ///
    /// Returning the members the caller should treat as **known** is how the
    /// two halves stay one decision. At the current version they are known, so
    /// the sweep leaves them to this rule; at a later version they are not, so
    /// the sweep preserves them verbatim and a save writes them back. Marking
    /// them known in both cases would drop a 3.3 file's material on the floor
    /// — the node has no slot for it and nothing would have kept it.
    fn draw_fields_only_where_a_kind_draws(
        &mut self,
        id: Id,
        body: &NodeBody,
        fields: &[(String, Json)],
    ) -> &'static [&'static str] {
        if crate::draws(body.kind()) == Some(true) {
            // The kind draws: the members are its own and were read as such.
            return &[];
        }
        if self.licensed {
            return &[];
        }
        for field in Self::DRAW_FIELDS {
            if self.optional(fields, field).is_none() {
                continue;
            }
            self.violate(
                Rule::FieldOnAKindThatDrawsNothing,
                vec![id],
                Some(field),
                format!(
                    "a {} carries {field}, and a kind that draws nothing of its own \
                     has nothing for it to apply to",
                    body.kind().as_str()
                ),
            );
        }
        Self::DRAW_FIELDS
    }

    fn part(&mut self, id: Id, fields: &[(String, Json)]) -> Result<Part, Rejection> {
        let mesh = self.mesh(id, fields)?;
        let texture = self.identifier(
            self.required(fields, "texture", "a part")?,
            "a part's texture",
        )?;
        let opacity = self.opacity(fields)?;
        let blend_mode = self.blend_mode(id, fields)?;
        let masks = self.masks(id, fields)?;

        let texture_flip = match self.optional(fields, "texture_flip") {
            Some(value) => {
                let flip = self.object(value, "texture_flip")?;
                self.extensions_preserved(id, &["texture_flip"], flip)?;
                self.sweep(id, &["texture_flip"], flip, FLIP_KEYS);
                TextureFlip {
                    left_right: self.flag_or(flip, "left_right", false)?,
                    top_bottom: self.flag_or(flip, "top_bottom", false)?,
                }
            }
            None => TextureFlip::default(),
        };

        let provenance = match self.optional(fields, "provenance") {
            Some(value) => {
                let record = self.object(value, "provenance")?;
                self.extensions_preserved(id, &["provenance"], record)?;
                self.sweep(id, &["provenance"], record, PROVENANCE_KEYS);
                Some(Provenance {
                    source_id: self.text(
                        self.required(record, "source_id", "provenance")?,
                        "a source identifier",
                    )?,
                    content_hash: self.text(
                        self.required(record, "content_hash", "provenance")?,
                        "a content hash",
                    )?,
                })
            }
            None => None,
        };

        Ok(Part {
            mesh,
            texture,
            texture_flip,
            opacity,
            blend_mode,
            masks,
            provenance,
        })
    }

    /// A chain deformer: its `joints`, in authored order, and nothing else.
    ///
    /// The identifier is the **node's** — a chain deformer is a node kind, not
    /// a record hanging off one — so nothing is read for it here. The order of
    /// `joints` is the polyline and is read as it stands; neither this nor the
    /// writer sorts it (`CHN-1`).
    fn chain(&mut self, fields: &[(String, Json)]) -> Result<ChainDeformer, Rejection> {
        let items = self.array(
            self.required(fields, "joints", "a chain deformer")?,
            "a chain deformer's joints",
        )?;
        crate::archive::within(LimitKind::ChainJointCount, items.len() as u64, "joints")?;

        let mut joints = Vec::with_capacity(items.len());
        for item in items {
            let joint = self.object(item, "a joint")?;
            let joint_id =
                self.identifier(self.required(joint, "id", "a joint")?, "a joint's id")?;
            self.extensions_preserved(joint_id, &[], joint)?;
            self.sweep(joint_id, &[], joint, JOINT_KEYS);
            joints.push(Joint {
                id: joint_id,
                position: self.pair(
                    self.required(joint, "position", "a joint")?,
                    "a joint's position",
                )?,
            });
        }
        Ok(ChainDeformer { joints })
    }

    fn physics(
        &mut self,
        id: Id,
        fields: &[(String, Json)],
    ) -> Result<crate::puppet::PhysicsNode, Rejection> {
        // The defaults are `docs/format.md`'s table, *A physics node*.
        let output = self.identifier_or_none(fields, "output")?;
        let sources = match self.optional(fields, "output_source") {
            Some(value) => {
                let items = self.array(value, "output_source")?;
                crate::archive::within(
                    LimitKind::AxisCount,
                    items.len() as u64,
                    "a physics node's output sources",
                )?;
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let token = self.text(item, "an output source")?;
                    out.push(self.enumerated(
                        id,
                        "output_source",
                        &token,
                        &[
                            ("angle", OutputSource::Angle),
                            ("length", OutputSource::Length),
                            ("x", OutputSource::X),
                            ("y", OutputSource::Y),
                        ],
                        OutputSource::Unfamiliar,
                    ));
                }
                out
            }
            None => Vec::new(),
        };
        let scales = match self.optional(fields, "output_scale") {
            Some(value) => {
                let items = self.array(value, "output_scale")?;
                crate::archive::within(
                    LimitKind::AxisCount,
                    items.len() as u64,
                    "a physics node's output scales",
                )?;
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.number(item, "an output scale")?);
                }
                out
            }
            None => Vec::new(),
        };

        Ok(crate::puppet::PhysicsNode {
            length: self.number_or(fields, "length", 100.0)?,
            gravity: self.number_or(fields, "gravity", 1.0)?,
            frequency: self.number_or(fields, "frequency", 1.0)?,
            angle_damping: self.number_or(fields, "angle_damping", 0.5)?,
            length_damping: self.number_or(fields, "length_damping", 0.5)?,
            output,
            output_source: sources,
            output_scale: scales,
        })
    }

    fn transform(
        &mut self,
        owner: Id,
        path: &[&str],
        object: &[(String, Json)],
        key: &str,
    ) -> Result<Transform, Rejection> {
        let Some(value) = self.optional(object, key) else {
            return Ok(Transform {
                translation: [0.0, 0.0],
                rotation: 0.0,
                scale: [1.0, 1.0],
            });
        };
        let fields = self.object(value, key)?;
        self.extensions_preserved(owner, path, fields)?;
        self.sweep(owner, path, fields, TRANSFORM_KEYS);
        Ok(Transform {
            translation: match self.optional(fields, "translation") {
                Some(value) => self.pair(value, "a translation")?,
                None => [0.0, 0.0],
            },
            rotation: self.number_or(fields, "rotation", 0.0)?,
            scale: match self.optional(fields, "scale") {
                Some(value) => self.pair(value, "a scale")?,
                None => [1.0, 1.0],
            },
        })
    }

    /// The geometry a part carries. A **cage** holds no mesh at all — it bends
    /// what is beneath it with a grid derived from its resolution and extent.
    ///
    /// **Absent is an empty mesh**, not a malformed node: a part whose
    /// artwork has not arrived yet carries none. Whether a part may be empty
    /// is a rule about the puppet rather than about the encoding, and is the
    /// validator's.
    fn mesh(&mut self, owner: Id, object: &[(String, Json)]) -> Result<Mesh, Rejection> {
        let Some(value) = self.optional(object, "mesh") else {
            return Ok(Mesh {
                vertices: Vec::new(),
                uvs: Vec::new(),
                triangles: Vec::new(),
            });
        };
        let fields = self.object(value, "a mesh")?;
        self.extensions_preserved(owner, &["mesh"], fields)?;
        self.sweep(owner, &["mesh"], fields, MESH_KEYS);

        let vertices = self.coordinates(fields, "vertices")?;
        let uvs = self.coordinates(fields, "uvs")?;

        let triangle_items = self.array(
            self.required(fields, "triangles", "a mesh")?,
            "a mesh's triangles",
        )?;
        crate::archive::within(
            LimitKind::TriangleCount,
            triangle_items.len() as u64,
            "triangles",
        )?;
        let mut triangles = Vec::with_capacity(triangle_items.len());
        for item in triangle_items {
            let corners = self.array(item, "a triangle")?;
            if corners.len() != 3 {
                return Err(malformed("a triangle does not name three corners"));
            }
            let mut out = [0u32; 3];
            for (slot, corner) in out.iter_mut().zip(corners) {
                *slot = corner
                    .as_u64()
                    .and_then(|index| u32::try_from(index).ok())
                    .ok_or_else(|| malformed("a triangle's corner is not a vertex index"))?;
            }
            triangles.push(out);
        }

        Ok(Mesh {
            vertices,
            uvs,
            triangles,
        })
    }

    /// One of a mesh's two point lists, **bounded before it is allocated**.
    ///
    /// The limit used to be checked on the returned vector, which is after the
    /// capacity sized from the file had already been reserved — the same shape
    /// the three coordinate-list sites carried, and the rule in
    /// `docs/concerns/security.md` is a rule about the allocation, not about
    /// the value.
    fn coordinates(
        &self,
        object: &[(String, Json)],
        key: &str,
    ) -> Result<Vec<[f64; 2]>, Rejection> {
        let items = self.array(self.required(object, key, "a mesh")?, key)?;
        crate::archive::within(LimitKind::VertexCount, items.len() as u64, key)?;
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            out.push(self.pair(item, key)?);
        }
        Ok(out)
    }

    /// Refuses a tree nested past [`LimitKind::TreeDepth`], and deformers
    /// nested past [`LimitKind::DeformerNestingDepth`].
    ///
    /// **One walk, two limits**, because they are two readings of the same
    /// ancestor chain and a second walk could disagree with this one about what
    /// the tree is. The depth limit protects a recursive walk's stack; the
    /// deformer limit bounds the multiplier in the install charge, and it fires
    /// first on any file that is over both — deformers are a subset of entries,
    /// so a deformer chain past its own cap is the smaller file.
    ///
    /// A chain that revisits a node is left alone rather than counted as
    /// infinitely deep: a cycle is [`Rule::TreeAcyclic`]'s to name, and
    /// reporting it as a depth limit would attribute `rigged:cycle` to the
    /// wrong rule.
    ///
    /// **Walked over the whole stored tree, not only the nodes this build
    /// reads.** A node of an unfamiliar kind is a tree entry with children of
    /// its own (`UNK-5`), so a walk that stopped at one would read a tree
    /// alternating opaque and typed entries as a shallow one and let it past
    /// the limit — the entries are still there and still cost what the limit
    /// exists to bound.
    fn refuse_deep_trees(&self, nodes: &[Node]) -> Result<(), Rejection> {
        let limit = crate::archive::required_limit(LimitKind::TreeDepth)?;
        let nesting = crate::archive::required_limit(LimitKind::DeformerNestingDepth)?;
        let opaque = &self.preserved.opaque_nodes;
        // **Indexed once, not scanned per step.** The walk runs from every
        // entry and climbs as far as the tree is deep, so resolving a parent
        // by scanning the stored array makes this cubic in the entry count —
        // and the **stored order is the lever**, since a spine stored after
        // the leaves hanging from it makes every scan run to the end. A 15 KB
        // file inside every declared limit took over a second that way, in the
        // module whose whole purpose is to stop a small file costing a long
        // time. `crate::validate::Checks::acyclic` already builds a map for
        // the same reason.
        //
        // An entry of an unfamiliar kind is walked through and never counted
        // as a deformer: this build derives nothing for a kind it cannot read.
        let mut placed: BTreeMap<Id, (Id, bool)> = BTreeMap::new();
        for node in nodes {
            placed.insert(
                node.id,
                (node.parent, crate::install_work::is_deformer(node)),
            );
        }
        for node in opaque {
            placed.entry(node.id).or_insert((node.parent, false));
        }

        let entries = nodes
            .iter()
            .map(|node| (node.id, node.parent))
            .chain(opaque.iter().map(|node| (node.id, node.parent)));
        for (id, parent) in entries {
            // A set rather than a list: the walk is as long as the tree is
            // deep and a linear membership test inside it is quadratic in the
            // depth, which the same hostile file pays again.
            let mut seen: BTreeSet<Id> = BTreeSet::new();
            seen.insert(id);
            let mut depth: u64 = 1;
            let mut deformers: u64 = u64::from(placed.get(&id).is_some_and(|(_, is)| *is));
            let mut at = parent;
            if deformers > nesting {
                return Err(nested_too_deep(nesting));
            }
            while at != Id::NONE {
                if seen.contains(&at) {
                    break;
                }
                let Some((above, is_deformer)) = placed.get(&at).copied() else {
                    break;
                };
                seen.insert(at);
                depth += 1;
                if is_deformer {
                    deformers += 1;
                    if deformers > nesting {
                        return Err(nested_too_deep(nesting));
                    }
                }
                if depth > limit {
                    return Err(Rejection::LimitExceeded {
                        limit: LimitKind::TreeDepth,
                        declared: limit,
                        detail: format!("the tree nests deeper than {limit}"),
                    });
                }
                at = above;
            }
        }
        Ok(())
    }

    // -------------------------------------------------- the parameters

    fn parameters(&mut self, object: &[(String, Json)]) -> Result<Vec<Parameter>, Rejection> {
        let Some(value) = self.optional(object, "parameters") else {
            return Ok(Vec::new());
        };
        let items = self.array(value, "parameters")?;
        crate::archive::within(LimitKind::ParameterCount, items.len() as u64, "parameters")?;

        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let fields = self.object(item, "a parameter")?;
            let id = self.identifier(
                self.required(fields, "id", "a parameter")?,
                "a parameter's id",
            )?;
            self.extensions_preserved(id, &[], fields)?;
            self.sweep(id, &[], fields, PARAMETER_KEYS);

            let name = self.text(
                self.required(fields, "name", "a parameter")?,
                "a parameter's name",
            )?;

            let axis_items = self.array(
                self.required(fields, "axes", "a parameter")?,
                "a parameter's axes",
            )?;
            crate::archive::within(
                LimitKind::AxisCount,
                axis_items.len() as u64,
                "a parameter's axes",
            )?;
            let mut axes = Vec::with_capacity(axis_items.len());
            for (n, axis) in axis_items.iter().enumerate() {
                axes.push(self.axis(id, n, axis)?);
            }

            let keypoint_items = self.array(
                self.required(fields, "keypoints", "a parameter")?,
                "a parameter's keypoints",
            )?;
            crate::archive::within(
                LimitKind::KeypointCount,
                keypoint_items.len() as u64,
                "keypoints",
            )?;
            let mut keypoints = Vec::with_capacity(keypoint_items.len());
            for keypoint in keypoint_items {
                keypoints.push(self.keypoint(keypoint)?);
            }

            // Presentation, both of them: an absent order is legal and sorts
            // last, and `mappable` is absent when true, so absent means
            // *offered* — the direction that fails safely.
            let order = match self.optional(fields, "order") {
                Some(value) => Some(self.signed(value, "a parameter's order")?),
                None => None,
            };
            let mappable = self.flag_or(fields, "mappable", true)?;

            self.constructed(Entity::Parameter);
            out.push(Parameter {
                order,
                mappable,
                id,
                name,
                axes,
                keypoints,
            });
        }
        Ok(out)
    }

    fn axis(&mut self, owner: Id, index: usize, value: &Json) -> Result<Axis, Rejection> {
        let fields = self.object(value, "an axis")?;
        let step = index.to_string();
        let path = ["axes", step.as_str()];
        self.extensions_preserved(owner, &path, fields)?;
        self.sweep(owner, &path, fields, AXIS_KEYS);

        let range = self.pair(
            self.required(fields, "range", "an axis")?,
            "an axis's range",
        )?;

        // An absence is **not** the value *unknown*: *unknown* is a decision
        // the rigger declined to make and must be written (`VAL-17`,
        // `VAL-21`). Inferring it from an absence is the error this rule
        // exists to catch, so it is refused at every declared version.
        let polarity = match self.optional(fields, "polarity") {
            Some(value) => {
                let token = self.text(value, "an axis polarity")?;
                self.enumerated(
                    owner,
                    "polarity",
                    &token,
                    &[
                        ("bilateral", AxisPolarity::Bilateral),
                        ("unipolar", AxisPolarity::Unipolar),
                        ("unknown", AxisPolarity::Unknown),
                    ],
                    AxisPolarity::Unfamiliar,
                )
            }
            None => {
                self.violate(
                    Rule::AxisPolarityDeclared,
                    vec![owner],
                    Some("polarity"),
                    String::from("an axis declares no polarity, which is not the value unknown"),
                );
                AxisPolarity::Unknown
            }
        };
        Ok(Axis { range, polarity })
    }

    fn keypoint(&mut self, value: &Json) -> Result<Keypoint, Rejection> {
        let fields = self.object(value, "a keypoint")?;
        let id = self.identifier(
            self.required(fields, "id", "a keypoint")?,
            "a keypoint's id",
        )?;
        self.extensions_preserved(id, &[], fields)?;
        self.sweep(id, &[], fields, KEYPOINT_KEYS);

        let position = self.coordinate_list(
            self.required(fields, "position", "a keypoint")?,
            "a keypoint's position",
            "a keypoint coordinate",
        )?;
        Ok(Keypoint {
            id,
            position,
            neutral: self.flag_or(fields, "neutral", false)?,
        })
    }

    // ---------------------------------------------------- the bindings

    fn bindings(&mut self, object: &[(String, Json)]) -> Result<Vec<Binding>, Rejection> {
        let Some(value) = self.optional(object, "bindings") else {
            return Ok(Vec::new());
        };
        let items = self.array(value, "bindings")?;
        crate::archive::within(LimitKind::BindingCount, items.len() as u64, "bindings")?;

        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let fields = self.object(item, "a binding")?;
            let id =
                self.identifier(self.required(fields, "id", "a binding")?, "a binding's id")?;
            let token = self.text(
                self.required(fields, "kind", "a binding")?,
                "a binding's kind",
            )?;
            // A binding's kind selects the shape of its `values`, so an
            // unfamiliar one yields no values this build can read — and
            // guessing the nearest known kind would silently move geometry by a
            // rule the file never asked for (`UNK-4`). It is therefore opaque
            // material rather than a binding, the same answer a node kind this
            // build does not know gets, and licensed the same way: by the
            // **declared version**, never by recognisability.
            //
            // The whole entry is carried verbatim, so neither the unmarked-member
            // sweep nor the extension walk runs over it — either would write the
            // same bytes back a second time.
            let Some(kind) = (match token.as_str() {
                "transform" => Some(BindingKind::Transform),
                "deformation" => Some(BindingKind::Deformation),
                "opacity" => Some(BindingKind::Opacity),
                "joint" => Some(BindingKind::Joint),
                _ => None,
            }) else {
                if !self.licensed {
                    self.violate(
                        Rule::EnumeratedValueKnown,
                        vec![id],
                        Some("kind"),
                        format!("{token:?} is not a binding kind at this version"),
                    );
                    continue;
                }
                self.constructed(Entity::Binding);
                self.preserved.opaque_bindings.push(OpaqueBinding {
                    id,
                    kind: token,
                    source: item.to_canonical_bytes(),
                });
                continue;
            };

            self.extensions_preserved(id, &[], fields)?;
            self.sweep(id, &[], fields, BINDING_KEYS);

            let values = self.binding_values(id, kind, fields)?;
            let stale = self.flag_or(fields, "stale", false)?;
            if stale {
                self.stale_bindings.push(id);
            }
            // A **conditional member**: whether it belongs here at all is the
            // validator's, which needs the target resolved to know whether it
            // is a cage. The reader's job is the shape — two counts, rows then
            // columns, never their product.
            let grid = match self.optional(fields, "grid") {
                Some(value) => Some(self.grid(value)?),
                None => None,
            };

            self.constructed(Entity::Binding);
            out.push(Binding {
                id,
                kind,
                parameter: self.identifier(
                    self.required(fields, "parameter", "a binding")?,
                    "a binding's parameter",
                )?,
                target: self.identifier(
                    self.required(fields, "target", "a binding")?,
                    "a binding's target",
                )?,
                values,
                stale,
                grid,
            });
        }
        Ok(out)
    }

    /// A cage binding's stored `grid`: the rows and columns it was authored
    /// against, **not their product**.
    ///
    /// Bounded by the same three limits a cage's own resolution is, because the
    /// same multiplication is sized from it — a re-grid that raised one of
    /// these would otherwise be a way past the cage's own check.
    fn grid(&mut self, value: &Json) -> Result<[u64; 2], Rejection> {
        let items = self.array(value, "a binding's grid")?;
        if items.len() != 2 {
            return Err(malformed(String::from(
                "a binding's grid is not a pair of rows and columns",
            )));
        }
        let rows = self.count(&items[0], "a binding's grid rows")?;
        crate::archive::within(LimitKind::CageRowCount, rows, "a binding's grid rows")?;
        let columns = self.count(&items[1], "a binding's grid columns")?;
        crate::archive::within(
            LimitKind::CageColumnCount,
            columns,
            "a binding's grid columns",
        )?;
        crate::archive::within(
            LimitKind::CageGridPointCount,
            rows.saturating_mul(columns),
            "a binding's grid points",
        )?;
        Ok([rows, columns])
    }

    fn binding_values(
        &mut self,
        owner: Id,
        kind: BindingKind,
        fields: &[(String, Json)],
    ) -> Result<BindingValues, Rejection> {
        let items = self.array(
            self.required(fields, "values", "a binding")?,
            "a binding's values",
        )?;
        crate::archive::within(
            LimitKind::KeypointCount,
            items.len() as u64,
            "a binding's values",
        )?;
        match kind {
            BindingKind::Transform => {
                let mut out = Vec::with_capacity(items.len());
                for (n, item) in items.iter().enumerate() {
                    let step = n.to_string();
                    let path = ["values", step.as_str()];
                    let transform = self.object(item, "a binding value")?;
                    self.extensions_preserved(owner, &path, transform)?;
                    self.sweep(owner, &path, transform, TRANSFORM_KEYS);
                    out.push(Transform {
                        translation: match self.optional(transform, "translation") {
                            Some(value) => self.pair(value, "a translation")?,
                            None => [0.0, 0.0],
                        },
                        rotation: self.number_or(transform, "rotation", 0.0)?,
                        scale: match self.optional(transform, "scale") {
                            Some(value) => self.pair(value, "a scale")?,
                            None => [1.0, 1.0],
                        },
                    });
                }
                Ok(BindingValues::Transform(out))
            }
            BindingKind::Deformation => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let offsets = self.array(item, "a keypoint's offsets")?;
                    crate::archive::within(
                        LimitKind::VertexCount,
                        offsets.len() as u64,
                        "a keypoint's offsets",
                    )?;
                    let mut row = Vec::with_capacity(offsets.len());
                    for offset in offsets {
                        row.push(self.pair(offset, "a per-vertex offset")?);
                    }
                    out.push(row);
                }
                Ok(BindingValues::Deformation(out))
            }
            // One opacity per keypoint, each a factor the composition
            // multiplies rather than a value it sums. Whether each is in range
            // is the validator's, as the node's own rest opacity is.
            BindingKind::Opacity => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.number(item, "an opacity binding's value")?);
                }
                Ok(BindingValues::Opacity(out))
            }
            // An angle, and a `length` scale **when the author drives one**.
            // The absence is the whole stored form of *not driven*, so it is
            // read as one rather than defaulted to the identity scale — a
            // length written at `1` and no length at all are different files
            // and the writer must put back what it read (`JNT-3`).
            BindingKind::Joint => {
                let mut out = Vec::with_capacity(items.len());
                for (n, item) in items.iter().enumerate() {
                    let step = n.to_string();
                    let path = ["values", step.as_str()];
                    let drive = self.object(item, "a binding value")?;
                    self.extensions_preserved(owner, &path, drive)?;
                    self.sweep(owner, &path, drive, JOINT_DRIVE_KEYS);
                    out.push(JointDrive {
                        angle: self.number(
                            self.required(drive, "angle", "a joint binding's value")?,
                            "a joint binding's angle",
                        )?,
                        length: match self.optional(drive, "length") {
                            Some(value) => Some(self.number(value, "a joint length scale")?),
                            None => None,
                        },
                    });
                }
                Ok(BindingValues::Joint(out))
            }
        }
    }

    // -------------------------------------------------- the animations

    fn animations(&mut self, object: &[(String, Json)]) -> Result<Vec<Animation>, Rejection> {
        let Some(value) = self.optional(object, "animations") else {
            return Ok(Vec::new());
        };
        let items = self.array(value, "animations")?;
        crate::archive::within(LimitKind::AnimationCount, items.len() as u64, "animations")?;

        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let fields = self.object(item, "an animation")?;
            let id = self.identifier(
                self.required(fields, "id", "an animation")?,
                "an animation's id",
            )?;
            self.extensions_preserved(id, &[], fields)?;
            self.sweep(id, &[], fields, ANIMATION_KEYS);

            let name = self.text(
                self.required(fields, "name", "an animation")?,
                "an animation's name",
            )?;
            let track_items = self.array(
                self.required(fields, "tracks", "an animation")?,
                "an animation's tracks",
            )?;
            crate::archive::within(
                LimitKind::TracksPerAnimation,
                track_items.len() as u64,
                "tracks",
            )?;
            let end_behaviour = self.end_behaviour(id, fields)?;
            let triggers = self.triggers(id, fields)?;

            let mut tracks = Vec::with_capacity(track_items.len());
            for track in track_items {
                self.constructed(Entity::Track);
                tracks.push(self.track(track)?);
            }
            self.constructed(Entity::Animation);
            out.push(Animation {
                id,
                name,
                tracks,
                end_behaviour,
                triggers,
            });
        }
        Ok(out)
    }

    /// What an animation does at its last keyframe.
    ///
    /// **Always written**, because `docs/format.md` states no default for it.
    /// An absence is therefore a rule the reader raises, like every rule about
    /// a member that is simply absent: once parsed there is no inhabitant left
    /// to find.
    fn end_behaviour(
        &mut self,
        owner: Id,
        fields: &[(String, Json)],
    ) -> Result<EndBehaviour, Rejection> {
        let Some(value) = self.optional(fields, "end_behaviour") else {
            self.violate(
                Rule::EndBehaviourDeclared,
                vec![owner],
                Some("end_behaviour"),
                String::from(
                    "an animation declares no end behaviour, for which no default is stated",
                ),
            );
            // The file is already refused. This stands in for a value the file
            // never gave, and is deliberately **not** one of the three the
            // format defines: a test passing against an invented `loop` would
            // be testing nothing.
            return Ok(EndBehaviour::Unfamiliar(String::new()));
        };
        let token = self.text(value, "an end behaviour")?;
        Ok(self.enumerated(
            owner,
            "end_behaviour",
            &token,
            &[
                ("loop", EndBehaviour::Loop),
                ("hold", EndBehaviour::Hold),
                ("release", EndBehaviour::Release),
            ],
            EndBehaviour::Unfamiliar,
        ))
    }

    /// The scene events one animation waits for.
    ///
    /// Each entry carries the event name and nothing else; anything beside it
    /// is unmarked data like any other member, which is the shape that keeps a
    /// trigger from growing a condition or a target
    /// ([I1](../../../docs/invariants.md)).
    ///
    /// **Read in the order the file carries, like every other collection.**
    /// Canonical order — by event name — is [`crate::save`]'s to establish, so
    /// that a `Puppet` built in memory and never read from a file saves to the
    /// same bytes as one that was. A preserved member's path therefore names
    /// the trigger's position *in the file*, and the writer moves it with the
    /// trigger when it sorts.
    fn triggers(
        &mut self,
        owner: Id,
        fields: &[(String, Json)],
    ) -> Result<Vec<Trigger>, Rejection> {
        let Some(value) = self.optional(fields, "triggers") else {
            return Ok(Vec::new());
        };
        let items = self.array(value, "an animation's triggers")?;
        crate::archive::within(
            LimitKind::TriggersPerAnimation,
            items.len() as u64,
            "triggers",
        )?;

        let mut out = Vec::with_capacity(items.len());
        for (at, item) in items.iter().enumerate() {
            let entry = self.object(item, "a trigger")?;
            let event = self.text(
                self.required(entry, "event", "a trigger")?,
                "a trigger's event",
            )?;
            let step = at.to_string();
            let path = ["triggers", step.as_str()];
            self.extensions_preserved(owner, &path, entry)?;
            self.sweep(owner, &path, entry, TRIGGER_KEYS);
            out.push(Trigger { event });
        }
        Ok(out)
    }

    fn track(&mut self, value: &Json) -> Result<Track, Rejection> {
        let fields = self.object(value, "a track")?;
        let id = self.identifier(self.required(fields, "id", "a track")?, "a track's id")?;
        self.extensions_preserved(id, &[], fields)?;
        self.sweep(id, &[], fields, TRACK_KEYS);

        let keyframe_items = self.array(
            self.required(fields, "keyframes", "a track")?,
            "a track's keyframes",
        )?;
        crate::archive::within(
            LimitKind::KeyframesPerTrack,
            keyframe_items.len() as u64,
            "keyframes",
        )?;
        // The aggregate, over the whole puppet rather than over this track:
        // charged **before** the collection is allocated, which is what
        // `LIM-2`'s *before allocating* means for a count that only a running
        // total can reach.
        self.keyframes_seen = self
            .keyframes_seen
            .saturating_add(keyframe_items.len() as u64);
        crate::archive::within(
            LimitKind::TotalKeyframeCount,
            self.keyframes_seen,
            "keyframes over the whole puppet",
        )?;
        let mut keyframes = Vec::with_capacity(keyframe_items.len());
        for (n, keyframe) in keyframe_items.iter().enumerate() {
            let frame = self.object(keyframe, "a keyframe")?;
            let step = n.to_string();
            let path = ["keyframes", step.as_str()];
            self.extensions_preserved(id, &path, frame)?;
            self.sweep(id, &path, frame, KEYFRAME_KEYS);

            let coordinate_values = self.coordinate_list(
                self.required(frame, "value", "a keyframe")?,
                "a keyframe's value",
                "a keyframe coordinate",
            )?;
            // The mode of the segment this keyframe **opens**. Linear is the
            // absent form, and is also accepted spelled out — the reader
            // accepts more than the writer emits.
            let interpolation = match self.optional(frame, "interpolation") {
                Some(value) => {
                    let token = self.text(value, "an interpolation mode")?;
                    self.enumerated(
                        id,
                        "interpolation",
                        &token,
                        &[
                            ("linear", Interpolation::Linear),
                            ("stepped", Interpolation::Stepped),
                            ("inverse_stepped", Interpolation::InverseStepped),
                            ("bezier", Interpolation::Bezier),
                        ],
                        Interpolation::Unfamiliar,
                    )
                }
                None => Interpolation::Linear,
            };
            let control_points = self.control_points(id, &path, frame)?;

            keyframes.push(Keyframe {
                interpolation,
                control_points,
                time: self.number(
                    self.required(frame, "time", "a keyframe")?,
                    "a keyframe's time",
                )?,
                value: coordinate_values,
            });
        }

        Ok(Track {
            id,
            parameter: self.identifier(
                self.required(fields, "parameter", "a track")?,
                "a track's parameter",
            )?,
            blend_in_duration: self.number_or(fields, "blend_in_duration", 0.0)?,
            blend_out_duration: self.number_or(fields, "blend_out_duration", 0.0)?,
            keyframes,
        })
    }

    /// The two control points a Bézier segment's cubic passes through.
    ///
    /// **Exactly two is a type invariant** — the field is
    /// `Option<[ControlPoint; 2]>` — so a file carrying any other count is
    /// malformed rather than invalid: there is no inhabitant for the validator
    /// to be given. Whether a mode that needs them arrived without them is a
    /// rule and is [`crate::validate`]'s
    /// ([`Rule::BezierSegmentCarriesControlPoints`]).
    fn control_points(
        &mut self,
        owner: Id,
        keyframe: &[&str],
        frame: &[(String, Json)],
    ) -> Result<Option<[ControlPoint; 2]>, Rejection> {
        let Some(value) = self.optional(frame, "control_points") else {
            return Ok(None);
        };
        let items = self.array(value, "a segment's control points")?;
        if items.len() != 2 {
            return Err(malformed(format!(
                "a Bézier segment carries {} control points, not two",
                items.len()
            )));
        }
        let mut out: Vec<ControlPoint> = Vec::with_capacity(2);
        for (at, item) in items.iter().enumerate() {
            let fields = self.object(item, "a control point")?;
            let step = at.to_string();
            let mut path = keyframe.to_vec();
            path.push("control_points");
            path.push(step.as_str());
            self.extensions_preserved(owner, &path, fields)?;
            self.sweep(owner, &path, fields, CONTROL_POINT_KEYS);

            let held = self.coordinate_list(
                self.required(fields, "value", "a control point")?,
                "a control point's value",
                "a control point coordinate",
            )?;
            out.push(ControlPoint {
                time: self.number(
                    self.required(fields, "time", "a control point")?,
                    "a control point's time",
                )?,
                value: held,
            });
        }
        let mut drain = out.into_iter();
        let first = drain.next().expect("two control points");
        let second = drain.next().expect("two control points");
        Ok(Some([first, second]))
    }

    // ---------------------------------------------- the channel mappings

    fn channel_mappings(
        &mut self,
        object: &[(String, Json)],
    ) -> Result<Vec<ChannelMapping>, Rejection> {
        let Some(value) = self.optional(object, "channel_mappings") else {
            return Ok(Vec::new());
        };
        let items = self.array(value, "channel_mappings")?;
        crate::archive::within(
            LimitKind::ChannelMappingCount,
            items.len() as u64,
            "channel mappings",
        )?;

        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let fields = self.object(item, "a channel mapping")?;
            let id = self.identifier(
                self.required(fields, "id", "a channel mapping")?,
                "a channel mapping's id",
            )?;
            self.extensions_preserved(id, &[], fields)?;
            self.sweep(id, &[], fields, MAPPING_KEYS);

            // One channel and one response curve **per axis** of the parameter
            // this mapping feeds, which is the shape a physics node's
            // `output_source` and `output_scale` already take. Both lists are
            // bounded here by [`LimitKind::AxisCount`], for the reason those
            // are: the allocation is sized from the file, before any parameter
            // is resolved, and the rule that makes the two agree with the
            // parameter is the validator's ([`Rule::OneEntryPerAxis`]).
            let channel_items = self.array(
                self.required(fields, "channel", "a channel mapping")?,
                "a channel mapping's channels",
            )?;
            crate::archive::within(
                LimitKind::AxisCount,
                channel_items.len() as u64,
                "a channel mapping's channels",
            )?;
            let mut channels = Vec::with_capacity(channel_items.len());
            for name in channel_items {
                channels.push(self.text(name, "a channel name")?);
            }

            let curve_items = self.array(
                self.required(fields, "response_curve", "a channel mapping")?,
                "a channel mapping's response curves",
            )?;
            crate::archive::within(
                LimitKind::AxisCount,
                curve_items.len() as u64,
                "a channel mapping's response curves",
            )?;
            let mut curves = Vec::with_capacity(curve_items.len());
            for (axis, curve) in curve_items.iter().enumerate() {
                let curve_fields = self.object(curve, "a response curve")?;
                let step = axis.to_string();
                let path = ["response_curve", step.as_str()];
                self.extensions_preserved(id, &path, curve_fields)?;
                self.sweep(id, &path, curve_fields, CURVE_KEYS);
                let point_items = self.array(
                    self.required(curve_fields, "points", "a response curve")?,
                    "a response curve's points",
                )?;
                crate::archive::within(
                    LimitKind::ResponseCurvePoints,
                    point_items.len() as u64,
                    "response curve points",
                )?;
                let mut points = Vec::with_capacity(point_items.len());
                for point in point_items {
                    points.push(self.pair(point, "a response curve point")?);
                }
                curves.push(ResponseCurve { points });
            }

            out.push(ChannelMapping {
                id,
                // A channel is named, not identified: it is supplied by a
                // source the puppet has never met ([I3]).
                channel: channels,
                parameter: self.identifier(
                    self.required(fields, "parameter", "a channel mapping")?,
                    "a mapping's parameter",
                )?,
                source: match self.optional(fields, "source") {
                    Some(value) => self.text(value, "a source name")?,
                    None => String::new(),
                },
                response_curve: curves,
            });
        }
        Ok(out)
    }

    // ---------------------------------------------------- the textures

    fn textures(&mut self, object: &[(String, Json)]) -> Result<Vec<TextureRecord>, Rejection> {
        let Some(value) = self.optional(object, "textures") else {
            return Ok(Vec::new());
        };
        let items = self.array(value, "textures")?;
        crate::archive::within(LimitKind::TextureCount, items.len() as u64, "textures")?;

        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let fields = self.object(item, "a texture")?;
            let id =
                self.identifier(self.required(fields, "id", "a texture")?, "a texture's id")?;
            self.extensions_preserved(id, &[], fields)?;
            self.sweep(id, &[], fields, TEXTURE_KEYS);

            let crop_items = self.array(
                self.required(fields, "crop", "a texture")?,
                "a texture's crop",
            )?;
            if crop_items.len() != 4 {
                return Err(malformed("a crop rectangle is not four numbers"));
            }
            let mut crop = [0u32; 4];
            for (slot, found) in crop.iter_mut().zip(crop_items) {
                let pixels = found
                    .as_u64()
                    .ok_or_else(|| malformed("a crop rectangle is not in whole pixels"))?;
                crate::archive::within(LimitKind::TextureDimension, pixels, "a crop rectangle")?;
                *slot = u32::try_from(pixels)
                    .map_err(|_| malformed("a crop rectangle does not fit a pixel count"))?;
            }

            self.constructed(Entity::Texture);
            out.push(TextureRecord {
                id,
                name: self.text(
                    self.required(fields, "name", "a texture")?,
                    "a texture's name",
                )?,
                authored_size: self.dimensions(
                    self.required(fields, "authored_size", "a texture")?,
                    "an authored size",
                )?,
                crop,
                // Filled from the archive once the record says which payload
                // belongs to it.
                payload: Vec::new(),
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::version::FormatVersion;

    /// A puppet of `depth` nodes in one chain, every second one of a kind this
    /// build has never heard of.
    fn alternating_chain(depth: u64) -> Json {
        let mut nodes = Vec::new();
        for step in 0..depth {
            let id = 2 + step;
            let parent = if step == 0 { 0 } else { id - 1 };
            let kind = if step % 2 == 1 { "warp" } else { "composite" };
            nodes.push(format!(
                r#"{{"id":{id},"parent":{parent},"name":"n{id}","kind":"{kind}",
                     "transform":{{"translation":[0,0],"rotation":0,"scale":[1,1]}}}}"#
            ));
        }
        let text = format!(
            r#"{{"id":1,"name":"deep","high_water_mark":100000,"root":2,"nodes":[{}]}}"#,
            nodes.join(",")
        );
        crate::json::parse(text.as_bytes()).expect("the test document parses")
    }

    /// A puppet at the declared entry and depth limits, arranged so that every
    /// ancestor walk is as long as the tree allows and every parent lookup is
    /// as far from where the walk started as the stored order allows.
    ///
    /// The spine is stored **after** the leaves hanging from its foot, which is
    /// what a scan-per-step pays for: each of the leaves climbs the whole spine
    /// and each step runs to the end of the array.
    fn hostile_tree(entries: u64, depth: u64) -> Json {
        let transform = r#""transform":{"translation":[0,0],"rotation":0,"scale":[1,1]}"#;
        let spine_at = |step: u64| 500_000 + step;
        // The root and one leaf are two of the depth; the spine is the rest,
        // so the deepest entry sits exactly **at** the limit.
        let spine = depth - 2;
        let mut nodes = Vec::new();
        for leaf in 0..entries.saturating_sub(spine + 1) {
            let id = 1000 + leaf;
            let parent = spine_at(spine - 1);
            nodes.push(format!(
                r#"{{"id":{id},"parent":{parent},"name":"l","kind":"composite",{transform}}}"#
            ));
        }
        for step in 0..spine {
            let id = spine_at(step);
            let parent = if step == 0 { 1 } else { spine_at(step - 1) };
            nodes.push(format!(
                r#"{{"id":{id},"parent":{parent},"name":"s","kind":"composite",{transform}}}"#
            ));
        }
        nodes.push(format!(
            r#"{{"id":1,"parent":0,"name":"root","kind":"composite",{transform}}}"#
        ));
        let text = format!(
            r#"{{"id":2,"name":"hostile","high_water_mark":1000000,"root":1,"nodes":[{}]}}"#,
            nodes.join(",")
        );
        crate::json::parse(text.as_bytes()).expect("the test document parses")
    }

    /// **A small file inside every declared limit is refused or accepted
    /// quickly.** This module's whole purpose is to stop a small file costing a
    /// long time, so a walk whose cost grows with the product of the entry
    /// count and the tree's depth *and* the entry count again is a hole in the
    /// thing itself — and the **stored array's order is the lever**, which is
    /// free for a stranger's writer to choose.
    ///
    /// Timed, because the quantity is wall clock and no structural assertion
    /// expresses it. The bound is several times what the indexed walk costs on
    /// an unoptimised build and is comfortably **under** what the
    /// scan-per-step walk it replaced cost on the very same build and file, so
    /// a regression to that shape fails here rather than slipping under it.
    #[test]
    fn a_file_inside_every_limit_is_decided_quickly() {
        let entries = crate::limits::declared_limit(LimitKind::NodeCount).expect("a figure");
        let depth = crate::limits::declared_limit(LimitKind::TreeDepth).expect("a figure");
        let document = hostile_tree(entries, depth);

        let started = std::time::Instant::now();
        decode(&document, FormatVersion::CURRENT).expect("the file is inside every limit");
        let elapsed = started.elapsed();
        assert!(
            elapsed < std::time::Duration::from_secs(3),
            "a {entries}-entry tree {depth} deep took {elapsed:?} to decode, which is \
             a small file costing a long time"
        );
    }

    /// The depth limit is walked over the **whole stored tree**, the entries of
    /// an unfamiliar kind included.
    ///
    /// A walk that stopped at one would read a tree alternating opaque and
    /// typed entries as a shallow one, and a stranger's file could nest past
    /// the limit by naming every second node a kind we have never heard of —
    /// the entries are still there and still cost what the limit bounds.
    #[test]
    fn the_depth_limit_counts_through_a_node_of_an_unfamiliar_kind() {
        let later = FormatVersion {
            major: FormatVersion::CURRENT.major,
            minor: FormatVersion::CURRENT.minor + 1,
        };
        let limit = crate::limits::declared_limit(LimitKind::TreeDepth).expect("a figure");

        let Err(refused) = decode(&alternating_chain(limit + 1), later) else {
            panic!("a tree past the depth limit is refused");
        };
        assert!(
            matches!(
                refused,
                Rejection::LimitExceeded {
                    limit: LimitKind::TreeDepth,
                    ..
                }
            ),
            "{refused:?}"
        );

        decode(&alternating_chain(limit), later)
            .expect("and one at the limit is not — the fixture must sit just over");
    }

    /// A chain of `cages` nested cages with one leaf composite beneath.
    fn nested_cages(cages: u64) -> Json {
        let mut nodes = Vec::new();
        for step in 0..cages {
            let id = 2 + step;
            let parent = if step == 0 { 0 } else { id - 1 };
            nodes.push(format!(
                r#"{{"id":{id},"parent":{parent},"name":"c{id}","kind":"cage",
                     "rows":2,"columns":2,"extent":[8,8],
                     "transform":{{"translation":[0,0],"rotation":0,"scale":[1,1]}}}}"#
            ));
        }
        let text = format!(
            r#"{{"id":1,"name":"nested","high_water_mark":100000,"root":2,"nodes":[{}]}}"#,
            nodes.join(",")
        );
        crate::json::parse(text.as_bytes()).expect("the test document parses")
    }

    /// Deformers nested past their own cap are refused by **that** cap, well
    /// before the tree depth limit the same walk enforces.
    ///
    /// The two limits read one ancestor chain and the deformer one is the
    /// tighter, so a stack of cages one past it must name the deformer limit —
    /// a refusal naming `TreeDepth` would mean the nesting cap never fires at
    /// all, and `deformer-nesting-over-limit` would be a fixture for a rule
    /// that is not there.
    #[test]
    fn deformers_nested_past_their_cap_are_refused_by_that_cap() {
        let limit = crate::limits::declared_limit(LimitKind::DeformerNestingDepth).expect("figure");
        let depth = crate::limits::declared_limit(LimitKind::TreeDepth).expect("a figure");
        assert!(limit < depth, "or this test proves nothing");

        let Err(refused) = decode(&nested_cages(limit + 1), FormatVersion::CURRENT) else {
            panic!("deformers past the nesting cap are refused");
        };
        assert!(
            matches!(
                refused,
                Rejection::LimitExceeded {
                    limit: LimitKind::DeformerNestingDepth,
                    ..
                }
            ),
            "{refused:?}"
        );

        decode(&nested_cages(limit), FormatVersion::CURRENT)
            .expect("and a stack at the cap is not — the fixture must sit just over");
    }

    /// A **composite root** with a flat fan of cages beneath it: the shape no
    /// charge over *passes* can see, because nothing is beneath a deformer.
    ///
    /// `square` cages at `side` by `side`, then one cage per entry of `extra`.
    /// Built by pushing rather than from a repeated `vec!`, because
    /// `scripts/allocation-bounded.sh` reads this file and cannot tell a length
    /// taken from the limit table from one taken from a file.
    fn flat_cages(square: u64, side: u64, extra: &[(u64, u64)]) -> Json {
        let mut nodes = vec![
            r#"{"id":2,"parent":0,"name":"root","kind":"composite",
                 "transform":{"translation":[0,0],"rotation":0,"scale":[1,1]}}"#
                .to_string(),
        ];
        let mut grids: Vec<(u64, u64)> = Vec::new();
        for _ in 0..square {
            grids.push((side, side));
        }
        grids.extend_from_slice(extra);
        for (step, (rows, columns)) in grids.iter().enumerate() {
            let id = 3 + step as u64;
            nodes.push(format!(
                r#"{{"id":{id},"parent":2,"name":"c{id}","kind":"cage",
                     "rows":{rows},"columns":{columns},"extent":[8,8],
                     "transform":{{"translation":[0,0],"rotation":0,"scale":[1,1]}}}}"#
            ));
        }
        let text = format!(
            r#"{{"id":1,"name":"flat","high_water_mark":100000,"root":2,"nodes":[{}]}}"#,
            nodes.join(",")
        );
        crate::json::parse(text.as_bytes()).expect("the test document parses")
    }

    /// The per-cage figures and the puppet-wide one, over the same fan: every
    /// cage clears its own product limit and the puppet does not clear the
    /// aggregate.
    ///
    /// The fan is deliberately **flat**. A nested one would be charged install
    /// work and derived influence as well, and a refusal could then be either
    /// of those — which is the just-over fixture testing somebody else's rule.
    #[test]
    fn a_flat_fan_of_cages_is_refused_by_the_puppet_wide_aggregate() {
        let per_cage =
            crate::limits::declared_limit(LimitKind::CageGridPointCount).expect("figure");
        let aggregate =
            crate::limits::declared_limit(LimitKind::TotalCageGridPointCount).expect("figure");
        let side = per_cage.isqrt();
        assert_eq!(
            side * side,
            per_cage,
            "the per-cage figure is a square, or this fan cannot be built out of \
             cages that each sit exactly on it"
        );
        assert_eq!(
            aggregate % per_cage,
            0,
            "the aggregate is a whole number of maximal cages, or the fan cannot \
             land exactly on it"
        );

        let full = aggregate / per_cage;
        decode(&flat_cages(full, side, &[]), FormatVersion::CURRENT)
            .expect("a fan summing to exactly the figure loads");

        // One 2×2 cage more: the smallest the format admits
        // (`cage-resolution-at-least-two`), so this is as *just* over as a
        // limit on a product of two stored counts can be made.
        let Err(refused) = decode(&flat_cages(full, side, &[(2, 2)]), FormatVersion::CURRENT)
        else {
            panic!("four points more than the aggregate is refused");
        };
        assert!(
            matches!(
                refused,
                Rejection::LimitExceeded {
                    limit: LimitKind::TotalCageGridPointCount,
                    ..
                }
            ),
            "{refused:?}"
        );
    }

    /// One cage past the **per-cage** product is refused by that figure and not
    /// by the aggregate standing behind it.
    ///
    /// The two read the same two numbers and the per-cage one is the tighter,
    /// so a file over both must name it — otherwise `rigged:cage-grid-over-limit`
    /// stops testing the product check it exists for.
    #[test]
    fn one_oversized_cage_is_refused_by_the_per_cage_product_not_the_aggregate() {
        let per_cage =
            crate::limits::declared_limit(LimitKind::CageGridPointCount).expect("figure");
        let side = per_cage.isqrt();
        let Err(refused) = decode(
            &flat_cages(0, side, &[(side + 1, side)]),
            FormatVersion::CURRENT,
        ) else {
            panic!("a cage past its own product is refused");
        };
        assert!(
            matches!(
                refused,
                Rejection::LimitExceeded {
                    limit: LimitKind::CageGridPointCount,
                    ..
                }
            ),
            "{refused:?}"
        );
    }

    /// A flat fan charges **zero** install work and zero derived influence,
    /// which is why neither of those limits could ever have caught it.
    ///
    /// Both are charges over *passes* — a point beneath a deformer — and a
    /// composite root has no deformer above anything. The assertion is what
    /// makes `cage-grid-points-over-aggregate`'s *refused by its own limit*
    /// a statement about the shape rather than about one file's size.
    #[test]
    fn a_flat_fan_charges_nothing_under_either_pass_based_limit() {
        let per_cage =
            crate::limits::declared_limit(LimitKind::CageGridPointCount).expect("figure");
        let side = per_cage.isqrt();
        let decoded = decode(&flat_cages(8, side, &[]), FormatVersion::CURRENT)
            .expect("eight maximal cages are well inside the aggregate");
        let nodes = &decoded.puppet.nodes;
        assert_eq!(
            crate::install_work::charge(nodes, &[], &[], &[]),
            0,
            "nothing is beneath a deformer, so no pass is charged"
        );
        assert_eq!(crate::derived_influence::charge(nodes, &[]), 0);
    }

    /// An entry of an unfamiliar kind is **not** counted as a deformer, so a
    /// tree alternating cages with unknown kinds is charged for the cages only.
    ///
    /// It may well be a deformer at the version that wrote it. This build
    /// derives nothing for it, so counting it would refuse a file for work
    /// nobody does — the mirror of the depth walk, which counts the entry
    /// because the entry is there.
    #[test]
    fn an_unfamiliar_kind_does_not_count_against_the_deformer_cap() {
        let later = FormatVersion {
            major: FormatVersion::CURRENT.major,
            minor: FormatVersion::CURRENT.minor + 1,
        };
        let limit = crate::limits::declared_limit(LimitKind::DeformerNestingDepth).expect("figure");

        let mut nodes = Vec::new();
        for step in 0..(limit * 2) {
            let id = 2 + step;
            let parent = if step == 0 { 0 } else { id - 1 };
            let body = if step % 2 == 1 {
                r#""kind":"warp_deformer""#.to_string()
            } else {
                r#""kind":"cage","rows":2,"columns":2,"extent":[8,8]"#.to_string()
            };
            nodes.push(format!(
                r#"{{"id":{id},"parent":{parent},"name":"n{id}",{body},
                     "transform":{{"translation":[0,0],"rotation":0,"scale":[1,1]}}}}"#
            ));
        }
        let text = format!(
            r#"{{"id":1,"name":"mixed","high_water_mark":100000,"root":2,"nodes":[{}]}}"#,
            nodes.join(",")
        );
        let doc = crate::json::parse(text.as_bytes()).expect("the test document parses");
        decode(&doc, later).expect("only the cages count, and there are exactly the cap of them");
    }
}
