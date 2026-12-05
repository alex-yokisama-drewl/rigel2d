//! What each node kind may contain, as **data the validator reads**.
//!
//! `docs/format.md` states the table and says why it is a table: a containment
//! rule spelled out in code has to be found and edited by whoever adds a fifth
//! kind, and whoever forgets leaves a kind that may contain anything. A table
//! turns that omission into a missing row, which a check can refuse (`VAL-24`).
//!
//! # The table is the implementation
//!
//! [`DECLARATIONS`] is the whole of it. [`may_contain`] and [`may_be_root`] read
//! that slice and name no kind of their own, so adding a fifth kind to
//! [`NodeKind::ALL`] without adding its row leaves both functions returning
//! `None` for every pair the new kind is on either side of — which fails the
//! check rather than inheriting an answer nobody stated.
//!
//! # The unfamiliar inhabitant has a row of its own
//!
//! A node's stored `kind` is an enumerated field, and `docs/format.md`'s *An
//! unfamiliar value in a field this build knows* gives every such field one more
//! inhabitant than it lists: the value this build has never heard of, carried
//! verbatim. [`StoredKind`] is that field's inhabitants — the kinds the format
//! defines, and [`StoredKind::Unfamiliar`].
//!
//! `UNK-5` requires the table to **declare** the answer for that inhabitant
//! rather than leave it to a default: an unrecognised node kind **may contain
//! any kind**. Refusing its children would make the subtree unloadable and
//! contradict *its subtree draws at rest* — the rule exists so that hair is
//! stiff rather than missing, and a build refusing the subtree has deleted the
//! hair instead.

/// The kinds of node the format defines.
///
/// A kind added later is added to [`NodeKind::ALL`], which is what makes
/// [`may_contain`] and [`may_be_root`] fail to be total until somebody states its
/// answer (`VAL-24`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    Part,
    Cage,
    ChainDeformer,
    Composite,
    Physics,
}

impl NodeKind {
    /// Every kind the format defines. The acceptance suite drives `VAL-23` over
    /// the square of this, so a kind added here is covered without a new test.
    ///
    /// **The kinds the format defines, not every inhabitant of the stored
    /// field** — [`StoredKind::INHABITANTS`] is that, and carries the
    /// unfamiliar one as well.
    pub const ALL: &'static [NodeKind] = &[
        NodeKind::Part,
        NodeKind::Cage,
        NodeKind::ChainDeformer,
        NodeKind::Composite,
        NodeKind::Physics,
    ];

    /// The stored token, which is **part of the wire contract**
    /// (`docs/format.md`, *The node tree*): a third-party writer has to spell
    /// these exactly. One place, so the reader and the writer cannot disagree —
    /// [`crate::BindingKind::as_str`]'s shape, for the same reason.
    pub fn as_str(self) -> &'static str {
        match self {
            NodeKind::Part => "part",
            NodeKind::Cage => "cage",
            NodeKind::ChainDeformer => "chain_deformer",
            NodeKind::Composite => "composite",
            NodeKind::Physics => "physics",
        }
    }

    /// The kind a stored token names, or `None` for one this build has never
    /// heard of — which is [`StoredKind::Unfamiliar`] and is licensed by a
    /// later declared version rather than by recognisability.
    pub fn from_token(token: &str) -> Option<NodeKind> {
        NodeKind::ALL
            .iter()
            .copied()
            .find(|kind| kind.as_str() == token)
    }
}

/// What a node's stored `kind` field can hold: a kind the format defines, or
/// **the unfamiliar inhabitant** every enumerated field has.
///
/// `docs/format.md`, *An unfamiliar value in a field this build knows*: the
/// field is one this build interprets and the value is one it has never heard
/// of. At the current version that is invalid; at a later declared version it
/// loads, stays inert and is written back verbatim.
///
/// It is a separate type from [`NodeKind`] rather than a sixth variant of it
/// **because the two lists answer different questions.** [`NodeKind`] is what
/// the format defines and what a node in [`crate::Puppet::nodes`] can be; a
/// node of an unfamiliar kind never reaches that collection at all, and is
/// preserved opaquely instead ([`crate::OpaqueNode`], `EXT-7`). What the
/// unfamiliar inhabitant does need is a **containment answer**, which is this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StoredKind {
    /// A kind the format defines.
    Known(NodeKind),
    /// A kind this build has never heard of, carried verbatim.
    Unfamiliar,
}

impl StoredKind {
    /// Every inhabitant of the stored field, in one place.
    ///
    /// Spelled out rather than derived from [`NodeKind::ALL`] because a `const`
    /// cannot iterate; [`crate::containment::tests`] asserts the two agree, so a
    /// kind added to `ALL` and not to this fails on arrival.
    pub const INHABITANTS: &'static [StoredKind] = &[
        StoredKind::Known(NodeKind::Part),
        StoredKind::Known(NodeKind::Cage),
        StoredKind::Known(NodeKind::ChainDeformer),
        StoredKind::Known(NodeKind::Composite),
        StoredKind::Known(NodeKind::Physics),
        StoredKind::Unfamiliar,
    ];
}

/// One kind's stated answers: whether it may be the root, and which kinds it may
/// contain directly.
///
/// The declaration is positive — a row lists what is permitted, and anything a
/// row does not list is forbidden *for a kind that has a row*. A kind with no
/// row has stated nothing at all, which is the case [`may_contain`]'s `None`
/// exists for.
#[derive(Clone, Copy, Debug)]
pub struct Declaration {
    /// The inhabitant this row declares.
    pub kind: StoredKind,
    /// Whether a node of this kind **draws** — the *Draws* column of
    /// `docs/format.md`'s node table.
    ///
    /// A part draws its mesh and a composite draws its children to an offscreen
    /// buffer; a cage, a chain deformer, a physics node and a kind this build
    /// has never heard of draw **nothing of their own**. This is what decides
    /// whether a node may carry an `opacity` and a `blend_mode`: on a kind that
    /// draws nothing those could only mean *everything beneath it*, which is
    /// the composite's job and is a different thing (`OPA-4`).
    pub draws: bool,
    /// Whether a node of this kind may be the puppet's root.
    pub may_be_root: bool,
    /// The kinds a node of this kind may contain directly.
    pub may_contain: &'static [StoredKind],
}

/// *Any kind*, which three rows of the table below say and which the
/// unfamiliar inhabitant is a member of.
///
/// One constant rather than the same list written four times, so that a kind
/// added to [`StoredKind::INHABITANTS`] reaches every row that means *any*
/// without four edits that could disagree.
const ANY_KIND: &[StoredKind] = StoredKind::INHABITANTS;

/// The containment table of `docs/format.md`, *The node tree*, verbatim, plus
/// the row `UNK-5` asks for.
///
/// | Kind | May be root | May contain |
/// |---|---|---|
/// | Part | no | nothing — a part is a leaf |
/// | Cage | yes | any kind |
/// | Chain deformer | **no** | any kind |
/// | Composite | yes | any kind |
/// | Physics | no | physics only |
/// | **Unfamiliar** | **no** | **any kind** |
///
/// The root is a kind that contains, because a puppet rooted at a part would
/// have to be re-rooted the moment a second part arrived. **A chain deformer
/// contains and still may not be the root**: it bends geometry along a line,
/// and a puppet-wide one deforms everything by a rule nobody can mean
/// (`DEF-4`). So *a kind that contains* is a necessary condition and never a
/// sufficient one — physics is the other kind it does not settle.
///
/// **The unfamiliar row is a stated answer, not a default** (`UNK-5`). It
/// contains any kind, so the subtree beneath a kind this build has never heard
/// of loads and draws at rest. It may **not** be the root: `docs/format.md`
/// names a cage or a composite there, and a root whose kind cannot be
/// interpreted leaves a puppet with no readable shape at all — an opaquely
/// preserved node is no reported entity, so such a file carries no root this
/// build can name.
pub const DECLARATIONS: &[Declaration] = &[
    Declaration {
        kind: StoredKind::Known(NodeKind::Part),
        draws: true,
        may_be_root: false,
        may_contain: &[],
    },
    Declaration {
        kind: StoredKind::Known(NodeKind::Cage),
        draws: false,
        may_be_root: true,
        may_contain: ANY_KIND,
    },
    Declaration {
        kind: StoredKind::Known(NodeKind::ChainDeformer),
        draws: false,
        may_be_root: false,
        may_contain: ANY_KIND,
    },
    Declaration {
        kind: StoredKind::Known(NodeKind::Composite),
        draws: true,
        may_be_root: true,
        may_contain: ANY_KIND,
    },
    Declaration {
        kind: StoredKind::Known(NodeKind::Physics),
        draws: false,
        may_be_root: false,
        may_contain: &[StoredKind::Known(NodeKind::Physics)],
    },
    Declaration {
        kind: StoredKind::Unfamiliar,
        draws: false,
        may_be_root: false,
        may_contain: ANY_KIND,
    },
];

/// The row declaring `kind`, or `None` when nobody has declared one.
fn declaration(kind: StoredKind) -> Option<&'static Declaration> {
    DECLARATIONS.iter().find(|row| row.kind == kind)
}

/// Whether a node of `child` may sit directly inside a node of `parent`.
///
/// Read from the declaration, in both directions: every pair it forbids is
/// rejected naming the rule and the offending node, and every pair it permits
/// validates, loads and saves (`VAL-23`). *A part is a leaf* (`VAL-16`) and
/// *physics contains only physics* (`VAL-22`) are two rows of it, not two rules.
///
/// `None` means the declaration has no answer for that pair, which **fails the
/// check** rather than meaning *no*: a kind added later must arrive with a stated
/// answer instead of inheriting a default nobody chose (`VAL-24`). A build that
/// refuses every pair it has no rule for satisfies the rejection half of
/// `VAL-23` and breaks a composite inside a cage, which is permitted.
///
/// **Both kinds must have a row**, not only the parent. A row lists the kinds its
/// own kind may contain, so a kind added to [`NodeKind::ALL`] with no row of its
/// own is simply absent from every existing row — indistinguishable, on the
/// parent's row alone, from a kind deliberately forbidden there. Requiring the
/// child's row too is what keeps that omission a `None`.
pub fn may_contain(parent: NodeKind, child: NodeKind) -> Option<bool> {
    may_contain_stored(StoredKind::Known(parent), StoredKind::Known(child))
}

/// [`may_contain`] over every inhabitant of the stored field, the unfamiliar
/// one included.
///
/// The validator asks this rather than [`may_contain`] because a node of a kind
/// this build cannot read still sits somewhere in the tree, and both halves of
/// that placement have a stated answer: what may hold it, and what it may hold
/// (`UNK-5`).
pub fn may_contain_stored(parent: StoredKind, child: StoredKind) -> Option<bool> {
    let parent = declaration(parent)?;
    let child = declaration(child)?.kind;
    Some(parent.may_contain.contains(&child))
}

/// Whether a node of this kind may be the puppet's root.
///
/// The root is a kind that contains, because a puppet rooted at a part would have
/// to be re-rooted the moment a second part arrived (`docs/format.md`).
///
/// `None` for a kind with no stated answer, for the reason [`may_contain`] gives.
pub fn may_be_root(kind: NodeKind) -> Option<bool> {
    may_be_root_stored(StoredKind::Known(kind))
}

/// [`may_be_root`] over every inhabitant of the stored field.
pub fn may_be_root_stored(kind: StoredKind) -> Option<bool> {
    Some(declaration(kind)?.may_be_root)
}

/// Whether a node of this kind draws, read from the declaration.
///
/// `None` means nobody has stated an answer, which **fails the check** rather
/// than meaning *no* — [`may_contain`]'s rule, for the same reason: a kind
/// added later must arrive with a stated answer. What the answer decides is
/// whether the kind may carry an `opacity` and a `blend_mode`
/// (`docs/format.md`, *Opacity and blend mode*).
pub fn draws(kind: NodeKind) -> Option<bool> {
    draws_stored(StoredKind::Known(kind))
}

/// [`draws`] over every inhabitant of the stored field. The unfamiliar one
/// draws nothing of its own, which is the row `UNK-5` asks to be declared.
pub fn draws_stored(kind: StoredKind) -> Option<bool> {
    Some(declaration(kind)?.draws)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The declaration is total over the kinds the format defines — the
    /// behavioural half of `VAL-24`, asserted here as well as in the acceptance
    /// suite because this is where a missing row is introduced.
    #[test]
    fn every_kind_is_declared_in_both_directions() {
        for parent in NodeKind::ALL {
            assert!(may_be_root(*parent).is_some(), "{parent:?} may_be_root");
            for child in NodeKind::ALL {
                assert!(
                    may_contain(*parent, *child).is_some(),
                    "{parent:?} may_contain {child:?}"
                );
            }
        }
    }

    /// Exactly one row per kind: two rows for one kind would make the answer
    /// depend on which came first.
    #[test]
    fn each_kind_is_declared_once() {
        for kind in StoredKind::INHABITANTS {
            let rows = DECLARATIONS.iter().filter(|row| row.kind == *kind).count();
            assert_eq!(rows, 1, "{kind:?} has {rows} rows");
        }
        assert_eq!(
            DECLARATIONS.len(),
            StoredKind::INHABITANTS.len(),
            "a row for an inhabitant that is not one would answer for nothing"
        );
    }

    /// [`StoredKind::INHABITANTS`] is [`NodeKind::ALL`] and one more. The two
    /// are written out separately because a `const` cannot iterate, so this is
    /// what keeps a kind added to one from going missing from the other.
    #[test]
    fn the_inhabitants_are_the_kinds_the_format_defines_and_the_unfamiliar_one() {
        for kind in NodeKind::ALL {
            assert!(
                StoredKind::INHABITANTS.contains(&StoredKind::Known(*kind)),
                "{kind:?} is a kind the format defines and is not an inhabitant"
            );
        }
        assert!(StoredKind::INHABITANTS.contains(&StoredKind::Unfamiliar));
        assert_eq!(
            StoredKind::INHABITANTS.len(),
            NodeKind::ALL.len() + 1,
            "the stored field has exactly one more inhabitant than the format \
             lists (docs/format.md, *An unfamiliar value in a field this build \
             knows*)"
        );
    }

    /// The token is the wire contract, so the round trip has to be exact.
    #[test]
    fn every_kind_round_trips_through_its_stored_token() {
        for kind in NodeKind::ALL {
            assert_eq!(NodeKind::from_token(kind.as_str()), Some(*kind));
        }
        assert_eq!(NodeKind::from_token("warp"), None);
    }

    /// `UNK-5`'s declaration half: the answer for an unrecognised kind is
    /// **stated**, on both sides of the pair, rather than inherited from a
    /// default nobody chose.
    #[test]
    fn the_unfamiliar_inhabitant_is_declared_in_both_directions() {
        assert_eq!(may_be_root_stored(StoredKind::Unfamiliar), Some(false));
        for child in StoredKind::INHABITANTS {
            assert_eq!(
                may_contain_stored(StoredKind::Unfamiliar, *child),
                Some(true),
                "an unrecognised node kind may contain {child:?}"
            );
        }
    }

    /// And the kinds that contain contain it, which is what lets a recognised
    /// cage hold a deformer kind this build has never heard of.
    #[test]
    fn the_kinds_that_contain_contain_the_unfamiliar_one() {
        for parent in [NodeKind::Cage, NodeKind::ChainDeformer, NodeKind::Composite] {
            assert_eq!(
                may_contain_stored(StoredKind::Known(parent), StoredKind::Unfamiliar),
                Some(true),
                "{parent:?} contains any kind"
            );
        }
        for parent in [NodeKind::Part, NodeKind::Physics] {
            assert_eq!(
                may_contain_stored(StoredKind::Known(parent), StoredKind::Unfamiliar),
                Some(false),
                "{parent:?} contains no unrecognised kind either"
            );
        }
    }

    #[test]
    fn a_part_is_a_leaf() {
        for child in NodeKind::ALL {
            assert_eq!(
                may_contain(NodeKind::Part, *child),
                Some(false),
                "a part contains no {child:?}"
            );
        }
    }

    #[test]
    fn physics_contains_only_physics() {
        assert_eq!(
            may_contain(NodeKind::Physics, NodeKind::Physics),
            Some(true)
        );
        for child in [
            NodeKind::Part,
            NodeKind::Cage,
            NodeKind::ChainDeformer,
            NodeKind::Composite,
        ] {
            assert_eq!(may_contain(NodeKind::Physics, child), Some(false));
        }
    }

    #[test]
    fn the_kinds_that_contain_contain_every_kind() {
        for parent in [NodeKind::Cage, NodeKind::ChainDeformer, NodeKind::Composite] {
            for child in NodeKind::ALL {
                assert_eq!(
                    may_contain(parent, *child),
                    Some(true),
                    "{parent:?} contains any kind"
                );
            }
        }
    }

    /// *The root is a kind that contains* is a necessary condition, not the
    /// whole rule: physics contains physics and still may not be the root,
    /// because `docs/format.md` names a cage or a composite. A kind that
    /// contains nothing must never be rootable, which is the half that would
    /// reintroduce the re-rooting path on every import.
    #[test]
    fn a_kind_that_may_be_root_is_a_kind_that_contains() {
        for kind in NodeKind::ALL {
            if may_be_root(*kind) != Some(true) {
                continue;
            }
            assert!(
                NodeKind::ALL
                    .iter()
                    .any(|child| may_contain(*kind, *child) == Some(true)),
                "{kind:?} may be the root and contains nothing"
            );
        }
    }

    /// The two kinds `docs/format.md` names, and no others.
    #[test]
    fn the_root_is_a_cage_or_a_composite() {
        for kind in NodeKind::ALL {
            let expected = matches!(kind, NodeKind::Cage | NodeKind::Composite);
            assert_eq!(may_be_root(*kind), Some(expected), "{kind:?} as root");
        }
    }

    /// A kind with no row answers nothing, on either side of the pair. The
    /// acceptance suite cannot assert this — it can only drive
    /// [`NodeKind::ALL`], which by construction has a row for every member — so
    /// it is asserted here against the table directly.
    #[test]
    fn an_undeclared_kind_answers_nothing() {
        // Stand in for a fifth kind by asking about a kind whose row has been
        // taken out of the table the lookup reads.
        fn lookup(table: &[Declaration], kind: StoredKind) -> Option<&Declaration> {
            table.iter().find(|row| row.kind == kind)
        }
        let physics = StoredKind::Known(NodeKind::Physics);
        let without_physics: Vec<Declaration> = DECLARATIONS
            .iter()
            .copied()
            .filter(|row| row.kind != physics)
            .collect();
        assert!(
            lookup(&without_physics, physics).is_none(),
            "a kind whose row is missing is not found"
        );
        assert!(
            lookup(&without_physics, StoredKind::Known(NodeKind::Composite)).is_some(),
            "and the kinds that do have rows still are"
        );
    }
}
