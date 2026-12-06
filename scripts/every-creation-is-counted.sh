#!/usr/bin/env bash
# Gate 5: rigel-wgpu creates nothing except through the device that counts it.
#
# The code half of `CNT-2` and of `WARM-1` in
# docs/requirements/platform-acceptance.md, and the half no test can reach.
#
# WHY THIS EXISTS. `DeviceCounters::resource_creations` is what
# [I5](docs/invariants.md) is asserted on — *nothing is created from the first
# presented frame onward* — and a committed counter baseline rests on it.
# Until 2026-12-06 the backend kept that figure by hand: a literal added at
# each creation site, `+= 13`, `+= 3`, `+= 1`. A creation added later without
# its increment was invisible to the counter that exists to see it, and no
# test could say so, because a test exercises the calls somebody wrote and is
# silent about the one they will write next year.
#
# `CountingDevice` in crates/rigel-wgpu/src/device.rs is the answer and this
# script is only the proof that the answer holds. The wrapper owns the
# `wgpu::Device`, keeps it private, and offers the creation calls this backend
# makes; each counts as it creates, through one function. So an uncounted
# creation is not merely unobserved — there is nothing to write it on.
#
# WHAT IS SCANNED, and why each shape is here.
#
#   1. A raw creation call outside the declaration file. Every method of the
#      wrapper is named for what it makes — `texture`, `buffer`, `view` — and
#      never `create_…`, precisely so that `create_` means *a raw wgpu
#      creation* and nothing else. That makes this an absolute rule over a
#      token rather than a rule about who the receiver was, which a grep
#      cannot settle.
#   2. A raw creation call in the declaration file that is not counted. Every
#      counted one is `self.durable(..)` around one wgpu call on one line;
#      the two that are deliberately uncounted carry `not durable:` and say
#      why, on the call's own line or the one directly above it. Anything else
#      is a creation the wrapper itself forgot.
#   3. A `wgpu::Device` named outside the declaration file. Holding one, or
#      being handed one, is the route to a creation shape 1 cannot see — so
#      the device does not leave the file that counts for it. This is why
#      `WgpuBackend::device()` hands a host the wrapper.
#   4. A signature returning a `wgpu::Device`, anywhere. The accessor that
#      would reopen the hole from inside the declaration file itself.
#
# SCOPE, stated rather than implied.
#
#   * crates/rigel-wgpu/src only. It is the only crate that names wgpu
#     (docs/stack.md), which is what makes one crate the whole of the surface.
#     Tests and the viewer example are outside and may call wgpu directly;
#     neither reports a counter.
#   * `#[cfg(test)]` is **not** exempt, unlike the sibling gate's. A unit test
#     needing a durable object has the same route production code has, and
#     nothing here has ever needed another.
#   * It says nothing about whether a quantity *should* count. What is durable
#     is docs/runtime.md's and is settled there; this gate only refuses a
#     creation that passes nothing at all.
#
#   usage: scripts/every-creation-is-counted.sh [--self-test]
set -uo pipefail

SUBJECT='crates/rigel-wgpu/src'

# The file that holds the device and counts for it. Naming it is the whole of
# what this gate permits, which is why it is one path and not a pattern.
DECLARATION='device.rs'

# What the lines of one file say, as this gate reads them: comments and
# imports removed, the `counted!` declaration block skipped, and the
# `not durable:` marker remembered from the line above.
#
# Each finding is printed as file:line:shape:text. The shapes are the four the
# header enumerates.
findings() {
  awk -v declaration="$2" '
    function flag(shape) { print FILENAME ":" FNR ":" shape ":" $0 }
    {
      raw = $0
      marker = (raw ~ /not durable:/) || previous_marker
      previous_marker = (raw ~ /not durable:/)

      # The declaration block of the counting macro: names of wgpu calls, not
      # calls. It opens and closes at column one, so a hand-written function
      # cannot be inside it — and one written there would not compile, since
      # the macro would have no arm to match it.
      if (raw ~ /^counted![ \t]*\{/) { in_block = 1; opened = 1; next }
      if (in_block) { if (raw ~ /^\}/) { in_block = 0 } ; next }

      line = raw
      sub(/\/\/.*$/, "", line)
      stripped = line
      sub(/^[[:space:]]+/, "", stripped)
      if (stripped ~ /^\*/) next
      if (stripped ~ /^\/\*/) next
      if (stripped ~ /^(pub[[:space:]]+)?use[[:space:]]/) next

      creates = (line ~ /create_[A-Za-z_]*[ \t]*\(/)
      if (creates && !declaration) flag("uncounted-creation")
      if (creates && declaration && line !~ /self\.durable\(/ && !marker) \
        flag("uncounted-in-the-wrapper")
      if (line ~ /wgpu::Device/ && !declaration) flag("device-escapes")
      # The return position only: `of(device: wgpu::Device) -> CountingDevice`
      # is the constructor taking one in, which is the opposite of the hole.
      at = index(line, "->")
      if (at > 0 && substr(line, at + 2) ~ /wgpu::Device/) flag("device-returned")
    }
    END {
      # Not found at all, or left open — which would skip everything after it.
      if (declaration && (!opened || in_block)) \
        print FILENAME ":0:no-counted-block:the counted! declaration block was not found whole"
    }
  ' declaration="$2" "$1"
}

scan() {
  local root="$1" files found=0 file hit
  files="$(find "$root" -type d \( -name target -o -name .git \) -prune -o -name '*.rs' -print 2>/dev/null | sort)"

  if [ -z "$files" ]; then
    echo "every-creation-is-counted: FAILED — no Rust file found under $root"
    echo "  This gate greps source. Finding nothing means the layout moved and the gate is"
    echo "  no longer looking at anything, which is not the same as a pass."
    return 1
  fi

  # The wrapper must be where this gate thinks it is, or shape 1 is refusing
  # the one file that is allowed to create and shape 2 is checking nothing.
  if [ ! -f "$root/$DECLARATION" ]; then
    echo "every-creation-is-counted: FAILED — $root/$DECLARATION is not there"
    echo "  The counting device moved. Re-point DECLARATION, or the one file allowed to call"
    echo "  wgpu's creation methods is no longer the one being allowed."
    return 1
  fi

  while IFS= read -r file; do
    [ -n "$file" ] || continue
    local declaration=0
    [ "$file" = "$root/$DECLARATION" ] && declaration=1
    while IFS= read -r hit; do
      [ -n "$hit" ] || continue
      if [ "$found" -eq 0 ]; then
        echo "every-creation-is-counted: FAILED — a creation that the device does not count"
        echo
      fi
      found=1
      echo "  $hit"
    done < <(findings "$file" "$declaration")
  done < <(printf '%s\n' "$files")

  if [ "$found" -ne 0 ]; then
    echo
    echo "Each finding is file:line:shape:text, and the shapes mean:"
    echo "  uncounted-creation       a raw wgpu create_… call outside $DECLARATION. Call the"
    echo "                           CountingDevice method of that name instead; if there is"
    echo "                           none, add a line to the counted! block and it arrives"
    echo "                           counted."
    echo "  uncounted-in-the-wrapper a create_… call in $DECLARATION that is neither wrapped in"
    echo "                           self.durable(..) on its own line nor marked 'not durable:'"
    echo "                           with the reason. docs/runtime.md owns which is which — the"
    echo "                           test there is whether the object outlives the submission"
    echo "                           that used it."
    echo "  device-escapes           a wgpu::Device named outside $DECLARATION. A device that"
    echo "                           leaves the file counting for it is a creation nothing sees."
    echo "  device-returned          a signature handing a wgpu::Device out. Hand out the"
    echo "                           CountingDevice, as WgpuBackend::device() does."
    echo "  no-counted-block         the counted! declaration block is gone or unbalanced, so"
    echo "                           this gate was skipping an unknown part of the file."
    echo
    echo "I5 in docs/invariants.md rests on resource_creations, and the counter baseline rests"
    echo "on I5. A creation the counter cannot see is a ceiling asserting nothing. If a call"
    echo "genuinely must stay uncounted, that is a decision to take in docs/runtime.md's"
    echo "definition table — not an exemption to add quietly."
    return 1
  fi

  echo "every-creation-is-counted: clean — $(printf '%s\n' "$files" | wc -l) file(s) checked; every durable object comes from $DECLARATION's counted device"
  echo "every-creation-is-counted: scope is crates/rigel-wgpu/src; what ought to be durable is docs/runtime.md's and is not checked here"
  return 0
}

# A gate verified only on the day it was written will one day be green for the
# wrong reason. Every shape it scans is planted, and every allowed form, on
# every run.
self_test() {
  local tmp rc=0
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' RETURN

  # The declaration file as it really is, in miniature: a counted! block, the
  # one counting function, one hand-written counted method, and the two
  # marked exemptions.
  declaration() {
    cat > "$tmp/src/device.rs" <<'RS'
//! Doc comments may say create_texture( and wgpu::Device freely.
use core::sync::atomic::{AtomicU64, Ordering};

pub struct CountingDevice {
    device: wgpu::Device,
    creations: AtomicU64,
}

impl CountingDevice {
    fn of(device: wgpu::Device) -> CountingDevice {
        CountingDevice { device, creations: AtomicU64::new(0) }
    }
}

macro_rules! counted {
    ( $( $made:ident = $call:ident ( $descriptor:ty ) -> $object:ty ; )* ) => {
        impl CountingDevice {
            $(
                pub fn $made(&self, descriptor: $descriptor) -> $object {
                    self.durable(self.device.$call(descriptor))
                }
            )*
        }
    };
}

counted! {
    texture = create_texture(&wgpu::TextureDescriptor<'_>) -> wgpu::Texture;
    buffer = create_buffer(&wgpu::BufferDescriptor<'_>) -> wgpu::Buffer;
}

impl CountingDevice {
    fn durable<T>(&self, made: T) -> T {
        self.creations.fetch_add(1, Ordering::Relaxed);
        made
    }
    pub fn view(&self, texture: &wgpu::Texture) -> wgpu::TextureView {
        self.durable(texture.create_view(&Default::default()))
    }
    pub fn command_encoder(&self) -> wgpu::CommandEncoder {
        // not durable: finished and submitted within one submission.
        self.device.create_command_encoder(&Default::default())
    }
}
RS
  }

  plant() {
    rm -rf "$tmp/src"
    mkdir -p "$tmp/src"
    declaration
    printf '%s\n' "$1" > "$tmp/src/backend.rs"
  }

  # Shape 1, in each of the forms a creation is actually written in.
  local uncounted=(
    'fn f(&self) { let t = self.device.create_texture(&descriptor()); }'
    'fn f(&self) { let v = texture.create_view(&Default::default()); }'
    'let encoder = held.create_command_encoder(&Default::default());'
    'fn f() { let b = anything().create_buffer(&descriptor()); }'
  )
  # Shape 3 and shape 4: the device itself getting out.
  local escaping=(
    'struct Backend { device: wgpu::Device }'
    'fn record(device: &wgpu::Device) {}'
    'pub fn device(&self) -> (&wgpu::Device, &wgpu::Queue) { (&self.device, &self.queue) }'
  )
  local allowed=(
    'fn f(&self) { let t = self.device.texture(&descriptor()); }'
    'fn f(&self) { let v = self.device.view(&texture); }'
    'fn f(&self) { let e = self.device.command_encoder("frame"); }'
    '/// A host is handed the wrapper, never a wgpu::Device to create_texture( on.'
    '//! The counter used to be a tally: create_texture( then counters += 1.'
    'use crate::device::CountingDevice;'
    'pub fn device(&self) -> (&CountingDevice, &wgpu::Queue) { (&self.device, &self.queue) }'
    '#[cfg(test)]
mod tests {
    fn t(d: &CountingDevice) { let _ = d.texture(&descriptor()); }
}
fn after_the_test_module() {}'
  )

  local i=0 body
  for body in "${uncounted[@]}" "${escaping[@]}"; do
    i=$((i + 1))
    plant "$body"
    if scan "$tmp/src" >/dev/null 2>&1; then
      echo "self-test FAILED: forbidden case $i passed the gate — $body"
      rc=1
    fi
  done

  i=0
  for body in "${allowed[@]}"; do
    i=$((i + 1))
    plant "$body"
    if ! scan "$tmp/src" >/dev/null 2>&1; then
      echo "self-test FAILED: allowed case $i was refused — $body"
      rc=1
    fi
  done

  # Shape 2: a creation inside the wrapper itself that counts nothing. This is
  # the shape the whole design is about — the one method somebody writes by
  # hand and forgets the increment in.
  plant 'fn nothing() {}'
  cat >> "$tmp/src/device.rs" <<'RS'
impl CountingDevice {
    pub fn sampler(&self, descriptor: &wgpu::SamplerDescriptor<'_>) -> wgpu::Sampler {
        self.device.create_sampler(descriptor)
    }
}
RS
  if scan "$tmp/src" >/dev/null 2>&1; then
    echo "self-test FAILED: an uncounted creation inside the wrapper passed the gate"
    rc=1
  fi

  # Shape 2's other half: an exemption may be taken, but only out loud.
  plant 'fn nothing() {}'
  cat >> "$tmp/src/device.rs" <<'RS'
impl CountingDevice {
    pub fn view_of_acquired(&self, texture: &wgpu::Texture) -> wgpu::TextureView {
        // not durable: dropped with the submission that made it.
        texture.create_view(&Default::default())
    }
}
RS
  if ! scan "$tmp/src" >/dev/null 2>&1; then
    echo "self-test FAILED: a marked exemption inside the wrapper was refused"
    rc=1
  fi

  # Shape 4 inside the declaration file: the accessor that reopens the hole
  # from the one place shape 3 does not look.
  plant 'fn nothing() {}'
  cat >> "$tmp/src/device.rs" <<'RS'
impl CountingDevice {
    pub fn raw(&self) -> &wgpu::Device {
        &self.device
    }
}
RS
  if scan "$tmp/src" >/dev/null 2>&1; then
    echo "self-test FAILED: the wrapper handing out its own device passed the gate"
    rc=1
  fi

  # The counted! block going missing must fail rather than pass: the gate
  # skips that range, so a gate that cannot find it is skipping it blind.
  plant 'fn nothing() {}'
  printf 'pub struct CountingDevice { device: wgpu::Device }\n' > "$tmp/src/device.rs"
  if scan "$tmp/src" >/dev/null 2>&1; then
    echo "self-test FAILED: a declaration file with no counted! block passed the gate"
    rc=1
  fi

  # Nor may the block be left open, which would skip the rest of the file.
  plant 'fn nothing() {}'
  declaration
  printf 'counted! {\n    sampler = create_sampler(&D) -> S;\n' >> "$tmp/src/device.rs"
  if scan "$tmp/src" >/dev/null 2>&1; then
    echo "self-test FAILED: an unclosed counted! block passed the gate"
    rc=1
  fi

  # The declaration moving must fail rather than pass.
  plant 'fn nothing() {}'
  rm -f "$tmp/src/device.rs"
  if scan "$tmp/src" >/dev/null 2>&1; then
    echo "self-test FAILED: the counting device being absent passed the gate"
    rc=1
  fi

  # An empty tree must fail, not pass.
  rm -rf "$tmp/src"; mkdir -p "$tmp/src"
  if scan "$tmp/src" >/dev/null 2>&1; then
    echo "self-test FAILED: a tree with no Rust file passed the gate"
    rc=1
  fi

  [ "$rc" -eq 0 ] && echo "every-creation-is-counted: self-test passed — every uncounted shape is caught, and a counted call, a marked exemption and a mention are all permitted"
  return "$rc"
}

cd "${CLAUDE_PROJECT_DIR:-$PWD}" || exit 1
if [ "${1:-}" = "--self-test" ]; then
  self_test
else
  self_test >/dev/null || { echo "every-creation-is-counted: the gate's own self-test failed — run --self-test"; exit 1; }
  scan "$SUBJECT"
fi
