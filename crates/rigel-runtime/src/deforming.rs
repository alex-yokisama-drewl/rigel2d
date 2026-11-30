//! Stage 6: deformer evaluation — what a cage and a chain deformer do to
//! everything beneath them.
//!
//! `docs/evaluation.md`, *A deformer contributes a displacement taken from
//! rest coordinates*: **every deformer computes its contribution from a
//! point's rest coordinates, and the contributions sum, outermost-last.** A
//! point beneath nested deformers is not carried through each in turn, which
//! is what makes the per-point mapping derivable once ([`crate::influence`])
//! and what keeps an outer deformer's effect independent of what an inner one
//! did.
//!
//! # Where a contribution is computed, and how it reaches the frame
//!
//! In the **deformer's own node space**, which is the space its influence was
//! derived in. A contribution is a displacement there, so it reaches puppet
//! space through the **linear part** of the deformer's own accumulated
//! transform — a displacement is a direction and takes no translation.
//!
//! That is exact rather than an approximation of one. A point beneath a
//! deformer `D` is placed at `Accum(node) * p`, and `Accum(node)` is
//! `Accum(D) * relative`, so moving the point by `δ` in `D`'s space moves it
//! by `Accum(D).linear * δ` in puppet space, whatever sits between the two.
//!
//! # The order of the sum
//!
//! [`crate::influence::Derivation::order`] — reverse preorder, so every
//! deformer is evaluated before the ones enclosing it. Each contribution is
//! added into the point's geometry where it is computed, so the sum a point
//! takes is innermost first and **outermost last**. Summation is not
//! associative and three enclosing deformers differ in their last bits by
//! grouping, which is why the direction is stated rather than left to an
//! iteration (`NEST-3`).
//!
//! # A cage's contribution is the bilinear reconstruction of its **offsets**
//!
//! `docs/evaluation.md`, *A cage*, states it as the difference between the
//! reconstruction from the cell's four **deformed** corners and the point's
//! rest position. The two are the same quantity: bilinear weights sum to one
//! at every coordinate, inside the cell or outside it, so the reconstruction
//! of `rest + offset` is the reconstruction of the rest grid — which is the
//! point's own rest position, the grid being regular — plus the reconstruction
//! of the offsets.
//!
//! Reconstructing the offsets is the form that is exact in floating point.
//! Taking the difference of two reconstructed positions leaves a rounding
//! residue wherever the two cancel, and `DEF-6` asks for **exactly** zero from
//! a cage nobody deformed, at every parameter value and including the points
//! outside its extent. Zero offsets reconstruct to exactly zero; two nearly
//! equal positions do not subtract to it.
//!
//! **Outside the grid needs no special case.** The cell was clamped at install
//! and the coordinates were not, so a bilinear reconstruction with coordinates
//! outside the unit range *is* linear extrapolation from the nearest edge
//! cell: continuous across the boundary, and it does not tear (`CAGE-4`).
//!
//! # Nothing here allocates, resolves a name, or searches
//!
//! The influence each point takes was derived at install, the order is a list
//! built there, and the buffers written are the pose's own. There is no
//! division in this module and no search: that is the whole of what deriving
//! at install bought (`docs/concerns/performance.md`, *The frame loop*).

use crate::influence::{Beneath, CageInfluence, Influences, ResolvedDeformer};
use crate::pose::{AccumulatedTransform, Pose};
use crate::resolve::Resolved;
use crate::tree::finite_offset;

/// Stage 6, over every deformer, outermost-last.
pub(crate) fn deforming(resolved: &Resolved, pose: &mut Pose) {
    for found in &resolved.influence.order {
        let deformer = &resolved.influence.deformers[*found];
        // The deformer's own accumulated transform, which carries a
        // displacement in its node space out into puppet space. Finite on
        // every path, because stage 5 guarantees it.
        let through = pose.transform(deformer.node);
        match &deformer.influences {
            Influences::Cage { columns, points } => {
                cage(pose, deformer, *columns, points, &through);
            }
            // A chain's half is task 4's, and is deliberately not stubbed as
            // a no-op: a chain at rest contributes zero, so a no-op would
            // make every fixture correct at rest with nothing betraying that
            // the walk is missing.
            Influences::Chain(_) => {}
        }
    }
}

/// One cage, over everything beneath it.
fn cage(
    pose: &mut Pose,
    deformer: &ResolvedDeformer,
    columns: u64,
    points: &[Option<CageInfluence>],
    through: &AccumulatedTransform,
) {
    // A grid wide enough to overflow a `usize` cannot be held in memory, and
    // the pass may not panic on a puppet claiming to be one: that cage moves
    // nothing.
    let Ok(columns) = usize::try_from(columns) else {
        return;
    };
    for run in &deformer.beneath {
        displace(pose, deformer, run, columns, points, through);
    }
}

/// One node's points, displaced by one cage.
fn displace(
    pose: &mut Pose,
    deformer: &ResolvedDeformer,
    run: &Beneath,
    columns: usize,
    points: &[Option<CageInfluence>],
    through: &AccumulatedTransform,
) {
    // The cage's own grid points move by the deformation bindings on it,
    // exactly as a part's vertices do — so what this reads is stage 4's
    // accumulated offsets on the cage's own node.
    let (grid, vertices) = pose.grid_and_geometry(deformer.node, run.node);
    for (at, vertex) in vertices.iter_mut().enumerate() {
        // A point this cage derived nothing for takes nothing from it. Short
        // of a run only for a puppet nothing validated, where the pass
        // contributes nothing rather than panicking.
        let Some(Some(influence)) = points.get(run.at + at) else {
            continue;
        };
        let Some(offset) = reconstruct(grid, columns, influence) else {
            continue;
        };
        let moved = through.linear_at(offset);
        let placed = [vertex[0] + moved[0], vertex[1] + moved[1]];
        // [I2](../../../docs/invariants.md): a contribution that overflows
        // contributes nothing, which is the rule stage 4's non-finite
        // deformation offset already takes. The full fallback table is task
        // 6's.
        if placed[0].is_finite() && placed[1].is_finite() {
            *vertex = placed;
        }
    }
}

/// One point's displacement in the cage's own node space: the bilinear
/// reconstruction of its cell's four grid offsets, at the coordinates derived
/// at install.
///
/// `None` where the cell's four corners are not all in the grid, which needs a
/// deformation buffer shorter than the cage's own point count — a puppet
/// nothing validated, where the point takes nothing rather than an offset read
/// off a neighbour.
fn reconstruct(grid: &[[f32; 2]], columns: usize, influence: &CageInfluence) -> Option<[f32; 2]> {
    let corner = usize::try_from(influence.corner(columns as u64)).ok()?;
    // The cell's other three corners: one further along axis zero, one row
    // further along axis one, and both. The trap this names is that a cage's
    // axes are `[columns, rows]` and its stored resolution names them the
    // other way round, which is why the index comes off `corner` rather than
    // being rebuilt here.
    let offsets = [
        *grid.get(corner)?,
        *grid.get(corner + 1)?,
        *grid.get(corner + columns)?,
        *grid.get(corner + columns + 1)?,
    ];
    let [u, v] = influence.coordinates;
    let weights = [(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v];
    let mut reconstructed = [0.0f32; 2];
    for (offset, weight) in offsets.iter().zip(weights) {
        // A non-finite offset contributes nothing, which is what
        // `docs/evaluation.md` section 4 means by a contribution that changes
        // nothing — and what keeps one overflowing grid point from taking the
        // whole cell with it.
        reconstructed[0] += weight * finite_offset(offset[0]);
        reconstructed[1] += weight * finite_offset(offset[1]);
    }
    Some(reconstructed)
}

#[cfg(test)]
mod tests {
    use rigel_format::{
        Axis, AxisPolarity, Binding, BindingKind, BindingValues, Cage, CompositionMode, Extensions,
        Id, Keypoint, Mesh, Node, NodeBody, Parameter, Part, Preserved, Puppet, TextureFlip,
        Transform,
    };

    use super::*;
    use crate::handle::NodeHandle;
    use crate::{composing, tree};

    /// The one parameter every fixture here drives, with two keypoints: the
    /// neutral one at zero, where every binding stores nothing, and one at
    /// one, where it stores the case's whole deformation. Driving it to one
    /// therefore reads the stored values exactly, so a hand-derived
    /// expectation is arithmetic on them and not on an interpolation.
    const PARAMETER: u64 = 20;

    fn node(id: u64, parent: u64, body: NodeBody) -> Node {
        Node {
            id: Id(id),
            parent: if parent == 0 { Id::NONE } else { Id(parent) },
            name: String::new(),
            transform: Transform {
                translation: [0.0, 0.0],
                rotation: 0.0,
                scale: [1.0, 1.0],
            },
            body,
            extensions: Extensions::default(),
        }
    }

    fn cage(id: u64, parent: u64, rows: u64, columns: u64, extent: [f64; 2]) -> Node {
        node(
            id,
            parent,
            NodeBody::Cage(Cage {
                rows,
                columns,
                extent,
            }),
        )
    }

    fn part(id: u64, parent: u64, vertices: Vec<[f64; 2]>) -> Node {
        let uvs = vec![[0.0, 0.0]; vertices.len()];
        node(
            id,
            parent,
            NodeBody::Part(Part {
                mesh: Mesh {
                    vertices,
                    uvs,
                    triangles: Vec::new(),
                },
                texture: Id(900),
                texture_flip: TextureFlip::default(),
                mask: Id::NONE,
                provenance: None,
            }),
        )
    }

    /// A `deformation` binding on a cage: no offset at the neutral keypoint
    /// and the stated offsets at the far one.
    fn deformation(id: u64, target: u64, grid: [u64; 2], offsets: Vec<[f64; 2]>) -> Binding {
        let rest = vec![[0.0, 0.0]; offsets.len()];
        Binding {
            id: Id(id),
            kind: BindingKind::Deformation,
            parameter: Id(PARAMETER),
            target: Id(target),
            values: BindingValues::Deformation(vec![rest, offsets]),
            stale: false,
            grid: Some(grid),
        }
    }

    fn puppet(nodes: Vec<Node>, bindings: Vec<Binding>) -> Puppet {
        let root = nodes[0].id;
        Puppet {
            id: Id(1),
            name: String::from("deforming"),
            high_water_mark: 1_000,
            root,
            gravity: 1.0,
            composition_mode: CompositionMode::Sum,
            declared_version: None,
            nodes,
            parameters: vec![Parameter {
                id: Id(PARAMETER),
                name: String::from("bend"),
                axes: vec![Axis {
                    range: [0.0, 1.0],
                    polarity: AxisPolarity::Unipolar,
                }],
                keypoints: vec![
                    Keypoint {
                        id: Id(200),
                        position: vec![0.0],
                        neutral: true,
                    },
                    Keypoint {
                        id: Id(201),
                        position: vec![1.0],
                        neutral: false,
                    },
                ],
                order: None,
                mappable: false,
            }],
            bindings,
            animations: Vec::new(),
            channel_mappings: Vec::new(),
            textures: Vec::new(),
            extensions: Extensions::default(),
            preserved: Preserved::default(),
        }
    }

    /// One whole pass over a puppet with the parameter held at a stated
    /// value: stages 3 and 4, then 5, then the geometry, then stage 6.
    fn evaluate(puppet: &Puppet, held: f32) -> (Resolved, Pose) {
        let resolved = Resolved::of(puppet).0;
        let mut pose = Pose::at_rest(&resolved);
        let parameter = resolved
            .parameter(Id(PARAMETER))
            .expect("the parameter resolves");
        pose.parameter_mut(parameter)[0] = held;
        composing::composing(puppet, &resolved, &mut pose);
        tree::tree_transform(&resolved, &mut pose);
        tree::geometry(&resolved, &mut pose);
        deforming(&resolved, &mut pose);
        (resolved, pose)
    }

    fn handle(resolved: &Resolved, id: u64) -> NodeHandle {
        resolved.node(Id(id)).expect("the node resolves")
    }

    fn geometry(resolved: &Resolved, pose: &Pose, id: u64) -> Vec<[f32; 2]> {
        pose.vertices(handle(resolved, id)).to_vec()
    }

    const CAGE: u64 = 1;
    const PART: u64 = 2;

    /// One cell, two units on each axis and centred on the origin, so a grid
    /// position is at `±1` and a bilinear coordinate is the point's own
    /// position taken from the first one and halved.
    ///
    /// The deformed grid moves **one corner** — the one at `[1, 1]`, which is
    /// the last in row-major order — so each point's displacement is that
    /// corner's bilinear weight times `[4, 8]` and nothing else. The weights
    /// at the vertices below are round fractions, derived by hand.
    fn one_cell(vertices: Vec<[f64; 2]>) -> Puppet {
        puppet(
            vec![cage(CAGE, 0, 2, 2, [2.0, 2.0]), part(PART, CAGE, vertices)],
            vec![deformation(
                300,
                CAGE,
                [2, 2],
                vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [4.0, 8.0]],
            )],
        )
    }

    /// **`CAGE-2`, hand-derived.** Each vertex is displaced by the moved
    /// corner's bilinear weight times its displacement, and by nothing else.
    ///
    /// The weights, from the coordinates the derivation gives — `u` and `v`
    /// are the position taken from `-1` and halved, and the corner's weight
    /// is `u * v`:
    ///
    /// | Vertex | `u`, `v` | Weight |
    /// |---|---|---|
    /// | `[-1, -1]` | 0, 0 | 0 |
    /// | `[0, 0]` | ½, ½ | ¼ |
    /// | `[0, 1]` | ½, 1 | ½ |
    /// | `[-0.5, 0]` | ¼, ½ | ⅛ |
    /// | `[1, 1]` | 1, 1 | 1 |
    ///
    /// A nearest-corner, inverse-distance or mean reconstruction agrees with
    /// bilinear at the corners and at the centre; `[0, 1]` and `[-0.5, 0]`
    /// are where they part.
    #[test]
    fn each_vertex_takes_the_hand_derived_bilinear_weight_of_the_moved_corner() {
        let subject = one_cell(vec![
            [-1.0, -1.0],
            [0.0, 0.0],
            [0.0, 1.0],
            [-0.5, 0.0],
            [1.0, 1.0],
        ]);
        let (resolved, pose) = evaluate(&subject, 1.0);
        assert_eq!(
            geometry(&resolved, &pose, PART),
            [
                [-1.0, -1.0],
                [0.25 * 4.0, 0.25 * 8.0],
                [0.0 + 0.5 * 4.0, 1.0 + 0.5 * 8.0],
                [-0.5 + 0.125 * 4.0, 0.0 + 0.125 * 8.0],
                [1.0 + 4.0, 1.0 + 8.0],
            ],
            "a vertex beneath the cage is not its rest position plus the moved \
             corner's bilinear weight times that corner's displacement"
        );
    }

    /// **`DEF-6`.** A cage nobody deformed contributes **exactly** zero to
    /// every point beneath it, at every parameter value and **including the
    /// points outside its extent**, where the identity map extrapolates to
    /// the identity.
    ///
    /// Exactly, not nearly: the reconstruction is of the grid's offsets, so
    /// zero offsets reconstruct to zero. Taking the difference of a
    /// reconstructed position and the rest position instead would leave a
    /// rounding residue here, and a cage used only to group art would move it.
    #[test]
    fn a_cage_nobody_deformed_contributes_exactly_zero_inside_and_outside() {
        let vertices = vec![
            [0.3, -0.7],
            [1.0, 1.0],
            [9.0, -11.0],
            [-1.0e6, 7.5],
            [0.1, 0.2],
        ];
        let subject = puppet(
            vec![
                cage(CAGE, 0, 3, 4, [2.0, 3.0]),
                part(PART, CAGE, vertices.clone()),
            ],
            Vec::new(),
        );
        let rest: Vec<[f32; 2]> = vertices
            .iter()
            .map(|[x, y]| [*x as f32, *y as f32])
            .collect();
        for held in [0.0, 0.5, 1.0] {
            let (resolved, pose) = evaluate(&subject, held);
            assert_eq!(
                geometry(&resolved, &pose, PART),
                rest,
                "an undeformed cage moved what is beneath it at {held}"
            );
        }
    }

    /// **`CAGE-4`.** Outside the cage the cell index is clamped and the
    /// coordinates are not, so the map is **linear extrapolation** from the
    /// nearest edge cell.
    ///
    /// Along the ray `v = 1` the offset is linear in `u` — zero at the corner
    /// at `u = 0` and `[4, 8]` at the one at `u = 1` — so the three samples
    /// at `u = 1`, `1.5` and `2` are an arithmetic progression. That fails
    /// both wrong builds at once: clamping the coordinates pins all three to
    /// `[4, 8]`, and a reconstruction that is not continuous at the boundary
    /// breaks the progression at its first step.
    #[test]
    fn outside_the_cage_the_reconstruction_is_linear_extrapolation() {
        let subject = one_cell(vec![[1.0, 1.0], [2.0, 1.0], [3.0, 1.0]]);
        let (resolved, pose) = evaluate(&subject, 1.0);
        let placed = geometry(&resolved, &pose, PART);
        assert_eq!(
            placed,
            [
                [1.0 + 4.0, 1.0 + 8.0],
                [2.0 + 6.0, 1.0 + 12.0],
                [3.0 + 8.0, 1.0 + 16.0]
            ],
            "a point beyond the extent is not the edge cell's linear extrapolation"
        );
        // Not pinned: the whole failure the row names is a build that clamps
        // the coordinates too, which puts all three at the boundary's own
        // displacement and tears the art exactly there.
        assert!(
            placed[2][1] - placed[1][1] > 0.0 && placed[1][1] - placed[0][1] > 0.0,
            "the points outside the extent are pinned to it: {placed:?}"
        );
    }

    /// **`CAGE-3`.** A point on a cell boundary reconstructs identically from
    /// either of the two cells that meet there, so cell attribution cannot
    /// tear the art along a grid line.
    ///
    /// Asserted on the reconstruction itself, with a grid whose offsets are
    /// **not affine across the grid** — the two cells on each axis carry
    /// unrelated offsets, so a build reading a boundary point from one cell's
    /// interior weights gives two different answers.
    #[test]
    fn a_point_on_a_cell_boundary_reconstructs_the_same_from_either_cell() {
        // Three by three, so there are two cells on each axis and an interior
        // grid line between them. Row-major, so index `row * 3 + column`.
        let grid = [
            [0.0, 0.0],
            [1.0, -2.0],
            [7.0, 3.0],
            [-4.0, 5.0],
            [2.0, 2.0],
            [-1.0, 0.5],
            [6.0, -6.0],
            [0.25, 8.0],
            [3.0, -3.0],
        ];
        for within in [0.0, 0.25, 0.5, 1.0] {
            let left = reconstruct(
                &grid,
                3,
                &CageInfluence {
                    cell: [0, 0],
                    coordinates: [1.0, within],
                },
            )
            .expect("the cell is in the grid");
            let right = reconstruct(
                &grid,
                3,
                &CageInfluence {
                    cell: [1, 0],
                    coordinates: [0.0, within],
                },
            )
            .expect("the cell is in the grid");
            assert_eq!(
                left, right,
                "a point on the interior grid line at {within} reconstructs differently \
                 from the two cells meeting there"
            );
        }
    }

    /// A cage's contribution is a displacement **in its own node space**, so
    /// the cage's own accumulated transform carries it into the frame — its
    /// linear part alone, a displacement taking no translation.
    ///
    /// The cage is turned a quarter and scaled, so a build adding the
    /// contribution in puppet space lands the vertex somewhere else entirely
    /// rather than slightly wrong.
    #[test]
    fn a_contribution_is_carried_into_the_frame_by_the_cages_own_transform() {
        let mut subject = one_cell(vec![[0.0, 0.0]]);
        subject.nodes[0].transform.rotation = std::f64::consts::FRAC_PI_2;
        subject.nodes[0].transform.scale = [2.0, 2.0];
        subject.nodes[0].transform.translation = [10.0, -10.0];
        let (resolved, pose) = evaluate(&subject, 1.0);

        // The contribution in the cage's own space is a quarter of `[4, 8]`.
        // A quarter turn takes `[x, y]` to `[-y, x]` and the scale doubles
        // it, so the displacement is `[-2 * 2, 2 * 1]`... derived by hand
        // from the cage's own transform rather than from this module.
        let placed = geometry(&resolved, &pose, PART)[0];
        let expected = [10.0 - 2.0 * 2.0, -10.0 + 2.0 * 1.0];
        assert!(
            (placed[0] - expected[0]).abs() < 1e-5 && (placed[1] - expected[1]).abs() < 1e-5,
            "the contribution is at {placed:?} and not the hand-derived {expected:?}"
        );
    }

    /// **The cage half of `NEST-1` and `NEST-3`.** Two nested cages each
    /// contribute at the point's **rest** coordinates and the contributions
    /// sum; the inner one's displacement does not relocate the point for the
    /// outer one.
    ///
    /// The inner cage moves the point by a quarter of `[4, 8]`, which is far
    /// enough across the outer cage that a build carrying the point through
    /// the inner deformer and re-deriving its cell would read a different
    /// weight from the outer one. The outer cage's weight here is the one at
    /// the point's rest position, derived by hand.
    #[test]
    fn nested_cages_each_contribute_at_the_points_rest_coordinates_and_sum() {
        const OUTER: u64 = 1;
        const INNER: u64 = 2;
        const UNDER: u64 = 3;
        // The outer cage is eight units across — grid positions at `±4` — so
        // the point at the origin sits at `u = v = ½` of its one cell; the
        // inner is two units across and the point sits at `u = v = ½` of
        // that too.
        let subject = puppet(
            vec![
                cage(OUTER, 0, 2, 2, [8.0, 8.0]),
                cage(INNER, OUTER, 2, 2, [2.0, 2.0]),
                part(UNDER, INNER, vec![[0.0, 0.0]]),
            ],
            vec![
                deformation(
                    300,
                    OUTER,
                    [2, 2],
                    vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [16.0, 0.0]],
                ),
                deformation(
                    301,
                    INNER,
                    [2, 2],
                    vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [4.0, 8.0]],
                ),
            ],
        );
        let (resolved, pose) = evaluate(&subject, 1.0);

        // The inner cage's quarter of `[4, 8]` plus the outer cage's quarter
        // of `[16, 0]`, both at the point's own rest position.
        assert_eq!(
            geometry(&resolved, &pose, UNDER),
            [[1.0 + 4.0, 2.0 + 0.0]],
            "a point beneath two cages did not take the sum of two rest-derived \
             contributions"
        );

        // And the outer cage reaches the inner cage's **own grid points**,
        // which are geometry like any other: the inner cage's top-right
        // corner sits at `[1, 1]`, which is `u = v = 5/8` of the outer cell,
        // so it takes `25/64` of `[16, 0]` — plus the offset the binding on
        // the inner cage put on it.
        let grid = geometry(&resolved, &pose, INNER);
        let expected = [1.0 + 4.0 + 16.0 * 0.625 * 0.625, 1.0 + 8.0];
        assert!(
            (grid[3][0] - expected[0]).abs() < 1e-5 && (grid[3][1] - expected[1]).abs() < 1e-5,
            "the inner cage's own grid point is at {:?} and not {expected:?}",
            grid[3]
        );
    }

    /// **The order of the sum is fixed by the data** (`NEST-3`): a point
    /// beneath nested deformers sums **outermost-last**, and the fixture's
    /// contributions differ by grouping.
    ///
    /// The three contributions are chosen so that `f32` addition is not
    /// associative over them, which is `DET-4`'s own shape. The point's rest
    /// position is `1`, the innermost cage adds `1e8`, the middle one takes
    /// it away and the outermost adds `1`:
    ///
    /// - innermost first — `1 + 1e8` rounds back to `1e8`, less `1e8` is
    ///   `0`, plus the outermost's `1` is **`1`**;
    /// - root-down — `1 + 1` is `2`, less `1e8` rounds to `-1e8`, plus `1e8`
    ///   is `0`.
    #[test]
    fn nested_contributions_sum_outermost_last() {
        const OUTER: u64 = 1;
        const MIDDLE: u64 = 2;
        const INNER: u64 = 3;
        const UNDER: u64 = 4;
        // One corner carries the whole value and the point sits on it, so
        // each cage's contribution is that corner's offset exactly and the
        // sum is of three stored numbers.
        let corner = |value: f64| vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [value, 0.0]];
        let subject = puppet(
            vec![
                cage(OUTER, 0, 2, 2, [2.0, 2.0]),
                cage(MIDDLE, OUTER, 2, 2, [2.0, 2.0]),
                cage(INNER, MIDDLE, 2, 2, [2.0, 2.0]),
                part(UNDER, INNER, vec![[1.0, 1.0]]),
            ],
            vec![
                deformation(300, OUTER, [2, 2], corner(1.0)),
                deformation(301, MIDDLE, [2, 2], corner(-1.0e8)),
                deformation(302, INNER, [2, 2], corner(1.0e8)),
            ],
        );
        let (resolved, pose) = evaluate(&subject, 1.0);
        assert_eq!(
            geometry(&resolved, &pose, UNDER)[0][0],
            1.0,
            "the nested sum was not taken outermost-last"
        );
    }

    /// A cage with no cell to locate a point in derives nothing, so it
    /// contributes nothing — and the points beneath it are still placed.
    #[test]
    fn a_cage_with_no_cell_contributes_nothing() {
        let subject = puppet(
            vec![
                cage(CAGE, 0, 1, 1, [2.0, 2.0]),
                part(PART, CAGE, vec![[0.5, 0.5]]),
            ],
            vec![deformation(300, CAGE, [1, 1], vec![[4.0, 8.0]])],
        );
        let (resolved, pose) = evaluate(&subject, 1.0);
        assert_eq!(geometry(&resolved, &pose, PART), [[0.5, 0.5]]);
    }

    /// A grid offset that overflows contributes nothing, and does not take
    /// the rest of its cell with it: the point still lands somewhere finite.
    ///
    /// [I2](../../../docs/invariants.md) is the cliff — a `NaN` reaching the
    /// render surface is what it forbids on every path.
    #[test]
    fn a_non_finite_grid_offset_contributes_nothing() {
        let subject = one_cell(vec![[0.0, 0.0]]);
        let resolved = Resolved::of(&subject).0;
        let mut pose = Pose::at_rest(&resolved);
        pose.deformation_mut(handle(&resolved, CAGE))[3] = [f32::NAN, f32::INFINITY];
        pose.deformation_mut(handle(&resolved, CAGE))[1] = [8.0, 0.0];
        tree::tree_transform(&resolved, &mut pose);
        tree::geometry(&resolved, &mut pose);
        deforming(&resolved, &mut pose);
        assert_eq!(
            geometry(&resolved, &pose, PART),
            [[0.25 * 8.0, 0.0]],
            "a non-finite grid offset reached geometry, or took its cell with it"
        );
    }

    /// **`CAGE-9`.** A part meshed as a four-vertex quad **bends**, which is
    /// the whole case a cage exists for: an audience that cuts art into
    /// simple repeated shapes.
    ///
    /// The four corners take four different displacements, and the quad is
    /// no longer a parallelogram afterwards — `v00 + v11` no longer equals
    /// `v10 + v01`. One affine map preserves that relation whatever else it
    /// does, so a model able to apply only one map to a part fails here
    /// however it is written. The bilinear map's cross term is what breaks
    /// it, and the cross term is `o00 - o10 - o01 + o11` of the cell's own
    /// offsets.
    ///
    /// Structural rather than a value: `CAGE-2` above already pins the
    /// reconstruction to a hand-derived number, and what this row is about
    /// is the shape of the result.
    #[test]
    fn a_four_vertex_quad_bends_rather_than_shears() {
        // One cell, four units across, so the quad sits inside it at
        // `u` of ¼ and ¾ and `v` of ¼ and ⅞ — deliberately not symmetric
        // about the cell's centre, or the four weights pair off and the
        // parallelogram survives a map that is not affine.
        let subject = puppet(
            vec![
                cage(CAGE, 0, 2, 2, [4.0, 4.0]),
                part(
                    PART,
                    CAGE,
                    vec![[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.5], [1.0, 1.5]],
                ),
            ],
            vec![deformation(
                300,
                CAGE,
                [2, 2],
                vec![[0.0, 0.0], [1.0, -1.0], [-2.0, 0.0], [4.0, 8.0]],
            )],
        );
        let rest = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.5], [1.0, 1.5]];
        let (resolved, pose) = evaluate(&subject, 1.0);
        let corners = geometry(&resolved, &pose, PART);

        let moved: Vec<[f32; 2]> = corners
            .iter()
            .zip(rest)
            .map(|(placed, rest): (&[f32; 2], [f32; 2])| [placed[0] - rest[0], placed[1] - rest[1]])
            .collect();
        for (at, displacement) in moved.iter().enumerate() {
            for other in &moved[at + 1..] {
                assert_ne!(
                    displacement, other,
                    "two of the quad's corners took the same displacement: {moved:?}"
                );
            }
        }
        let diagonal = [
            corners[0][0] + corners[3][0] - corners[1][0] - corners[2][0],
            corners[0][1] + corners[3][1] - corners[1][1] - corners[2][1],
        ];
        assert!(
            diagonal[0].abs() + diagonal[1].abs() > 1e-3,
            "the quad stayed a parallelogram, so it sheared rather than bent: {corners:?}"
        );
    }

    /// **The evaluated half of `CAGE-8`.** A cage holds its own grid and does
    /// not expose what is beneath it, so **reordering its children leaves
    /// the evaluated geometry identical**.
    ///
    /// The wrong build indexes offsets by position in a concatenation
    /// derived from the tree, which re-permutes every offset onto a
    /// different vertex the moment two children swap — and nothing in the
    /// file changes.
    #[test]
    fn reordering_a_cages_children_leaves_the_evaluated_geometry_identical() {
        const FIRST: u64 = 2;
        const SECOND: u64 = 3;
        let built = |reversed: bool| {
            let mut children = vec![
                part(FIRST, CAGE, vec![[0.0, 0.0], [0.5, -0.25]]),
                part(SECOND, CAGE, vec![[-0.5, 0.75], [1.0, 1.0]]),
            ];
            if reversed {
                children.reverse();
            }
            let mut nodes = vec![cage(CAGE, 0, 2, 2, [2.0, 2.0])];
            nodes.extend(children);
            puppet(
                nodes,
                vec![deformation(
                    300,
                    CAGE,
                    [2, 2],
                    vec![[1.0, 0.0], [0.0, 2.0], [-3.0, 0.0], [4.0, 8.0]],
                )],
            )
        };
        let (stored, stored_pose) = evaluate(&built(false), 1.0);
        let (reversed, reversed_pose) = evaluate(&built(true), 1.0);
        for id in [FIRST, SECOND] {
            assert_eq!(
                geometry(&stored, &stored_pose, id),
                geometry(&reversed, &reversed_pose, id),
                "reordering the cage's children moved the points of node {id}"
            );
        }
    }
}
