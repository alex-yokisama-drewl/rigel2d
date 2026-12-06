#!/usr/bin/env bash
# Gate 5: rigel-runtime holds no Backend, so nothing in it can call one.
#
# The code half of WARM-4 and WARM-5 in
# docs/requirements/platform-acceptance.md, and the half the behavioural tests
# cannot reach.
#
# WHY THIS EXISTS. Both criteria are orderings: preparing a second puppet never
# runs on the frame thread of one already displayed, and a replace prepares the
# new puppet before anything of the old one is released. Those orderings are
# issued by the host application, so an acceptance test has to sequence the
# calls itself and then assert over its own sequencing — it can show that the
# surface permits and preserves the required order, never that a build could
# not violate it.
#
# This is the other half, and it is stronger than a review note. The runtime
# names `Backend` in exactly two sanctioned places: the trait's own declaration,
# and a re-export. It holds no field, no parameter, no `dyn Backend` and no
# generic bound anywhere a non-test path can reach. So a call to
# `Backend::prepare` from the frame loop is not merely unobserved — it is
# unconstructible, and that is a grep rather than a reviewer's attention.
#
# SCOPE, stated rather than implied.
#
#   * It covers crates/rigel-runtime/src only. Studio and Live hold a backend
#     and sequence it deliberately, and must: somebody has to call prepare,
#     submit and present. What a grep cannot settle is which thread an
#     application calls them on, which is why this gate is about the runtime
#     being unable to call them at all rather than about threading.
#   * A doc comment naming `Backend` is allowed, and so is a `use` or
#     `pub use`. Both are mentions; neither holds one.
#   * A module declared `#[cfg(test)]`, and an inline `#[cfg(test)]` block, are
#     exempt. render/shapes.rs is where the crate's own structural assertions
#     about this surface live, and it implements the trait on purpose.
#
#   usage: scripts/no-backend-in-the-runtime.sh [--self-test]
set -uo pipefail

TRAIT='Backend'
SUBJECT='crates/rigel-runtime/src'

# The file that declares the trait. Naming it is the whole of what this gate
# permits in production code, which is why it is one path and not a pattern.
DECLARATION='render/backend.rs'

# Whether a file is a module its parent declared `#[cfg(test)]`.
#
# The parent is the file that carries `mod <stem>;` — a sibling mod.rs, a
# lib.rs beside it, or <dir>.rs for the 2018 layout. A declaration preceded by
# the attribute means the whole file is test-only.
is_test_only() {
  local file="$1" root="$2" dir stem parent line previous
  dir="$(dirname "$file")"
  stem="$(basename "$file" .rs)"
  for parent in "$dir/mod.rs" "$dir/lib.rs" "$root/lib.rs" "$dir.rs"; do
    [ -f "$parent" ] || continue
    [ "$parent" = "$file" ] && continue
    line="$(grep -nE "^[[:space:]]*(pub[[:space:]]+)?mod[[:space:]]+${stem}[[:space:]]*;" "$parent" 2>/dev/null | head -1 | cut -d: -f1)"
    [ -n "$line" ] || continue
    [ "$line" -gt 1 ] || continue
    previous="$(sed -n "$((line - 1))p" "$parent")"
    case "$previous" in
      *'cfg(test)'*) return 0 ;;
    esac
  done
  return 1
}

# The lines of one file that could hold a backend: everything outside a
# `#[cfg(test)]` item, with comments and imports removed.
#
# Brace depth is counted rather than skipping to end of file, so code written
# after an inline test module is still scanned. A gate that stopped reading at
# the first `#[cfg(test)]` would be a hole shaped exactly like the thing it
# refuses.
holding_lines() {
  awk -v trait="$TRAIT" '
    function opens(s,   c) { c = gsub(/\{/, "{", s); return c }
    function closes(s,  c) { c = gsub(/\}/, "}", s); return c }
    {
      line = $0
      if (depth > 0) {
        depth += opens(line) - closes(line)
        next
      }
      if (line ~ /#\[cfg\(test\)\]/) { pending = 1; next }
      if (pending == 1) {
        pending = 0
        d = opens(line) - closes(line)
        if (d > 0) { depth = d }
        next
      }
      sub(/\/\/.*$/, "", line)
      stripped = line
      sub(/^[[:space:]]+/, "", stripped)
      if (stripped ~ /^\*/) next
      if (stripped ~ /^\/\*/) next
      if (stripped ~ /^(pub[[:space:]]+)?use[[:space:]]/) next
      if (line ~ ("\\<" trait "\\>")) print FILENAME ":" FNR ":" $0
    }
  ' "$1"
}

scan() {
  local root="$1" files found=0 file hit
  files="$(find "$root" -type d \( -name target -o -name .git \) -prune -o -name '*.rs' -print 2>/dev/null | sort)"

  if [ -z "$files" ]; then
    echo "no-backend-in-the-runtime: FAILED — no Rust file found under $root"
    echo "  This gate greps source. Finding nothing means the layout moved and the gate is"
    echo "  no longer looking at anything, which is not the same as a pass."
    return 1
  fi

  # The declaration must be where this gate thinks it is, or the exemption
  # below is exempting nothing and the gate is green for the wrong reason.
  if [ ! -f "$root/$DECLARATION" ]; then
    echo "no-backend-in-the-runtime: FAILED — $root/$DECLARATION is not there"
    echo "  The trait moved. Re-point DECLARATION, or the one file allowed to name it is"
    echo "  no longer the one being allowed."
    return 1
  fi

  while IFS= read -r file; do
    [ -n "$file" ] || continue
    [ "$file" = "$root/$DECLARATION" ] && continue
    is_test_only "$file" "$root" && continue
    while IFS= read -r hit; do
      [ -n "$hit" ] || continue
      if [ "$found" -eq 0 ]; then
        echo "no-backend-in-the-runtime: FAILED — the runtime must hold no $TRAIT"
        echo
      fi
      found=1
      echo "  $hit"
    done < <(holding_lines "$file")
  done < <(printf '%s\n' "$files")

  if [ "$found" -ne 0 ]; then
    echo
    echo "WARM-4 and WARM-5 in docs/requirements/platform-acceptance.md rest on this: a runtime"
    echo "that holds a backend can call prepare from the frame loop, and then every assertion in"
    echo "the acceptance suite about when preparation happens is a property of the test's own"
    echo "ordering. If the runtime genuinely must hold one, that is a decision to take in"
    echo "docs/runtime.md and to describe here — not an exemption to add quietly."
    return 1
  fi

  echo "no-backend-in-the-runtime: clean — $(printf '%s\n' "$files" | wc -l) file(s) checked; only $DECLARATION, re-exports and comments name $TRAIT"
  echo "no-backend-in-the-runtime: scope is the runtime crate; which thread an application calls a backend on is not covered"
  return 0
}

# A gate verified only on the day it was written will one day be green for the
# wrong reason. Each forbidden form and each allowed one is planted and the
# verdict asserted, on every run.
self_test() {
  local tmp rc=0
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' RETURN

  plant() {
    rm -rf "$tmp/src"
    mkdir -p "$tmp/src/render"
    printf 'pub trait Backend { fn prepare(&mut self); }\n' > "$tmp/src/render/backend.rs"
    printf 'mod subject;\n#[cfg(test)]\nmod shapes;\n' > "$tmp/src/lib.rs"
    printf 'pub use backend::Backend;\n' > "$tmp/src/render/mod.rs"
    printf 'impl Backend for Observing { fn prepare(&mut self) {} }\n' > "$tmp/src/shapes.rs"
    printf '%s\n' "$1" > "$tmp/src/subject.rs"
  }

  local forbidden=(
    'struct Stage { backend: Box<dyn Backend> }'
    'fn record(stage: &mut Stage, backend: &mut dyn Backend) {}'
    'fn record<B: Backend>(backend: &mut B) {}'
    'impl Backend for Inline { fn prepare(&mut self) {} }'
    'fn f() { let b: &dyn Backend = todo!(); }'
  )
  local allowed=(
    '/// Load-path work, called beside [`Backend::prepare`] and never in a frame.'
    '//! The command stream is counted with no Backend in the process at all.'
    'pub use crate::render::backend::Backend;'
    'use crate::render::Backend;'
    '// a trailing note about Backend after real code'
    '#[cfg(test)]
mod tests {
    impl Backend for Stub { fn prepare(&mut self) {} }
}
fn after_the_test_module() {}'
  )

  local i=0 body
  for body in "${forbidden[@]}"; do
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

  # Code written after an inline test module is still scanned: the brace
  # counting exists for this case and nothing else would catch it.
  plant '#[cfg(test)]
mod tests {
    impl Backend for Stub { fn prepare(&mut self) {} }
}
struct Stage { backend: Box<dyn Backend> }'
  if scan "$tmp/src" >/dev/null 2>&1; then
    echo "self-test FAILED: a backend held after an inline test module passed the gate"
    rc=1
  fi

  # The declaration moving must fail rather than pass.
  plant 'fn nothing() {}'
  rm -f "$tmp/src/render/backend.rs"
  if scan "$tmp/src" >/dev/null 2>&1; then
    echo "self-test FAILED: the trait declaration being absent passed the gate"
    rc=1
  fi

  # An empty tree must fail, not pass.
  rm -rf "$tmp/src"; mkdir -p "$tmp/src"
  if scan "$tmp/src" >/dev/null 2>&1; then
    echo "self-test FAILED: a tree with no Rust file passed the gate"
    rc=1
  fi

  [ "$rc" -eq 0 ] && echo "no-backend-in-the-runtime: self-test passed — every form that holds a backend is caught and every mention permitted"
  return "$rc"
}

cd "${CLAUDE_PROJECT_DIR:-$PWD}" || exit 1
if [ "${1:-}" = "--self-test" ]; then
  self_test
else
  self_test >/dev/null || { echo "no-backend-in-the-runtime: the gate's own self-test failed — run --self-test"; exit 1; }
  scan "$SUBJECT"
fi
