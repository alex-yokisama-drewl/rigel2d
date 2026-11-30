//! The install-work charge: what installing this puppet would cost, computed
//! from stored counts before any derivation runs.
//!
//! `docs/format.md` *Load limits* names a shape no byte figure can see: a file
//! inside every memory limit that still takes **minutes** to install. Deriving
//! influence allocates almost nothing, so nothing above it bites; and a load
//! that never finishes is neither a load that failed nor one that succeeded, so
//! [I4](../../../docs/invariants.md) does not bite either — nothing replaces
//! what is displayed and nothing reports a failure.
//!
//! So install work is itself a declared limit, [`LimitKind::InstallWork`], and
//! this module is the closed-form function it is checked against.
//!
//! # Checked at load, never at install
//!
//! `install` cannot fail ([I4](../../../docs/invariants.md)), so there is no
//! refusal path once it has started. A build that started deriving and stopped
//! when it had done too much would leave the state nothing reports, which is
//! `WORK-1`'s wrong build. The charge is therefore taken here, in the reader,
//! from counts alone — **no projection is performed and no influence is
//! derived**.
//!
//! # What one operation is
//!
//! An operation is one point's influence derived under one deformer, or one
//! step of a sparse parameter's fill solve. Both are tens of nanoseconds, which
//! is what makes a single figure over the two meaningful; the figure in
//! [`crate::limits`] says what it buys in wall clock.
//!
//! # The three terms
//!
//! **Point-passes**, which is `docs/evaluation.md`'s *sum over deformers of the
//! points beneath each* reindexed by point: each point owned by a node is
//! charged once per deformer enclosing that node. Reindexing is what makes it
//! computable in one walk, and *point-passes* is the quantity
//! `docs/evaluation.md` *What it costs per frame* already names.
//!
//! **The fill factorisation**, cubic per two-dimensional parameter. An unstored
//! grid position takes the least-squares fit of `a(u) + b(v)` over the stored
//! ones (`docs/evaluation.md`, *3. Binding evaluation*), whose unknowns are one
//! per distinct coordinate on each axis — so the solve is cubic in **rows plus
//! columns**, a figure derived from the stored keypoints and carried by no
//! `stress` dimension. A parameter whose keypoints lie on a diagonal makes every
//! coordinate on both axes distinct and the grid maximally sparse, which is the
//! worst case `docs/concerns/performance.md` records.
//!
//! **One back-substitution per binding**, quadratic in the same figure, because
//! the factorisation is the parameter's and every binding reading it is solved
//! against the same one.
//!
//! # Where it over-charges, deliberately
//!
//! The factorisation is charged for **every** two-dimensional parameter and not
//! only the sparse ones, although a complete grid skips the solve entirely. A
//! bound has to hold for whatever the install pass does, and which parameters it
//! chooses to skip is the pass's business rather than the reader's; charging
//! them all costs an ordinary rig nothing, because an authored grid is small and
//! the term is cubic in a small number.
//!
//! Every multiplication and sum saturates. A charge that saturated is over the
//! limit by a very long way and is refused, which is the right answer.

use crate::limits::LimitKind;
use crate::load::Rejection;
use crate::puppet::{Binding, Id, Node, NodeBody, OpaqueNode, Parameter};

/// Refuses a puppet whose install would cost more than the declared figure.
pub(crate) fn refuse_overlong_install(
    nodes: &[Node],
    opaque_nodes: &[OpaqueNode],
    parameters: &[Parameter],
    bindings: &[Binding],
) -> Result<(), Rejection> {
    let charged = charge(nodes, opaque_nodes, parameters, bindings);
    crate::archive::within(LimitKind::InstallWork, charged, "install work")
}

/// The charge itself, in operations.
///
/// Separate from the refusal so that a test can read the figure back rather
/// than only the verdict.
pub(crate) fn charge(
    nodes: &[Node],
    opaque_nodes: &[OpaqueNode],
    parameters: &[Parameter],
    bindings: &[Binding],
) -> u64 {
    point_passes(nodes, opaque_nodes).saturating_add(fill_solves(parameters, bindings))
}

/// Points owned by this node: a part's mesh vertices, a cage's own grid points.
///
/// A chain deformer owns none — its joints are not points and nothing is
/// derived for them — and neither does a composite or a physics node.
fn points_owned(node: &Node) -> u64 {
    match &node.body {
        NodeBody::Part(part) => part.mesh.vertices.len() as u64,
        NodeBody::Cage(cage) => cage.points(),
        NodeBody::ChainDeformer(_) | NodeBody::Composite | NodeBody::Physics(_) => 0,
    }
}

/// The sum over points of the deformers enclosing each.
///
/// *Enclosing* is strict: a cage's own grid points are not beneath itself, and
/// the influence derived for them is the enclosing deformers' alone.
///
/// The walk goes through **every** entry of the stored tree, a node of an
/// unfamiliar kind included, because a part beneath one is still beneath
/// whatever deformers stand above it (`UNK-5`). What an opaque entry does not do
/// is count as a deformer itself: this build derives nothing for a kind it
/// cannot read, so charging for one would charge work nobody does.
///
/// A parent chain that revisits a node is cut short rather than followed: a
/// cycle is the validator's to name ([`crate::validate::Rule::TreeAcyclic`]),
/// and the reader runs first.
fn point_passes(nodes: &[Node], opaque: &[OpaqueNode]) -> u64 {
    let mut total: u64 = 0;
    for node in nodes {
        let points = points_owned(node);
        if points == 0 {
            continue;
        }
        total = total.saturating_add(points.saturating_mul(enclosing_deformers(
            node.parent,
            nodes,
            opaque,
        )));
    }
    total
}

/// Deformers on the path from `from` up to the root, `from` included.
///
/// Bounded by the entry count, which is what makes it terminate on a cycle: the
/// walk cannot visit more entries than the tree has without having revisited
/// one.
fn enclosing_deformers(from: Id, nodes: &[Node], opaque: &[OpaqueNode]) -> u64 {
    let budget = nodes.len().saturating_add(opaque.len());
    let mut found: u64 = 0;
    let mut at = from;
    for _ in 0..budget {
        if at == Id::NONE {
            break;
        }
        if let Some(node) = nodes.iter().find(|candidate| candidate.id == at) {
            if is_deformer(node) {
                found += 1;
            }
            at = node.parent;
        } else if let Some(entry) = opaque.iter().find(|candidate| candidate.id == at) {
            // Walked through and not counted — see the note above.
            at = entry.parent;
        } else {
            // A parent naming nothing is `Rule::ReferenceResolves`'s, not this.
            break;
        }
    }
    found
}

/// Whether this node bends what is beneath it.
///
/// The two deformer kinds `docs/vocabulary.md` names, and no third: a kind added
/// later arrives at this match needing an answer.
pub(crate) fn is_deformer(node: &Node) -> bool {
    match &node.body {
        NodeBody::Cage(_) | NodeBody::ChainDeformer(_) => true,
        NodeBody::Part(_) | NodeBody::Composite | NodeBody::Physics(_) => false,
    }
}

/// The fill terms: one cubic factorisation per two-dimensional parameter, and
/// one quadratic back-substitution per binding that reads one.
///
/// **A one-dimensional parameter cannot be sparse** — its grid is its keypoints
/// — so nothing here applies to one
/// (`docs/requirements/puppet-acceptance.md`, section S).
fn fill_solves(parameters: &[Parameter], bindings: &[Binding]) -> u64 {
    let mut total: u64 = 0;
    for parameter in parameters {
        let span = grid_span(parameter);
        if span == 0 {
            continue;
        }
        let square = span.saturating_mul(span);
        total = total.saturating_add(square.saturating_mul(span));

        let readers = bindings
            .iter()
            .filter(|binding| binding.parameter == parameter.id)
            .count() as u64;
        total = total.saturating_add(square.saturating_mul(readers));
    }
    total
}

/// Rows plus columns of a two-dimensional parameter's **derived** grid: the
/// distinct coordinates its stored keypoints carry on each axis.
///
/// Zero for anything that is not two-dimensional, which is this function's way
/// of saying *no fill solve runs here*.
///
/// Counted in place rather than through a set, so that nothing here allocates
/// from a file-derived length. A parameter's keypoints are already bounded by
/// [`LimitKind::KeypointCount`], and the comparison is over a handful of
/// numbers.
///
/// Numeric equality, not bitwise: the grid `docs/evaluation.md` derives is over
/// the coordinates as numbers. A non-finite coordinate therefore counts as
/// distinct from everything including itself, which over-charges a file the
/// finiteness walk is about to refuse anyway.
fn grid_span(parameter: &Parameter) -> u64 {
    if parameter.axes.len() < 2 {
        return 0;
    }
    let mut span: u64 = 0;
    for axis in 0..2 {
        for (index, keypoint) in parameter.keypoints.iter().enumerate() {
            let Some(coordinate) = keypoint.position.get(axis) else {
                continue;
            };
            let seen = parameter.keypoints[..index]
                .iter()
                .filter_map(|earlier| earlier.position.get(axis))
                .any(|earlier| earlier == coordinate);
            if !seen {
                span += 1;
            }
        }
    }
    span
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puppet::{Axis, AxisPolarity, Cage, Keypoint, Mesh, Part, Transform};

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

    fn part(vertices: usize) -> NodeBody {
        NodeBody::Part(Part {
            mesh: Mesh {
                vertices: vec![[0.0, 0.0]; vertices],
                uvs: vec![[0.0, 0.0]; vertices],
                triangles: Vec::new(),
            },
            texture: Id(1),
            texture_flip: Default::default(),
            mask: Id::NONE,
            provenance: None,
        })
    }

    fn cage(rows: u64, columns: u64) -> NodeBody {
        NodeBody::Cage(Cage {
            rows,
            columns,
            extent: [1.0, 1.0],
        })
    }

    fn parameter(id: u64, axes: usize, positions: &[&[f64]]) -> Parameter {
        Parameter {
            id: Id(id),
            name: String::new(),
            axes: vec![
                Axis {
                    range: [-1.0, 1.0],
                    polarity: AxisPolarity::Unipolar,
                };
                axes
            ],
            keypoints: positions
                .iter()
                .enumerate()
                .map(|(index, position)| Keypoint {
                    id: Id(1000 + index as u64),
                    position: position.to_vec(),
                    neutral: index == 0,
                })
                .collect(),
            order: None,
            mappable: true,
        }
    }

    /// A point is charged once per deformer **above** it, and a cage's own grid
    /// points are not charged against the cage itself.
    #[test]
    fn a_point_is_charged_once_per_enclosing_deformer() {
        let nodes = vec![
            node(1, 0, NodeBody::Composite),
            node(2, 1, cage(2, 2)),
            node(3, 2, cage(2, 2)),
            node(4, 3, part(10)),
        ];
        // The outer cage charges nothing — its four points have no deformer
        // above them. The inner cage: four points under one. The part: ten
        // points under two.
        assert_eq!(point_passes(&nodes, &[]), 4 + 20);
    }

    /// Nesting multiplies, which is the whole reason the limit exists.
    #[test]
    fn nesting_multiplies_the_charge() {
        let shallow = vec![node(1, 0, cage(2, 2)), node(2, 1, part(100))];
        let deep = vec![
            node(1, 0, cage(2, 2)),
            node(2, 1, cage(2, 2)),
            node(3, 2, cage(2, 2)),
            node(4, 3, part(100)),
        ];
        assert_eq!(point_passes(&shallow, &[]), 100);
        assert_eq!(point_passes(&deep, &[]), 4 + 8 + 300);
    }

    /// A node of an unfamiliar kind is walked **through** and never counted:
    /// this build derives nothing for a kind it cannot read.
    #[test]
    fn an_unfamiliar_kind_is_walked_through_and_not_counted() {
        let opaque = vec![OpaqueNode {
            id: Id(2),
            parent: Id(1),
            kind: String::from("warp_deformer"),
            source: Vec::new(),
        }];
        let nodes = vec![node(1, 0, cage(2, 2)), node(3, 2, part(10))];
        assert_eq!(
            point_passes(&nodes, &opaque),
            10,
            "the cage above the opaque entry still encloses the part, and the \
             opaque entry itself charges nothing"
        );
    }

    /// A cycle is the validator's to name, so the walk stops rather than
    /// charging forever.
    #[test]
    fn a_cycle_in_the_parent_chain_terminates() {
        let nodes = vec![
            node(1, 2, cage(2, 2)),
            node(2, 1, cage(2, 2)),
            node(3, 1, part(1)),
        ];
        let charged = point_passes(&nodes, &[]);
        assert!(charged > 0 && charged < 1_000);
    }

    /// A one-dimensional parameter has no fill solve, however many keypoints it
    /// carries.
    #[test]
    fn a_one_dimensional_parameter_charges_nothing() {
        let p = parameter(1, 1, &[&[0.0], &[0.5], &[1.0]]);
        assert_eq!(fill_solves(&[p], &[]), 0);
    }

    /// A complete grid is charged on its span, which is small; a diagonal of the
    /// same keypoint count is charged on a span twice as long, which is eight
    /// times the work. That ratio is the whole of why the worst case is a
    /// diagonal.
    #[test]
    fn a_diagonal_costs_eight_times_a_square_of_the_same_keypoint_count() {
        let square = parameter(
            1,
            2,
            &[
                &[0.0, 0.0],
                &[0.0, 1.0],
                &[1.0, 0.0],
                &[1.0, 1.0],
                &[2.0, 0.0],
                &[2.0, 1.0],
                &[0.0, 2.0],
                &[1.0, 2.0],
                &[2.0, 2.0],
            ],
        );
        let diagonal = parameter(
            1,
            2,
            &[
                &[0.0, 0.0],
                &[1.0, 1.0],
                &[2.0, 2.0],
                &[3.0, 3.0],
                &[4.0, 4.0],
                &[5.0, 5.0],
                &[6.0, 6.0],
                &[7.0, 7.0],
                &[8.0, 8.0],
            ],
        );
        assert_eq!(grid_span(&square), 6);
        assert_eq!(grid_span(&diagonal), 18);
        assert_eq!(fill_solves(&[square], &[]), 6 * 6 * 6);
        assert_eq!(fill_solves(&[diagonal], &[]), 18 * 18 * 18);
    }

    /// The span counts **distinct** coordinates per axis, which is what makes a
    /// complete grid cheap and a diagonal dear.
    #[test]
    fn the_span_counts_distinct_coordinates_on_each_axis() {
        let p = parameter(1, 2, &[&[0.0, 0.0], &[0.0, 1.0], &[0.0, 2.0]]);
        assert_eq!(grid_span(&p), 1 + 3);
    }
}
