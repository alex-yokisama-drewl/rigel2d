//! Stage 5: the tree transform, and the geometry it leaves for stage 7.
//!
//! `docs/evaluation.md` section 5–6: **transforms accumulate from the root
//! down by composing matrices**, each node's own matrix being the one stage 4
//! built for it. This is the opposite answer to stage 4's and the document
//! gives the reason: two bindings rotating one node have no order a rigger can
//! see, while a parent and a child do — the tree states it — and composing
//! components down the tree would be wrong rather than merely different,
//! because a child's local translation has to be rotated and scaled by its
//! parent before it means anything.
//!
//! # The form this stage accumulates in
//!
//! An [`AccumulatedTransform`]: an affine matrix, the linear part held as two
//! columns with the translation beside it. [`compose`] is the matrix product
//! and nothing here approximates it.
//!
//! **A triple could not hold the result.** The product of an unevenly scaled
//! ancestor with a rotated descendant is a **shear**, and a
//! translate-rotate-scale triple has no slot for one. Stage 5 accumulated into
//! a triple until task 6c, matching the product wherever an ancestor's scale
//! was uniform or its descendants unrotated and approximating it otherwise —
//! which is precisely the case matrix composition was chosen for.
//! `a_rotated_descendant_of_an_unevenly_scaled_ancestor_shears` is the test
//! that holds the two apart.
//!
//! **A node's own composed transform stays a triple**, and must: stage 4
//! refuses matrix composition on purpose, and `PHYS-2` reads
//! [`crate::Pose::composed_transform`] for exactly that reason. The matrix is
//! built once per node, here, out of the components stage 4 accumulated —
//! which is what `docs/evaluation.md` section 4 means by *the matrix is built
//! once, afterwards*.
//!
//! Nothing downstream decomposes it. [`place`] applies it to a point, and
//! physics reads its translation column, which is the node's origin and so its
//! [anchor](../../../docs/vocabulary.md). There is no angle or scale to read
//! back out of a shear, and nothing asks for one.
//!
//! # Geometry is where [I2](../../../docs/invariants.md) bites
//!
//! Stage 4 lets a non-finite contribution through: a binding whose values
//! overflow `f32`, or a parameter at an extreme multiplied into a scale,
//! reaches `composed_transform` and `deformation` non-finite, and
//! `docs/evaluation.md`'s non-finite rule is **stage 2's clamp** rather than
//! this. So the guard is here, where geometry is produced, and it takes the
//! shape the document already uses for a non-finite physics state: **that
//! node is evaluated at rest for the frame**.
//!
//! Three fallbacks, each finite by construction, so that every coordinate
//! this module writes is finite for every file:
//!
//! | Where | Falls back to |
//! |---|---|
//! | A node's own composed transform | Its **authored** transform, which a load has already checked is finite once narrowed (`VAL-18`), and whose matrix is finite with it ([`AccumulatedTransform::of`]) |
//! | The composition with its parent, if that overflows anyway | The **parent's** accumulated matrix, finite by induction from the root |
//! | A vertex, if the transform overflows it | The node's **origin**, which is that matrix's translation column |
//!
//! A non-finite deformation offset contributes nothing, which is what
//! `docs/evaluation.md` section 4 means by a contribution that changes
//! nothing.
//!
//! # Stage 6 is not here
//!
//! A deformer contributes a displacement taken from a point's rest
//! coordinates to everything beneath it, which is [`crate::deforming`]'s and
//! runs over this module's output: the geometry here is what a node's own
//! vertices, deformation and transform give, before any deformer above it has
//! been applied.
//!
//! # Nothing here allocates, resolves a name, or searches by identifier
//!
//! The preorder is computed at install and so are the rest vertices, the rest
//! matrices and the spans; the buffers written are the pose's own.

use crate::handle::NodeHandle;
use crate::pose::{AccumulatedTransform, Pose, PosedTransform};
use crate::resolve::Resolved;

/// Stage 5, over every node in the tree's own preorder.
///
/// Preorder is what makes one pass enough: a node's parent has its accumulated
/// transform before the node is reached. It is
/// [`Resolved::preorder`] — computed at install, siblings in their stored
/// order — and never the stored order, which coincides with it only in a
/// canonical file.
pub(crate) fn tree_transform(resolved: &Resolved, pose: &mut Pose) {
    for node in &resolved.preorder {
        let composed = pose.composed_transform(*node);
        // A node whose own composition went non-finite is evaluated at rest
        // for this frame, which is the rule `docs/evaluation.md` already
        // states for a non-finite physics state.
        let composed = if finite(&composed) {
            composed
        } else {
            resolved.rest_transforms[node.0]
        };
        // The matrix is built once, here, from the components stage 4
        // accumulated — and it is finite because that triple is.
        let own = AccumulatedTransform::of(&composed);
        let accumulated = match resolved.nodes[node.0].parent {
            Some(parent) if parent != *node => {
                let above = pose.transform(parent);
                let product = compose(&above, &own);
                // Finite by induction everywhere the product does not overflow
                // on its own; where it does, the node collapses onto its
                // parent rather than reaching geometry non-finite.
                if product.finite() { product } else { above }
            }
            // A root composes with nothing, so its own matrix is its
            // accumulated one.
            _ => own,
        };
        pose.set_transform(*node, accumulated);
    }
}

/// Each node's evaluated geometry: its rest vertices with stage 4's
/// deformation and stage 5's transform applied, in puppet space.
///
/// Walked in stored order, which decides nothing — each node's geometry is its
/// own vertices and its own transform, and no node reads another's.
pub(crate) fn geometry(resolved: &Resolved, pose: &mut Pose) {
    for at in 0..resolved.nodes.len() {
        let node = NodeHandle(at);
        let rest = &resolved.rest_vertices[resolved.node_spans[at]..resolved.node_spans[at + 1]];
        if rest.is_empty() {
            continue;
        }
        let transform = pose.transform(node);
        let (offsets, vertices) = pose.geometry_mut(node);
        for (at, vertex) in vertices.iter_mut().enumerate() {
            // A deformation offset is a per-vertex offset **from the rest
            // pose**, in the mesh's own space, so it is added before the
            // node's transform is applied. A non-finite one contributes
            // nothing.
            let offset = offsets.get(at).copied().unwrap_or([0.0, 0.0]);
            let local = [
                rest[at][0] + finite_offset(offset[0]),
                rest[at][1] + finite_offset(offset[1]),
            ];
            *vertex = place(&transform, local);
        }
    }
}

/// A parent's accumulated matrix composed with a child's own: the matrix
/// product, `above * own`.
///
/// Each of the child's columns is carried through the parent's linear part,
/// and its translation through the whole affine map — which is the clause the
/// document names, a rotated parent carrying its child around with it.
///
/// **Nothing about the result is decomposed back into an angle and a scale**,
/// and under a shear there would be nothing to decompose it into. See the
/// module documentation.
pub(crate) fn compose(
    above: &AccumulatedTransform,
    own: &AccumulatedTransform,
) -> AccumulatedTransform {
    let origin = above.linear_at(own.translation);
    AccumulatedTransform {
        linear: [
            above.linear_at(own.linear[0]),
            above.linear_at(own.linear[1]),
        ],
        translation: [
            above.translation[0] + origin[0],
            above.translation[1] + origin[1],
        ],
    }
}

/// One point of a node's own mesh, in puppet space.
///
/// The accumulated matrix applied to the point: its linear part, then its
/// translation column. **No decomposition** — a shear has no angle and no
/// per-axis scale to apply in turn, which is the whole reason the accumulated
/// form is a matrix.
///
/// A coordinate that overflows falls back to the node's origin, which is that
/// matrix's translation column and is finite: geometry is the cliff
/// [I2](../../../docs/invariants.md) guards, and a `NaN` reaching the render
/// surface is what it forbids on every failure path.
fn place(transform: &AccumulatedTransform, local: [f32; 2]) -> [f32; 2] {
    let linear = transform.linear_at(local);
    let placed = [
        transform.translation[0] + linear[0],
        transform.translation[1] + linear[1],
    ];
    if placed[0].is_finite() && placed[1].is_finite() {
        placed
    } else {
        transform.translation
    }
}

/// Whether every component of a node's **own** composed transform is a finite
/// number.
///
/// The accumulated form answers for itself — [`AccumulatedTransform::finite`].
fn finite(transform: &PosedTransform) -> bool {
    transform.translation[0].is_finite()
        && transform.translation[1].is_finite()
        && transform.rotation.is_finite()
        && transform.scale[0].is_finite()
        && transform.scale[1].is_finite()
}

/// A deformation offset, or zero where it is not a finite number.
///
/// Stage 6 takes the same rule for a cage's grid offsets, which are the same
/// quantity read from the same buffer ([`crate::deforming`]).
pub(crate) fn finite_offset(offset: f32) -> f32 {
    if offset.is_finite() { offset } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use rigel_format::{
        CompositionMode, Extensions, Id, Mesh, Node, NodeBody, Part, Preserved, Puppet,
        TextureFlip, Transform,
    };

    use super::*;

    const ROOT: u64 = 1;
    const MIDDLE: u64 = 2;
    const LEAF: u64 = 3;

    fn transform(translation: [f64; 2], rotation: f64, scale: [f64; 2]) -> Transform {
        Transform {
            translation,
            rotation,
            scale,
        }
    }

    fn part(id: u64, parent: u64, transform: Transform, vertices: Vec<[f64; 2]>) -> Node {
        Node {
            id: Id(id),
            parent: if parent == 0 { Id::NONE } else { Id(parent) },
            name: format!("node-{id}"),
            transform,
            body: NodeBody::Part(Part {
                mesh: Mesh {
                    uvs: vertices.clone(),
                    vertices,
                    triangles: Vec::new(),
                },
                texture: Id::NONE,
                texture_flip: TextureFlip::default(),
                opacity: rigel_format::DEFAULT_OPACITY,
                blend_mode: rigel_format::BlendMode::Normal,
                masks: Vec::new(),
                provenance: None,
            }),
            extensions: Extensions::default(),
        }
    }

    /// A three-deep chain, each node a part with one vertex at its own
    /// origin, so that a vertex reads back as the node's placement.
    ///
    /// Stored **out of preorder** — the leaf before the node that contains
    /// it — because stage 5 walks the tree's preorder and the stored order
    /// coincides with it only in a canonical file.
    fn subject(middle: Transform, leaf: Transform) -> Puppet {
        Puppet {
            id: Id(100),
            name: "subject".to_owned(),
            high_water_mark: 1_000,
            root: Id(ROOT),
            gravity: 1.0,
            composition_mode: CompositionMode::Sum,
            declared_version: None,
            nodes: vec![
                part(LEAF, MIDDLE, leaf, vec![[0.0, 0.0]]),
                part(ROOT, 0, transform([0.0, 0.0], 0.0, [1.0, 1.0]), Vec::new()),
                part(MIDDLE, ROOT, middle, vec![[0.0, 0.0]]),
            ],
            parameters: Vec::new(),
            bindings: Vec::new(),
            animations: Vec::new(),
            channel_mappings: Vec::new(),
            textures: Vec::new(),
            extensions: Extensions::default(),
            preserved: Preserved::default(),
        }
    }

    /// Runs stage 5 and the geometry over a puppet at rest, with each stated
    /// node's **own** composed transform overwritten first — which is what
    /// stage 4 would have left there.
    fn evaluate(puppet: &Puppet, composed: &[(u64, PosedTransform)]) -> (Resolved, Pose) {
        let resolved = Resolved::of(puppet).0;
        let mut pose = Pose::at_rest(&resolved);
        for (id, transform) in composed {
            let node = resolved.node(Id(*id)).expect("the node resolves");
            *pose.composed_mut(node) = *transform;
        }
        tree_transform(&resolved, &mut pose);
        geometry(&resolved, &mut pose);
        (resolved, pose)
    }

    fn handle(resolved: &Resolved, id: u64) -> NodeHandle {
        resolved.node(Id(id)).expect("the node resolves")
    }

    /// A quarter turn, where the difference between composing and adding is a
    /// whole axis rather than a rounding.
    const QUARTER: f32 = std::f32::consts::FRAC_PI_2;

    #[test]
    fn a_childs_translation_is_rotated_by_its_parent() {
        let puppet = subject(
            transform([5.0, 0.0], f64::from(QUARTER), [1.0, 1.0]),
            transform([10.0, 0.0], 0.0, [1.0, 1.0]),
        );
        let (resolved, pose) = evaluate(&puppet, &[]);

        // Added componentwise this would be [15.0, 0.0]: the parent's quarter
        // turn would fail to carry its child around with it.
        let leaf = pose.transform(handle(&resolved, LEAF));
        assert!(
            (leaf.translation[0] - 5.0).abs() < 1e-5 && (leaf.translation[1] - 10.0).abs() < 1e-5,
            "the child was not rotated by its parent: {:?}",
            leaf.translation
        );
    }

    #[test]
    fn a_childs_translation_is_scaled_by_its_parent() {
        let puppet = subject(
            transform([0.0, 0.0], 0.0, [3.0, 2.0]),
            transform([10.0, 4.0], 0.0, [1.0, 1.0]),
        );
        let (resolved, pose) = evaluate(&puppet, &[]);
        assert_eq!(
            pose.transform(handle(&resolved, LEAF)).translation,
            [30.0, 8.0],
            "the child's local translation was not scaled by its parent"
        );
    }

    /// A rotation and a **uniform** scale compose down the tree into the
    /// matrix of the summed angle and the multiplied scale.
    ///
    /// This is the case where the matrix product and a translate-rotate-scale
    /// triple agree, and the agreement is not general — see
    /// [`a_rotated_descendant_of_an_unevenly_scaled_ancestor_shears`] for
    /// where it ends. The expectation is built from the angle and the scale a
    /// rigger would predict, never from what this module returns.
    #[test]
    fn a_rotation_and_a_uniform_scale_compose_as_the_angle_and_the_scale_predict() {
        let puppet = subject(
            transform([0.0, 0.0], 0.25, [2.0, 2.0]),
            transform([0.0, 0.0], 0.5, [3.0, 3.0]),
        );
        let (resolved, pose) = evaluate(&puppet, &[]);
        let leaf = pose.transform(handle(&resolved, LEAF));

        let (sin, cos) = 0.75f32.sin_cos();
        let expected = [[6.0 * cos, 6.0 * sin], [6.0 * -sin, 6.0 * cos]];
        for (column, (was, wanted)) in leaf.linear.iter().zip(expected).enumerate() {
            assert!(
                (was[0] - wanted[0]).abs() < 1e-5 && (was[1] - wanted[1]).abs() < 1e-5,
                "column {column} is {was:?} and not the predicted {wanted:?}"
            );
        }
    }

    /// **An unevenly scaled ancestor with a rotated descendant composes to a
    /// shear**, and the accumulated form holds it.
    ///
    /// This is the one case the two readings of `docs/evaluation.md`
    /// section 5–6 differ on, and no fixture has it. A matrix product is what
    /// the document specifies; a translate-rotate-scale triple — what stage 5
    /// accumulated into before task 6c — has **no slot for a shear**, so it
    /// could only approximate this and did: it would scale the descendant's
    /// own axes *after* rotating them instead of before, which is a different
    /// pose rather than a rounding.
    ///
    /// Derived by hand. The ancestor's matrix has columns `[2, 0]` and
    /// `[0, 1]`; the descendant's eighth turn has columns `[c, c]` and
    /// `[-c, c]` for `c = cos 45° = √2/2`. Carrying each of the descendant's
    /// columns through the ancestor's scale gives `[2c, c]` and `[-2c, c]` —
    /// whose dot product is `-4c² + c² = -1.5`, so the columns are **not
    /// perpendicular** and no rotation-and-scale describes them.
    ///
    /// A triple would have given the matrix of *angle 45°, scale [2, 1]*,
    /// whose columns are `[2c, 2c]` and `[-c, c]`: it agrees on neither.
    #[test]
    fn a_rotated_descendant_of_an_unevenly_scaled_ancestor_shears() {
        let eighth = std::f32::consts::FRAC_PI_4;
        let mut puppet = subject(
            transform([0.0, 0.0], 0.0, [2.0, 1.0]),
            transform([0.0, 0.0], f64::from(eighth), [1.0, 1.0]),
        );
        // The leaf is stored first, and its one vertex sits on its own x axis
        // so that the placement reads the sheared column rather than the
        // origin.
        puppet.nodes[0] = part(
            LEAF,
            MIDDLE,
            transform([0.0, 0.0], f64::from(eighth), [1.0, 1.0]),
            vec![[1.0, 0.0]],
        );
        let (resolved, pose) = evaluate(&puppet, &[]);
        let leaf = pose.transform(handle(&resolved, LEAF));

        let c = std::f32::consts::FRAC_1_SQRT_2;
        let expected = [[2.0 * c, c], [2.0 * -c, c]];
        for (column, (was, wanted)) in leaf.linear.iter().zip(expected).enumerate() {
            assert!(
                (was[0] - wanted[0]).abs() < 1e-5 && (was[1] - wanted[1]).abs() < 1e-5,
                "column {column} is {was:?} and not the hand-derived {wanted:?}"
            );
        }
        // The columns a triple cannot hold: perpendicular columns have a zero
        // dot product, and these do not.
        let dot = leaf.linear[0][0] * leaf.linear[1][0] + leaf.linear[0][1] * leaf.linear[1][1];
        assert!(
            (dot + 1.5).abs() < 1e-5,
            "the accumulated transform is not the shear it was derived to be: {dot}"
        );

        // And the vertex it places: the leaf's own x axis, carried through the
        // ancestor's uneven scale. A triple would have put it at [2c, 2c].
        let placed = pose.vertices(handle(&resolved, LEAF))[0];
        assert!(
            (placed[0] - 2.0 * c).abs() < 1e-5 && (placed[1] - c).abs() < 1e-5,
            "the sheared vertex is at {placed:?} and not the hand-derived [{}, {c}]",
            2.0 * c
        );
    }

    #[test]
    fn a_node_accumulates_from_its_own_composed_transform_and_not_its_authored_one() {
        let puppet = subject(
            transform([0.0, 0.0], 0.0, [1.0, 1.0]),
            transform([0.0, 0.0], 0.0, [1.0, 1.0]),
        );
        // What stage 4 would have left on the middle node: a binding's
        // contribution summed onto its authored transform.
        let (resolved, pose) = evaluate(
            &puppet,
            &[(
                MIDDLE,
                PosedTransform {
                    translation: [7.0, -3.0],
                    rotation: 0.0,
                    scale: [1.0, 1.0],
                },
            )],
        );
        assert_eq!(
            pose.transform(handle(&resolved, LEAF)).translation,
            [7.0, -3.0],
            "a descendant did not move with the node a binding moved"
        );
    }

    #[test]
    fn geometry_is_the_rest_vertices_with_the_deformation_and_the_transform() {
        let puppet = subject(
            transform([0.0, 0.0], 0.0, [2.0, 2.0]),
            transform([1.0, 1.0], 0.0, [1.0, 1.0]),
        );
        let resolved = Resolved::of(&puppet).0;
        let mut pose = Pose::at_rest(&resolved);
        let leaf = handle(&resolved, LEAF);
        // Stage 4's output: one offset, in the mesh's own space.
        pose.deformation_mut(leaf)[0] = [3.0, 0.0];
        tree_transform(&resolved, &mut pose);
        geometry(&resolved, &mut pose);

        // The offset is in the leaf's own space, so the leaf's scale — which
        // is its parent's — applies to it: (0 + 3) scaled by 2 and placed at
        // the leaf's origin, which is [1, 1] scaled by 2.
        assert_eq!(
            pose.vertices(leaf),
            [[8.0, 2.0]],
            "geometry is not the rest vertex, the offset and the transform"
        );
    }

    #[test]
    fn a_node_with_no_mesh_has_no_geometry() {
        let puppet = subject(
            transform([0.0, 0.0], 0.0, [1.0, 1.0]),
            transform([0.0, 0.0], 0.0, [1.0, 1.0]),
        );
        let (resolved, pose) = evaluate(&puppet, &[]);
        assert!(pose.vertices(handle(&resolved, ROOT)).is_empty());
    }

    #[test]
    fn a_non_finite_composed_transform_rests_that_node_and_its_descendants() {
        let puppet = subject(
            transform([5.0, 0.0], 0.0, [1.0, 1.0]),
            transform([2.0, 0.0], 0.0, [1.0, 1.0]),
        );
        let (resolved, pose) = evaluate(
            &puppet,
            &[(
                MIDDLE,
                PosedTransform {
                    translation: [f32::NAN, f32::INFINITY],
                    rotation: 0.0,
                    scale: [1.0, 1.0],
                },
            )],
        );
        // The authored transform, which is what *resets to rest for the
        // frame* means — and the descendant is placed from it rather than
        // from a NaN.
        assert_eq!(
            pose.transform(handle(&resolved, MIDDLE)).translation,
            [5.0, 0.0]
        );
        assert_eq!(
            pose.transform(handle(&resolved, LEAF)).translation,
            [7.0, 0.0]
        );
        assert_eq!(pose.vertices(handle(&resolved, LEAF)), [[7.0, 0.0]]);
    }

    #[test]
    fn a_composition_that_overflows_collapses_the_node_onto_its_parent() {
        let puppet = subject(
            transform([3.0e38, 0.0], 0.0, [1.0, 1.0]),
            transform([3.0e38, 0.0], 0.0, [1.0, 1.0]),
        );
        let (resolved, pose) = evaluate(&puppet, &[]);
        let leaf = pose.transform(handle(&resolved, LEAF));
        assert!(
            leaf.translation[0].is_finite(),
            "an overflowing composition reached the pose"
        );
        assert_eq!(leaf.translation, [3.0e38, 0.0], "the parent's own place");
    }

    #[test]
    fn a_vertex_that_overflows_falls_back_to_the_nodes_origin() {
        let mut puppet = subject(
            transform([1.0, 2.0], 0.0, [1.0e30, 1.0]),
            transform([0.0, 0.0], 0.0, [1.0, 1.0]),
        );
        // A vertex far enough out that the scale above it overflows `f32`.
        puppet.nodes[2] = part(
            MIDDLE,
            ROOT,
            transform([1.0, 2.0], 0.0, [1.0e30, 1.0]),
            vec![[1.0e30, 0.0]],
        );
        let (resolved, pose) = evaluate(&puppet, &[]);
        assert_eq!(
            pose.vertices(handle(&resolved, MIDDLE)),
            [[1.0, 2.0]],
            "a non-finite vertex reached geometry"
        );
    }

    #[test]
    fn an_installed_puppet_is_posed_at_rest_before_the_first_frame() {
        let puppet = subject(
            transform([0.0, 0.0], 0.0, [2.0, 2.0]),
            transform([3.0, 4.0], 0.0, [1.0, 1.0]),
        );
        let runtime = crate::Runtime::install(puppet);
        let leaf = runtime.node(Id(LEAF)).expect("the node resolves");
        // Not a buffer of zeros: `Runtime::pose` before the first `advance` is
        // the puppet at rest, which is what a caller rendering an installed
        // puppet that has not been advanced would draw.
        assert_eq!(runtime.pose().transform(leaf).translation, [6.0, 8.0]);
        assert_eq!(runtime.pose().vertices(leaf), [[6.0, 8.0]]);
    }

    #[test]
    fn a_non_finite_deformation_offset_contributes_nothing() {
        let puppet = subject(
            transform([0.0, 0.0], 0.0, [1.0, 1.0]),
            transform([4.0, 5.0], 0.0, [1.0, 1.0]),
        );
        let resolved = Resolved::of(&puppet).0;
        let mut pose = Pose::at_rest(&resolved);
        let leaf = handle(&resolved, LEAF);
        pose.deformation_mut(leaf)[0] = [f32::NAN, f32::INFINITY];
        tree_transform(&resolved, &mut pose);
        geometry(&resolved, &mut pose);
        assert_eq!(
            pose.vertices(leaf),
            [[4.0, 5.0]],
            "a non-finite offset moved the vertex instead of contributing nothing"
        );
    }
}
