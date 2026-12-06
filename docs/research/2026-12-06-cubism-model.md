# What does a Live2D Cubism model contain, feature by feature, and what does that mean for "a Cubism model converts losslessly"?

**Researched:** 2026-12-06 · **Feeds:** whether to adopt "a Cubism model converts into our format without losing any feature Cubism can express" as a correctness requirement; sub-decisions on masking, blend modes, deformers and animatable targets · **Verdict:** The requirement as worded would force format and runtime changes (blend modes, parameter-driven draw order, glue, soft alpha masking, inverted masks, multiply/screen colour, blend shapes, a rotation deformer). It is also not verifiable today, because `.moc3` has no published specification.

One pass, depth-limited. Official Live2D documentation is primary. Community and reverse-engineering sources are marked **[community]**. Anything I could not fetch or confirm is marked **[unconfirmed]**. Several official pages are labelled alpha/beta (Cubism 5.3), so the newest material is the least stable.

## Verdict

**Masking: Cubism masks are soft-edged and use the mask's artwork alpha. Ours do not match.** Official manual: "any translucent areas in the mask outline will have their opacity applied to the ArtMesh being cut out." So the mask's alpha scales what shows through. Masks can be inverted (a per-ArtMesh "Reverse mask" checkbox), and several mask ArtMeshes can be listed in one comma-separated Clipping ID field. A hard geometry-only mask converts only for masks whose artwork is opaque with a hard edge. A converter would appear to work and be wrong on every feathered mask.

The unresolved points are below. They are the dangerous ones.
- How several masks combine. The official page does not say. One community post reads it as a union, which is **[community]**.
- Whether normal and inverted masks can be mixed on one object. The official page does not address it. Community threads ask for it as a missing feature, which suggests it is not supported. I believe the Core exposes inversion as a single per-drawable flag, which would rule mixing out, but I could not read the Core reference text **[unconfirmed]**.
- Masks are a property of an ArtMesh (its Clipping ID), not of a part or folder. I found no official mechanism for masking a group as a group. Cubism 5.3 offscreen parts might change this, and I did not confirm either way **[unconfirmed]**.

**Blend modes: the set is far larger than `normal`/`multiply`/`screen`.** Cubism 5.3 has colour-blend modes and alpha-blend modes (lists under Evidence). Earlier Cubism had only normal, additive and multiplicative. There is no home in our model for additive, and none for the 5.3 set. Separately, **multiply colour and screen colour** are per-object tint values that can be keyed per keyform. They are a different feature from blend mode, and we do not list them either.

**Deformers and animatable targets.** Cubism has warp and rotation deformers, plus glue and (5.x) blend shapes as separate mechanisms.
- Our grid ("cage") maps to the warp deformer. Our joint chain is not the same thing as Cubism's rotation deformer. A rotation deformer is a single pivot with an angle, so a chain is an approximation target and not a source. A Cubism rotation deformer fits inside a one-joint chain only if we confirm that a one-joint chain gives the same transform (not checked).
- Parameter-drivable targets that we lack:
  - **Draw order is keyable per parameter.** Opacity is as well. This is confirmed by the official manual, and it answers your suspicion directly.
  - Multiply and screen colour are keyable.
  - Glue compatibility is keyable.
  - Blend-shape parameters are a separate parameter type.
- Per-ArtMesh keyforms also cover shape. Motion files (`.motion3.json`) animate parameters, part opacity and three model-level channels, never a node directly.

**Is `.moc3` parseable outside Live2D's runtime?** No published specification exists. The official SDK documents a C API (Cubism Core) over a closed binary. Reverse-engineered readers exist **[community]**: `orphism`/`moc3` (Rust, MIT, vtubing org) and `umamo` (GPLv3, partial moc3 read/write). A project called Ayatsuri2D exists and claims full moc3 support (see Evidence), but I could not read it. A converter either ships against Live2D's Core (licensed, closed) or depends on a reverse-engineered parser. Both are real decisions, and neither is free.

**Recommendation.** Do not adopt the requirement as worded. Adopt a narrower one: a Cubism model converts with an explicit, enumerated list of losses, and the converter reports each loss on conversion. Decide per feature afterwards whether the format grows. Sub-decisions:
- Masks: keep hard-edged masks only if you accept reporting every mask whose artwork is not hard-edged.
- Blend modes: the 5.3 advanced modes (see below) are a known heavy and flicker-prone feature even in Cubism, so plan on the older set (normal, additive, multiplicative) and report the rest.
- Draw order and additive blending: these are the real format gaps, because older Cubism content uses them routinely.

## Evidence

### File formats

Source: Live2D Cubism Editor manual, [File Types and Extensions](https://docs.live2d.com/en/cubism-editor-manual/file-type-and-extension/) (fetched 2026-12-06).

| Extension | Content | Format (per manual) |
|---|---|---|
| `.cmo3` | Editor model project | not stated |
| `.moc3` | Runtime model, exported | not stated |
| `.model3.json` | Links moc3, textures, physics, blink/lip-sync parameter groups | JSON |
| `.physics3.json` | Physics settings | JSON |
| `.motion3.json` | Motion data | JSON |
| `.cdi3.json` | Parameter names, part names, parameter linking | JSON |
| `.pose3.json` | Part-switching (arm swap) | JSON |
| `.exp3.json` | Expressions | JSON |
| `.userdata3.json`, `.motionsync3.json`, `.paramctrl3.json` | User data, motion sync, parameter controller | JSON |
| `.can3`, `.ctmp3`, `.cmp3` | Animation project, animation template, exported parts | not stated |

- Published specification for the JSON family: Live2D's [CubismSpecs repository](https://github.com/Live2D/CubismSpecs), `FileFormats` folder (fetched 2026-12-06). It holds specs for cdi3, exp3, model3, motion3, motionsync3, physics3, pose3, userdata3. I did not read every file, and the folder list may be incomplete.
- No specification for `.moc3` or `.cmo3` appears there. The Core API reference ([page](https://docs.live2d.com/en/cubism-sdk-manual/cubism-core-api-reference/), PDFs at cubism.live2d.com/sdk-doc/reference/NativeCoreAPIReference_en_r15.pdf) documents the C API only. Its revision history mentions a moc3 validation function (added 2023-03), a file-version query, and Cubism 5 support (2023-08). I could not extract the PDF text, so I did not read the flag and function tables.
- Live2D publishes a [verification tool](https://docs.live2d.com/en/cubism-editor-manual/moc3-consistency-checker/) for moc3 files. I did not open it.
- 5.3 `.moc3` files cannot be read by Cubism 5 SDK R4 and earlier ([SDK compatibility page](https://docs.live2d.com/en/cubism-sdk-manual/compatibility-with-cubism-5-3/), 5.3 alpha/beta).
- **[community]** Reverse-engineered readers: [orphism](https://github.com/vtubing/orphism) (MIT, says it was written "without using or referencing any code or libraries from the format vendor"; the README lists no supported versions or fields) and [umamo](https://github.com/future2d/umamo) (GPLv3; cmo3 read/write described as byte-to-byte validated; moc3 read/write "implemented, not fully tested"; moc3 writes "NOT byte-identical by design"; no animation). Umamo's README says it has reverse-engineered format docs in `docs/format`; that path returned 404 and I did not read them.

### Ayatsuri2D

- It exists, on GitLab, as `ayatsuri_2d` under a user named Chace Berry. The only description I found is a directory listing: "操り2D - Real-time 2D puppet animation and rigging", positioned as a cross-platform open alternative to Live2D Cubism "with full end to end moc3 support from v3 to v6", tagged moc3, reverse-engineering, with last update 2026-09-09. Source: GitLab topic page [2d-animation](https://gitlab.com/explore/projects/topics/2d-animation), as returned by a search snippet. The listing itself did not render when fetched.
- The repository page returned 403 and the GitLab API search returned nothing, so I read no README, issues or format notes. **I have no evidence from it about which features it declines to map.** That claim of "full" support is the project's own and I did not verify it. Reading its tracker is the next step if you want the practical-loss evidence you asked for.

### Object kinds

- ArtMesh (mesh with texture), warp deformer, rotation deformer, glue, parts (folders), ArtPath (appears in blend-shape support list; not otherwise researched), and a temporary "deformer for positioning" that the editor inserts for paste/import ([Deformer manual page](https://docs.live2d.com/en/cubism-editor-manual/deformer/)). Parts can also carry offscreen drawing in 5.3.
- Deformer nesting is by parent-child hierarchy. The manual states that deformers are affected only by their parent deformer's deformation, and ArtMeshes only by their parent deformer ([parent-child page](https://docs.live2d.com/4.2/en/cubism-editor-manual/combintion-of-parent-child-relation/), Cubism 4.2). That implies a tree with a single parent per object. The manual pages I fetched did not say whether a child may have several parents, and nothing in them suggests it. The Core exposes a single parent index per object (my recollection) **[unconfirmed]**.
- A rotation parent with a warp child is the documented way to rotate a shape while changing it (same page, Cubism 4.2).
- Interpolation: linear keyform interpolation can contract a warp deformer when it is rotated significantly; the manual points to "Extended Interpolation" and says to use a rotation deformer for pure rotation ([Deformer page](https://docs.live2d.com/en/cubism-editor-manual/deformer/)).

### Clipping / masking

Source: [Clipping Mask](https://docs.live2d.com/en/cubism-editor-manual/clipping-mask/) and [Inverted Mask](https://docs.live2d.com/en/cubism-editor-manual/invert-mask/), fetched 2026-12-06.
- Set by entering mask ArtMesh IDs in the clipped ArtMesh's Clipping ID field, comma-separated.
- Alpha: translucent areas of the mask apply their opacity to the clipped mesh (soft edge). A mask at 0% opacity still masks, and the manual recommends it for invisible masks. A visible mask shows its own colour through translucent edges.
- Inverted: a per-object checkbox. Needs SDK 4.0+ and moc3 export version 4.0+. For 3.3-era exports the flag and clipping IDs are dropped.
- Release: if every mask is hidden, or a mask is hidden by its keyforms, the clip is released (clipped mesh shows unmasked). Parent deformer and part keyforms count.
- Limits: Native and Web SDKs allow a fixed number of mask combinations per model (the editor page gives 36 for Native/Web and 64 for Unity; the [Web pre-processing page](https://docs.live2d.com/en/cubism-sdk-manual/ow-sdk-mask-premake-web) gives 32 per mask texture). Exceeding it may distort. Native can set a high-precision mask mode that removes the limit. Order of the same IDs counts as one mask in Native/Web and separate masks in Unity.
- **Contradiction between official sources, unresolved:** the Native/Web mask count differs between the editor manual page and the SDK Web page (36 vs 32 per texture, 64 over two textures). They may describe different things; I did not resolve it.
- Not addressed by the pages I read: mixing normal and inverted on one object; how multiple masks combine; draw-order effect on clipping.

### Blend modes

Source: [Blend mode](https://docs.live2d.com/en/cubism-editor-manual/blend-mode/) (Cubism 5.3, fetched 2026-12-06; the same material has an "alpha" labelled sibling page), [SDK blend page](https://docs.live2d.com/en/cubism-sdk-manual/blend-mode-ow/).
- Colour blend: Normal (default), Add, Add (Glow), Darken, Multiply, Color burn, Linear burn, Lighten, Screen, Color dodge, Overlay, Soft light, Hard light, Linear light, Hue, Color, and the compatibility modes Add (Before 5.3) and Multiply (Before 5.3).
- Alpha blend: Over (default), Atop, Out, Conjoint, Disjoint. The two Before-5.3 modes ignore alpha blend.
- Supported objects: ArtMesh, and a part only when offscreen drawing is enabled. Alpha-blend objects should sit inside an offscreen-drawing part, and everything below the blend object in that part is affected.
- Known problems per the manual: advanced modes can flicker when polygons overlap within a mesh, and they add drawing load.
- Whether blend mode can be keyed per parameter: not stated on those pages. The SDK retrieves it as a per-drawable value, which implies it is static **[unconfirmed]**.
- The pre-5.3 Core carried additive/multiplicative as constant per-drawable flags. 5.3 replaced that with a blend-mode query (SDK compatibility page, 5.3 beta).

### Parameters and what they drive

- Per-keyform properties confirmed by the manual: draw order, opacity, multiply colour, screen colour ([Multiple Keys Editing](https://docs.live2d.com/en/cubism-editor-manual/multi-key/)); shape for ArtMeshes and warp deformers; glue compatibility but **not** glue weight ([Glue](https://docs.live2d.com/en/cubism-editor-manual/glue)); rotation-deformer angle and scale (inferred from the blend-shape keyform list, below).
- Draw order: a value from 0 to 1000, higher is in front, ties broken by position in the Parts palette; keyable per parameter, and draw-order groups scope it ([About draw order](https://docs.live2d.com/en/cubism-editor-manual/draworder/) and [Draw order group](https://docs.live2d.com/en/cubism-editor-manual/drawing-order-group/), as relayed by search; I did not open them directly).
- Blend shape: a separate parameter type with its own keys at 0.0 and 1.0. It stores a difference added on top of the base form, supported on ArtMesh, warp deformer, rotation deformer, part, ArtPath and glue. Stored properties include draw order, opacity, multiply/screen colour, angle, scale, compatibility. Blend-shape parameters cannot be used for ordinary keyform editing ([Blend Shape](https://docs.live2d.com/en/cubism-editor-manual/blend-shape/)). I could not confirm that a blend shape is runtime-additive per the Core.
- Parameter repeat (wrap-around) was added to the Core in revision r13, 2025-05; parameter types (normal vs blend shape) in r10, 2022-07 ([Core API reference history](https://docs.live2d.com/en/cubism-sdk-manual/cubism-core-api-reference/)).
- **Not confirmed:** parameter ranges and defaults (the Core stores min, max, default per parameter; I did not read the reference), and whether keyform grids over several parameters are arbitrary-dimension (I believe so; the editor's XY examples use two parameters) **[unconfirmed]**.

### Glue

Source: [Glue](https://docs.live2d.com/en/cubism-editor-manual/glue), fetched 2026-12-06.
- Binds overlapping vertices of a pair of ArtMeshes (ArtMesh-to-ArtMesh only per the page). Per-vertex weight, 0 to 100%, decides which mesh dominates the shared vertices. Compatibility, set per keyform, controls how strongly glue applies. A mesh can have multiple glues.
- A community post says keyform-driven weight was requested and passed to developers **[community]**, undated.

### Physics

Source: [physics3.json spec](https://github.com/Live2D/CubismSpecs/blob/master/FileFormats/physics3.json.md) (fetched 2026-12-06).
- Stored in a separate `.physics3.json`, not in the moc3. Each setting is a group with inputs (a parameter, a weight, a type of X or Angle), outputs (a parameter, a particle index, scale, weight, type), a chain of pendulum particles (position, mobility, delay, acceleration, radius), normalisation ranges, and global gravity and wind.
- Physics reads and writes parameters only. It never touches a node directly. Our "physics node reads its own previous-frame transform" model is not the same model.

### Animation / motion

Source: [motion3.json spec](https://github.com/Live2D/CubismSpecs/blob/master/FileFormats/motion3.json.md).
- Curves are per target: `Model` (Opacity, EyeBlink, LipSync), `Parameter` (by ID), `PartOpacity` (by part ID). Segment types: linear, cubic Bezier, stepped, inverse-stepped. Optional per-curve fade times, loop flag. No curve for draw order, glue or deformer properties; those are reached through parameters.

### Texture handling

- Each ArtMesh references a texture (atlas page). I found no official text on texture references, flip state or double-sided drawing, and did not read the Core flag tables **[unconfirmed]**. I recall a per-drawable double-sided flag that disables back-face culling; treat as unverified.

## What would change this

- Read the Core API reference PDF text (flags, mask lists per drawable, parameter ranges, repeat). I could not extract it with the tools I had; it would settle whether inverted masks are a single flag, whether per-drawable masks can mix, and the parameter facts above. A person or tool with a PDF-to-text step can do this in minutes.
- Read Ayatsuri2D's README, issue tracker and format notes (403 for me). It is the best source for what is hard to map in practice, and the claim of "full moc3 v3 to v6 support" is unverified.
- Read umamo's `docs/format` (404 from the URL I tried).
- Test, with a Cubism Editor and a few sample models, the three unresolved mask questions: combination rule of several masks, mixing normal and inverted, masking via a group.
- Re-check the blend-mode list after Cubism 5.3 leaves alpha/beta; the pages I used are labelled alpha or beta and the set may change.

## Rejected options

- **Infer the Core flags from memory.** Rejected: I marked these claims unconfirmed instead. They should not drive a renderer rebuild.
- **Adopt "converts without loss" as a hard requirement now.** Rejected: unverifiable without a moc3 spec, and it forces unsettled format changes (blend modes, keyed draw order, glue, soft masks).
- **Assume Cubism masks are geometry-only.** Rejected on the official manual's statement that mask alpha scales the clipped object.
