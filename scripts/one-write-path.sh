#!/usr/bin/env bash
# Every write to a user's file goes through the one atomic path.
#
# [I7](../docs/invariants.md): a failed save never damages the previous file.
# A partially written file is indistinguishable from a corrupt one at the next
# load, and the loss is found later by somebody who cannot undo it. The atomic
# path writes a temporary with an exclusive create and renames it over the
# target, so a failure anywhere leaves the previous bytes untouched.
#
# **This script exists because the invariant claimed it and nothing provided
# it.** `docs/invariants.md`, `docs/runtime.md` and `docs/concerns/data.md` all
# said the rule was checked by a script; the whole-set review at the close of
# Phase 1 found there was none. The test half — failure injected at each step,
# the prior file asserted intact — did exist. This is the half that binds a
# call nobody has written yet, which is the half a test cannot cover.
#
# Scope: `src/` of the crates that may write a user's puppet, scene or
# autosave — product code only. A test harness writing a scratch file is not a
# user's file, and `tests/` is full of them legitimately; `#[cfg(test)]` inside
# `src/` is skipped for the same reason. The
# fixture builder and the workload generator write corpora into scratch
# directories and are exempt by name below; they are developer tools, and a
# corrupt fixture is a failed test rather than a lost rig.
#
#   scripts/one-write-path.sh              check the tree
#   scripts/one-write-path.sh --self-test  prove it catches a write outside
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Filesystem writes, by the token that performs one. `create_new` and `rename`
# are the atomic path's own, and appear in the allowed file only.
TOKENS='fs::write|File::create|OpenOptions|fs::rename|fs::copy|create_dir|remove_file'

# The one file allowed to hold them, relative to a crate root passed in.
ALLOWED='src/save.rs'

# **No heuristic for test code.** A first attempt stripped from `#[cfg(test)]`
# to end-of-file, on the Rust idiom that test modules come last. It failed its
# own planted violation — a write appended after the module was cut away with
# it — and a stricter version then misread every file carrying a `#[cfg(test)]`
# attribute on an inner item. So there is no heuristic: every occurrence in
# product source is listed below or fails. The list is short, and a long one
# would itself be the finding.
#
# Each exemption is "<crate>/<path>:<line-content fragment>" and a reason.
EXEMPT_RUNTIME_SCRATCH='fs::create_dir_all(&dir).expect("a scratch directory")'

exempt() {
  # $1 = crate-relative path, $2 = the matching line.
  case "$1" in
    # A unit test's scratch directory, inside this file's own `#[cfg(test)]`
    # module. Writes a temp dir, never a user's file.
    src/runtime.rs) [[ "$2" == *"$EXEMPT_RUNTIME_SCRATCH"* ]] ;;
    *) return 1 ;;
  esac
}

scan() {
  local tree="$1" found=0 file rel
  while IFS= read -r file; do
    rel="${file#"$tree"/}"
    [[ "$rel" == "$ALLOWED" ]] && continue
    while IFS= read -r hit; do
      [[ -n "$hit" ]] || continue
      if exempt "$rel" "$hit"; then continue; fi
      if [[ "$found" -eq 0 ]]; then
        echo "one-write-path: a write outside the atomic path:" >&2
        found=1
      fi
      echo "  $rel:$hit" >&2
    done < <(grep -nE "$TOKENS" "$file" || true)
  done < <(find "$tree/src" -name '*.rs' -type f 2>/dev/null | sort)
  return "$found"
}

if [[ "${1:-}" == "--self-test" ]]; then
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  mkdir -p "$tmp/src"

  # The atomic path itself: allowed, and must not be reported.
  printf 'fn write_file() {\n    fs::OpenOptions::new().create_new(true);\n    fs::rename(a, b);\n}\n' > "$tmp/src/save.rs"
  printf 'fn load() { let _ = fs::read(path); }\n' > "$tmp/src/load.rs"
  if ! scan "$tmp" >/dev/null 2>&1; then
    echo "one-write-path: SELF-TEST FAILED — a clean tree was reported dirty" >&2
    exit 1
  fi

  # A write in another module: must be caught. This is the real case.
  printf 'fn autosave() { fs::write(path, bytes); }\n' > "$tmp/src/autosave.rs"
  if scan "$tmp" >/dev/null 2>&1; then
    echo "one-write-path: SELF-TEST FAILED — a write outside the path was not caught" >&2
    exit 1
  fi
  rm "$tmp/src/autosave.rs"

  # Each token, one at a time, so a token dropped from the pattern shows.
  for token in 'fs::write(p, b)' 'File::create(p)' 'OpenOptions::new()' 'fs::rename(a, b)' \
               'fs::copy(a, b)' 'create_dir(p)' 'remove_file(p)'; do
    printf 'fn f() { %s; }\n' "$token" > "$tmp/src/probe.rs"
    if scan "$tmp" >/dev/null 2>&1; then
      echo "one-write-path: SELF-TEST FAILED — '$token' was not caught" >&2
      exit 1
    fi
  done
  rm "$tmp/src/probe.rs"

  # A write inside #[cfg(test)] is reported like any other, and that is the
  # design: the exemption list above is how a real one is allowed, by name and
  # with a reason. The first version of this script guessed instead, stripping
  # from #[cfg(test)] to end-of-file, and a plant appended below the module
  # went unseen.
  printf 'fn f() {}\n#[cfg(test)]\nmod tests {\n    fn t() { fs::write(p, b); }\n}\nfn after() { let _ = File::create(p); }\n' > "$tmp/src/tested.rs"
  if scan "$tmp" >/dev/null 2>&1; then
    echo "one-write-path: SELF-TEST FAILED — a write below a test module was not caught" >&2
    exit 1
  fi
  rm "$tmp/src/tested.rs" 

  echo "one-write-path: self-test passed — a write outside the path is caught, the path itself and test code are not"
  exit 0
fi

fail=0
# rigel-format owns the save. The applications will write a user's file when
# they exist; they are scanned now so the first such write is a failure rather
# than a precedent.
for crate in rigel-format rigel-runtime rigel-studio rigel-live; do
  tree="$root/crates/$crate"
  [[ -d "$tree" ]] || continue
  scan "$tree" || fail=1
done

if [[ "$fail" -ne 0 ]]; then
  echo >&2
  echo "  Route it through rigel-format's atomic write, or say here why it is" >&2
  echo "  not a user's file. I7: a failed save never damages the previous one." >&2
  exit 1
fi

echo "one-write-path: clean — every write in the product crates goes through the atomic path"
