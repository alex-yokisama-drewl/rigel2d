//! What a caller declares, and what the generator refuses.
//!
//! The dimensions are the **input**. Nothing in this crate knows what
//! `reference` or `stress` is: those are declarations a later task commits, and
//! a generator that could only emit two fixed puppets could not emit a third.
//!
//! # How this maps onto the table in `docs/requirements/platform.md`
//!
//! Most rows are a field here under the same name. Four are not, and each
//! difference is a place where the row is measured in one unit and has to be
//! *built* in another:
//!
//! | Row | Here |
//! |---|---|
//! | **Nodes** | [`Dimensions::nodes`], which excludes physics exactly as the row does. Tree entries in total are this plus [`Dimensions::physics_nodes`], and the generator emits that sum |
//! | **Chain deformers** | [`Dimensions::chain_deformers`]. **Cages** is the residue — [`Dimensions::cages`] — because the Nodes row already fixes how many deformers there are and only the split between the two kinds is free |
//! | **Masks and composites** | [`Dimensions::composites`] and [`Dimensions::mask_references`], **separately**. The row names both and is measured as mask references, so one number has to be read twice — as how many composites there are, and as how many nodes carry a mask |
//! | **Masked composites** | [`Dimensions::masked_composites`], a **share** of [`Dimensions::mask_references`] rather than additional to it: these are the mask references whose target is a composite |
//! | **Opacity bindings** | [`Dimensions::opacity_bindings`], a **share** of [`Dimensions::bindings`] rather than additional to it |
//! | **Keyframes per track** / **per animation** | [`KeyframeShape`], per animation. The two rows do not multiply and neither derives from the other, so a shape carries both ends |
//! | **Shaded pixels per frame**, **Offscreen passes per frame** | absent. `platform.md` says of the first that it is *not derivable from a file*; both are runtime counters measured against a loaded puppet, not quantities a writer emits. The second is an **outcome** of the three rows above — see [`Dimensions::unflattened_composites`] |
//!
//! **GPU-resident texture bytes** is not a field either, because it is not
//! independent: at RGBA8 and with no texture cropped it is exactly four times
//! [`Textures::authored_pixels`], which is what the reference and stress pairs
//! in `platform.md` already are. [`Textures::bytes_per_pixel`] states the
//! factor so the identity is visible rather than assumed.

use std::fmt;

use crate::rng::DEFAULT_SEED;

/// Everything a workload declares.
///
/// Built in Rust rather than parsed from a file: the declaration is committed
/// source, a file would be a second thing to keep in step, and
/// [I1](../../../docs/invariants.md) is easier to hold when this program reads
/// nothing.
#[derive(Clone, Debug)]
pub struct Dimensions {
    /// The puppet's name, and the stem of the file written for it.
    pub name: String,
    /// The seed for every distribution drawn from. See [`DEFAULT_SEED`].
    pub seed: u64,

    /// Drawn parts. `platform.md`'s *Parts* row.
    pub parts: usize,
    /// Tree entries of every kind **except physics**. `platform.md`'s *Nodes*
    /// row, which excludes physics; the tree the generator emits holds this
    /// many plus [`Dimensions::physics_nodes`].
    pub nodes: usize,
    /// Composite nodes, **including the root**, which the format requires to be
    /// a kind that contains. Part of [`Dimensions::nodes`].
    ///
    /// `platform.md`'s *Masks and composites* row, read as composites. **Not
    /// the *Offscreen passes per frame* row**, which this field's comment used
    /// to name: that row is an outcome of what keeps a composite unflattened
    /// and not a count a writer emits — see
    /// [`Dimensions::unflattened_composites`].
    pub composites: usize,
    /// Nodes carrying a mask. `platform.md`'s *Masks and composites* row, read
    /// as mask references, which is the unit it was measured in.
    pub mask_references: usize,
    /// How many of [`Dimensions::mask_references`] restrict a **composite**
    /// rather than a part. `platform.md`'s *Masked composites* row, which is
    /// **provisional** and is a share of the row above rather than additional
    /// to it.
    ///
    /// A mask is one of the three things that keeps install from flattening a
    /// composite, so this row drives *Offscreen passes per frame* —
    /// [`Dimensions::unflattened_composites`].
    pub masked_composites: usize,
    /// Physics nodes. Additional to [`Dimensions::nodes`].
    pub physics_nodes: usize,

    /// Nodes that draw — parts or composites — carrying `multiply` or `screen`
    /// rather than `normal`. `platform.md`'s *Non-normal blend modes* row,
    /// also **provisional**.
    ///
    /// The other two kinds cannot carry one: `docs/format.md` puts a blend mode
    /// on a part and a composite alone, and the validator refuses it on a kind
    /// that draws nothing of its own.
    pub non_normal_blend_modes: usize,

    /// Chain deformers. `platform.md`'s *Chain deformers* row, which is
    /// **provisional**: nothing measured counts them. Part of
    /// [`Dimensions::nodes`], and what is left of that row once the parts,
    /// the composites and these are taken out is [`Dimensions::cages`].
    pub chain_deformers: usize,
    /// How many deformers stand on the longest root-to-node path.
    /// `platform.md`'s *Deformer nesting depth* row, also provisional.
    ///
    /// The generator builds its deformers as columns this deep, so the figure
    /// is reached exactly rather than approached.
    pub deformer_nesting: usize,
    /// The grid every generated cage carries. `platform.md`'s *Cage
    /// resolution* row, provisional, stated there as `rows × columns`.
    ///
    /// Each is at least 2 — one cell — which `docs/format.md` requires of a
    /// cage.
    pub cage_rows: u64,
    /// The other half of [`Dimensions::cage_rows`].
    pub cage_columns: u64,
    /// Joints on every generated chain deformer. `platform.md`'s *Joints per
    /// chain* row, provisional.
    ///
    /// At least 2, which `docs/format.md` requires of a chain.
    pub joints_per_chain: usize,

    /// Mesh vertices over the whole puppet.
    pub vertices: usize,
    /// Mesh triangles over the whole puppet.
    pub triangles: usize,

    /// Parameters.
    pub parameters: usize,
    /// How many of them declare two axes rather than one.
    pub two_dimensional_parameters: usize,
    /// Bindings.
    pub bindings: usize,
    /// How many of [`Dimensions::bindings`] are of kind `opacity`.
    /// `platform.md`'s *Opacity bindings* row, **provisional**, and a **share
    /// of the row above rather than additional to it** — the row says so in
    /// those words, because one Cubism keyform set carries deformation and
    /// opacity together where this format counts two bindings.
    pub opacity_bindings: usize,
    /// Options under one parent, all fully transparent but the selected one,
    /// **each visible at its own keypoint**. `platform.md`'s *Largest selector
    /// group* row, which is not a corpus figure at all.
    ///
    /// The last clause is the whole of the fixture. A group whose options were
    /// invisible at every keypoint would be removed by an install-time test
    /// that reads what a puppet can reach, so only per-frame culling could ever
    /// help with this one — which is what the row exists to make measurable.
    /// `platform.md` gives the reference column **none**, because the median
    /// rig has none.
    ///
    /// Zero is *no selector group*, not a degenerate one.
    pub selector_group: usize,
    /// Channel mappings. Each takes a parameter no physics node drives.
    pub channel_mappings: usize,
    /// How many physics nodes drive a parameter.
    pub physics_outputs: usize,

    /// One entry per animation, in the order they are emitted.
    pub animations: Vec<AnimationShape>,

    /// The textures, and the artwork rows.
    pub textures: Textures,
}

/// One animation's shape.
#[derive(Clone, Debug)]
pub struct AnimationShape {
    /// Tracks. **At most one track may drive one parameter**, so this can never
    /// exceed [`Dimensions::parameters`] — see [`Problem::MoreTracksThanParameters`].
    pub tracks: usize,
    /// The animation's length in seconds. Keyframe times are spread over it.
    pub seconds: f64,
    /// How the keyframes are distributed over the tracks.
    pub keyframes: KeyframeShape,
    /// What happens at the last keyframe. Always written; the format states no
    /// default for it.
    pub end_behaviour: EndBehaviour,
}

/// How an animation's keyframes are spread over its tracks.
#[derive(Clone, Copy, Debug)]
pub enum KeyframeShape {
    /// Draw from the measured corpus distribution, then repair to the declared
    /// total. See [`crate::distribution`], which carries the histogram and why
    /// a flat figure is the wrong shape.
    Corpus {
        /// Keyframes over the whole animation — `platform.md`'s *Keyframes per
        /// animation* row.
        total: usize,
        /// The count the single longest track carries, exactly.
        peak: usize,
        /// The median keyframes per track, exactly, when one is declared.
        ///
        /// **`platform.md`'s *Keyframes per track* row is a median in its
        /// reference column and cannot be one in its stress column** — 200
        /// tracks at a median of 100 is at least ten thousand keyframes against
        /// a declared thousand — so this crate takes the two statistics as two
        /// fields and lets a declaration say which it means. `None` leaves the
        /// median wherever the histogram puts it, which for this corpus is
        /// three.
        median: Option<usize>,
    },
    /// Every track carries the same count. The baked case — a curve written at
    /// one keyframe per frame — which no distribution describes.
    Flat {
        /// Keyframes on every track.
        per_track: usize,
    },
}

impl KeyframeShape {
    /// One keyframe per frame over `seconds` at `rate`, as the dense animation
    /// in `platform.md`'s stress workload and `LONG-1` both call for.
    pub fn per_frame(seconds: f64, rate: f64) -> Self {
        KeyframeShape::Flat {
            per_track: (seconds * rate).round() as usize + 1,
        }
    }
}

/// What an animation does at its last keyframe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndBehaviour {
    Loop,
    Hold,
    Release,
}

impl EndBehaviour {
    pub(crate) fn token(self) -> &'static str {
        match self {
            EndBehaviour::Loop => "loop",
            EndBehaviour::Hold => "hold",
            EndBehaviour::Release => "release",
        }
    }
}

/// The texture rows.
///
/// `platform.md` calls these *the weakest in the table* and says not to derive
/// anything new from them. Nothing here does: both figures are declared, and
/// the only relation asserted is the one the declared pairs already satisfy.
#[derive(Clone, Copy, Debug)]
pub struct Textures {
    /// How many distinct textures. Not a row in `platform.md` — the corpus
    /// measured it and the workload table does not carry it — so it is declared
    /// like everything else.
    pub count: usize,
    /// Authored pixels over every texture. `platform.md`'s *Source artwork*
    /// row, in pixels rather than megapixels.
    pub authored_pixels: u64,
    /// Bytes one authored pixel occupies once resident. Four for RGBA8, which
    /// makes *GPU-resident texture bytes* exactly four times the row above —
    /// true of both declared pairs.
    pub bytes_per_pixel: u64,
}

impl Textures {
    /// What *GPU-resident texture bytes* comes to, given the two fields above.
    pub fn resident_bytes(&self) -> u64 {
        self.authored_pixels * self.bytes_per_pixel
    }
}

/// A declaration the generator will not build, and why.
///
/// Every one of these is arithmetic over the declared rows rather than a
/// failure met part-way through writing: a workload that cannot exist should
/// say so before a byte is emitted, naming the figures that disagree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// `tracks` exceeds `parameters`, and the format admits at most one track
    /// per parameter in an animation. **No puppet can have both.**
    MoreTracksThanParameters {
        animation: usize,
        tracks: usize,
        parameters: usize,
    },
    /// The nodes row does not leave room for the parts and composites declared.
    NodesDoNotCover {
        nodes: usize,
        parts: usize,
        composites: usize,
    },
    /// The nodes row leaves no room for a cage once the chain deformers are
    /// taken out of it. **Every workload carries both deformer kinds**, so a
    /// split leaving none of one is refused rather than emitted.
    DeformersDoNotCover {
        deformers: usize,
        chain_deformers: usize,
    },
    /// Fewer deformers than the declared nesting depth, so the depth cannot be
    /// reached by any arrangement of them.
    DeformersBelowNesting { deformers: usize, nesting: usize },
    /// A cage grid, or a chain, below the floor `docs/format.md` states for it.
    BelowTheFormatsFloor {
        what: &'static str,
        declared: u64,
        floor: u64,
    },
    /// More mask references than there are parts to carry them, or to name.
    MasksExceedParts { masks: usize, parts: usize },
    /// A row `platform.md` states as a **share** of another declared above the
    /// row it is a share of. Four rows are shares and none of them is
    /// additional to what it divides, so each is arithmetic over two declared
    /// figures and is refused here rather than emitted as a puppet that
    /// reproduces neither.
    ShareExceedsItsRow {
        share: &'static str,
        declared: usize,
        row: &'static str,
        total: usize,
    },
    /// A row that has to supply a reason for a composite to stay unflattened,
    /// and does not leave enough to go round.
    ///
    /// *Offscreen passes per frame* is an **outcome**: a composite is kept open
    /// by a mask, by a blend mode or by an opacity, and
    /// [`Dimensions::unflattened_composites`] is what those three rows come to.
    /// A declaration whose blend-mode or opacity row cannot cover its share is
    /// one whose offscreen figure no generator could reach.
    ShortOfWhatKeepsACompositeOpen {
        what: &'static str,
        declared: usize,
        wanted: usize,
    },
    /// Fewer vertices than the parts need to carry a mesh at all.
    TooFewVertices { vertices: usize, parts: usize },
    /// More triangles than a mesh of that many vertices can hold.
    TooManyTriangles {
        vertices: usize,
        triangles: usize,
        most: usize,
    },
    /// Parameters are over-subscribed by base drivers: a parameter carries at
    /// most one, so channel mappings and physics outputs together cannot
    /// exceed the parameter count.
    TooManyBaseDrivers {
        mappings: usize,
        physics_outputs: usize,
        parameters: usize,
    },
    /// Keyframes declared for an animation that its tracks cannot hold, in
    /// either direction. Two is the floor for a track and `peak` the ceiling.
    KeyframeTotalOutOfReach {
        animation: usize,
        total: usize,
        tracks: usize,
        least: usize,
        most: usize,
    },
    /// The textures cannot be sized to the declared artwork total — no
    /// near-square tiling of that many pixels over that many textures keeps
    /// every side inside the format's texture-dimension limit.
    ArtworkNotTileable { pixels: u64, textures: usize },
    /// More physics nodes declared to drive a parameter than there are physics
    /// nodes.
    MorePhysicsOutputsThanNodes { outputs: usize, physics: usize },
    /// More parameters declared two-dimensional than there are parameters.
    MoreAxesThanParameters {
        two_dimensional: usize,
        parameters: usize,
    },
    /// A figure that must not be zero is.
    Empty { what: &'static str },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::MoreTracksThanParameters {
                animation,
                tracks,
                parameters,
            } => write!(
                f,
                "animation {animation} declares {tracks} tracks against {parameters} parameters: \
                 a track drives one parameter and an animation carries at most one track per \
                 parameter, so no puppet can hold both figures"
            ),
            Problem::NodesDoNotCover {
                nodes,
                parts,
                composites,
            } => write!(
                f,
                "{nodes} nodes do not cover {parts} parts and {composites} composites"
            ),
            Problem::DeformersDoNotCover {
                deformers,
                chain_deformers,
            } => write!(
                f,
                "{deformers} deformers do not cover {chain_deformers} chain deformers and a \
                 cage: the nodes row less the parts and composites is what there is to split, \
                 and every workload carries both kinds"
            ),
            Problem::DeformersBelowNesting { deformers, nesting } => write!(
                f,
                "{deformers} deformers cannot nest {nesting} deep: a column of that depth needs \
                 that many deformers on one path"
            ),
            Problem::BelowTheFormatsFloor {
                what,
                declared,
                floor,
            } => write!(
                f,
                "{what} is {declared}, below the {floor} docs/format.md requires: a workload \
                 declaring it would not validate"
            ),
            Problem::MasksExceedParts { masks, parts } => write!(
                f,
                "{masks} mask references against {parts} parts: a part masks another part, so \
                 there must be at least two parts and no more masks than parts"
            ),
            Problem::ShareExceedsItsRow {
                share,
                declared,
                row,
                total,
            } => write!(
                f,
                "{declared} {share} against {total} {row}: that row is a share of this one \
                 rather than additional to it, so it cannot be the larger of the two"
            ),
            Problem::ShortOfWhatKeepsACompositeOpen {
                what,
                declared,
                wanted,
            } => write!(
                f,
                "{declared} {what} against {wanted} needed to keep the declared composites \
                 unflattened: a composite stays open for a mask, a blend mode or an opacity, \
                 and the offscreen-pass row is what those three come to"
            ),
            Problem::TooFewVertices { vertices, parts } => write!(
                f,
                "{vertices} vertices over {parts} parts: a mesh needs at least three"
            ),
            Problem::TooManyTriangles {
                vertices,
                triangles,
                most,
            } => write!(
                f,
                "{triangles} triangles over {vertices} vertices: the meshes this generator builds \
                 hold at most {most}"
            ),
            Problem::TooManyBaseDrivers {
                mappings,
                physics_outputs,
                parameters,
            } => write!(
                f,
                "{mappings} channel mappings and {physics_outputs} physics outputs against \
                 {parameters} parameters: a parameter carries at most one base driver"
            ),
            Problem::KeyframeTotalOutOfReach {
                animation,
                total,
                tracks,
                least,
                most,
            } => write!(
                f,
                "animation {animation} declares {total} keyframes over {tracks} tracks, which \
                 hold between {least} and {most}"
            ),
            Problem::ArtworkNotTileable { pixels, textures } => write!(
                f,
                "{pixels} authored pixels over {textures} textures cannot be tiled with every \
                 side inside the texture-dimension limit"
            ),
            Problem::MorePhysicsOutputsThanNodes { outputs, physics } => write!(
                f,
                "{outputs} physics outputs against {physics} physics nodes: a node drives at \
                 most one parameter"
            ),
            Problem::MoreAxesThanParameters {
                two_dimensional,
                parameters,
            } => write!(
                f,
                "{two_dimensional} two-dimensional parameters against {parameters} parameters"
            ),
            Problem::Empty { what } => write!(f, "{what} must not be zero"),
        }
    }
}

impl std::error::Error for Problem {}

impl Dimensions {
    /// A small, complete declaration: every kind of entity present, nothing
    /// large. The shape to prove the generator on, and the base a test or a
    /// one-off declaration adjusts from.
    pub fn probe() -> Self {
        Dimensions {
            name: String::from("probe"),
            seed: DEFAULT_SEED,
            parts: 6,
            nodes: 12,
            // Three composites rather than two, because *every kind of entity
            // present* now includes a composite install cannot flatten, and
            // one masked composite needs one kept open beside it — see
            // `unflattened_composites`. The root is neither.
            composites: 3,
            mask_references: 2,
            masked_composites: 1,
            non_normal_blend_modes: 2,
            physics_nodes: 3,
            // One chain among four deformers, nesting as shallowly as nesting
            // can be seen at all: a chain beneath a cage. The grid and the
            // joint count are the format's floors plus nothing, which is what
            // *nothing large* means here.
            chain_deformers: 1,
            deformer_nesting: 2,
            cage_rows: 4,
            cage_columns: 4,
            joints_per_chain: 2,
            vertices: 180,
            triangles: 260,
            parameters: 8,
            two_dimensional_parameters: 2,
            bindings: 14,
            opacity_bindings: 5,
            // Small, and a group all the same: three options, one visible at
            // each of the selector parameter's three keypoints. `platform.md`
            // declares one for `stress` alone, but a shape the generator can
            // only exercise on a three-hundred-megabyte workload is a shape no
            // unit test reaches.
            selector_group: 3,
            channel_mappings: 2,
            physics_outputs: 1,
            animations: vec![
                AnimationShape {
                    tracks: 6,
                    seconds: 4.0,
                    keyframes: KeyframeShape::Corpus {
                        total: 40,
                        peak: 14,
                        median: Some(3),
                    },
                    end_behaviour: EndBehaviour::Loop,
                },
                AnimationShape {
                    tracks: 3,
                    seconds: 1.0,
                    keyframes: KeyframeShape::Flat { per_track: 12 },
                    end_behaviour: EndBehaviour::Release,
                },
            ],
            textures: Textures {
                count: 4,
                authored_pixels: 40_000,
                bytes_per_pixel: 4,
            },
        }
    }

    /// **The reference workload**: `platform.md`'s reference column, at the
    /// corpus median.
    ///
    /// Every figure the table states is here verbatim. The animation rows come
    /// from `corpus_animations` below — private, so not linked — and
    /// [`Dimensions::stress`] carries what the two declarations share.
    pub fn reference() -> Self {
        Dimensions {
            name: String::from("reference"),
            seed: DEFAULT_SEED,
            parts: 85,
            nodes: 190,
            // `Masks and composites`, read twice: as composites, and as the
            // mask references the row was measured in. **Not the offscreen row
            // beneath it**, which this line named until 2026-12-06 and which is
            // an outcome rather than a count — `platform.md`, *This row is an
            // outcome, not an input, and that is what went wrong before*.
            composites: 11,
            mask_references: 11,
            // The three configuration rows, every one of them **provisional**
            // in the same sense the deformer rows are: `platform.md` states
            // what each rests on and none of them rests on a measurement.
            masked_composites: 2,
            non_normal_blend_modes: 7,
            physics_nodes: 12,
            // The four deformer rows, every one of them **provisional**: see
            // `platform.md`, which states the reason in the rows themselves.
            // Nothing measured counts a chain deformer, a cage's resolution or
            // how deep deformers nest.
            chain_deformers: 11,
            deformer_nesting: 3,
            cage_rows: 4,
            cage_columns: 4,
            joints_per_chain: 4,
            vertices: 3_200,
            triangles: 4_700,
            parameters: 42,
            two_dimensional_parameters: 6,
            bindings: 260,
            opacity_bindings: 45,
            // The reference column carries **no** selector group: the median
            // rig has none, and a reference puppet that invented one would
            // overstate what a budget is measured against.
            selector_group: 0,
            channel_mappings: 16,
            physics_outputs: 6,
            animations: corpus_animations(8, 42, 284, 21, 3),
            textures: Textures {
                // One per part, as the only corpus rigs whose artwork is
                // unpacked per part have it — the two inochi2d models, which
                // are also the only honest datapoint behind the artwork rows.
                count: 85,
                authored_pixels: 25_000_000,
                bytes_per_pixel: 4,
            },
        }
    }

    /// **The stress workload**: `platform.md`'s stress column, above the
    /// largest rig measured on every dimension.
    pub fn stress() -> Self {
        Dimensions {
            name: String::from("stress"),
            seed: DEFAULT_SEED,
            parts: 300,
            nodes: 500,
            composites: 80,
            mask_references: 80,
            masked_composites: 20,
            non_normal_blend_modes: 30,
            physics_nodes: 40,
            // Provisional, as the reference column's four are, and each above
            // its reference figure because no row of this column may fall back.
            // `platform.md` carries what each one rests on; none of them rests
            // on a measurement.
            chain_deformers: 15,
            deformer_nesting: 4,
            cage_rows: 8,
            cage_columns: 8,
            joints_per_chain: 8,
            vertices: 9_600,
            triangles: 14_100,
            parameters: 150,
            two_dimensional_parameters: 21,
            bindings: 780,
            opacity_bindings: 160,
            // The owner's own named workload: a garment with dozens of print
            // options, every one fully transparent but the selected one.
            selector_group: 24,
            channel_mappings: 50,
            physics_outputs: 20,
            animations: corpus_animations(32, 150, 1_000, 100, 5),
            textures: Textures {
                count: 300,
                authored_pixels: 75_000_000,
                bytes_per_pixel: 4,
            },
        }
    }

    /// **The `long-animation` workload**: a minute at two keyframes beside a
    /// minute at a keyframe per frame.
    ///
    /// `docs/requirements/puppet-acceptance.md` lists it as a fixture of its
    /// own and `LONG-1` asserts over it. It is **not** a column of
    /// `platform.md`'s dimension table and reproduces no budget: every row but
    /// the animations is [`Dimensions::probe`]'s, because the only thing this
    /// file is read for is its two animations and the smallest complete rig the
    /// generator already commits to is the cheapest thing to hang them on.
    ///
    /// # Why the dense animation sits on few tracks
    ///
    /// `platform.md` makes the extreme density a workload of its own rather
    /// than a property of `stress`, and this is that workload. It could not
    /// have been `stress`'s in any case: a minute at 60 fps over the stress
    /// track count is 540,150 keyframes, which `docs/format.md`'s aggregate
    /// keyframe limit refuses. Here the track count is the rig's
    /// whole parameter list — a track drives one parameter — so the dense
    /// animation comes to [`LONG_TRACKS`] × [`per_frame`](KeyframeShape::per_frame),
    /// an order of magnitude under that limit. Nothing about this declaration
    /// is derived from the limits table; the limit is what it was checked
    /// against, which is the other direction.
    ///
    /// # Both animations hold at their last keyframe
    ///
    /// `LONG-1` plays each from start to end and reads committed values at
    /// committed times. A loop would restart before the last of them and a
    /// release would blend out of it, so either would put the end behaviour
    /// into an assertion that is not about end behaviour — which
    /// `rigged:endings` is the fixture for.
    pub fn long_animation() -> Self {
        Dimensions {
            name: String::from("long-animation"),
            animations: vec![
                // *An animation of a minute or more at two keyframes*: a curve
                // that holds one value and moves to another over the whole
                // minute, which `distribution::LEAST_KEYFRAMES` says is the
                // commonest track there is.
                AnimationShape {
                    tracks: LONG_TRACKS,
                    seconds: LONG_SECONDS,
                    keyframes: KeyframeShape::Flat { per_track: 2 },
                    end_behaviour: EndBehaviour::Hold,
                },
                // *And one at a keyframe per frame*: the baked case, a curve
                // written out by a script rather than authored.
                AnimationShape {
                    tracks: LONG_TRACKS,
                    seconds: LONG_SECONDS,
                    keyframes: KeyframeShape::per_frame(LONG_SECONDS, LONG_RATE),
                    end_behaviour: EndBehaviour::Hold,
                },
            ],
            ..Dimensions::probe()
        }
    }

    /// Deformers: the nodes row less the parts and composites it covers.
    ///
    /// The row fixes how many there are; what the declaration chooses is how
    /// they split between the two kinds.
    pub fn deformers(&self) -> usize {
        self.nodes
            .saturating_sub(self.parts)
            .saturating_sub(self.composites)
    }

    /// Cages: the deformers less the chain deformers declared.
    pub fn cages(&self) -> usize {
        self.deformers().saturating_sub(self.chain_deformers)
    }

    /// Tree entries in total — the nodes row **plus** the physics row, which is
    /// the trap `platform.md` states in the row itself.
    pub fn tree_entries(&self) -> usize {
        self.nodes + self.physics_nodes
    }

    /// Mask references whose target is a **part**: the row less the share of it
    /// that restricts a composite.
    pub fn part_mask_references(&self) -> usize {
        self.mask_references.saturating_sub(self.masked_composites)
    }

    /// How many composites are kept unflattened by a **blend mode**.
    ///
    /// Half of what [`Dimensions::composites_kept_open_without_a_mask`] comes
    /// to, the other half being kept open by an opacity.
    pub fn blend_mode_composites(&self) -> usize {
        self.composites_kept_open_without_a_mask() / 2
    }

    /// How many composites are kept unflattened by an **opacity binding**.
    pub fn opacity_composites(&self) -> usize {
        self.composites_kept_open_without_a_mask() - self.blend_mode_composites()
    }

    /// How many composites are kept open by something other than a mask.
    ///
    /// **One for every masked composite**, which is the only thing here that
    /// `platform.md` does not state. The table gives *Masked composites* and
    /// *Offscreen passes per frame*, and derives the second as *the
    /// masked-composites row plus the few composites a blend mode or an opacity
    /// keeps open*; what it does not say is how few. Pairing them one for one
    /// is the choice made here, so that neither reason dominates the cost the
    /// row is measured for, and it is what reaches the figure the table
    /// declares in both columns.
    ///
    /// Changing this moves an **outcome** rather than a declared row, so the
    /// assertion that notices is the one in
    /// `crates/rigel-runtime/tests/acceptance/render.rs` that records a frame —
    /// never `TOOL-1`, which reads structure and cannot see a pass.
    pub fn composites_kept_open_without_a_mask(&self) -> usize {
        self.masked_composites
    }

    /// Composites install cannot flatten, which is what `platform.md`'s
    /// *Offscreen passes per frame* row counts.
    ///
    /// **An outcome, not an input.** It is stated here because the generator
    /// has to build to it, not because a declaration carries it: a composite
    /// that can reach no mask, no blend mode but `normal` and no opacity below
    /// one or drivable is flattened at install
    /// (`docs/evaluation.md`, *A composite is flattened at install, or never*),
    /// so the three configuration rows are what decide this and the row itself
    /// is asserted against a recorded frame.
    pub fn unflattened_composites(&self) -> usize {
        self.masked_composites + self.composites_kept_open_without_a_mask()
    }

    /// Parts carrying a non-normal blend mode: the row less the composites'
    /// share of it.
    pub fn part_blend_modes(&self) -> usize {
        self.non_normal_blend_modes
            .saturating_sub(self.blend_mode_composites())
    }

    /// Opacity bindings left over once the selector group and the composites
    /// kept open by an opacity have taken theirs. These target ordinary parts.
    pub fn part_opacity_bindings(&self) -> usize {
        self.opacity_bindings
            .saturating_sub(self.selector_group)
            .saturating_sub(self.opacity_composites())
    }

    /// Parts that are not an option of the selector group.
    pub fn ordinary_parts(&self) -> usize {
        self.parts.saturating_sub(self.selector_group)
    }

    /// Which parameter the selector group's options are driven by, as an index
    /// into the parameter list — `None` where there is no group.
    ///
    /// **The last parameter no physics node drives.** A parameter carries at
    /// most one base driver, and a group whose selection moved with a
    /// simulation would be a fixture about physics.
    pub fn selector_parameter(&self) -> Option<usize> {
        if self.selector_group == 0 {
            return None;
        }
        self.parameters.checked_sub(self.physics_outputs + 1)
    }

    /// Every way this declaration cannot be built, in the order they are
    /// checked. Empty means the generator will produce it.
    ///
    /// Returns **all** the problems rather than the first, so that a
    /// declaration being revised is revised once.
    pub fn problems(&self) -> Vec<Problem> {
        let mut found = Vec::new();

        for (what, figure) in [
            ("parts", self.parts),
            ("composites", self.composites),
            ("parameters", self.parameters),
            ("textures", self.textures.count),
        ] {
            if figure == 0 {
                found.push(Problem::Empty { what });
            }
        }
        if self.textures.authored_pixels == 0 {
            found.push(Problem::Empty {
                what: "authored pixels",
            });
        }

        if self.nodes < self.parts + self.composites {
            found.push(Problem::NodesDoNotCover {
                nodes: self.nodes,
                parts: self.parts,
                composites: self.composites,
            });
        } else {
            let deformers = self.deformers();
            if deformers <= self.chain_deformers {
                found.push(Problem::DeformersDoNotCover {
                    deformers,
                    chain_deformers: self.chain_deformers,
                });
            }
            if self.chain_deformers == 0 {
                found.push(Problem::Empty {
                    what: "chain deformers",
                });
            }
            if deformers < self.deformer_nesting {
                found.push(Problem::DeformersBelowNesting {
                    deformers,
                    nesting: self.deformer_nesting,
                });
            }
        }
        if self.deformer_nesting == 0 {
            found.push(Problem::Empty {
                what: "deformer nesting depth",
            });
        }
        // The floors `docs/format.md` states for the two deformer kinds. A
        // declaration below either emits a file the validator refuses, which is
        // a problem with the declaration rather than with the writer.
        for (what, declared, floor) in [
            ("cage rows", self.cage_rows, 2),
            ("cage columns", self.cage_columns, 2),
            ("joints per chain", self.joints_per_chain as u64, 2),
        ] {
            if declared < floor {
                found.push(Problem::BelowTheFormatsFloor {
                    what,
                    declared,
                    floor,
                });
            }
        }
        // **Against the parts a selector group has not taken**, and counting
        // only the masks that restrict a part: a mask naming a part is drawn
        // from the ordinary parts, and a masked composite takes a source from
        // the same pool.
        if self.mask_references > 0
            && (self.ordinary_parts() < 2 || self.part_mask_references() > self.ordinary_parts())
        {
            found.push(Problem::MasksExceedParts {
                masks: self.part_mask_references(),
                parts: self.ordinary_parts(),
            });
        }
        // The rows `platform.md` states as a **share** of another row. None is
        // additional to what it divides, so each is a comparison between two
        // declared figures and not a judgement.
        //
        // The last is the one that is not a row: the composites install cannot
        // flatten have to fit among the composites declared, and the root is
        // not one of them — a mask on the root restricts the whole puppet,
        // which no rig does.
        for (share, declared, row, total) in [
            (
                "masked composites",
                self.masked_composites,
                "mask references",
                self.mask_references,
            ),
            (
                "opacity bindings",
                self.opacity_bindings,
                "bindings",
                self.bindings,
            ),
            (
                "nodes with a non-normal blend mode",
                self.non_normal_blend_modes,
                "nodes that draw",
                self.parts + self.composites,
            ),
            (
                "selector-group options",
                self.selector_group,
                "parts",
                self.parts,
            ),
            (
                "composites install cannot flatten, beside the root",
                self.unflattened_composites() + 1,
                "composites",
                self.composites,
            ),
        ] {
            if declared > total {
                found.push(Problem::ShareExceedsItsRow {
                    share,
                    declared,
                    row,
                    total,
                });
            }
        }
        // And the rows that have to leave enough behind to keep a composite
        // open, once what they are a share of is taken out of them.
        for (what, declared, wanted) in [
            (
                "nodes with a non-normal blend mode",
                self.non_normal_blend_modes,
                self.blend_mode_composites(),
            ),
            (
                "opacity bindings",
                self.opacity_bindings,
                self.selector_group + self.opacity_composites(),
            ),
        ] {
            if declared < wanted {
                found.push(Problem::ShortOfWhatKeepsACompositeOpen {
                    what,
                    declared,
                    wanted,
                });
            }
        }
        if self.parts > 0 && self.vertices < self.parts * crate::mesh::LEAST_VERTICES {
            found.push(Problem::TooFewVertices {
                vertices: self.vertices,
                parts: self.parts,
            });
        } else if self.parts > 0 {
            let most = crate::mesh::most_triangles(self.vertices, self.parts);
            if self.triangles > most {
                found.push(Problem::TooManyTriangles {
                    vertices: self.vertices,
                    triangles: self.triangles,
                    most,
                });
            }
        }
        if self.physics_outputs > self.physics_nodes {
            found.push(Problem::MorePhysicsOutputsThanNodes {
                outputs: self.physics_outputs,
                physics: self.physics_nodes,
            });
        }
        if self.two_dimensional_parameters > self.parameters {
            found.push(Problem::MoreAxesThanParameters {
                two_dimensional: self.two_dimensional_parameters,
                parameters: self.parameters,
            });
        }
        if self.channel_mappings + self.physics_outputs > self.parameters {
            found.push(Problem::TooManyBaseDrivers {
                mappings: self.channel_mappings,
                physics_outputs: self.physics_outputs,
                parameters: self.parameters,
            });
        }

        for (index, animation) in self.animations.iter().enumerate() {
            if animation.tracks > self.parameters {
                found.push(Problem::MoreTracksThanParameters {
                    animation: index,
                    tracks: animation.tracks,
                    parameters: self.parameters,
                });
                continue;
            }
            if let KeyframeShape::Corpus { total, peak, .. } = animation.keyframes {
                let least = animation.tracks * crate::distribution::LEAST_KEYFRAMES;
                let most = peak + (animation.tracks.saturating_sub(1)) * peak;
                if total < least || total > most {
                    found.push(Problem::KeyframeTotalOutOfReach {
                        animation: index,
                        total,
                        tracks: animation.tracks,
                        least,
                        most,
                    });
                }
            }
        }

        if crate::image::texture_sizes(self.textures.count, self.textures.authored_pixels).is_none()
        {
            found.push(Problem::ArtworkNotTileable {
                pixels: self.textures.authored_pixels,
                textures: self.textures.count,
            });
        }

        found
    }
}

/// Clip lengths, in seconds, cycled over an animation list.
///
/// **No row in `platform.md` states one.** A Cubism motion in the corpus is a
/// few seconds long, and the figure a declaration needs it for is only the
/// spacing of keyframe times, so a short cycle of plausible lengths is used
/// rather than one length for every clip — a puppet whose every animation runs
/// for exactly the same time is a shape nothing in the corpus has.
const CLIP_SECONDS: [f64; 4] = [2.0, 3.0, 4.0, 6.0];

/// How long both of [`Dimensions::long_animation`]'s animations run.
///
/// *A minute or more* is what `docs/requirements/puppet-acceptance.md` asks of
/// the fixture, and a minute exactly is the whole of what it asks: longer costs
/// keyframes linearly and asserts nothing further.
pub const LONG_SECONDS: f64 = 60.0;

/// The frame rate the dense animation is baked at.
///
/// `docs/requirements/platform.md` states its budgets at 60 fps, so *a keyframe
/// per frame* is a keyframe per sixtieth of a second.
pub const LONG_RATE: f64 = 60.0;

/// Tracks on each of [`Dimensions::long_animation`]'s animations.
///
/// The rig's whole parameter list, since a track drives one parameter and
/// [`Dimensions::probe`] carries this many. **The dense animation has to sit on
/// few tracks**: a minute at 60 fps is 3,601 keyframes on one track, and the
/// aggregate keyframe limit `docs/format.md` declares is what the product has
/// to stay under.
pub const LONG_TRACKS: usize = 8;

/// `count` animations at corpus density: every one carrying `tracks` tracks and
/// `total` keyframes, with the longest track at `peak` and the median at
/// `median`.
///
/// The four figures are `platform.md`'s *Tracks per animation*, *Keyframes per
/// animation*, *Keyframes per track, longest* and *Keyframes per track,
/// median*. They are per animation and none derives from another, which is why
/// all four are passed.
///
/// **Tracks per animation is a property of the rig rather than of the
/// animation** in this corpus — a Cubism motion is exported against the whole
/// parameter list — so every animation here carries the same track count, which
/// is the shape the row was measured on and what `platform.md` says of it.
fn corpus_animations(
    count: usize,
    tracks: usize,
    total: usize,
    peak: usize,
    median: usize,
) -> Vec<AnimationShape> {
    (0..count)
        .map(|index| AnimationShape {
            tracks,
            seconds: CLIP_SECONDS[index % CLIP_SECONDS.len()],
            keyframes: KeyframeShape::Corpus {
                total,
                peak,
                median: Some(median),
            },
            // Cycled rather than fixed: all three behaviours are ordinary and a
            // workload carrying one of them would leave the other two out of
            // every figure measured against it.
            end_behaviour: match index % 3 {
                0 => EndBehaviour::Loop,
                1 => EndBehaviour::Hold,
                _ => EndBehaviour::Release,
            },
        })
        .collect()
}
