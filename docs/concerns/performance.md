# Performance

Cost at scale, in queries, payload and perceived latency. Mostly a question of what happens when
the data is a thousand times larger than it is in development.

## Universal

### Queries

- **No query inside a loop** — `test`
  The N+1. Assert on query count for the endpoint, not on wall-clock time — a count assertion is
  deterministic and a timing assertion is flaky.
- **Every query a user can trigger hits an index** — `script`
  Explain-plan check for the paths that matter.
- **Every list is paginated, bounded, or provably small** — `test`
  "Provably small" means a constraint enforces it, not that it is small today.
- **Queries are bounded by a timeout** — `judgment`

### Volume

- **Behaviour at realistic scale is known** — `judgment`
  Name the number: how many rows, how many concurrent users, how large a file. An unstated
  assumption about scale is the commonest source of a surprise in production.
- **Nothing unbounded is held in memory** — `judgment`
  Reading a whole table, a whole file, or a whole upload.
- **Background work is idempotent and retryable** — `test`

### Payload and perceived speed

- **Page or response weight is budgeted** — `script`
  A number, checked in CI. Weight only ever grows without one.
- **Images are sized and served at the dimensions used** — `script`
- **Anything slow reports progress** — `test`
  Cross-reference `ux.md`. Perceived latency is mostly a UX problem.
- **The common path does not wait on the uncommon one** — `judgment`

### Caching

- **What is cached, for how long, and what invalidates it, is written down** — `judgment`
  A cache with no stated invalidation is a correctness bug with a delay on it.
- **A cache miss is not catastrophically slower than no cache** — `judgment`

## This project

<!--
Generated at planning, approved by the user, grown by harvest. See README.md.
Record the realistic scale numbers and the budgets here on the first planning sweep — the
Universal entries reference them.
-->

### The frame loop

- **Every quantity the verification table names has a counter, and one without cannot be added** — `script`
  `crates/rigel-runtime/src/counted.rs` transcribes [platform.md](../requirements/platform.md)'s *How this is verified* into a type whose `read`, `driver`, `group`, `condition` and `cadence` are exhaustive matches with **no wildcard arm**, so a quantity declared with nothing behind it does not compile — demonstrated by planting one and reading four `E0004`s. The build is the check; `cargo clippy --workspace --all-targets` is where it fires. *Catches:* the table growing a column the code never gained, **which happened and went unseen until S6** — the table named vertices deformed, binding evaluations, load steps, bytes read and bytes written, and none existed. **Residual, and it is `judgment`:** nothing can read a sentence somebody added to a requirements table and never transcribed. What is now impossible is a transcription with no counter.
  Harvested at the S6 counter-set work, 2026-12-06.
- **The soak's flatness rule is equality between segments, with no tolerance** — `test`
  Per-segment extremes compared against the first measured segment, warm-up excluded, the stimulus periodic and a `const` block refusing to build when a segment does not hold a whole number of periods. Self-tested in the ordinary suite over a ramp, a returning sawtooth, a dropping floor, a series flat at zero and a flat non-zero allocation. *Catches:* **the first thing that will be proposed when this fails** — a tolerance. Zero tolerance is affordable because every figure is compared with another from the same run, build and machine, and `estimated_shaded_pixels` measured bit-identical across all twenty-four segments; a tolerance was tried and ruled out by that measurement, not by taste.
  Harvested at the S6 soak work, 2026-12-06.
- **Every per-frame counter has a committed baseline ceiling** — `script`
  `scripts/counter-baseline.sh`, gate 3, over `crates/rigel-runtime/tests/counters/baseline.txt`. Failing on any counter above its row, and on a change that moves a figure without moving the file's stated reason — the second half checked rather than honoured, by reading the commit that last touched the file. **The file carries every counted quantity, enumerated from `Counted::ALL`**, and one with no figure carries the reason it has none. The reasons are read off `Counted::driver` rather than listed: a quantity whose correct value is zero and whose zero a criterion already asserts outright gets no ceiling, because a ceiling is the weaker rule; nor does one the stream's own arrangement drives rather than a row of the dimension table; nor does one nothing performs the operation for. **State changes are the arrangement-driven shape**, and their absence is the owner's ruling of 2026-12-06 rather than an omission. *Catches:* any per-frame work that grows — every one of which passes a steady-state test on a small fixture.
  **Three limits this entry does not get to leave implied.** It is **advisory**: `gate 3 — the counter baseline` is not a required status check on `master`, by the owner's choice on 2026-12-06, so it runs and blocks no merge. Its window is **120 frames of physics with no animation playing**, so work that grows only while an animation plays or a source feeds channels is outside the measurement — the soak reaches that case, by hand and on `reference` only. And *every counter* means every member of the counted set: a lookup, an install derivation or a physics step has no counter and so no ceiling.
  Seeded at planning, 2026-11-26. Became a script at the S6 baseline work, 2026-12-06.
- **Per-frame counters scale no worse than linearly from the reference puppet to the stress puppet** — `test`
  `CNT-8`, one assertion per quantity naming the dimension that drives it, over maxima on both workloads. Catches accidental quadratic behaviour in **deformation composition** — and **not in physics**, which this entry claimed until 2026-12-06: no counted quantity measures physics work, so quadratic physics would pass. Of the five quantities asserted, *binding evaluations* equals its dimension because a correct build evaluates each binding once, and *offscreen passes* is twice its row because the generator pairs one composite kept open with every masked one; a ratio holding where the driver and the counter move together by construction is weak evidence, and `vertices_deformed` and the shaded-pixel figure are the two that could actually notice composition going superlinear. **Every quantity passes with almost no margin** — the figures are in [platform.md](../requirements/platform.md), *Cost grows no worse than linearly* — which is a property of the declaration and not a fault in the runtime, and is what the subsystem committing a ceiling has to reckon with.
  Seeded at planning, 2026-11-26. Became a test at the S6 growth work, 2026-12-06.
- **Nothing in the frame loop resolves by name or scans linearly** — `judgment`
  → `test`: the name-resolution counter is zero, and animation lookup is independent of animation length.
  **A frame spans the input delivered to it and the advance that consumes it**, and that clause is the whole of what this entry asserts: a packet arrives between advances, so a count taken across the advance alone reads zero under exactly the build that resolves a channel name per packet. This entry's own test did that until 2026-12-06 — it set one value *before* its window and none inside it — and was verified blind by planting the per-packet build and watching it stay green. `CNT-4` carries the claim in full; the test here now sends a packet on every frame of its window and fails under that build.
  Seeded at planning, 2026-11-26. Hole found and closed at the S6 `CNT-4` work, 2026-12-06.
- **Seeking a keyframe is logarithmic in the worst case, and a time jump never scans** — `test`
  Fixture with a forward jump, a loop wrap, a backward seek and a first evaluation, on the smallest animation and on one keyframe per frame. Makes the entry above concrete for keyframes. *Catches:* a forward-advancing cursor that walks every keyframe it skipped — which passes every steady-state test and fails precisely on a deadline miss, when the budget is already blown.
  Seeded at the animation planning sweep, 2026-11-28.
- **Issuing a playback command or firing a trigger allocates nothing** — `test`
  *Catches:* per-track playback state created lazily at play time, which is CPU allocation in the frame loop at the exact moment a source drops.
  Seeded at the animation planning sweep, 2026-11-28.
- **Work per frame is counted by playing state, and held animations have a stated ceiling** — `test`
  *Catches:* hold animations accumulating with nothing stopping them, quietly raising per-frame cost over a stream.
  Seeded at the animation planning sweep, 2026-11-28.
- **A looping playhead is wrapped, not accumulated, and the soak asserts it** — `test`, **run by hand only**
  Every playhead is held inside what its own **stored** end behaviour allows, derived from the puppet rather than from the runtime, with a wrap-count floor so a frozen puppet cannot pass by being flat for the wrong reason. Caught the planted removal of `rem_euclid`. *Catches:* float drift that grows with elapsed time and appears only hours into a stream. **Blind to one case:** `Runtime::playhead` returns `None` for a stopped animation, so a playhead accumulating while stopped is unobservable here. Nothing reads it today, which is why the gap is recorded rather than closed.
  Seeded at the animation planning sweep, 2026-11-28. Asserted at the S6 soak work, 2026-12-06.
- **Every per-frame loop is over the playing set, not over all content** — `test`
  Count loop **iterations**, not evaluations, over a puppet with many idle animations against one with few, and assert the counts are equal. *Catches:* `advance_playheads` and the driving loop walking every animation and every track to skip the idle ones — which the entry above does not catch, because evaluations are already correctly confined to playing tracks and only the iteration is not.
  Caught at review, 2026-11-30, on the S4 evaluation-pass review.
- **The frame loop allocates nothing over a fixture exercising every stage at once** — `test`, **the fixture still owed**
  **No such fixture exists.** What the corpus carries is two narrower measurements, and the coverage assertion below sits on both of them meanwhile; the entry is written for the file it wants, not the one it has, and says so here rather than reading as satisfied. One fixture with a Bézier track, a released animation mid-blend-**out**, an animation mid-blend-**in**, a chain of physics nodes, a mapped channel and an active clamp, advanced for a few hundred frames under the counting allocator. The entering half is per-frame state of its own — a clock per playing animation — and is asserted narrowly meanwhile by `concern_the_frame_loop_allocates_nothing_while_a_track_blends_in`, which starts the animation **inside** the measured window so the entry itself is covered. *Catches:* a stage that allocates only on a path the per-stage allocation tests do not combine. The existing assertions each cover one path, and a release blend, a Bézier segment and a physics node driving a parameter have never run together.
  Caught at review, 2026-11-30, on the S4 evaluation-pass review.
- **The runtime is advanced over the reference and the stress workloads, under the counting allocator** — `test`, **half closed**
  **`reference` is done** — the S6 soak advances it for 864,000 frames under the counting allocator at zero allocations a frame, with physics, cages, chains, mapped channels, opacity bindings, masked composites and all three end behaviours. **`stress` is advanced by nothing**, under the allocator or otherwise, so the half of this entry about the larger size is still owed and *behaviour at realistic scale* still means the smaller workload.
  *Catches:* the claim that behaviour at realistic scale is known being made with no evidence at those sizes. No test installs either workload into a runtime today — only `probe` and `long-animation` — and the generator and the allocator both already exist, so this needs nothing that is not built.
  Caught at review, 2026-11-30, on the S4 evaluation-pass review.
- **Event matching is a lookup, not a scan** — `test`
  Assert that raising a scene event costs the same on a puppet with many animations as on one with few. *Catches:* the trigger scan being linear in animations times triggers, run at the moment a source drops — the one moment the entry above measures allocation at, but not time.
  Caught at review, 2026-11-30, on the S4 evaluation-pass review.
- **A fill completion happens at install and never in the frame loop** — `judgment`, **the counter owed**
  **No fill-solve counter exists.** Until one does this is read rather than asserted, which is exactly the weak form the entry describes the hazard of. A fill-solve counter is zero across `advance`, on a puppet whose sparse two-dimensional parameter carries one binding of **every** kind — transform, deformation, joint and opacity. *Catches:* a build that completes an unstored grid position per frame instead of at install, which is **correct, slow, and invisible to every output-based test**, because the value it produces is identical either way. The install-time entries below bound what derivation costs; none of them says where it happens.
  Caught at review, 2026-12-05, on the S4e opacity sweep.
- **The allocation fixture carries one binding of every kind, and a new kind breaks the build** — `test`
  The fixture for the entry above names its contents, and those contents predate the `opacity` kind — so a binding kind added later sits outside the measured path and nothing says so. Assert coverage with a `match` over `BindingValues` carrying **no wildcard arm**, so the next kind added fails to compile rather than quietly escaping the allocator. *Catches:* each new binding kind being a new allocation path that the one fixture meant to combine every path does not reach.
  Caught at review, 2026-12-05, on the S4e opacity sweep.
- **A per-frame reset over all nodes is permitted only as a bulk copy out of an install-time buffer** — `judgment`
  → `test` by counting reset bytes per node. The *playing set* entry above is written about animations and tracks, and read literally it flags every pose buffer, since each is reset over all content as a memcpy. The distinction that matters is per-node **branching or arithmetic**, not iteration: a memcpy bounded by `NodeCount` is the shape every pose buffer already has. Stated so the entry is neither ignored for all of them nor raised against each new one.
  Caught at review, 2026-12-05, on the S4e opacity sweep.
- **Resident pose bytes per node stay under a stated constant** — `test`
  Asserted from the runtime side, as `BUFFERS_PER_POINT` already is for a cage's points. *Catches:* the pose growing a buffer per node per subsystem, each defensible alone, against the player's whole-process budget — the `resident_bytes` assertion today guards cage points and nothing else.
  Caught at review, 2026-12-05, on the S4e opacity sweep.
- **No first-use work from the first presented frame onward** — `judgment`
  → `test`: resource creations and pipeline preparation are zero on every frame from the first presented frame onward, for every blend, mask and composite combination the puppet uses.
  Seeded at planning, 2026-11-26.
- **A soak run at the stated stream length leaves counters and resident bytes flat** — `test`, **run by hand only**
  `crates/rigel-runtime/tests/soak/` through `scripts/soak.sh`, four simulated hours on `reference`. **Nothing schedules it** — a nightly workflow is the owner's call and has not been made — so this entry is discharged by a test that runs when somebody runs it. The claim is **flatness, not a ceiling**: per-segment highs and lows, every measured segment equal to the first exactly, with the first excluded as warm-up. A ceiling passes a ramp beneath it and a sawtooth; flatness does not, and a planted sawtooth confined to segments 8–14 was caught where a first-against-last comparison would have waved it through. *Catches:* accumulation of any shape. **Two limits:** *resident bytes* here is the measuring thread's net heap allocation, not the whole-process budget and not GPU bytes; and `stress` is unsoaked.
  Seeded at planning, 2026-11-26. Built at the S6 soak work, 2026-12-06.
- **`resource_creations` observes the device rather than being tallied by the backend, and the presenting path is asserted as well as the offscreen one** — `judgment`, **the counter and the assertion owed**
  → `test`. **The counter is a claim the backend makes about itself.** `WgpuBackend` in `crates/rigel-wgpu/src/backend.rs` adds a literal figure at each creation site rather than observing wgpu, so a creation added later without its increment is invisible to the counter that exists to see it. Beside that, `WgpuBackend::submit` calls `create_view` on each acquired swapchain texture. `WARM-1`'s zero is asserted on the **offscreen** path, which is what the task's *done when* names, so [I5](../invariants.md) is unasserted on the one path Live will actually use. The configuration half is thinner still: that row names `reference`, `stress` and `late-blend`, the first two carry no blend mode and no opacity, and the third is marked *Not built*. *Catches:* a creation with no increment. **Closed on 2026-12-06 for the counter half**: `CountingDevice` owns the device, is the only route to creating anything, and counts as it creates, so an uncounted creation is unconstructible and `scripts/every-creation-is-counted.sh` asserts it stays so. The observed figure matched the hand tally exactly — the tally was correct; what it could not be was correct *next time*. **The per-frame view was a defect in this entry rather than in the build**: it is exempt under [runtime.md](../runtime.md)'s own durability test, as the command encoder is, and that document now names it. This entry asserted the opposite, which made it a second owner of a definition S5 had given a single one. It also proposed *the cache that removes the per-frame view*, which would not have worked — an acquired texture exists only within a frame, so a cache still creates one on the first presented frame of each swapchain image. **What is still owed** is the zero asserted on a *presenting* backend, which needs a window and which no test has.
  Harvested at the S5 review, 2026-12-06. Deferred by the owner the same day: a working tool before hardening one.
- **`LOOP-2` and `LOOP-3` assert on a count that the lookup itself must raise** — `judgment`, **the counter owed**
  → `test`. **Both compare numbers that are equal by construction, so the wrong build they name is not caught.** `lookup_iterations` increments once per drawn part and `mask_lookup_iterations` once per masked node, in `crates/rigel-runtime/src/render/mod.rs`, so each total is an item count whatever the code between the increments does. The criteria assert equality between fixture pairs chosen to hold the item count fixed, and that equality holds for a reason unconnected to what the rows are about. *Would have missed:* a build that scanned the texture list per part, which increments identically unless whoever wrote the scan also instrumented it. Closed by an iteration count the lookup cannot avoid raising — the index operation counting, rather than the loop around it.
  Harvested at the S5 review, 2026-12-06. Deferred by the owner the same day: a working tool before hardening one.

### Memory and loading

- **Parts sharing one texture leave resident texture bytes and upload count unchanged** — `judgment`
  → `test`. Asserts the `[decided]` texture-reuse requirement in `puppet.md`.
  Seeded at planning, 2026-11-26.
- **Startup and load budgets hold with every derived cache empty** — `judgment`
  → `test`.
  Seeded at planning, 2026-11-26.
- **Import peak memory is independent of PSD layer count** — `judgment`
  → `test`.
  Seeded at planning, 2026-11-26.
- **Resident bytes for animation are linear in keyframes at a stated per-keyframe size** — `test`
  *Catches:* storage that fits the payload limit and not the memory budget — the distinction between a limit and a budget, made checkable.
  Seeded at the animation planning sweep, 2026-11-28.
- **Generated artwork is not flattered by its own pattern** — `test`
  `crates/rigel-workload`'s `payload_is_near_incompressible`: a generated payload must reach nine tenths of its raw RGBA8 size, a floor rather than the figure. *Caught:* a gradient-and-checker texture deflating about a hundred to one at megapixel sizes, so a workload reproduced every declared pixel and byte row exactly and made every *Puppet load* figure measured against it meaningless. Artwork entropy is not a row in the dimension table, so nothing else in this project would have seen it. Anything later that changes how a payload is generated is the thing this entry is for.
  Harvested from S3 task 2, 2026-11-28.

### What the tests themselves cost

- **A test writing a large file removes it on every exit path, including a failed assertion** — `judgment`
  → `script` or a shared guard once `tests/acceptance/support.rs::scratch` removes its directory for the whole acceptance suite; today only the workload tests carry one of their own. *Caught:* `scratch` never removing anything, for any test in that suite, leaving tens of thousands of directories on one machine — enough that a `/tmp` glob failed with *argument list too long*, which is also how an attempt to measure the leak by globbing goes wrong. A workload test writes hundreds of megabytes, so the failure mode is a full disk rather than clutter.
  Harvested from S3 task 4, 2026-11-28.

### Input and editing

- **The input path is latest-wins and bounded, and its latency in frames is asserted** — `judgment`
  → `test` with an injected clock, including a flood case and a many-distinct-channel-names case.
  Seeded at planning, 2026-11-26.
- **Edit cost, undo step size and bytes written per save are independent of total puppet size** — `judgment`
  → `test`.
  Seeded at planning, 2026-11-26.

### Texture lifetime, copy, paste and symmetry

- **An operation that only re-references artwork creates no texture, uploads nothing, and retains no pixels in its undo step** — `judgment`
  → `test`: copy, each paste mode, mirrored paste. Assert textures created, bytes uploaded, payload bytes written and pixel bytes retained for undo are all zero. A build that copies pixels per paste silently defeats the sharing these operations exist for.
  Seeded at planning, 2026-11-26, on the texture-lifetime and symmetry revision.

- **A texture nothing draws is neither decoded, uploaded, nor counted against resident texture memory** — `judgment`
  → `test`: load a puppet carrying an unreferenced texture of declared size; assert it round-trips byte-identically and appears in no upload count or residency figure. Otherwise a file carrying unused artwork inflates the player's memory budget with art nobody can see.
  Seeded at planning, 2026-11-26, on the texture-lifetime and symmetry revision.

### Physics timing, and counting a tree that has four kinds

- **Physics responds exactly one frame after its input — counted in frames, at any output rate up to the fixed step's own** — `judgment`
  → `test` with an injected clock and a step input: assert the first response is frame N+1, not N and not N+2. Include the first frame after a load, after a replacement, and after a missed deadline. Nothing may evaluate the pass twice in one frame to catch up. **Above the fixed step's rate** (240 frames a second) some frames take no simulation step, so the response arrives a frame late there; `physics.rs` records the gap, and the test runs below that rate.
  Seeded at planning, 2026-11-27, on the physics-and-track revision.
- **A chain of physics nodes lags by one frame whatever its depth** — `judgment`
  → `test`: assert a chain of many nodes and a chain of one respond on the same frame. Each node reads a previous frame that already carried its parent's displacement, so the delay must not accumulate — the obvious implementation mistake makes it accumulate and looks correct on a single pendulum.
  Seeded at planning, 2026-11-27, on the physics-and-track revision.
- **The generated workloads' per-kind node counts match the table's definition, with physics counted separately from `Nodes`** — `judgment`
  → `test` using a counter that shares no code with the generator: assert `Nodes` equals every kind but physics, and that tree entries in total equal `Nodes` plus `Physics nodes`. Catches a generator that reads the `Nodes` row alone and emits too small a tree.
  Seeded at planning, 2026-11-27, on the physics-and-track revision.
- **Every load limit admits the stress workload's totals, physics nodes included** — `judgment`
  → `test`: load the generated stress puppet against the committed limits and assert none is within its stated margin of refusing it. Limits derived from the `Nodes` row alone would be too tight by the physics count.
  Seeded at planning, 2026-11-27, on the physics-and-track revision.
- **Previous-frame transform storage is allocated at install, written once and read once per frame, and read in constant time per physics node** — `judgment`
  → `test`: assert heap allocations per frame are zero from the first presented frame, and that per-node read cost is independent of tree depth, using a deep-chain fixture. A store created lazily on frame one is first-use work and fails [I5](../invariants.md).
  Seeded at planning, 2026-11-27, on the physics-and-track revision.
- **Track evaluations per frame equal the playing tracks, independent of total tracks and of keyframes per track** — `judgment`
  → `test`: assert a puppet with many long non-playing animations yields the same counters as one with few short ones. The track-level form of the rule that animation lookup seeks rather than scans.
  Seeded at planning, 2026-11-27, on the physics-and-track revision.
### Per-frame deformer cost, and keeping derivation out of the frame loop

- **Deformer evaluation work per frame is `O(points beneath + own control points + joints)`, with each term counted separately** — `test`
  Fixtures of a fine cage over few points, a coarse cage over many, and a short chain against a long one with equal points beneath; assert each counter moves only with its own term, that joint transforms are computed once per chain per frame, and that at most two joints contribute per point.
  Seeded at planning, deformation model, 2026-11-29.
- **Point-passes are an install charge, bounded at load, and the per-frame deformer cost is `vertices_deformed`** — `judgment`
  **Rewritten 2026-12-06: this entry used to promise *a counter ceiling in the committed baseline* for point-passes per frame, and there is no such counter and no such quantity.** A point-pass — a point counted once per enclosing deformer — is charged at **install**, in `crates/rigel-format/src/install_work.rs`, and bounded there by the load limit on `Basis::Work`; the install-bound entry above covers it. What the frame loop spends is `vertices_deformed`, one per art point moved, which is a counted quantity with a ceiling in the baseline and an independence pair under `CNT-3`. The two are different quantities and the old entry read as if the baseline carried the install one. **Still owed:** the stress workload declaring its nesting depth, which nothing checks.
  Seeded at planning, deformation model, 2026-11-29. Corrected at the S6 review, 2026-12-06.
- **Influence derivation happens at install and on a rest-geometry edit, never in the frame loop and never on a pose or keypoint change** — `test`
  An influence-derivation counter asserted zero per frame from the first presented frame and across posing and offset editing; after a single rest-vertex drag it equals one, and it must hold under nesting.
  Seeded at planning, deformation model, 2026-11-29.
- **The generated reference and stress workloads contain deformers at declared counts, nesting depth, cage resolution and joint counts** — `test`
  Asserted by a counter sharing no code with the generator, as the existing per-kind node-count entry is.
  Seeded at planning, deformation model, 2026-11-29.
- **Install-time derivation is bounded by a function of stored counts, and the bound is checked at load** — `test`
  The worst case is a **sparse two-dimensional parameter**: the fill solve is cubic in `rows + columns`, and a parameter whose keypoints lie on a diagonal makes every coordinate on both axes distinct, so the grid is maximally sparse and the solve maximal. Repeated across the parameter count, an install takes minutes. Assert the counted work stays within the declared bound, and that a file one past it is **refused at load**. *Catches:* resource exhaustion on a file from a stranger, at a moment the streamer is waiting. **The check belongs at load and not at install**, because install cannot fail ([I4](../invariants.md)) and so has no refusal path once it starts. A complete grid skips the solve entirely, which is why no ordinary rig reaches this and no existing fixture does either.
  Caught at review, 2026-11-30, on the S4 evaluation-pass review.
