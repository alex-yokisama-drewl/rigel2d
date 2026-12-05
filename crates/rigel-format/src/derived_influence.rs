//! The derived-influence charge: how many bytes of influence installing this
//! puppet would **keep**, computed from stored counts before any of it is
//! derived.
//!
//! # Why this is not the install-work limit
//!
//! [`LimitKind::InstallWork`] bounds how long an install may take.
//! `docs/evaluation.md` *Install derivation* used to add that the derivation
//! *allocates almost nothing*, and that is false of any build that **keeps**
//! what it derives — which is the whole point of deriving once, since the frame
//! loop reads it back. The store is one entry per point-pass and one more per
//! node-pass, and the work figure bounds it only transitively: at 2^24
//! point-passes a puppet wholly beneath cages keeps some 335 MB of influence,
//! against the 700 MB `docs/requirements/platform.md` budgets the player for
//! everything on a machine where RAM and GPU memory are one pool.
//!
//! So what the store holds is a limit of its own, on a [`Basis::Memory`]
//! footing — set from the budget rather than from any count a file states.
//!
//! # Why no byte figure above it sees this
//!
//! [`LimitKind::ParseTreeBytes`] and [`LimitKind::TotalLoadMemory`] bound the
//! **load**; this store is allocated after it, at install. And the file that
//! fills it is tiny: a cage's grid points are derived from its `rows` and
//! `columns`, so a hundred bytes of JSON owns up to
//! [`LimitKind::CageGridPointCount`] points, each taking an entry under every
//! deformer enclosing it. That amplification is the decompression bomb's shape
//! in a quantity measured in neither payload bytes nor parse-tree charge.
//!
//! # Checked at load, never at install
//!
//! `install` cannot fail ([I4](../../../docs/invariants.md)), so there is no
//! refusal path once it has started — the same reason
//! [`crate::install_work`] is charged in the reader. **No influence is
//! derived here**: the counts are read and the closed form is evaluated.
//!
//! # The two terms
//!
//! **Point-passes**, one entry each: every point a node owns, charged once per
//! deformer enclosing that node. The entry differs by the deformer's kind — a
//! cage keeps a cell and a pair of bilinear coordinates, a chain a link and a
//! fraction of it — and [`DERIVED_INFLUENCE_ENTRY_BYTES`] is the wider of the
//! two, charged for both.
//!
//! **Node-passes**, one entry and some bookkeeping each: every node's **own
//! origin** is one more point of its enclosing deformer's influences
//! (`docs/requirements/deformation.md`, *A deformer moves points, not only
//! vertices*), so a composite, a physics node and a chain deformer each hold
//! entries although they own no points at all.
//!
//! # Where it over-charges, deliberately
//!
//! A pass under a chain is charged a cage's wider entry, and a node that owns
//! no points is charged the bookkeeping of one that does. Both over-state, and
//! over-charging is safe where under-charging is the hole the limit exists to
//! close (`docs/evaluation.md`, *Install derivation*).
//!
//! **A pass under a chain is one entry and not one per joint**, which is where
//! this charge parts company with the work one. The search along the polyline
//! costs the chain's joints; what it *produces* is one link and one fraction of
//! it whatever the chain's length. Charging memory by the work would over-state
//! a chain by a factor of up to 256 on a figure justified against a byte
//! budget, which is no longer safe over-charging but a different limit.

use crate::install_work::{Tree, points_owned};
use crate::limits::{DERIVED_INFLUENCE_ENTRY_BYTES, DERIVED_INFLUENCE_NODE_PASS_BYTES, LimitKind};
use crate::load::Rejection;
use crate::puppet::{Node, OpaqueNode};

/// Refuses a puppet whose install would keep more derived influence than the
/// declared figure.
pub(crate) fn refuse_overlarge_influence_store(
    nodes: &[Node],
    opaque_nodes: &[OpaqueNode],
) -> Result<(), Rejection> {
    let charged = charge(nodes, opaque_nodes);
    crate::archive::within(
        LimitKind::DerivedInfluenceBytes,
        charged,
        "derived influence",
    )
}

/// The charge itself, in bytes.
///
/// Separate from the refusal so that a test can read the figure back rather
/// than only the verdict.
///
/// Every multiplication and sum saturates. A charge that saturated is over the
/// limit by a very long way and is refused, which is the right answer.
pub(crate) fn charge(nodes: &[Node], opaque: &[OpaqueNode]) -> u64 {
    let tree = Tree::of(nodes, opaque);
    let mut total: u64 = 0;
    for node in nodes {
        let enclosing = tree.deformers_above(node.parent);
        if enclosing == 0 {
            continue;
        }
        // The node's own origin is one more point of each enclosing deformer's
        // influences, so the entry count is its points and one.
        let entries = points_owned(node).saturating_add(1);
        let per_deformer = entries
            .saturating_mul(DERIVED_INFLUENCE_ENTRY_BYTES)
            .saturating_add(DERIVED_INFLUENCE_NODE_PASS_BYTES);
        total = total.saturating_add(per_deformer.saturating_mul(enclosing));
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puppet::{Cage, Composite, Id, Mesh, NodeBody, Part, Transform};

    fn node(id: u64, parent: u64, body: NodeBody) -> Node {
        Node {
            id: Id(id),
            parent: Id(parent),
            name: String::new(),
            transform: Transform {
                translation: [0.0, 0.0],
                rotation: 0.0,
                scale: [1.0, 1.0],
            },
            body,
            extensions: Default::default(),
        }
    }

    fn cage(id: u64, parent: u64, rows: u64, columns: u64) -> Node {
        node(
            id,
            parent,
            NodeBody::Cage(Cage {
                rows,
                columns,
                extent: [1.0, 1.0],
            }),
        )
    }

    fn part(id: u64, parent: u64, vertices: usize) -> Node {
        node(
            id,
            parent,
            NodeBody::Part(Part {
                mesh: Mesh {
                    vertices: vec![[0.0, 0.0]; vertices],
                    uvs: vec![[0.0, 0.0]; vertices],
                    triangles: Vec::new(),
                },
                texture: Id(900),
                texture_flip: Default::default(),
                opacity: crate::puppet::DEFAULT_OPACITY,
                blend_mode: crate::puppet::BlendMode::Normal,
                masks: Vec::new(),
                provenance: None,
            }),
        )
    }

    /// Nothing beneath a deformer keeps nothing, however much it owns.
    #[test]
    fn a_tree_with_no_deformer_keeps_nothing() {
        let nodes = vec![part(1, Id::NONE.0, 10_000)];
        assert_eq!(charge(&nodes, &[]), 0);
    }

    /// One point beneath one cage is one entry, and the node it belongs to is
    /// charged its own origin and its bookkeeping beside it.
    #[test]
    fn one_point_under_one_cage_is_its_entry_its_origin_and_the_bookkeeping() {
        let nodes = vec![cage(1, Id::NONE.0, 2, 2), part(2, 1, 1)];
        // The cage itself is beneath nothing. The part: one vertex and one
        // origin, plus the per-node-pass bookkeeping.
        assert_eq!(
            charge(&nodes, &[]),
            2 * DERIVED_INFLUENCE_ENTRY_BYTES + DERIVED_INFLUENCE_NODE_PASS_BYTES
        );
    }

    /// A node owning no points is still charged: its origin takes influence
    /// under every deformer above it, which is `DEF-7`'s whole subject.
    #[test]
    fn a_node_owning_no_points_is_charged_for_its_origin() {
        let nodes = vec![
            cage(1, Id::NONE.0, 2, 2),
            node(2, 1, NodeBody::Composite(Composite::default())),
        ];
        assert_eq!(
            charge(&nodes, &[]),
            DERIVED_INFLUENCE_ENTRY_BYTES + DERIVED_INFLUENCE_NODE_PASS_BYTES
        );
    }

    /// A cage's own grid points are beneath its **enclosing** deformers and not
    /// beneath itself, which is the same *strictly beneath* the work charge
    /// takes.
    #[test]
    fn a_cages_own_grid_points_are_charged_to_the_cage_above_it() {
        let outer = vec![cage(1, Id::NONE.0, 3, 3), cage(2, 1, 4, 5)];
        // The inner cage owns 20 grid points and has one deformer above it.
        assert_eq!(
            charge(&outer, &[]),
            21 * DERIVED_INFLUENCE_ENTRY_BYTES + DERIVED_INFLUENCE_NODE_PASS_BYTES
        );
    }

    /// Nesting multiplies, which is the whole reason the quantity is passes
    /// rather than points.
    #[test]
    fn nesting_multiplies_the_store() {
        let shallow = vec![cage(1, Id::NONE.0, 2, 2), part(3, 1, 100)];
        let deep = vec![cage(1, Id::NONE.0, 2, 2), cage(2, 1, 2, 2), part(3, 2, 100)];
        let under_one = charge(&shallow, &[]);
        let under_two = charge(&deep, &[]);
        // The part is charged twice over, and the inner cage's own four grid
        // points and origin are charged once.
        assert_eq!(
            under_two,
            2 * under_one + 5 * DERIVED_INFLUENCE_ENTRY_BYTES + DERIVED_INFLUENCE_NODE_PASS_BYTES
        );
    }

    /// A chain charges **one** entry per point and not one per joint, which is
    /// where this charge and the work charge part company.
    #[test]
    fn a_chain_charges_one_entry_per_point_whatever_its_joints() {
        use crate::puppet::{ChainDeformer, Joint};
        let chain_of = |joints: usize| {
            let mut nodes = vec![node(
                1,
                Id::NONE.0,
                NodeBody::ChainDeformer(ChainDeformer {
                    joints: (0..joints)
                        .map(|at| Joint {
                            id: Id(10 + at as u64),
                            position: [at as f64, 0.0],
                        })
                        .collect(),
                }),
            )];
            nodes.push(part(2, 1, 8));
            nodes
        };
        assert_eq!(charge(&chain_of(2), &[]), charge(&chain_of(200), &[]));
    }

    /// A parent naming an entry that is not there stops the walk rather than
    /// charging forever, and a cycle among entries terminates on the entry
    /// count — both are the validator's to name and the reader runs first.
    #[test]
    fn a_cycle_terminates() {
        let nodes = vec![cage(1, 2, 2, 2), cage(2, 1, 2, 2)];
        let charged = charge(&nodes, &[]);
        assert!(charged > 0 && charged < u64::MAX);
    }
}
