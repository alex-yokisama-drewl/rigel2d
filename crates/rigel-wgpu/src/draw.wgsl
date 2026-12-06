// What a draw and a composition are drawn with.
//
// One module for both, because the difference between them is a per-vertex
// value rather than a program: a part's texture arrives straight-alpha and
// sRGB-encoded and has to be premultiplied here, where an offscreen target is
// already in the frame's own convention and must not be premultiplied a
// second time.
//
// THE CONVENTION, which this file is the only place that can break:
// linear light with premultiplied alpha (`docs/runtime.md`, *The frame has one
// convention*). A part's texture is uploaded as an sRGB format, so sampling it
// returns linear light with no decode written here; the multiply by alpha
// below is what makes it premultiplied.
//
// POSITIONS ARRIVE IN TARGET PIXELS. The render stage places every vertex with
// the framing transform the application supplied (`CONV-8`), so the only
// mapping left is pixels to clip space. Puppet space has +y downward and the
// stage introduces no flip of its own (`CONV-3`); clip space has +y upward, so
// the y row below is the whole of that difference and there is nowhere else a
// flip could hide.

struct Target {
    // The extent being drawn into, in pixels.
    extent: vec2<f32>,
};

// `target` itself is a WGSL reserved keyword, which is why this is not it.
@group(0) @binding(0) var<uniform> drawn_into: Target;

@group(1) @binding(0) var artwork: texture_2d<f32>;
@group(1) @binding(1) var artwork_sampler: sampler;

struct VertexIn {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    // The node's composed opacity, as the frame recorded it.
    @location(2) opacity: f32,
    // 1 for a part's own artwork, 0 for a buffer already in the convention.
    @location(3) premultiply: f32,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) opacity: f32,
    @location(2) premultiply: f32,
};

fn to_clip(position: vec2<f32>, extent: vec2<f32>) -> vec4<f32> {
    let across = position / extent;
    return vec4<f32>(across.x * 2.0 - 1.0, 1.0 - across.y * 2.0, 0.0, 1.0);
}

@vertex
fn vertex(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip = to_clip(in.position, drawn_into.extent);
    out.uv = in.uv;
    out.opacity = in.opacity;
    out.premultiply = in.premultiply;
    return out;
}

fn shade(in: VertexOut) -> vec4<f32> {
    var sampled = textureSample(artwork, artwork_sampler, in.uv);
    if in.premultiply > 0.5 {
        sampled = vec4<f32>(sampled.rgb * sampled.a, sampled.a);
    }
    // A premultiplied value scales whole, alpha included, which is why an
    // opacity creates no render state and is a value handed to a shader
    // already compiled (`WARM-6`).
    return sampled * in.opacity;
}

@fragment
fn unmasked(in: VertexOut) -> @location(0) vec4<f32> {
    return shade(in);
}

// ------------------------------------------------------------------ restricted

struct Fold {
    // 1 when the entry being folded in is inverted, 0 when it is not. Unused
    // by `masked`, which is handed the accumulated union rather than one
    // entry; the layout is shared so that one bind group layout serves both.
    invert: f32,
};

@group(2) @binding(0) var restriction: texture_2d<f32>;
@group(2) @binding(1) var<uniform> fold: Fold;

@fragment
fn masked(in: VertexOut) -> @location(0) vec4<f32> {
    // The restriction is accumulated in the target's own pixels, so the
    // fragment's position indexes it directly and no second transform is
    // needed — and none could disagree with the one above.
    let at = vec2<i32>(i32(in.clip.x), i32(in.clip.y));
    let admitted = textureLoad(restriction, at, 0).r;
    return shade(in) * admitted;
}

// -------------------------------------------------------------- the restriction
//
// A node's restriction is the union of its mask entries, each entry's own
// inversion applied first (`DRAW-10`, `DRAW-11`). That is two steps and they
// cannot be one: an inverted entry covers everything its mask part does not,
// which a draw of that part's triangles cannot write.
//
// So each entry is rendered on its own — a target cleared to nothing, with
// that entry's triangles drawn into it — and is then folded into the
// accumulated union, where the inversion is applied and a max keeps the result
// independent of the order the entries are stored in. A stored order that
// changed the answer would be one the canonical writer is free to sort
// (`MASK-3`).

struct CoverageIn {
    @location(0) position: vec2<f32>,
};

@vertex
fn coverage_vertex(in: CoverageIn) -> @builtin(position) vec4<f32> {
    return to_clip(in.position, drawn_into.extent);
}

@fragment
fn coverage_fragment() -> @location(0) vec4<f32> {
    return vec4<f32>(1.0, 0.0, 0.0, 1.0);
}

// The fold. Drawn over the whole target with a max blend, so the accumulated
// value only ever rises.

@vertex
fn fold_vertex(@builtin(vertex_index) at: u32) -> @builtin(position) vec4<f32> {
    // One triangle covering the clip volume: no vertex buffer, and so nothing
    // to write or size for it.
    let x = f32(i32(at & 1u) * 4 - 1);
    let y = f32(i32(at >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fold_fragment(@builtin(position) clip: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(i32(clip.x), i32(clip.y));
    let covered = textureLoad(restriction, at, 0).r;
    let admitted = select(covered, 1.0 - covered, fold.invert > 0.5);
    return vec4<f32>(admitted, 0.0, 0.0, 1.0);
}
