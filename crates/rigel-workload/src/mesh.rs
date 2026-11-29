//! Meshes with an exact vertex and triangle count.
//!
//! The *Vertices* and *Triangles* rows are totals over the puppet, and the
//! loaded puppet has to reproduce both. So a mesh here is built to a count
//! rather than to a shape, and the shape is whatever carries the count.
//!
//! **Why a disc and not a grid.** The corpus ratio is about 1.47 triangles per
//! vertex. A rectangular grid of `r × c` vertices carries `2(r-1)(c-1)`
//! triangles, which at the reference's thirty-odd vertices per part is a ratio
//! of about 1.39 — *below* the corpus, and no choice of aspect raises it. The
//! shortfall is boundary: a grid of that size is almost all edge, and every
//! boundary vertex is one fewer triangle. Concentric rings put the vertices
//! inside, where a planar triangulation's `2V - 2 - boundary` ceiling can
//! actually be approached, and reach about 1.9 at the same vertex count.

/// The fewest vertices a mesh can carry: a centre and a ring of three.
pub const LEAST_VERTICES: usize = 4;

/// One part's mesh.
pub struct Mesh {
    /// Positions in the texture's authored pixel space.
    pub vertices: Vec<[f64; 2]>,
    /// Triples of indices into [`Mesh::vertices`].
    pub triangles: Vec<[usize; 3]>,
}

/// The most triangles `parts` meshes sharing `vertices` between them can hold.
///
/// Used to refuse a declaration before anything is written, so that an
/// impossible triangle row is reported as arithmetic rather than met part-way
/// through a build.
pub fn most_triangles(vertices: usize, parts: usize) -> usize {
    share(vertices, parts)
        .into_iter()
        .map(|count| rings_with(count, ring_counts(count)).1)
        .sum()
}

/// Split `total` over `parts` as evenly as integers allow, the remainder going
/// to the earliest parts. Deterministic and independent of the seed: the
/// dimensions decide this, not the draw.
pub fn share(total: usize, parts: usize) -> Vec<usize> {
    if parts == 0 {
        return Vec::new();
    }
    let base = total / parts;
    let remainder = total % parts;
    (0..parts)
        .map(|index| base + usize::from(index < remainder))
        .collect()
}

/// The most rings a disc of `vertices` vertices can carry with every ring at
/// three or more.
fn ring_counts(vertices: usize) -> usize {
    ((vertices - 1) / 3).max(1)
}

/// The ring sizes for a disc of `vertices` vertices over `count` rings, and the
/// triangles its full triangulation carries.
///
/// Rings are as equal as they divide, with the remainder on the outermost ring
/// — a disc slightly coarser at the edge, which is what an automatic mesh looks
/// like anyway. Triangles rise with the ring count: `m` rings of `k` carry
/// `k(2m - 1)` against `V - 1 = mk` vertices, so the ceiling is near `2V` and a
/// one-ring fan is the floor at `V - 1`.
fn rings_with(vertices: usize, count: usize) -> (Vec<usize>, usize) {
    assert!(
        vertices >= LEAST_VERTICES,
        "a mesh carries at least {LEAST_VERTICES} vertices"
    );
    let outer = vertices - 1;
    let count = count.clamp(1, ring_counts(vertices));
    let base = outer / count;
    let mut rings = vec![base; count];
    rings[count - 1] += outer - base * count;

    // Centre fan, then one zip per pair of adjacent rings.
    let mut triangles = rings[0];
    for pair in rings.windows(2) {
        triangles += pair[0] + pair[1];
    }
    (rings, triangles)
}

/// The fewest rings whose full triangulation reaches `triangles`.
///
/// Taking the fewest rather than the most is what keeps the truncation below
/// small: a disc built to the ceiling and then cut back to the declared figure
/// would leave whole outer rings referenced by nothing, which is a valid mesh
/// and an implausible one.
fn rings_for(vertices: usize, triangles: usize) -> (Vec<usize>, usize) {
    let most = ring_counts(vertices);
    for count in 1..=most {
        let found = rings_with(vertices, count);
        if found.1 >= triangles {
            return found;
        }
    }
    rings_with(vertices, most)
}

/// A mesh with exactly `vertices` vertices and `triangles` triangles, laid out
/// over `width × height` of authored pixel space.
///
/// Panics if the triangle count is above what that many vertices can hold;
/// [`most_triangles`] is what a caller checks against first, and
/// [`crate::Dimensions::problems`] does exactly that.
pub fn disc(vertices: usize, triangles: usize, width: f64, height: f64) -> Mesh {
    let (rings, available) = rings_for(vertices, triangles);
    assert!(
        triangles <= available,
        "{triangles} triangles over {vertices} vertices, which hold {available}"
    );

    // Positions. The centre, then each ring at its own radius, the first vertex
    // of each ring rotated by half a step from the one inside it so that the
    // zip below produces triangles rather than degenerate slivers.
    let half = [width / 2.0, height / 2.0];
    let mut positions = vec![half];
    let mut first = vec![0usize];
    for (index, size) in rings.iter().enumerate() {
        first.push(positions.len());
        let radius = (index + 1) as f64 / rings.len() as f64;
        let twist = std::f64::consts::PI / *size as f64 * index as f64;
        for step in 0..*size {
            let angle = std::f64::consts::TAU * step as f64 / *size as f64 + twist;
            positions.push([
                round(half[0] + half[0] * radius * angle.cos()),
                round(half[1] + half[1] * radius * angle.sin()),
            ]);
        }
    }

    // Triangles. The centre fan, then a zip between each pair of rings: walk
    // both rings together, advancing whichever is further behind in angle, so
    // that two rings of unequal size still zip without a gap.
    let mut faces = Vec::with_capacity(available);
    let inner_ring = rings[0];
    for step in 0..inner_ring {
        faces.push([0, first[1] + step, first[1] + (step + 1) % inner_ring]);
    }
    for pair in 0..rings.len().saturating_sub(1) {
        let (inner, outer) = (rings[pair], rings[pair + 1]);
        let (inner_at, outer_at) = (first[pair + 1], first[pair + 2]);
        let (mut i, mut o) = (0usize, 0usize);
        while i < inner || o < outer {
            // Advance whichever ring is further behind, measured as a fraction
            // of its own circumference so the two stay in step.
            let advance_inner = i < inner
                && (o >= outer || (i + 1) as f64 / inner as f64 <= (o + 1) as f64 / outer as f64);
            if advance_inner {
                faces.push([
                    inner_at + i % inner,
                    outer_at + o % outer,
                    inner_at + (i + 1) % inner,
                ]);
                i += 1;
            } else {
                faces.push([
                    inner_at + i % inner,
                    outer_at + o % outer,
                    outer_at + (o + 1) % outer,
                ]);
                o += 1;
            }
        }
    }
    debug_assert_eq!(
        faces.len(),
        available,
        "the ring arithmetic and the zip agree"
    );

    faces.truncate(triangles);
    Mesh {
        vertices: positions,
        triangles: faces,
    }
}

/// Three decimal places, for the reason [`crate::rng::Rng::real`] gives: the
/// textual spelling of a number is `[open]` in `docs/format.md`, and a short
/// decimal spells the same way under every writer.
fn round(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}
