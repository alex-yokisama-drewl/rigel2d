//! The limits-completeness walk.
//!
//! Carries the entries *Load limits are defined in one place and each is
//! exercised by a fixture just over it* and *Every stored collection and string
//! has a declared limit, and the limit set and the schema agree* in
//! `docs/concerns/security.md`, which is `LIM-1` and `LIM-8` in
//! `docs/requirements/puppet-acceptance.md` section J.
//!
//! # Why this is a test and not a script
//!
//! The walk's subject is [`LimitKind::ALL`] and the `FIGURES` table beside it,
//! and its sharpest assertion is that a fixture is refused **by the limit it was
//! built for** — `docs/requirements/puppet-acceptance.md` says a just-over
//! fixture that trips a neighbouring limit first asserts nothing about the one
//! it names. Reaching both means holding the limit table as data and running a
//! load, which is a test's job; a shell script would have to re-parse the enum
//! out of Rust source and shell out to the validator to read a rejection back.
//!
//! The source-text half of `LIM-8` — *a collection the decoder reads with no
//! kind at all* — is **not** here. It lives in `scripts/allocation-bounded.sh`,
//! which refuses a reservation sized from a file-derived length with no
//! `within(LimitKind::_, ..)` on it: a collection with no kind cannot name one,
//! so it fails there. That is a source-text lint and belongs with the other
//! gate-5 lints.
//!
//! # The two tables below are the point
//!
//! Every kind is in exactly one of [`JUST_OVER`] and [`OWED`]. A kind added to
//! the format with neither fails [`every_kind_is_covered_or_owed`] on arrival,
//! which is what the concern entry asks for and what walking `FIGURES` alone
//! could never see — that walk compares the table against itself.
//!
//! [`OWED`] is a debt, not an exemption. Landing a fixture means moving its row,
//! and leaving the row behind fails the same test.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rigel_format::{ArchiveFault, LimitKind, Rejection, declared_limit, load};

/// A kind and the committed fixture that sits just over its figure.
const JUST_OVER: &[(LimitKind, &str)] = &[
    (
        LimitKind::DecompressedPayloadBytes,
        "rigged:decompression-bomb",
    ),
    (LimitKind::ParseTreeBytes, "rigged:parse-tree-bomb"),
    (LimitKind::EntryNameBytes, "rigged:entry-name-overlong"),
    (LimitKind::CoordinateCount, "rigged:coordinates-over-limit"),
    (
        LimitKind::TriggersPerAnimation,
        "rigged:triggers-over-limit",
    ),
    (
        LimitKind::TotalKeyframeCount,
        "rigged:keyframes-over-aggregate",
    ),
    (LimitKind::CageRowCount, "rigged:cage-rows-over-limit"),
    (LimitKind::CageColumnCount, "rigged:cage-columns-over-limit"),
    // The fixture that tells a product check apart from two factor checks: it
    // sits inside both factor limits and over their product, so a build with
    // two independent checks and no product one accepts it.
    (LimitKind::CageGridPointCount, "rigged:cage-grid-over-limit"),
    (LimitKind::ChainJointCount, "rigged:joints-over-limit"),
    (
        LimitKind::DeformerNestingDepth,
        "deformer-nesting-over-limit",
    ),
    // The one limit that is about how long a load takes rather than what it
    // holds. Its fixture is one keypoint past its sibling
    // `install-work-worst-case`, which loads — so *refused by this limit and not
    // a neighbour* is asserted differentially as well as by this walk.
    (LimitKind::InstallWork, "install-work-worst-case:over"),
    // The other limit over the same derivation: what installing keeps rather
    // than what installing costs. Its fixture is one leaf cage past the figure
    // and carries no parameter at all, so the install-work limit standing
    // beside it cannot be what refuses it.
    (
        LimitKind::DerivedInfluenceBytes,
        "derived-influence-over-limit",
    ),
    // The aggregate over the one quantity a file derives rather than states.
    // Its fixture's tree is **flat**, so it charges zero install work and zero
    // derived influence — both of those being charges over passes — and every
    // cage in it sits exactly on the per-cage grid limit rather than over it.
    (
        LimitKind::TotalCageGridPointCount,
        "cage-grid-points-over-aggregate",
    ),
    // One mask more than the per-node figure, on one node, every entry naming
    // a distinct part the puppet carries — so neither the duplicate rule nor a
    // dangling reference can be what refuses it, and the aggregate beside it
    // is not reached because the per-node check runs first (`LIM-10`).
    (LimitKind::MaskCountPerNode, "rigged:masks-over-node-limit"),
    // And the aggregate, which is **cheaper** than its per-node sibling rather
    // than the generated artifact it was first recorded as owing: sources must
    // be distinct per node and not across the puppet, so two masked nodes
    // sharing one pool of sources reach one over the aggregate with little more
    // than half the parts, each node inside the per-node figure.
    (LimitKind::TotalMaskCount, "rigged:masks-over-aggregate"),
];

/// A kind whose just-over fixture does not exist yet, and what stands between
/// it and one.
///
/// `LIM-1`'s second half is owed, not blocked. A file one entity over a figure
/// four times a `stress` dimension is thousands of entities, and
/// `crates/rigel-fixtures` is the hand-authored corpus, deliberately small — so
/// each of these needs a declaration in `crates/rigel-workload`, which can
/// build one, or a hand-authored fixture where the figure is small enough.
///
/// **The generator exists; it is not what is missing.** It emits valid puppets
/// at or under the declared dimensions, and a just-over fixture is one entity
/// past a *limit*, which is a different artifact and nobody has written it.
/// A row retires when that artifact lands and moves to `JUST_OVER`.
const OWED: &[(LimitKind, &str)] = &[
    (
        LimitKind::TotalLoadMemory,
        "a whole-load budget rather than a count in a file: nothing can sit one \
         byte over it that is not already over an entry limit. Asserted by peak \
         measurement under the counting allocator instead",
    ),
    (
        LimitKind::ArchiveEntries,
        "needs an archive of more entries than the texture limit admits, which is \
         a generated file",
    ),
    (
        LimitKind::TextureDimension,
        "needs a PNG past the largest dimension mainstream hardware samples. \
         `LIM-7` also wants one that no part references",
    ),
    (LimitKind::TextureCount, "needs a generated puppet"),
    (LimitKind::VertexCount, "needs a generated mesh"),
    (LimitKind::TriangleCount, "needs a generated mesh"),
    (LimitKind::NodeCount, "needs a generated tree"),
    (
        LimitKind::TreeDepth,
        "needs a generated chain of nesting; `rigged:near-limit` pads the count, \
         not the depth",
    ),
    (LimitKind::ParameterCount, "needs a generated puppet"),
    (
        LimitKind::AxisCount,
        "the figure is two and derived from what a parameter is, so a file just \
         over it is a three-axis parameter — buildable by hand and simply not \
         built yet",
    ),
    (LimitKind::KeypointCount, "needs a generated parameter"),
    (LimitKind::BindingCount, "needs a generated puppet"),
    (LimitKind::AnimationCount, "needs a generated puppet"),
    (LimitKind::TracksPerAnimation, "needs a generated animation"),
    (
        LimitKind::KeyframesPerTrack,
        "needs a generated track; `LIM-9` wants the one just under it to load as \
         well, which is the eighteen-minute case",
    ),
    (LimitKind::ChannelMappingCount, "needs a generated puppet"),
    (
        LimitKind::ResponseCurvePoints,
        "buildable by hand and not built yet",
    ),
    (
        LimitKind::StringBytes,
        "buildable by hand and not built yet",
    ),
    (
        LimitKind::ExtensionNamespaceCount,
        "buildable by hand and not built yet — a hundred and twenty-nine namespaces under one \
         object's `x` marker. The kind was added when \
         `scripts/allocation-bounded.sh` found the reservation over this \
         collection standing with nothing bounding it; the fixture is the half \
         that still owes",
    ),
    (
        LimitKind::ExtensionDataBytes,
        "buildable by hand and not built yet; `LIM-7` also wants one inside a \
         later-version file's preserved region",
    ),
];

/// Where the committed corpus lives.
fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}

/// Catalogue name to file name, with what the catalogue says a load must do.
fn catalogue() -> BTreeMap<String, (PathBuf, String)> {
    let raw = std::fs::read(fixture_dir().join("catalogue.json")).expect("catalogue.json is read");
    let doc: serde_json::Value = serde_json::from_slice(&raw).expect("catalogue.json is JSON");
    doc["fixtures"]
        .as_array()
        .expect("catalogue.json carries a fixtures array")
        .iter()
        .map(|f| {
            let name = f["name"].as_str().expect("a fixture name").to_owned();
            let file = fixture_dir().join(f["file"].as_str().expect("a fixture file"));
            let expect = f["expect"].as_str().expect("an expectation").to_owned();
            (name, (file, expect))
        })
        .collect()
}

/// Every kind is in exactly one of the two tables.
///
/// The assertion the concern entry is actually about. `FIGURES` walked against
/// [`LimitKind::ALL`] compares the limit table with itself and so cannot see a
/// kind that has a figure and nothing exercising it; this can.
#[test]
fn every_kind_is_covered_or_owed() {
    for kind in LimitKind::ALL {
        let covered = JUST_OVER.iter().filter(|(k, _)| k == kind).count();
        let owed = OWED.iter().filter(|(k, _)| k == kind).count();
        assert_eq!(
            covered + owed,
            1,
            "{} appears {covered} time(s) in JUST_OVER and {owed} in OWED. Every \
             declared limit needs a fixture just over it (LIM-1); until it has \
             one it needs a row in OWED saying what stands in the way. Neither \
             is not an option, and both means a landed fixture left its debt \
             behind",
            kind.as_str()
        );
    }
}

/// Neither table names a kind the format no longer has.
#[test]
fn neither_table_names_a_retired_kind() {
    for (kind, _) in JUST_OVER.iter().chain(OWED.iter()) {
        assert!(
            LimitKind::ALL.contains(kind),
            "{} is named here and is not in LimitKind::ALL",
            kind.as_str()
        );
    }
}

/// Every owed row says what stands in the way, so the debt can be judged
/// rather than merely counted.
#[test]
fn every_owed_row_states_what_is_missing() {
    for (kind, why) in OWED {
        assert!(
            why.len() > 20,
            "{}'s OWED row must say what stands between it and a fixture",
            kind.as_str()
        );
    }
}

/// Every fixture named is in the committed catalogue, and the catalogue expects
/// it to be refused.
#[test]
fn every_named_fixture_is_catalogued_as_rejected() {
    let catalogue = catalogue();
    for (kind, name) in JUST_OVER {
        let (path, expect) = catalogue.get(*name).unwrap_or_else(|| {
            panic!(
                "{name} is named for {} and is not in catalogue.json",
                kind.as_str()
            )
        });
        assert!(path.is_file(), "catalogue names a missing file: {path:?}");
        assert_eq!(
            expect,
            "rejected",
            "{name} is the just-over fixture for {} and the catalogue expects it \
             to be {expect}",
            kind.as_str()
        );
    }
}

/// Each just-over fixture is refused **by the limit it was built for**.
///
/// `docs/requirements/puppet-acceptance.md`, *The fixtures*: a file just over
/// one limit that is also over another is refused by whichever fires first, and
/// the criterion then passes while asserting nothing about the limit it names.
/// This is the assertion that tells those two apart, and it is why the walk is a
/// test — a verdict has to be read back, not grepped for.
#[test]
fn each_just_over_fixture_is_refused_by_its_own_limit() {
    let catalogue = catalogue();
    for (kind, name) in JUST_OVER {
        let (path, _) = catalogue.get(*name).expect("a catalogued fixture");
        let rejection = load(path)
            .err()
            .unwrap_or_else(|| panic!("{name} sits over {} and must be refused", kind.as_str()));
        match rejection {
            Rejection::LimitExceeded {
                limit, declared, ..
            } => {
                assert_eq!(
                    limit,
                    *kind,
                    "{name} is the fixture for {} and was refused by {} instead, so \
                     it tests the wrong rule",
                    kind.as_str(),
                    limit.as_str()
                );
                assert_eq!(
                    Some(declared),
                    declared_limit(*kind),
                    "{name}'s rejection reports a figure other than the one declared \
                     in limits.rs"
                );
            }
            // An over-long entry name is refused from the central directory
            // before the limit check sees it. The container fault and the limit
            // are the same refusal read at two depths, which
            // `tests/acceptance/limits.rs` also allows for.
            Rejection::Archive {
                fault: ArchiveFault::EntryNameTooLong,
                ..
            } if *kind == LimitKind::EntryNameBytes => {}
            other => panic!(
                "{name} is the fixture for {} and was refused as {other:?}, which is \
                 not a limit at all",
                kind.as_str()
            ),
        }
    }
}

/// A declared aggregate limit sits below the product of the per-item limits it
/// exists to bound, or it bounds nothing.
///
/// **This is the assertable half of *an aggregate limit exists wherever
/// per-item limits multiply*, and not the whole of it.** Which products matter
/// is a judgement no walk of the table can make; what a walk can say is that an
/// aggregate already declared still binds. A `TotalKeyframeCount` raised above
/// the product would leave every per-item check green and the aggregate
/// decorative.
#[test]
fn a_declared_aggregate_binds_tighter_than_its_per_item_limits() {
    // One row per declared aggregate: the kind, and the per-item chain whose
    // product it has to bind tighter than. A second aggregate added without a
    // row here is the decorative figure this test exists to catch.
    const AGGREGATES: &[(LimitKind, &[LimitKind])] = &[
        (
            LimitKind::TotalKeyframeCount,
            &[
                LimitKind::AnimationCount,
                LimitKind::TracksPerAnimation,
                LimitKind::KeyframesPerTrack,
            ],
        ),
        // The second product the format permits, and the one no figure over
        // stored bytes reaches: a cage's grid points are derived from its rows
        // and columns, so the chain is the node limit times the per-cage one.
        (
            LimitKind::TotalCageGridPointCount,
            &[LimitKind::NodeCount, LimitKind::CageGridPointCount],
        ),
        // The third, added at 3.2: a node's masks are bounded per node, and a
        // per-node figure multiplied by the node limit permits a quantity no
        // per-node limit describes.
        (
            LimitKind::TotalMaskCount,
            &[LimitKind::NodeCount, LimitKind::MaskCountPerNode],
        ),
    ];

    for (kind, chain) in AGGREGATES {
        let product = chain.iter().fold(1u64, |acc, kind| {
            acc.saturating_mul(declared_limit(*kind).expect("a declared figure"))
        });
        let aggregate = declared_limit(*kind).expect("a declared figure");
        assert!(
            aggregate < product,
            "the per-item limits permit {product} against {}, which is \
             {aggregate} and bounds nothing they did not already bound",
            kind.as_str()
        );
    }
}
