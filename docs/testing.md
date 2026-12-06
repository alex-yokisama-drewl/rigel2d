# Testing

How each kind of thing is tested here.

`.claude/rules/testing.md` carries the rules that apply to every project — the deterministic-
first ordering, the visual-check policy, the human gate. **This document carries what is
specific to this one:** the harness, the idioms, and what is deliberately not tested.

## Harness **[proposed]**

| Kind | Tool | Lives in |
|---|---|---|
| Unit | `cargo test`, in-crate | Beside the code it tests |
| Integration | `cargo test`, workspace | `tests/` in each crate |
| Acceptance | `cargo test`, workspace | `tests/acceptance/`, written from the requirements by `acceptance-planner` |
| Structural UI | `egui_kittest`, headless | `tests/ui/` in `rigel-studio` and `rigel-live` |
| Counters | The generated workloads against a committed baseline | `tests/counters/` in `rigel-runtime`, with the baseline beside it. The measurement is **ignored by default** and run by `scripts/counter-baseline.sh`; what stays in the ordinary suite is that every counted quantity is in the file |
| Growth | The same counters on the stress workload, against the dimension that drives each | **Built 2026-12-06** as `CNT-8`, beside the baseline gate. One assertion per quantity naming its own dimension, over maxima on both workloads; every quantity passes with almost no margin, and [platform.md](requirements/platform.md) carries the figures |
| Soak | Accelerated time, headless, synthetic input, over four hours of simulated stream | **Built 2026-12-06.** `tests/soak/` in `rigel-runtime`, **ignored by default**, run by `scripts/soak.sh` — see below |

**Trap: a bare nested test directory is silently skipped.** Cargo auto-discovers `tests/*.rs` and
`tests/<dir>/main.rs` only, so `tests/acceptance/` or `tests/counters/` holding other files is not
run by `cargo test --workspace`, and nothing reports it. Each such directory needs a `main.rs` or
an explicit `[[test]]` entry.

`.claude/test-cmd` holds the command, and is the one place it is written down — the gate list in
[stack.md](stack.md#on-push-proposed) and CI both run it with `--locked`. The counter gate runs as its own job: it
compares against a committed baseline rather than passing or failing on its own terms, and
[platform.md](requirements/platform.md#how-this-is-verified-proposed) explains why that half carries the
whole frame budget.

**The soak is excluded from the default run, and nothing schedules it.** It is marked ignored by
default and run with `scripts/soak.sh` — by hand, which is also what *before a release* means
today. A nightly workflow is the owner's to add and has not been;
[stack.md](stack.md) owns where it runs and says so under *What runs off the push path*.
[platform.md](requirements/platform.md) sets the length, and carries the arithmetic for why a
suite that slow would simply be switched off.

**What it asserts is *flat*, and that is a different claim from the counter gate's.** A ceiling
passes a sawtooth and passes a ramp that stays beneath it, and both are accumulation; so the soak
compares **the extremes of each segment of the stream** and requires each to equal the first
measured segment's **exactly**. How long a segment is and how many there are live in
`crates/rigel-runtime/tests/soak/stream.rs`, beside the arithmetic tying them to four hours, and a
test in that directory holds them to it. Zero tolerance is affordable because every figure is
compared against another figure from the same run, the same build and the same machine, which is
what a committed ceiling can never do. The price is that the
synthetic input must be periodic and a segment must hold a whole number of its periods; the soak
asserts that about itself.

**The first segment is a warm-up and is excluded**: the stream starts from rest, physics has not
reached its limit cycle and every animation's blend-in runs once. Measured against it, the
comparison would be against the transient.

**It runs in a release build, and `scripts/soak.sh` is what knows that.** Accelerated time means
the timestep is simulated rather than the work skipped — 864,000 advances really happen — which is
about a minute optimised and about twenty unoptimised, for the same counters and the same verdict.
Nothing the soak asserts is a wall-clock figure. It is therefore **not** run through
`scripts/test-record.sh`, which records the ordinary suite's outcome by commit and is not what this
is.

**The soak's share of the ordinary suite is everything that needs no measurement**, in the idiom
gate 3 uses: that the flatness rule can be seen to fail — over a ramp, a sawtooth that returns to
where it began, a floor that drops, a series flat at zero — that the stated length is the length
[platform.md](requirements/platform.md) names, and that every per-frame counted quantity is watched
or excluded for the one reason that excludes any. `scripts/soak.sh --self-test` is the same checks
run first, before the measurement: four hours resting on a rule nobody has seen fail is four hours
of nothing.

The growth row is the one that catches accidental quadratic behaviour in deformation
composition — the failure that makes a tool pleasant on small rigs and useless on real ones.
**Not in physics**, which this sentence claimed until 2026-12-06: no counted quantity measures
physics work, so quadratic physics passes. [concerns/performance.md](concerns/performance.md)
owns that qualification. It is asserted per dimension rather than as one figure, because
[platform.md](requirements/platform.md) is explicit that the workload table does not scale
uniformly.

**No test requires a GPU.** This is a design constraint rather than a convenience —
[runtime.md](runtime.md) describes the command stream the counters are read from, and wgpu's noop
backend supplies the device so the load path still runs real code.

## Visual verification **[proposed]**

**`visual-checks: automated`**, as `CLAUDE.md` states.

`scripts/ui-assertions.md` carries the patterns, written against a browser and Playwright. **The
project is not a browser**, so the translation is set out here once rather than rediscovered per
test.

**There are no breakpoints.** `scripts/ui-assertions.md` asks for the widths to be named here,
and for a desktop application the answer is that there is one width that matters: the
**minimum window size**, below which the window cannot be resized. Overlap and overflow are
asserted there and at a comfortable default. The actual figure is set when Studio's layout is
designed and belongs in this document when it is.

| Pattern | Written in a browser as | Here |
|---|---|---|
| Overlap | `boundingBox()` intersection | `bounding_box()` on two AccessKit nodes, intersected |
| Size and position | `getBoundingClientRect` | `bounding_box()` |
| Keyboard and focus | Tab, then `document.activeElement` | Simulated input, then `is_focused()` |
| Accessible name and role | Accessibility-tree snapshot | `role()` and `label()` on the node |
| Contrast and computed colour | `getComputedStyle` | **Not per-element.** See below |
| Overflow | `scrollWidth` vs `clientWidth` | **Not from the tree.** See below |

### The two patterns that do not translate **[proposed]**

**Computed colour has no per-element query, and does not need one.** The browser pattern exists
because CSS cascades, so an element's colour is only knowable after resolution. egui has no
cascade: a widget's colour comes from the one `Visuals` struct, by widget kind and interaction
state. The assertion therefore moves — contrast is checked exhaustively over `Visuals`, with no
widget tree involved at all. There is one theme, dark, and the test iterates over whatever themes
exist, so adding one later costs nothing.

**This leaves a large case uncovered**, and in Studio it is the main one: a widget painted with a
colour chosen at the call site is invisible both to the theme assertion and to the accessibility
tree. The mesh editor, the timeline and the parameter graph are custom canvases that paint their
own colours, so a contrast assertion over `Visuals` alone misses all of them. **Canvas palettes
therefore have to be inside the contrast test**, not only guarded by review. Beyond the canvases,
**an overridden colour in interface code is a reviewable defect** unless it is a puppet's own
content, which is not interface.

**Overflow is asserted from application state**, not from the tree. An egui `ScrollArea` exposes
its content size and inner rect to the code that built it, so the test reaches into the panel's
own state rather than querying a widget.

### The convention custom canvases need **[proposed]**

`scripts/ui-assertions.md` says the overlap check "needs a convention, and the convention is the
real work", and asks for it to be established here. This is that convention, and it matters more
in Studio than the note anticipated.

**egui's accessibility tree contains only what egui puts in it.** A custom-painted canvas
contributes nothing unless its author says so — and Studio's mesh editor, timeline and parameter
graph are all custom canvases. Without a convention, the automated visual-check policy would
cover the chrome around Studio's real work and none of the work itself, which is the silent
shrinking coverage that note warns about.

The rule:

- **Every interactive element in a custom canvas registers itself**, with a role and an
  accessible name, through egui's widget-info call. A gizmo, a keypoint, a timeline marker and
  a piece of chrome are each an element. **Individual mesh vertices are not registered**:
  canvas manipulation does not need to be keyboard-operable
  ([accessibility.md](concerns/accessibility.md)), so the set to register is bounded and does
  not scale with the vertex count.
- **Every piece of persistent chrome is marked as such**, so the overlap assertion has both
  sides of its comparison.
- **An element that cannot be registered cannot be shipped.** This is the rule that keeps the
  coverage honest, and it is the one that will be under pressure, because registering is work
  and skipping it is invisible until a gizmo ships under a panel.

A test asserts that every interactive element in each canvas appears in the tree, so that
*forgetting* fails rather than silently narrowing what the other assertions cover. Tagged
`test`, and it is the entry that makes the rest of the convention self-enforcing.

**Where the independent second list comes from is undecided** **[open]**. The test as described
cannot fail on its own: if the tree is the only list of a canvas's interactive elements, a
forgotten element is absent from the tree and from the expectation alike, and the test passes.
It needs a second list to compare the tree against.
[accessibility.md](concerns/accessibility.md) names the canvas's own hit-test list as the
intended source, but nothing is built, so nothing may assume it works. Until then the test is
not known to be able to fail.

**If this proves unworkable in practice, Slint is the named fallback** and the reasons are in
[stack.md](stack.md) — its testing API is stronger, at a cost in coupling and licensing. That is
a cycle-scale reversal, not a tweak, so the prototype that settles it should come early.

## Who writes what **[decided]**

- **Unit tests** — whoever wrote the code. They test what the code does.
- **Acceptance tests** — `acceptance-planner`, from the requirements, **without sight of the
  implementation**. They test what was asked for.

These are different jobs. Tests written by the author of the code encode the code's
assumptions, which is why the second kind is written first and never edited to make an
implementation pass. An acceptance test that seems wrong is a finding, not an obstacle.

**When an acceptance test genuinely has to change, the implementer is the one person who must
not be the one to change it.** Two criteria can contradict each other, and then one of the tests
is wrong and editing it is the only way forward — so the rule cannot be *never*. What it is
instead: the change is raised as a finding, and made by someone who has not read the
implementation. The reason is narrow and worth stating, because the honest-looking case is the
dangerous one — an implementer who has just read the code can write a correct, well-argued
weakening of a test, and nobody downstream can tell it apart from a correct, well-argued
*necessary* one. S2 produced exactly that: a canonical-ordering test was rewritten by the author
of the code it tests, the reasoning was sound, the reviewer agreed the result was right, and the
test still ended up asserting less than the criteria had asked for, by the one hand the
separation exists to keep off it.

## Not tested, and why **[proposed]**

Each with its reason. A gap on record is a decision; an unmentioned gap is a surprise.

| Not tested | Why, and what stands in |
|---|---|
| Wall-clock frame time, and the contended budget | No reference machine is available for routine testing. The counters carry the requirement instead — [platform.md](requirements/platform.md#how-this-is-verified-proposed) owns the reasoning and what it costs |
| Anything on macOS beyond building | No Mac to test on — [platform.md](requirements/platform.md) sets the tier and what may be claimed. A hosted runner says it builds and that structural assertions pass |
| Rendered pixels | Asserted on structure, never on pixels — the project-wide rule. Screenshots go to a human gate, for a person to look at |
| A puppet's visual correctness | Judgment, at a gate. Whether a rig looks right is not a thing an assertion reaches |
| The OBS output path | The spike has run ([2026-11-27-transparency-spike.md](research/2026-11-27-transparency-spike.md)) and its assertions are on the pixel values OBS emits, which is the one place pixels are the right unit. Nothing is testable in CI until the plugin [performing.md](requirements/performing.md#which-platforms-need-an-obs-plugin-decided) chose exists, because the route under test is a running OBS on a real desktop |
| Identifier reuse by a third-party writer | Duplicate identifiers within a file are detectable and rejected. Reuse across time by a writer that is not ours is undetectable without history nobody keeps. A recorded limitation, not a requirement |
| Whether an aggregate count limit fires before or after its collection is built | A just-over fixture puts the two readers one item apart, below allocator noise, so no peak measurement separates them. Standing in: the peak bound against the parse-tree and whole-load budgets, which catches gross multiplication of what a lawful file holds. What would actually check it: a count of parse-tree allocations at the moment of refusal, or a fixture whose over-limit margin is a large multiple rather than one |
| Third-party tools reading our files | The generated conformance fixture proves a valid puppet can be written without our code; it does not prove anyone else's tool reads one |
