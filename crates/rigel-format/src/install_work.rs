//! The install-work charge: what installing this puppet would cost, computed
//! from stored counts before any derivation runs.
//!
//! `docs/format.md` *Load limits* names a shape no byte figure can see: a file
//! inside every memory limit that still takes **minutes** to install. Deriving
//! influence keeps what it derives, which is a limit of its own
//! ([`LimitKind::DerivedInfluenceBytes`]), but no byte figure sees how long
//! producing it takes; and a load that never finishes is neither a load that
//! failed nor one that succeeded, so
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
//! **A node's own origin is one more of its points**, and is charged with them
//! rather than as a term of its own: *everything beneath a deformer passes
//! through its map: mesh vertices, and each descendant node's own origin*
//! (`docs/requirements/deformation.md`), and the derivation locates an origin
//! with the same code at the same cost. So a composite, a physics node and a
//! chain deformer are charged although they own no points at all. The quantity
//! this adds is **node-passes** — nodes times enclosing deformers — bounded by
//! `NodeCount` times `DeformerNestingDepth` and far smaller than point-passes
//! on any file near the figure; charging nothing for it was an under-charge all
//! the same, and *over-charging is safe and under-charging is the hole the
//! limit exists to close*.
//!
//! **A pass under a chain is charged by that chain's joints**, not as one
//! operation. `docs/evaluation.md`'s *Install derivation* gives a point beneath
//! a chain *its position along the rest polyline in arc length*, which is a
//! search over the chain's links — so one charged pass under a 256-joint chain
//! buys up to 256 link projections, and a file charging the whole figure under
//! chains would be minutes of install against a limit justified as *under a
//! second*. A pass under a cage stays one operation: the cell is found in
//! constant time from a regular grid. Charging a chain's passes by its joint
//! count bounds the linear search, which over-charges a build that finds the
//! arc position in fewer steps and never under-charges one that walks the
//! links — and over-charging is safe.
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
//! **One back-substitution per stored component**, quadratic in the same
//! figure, because the factorisation is the parameter's and every binding
//! reading it is solved against that one. *Per binding* was the first reading
//! and under-charges: `docs/evaluation.md` fits `a(u) + b(v)` **per
//! component**, and one deformation binding on a full cage carries two
//! components per grid point. A transform binding carries five — a
//! translation, an angle and a scale — and a joint binding two, an angle and a
//! length.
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
use crate::puppet::{Binding, BindingValues, Id, Node, NodeBody, OpaqueNode, Parameter};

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
pub(crate) fn points_owned(node: &Node) -> u64 {
    match &node.body {
        NodeBody::Part(part) => part.mesh.vertices.len() as u64,
        NodeBody::Cage(cage) => cage.points(),
        NodeBody::ChainDeformer(_) | NodeBody::Composite(_) | NodeBody::Physics(_) => 0,
    }
}

/// The sum over points of what deriving each point's influence under every
/// deformer enclosing it costs — **a node's own origin counted as one more of
/// its points**.
///
/// *Enclosing* is strict: a cage's own grid points are not beneath itself, and
/// the influence derived for them is the enclosing deformers' alone.
///
/// A pass under a cage is one operation and a pass under a chain is one per
/// joint — see the module header.
///
/// **An origin is located by the same code at the same cost**, which is why it
/// is charged here rather than as a term of its own: *everything beneath a
/// deformer passes through its map: mesh vertices, and each descendant node's
/// own origin* (`docs/requirements/deformation.md`, *A deformer moves points,
/// not only vertices*). So a composite, a physics node and a chain deformer
/// are charged although they own no points at all, and a node that owns points
/// is charged for them **and** for its origin. Charging only the nodes with
/// points owned was the under-charge *Install derivation* names as the hole a
/// work limit exists to close — small, since node-passes are bounded by the
/// node count times the nesting cap, and still the wrong direction.
///
/// An **opaque** entry is not charged an origin, for the same reason it is not
/// charged as a deformer: this build derives nothing for a kind it cannot read.
/// It is still walked *through* — a part beneath one is beneath whatever
/// deformers stand above it (`UNK-5`).
///
/// A parent chain that revisits a node is cut short rather than followed: a
/// cycle is the validator's to name ([`crate::validate::Rule::TreeAcyclic`]),
/// and the reader runs first.
fn point_passes(nodes: &[Node], opaque: &[OpaqueNode]) -> u64 {
    let tree = Tree::of(nodes, opaque);
    let mut total: u64 = 0;
    for node in nodes {
        let points = points_owned(node).saturating_add(1);
        total = total.saturating_add(points.saturating_mul(tree.cost_above(node.parent)));
    }
    total
}

/// What one deformer charges per point beneath it.
///
/// A cage: one, the cell found in constant time from a regular grid. A chain:
/// one per joint, bounding the search along the rest polyline. Anything else
/// bends nothing and charges nothing.
fn per_point_cost(node: &Node) -> u64 {
    match &node.body {
        NodeBody::Cage(_) => 1,
        NodeBody::ChainDeformer(chain) => chain.joints.len().max(1) as u64,
        NodeBody::Part(_) | NodeBody::Composite(_) | NodeBody::Physics(_) => 0,
    }
}

/// The stored tree, indexed by identifier, for the ancestor walks.
///
/// Built once per charge. The walks are per node and as long as the tree is
/// deep, so resolving a parent by scanning the array makes the whole charge
/// grow with the **cube** of the entry count — and with the stored array's
/// order as the lever, since a spine stored after its leaves makes every scan
/// run to the end. `crate::validate::Checks::acyclic` already builds a map for
/// the same reason.
///
/// Shared with [`crate::derived_influence`], which walks the same tree for a
/// different quantity: the two charges differ only in what one entry costs the
/// point passing under it, so the walk is one walk and the cost is the
/// parameter.
pub(crate) struct Tree {
    /// Parent, what one point costs under this entry, and whether this entry is
    /// a deformer at all: zero and `false` for anything that bends nothing, an
    /// opaque entry included.
    placed: std::collections::BTreeMap<Id, (Id, u64, u64)>,
}

impl Tree {
    pub(crate) fn of(nodes: &[Node], opaque: &[OpaqueNode]) -> Self {
        let mut placed = std::collections::BTreeMap::new();
        for node in nodes {
            placed.insert(
                node.id,
                (
                    node.parent,
                    per_point_cost(node),
                    u64::from(is_deformer(node)),
                ),
            );
        }
        for entry in opaque {
            // Walked through and never counted: this build derives nothing for
            // a kind it cannot read, so charging for one would charge work
            // nobody does. `or_insert`, because a typed entry sharing the
            // identifier is `Rule::IdentifiersUnique`'s to name.
            placed.entry(entry.id).or_insert((entry.parent, 0, 0));
        }
        Tree { placed }
    }

    /// What one point costs under the deformers on the path from `from` up to
    /// the root, `from` included.
    ///
    /// Bounded by the entry count, which is what makes it terminate on a
    /// cycle: the walk cannot visit more entries than the tree has without
    /// having revisited one. A cycle is the validator's to name
    /// ([`crate::validate::Rule::TreeAcyclic`]), and the reader runs first.
    fn cost_above(&self, from: Id) -> u64 {
        self.above(from, |cost, _| cost)
    }

    /// **How many deformers** stand on that path, which is a different
    /// quantity from [`Self::cost_above`] and not a reading of it.
    ///
    /// A pass under a chain costs that chain's joints in *work*, because the
    /// arc position is found by searching the polyline — and costs **one
    /// entry** in memory, because what the search produces is one link and one
    /// fraction of it whatever the chain's length. Deriving the memory charge
    /// from the work one would over-charge a chain by its joint count, which is
    /// a factor of up to 256 on a figure justified against a byte budget.
    pub(crate) fn deformers_above(&self, from: Id) -> u64 {
        self.above(from, |_, deformer| deformer)
    }

    fn above(&self, from: Id, each: impl Fn(u64, u64) -> u64) -> u64 {
        let mut found: u64 = 0;
        let mut at = from;
        for _ in 0..self.placed.len() {
            if at == Id::NONE {
                break;
            }
            // A parent naming nothing is `Rule::ReferenceResolves`'s, not this.
            let Some((parent, cost, deformer)) = self.placed.get(&at).copied() else {
                break;
            };
            found = found.saturating_add(each(cost, deformer));
            at = parent;
        }
        found
    }
}

/// Whether this node bends what is beneath it.
///
/// The two deformer kinds `docs/vocabulary.md` names, and no third: a kind added
/// later arrives at this match needing an answer.
pub(crate) fn is_deformer(node: &Node) -> bool {
    match &node.body {
        NodeBody::Cage(_) | NodeBody::ChainDeformer(_) => true,
        NodeBody::Part(_) | NodeBody::Composite(_) | NodeBody::Physics(_) => false,
    }
}

/// The fill terms: one cubic factorisation per two-dimensional parameter, and
/// one quadratic back-substitution per stored **component** of every binding
/// that reads one.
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

        let components = bindings
            .iter()
            .filter(|binding| binding.parameter == parameter.id)
            .fold(0u64, |carried, binding| {
                carried.saturating_add(components_of(binding))
            });
        total = total.saturating_add(square.saturating_mul(components));
    }
    total
}

/// How many separately fitted numbers one binding stores per keypoint.
///
/// `docs/evaluation.md`'s *3. Binding evaluation* fits `a(u) + b(v)` **per
/// component**, so this is what the quadratic back-substitution is paid for —
/// *per binding* under-charges a deformation binding by two per point of its
/// target, and under-charging is the hole the limit exists to close.
///
/// Read off the stored values rather than off the target, so that nothing here
/// has to resolve a reference or decide what a node of a kind this build
/// cannot read owns. A binding's values are already bounded by
/// [`LimitKind::VertexCount`] and [`LimitKind::CageGridPointCount`], checked as
/// the collection was read.
fn components_of(binding: &Binding) -> u64 {
    match &binding.values {
        // A translation on each axis, an angle, and a scale on each axis.
        BindingValues::Transform(_) => 5,
        // Two per point of whatever it drives, and the widest keypoint is the
        // one a bound has to hold for.
        BindingValues::Deformation(values) => values
            .iter()
            .map(|offsets| offsets.len() as u64)
            .max()
            .unwrap_or(0)
            .saturating_mul(2),
        // One opacity.
        BindingValues::Opacity(_) => 1,
        // An angle, and a length scale where one is driven.
        BindingValues::Joint(_) => 2,
    }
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
    use crate::puppet::{Axis, AxisPolarity, Cage, Composite, Keypoint, Mesh, Part, Transform};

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
            opacity: crate::puppet::DEFAULT_OPACITY,
            blend_mode: crate::puppet::BlendMode::Normal,
            masks: Vec::new(),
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
            node(1, 0, NodeBody::Composite(Composite::default())),
            node(2, 1, cage(2, 2)),
            node(3, 2, cage(2, 2)),
            node(4, 3, part(10)),
        ];
        // The composite and the outer cage charge nothing — nothing of theirs
        // has a deformer above it. The inner cage: four grid points and its own
        // origin under one. The part: ten vertices and its origin under two.
        assert_eq!(point_passes(&nodes, &[]), 5 + 22);
    }

    /// **A node that owns no points is still charged**, because its own origin
    /// takes influence under every deformer above it.
    ///
    /// The named wrong build is this module's own previous one: it walked only
    /// the nodes with `points_owned(node) > 0`, so a composite, a physics node
    /// and a chain deformer beneath a deformer each cost an install something
    /// and were charged nothing.
    #[test]
    fn a_node_owning_no_points_is_charged_for_its_origin() {
        let bare = vec![node(1, 0, cage(2, 2))];
        for empty in [
            NodeBody::Composite(Composite::default()),
            NodeBody::ChainDeformer(crate::puppet::ChainDeformer { joints: Vec::new() }),
        ] {
            let mut nodes = bare.clone();
            nodes.push(node(2, 1, empty));
            assert_eq!(
                point_passes(&nodes, &[]),
                1,
                "the node owns no points and its origin is still derived under \
                 the cage above it"
            );
        }
    }

    /// A node that owns points is charged for them **and** for its origin, not
    /// for its points alone.
    #[test]
    fn a_nodes_origin_is_charged_beside_its_points() {
        let nodes = vec![node(1, 0, cage(2, 2)), node(2, 1, part(10))];
        assert_eq!(point_passes(&nodes, &[]), 11);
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
        assert_eq!(point_passes(&shallow, &[]), 101);
        assert_eq!(point_passes(&deep, &[]), 5 + 10 + 303);
    }

    /// A node of an unfamiliar kind is walked **through** and never counted:
    /// this build derives nothing for a kind it cannot read.
    #[test]
    fn an_unfamiliar_kind_is_walked_through_and_not_counted() {
        let opaque = vec![OpaqueNode {
            id: Id(2),
            parent: Id(1),
            kind: String::from("warp_deformer"),
            typed_siblings_before: 0,
            source: Vec::new(),
        }];
        let nodes = vec![node(1, 0, cage(2, 2)), node(3, 2, part(10))];
        assert_eq!(
            point_passes(&nodes, &opaque),
            11,
            "the cage above the opaque entry still encloses the part and its \
             origin, and the opaque entry itself charges nothing — it has no \
             origin either, because this build derives nothing for a kind it \
             cannot read"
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

    /// **A point beneath a chain is charged by that chain's joints.** Its arc
    /// position is found by searching the rest polyline, so one pass buys up
    /// to one projection per link — and a figure justified in wall clock has
    /// to charge what the pass costs rather than how many passes there are.
    /// A cage's cell is constant-time and stays one.
    #[test]
    fn a_pass_under_a_chain_is_charged_by_its_joints() {
        let joints = |count: usize| {
            NodeBody::ChainDeformer(crate::puppet::ChainDeformer {
                joints: (0..count)
                    .map(|at| crate::puppet::Joint {
                        id: Id(500 + at as u64),
                        position: [0.0, 24.0 * at as f64],
                    })
                    .collect(),
            })
        };
        let under_a_cage = vec![node(1, 0, cage(2, 2)), node(2, 1, part(10))];
        let under_a_chain = vec![node(1, 0, joints(8)), node(2, 1, part(10))];
        assert_eq!(point_passes(&under_a_cage, &[]), 11);
        assert_eq!(
            point_passes(&under_a_chain, &[]),
            88,
            "ten points and the part's own origin, each searching an \
             eight-joint polyline"
        );
    }

    /// **The back-substitution is per stored component, not per binding.**
    /// `docs/evaluation.md` fits `a(u) + b(v)` per component, and one
    /// deformation binding on a cage carries two per grid point — so a charge
    /// counting bindings under-charges that file by a factor of its target's
    /// point count, and under-charging is the whole hole.
    #[test]
    fn the_back_substitution_is_charged_per_component() {
        let diagonal = parameter(1, 2, &[&[0.0, 0.0], &[1.0, 1.0], &[2.0, 2.0]]);
        let span = grid_span(&diagonal);
        let factorisation = span * span * span;

        let binding = |values: BindingValues| Binding {
            id: Id(60),
            kind: crate::puppet::BindingKind::Transform,
            parameter: Id(1),
            target: Id(2),
            values,
            stale: false,
            grid: None,
        };
        let transforms = binding(BindingValues::Transform(vec![
            Transform {
                translation: [0.0, 0.0],
                rotation: 0.0,
                scale: [1.0, 1.0],
            };
            3
        ]));
        let offsets = binding(BindingValues::Deformation(vec![vec![[0.0, 0.0]; 64]; 3]));

        assert_eq!(
            fill_solves(std::slice::from_ref(&diagonal), &[transforms]),
            factorisation + span * span * 5
        );
        assert_eq!(
            fill_solves(std::slice::from_ref(&diagonal), &[offsets]),
            factorisation + span * span * 128,
            "two components per grid point of the cage it drives"
        );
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
