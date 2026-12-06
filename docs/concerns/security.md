# Security

Authentication, authorisation, input, secrets, exposure. The dimension where the failure mode is
silent until it is catastrophic, which is why the entries lean toward `test` over inspection.

## Universal

### Authorisation

- **Every endpoint and action checks authorisation server-side** — `test`
  A hidden button is not an authorisation check.
- **Authorisation is checked on the object, not only the route** — `test`
  The classic defect: a user may reach `/orders/:id` and sees any order. Test with a valid
  session and another user's identifier.
- **Enumeration does not leak existence** — `test`
  "Not found" and "not yours" are the same response where the distinction is itself
  information.
- **Privilege cannot be escalated through a mass-assigned field** — `test`
  A role, an owner or a flag accepted from request input.

### Input

- **Every input is validated server-side** — `test`
  Client validation is a convenience.
- **Queries are parameterised** — `script`
  Grep for string-built queries.
- **Output is escaped for its context** — `test`
  HTML, attribute, URL, SQL, shell are different contexts.
- **Uploads are constrained by type, size and count, and stored outside the served root** — `test`
- **Redirect targets are validated against an allow-list** — `test`

### Identity and session

- **Credentials are hashed with a current algorithm** — `script`
- **Sessions are invalidated on logout and on password change** — `test`
- **State-changing requests carry a CSRF defence** — `test`
- **Authentication and anything brute-forceable is rate-limited** — `test`
  Including anything with a guessable short code.

### Secrets and exposure

- **No secret is in the repository** — `script`
  Scanned in CI, not reviewed by eye.
- **No secret reaches a log, an error page, an analytics event, or the client bundle** — `script`
- **Errors shown to users carry no internal detail** — `test`
  Stack traces, query text, paths, versions.
- **Dependencies are scanned, and findings are triaged rather than accumulated** — `script`

### Data in transit and at rest

- **Transport is encrypted everywhere, including between internal services** — `judgment`
- **What is encrypted at rest, and what is not, is a recorded decision** — `judgment`

## This project

<!--
Generated at planning, approved by the user, grown by harvest. See README.md.
Record the threat model, the roles, and anything exempt here on the first planning sweep.
-->

### Untrusted input

- **Every parser of untrusted input survives hostile input** — `judgment`
  → `test` once parsers exist: a time-boxed fuzz run in CI over the puppet, scene, PSD, image and port-message parsers. No crash, no hang, bounded memory.
  Seeded at planning, 2026-11-26.
- **A committed set of hostile fixtures is rejected cleanly** — `judgment`
  → `test`. Truncated, cyclic, duplicate identifiers, out-of-range index, NaN, oversized dimensions, decompression bomb, traversal-style entry names, unknown sections.
  Seeded at planning, 2026-11-26.
- **Load limits are defined in one place, and every declared limit either has a fixture just over it or a stated debt** — `test`
  `crates/rigel-format/tests/limits_completeness.rs`, the walk described under *Every stored collection and string has a declared limit* below. A limit with no fixture fails the check unless it carries a row in that walk's `OWED` table saying what stands in the way, which is a debt the table makes countable rather than an exemption.
  Seeded at planning, 2026-11-26. Implemented S3 task 1, 2026-11-28.
- **The allocation gate fails when any one `within(..)` is deleted** — `judgment`
  → `script` once `scripts/allocation-bounded.sh --self-test` plants a deletion in every source shape the gate scans rather than in the two it carries. The self-test proves the gate catches a sizing expression with no limit check in the shapes it knows about; the two holes S3 found were shapes it did not — a reservation `rustfmt` had wrapped, and a name checked in one match arm counting as checked in its sibling — each confirmed by running the previous script against a planted tree and watching it report `clean`. A gate nobody has seen fail is indistinguishable from one that is not running — which is how a `close`-named awk function made the whole scanner a syntax error and every planted violation pass.
  Harvested at the S3 review, 2026-11-29.
- **A failed load leaves the displayed puppet unchanged** — `judgment`
  → `test`: load a hostile fixture while a good puppet renders, and assert the frame the runtime emits is unchanged, command for command. **Not the rendered buffer** — [testing.md](../testing.md) asserts on structure and never on pixels, and no test requires a GPU. Asserts [I4](../invariants.md).
  Seeded at planning, 2026-11-26.
- **Peak memory during a load stays under the whole-load budget, for the largest legal payload** — `test`
  A fixture whose entry is just under the payload byte limit and dense with tiny array elements, loaded under the counting allocator. The JSON reader holds every number as a separately allocated string, which is what makes the amplification large. *Would have caught:* a tiny archive reaching nearly twice the whole-load budget resident, because the limit counted decompressed bytes and never saw the parse tree.
  Harvested at the S2 review, 2026-11-28.
- **Every allocation sized from a file-derived length is preceded by a limit check on that length** — `script`
  A grep over the decoding module for capacity reservation and collection over a length taken from the file, failing where no limit check precedes it. *Would have caught:* a parameter's axes and a physics node's output sources and output scales being unbounded, which the load-limit rule says cannot happen.
  **`scripts/allocation-bounded.sh`, run as gate 5.** It reads `decode.rs` and `archive.rs` and requires every name in a sizing expression — `with_capacity`, `reserve`, `reserve_exact`, `vec![x; n]`, `collect` — to have appeared in a `within(LimitKind::_, ..)` call **earlier in the same function**; a constant sizes nothing from the file and passes. Same function, not same file, because a bound one frame up is one nobody rechecks when the callee grows a second caller; where that is the design it is an allowlist entry carrying the reason. Scope: the sizing expression, not what a loop then pushes. **On its first run it found a live one** — a `Vec::with_capacity` over the extension namespaces under one object's `x` marker, a stored collection with no `LimitKind` at all, which is the `LIM-8` failure this pair exists to catch. Closed with `LimitKind::ExtensionNamespaceCount`; its just-over fixture is owed in the completeness walk's `OWED` table.
  Harvested at the S2 review, 2026-11-28. Implemented S3 task 1, 2026-11-28.
- **Every collection the decoder reads has a declared limit, checked mechanically** — `judgment`
  **Neither mechanical half reaches this entry as stated, and the gap is the point.**
  `scripts/allocation-bounded.sh` catches a collection the decoder *reserves capacity for* with
  no limit checked on its length — which is how the extension-namespace defect was found — and
  `crates/rigel-format/tests/limits_completeness.rs` catches a `LimitKind` with neither a fixture
  nor an owed row. Between them they do not enumerate the decoder's collections: one that is
  grown by `push` rather than reserved for, and has no kind, is invisible to both. Closing that
  needs a committed containment table of what the decoder reads, which is judgement about which
  collections matter and is why this is not tagged `test`.
  Harvested at the S2b review, 2026-11-28. Retagged at the S3 review, 2026-11-29, when the entry
  was found claiming a test that does not exist.
- **Evaluation never indexes one stored array by a count taken from another without a rule making them agree** — `test`
  → **`one-coordinate-per-axis` in `crates/rigel-format/src/validate.rs`**, asserted by `VAL-30`. A keypoint's `position`, a keyframe's `value` and a Bézier control point's `value` each carry exactly one coordinate per axis of their parameter, and both directions are refused at load. The control-point check is **ungated** — it runs whatever mode the keyframe declares — for the reason the entry below this one gives, and because gating it would let a rigger turn a valid file into one whose Bézier solve indexes past an array by changing a segment's mode and nothing else. *Caught, before the rule existed:* the validator zipped the two, so a surplus coordinate was range-checked against nothing and an empty one against nothing at all.
  Harvested at the S2b review, 2026-11-28. The arity question it waited on was settled by the owner and the rule written in S4 task 1, 2026-11-29.
- **Every stored number the format defines is covered by the finiteness walk, wherever it sits** — `test`
  *Catches:* a numeric field reachable only through a conditional branch that the walk never visits. A Bézier control point's value was exactly this: checked only inside a mode-gated branch, so a keyframe with no mode, or the last in its track, carried a non-finite value through validation to the writer, which in a release build substituted `0.0` — altering a stranger's file on save.
  Harvested at the S2b review, 2026-11-28.
- **A member the format defines only under a condition is rejected when the condition does not hold** — `test`
  The same escape from the other side: a conditional member is where ordering, range and finiteness checks quietly do not run.
  Harvested at the S2b review, 2026-11-28.
- **An archive entry is tolerated only as a defined name or as an empty directory marker for a defined directory, and each tolerated form has a fixture on both sides of the boundary** — `test`
  The tolerance exists for third-party tooling and will attract pressure to widen. *Would have caught:* the first fix for the directory-marker defect, which keyed on the marker's compressed size and so accepted one archiver's marker while refusing another's.
  Harvested at the S2 review, 2026-11-28.
- **A save temporary is created exclusively, never with a call that truncates or follows a symlink** — `script`
  A grep over the save path. *Would have caught:* the temporary being created with a truncating, symlink-following open on a predictable name in a directory the user chose.
  Harvested at the S2 review, 2026-11-28.
- **The JSON nesting depth limit has a fixture one past it** — `test`
  The depth ceiling is deliberately not part of the limits table, so the table's completeness checks never reach it. *Would have caught:* a ceiling that is silently raised or removed with every completeness check still green.
  Harvested at the S2 review, 2026-11-28.
- **A mask entry naming the reserved identifier is in the accepted corpus the submission sweep runs over** — `judgment`, **the fixture owed**
  → `test`. **No such fixture exists, so nothing guards a crash this case has already caused.** The validator accepts a mask entry naming identifier zero — the file loads and saves — and `PreparedPuppet::plan_masks` drops the unresolvable entry, leaving the node unmasked. Taking `masked` from the **stored** list instead declared a masked configuration with no mask entry behind it, so the backend bound a pipeline expecting a restriction's bind group, never set one, and wgpu refused the submission. *Catches:* a file traded between strangers taking the player down mid-frame, which is what [I2](../invariants.md) binds every failure path against. The reasoning and the fix are in `state_for`'s doc comment in `crates/rigel-runtime/src/render/mod.rs`; what is missing is the case in the corpus, so `every_rendering_fixture_submits` in `crates/rigel-wgpu/tests/frames.rs` sweeps a set in which it does not occur and a regression would pass. Closed by a `rigged:<change>` variant carrying such a mask and an `Expect::Accepted` row.
  Harvested at the S5 review, 2026-12-06. Deferred by the owner the same day: a working tool before hardening one.

### The input port

- **The port binds to loopback, and loading a scene never changes that** — `judgment`
  → `test`. Off-machine listening is deferred, not rejected; when it arrives it is an explicit in-app opt-in and still never enabled from a file.
  Seeded at planning, 2026-11-26.
- **A source can set channel values and start animations, and nothing else** — `judgment`
  → `test`: malformed, oversized and many-channel messages leave scene state, loaded puppets and output configuration unchanged, within the memory cap.
  Seeded at planning, 2026-11-26.
- **Channel values are finite and clamped before binding** — `judgment`
  → `test`.
  Seeded at planning, 2026-11-26.

### What the applications may not do

- **Nothing supplied by a puppet, scene or source is ever executed** — `judgment`
  Review and a lint over the parsing paths; no field is evaluated as a script, a command or a format string, and no path or URL inside a file is resolved outside its container. **A plugin is not covered by this** — a plugin never arrives inside a file ([I6](../invariants.md)), which is what keeps the rule true for our code. Asserts [I1](../invariants.md).
  Seeded at planning, 2026-11-26.
- **Live requests no screen-capture or window-capture capability** — `judgment`
  → `script` scanning platform manifests and entitlements, failing on any. **Revisit before plugins ship**: the scan covers our own manifests, and a plugin is not our code.
  Seeded at planning, 2026-11-26.
- **No outbound network connection is opened** — `judgment`
  → `script`: `scripts/no-outbound.sh`, run as gate 5. Same caveat as above: the assertion covers our code, so its scope needs restating before plugins ship. **It also reads first-party source and cannot see the dependency graph.** A crate that pulls in an HTTP client transitively is invisible to it, and that is the likeliest way this decision actually breaks. A pass means "we did not write one", never "none can happen". See `docs/decisions.md`. **The other half now exists** — `scripts/locked-graph.sh`, below — so the pair covers both "we did not write one" and "nothing we build on brought one".
  Covered, S2 task 2, 2026-11-27.
  Seeded at planning, 2026-11-26.
- **A trigger is data selecting from a set, and no field of it is evaluated** — `test`
  Fixtures carrying an expression-like string, and an unmarked extra field on a trigger where a condition or a target would go. *Catches:* a trigger growing a condition, a delay expression or a runtime-looked-up hook, each of which turns a puppet into a program and breaks [I1](../invariants.md). This is the entry that keeps the line where the sweep found it.
  Seeded at the animation planning sweep, 2026-11-28.
- **A scene event carries no payload** — `test`
  *Catches:* a puppet file learning which trackers, ports or addresses a person has. Cheap now, a breaking change once files exist.
  Seeded at the animation planning sweep, 2026-11-28.
- **Executing a trigger cannot raise an event, and a flapping source cannot start work without bound** — `test`
  *Catches:* a restart storm from a hostile or glitchy source on loopback, and trigger-to-trigger chaining, which is where the state machine we ruled out would arrive by the back door.
  Seeded at the animation planning sweep, 2026-11-28.

### Supply chain

- **Dependencies are locked with hashes, CI actions pinned to commit hashes, scan clean or triaged** — `judgment`
  → `script`. Now mostly covered: `--locked` on every cargo invocation in CI, `Cargo.lock` committed, `scripts/actions-pinned.sh` checking that the pinning stays, and `scripts/locked-graph.sh` requiring a checksum on every registry dependency — no longer vacuous, since S2 added the first ones. **Still not covered: a vulnerability scan, and a place to record a triage decision.**
  Seeded at planning, 2026-11-26.
- **Every `uses:` in `.github/workflows/` is pinned to a 40-hex commit SHA** — `script`
  → `script`: `scripts/actions-pinned.sh`, run as gate 5. Fails on any ref that is not a 40-hex commit hash, and on a tree with no workflow file, so the check cannot pass by having stopped looking. A local `./` action is this repository's own code and is exempt. Scope: the refs named here, never what a pinned action does or what it calls in turn.
  Covered, S2 task 2, 2026-11-27.
  Seeded at the S1 review, 2026-11-27.
- **The locked dependency graph contains no network-client crate, and no git or alternative-registry source** — `script`
  → `script`: `scripts/locked-graph.sh`, run as gate 5. Reads `Cargo.lock` and refuses a named network client, a TLS stack, a `git+` source, an alternative registry, and a registry dependency carrying no checksum. A TLS stack is refused although it is not itself a client: a project that opens no outbound connection has no use for one, so its arrival is the signal. A deny-list, like `no-outbound.sh`, so it catches the named forms and no others. Chosen over `cargo deny` to add no dependency to the gate itself.
  Covered, S2 task 2, 2026-11-27.
  Seeded at the S1 review, 2026-11-27.
- **Signing keys and release tokens are unreachable from pull-request jobs** — `judgment`
  → `script` once releases exist.
  Seeded at planning, 2026-11-26.

### Texture lifetime, copy, paste and symmetry

- **Load limits bind every entry in a file, referenced or not and parsed or only carried** — `judgment`
  → `test`: an oversized texture that no part references, and a structural entry whose declared size and actual size disagree, each refused on Studio's path and on the player's. Data nothing renders is where a limit evasion would be put, because it has no visible effect until it has been allocated. Revised 2026-11-27: there is no longer a carry-without-parsing path, since the player loads the whole structure.
  Seeded at planning, 2026-11-26, on the texture-lifetime and symmetry revision.

- **Data moved between puppets is renumbered, and no reference crosses by numeric coincidence** — `judgment`
  → `test`: two fixtures whose identifier spaces overlap; copy a part whose mask names a part that was not copied. Assert the reference is dropped or the paste refused, never resolved against whatever holds that number in the destination. Identifiers are unique within a puppet and nothing more, so overlap is the normal case.
  Seeded at planning, 2026-11-26, on the texture-lifetime and symmetry revision.

- **Finiteness is judged at the precision the runtime evaluates in, and after an operation rather than only at parse** — `judgment`
  → `test`: a literal finite as a 64-bit value and infinite once narrowed; and a mirror whose reflection of a finite coordinate about a distant axis overflows. The first makes two tools disagree about whether one file is valid; the second produces an unloadable puppet from a legal one.
  Seeded at planning, 2026-11-26, on the texture-lifetime and symmetry revision.

### Physics, tracks and the limits they need

- **Physics cannot produce a non-finite or out-of-range value from a finite file** — `judgment`
  → `test`: fixtures with zero or negative simulation constants, extreme stiffness, a high-gain loop from output back to anchor, and a stalled frame interval. Run many frames and assert every parameter and transform stays finite and within the driven parameter's range. A non-finite state must reset to rest and never reach geometry, which is the cliff [I2](../invariants.md) guards.
  Seeded at planning, 2026-11-27, on the physics-and-track revision.
- **Physics simulation constants are range-validated at load, before anything is allocated for them** — `judgment`
  → `test`, one rejected fixture per constant that admits a degenerate value. A finite file does not imply a finite simulation, and nothing downstream re-checks.
  Seeded at planning, 2026-11-27, on the physics-and-track revision.
- **A track's keyframe times are finite and strictly ordered, its values finite and within its parameter's range, and its blend durations finite and within their bounds at both ends** — `judgment`
  → `test`, one rejected fixture per defect. Ordering is load-bearing rather than cosmetic: animation lookup seeks rather than scans, so unordered times give wrong results silently instead of failing.
  Seeded at planning, 2026-11-27, on the physics-and-track revision.
- **Every stored collection and string has a declared limit, and the limit set and the schema agree** — `test`
  → **`crates/rigel-format/tests/limits_completeness.rs`, run with the suite at gate 2**, and `scripts/allocation-bounded.sh` at gate 5 for the source-text half. The walk holds two committed tables, `JUST_OVER` and `OWED`, and requires every `LimitKind` to be in exactly one: a kind added with neither fails on arrival, and a landed fixture that leaves its debt row behind fails the same test. Each fixture in `JUST_OVER` must then be **refused by the limit it was built for**, which is what tells a just-over fixture apart from one tripping a neighbouring limit first. The allocation gate reaches the other half — a collection the decoder reserves for with no kind at all cannot name one, so it fails there.
  A `test` rather than the `script` first supposed: the subject is the limit table as data and a rejection read back from a load, and a shell script would have to re-parse the enum out of Rust and shell out to the validator. **`OWED` is where `LIM-1`'s second half actually stands**, and `docs/requirements/puppet-acceptance.md` under section J says why most kinds are in it.
  Seeded at planning, 2026-11-27, on the physics-and-track revision. Implemented S3 task 1, 2026-11-28.
- **An aggregate limit exists wherever per-item limits multiply** — `script`
  Extend the limits completeness walk above to require it. *Catches:* animation × track × keyframe limits permitting hundreds of millions of keyframes, bounded only by the parse-tree cap.
  **Half implemented.** The completeness walk asserts that the one declared aggregate, `TotalKeyframeCount`, sits below the product of the per-item limits it bounds — so an aggregate raised until it is decorative fails, with every per-item check still green. **The other half is not mechanical and may never be:** *wherever per-item limits multiply* needs someone to decide which products matter, and a table of chains written by hand is the judgement again wearing a walk's clothes. Tagged `script` for the half that is one; the rest is `judgment` until somebody shows otherwise.
  Seeded at the animation planning sweep, 2026-11-28. Half implemented S3 task 1, 2026-11-28.
- **Animation evaluation is finite for every finite file** — `test`
  Property test over keyframe times, Bézier control points, durations, a stalled frame interval and the representable extremes. Extends the physics finiteness entry above to animation. *Catches:* `f32::clamp` propagating NaN to geometry, `inf − inf` in a sum of in-range contributions whose range reaches the float limit, a zero derivative in a Newton step, and a zero-duration loop that never exits.
  Seeded at the animation planning sweep, 2026-11-28.
- **The archive's directory is bounded and sanity-checked before any entry is read** — `judgment`
  → `test`: fixtures with an over-long entry name, duplicate entry names, overlapping local-header data, and an entry name the format does not define. Each is refused before anything is decompressed, with peak memory below the payload limit.
  Seeded at planning, 2026-11-27, on the physics-and-track revision.
- **A saved file contains no path, username or machine name from the writing machine** — `judgment`
  → `script`: save a fixture with the harness's home directory and user name set to unique strings, then scan every entry's decompressed bytes and fail on any occurrence. The rule is already stated for import provenance and for zip metadata; nothing checks it.
  Seeded at planning, 2026-11-27, on the physics-and-track revision.
### Bounded install work, degenerate rest geometry, and the limits deformers need

- **Derived-at-install work is bounded by a function of stored counts, checked before any derivation runs** — `test`
  Worst-case legal fixture: deformers nested to the declared cap with every vertex beneath all of them; assert the operation counter stays within the declared bound, and that a fixture one past is refused by the install-work limit rather than by a neighbouring limit.
  Seeded at planning, deformation model, 2026-11-29.
- **A deformer with degenerate rest geometry is refused at load, or is inert, and never reaches a divisor** — `test`
  One rejected fixture each for a zero or non-finite cage extent, a cage below two rows or columns, **a link below the floor** — adjacent joints close enough that the link length is not a *normal* positive number in the evaluation precision, which is what keeps its reciprocal finite; written as a floor and not as coincidence, because `1e-300` is not coincident and still overflows — a chain below two joints, and a deformer node whose own transform is not invertible.
  Seeded at planning, deformation model, 2026-11-29.
- **Deformer evaluation is finite for every finite file** — `test`
  Property test over extreme finite angles, composed length-scale products, extrapolation distance beyond a cell, and nested deformers; assert every point, origin and composed scale is finite and that each stated fallback fires.
  Seeded at planning, deformation model, 2026-11-29.
- **A product of two file-derived counts in a sizing expression has its own limit check** — `script`
  Extend `scripts/allocation-bounded.sh` to flag a multiplication of two file-derived names in a sizing expression unless the product itself appears in a limit check, with a self-test planting the shape.
  Seeded at planning, deformation model, 2026-11-29.
- **Every module that sizes an allocation from stored counts is inside the allocation gate's scope** — `script`
  `scripts/allocation-bounded.sh` declares its scope in its own SCOPE comment, and that scope is the decoder and the archive reader. The runtime sizes allocations from products of file-derived counts at install and is outside it, so the entry above has no subject where the products actually are. Assert the scope covers every crate that sizes from stored counts, and keep the planted-violation self-test. *Catches:* a gate that passes because it is not looking.
  Caught at review, 2026-11-30, on the S4 evaluation-pass review.
- **A range validated at the stored precision is still valid after narrowing to the evaluation precision** — `test`
  Driven over the validator's declared ranges: for each strictly positive constant, a value that is positive as `f64` and zero as `f32` must be refused, or shown harmless with the reason stated. *Catches:* a physics length or frequency validated above zero and then narrowing to exactly zero, which is `VAL-18`'s reasoning applied in the opposite direction — the same trap, on the other side of the conversion.
  Caught at review, 2026-11-30, on the S4 evaluation-pass review.
- **Finiteness at an input boundary is judged at the precision the pass evaluates in** — `test`
  Assert that driving a parameter with a value that is finite as `f64` and infinite as `f32` is refused, rather than clamped onto a range edge. *Catches:* the edge standing in for a value somebody might have meant, where `CLAMP-3` requires rest at the neutral keypoint.
  Caught at review, 2026-11-30, on the S4 evaluation-pass review.
- **Every store written one frame and read the next is finite after the write** — `test`
  Overflow a binding on a **root** physics node and assert the anchor store is finite at the end of that frame. *Catches:* a non-finite value surviving into the next frame because the guard sits on the read rather than the write — safe today only because a second guard happens to catch it, and bounded only by a clamp that was protecting something else.
  Caught at review, 2026-11-30, on the S4 evaluation-pass review.
- **No consumer outside the evaluation pass reads a pose value from before its guard** — `script`
  A node's composed transform and its deformation offsets are **not** guarded; the substitutions happen where the fallback is knowable, in the tree and geometry stages, so only the accumulated transform and the evaluated vertices are safe to place geometry with. Assert that the render stage and Studio's gizmos read those two. *Catches:* a consumer walking around [I2](../invariants.md), which binds every failure path. **The render stage is now bound by its type** rather than by a doc comment: `RenderStage::record` takes a `PosedTree`, which offers the accumulated transform and the evaluated vertices and no other, so the wrong read is unconstructible there — which is what [testing.md](../testing.md) ranks above a test or a script. It binds that caller only: `Pose`'s unguarded accessors are still public, so Studio's gizmos are not covered and neither is a later consumer. `DRAW-8` claims a script asserting this and no such script exists; making those accessors unreachable would close the entry outright and is cheaper than writing one.
  Caught at review, 2026-11-30, on the S4 evaluation-pass review.
- **A conditional member is rejected when its condition does not hold** — `test`
  Driven from the schema. Two cases exist today: a Bézier control point's `time` on a keyframe that declares no Bézier segment, which the finiteness walk does not visit; and a physics node's per-axis output lists on a node whose output names nothing, whose arity nothing checks. *Catches:* a stored number that no rule reaches because the member it lives on is only sometimes meaningful — the same shape as the control-point arity defect `VAL-30` exists for.
  Caught at review, 2026-11-30, on the S4 evaluation-pass review.
- **A deformer binding's stored value count equals what its target implies, in both directions, and a stale binding is skipped before any index is taken** — `test`
  Fixtures with too many values, too few, and a stale binding whose count disagrees with a resized cage or a shortened chain.
  Seeded at planning, deformation model, 2026-11-29.
- **Every divisor reachable from a stored value is guarded by a floor at the evaluation precision, never by sign or by equality** — `test`
  Driven from a committed table of divisors — a cage's cell size, a link's length, a joint's length scale, any normalisation — each with a `1e-300` fixture and a just-above-the-floor fixture that loads. *Catches:* the evasion the link floor was written for, left standing wherever a check reads `<= 0.0` instead. A cage extent of `1e-300` is finite and positive in `f64`, narrows to zero in `f32`, and the cell size is what install divides by.
  Caught at review, 2026-11-30, on the S4b review.
- **The install-work charge is a true upper bound, proved by counting the work install does** — `test`
  Per charged term, drive the real derivation over the worst-case fixture and assert the operations performed do not exceed the charge. *Catches:* a charge whose definition of *one operation* differs from what install actually does — the binding term is charged once per binding where the fit is per **component**, and a chain's point-pass is charged as one operation however many joints the projection walks. Neither is exploitable until install exists, which is what makes it cheap to fix now and expensive to find later.
  Caught at review, 2026-11-30, on the S4b review.
- **A save is refused when the load would refuse its result** — `test`
  Apply every declared `LimitKind` at save, or round-trip through the reader inside save. *Catches:* an author building, in Studio, a puppet that saves and then will not load — a sparse diagonal parameter or deep nesting — and any limit later added to the reader alone.
  Caught at review, 2026-11-30, on the S4b review.
- **A load-time walk over the tree is linear in entries, and the worst-case shape has a time-bounded test** — `test`
  A deep spine with maximal leaves. *Catches:* a walk that does a linear search over all nodes at each step up a parent chain, which is quadratic and is paid at **load**, where the install-work limit cannot see it.
  Caught at review, 2026-11-30, on the S4b review.
- **The licensed carry path has a counting-allocator fixture** — `test`
  A file at a later minor carrying many small unmarked members and opaque entries, asserted under `TotalLoadMemory`. *Catches:* amplification on the path that preserves what this build does not understand, which the existing peak-memory entry reaches only for the unlicensed path and which the allocation gate cannot see because the growth is by `push` rather than by a reservation.
  Caught at review, 2026-11-30, on the S4b review.
- **Issuing an identifier cannot panic on a file-derived high-water mark** — `test`
  Load a puppet declaring the mark at its maximum, issue an identifier, require a clean refusal. *Catches:* a hostile file crashing Studio on the first identifier it issues. The reasoning in place reads *a puppet has not issued 2^64 identifiers*, which is true of what this build issued and irrelevant to what a file declares.
  Caught at review, 2026-11-30, on the S4b review.
- **The allocation gate's scope is asserted rather than declared** — `script`
  The script fails when a file matching a sizing pattern is absent from its scanned set. *Catches:* the gate passing because it is not looking — its scope is the decoder and the archive reader, and every other crate that sizes from stored counts is outside it.
  Caught at review, 2026-11-30, on the S4b review.
- **Every operation an author performs yields a state the save-time validator accepts** — `test`
  Property test over extremes of brush, relax, mirror and resolution change, then run the validator; a rigger must not be able to build an unsaveable puppet out of legal steps.
  Seeded at planning, deformation model, 2026-11-29.
