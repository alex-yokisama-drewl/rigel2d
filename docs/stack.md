# Stack

What it is built on, how to run it locally, and what runs on push.

The evidence behind every row below is in
[research/2026-11-26-stack.md](research/2026-11-26-stack.md), which marks each claim as read in a
library's own source, reported by a third party, or inferred from an API's shape. **Nothing in
that research was observed** — no code was built or run when it was written. Since then the
transparency conditions below have been measured, and the build has been walked on a bare
machine; everything else here still rests on documented behaviour rather than on use. [decisions.md](decisions.md) carries what lost.

## Built on **[proposed]**

| Layer | Choice | Why |
|---|---|---|
| Language | Rust | No collector to put a pause inside an 8 ms 99th-percentile budget, and a counting `GlobalAlloc` makes the per-frame heap-allocation counter [platform.md](requirements/platform.md) demands exact rather than approximated |
| GPU abstraction | wgpu | Creates pipelines when asked, synchronously, which is what [I5](invariants.md) needs. Its Metal backend is first-party, which is what makes macOS a build target rather than a port |
| Windowing | winit | One API across the platforms, and it lets the render surface be a window no toolkit owns |
| UI toolkit | egui, through `egui-wgpu` | Its test harness reads an AccessKit tree headlessly, which is the only Rust answer that checks the roles, accessible names and geometry of the tree egui builds. **It says nothing about delivery**: whether the platform adapter (UIA on Windows, AT-SPI on Linux) hands that tree to assistive technology cannot be automated here. MIT/Apache-2.0, which leaves the deferred plugin question open |
| Plugin host, when it arrives | Undecided, WebAssembly likely | Not built now. Recorded because Rust having no stable ABI is usually called a weakness and here is nearly irrelevant: [I1](invariants.md) wants a sandbox, and a WebAssembly host commits to no native ABI today |

### What the transparency spike settled **[decided]**

Transparency was the first thing this choice was exposed to, and it has been measured rather
than reasoned about ([research/2026-11-27-transparency-spike.md](research/2026-11-27-transparency-spike.md)).
**A decoration-free winit window emits correct premultiplied alpha into a real compositor on
Linux/X11, and alpha reaches OBS on both Linux and Windows. The stack survives.** What came out
of it is a set of conditions:

- **The backend must be pinned on Windows.** wgpu's default selection chose Vulkan on the machine
  tested, which crashes with an access violation — offscreen as well as windowed, so it is not a
  transparency fault. DX12 and OpenGL both render correctly. A build that leaves the choice to
  wgpu picks the one that failed there. **Whether the crash is that driver or Windows generally
  is unknown**: it was one machine, with an Intel HD Graphics 630 and a GeForce GTX 950M.
- **No wgpu backend on Windows offers an alpha-capable swapchain.** DX12 reported `Opaque` alone,
  Vulkan `Opaque` and `Inherit`, because presentation goes through `CreateSwapChainForHwnd`;
  desktop transparency there needs DirectComposition or a layered window and wgpu exposes
  neither. **Output is unaffected** — `Opaque` ignores alpha for desktop compositing rather than
  discarding it from the buffer, and the capture route reads the buffer.
- **The surface format and its colour space must be pinned explicitly, on every platform.** The
  spike pinned `Bgra8Unorm`. An sRGB surface applies the transfer function a second time and
  falsifies every measured value silently — a half-transparent white reads about 188 where the
  reference table says 128, which looks like a plausible result rather than a bug. wgpu 30 added
  `SurfaceConfiguration::color_space`, whose default `Auto` resolves to `Srgb`, so the hazard is
  now reachable without anyone asking for an sRGB *format*. With a linear format the shader's
  values still reach the surface unencoded — the colour space only tells the compositor how to
  read them — but anyone carrying over the older two-field mental model will miss it.

  **What it is pinned to: `Bgra8Unorm`, with the colour space stated rather than inherited.** The
  value is the one the spike ran under; what the pin buys is that it is *stated*, so no wgpu
  default can move it. **It is not a claim that our values are sRGB-encoded** — they are linear
  and premultiplied ([decisions.md](decisions.md)), and the colour space only tells the
  compositor how to read them. **The desktop path's colour correctness is therefore unmeasured**,
  which is the compositor row that has been Studio's since the spike: a capture route is handed
  our buffer, while a compositor blends it against a background we never see. Settled 2026-12-05,
  and the one place to change it is the surface requirements the runtime refuses a surface
  against.

**What is affected is the editor's preview on Windows**, which cannot be transparent on the
desktop. That is a platform difference in Studio and it is not yet designed for; it belongs to
the Studio cycle.

macOS is unobserved, and so is the windowing assumption there.

### Moving to a new wgpu major **[decided]**

First-hand from the spike's port to wgpu 30, and the support for the re-check note at the foot
of this document. This note names its version so that it ages visibly.

- **Read the vendored source in one pass before porting**, under
  `~/.cargo/registry/src/*/wgpu-<major>*/src/api/`. wgpu 30's API differed from older versions
  enough to make guesses worthless: `PipelineLayoutDescriptor` has `immediate_size` where it had
  `push_constant_ranges`; `multiview` became `multiview_mask` and is now required on
  `RenderPassDescriptor` too; `PollType::Wait` is a struct variant needing `submission_index` and
  `timeout`; `get_mapped_range` returns a `Result`; `InstanceDescriptor` has no `Default`, though
  `Instance::default()` exists. Reading settled all of it at once, where compiling and fixing one
  error at a time would have taken several passes. **Do this before the port, not during it.**
- **The one that fails silently:** `SurfaceTexture::present` is gone in wgpu 30; presentation
  moved to `Queue::present`, and a frame that is merely dropped is *discarded* rather than shown.
  A port that drops the call compiles and renders nothing, with no error.

### The render surface is a window the toolkit does not own **[proposed]**

This is part of the choice rather than a refinement of it.

Live's render surface is a bare winit window with a wgpu surface, undecorated, and carrying
alpha — transparent **on the desktop** on Linux, but not on Windows, where no wgpu backend offers
an alpha-capable swapchain (above). The alpha reaches the capture route either way,
with no widget toolkit linked into its draw path. Live's control surface, and all of Studio, are
egui on a **separate** window sharing the same wgpu device, so Studio's viewport is a paint
callback into that device rather than a second renderer.

What follows is the reason for the split:

- **[I2](invariants.md) stops being a rule to remember.** Nothing but puppet content reaches the
  render surface because the toolkit has no access to that window at all.
- **egui's per-frame cost stays out of the player's budget.** egui lays out every frame and its
  own documentation puts that at 1–2 ms, against a 4 ms solo CPU budget. On a separate window
  with its own repaint cadence, idle unless something is being adjusted, it is not in the frame
  loop that the budget binds.

**Tethering the two windows was tried and rejected**, on 2026-12-05. The bare render window is
awkward to live with: it swallows clicks over a rectangle nobody can see, it does not minimise
with anything, and the desktop glares through it. Having the control window own the render
window's position, its minimise state and its click-through all works mechanically — and was
rejected anyway, on stacking. The render window is either always on top, which puts an immovable
rectangle over everything the person does, or an ordinary window that disappears behind the next
one they open; the toggle between those is a third state to explain. **A child window is not the
mechanism**, though winit offers one: on X11 and on Windows alike a child is confined to its
parent's client area, and OBS builds its window lists from top-level windows, so the capture
target would be the thing lost. Recorded so it is not re-proposed —
[2026-12-05-stock-window-capture-and-the-tether.md](research/2026-12-05-stock-window-capture-and-the-tether.md)
carries the mechanism that worked and what Windows would do differently.

### Workspace **[proposed]**

| Crate | Owns |
|---|---|
| `rigel-format` | Parsing, validation, canonical writing. No GPU, no window, no toolkit |
| `rigel-runtime` | Evaluation and the render stage, on `rigel-format`. **Names no graphics library** — it produces a command stream and the counters read from it, which is what lets CI count a frame with no device. See [runtime.md](runtime.md) |
| `rigel-wgpu` | The `Backend` implementation: the device, texture upload, pipelines, and submission of a recorded frame. **The only crate that names wgpu**, which is what keeps the sentence above true of what is *linked* and not merely of what is called — `scripts/no-backend-in-the-runtime.sh` is the gate on it |
| `rigel-studio` | The editor |
| `rigel-live` | The player |

The crates that make the product are above. These make its **test material**, and nothing above
depends on them:

| Crate | Owns |
|---|---|
| `rigel-fixtures` | The hand-authored puppet fixture corpus and its builder |
| `rigel-workload` | The generator for the workloads too large to commit, and its digest manifest |

Both depend on no other crate in the workspace, so that what they write is evidence about the
format rather than about our own reader and writer. The crates live under `crates/`, on edition 2024 with resolver 3. `Cargo.lock` is committed
because [ops.md](concerns/ops.md) requires release builds to pass `--locked`, and a lockfile that
is not in the repository cannot be locked against.

`rigel-format` is separate so that the validator builds and runs without a GPU or a window —
which is what lets CI exercise it, and what makes a standalone validator a thing a third party
can run. The workload generator needs no GPU either, but for a different reason: it depends on
no crate in this workspace at all, so it is not downstream of this separation.

## Running locally **[proposed]**

**Run verbatim on a bare `ubuntu:24.04` container**, rather than remembered. Debian-family
package names; another distribution needs its own equivalents.

```
sudo apt-get update
sudo apt-get install -y curl build-essential   # rustup arrives over https; cargo needs a linker
curl -sSf https://sh.rustup.rs | sh -s -- -y   # the defaults are what we want
. "$HOME/.cargo/env"                           # rustup edits your login profile, not this shell
cargo build --workspace                        # the first cargo run installs the pinned toolchain
cargo run -p rigel-studio
cargo run -p rigel-live
```

**To see a puppet actually drawn**, before either application does anything:

```
cargo run -p rigel-wgpu --example viewer -- [<puppet file>]
```

A decoration-free window, defaulting to the `rigged` fixture, Escape to close. It is scaffolding
that Studio and Live delete, and it exists for the human gates. **It will look dark on an X11
desktop, and that is correct** — the frame is linear light and a desktop compositor reads encoded
values, which [runtime.md](runtime.md) *The frame has one convention* names as the one consumer
the conversion cannot reach. Nothing in it converts, because the point of looking is to see what
Live will emit.

rustup installs the pinned toolchain itself on the first `cargo` command, so no version is named
here and none goes stale.

**Several of those lines exist only because the block failed without them**, and each is the kind of
thing that survives being remembered rather than run: `apt-get update` because a bare image
carries no package lists; `sh -s -- -y` because the installer is otherwise interactive; and
sourcing `cargo/env` because rustup writes PATH into your login profile and the very next line
runs `cargo`. The container has no `sudo`, so the walk supplied a shim that execs its arguments
and the text above ran unmodified.

**That package list is a floor and it will grow.** It was established against a workspace whose
crates had no dependencies at all, and **the bare-container walk has not been repeated since**
`rigel-wgpu` took wgpu and winit. The Wayland or X11 development headers and the Vulkan loader
are pulled in by those dependencies, so the list may already be short; whoever repeats the walk
establishes the packages the same way and extends the list here.

**A container is not a desktop.** The walk establishes that the build and these commands work
from nothing. It says nothing about a display server, a GPU driver or a compositor — which is
where the render surface described above actually lives, and where the S0 spike found that the
interesting failures are.

## Configuration **[proposed]**

Neither application requires configuration to start, and that is a property worth keeping: a
beginner's first run must not involve a settings file.

What exists is application configuration in the platform's standard per-user location — the
output device, window placement, and the input port, and in Live the per-source normalisation and
channel renames. **None of it is scene content**, for the reason [scene.md](scene.md) gives. A
missing or unreadable configuration file falls back to defaults and never blocks startup, which
is the same rule as
[a missing output device](requirements/performing.md#nothing-stops-the-puppet-rendering-decided).

There are no secrets, no accounts and no service endpoints, because
[neither application opens an outbound connection](decisions.md).

### What a fallback to defaults may overwrite **[proposed]**

A configuration file that is **missing** falls back to defaults silently. One that **exists but
cannot be read** is kept and never overwritten: the application starts on defaults and says so
once in the control surface, which also offers a reset.

**Because** Live's configuration holds per-source normalisation, which is per-person calibration
that is expensive to redo, and a silent overwrite would destroy it. The reset exists because a
beginner will not find the per-user directory. The checks are in [ops.md](concerns/ops.md).

## On push **[proposed]**

In order, each blocking a merge **except gate 3**, which runs and blocks nothing: the owner chose
on 2026-12-06 to let the counter baseline run advisory first, so `gate 3 — the counter baseline`
is not among the required status checks on `master`. Stated here because an absent requirement
that does not explain itself is indistinguishable from one nobody got round to. They run as
GitHub Actions, in
`.github/workflows/push-gates.yml`: one ordered job for the Linux gates, and a separate matrix job
for the Windows and macOS builds.

**One run per commit carries the gates.** `push` covers every branch here, so a same-repo pull
request's checks are already on its head commit before the pull request exists; `pull_request` is
there for **forks**, which cannot trigger `push` in this repository, and every job is skipped
when the pull request comes from this repository.

**A same-repo pull request therefore still shows a second, skipped check** beside the real one.
That is harmless and deliberate: branch protection counts a skipped job as successful, so the
required contexts are satisfied by the push run and the skipped twin can never block a merge —
which was the whole defect. The skipped matrix job reports under the literal name
`builds only — ${{ matrix.os }}`, unexpanded, because a job skipped before matrix expansion has
no matrix value to interpolate. It is not a required context and not a broken job.

**A skipped run must never be able to cancel a real one**, so the concurrency group is keyed by
event as well as branch. The first attempt at this change keyed both events together and was
caught by its own pull request: the skipped `pull_request` run cancelled the `push` run carrying
every gate, leaving three `cancelled` checks under required names.

**Because running both produced a merge block, not just wasted minutes.** Both runs attach check
runs under the same required context names to the same commit, so a macOS job the runner queue
times out at fifteen minutes leaves a `cancelled` check that blocks the merge although its twin
is green — and `enforce_admins` is on, so nobody can override it. Keying both events into one
concurrency group does not fix that either: `cancel-in-progress` then reliably leaves a cancelled
check under a required name.

| | Gate |
|---|---|
| 1 | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| 2 | `cargo test --workspace --locked` — unit and acceptance tests, and the structural UI assertions — run through `scripts/test-record.sh`, then `scripts/tests-ran.sh`, `scripts/fixtures-check.sh` and `scripts/workloads-check.sh` |
| 3 | `scripts/counter-baseline.sh` — every counter against its committed baseline, on the reference and stress puppets. A job of its own |
| 4 | `scripts/docs-check.sh` |
| 5 | `scripts/no-outbound.sh` over our own code, `scripts/locked-graph.sh` over the dependency graph, `scripts/actions-pinned.sh` over the workflow files, `scripts/allocation-bounded.sh` over the decoding path, `scripts/no-backend-in-the-runtime.sh` and `scripts/recording-only-through-begin-frame.sh` over the render stage, `scripts/every-creation-is-counted.sh` over the wgpu backend, `scripts/documented-gates-run.sh` over this table, `scripts/one-write-path.sh` over the product crates |

**This table is itself checked.** `scripts/documented-gates-run.sh` compares every
`scripts/*.sh` named anywhere in this document against every script a workflow actually invokes,
and fails on one that is named and run by nothing. It exists because this repository has produced
two of those — `scripts/no-outbound.sh` during S1, and `scripts/every-creation-is-counted.sh`
during S6, the latter described at length here, recorded in a feature document as *run as a
gate-5 step*, and present in no workflow file for four tasks while guarding the counter
[I5](invariants.md) is asserted on. A named check nobody runs reads exactly like one that runs
and passes, which is why the second occurrence bought a check rather than another fix.

Gate 3 is the one that carries the frame budget, and it runs without a GPU. **It is advisory**:
see the opener above — it runs on every push and is required by nothing, by the owner's choice.
See
[runtime.md](runtime.md#counters-are-the-requirement-proposed). **It went live on 2026-12-06**,
when S6 committed the first baseline;
`crates/rigel-runtime/tests/counters/baseline.txt` is the file it reads, and that file carries
every counted quantity — with a measured ceiling, or with the reason it has none. It runs
without a GPU in a stronger sense than the others need: every quantity it commits a ceiling for
is counted with **no backend in the process at all** and no global allocator registered, so the
gate establishes every condition its own figures are read under.

**Two rules, because the requirement is two rules.** No counter above its row, and a change that
moves a figure moves a stated reason with it in the same commit
([platform.md](requirements/platform.md#how-this-is-verified-proposed)). The second is checked
rather than honoured: the script reads the commit that last touched the baseline and fails if a
`ceiling` row moved and no `# reason:` line did. That needs history, which is why gate 3's job
checks out at full depth — and the script fails rather than passing when the history it needs is
not there, a check it cannot make being the one thing it must not report as clean. The figures
carry **no margin**, which is the design: a baseline is a tripwire rather than a budget, so any
increase stops and asks a person to say why.

The others run too. Gates 1, 2, 4 and 5
run on Linux; the build is additionally exercised on Windows and on a hosted macOS runner, which
can say that it builds and that structural assertions pass and nothing more
([platform.md](requirements/platform.md) is explicit that no stronger macOS claim is founded).

**Gate 2 is separate steps, because a passing suite is not by itself evidence.** `cargo test` over
a workspace with no test exits zero, so one step reads the `tests_run` the record carries and
fails on zero — the entry in [ops.md](concerns/ops.md), bound from the first subsystem with tests
to lose. Two more check that the test material still reproduces from its generator: the committed
fixture corpus against its builder, and the generated workloads against a committed digest
manifest. The acceptance tests assert against both, and drifted material quietly changes what they
mean. The suite runs through `scripts/test-record.sh` so that the step after it reads a record
rather than re-running the suite to find out what happened
([testing.md](../.claude/rules/testing.md) makes results state on disk).

**Gate 5 is a set of source lints, and the split is the point** — each is blind to what the
others see, which is why they are separate rather than one check. `scripts/no-outbound.sh` greps
first-party source, so it is structurally blind to the dependency graph: a crate that pulls in an
HTTP client transitively is invisible to it, which
[security.md](concerns/security.md) records as the likeliest way the no-outbound decision actually
breaks. `scripts/locked-graph.sh` is the other half — it refuses a network client, a git source,
an alternative registry and a registry dependency with no checksum. `scripts/actions-pinned.sh`
refuses any `uses:` that is not a 40-hex commit hash, because a tag is a mutable pointer in
somebody else's repository and one `@v4` would otherwise pass every gate here.
`scripts/allocation-bounded.sh` refuses an allocation sized from a length the file controls with
no load limit checked on that length first — the check
[security.md](concerns/security.md) had described for two subsystems without implementing, and
which found an unbounded reservation on its first run.
`scripts/no-backend-in-the-runtime.sh` refuses a `Backend` held anywhere in `rigel-runtime` that
a non-test path can reach, which is the code half of `WARM-4` and `WARM-5`
([platform-acceptance.md](requirements/platform-acceptance.md)): both criteria are orderings the
host application issues, so a test has to sequence the calls itself and can only show that the
surface permits the required order — where a crate that holds no backend cannot call one from a
frame at all. `scripts/recording-only-through-begin-frame.sh` compiles, from outside the crate,
the shapes that would record into a frame other than through what `begin_frame` returns, and
requires each to fail for the error it was written for — the code half of `SURF-7`.
`scripts/every-creation-is-counted.sh` refuses a wgpu creation call written anywhere in
`rigel-wgpu` but the one file that counts for it, and a `wgpu::Device` reaching anywhere that
could make one — because `resource_creations` is what [I5](invariants.md) is asserted on and
gate 3's baseline rests on that, so a creation the counter cannot see is a ceiling asserting
nothing. Its subject owns the device rather than naming a rule about it, which is why the gate
is short: every method of `CountingDevice` is named for what it makes, leaving `create_` to mean
a raw call and nothing else.

**Each of these self-tests before it scans.** A lint that has never been seen to fail is not
known to work, and this set has already produced one that could not: an awk reserved word made
the scanner a syntax error, and a scanner that emits nothing reads as a clean tree.

**Every one of those scripts runs `--self-test` before its real scan**, planting each forbidden
and each allowed form and asserting the verdict. A deny-list verified only on the day it was
written will one day be green for the wrong reason; on its first run `no-outbound.sh`'s self-test
caught a live bug in the script's own pattern table.

### What runs off the push path **[proposed]**

One thing does, and it is deliberately not a gate.

| | Check | Runs |
|---|---|---|
| The soak | `scripts/soak.sh` — counters, resident bytes and the playing set **flat** over four hours of simulated stream, on the reference puppet | **Nothing yet. By hand.** A nightly workflow is the owner's call and has not been made |

**Nothing schedules it, and that is a decision waiting rather than a thing forgotten.** The soak
exists, passes, and is run with `scripts/soak.sh`; what does not exist is a workflow that runs it
without being asked. Adding one to this repository is the owner's, and until it is added **a leak
is found when somebody runs the soak and not before**.

**It could not become a gate anyway.** A scheduled workflow runs on the default branch and
attaches its check runs to no pull request, so such a context can never be required and nothing
there would block a merge. [platform.md](requirements/platform.md) says why a gate is the wrong
shape for it: four hours at sixty
frames a second is upward of eight hundred thousand advances, and a push gate that slow is a push
gate somebody switches off. What that costs is that a leak introduced on a branch is found the
next morning rather than on its pull request, and the alternative was a gate nobody would keep.

**It is a different claim from gate 3's**, which is why it is a separate run rather than more rows
in the baseline. Gate 3 asks whether a counter is above a committed ceiling; the soak asks whether
it moved at all, against another segment of the same run. A ceiling passes a ramp that stays
beneath it; flatness does not. [testing.md](testing.md) owns the shape and the warm-up rule.

**Trap, for whoever schedules it: a schedule GitHub disabled is a check that still looks
present.** A repository with sixty days of no commits has its scheduled workflows disabled
silently, and the workflow file, this table and `scripts/documented-gates-run.sh` would all go on
agreeing that the soak runs nightly — because the file is there and it names the script. That
check reads the tree, and the tree is not where this one fails. Any scheduled workflow added here
wants `workflow_dispatch` beside the schedule, so the soak can still be run by hand, which is what
*before a release* means today.

**Trap: branch protection on `master` requires the CI checks by name, as strings.** Renaming a
workflow job fails nothing — protection simply stops covering it, and the check quietly stops
being required while every run still shows green. The matrix job's names embed the runner labels,
so changing a runner label does the same. Rename and re-point together, or do not rename.
Required today: `gates 1, 2, 4, 5`, `builds only — windows-latest` and
`builds only — macos-latest`, with `strict` on and admins enforced. `required_linear_history` is
**off**, deliberately: each subsystem lands as a merge commit, which linear history forbids.

### What a release requires **[proposed]**

A release is built by CI from a tag. The conditions it must meet are the entries under
*Building and shipping* in [ops.md](concerns/ops.md), and are not restated here.

| Platform | Packaging |
|---|---|
| Linux | A plain tarball and an AppImage. **Not a sandboxed format**: a sandbox breaks the absolute puppet paths a scene stores ([scene.md](scene.md)) and the per-user configuration location above |
| Windows | A zip, with an installer only if one proves necessary |
| macOS | A disk image, at its best-effort tier |

Artifacts are published with checksums on the same public forge as the issue tracker.

## Test command **[proposed]**

`.claude/test-cmd` holds it, which is what `scripts/test-record.sh` reads. The harness and the
gates are [testing.md](testing.md).

**CI does not go through either.** Gate 2 runs the cargo command directly, so no result is
recorded in CI and the two can drift — they are kept identical by hand today. The consequence
for the release job, which is specified to require a recorded result, is in
[ops.md](concerns/ops.md)'s *Building and shipping*.

## What this choice is still exposed to **[open]**

Each of these would reverse or amend the choice, and each has a spike that settles it. Nothing
should be built that assumes any of them has gone well.

1. **egui's accessibility tree contains only what egui populates**, so a custom-painted canvas —
   Studio's mesh editor, its timeline, its parameter graph — contributes nothing unless its
   author says so. Studio is mostly custom canvases, which makes this a question about Studio's
   verifiability rather than about a toolkit feature. [testing.md](testing.md) carries the
   convention that answers it, and Slint is the named fallback if the convention proves
   unworkable.
2. **wgpu creates render passes and framebuffers lazily, on first use, inside the frame loop.**
   Pipelines and shaders — the expensive part — are eager, which is why wgpu passes at all. These
   two are cheap metadata objects and a warm-up pass during load is the mitigation
   [platform.md](requirements/platform.md) already prescribes, but they are a non-zero
   resource-creation counter from the first presented frame onward, which is
   [I5](invariants.md) as stated.

**Re-check this document at the start of each cycle.** wgpu's major versions move fast and the
`wgpu-hal` internals the second point rests on are not a stable API.
