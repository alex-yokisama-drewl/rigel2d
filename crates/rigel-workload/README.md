# `rigel-workload`

The committed workload generator: declared dimensions in, a valid `.rigel2d` archive out,
deterministically.

**This crate depends on no other crate in this workspace, and it must stay that way.** A workload
produced by our writer and then read back by our reader asserts only that we agree with
ourselves. These files are written from [`docs/format.md`](../../docs/format.md) with third-party
zip, JSON and PNG libraries, so that the same artifact doubles as the conformance fixture
[`TOOL-1`](../../docs/requirements/puppet-acceptance.md) asks for: proof that a third party can
write a valid puppet without our code. Reaching for a `rigel-format` type here is the one failure
this crate exists to prevent.

It is a different job from [`rigel-fixtures`](../rigel-fixtures/README.md), which carries the
small hand-authored corpus under its own rules — one defect per defect fixture, every fixture
committed. Both crates carry the no-project-code rule, for the same reason, and that is all they
share.

```
cargo run -p rigel-workload -- target/workloads             # generate every declaration
cargo run -p rigel-format --bin rigel-validate -- <path>    # what the output has to pass
scripts/workloads-check.sh                                  # the digests still match
scripts/workloads-check.sh --record                         # rewrite them after a change
```

## The generator is committed; its output is not

`reference` and `stress` are several hundred megabytes between them, for files a program
reproduces byte for byte. So the output goes to `target/` and a committed digest manifest —
[`digests.txt`](digests.txt) beside this file — is what catches drift, the same job
[`scripts/fixtures-check.sh`](../../scripts/fixtures-check.sh) does for the hand-authored corpus.
[`scripts/workloads-check.sh`](../../scripts/workloads-check.sh) is what reads it, on push beside
that one. That bargain rests entirely on the generator being deterministic,
which is why two things are excluded by construction:

- **nothing reads a clock, a path or an environment variable.** The declaration is committed Rust
  source, so there is no input file either;
- **the pseudo-random sequence is written out here**, in `src/rng.rs`, rather than taken from
  `rand`, whose generators are explicitly not a stability guarantee. The seed is
  `rng::DEFAULT_SEED` unless a declaration states its own.

`src/tests.rs` holds the determinism test: the same dimensions, twice, byte for byte.

## The dimensions are the input

`Dimensions` is the declaration. `Dimensions::reference` and `Dimensions::stress` are the two
`platform.md` names, committed beside `Dimensions::probe` and `Dimensions::long_animation`;
`declarations()` in `src/main.rs` is the list the command generates. Its doc comment carries the mapping onto the table in
[`docs/requirements/platform.md`](../../docs/requirements/platform.md) under *The reference puppet
and the stress puppet*, including the rows that are **not** a field — the ones that are runtime
counters rather than anything a writer emits — and the ones that split into two because the row
is measured in one unit and budgeted in another.

A declaration that cannot be built is refused as arithmetic over the declared rows, before a byte
is written, and every reason is reported at once. `Dimensions::problems` is that check and
`Problem` is what it says.

## What the declaration chooses that the table does not state

`platform.md`'s table is not a complete rig, and what fills the gap is chosen here and measured
by nothing. **Each of these would move a per-frame counter**, which is the thing to know,
because the counters are measured against these files.

They are chosen in two different places, and that decides what changing one costs:

| Chosen in | What |
|---|---|
| `Dimensions::reference` and `Dimensions::stress` | `channel_mappings`, `physics_outputs`, `two_dimensional_parameters`, the texture count, and each animation's `seconds`. None of these is a row of `platform.md`. Changing one is an edit to a declaration |
| `src/puppet.rs`, hard-coded for every declaration alike | The split between bilateral and unipolar axes, keypoints per parameter, the composite tree's branching, the physics chain length, the mix of interpolation modes within a track, the response-curve point count, the channel names, a cage's extent, the spacing between two joints, **which composite a selector group hangs from**, and **how many composites a blend mode or an opacity keeps open** — the last of these is below. Changing one is an edit to the **generator**, and it moves every workload at once |

Either way it moves the digests, so `scripts/workloads-check.sh` names the change rather than
letting it pass.

Three of them have an argument behind them rather than a guess. **One texture per part** is what
both corpus rigs with unpacked per-part artwork do, and those two are the only datapoint the
artwork rows themselves rest on. **End behaviour is cycled over all three** rather than fixed,
because a workload carrying one of them would leave the other two out of every figure measured
against it — the same argument the artwork entropy choice rests on. **Channel names are
deliberately generic** (`channel_0`): the names a source actually supplies are
[`docs/requirements/performing.md`](../../docs/requirements/performing.md)'s, and a generated
workload inventing one would put a name into the corpus that nothing sanctions.

## What generating the workloads costs

Generating every declaration takes on the order of seconds, with the generator already built —
roughly seven at the time of writing — and `reference` and `stress` are the large ones, which is
where nearly all of that time and all of the disk goes. Bytes per file are in
[`digests.txt`](digests.txt) beside this file, which is the figure to read rather than one copied
here. The cost is paid on every `scripts/workloads-check.sh`, which regenerates before it
compares, and a machine short on disk will meet it in `target/` first. The cost of *loading*
them in the acceptance suite is a different figure and is not recorded here.

## The deformer rows are provisional, and the generator builds to them anyway

`platform.md` marks its cage, chain-deformer, cage-resolution, joints-per-chain and nesting-depth
rows provisional: nothing measured any of them, because the corpus counted deformers only inside
the Nodes row and that row is not comparable across the two formats. The declaration carries them
all the same, because a workload that did not reproduce a row would be worse than one declaring a
placeholder — S5 and S6 measure against these files on the strength of the table.

**Deformers are laid out as columns exactly as deep as the declared nesting**, each column
hanging off a composite, with a chain deformer at the foot of as many columns as the declaration
asks for and cages above. A four-way tree, which is how the composites are laid out, would make
the nesting a consequence of the deformer count rather than a figure a declaration states — and
nesting depth is what multiplies the install charge and the per-frame point-passes alike. The
*Cages* row is the Nodes row's residue rather than a declared field, so the split between the two
deformer kinds is the only thing chosen.

What is **not** a dimension is a cage's extent and the spacing between two joints. Neither is a
quantity of work; the format asks only that an extent be positive and a link be above the floor,
and both are far above it.

## Offscreen passes are an outcome, and the generator builds to them sideways

`platform.md`'s *Offscreen passes per frame* row is not a count a writer emits. A composite that
can reach no mask, no blend mode but `normal` and no opacity below one or drivable is flattened
at install ([`docs/evaluation.md`](../../docs/evaluation.md), *A composite is flattened at
install, or never*), so what a generator emits is composites and the things that keep one open,
and the pass count is what the runtime then produces.

The row read as satisfied for as long as it existed and was never satisfied: this crate took it
as the composite count, emitted that many plain composites, and `TOOL-1` counted them in the
tree. Every one of them flattened. Measured on 2026-12-06, both workloads produced **zero**
offscreen passes against a row declaring 11 and 80.

So the composite count comes from the *Masks and composites* row, which names them, and how many
stay unflattened follows from the *Masked composites*, *Non-normal blend modes* and *Opacity
bindings* rows beside it. `Dimensions::unflattened_composites` is the arithmetic. One thing in it
is the generator's choice and not the table's: **for every composite the table masks, one more is
kept open without a mask** — half by a blend mode, half by an opacity binding — so that no single
reason dominates the cost the row is measured for. That choice is what reaches the figure the
table declares in both columns.

**A dimension row named *per frame* wants an assertion that records a frame.** `TOOL-1` checks
structure and cannot see a pass, so this row is asserted in
[`crates/rigel-runtime/tests/acceptance/workload_dimensions.rs`](../rigel-runtime/tests/acceptance/workload_dimensions.rs),
the only place in the repository where a frame exists.

## The selector group

`platform.md` declares one for `stress` and none for `reference`, and `Dimensions::probe` carries
a small one so that the shape is reachable without generating three hundred megabytes.

The options are the last parts of the list, all under one composite — deliberately not one of the
composites kept unflattened, because a group's parent is where the options hang rather than a
reason for a pass. Each option carries an `opacity` binding on one parameter that has **a keypoint
per option**, and its values are zero at every keypoint but its own.

**That last clause is the whole fixture.** A group whose options were invisible at every keypoint
would be removed by an install-time test reading what a puppet can reach, and the row would
measure nothing; because every option is reachable, only per-frame culling could ever help with
it. `every_selector_option_is_visible_at_a_keypoint_of_its_own` in `src/tests.rs` is what holds
the generator to it.

## `long-animation` is a fixture rather than a budget

`Dimensions::long_animation` is the one declaration here that reproduces no row of
`platform.md`. It is a fixture
[`docs/requirements/puppet-acceptance.md`](../../docs/requirements/puppet-acceptance.md) lists on
its own — a minute at two keyframes beside a minute at a keyframe per frame — and `LONG-1`
asserts over it. Its rig is `probe`'s, because nothing but its two animations is read.

**The dense animation sits on few tracks, and it has to.**
[`docs/requirements/platform.md`](../../docs/requirements/platform.md) makes the extreme keyframe
density a workload of its own rather than a property of `stress`, and this is that workload. It
could not be `stress`'s in any case: a minute at 60 fps over the stress track count is far past
the aggregate keyframe limit in [`docs/format.md`](../../docs/format.md), which would refuse the
file. The declaration is checked against that ceiling and derives nothing from it.

## The keyframe distribution

`docs/requirements/platform.md` states keyframes per track as a median **and** a longest, in two
rows, because one figure cannot carry both; the longest row is where it says that a generator
emitting a flat median produces about half the keyframe data a real animation holds. `src/distribution.rs` carries the histogram from
[`docs/research/2026-11-28-animation-dimensions.md`](../../docs/research/2026-11-28-animation-dimensions.md)
and draws from it, then settles the difference against the declared keyframes-per-animation total
**on the tail**, so that the median stays where the histogram put it. What the draw actually came
to is reported in `Achieved` rather than assumed.

## What this crate cannot test

That the output validates and loads, and that the **loaded** puppet reproduces every declared
dimension, is `TOOL-1` and belongs to a test that can see `rigel-format`. Nothing here can, by
design — that test is
[`crates/rigel-format/tests/acceptance/workload.rs`](../rigel-format/tests/acceptance/workload.rs),
a third crate that may see both. What `src/tests.rs` holds instead is the writer's own contract: determinism, the
canonical container, the dimensions as emitted into `puppet.json`, and the shape of the keyframe
draw.

Nor can `TOOL-1`: a row stated **per frame** needs a frame recorded, which neither of those
crates can do. *Offscreen passes per frame* is the one such row, and it is asserted in
`rigel-runtime`'s acceptance suite — see above.
