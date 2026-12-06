# Documentation index

Every document in the project is listed here. If it is not on this list, it does not exist —
see [documentation.md](documentation.md).

**Status: the workspace builds and the push gates run; `rigel-format` carries production code,
`rigel-runtime` evaluates a puppet through stage 5 — the pass installs, drives, binds, composes
and poses the tree, with physics and animation over time — and **a puppet is drawn**: the render
stage turns a posed tree into an explicit command stream that is counted with no device present,
and `rigel-wgpu` submits it to a real one. A throwaway viewer puts a puppet in a window, and the
first human gate has been answered against it.** Requirements cover every area listed
below, with the gaps that gate the next subsystem recorded in [wip/plan.md](wip/plan.md), and
technical design has settled the format, the evaluation pass, the deformation model, the scene,
the runtime's boundaries and the stack. A phase plan exists in `docs/wip/`. The S0 spike's
instrument has been discarded as the plan said it would be;
[research/2026-11-27-transparency-spike.md](research/2026-11-27-transparency-spike.md) says
where in git to recover it from.

**The deformation model was agreed on 2026-11-29 and moved the format's major to 2.** It reaches
[requirements/deformation.md](requirements/deformation.md), [format.md](format.md) and
[evaluation.md](evaluation.md), and it retired *mesh group* in favour of **cage**. S4b carried
the stored form into the code and **S4c built deformer evaluation**: a cage and a chain each
deform what is beneath them, influence is derived at install from rest geometry, and nesting
sums displacements taken from rest coordinates.

**The major is now 3**, for a second break: a track's `blend_duration` became
`blend_out_duration` when `blend_in_duration` joined it. [format.md](format.md) carries both
breaks with the fixture each one keeps. [wip/plan.md](wip/plan.md) says what is in flight.

What is settled is in [decisions.md](decisions.md), which is the list to read rather than one
restated here — it supersedes its own entries in place, so a summary elsewhere goes stale.
[invariants.md](invariants.md) carries what must never break, with its one-line half in
`CLAUDE.md`.

**A session picking this up starts at [wip/plan.md](wip/plan.md)**, which carries what is done,
what is next and what is blocked.

Then [wip/open-questions.md](wip/open-questions.md), which is the agenda of what is still
undecided and who it waits on. Transparent output was the largest item there and is no longer on
it: it was measured on 2026-11-27 and the output route is settled — see
[research/2026-11-27-transparency-spike.md](research/2026-11-27-transparency-spike.md).

## Start here

| Doc | Answers |
|---|---|
| [overview.md](overview.md) | What is this project, and what is it deliberately not? |
| [vocabulary.md](vocabulary.md) | What do the project's terms mean? Load-bearing — read before anything else |
| [invariants.md](invariants.md) | What must never be broken, and what a violation looks like |
| [documentation.md](documentation.md) | Where documents live, how they are tagged, how they stay true |

## Requirements

| Doc | Answers |
|---|---|
| [requirements/](requirements/) | What the system must do, per area. Declarative |
| [requirements/puppet.md](requirements/puppet.md) | What is a puppet, and what must its file guarantee? |
| [requirements/puppet-acceptance.md](requirements/puppet-acceptance.md) | How would we know the puppet requirements were met? Criteria, written before any implementation |
| [requirements/deformation.md](requirements/deformation.md) | What bends a puppet's art, and how does an author make it bend? |
| [requirements/deformation-acceptance.md](requirements/deformation-acceptance.md) | How would we know the deformation model was built as asked? Criteria, written before any implementation |
| [requirements/authoring.md](requirements/authoring.md) | What must the editor do, and what must it feel like? |
| [requirements/authoring-acceptance.md](requirements/authoring-acceptance.md) | How would we know the editor's copy, paste and mirror operations were right? Criteria for those operations only, written before any implementation |
| [requirements/performing.md](requirements/performing.md) | What must the player do, from tracking input to streaming output? |
| [requirements/platform.md](requirements/platform.md) | What must it run on, and to what frame budget? |
| [requirements/platform-acceptance.md](requirements/platform-acceptance.md) | How would we know the render stage and the counters carry the frame budget? Criteria, written before any implementation |

## Design

<!-- One line per design document, by the reader question it answers. -->

| Doc | Answers |
|---|---|
| [format.md](format.md) | What is in a puppet file, how is it encoded, and what must a reader do? |
| [evaluation.md](evaluation.md) | In what order is a puppet evaluated, and what composes with what? |
| [scene.md](scene.md) | What does Live store about a sitting, and what does it deliberately not? |
| [runtime.md](runtime.md) | What does the runtime own, where are its boundaries, and how is it measured? |

**Studio's and Live's own designs are deliberately not written.** This pass covered the format,
the runtime and the stack, in the build order [overview.md](overview.md) sets out. Live's output
route is now decided ([requirements/performing.md](requirements/performing.md)); what is not
written is Live's design around it.

## Working on it

| Doc | Answers |
|---|---|
| [stack.md](stack.md) | What is it built on, how do I run it locally, what runs on push? |
| [testing.md](testing.md) | How is each kind of thing tested? |
| [decisions.md](decisions.md) | Why is this odd-looking thing the way it is, and what was rejected? Short by design |
| [concerns/](concerns/) | The cross-cutting checklists, and how they grow |
| [research/](research/) | Dated findings, each against the decision it fed |
| [research/2026-11-26-linux-alpha-output.md](research/2026-11-26-linux-alpha-output.md) | How does the player get transparent frames into OBS on Linux? |
| [research/2026-11-27-transparency-spike.md](research/2026-11-27-transparency-spike.md) | Does transparent output actually work, and what does each route do to our frames? |
| [research/2026-11-26-stack.md](research/2026-11-26-stack.md) | What should it be built on — language, GPU abstraction, UI toolkit? |
| [research/2026-11-26-tracker-interchange.md](research/2026-11-26-tracker-interchange.md) | Do different trackers send interchangeable data, and what must a mapping store? |
| [research/2026-11-26-inochi-file-measurements.md](research/2026-11-26-inochi-file-measurements.md) | What is actually inside an inochi2d model file? |
| [research/2026-11-26-deformation-models.md](research/2026-11-26-deformation-models.md) | How do other 2D systems model deformation, and is a skeleton needed? |
| [research/2026-11-26-puppet-corpus.md](research/2026-11-26-puppet-corpus.md) | How large is a real 2D vtuber puppet, measured across a corpus? |
| [research/2026-11-27-physics-parameterisation.md](research/2026-11-27-physics-parameterisation.md) | What simulation constants should one physics node store? |
| [research/2026-11-28-animation-dimensions.md](research/2026-11-28-animation-dimensions.md) | How many tracks does an animation drive, and how many keyframes does a track hold? |
| [research/2026-12-05-stock-window-capture-and-the-tether.md](research/2026-12-05-stock-window-capture-and-the-tether.md) | Does a stock OBS window capture carry our alpha on Linux, and can the render window be made comfortable to live with? |
| [research/2026-12-06-cubism-model.md](research/2026-12-06-cubism-model.md) | What does a Live2D Cubism model contain, feature by feature, and what of it has no home in our format? |
| [research/2026-12-06-cubism-licensing.md](research/2026-12-06-cubism-licensing.md) | May a free, open-source tool that ships no Live2D code read `.moc3` and convert it? |

`docs/wip/` is **empty between phases**, which is the normal state rather than a missing file.
A `plan.md` exists only while a phase is in flight and a `<feature>.md` only on its own branch
([documentation.md](documentation.md)).

## Conventions

- **Documents are an overview, not a substitute for the code.** They carry the rules, the shape
  of a subsystem, and why it is that way; anything a reader would get faster from the source is
  left to the source, with a pointer.
- **Vocabulary is strict.** [vocabulary.md](vocabulary.md) governs code, comments, documents and
  conversation.
- **Status tags** — `[decided]` / `[proposed]` / `[open]`. `[proposed]` means *in force*, not
  pending. Legend in [documentation.md](documentation.md).
- **CLAUDE.md** at the repository root is the agent entrypoint: how to run things, the
  vocabulary summary, and the invariants in one-line form. Never a second index.
