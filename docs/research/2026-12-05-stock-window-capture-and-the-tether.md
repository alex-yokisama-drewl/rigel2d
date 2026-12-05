# Does a stock OBS window capture carry our alpha on Linux, and can the render window be made comfortable to live with?

**Observed:** 2026-12-05 · **Feeds:** *Which platforms need an OBS plugin* in
[performing.md](../requirements/performing.md), and *The render surface is a window the toolkit
does not own* in [stack.md](../stack.md) ·
**Verdict:** OBS's stock window capture carries alpha from one of our own transparent windows on
Linux under X11. That contradicts a supporting reason behind the plugin decision without
touching its primary one, so **the plugin decision stands and its ordering changes**: Live can
emit transparent output on X11 before any plugin exists. Tethering that window to a control
window works mechanically and was **rejected on ergonomics** by the project owner.

The check was prompted from outside the repository. The owner had separately built a renderer
for Lens Studio face masks on Electron, whose transparent borderless window OBS captured with
alpha on the same Linux and Windows laptops the earlier spike used. Electron is not our stack, so
the question was whether the result transfers to a winit window with a wgpu surface.

## What was done

A throwaway demo, built on the window code the S0 instrument already had: an ordinary control
window, an undecorated transparent render window carrying premultiplied alpha on the pinned
`Bgra8Unorm` surface, and an opaque card behind the render window that capture is not pointed at.
The owner ran OBS against the render window in window-capture mode.

**This is an observation, not a measurement, and the distinction is the one
[2026-11-27-transparency-spike.md](2026-11-27-transparency-spike.md) was built on.** The frame
was judged by eye: the background arrived fully transparent and a deliberately half-transparent
rectangle arrived half-transparent. No pixel was scored against the instrument's `REFERENCE.md`.
**So nothing here says what this route does to colour**, which is the hazard the spike found and
the one the plugin decision rests on.

## What it contradicts

[performing.md](../requirements/performing.md), *Which platforms need an OBS plugin*, carries the
claim that no route shipping with OBS carries alpha on Linux — in the table's Linux row, and
again in the supporting reasons. On X11, against an ARGB top-level window of ours, OBS's own
window capture did.

The spike did not miss this by error. The Linux routes it measured were `obs-vkcapture` and the
desktop compositor; OBS's XComposite window capture, which carries a transparency option of its
own, was not among the routes it set out to measure.

**What does not change:** the decision's primary reason. Each host silently assumes a colour
encoding, the measured hosts assume different ones, and a plugin of our own declares what it is
being sent instead of leaving the host to guess. That argument is untouched — and this route's
colour behaviour is unmeasured, so it is a fresh instance of the same hazard rather than an
exception to it.

**What changes:** what has to exist before Live can emit transparent output on Linux. A stock
route that works today means the plugin is scheduling rather than a precondition, with the
per-platform conversion [runtime.md](../runtime.md) already requires carrying the difference.

## The tether, and why it was dropped

The second question: the borderless transparent window is awkward to live with — it swallows
clicks over a rectangle nobody can see, it does not minimise with anything, and the desktop
glares through it. Since Live already splits its control surface from its render surface
([stack.md](../stack.md)), can the control window own the render window well enough that none of
that bites?

Mechanically, yes. Verified by script on the machine below, except where noted:

| Mechanism | Behaviour |
|---|---|
| Follow the control window's position | The render window keeps a fixed offset as the control window moves |
| Follow its minimise | Both the render window and the card hide, and both return on restore |
| Clicks pass through the render window | Its X11 input region is empty, so the pointer reaches whatever is behind. `xwininfo -shape` cannot see this — it reports the bounding shape |
| An opaque card behind the render window | Gives the eyes something to rest on and a margin to drag the pair by, while staying outside what capture sees, so [I2](../invariants.md) is untouched. Judged by the owner, not by script |

**A child window is not the mechanism**, though winit offers one. On X11 and on Windows alike a
child is confined to its parent's client area, and OBS builds its window lists from top-level
windows, so the capture target would be the thing lost.

**What sank it was stacking.** The render window is either always on top, which puts an
immovable rectangle over everything the person does, or an ordinary window that disappears behind
the next one they open. Neither is comfortable, and the toggle between them is a third state to
explain. The owner rejected the approach on that, with the rest of the mechanism working.

Windows would differ if this is ever revisited: an owned window there is above its owner and
hidden when the owner minimises, both natively, so the following would not be ours to implement.
But **the owner's Windows observation does not transfer to our stack** — the spike established
that no wgpu backend there offers an alpha-capable swapchain, and Electron reaches desktop
transparency through DirectComposition, which wgpu does not expose.

## What is still unknown

- **Colour on this route.** Unmeasured, and it is the question the plugin decision turns on. The
  instrument that would settle it is in git at `spike/alpha-sender/` in commit `dafc348`, and its
  `obs-test.py` already drives OBS through its bundled websocket.
- **Wayland, in both halves.** Whether this capture route carries alpha there is unmeasured, and
  the tether is impossible regardless: a client cannot position its own top-level window, so
  winit's `set_outer_position` is a documented no-op. Ubuntu's default GNOME desktop is Wayland,
  which is what the intended audience runs.
- **Whether capture keeps updating while the render window is covered.** On X11 a compositor
  redirects the window offscreen, so it should; untested.
- **A second machine, and a second OBS.** Observed on Ubuntu 24.04, GNOME on X11, Mesa 25.2.8 on
  Intel Graphics (ARL) through the Vulkan backend.

## Reproducing it

The demo is scratchpad scaffolding and is not in the repository; it will not survive a cleanup.
What it added over the S0 instrument's window code was the tether, the click-through, the card,
and small X11 probes that read a window's input shape, move a window, and minimise or restore
one. Rebuilding it is an afternoon, and *The tether, and why it was dropped* above is the result
it produced, so there is no reason to rebuild it unless the stacking problem acquires an answer.
