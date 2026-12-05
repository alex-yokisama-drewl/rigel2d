#!/usr/bin/env bash
# Gate 5: a frame can only be recorded into through what `begin_frame` returned,
# and that value borrows the stage it came from.
#
# SURF-7 in docs/requirements/platform-acceptance.md, and the half SURF-6
# cannot reach.
#
# WHY THIS EXISTS, measured rather than imagined. While `begin_frame` returned a
# plain `Result` and `record` was a second public method on the stage, a caller
# that discarded the refusal and recorded anyway appended to the frame that was
# supposed to stay whole: on `rigged`, a recorded frame of six commands became
# twelve. SURF-6's claim that the last recorded frame survives a refusal was
# therefore a claim about a caller that reads the `Result`, not about the stage.
# Nothing in a suite of `#[test]`s could have said otherwise — a test calls the
# surface one way and says nothing about the ways it did not call it.
#
# So the claim is a compile-time one, and this is how a compile-time claim is
# checked here: the forms a caller must not be able to write are compiled, from
# outside the crate, as the applications see it, and the gate fails if any of
# them builds. The two sanctioned forms are compiled beside them, because four
# refusals and a broken probe harness look identical from the outside.
#
# WHAT IT DOES NOT SEE.
#
#   * Anything inside rigel-runtime. `record` is private to the crate, so the
#     crate's own code may still call it; what is bound here is every caller
#     outside it, which is both applications and the acceptance suite.
#   * Whether the stage does the right thing with a refused framing. That is
#     SURF-6, which is a `#[test]` and stays one. This gate says only that
#     SURF-6's subject is the only shape a caller can write.
#   * `unsafe`, transmutes and other deliberate circumventions. This is a gate
#     against the ordinary mistake the measurement above found, not a sandbox.
#
#   usage: scripts/recording-only-through-begin-frame.sh [--self-test]
set -uo pipefail

CRATE='rigel_runtime'

# ------------------------------------------------------------------ the probes
#
# Each is a function body and nothing else: the probes are type-checked and
# never run, so `any()` stands in for every value a real call would need and no
# puppet is loaded, installed or posed. `--emit=metadata` runs the borrow
# checker, which is what the second forbidden probe turns on.
#
# A forbidden probe names the error it was written for. A probe that stops
# failing is the guarantee gone; a probe that starts failing for a different
# reason is a surface that moved under the gate, and both are red, because a
# probe nobody re-derived is a probe that proves nothing.

probe_preamble() {
  cat <<'RUST'
use rigel_runtime::render::{Framing, PreparedPuppet, RenderStage};

/// A value of whatever type the call needs. The probes are type-checked and
/// never run, so nothing here has to be constructible.
fn any<T>() -> T {
    unimplemented!()
}
RUST
}

# forbidden: <stem>|<error codes, alternated>|<what it would mean>
forbidden_probes() {
  cat <<'LIST'
record_on_the_stage|E0599|E0624|the stage records without a frame having been begun, which is the defect as it was measured
recorder_kept_across_a_refusal|E0499|E0502|E0505|a recorder outlives the refusal that followed it, and appends to the frame that was supposed to stay whole
LIST
}

write_probe() {
  local stem="$1" dir="$2"
  probe_preamble >"$dir/$stem.rs"
  case "$stem" in
    record_on_the_stage)
      cat >>"$dir/$stem.rs" <<'RUST'

/// The refusal discarded and the stage recorded into anyway. This is the shape
/// that appended to a frame nobody had begun.
pub fn record_on_the_stage(stage: &mut RenderStage, prepared: &PreparedPuppet, framing: Framing) {
    let _ = stage.begin_frame(framing);
    stage.record(prepared, any());
}
RUST
      ;;
    recorder_kept_across_a_refusal)
      cat >>"$dir/$stem.rs" <<'RUST'

/// A recorder from an accepted framing, held across a refused one and used
/// afterwards. The hole a plain token instead of a borrow would leave open.
pub fn recorder_kept_across_a_refusal(
    stage: &mut RenderStage,
    prepared: &PreparedPuppet,
    good: Framing,
    bad: Framing,
) {
    let mut recorder = stage.begin_frame(good).expect("a finite framing begins a frame");
    let _ = stage.begin_frame(bad);
    recorder.record(prepared, any());
}
RUST
      ;;
    the_sanctioned_shapes)
      cat >>"$dir/$stem.rs" <<'RUST'

/// One frame, recorded the only way there is.
pub fn one_frame(stage: &mut RenderStage, prepared: &PreparedPuppet, framing: Framing) {
    let mut recorder = stage.begin_frame(framing).expect("a finite framing begins a frame");
    recorder.record(prepared, any());
}

/// And the next one, once the recorder for the first is finished with. A build
/// whose stage could only ever record one frame would pass every refusal above.
pub fn two_frames(
    stage: &mut RenderStage,
    prepared: &PreparedPuppet,
    first: Framing,
    second: Framing,
) {
    {
        let mut recorder = stage.begin_frame(first).expect("a finite framing begins a frame");
        recorder.record(prepared, any());
    }
    let mut recorder = stage.begin_frame(second).expect("a finite framing begins a frame");
    recorder.record(prepared, any());
}

/// A refusal costs the application a frame and nothing else: the next finite
/// framing still begins one. Refusing *everything* after a refusal would also
/// satisfy both forbidden probes, and would be a frozen stream.
pub fn a_refusal_does_not_close_the_stage(
    stage: &mut RenderStage,
    prepared: &PreparedPuppet,
    bad: Framing,
    good: Framing,
) {
    let _ = stage.begin_frame(bad);
    let mut recorder = stage.begin_frame(good).expect("a finite framing begins a frame");
    recorder.record(prepared, any());
}
RUST
      ;;
    *)
      echo "write_probe: no such probe: $stem" >&2
      return 1
      ;;
  esac
}

# ------------------------------------------------------------------- compiling

# The edition the workspace builds under, read rather than repeated: a probe
# compiled under a different edition is a probe answering a different question.
edition() {
  sed -nE 's/^edition *= *"([0-9]+)".*/\1/p' Cargo.toml | head -1
}

compile_probe() {
  local source="$1" rlib="$2" out="$3" dir search=()
  dir="$(dirname "$rlib")"
  for candidate in "$dir" "$dir/deps"; do
    [ -d "$candidate" ] && search+=("-L" "dependency=$candidate")
  done
  rustc \
    --edition "$EDITION" \
    --crate-type lib \
    --emit=metadata \
    --out-dir "$out" \
    --extern "$CRATE=$rlib" \
    "${search[@]}" \
    -A warnings \
    "$source" 2>&1
}

# Run every probe against one build of the crate. Clean only if each forbidden
# one failed with the error it names and each sanctioned one compiled.
check_probes() {
  local rlib="$1" tmp out found=0 stem codes source log status
  tmp="$(mktemp -d)" || return 1
  out="$tmp/out"
  mkdir -p "$out"

  write_probe the_sanctioned_shapes "$tmp" || { rm -rf "$tmp"; return 1; }
  source="$tmp/the_sanctioned_shapes.rs"
  log="$(compile_probe "$source" "$rlib" "$out")"
  status=$?
  if [ "$status" -ne 0 ]; then
    echo "recording-only-through-begin-frame: FAILED — the sanctioned shapes do not compile"
    echo
    echo "  Recording a frame the only way there is must build, or the refusals below are a"
    echo "  broken probe and not a guarantee. Either the surface moved and these probes need"
    echo "  re-deriving from docs/runtime.md, or the gate is pointed at the wrong build."
    echo
    printf '%s\n' "$log" | sed 's/^/  /'
    rm -rf "$tmp"
    return 1
  fi

  while IFS= read -r line; do
    [ -n "$line" ] || continue
    stem="${line%%|*}"
    codes="${line#*|}"
    codes="${codes%|*}"
    write_probe "$stem" "$tmp" || { rm -rf "$tmp"; return 1; }
    source="$tmp/$stem.rs"
    log="$(compile_probe "$source" "$rlib" "$out")"
    status=$?
    if [ "$status" -eq 0 ]; then
      [ "$found" -eq 0 ] && echo "recording-only-through-begin-frame: FAILED — a caller can record outside a begun frame"
      found=1
      echo
      echo "  $stem compiles, and must not: ${line##*|}"
      echo
      sed 's/^/    /' "$source"
      continue
    fi
    if ! printf '%s\n' "$log" | grep -qE "error\[($codes)\]"; then
      [ "$found" -eq 0 ] && echo "recording-only-through-begin-frame: FAILED — a probe no longer fails for its own reason"
      found=1
      echo
      echo "  $stem was refused, but not by $codes. The surface moved under the gate, and a"
      echo "  probe refused for an unrelated reason — a renamed method, a changed argument —"
      echo "  proves nothing. Re-derive it from docs/runtime.md, *The render surface boundary*."
      echo
      printf '%s\n' "$log" | sed 's/^/    /'
    fi
  done < <(forbidden_probes)

  rm -rf "$tmp"
  [ "$found" -eq 0 ] || return 1
  return 0
}

# ------------------------------------------------------- the crate under test

build_crate() {
  local json rlib
  json="$(cargo build -p rigel-runtime --locked --message-format=json 2>/dev/null)" || {
    echo "recording-only-through-begin-frame: FAILED — the crate does not build" >&2
    return 1
  }
  rlib="$(printf '%s\n' "$json" \
    | grep '"kind":\["lib"\]' \
    | grep "\"name\":\"$CRATE\"" \
    | sed 's/.*"filenames":\[//; s/\].*//' \
    | tr ',' '\n' \
    | tr -d '"' \
    | grep '\.rlib$' \
    | tail -1)"
  if [ -z "$rlib" ] || [ ! -f "$rlib" ]; then
    echo "recording-only-through-begin-frame: FAILED — no library for $CRATE in the build output" >&2
    echo "  The gate compiles against what cargo produced. Finding nothing is not a pass." >&2
    return 1
  fi
  printf '%s\n' "$rlib"
}

# ------------------------------------------------------------------ self-test
#
# A gate verified only on the day it was written will one day be green for the
# wrong reason, so each shape of stage is planted and the verdict asserted on
# every run. The stubs are compiled as `rigel_runtime` and the probes are run
# against them unchanged — which is what makes "this fails when the guarantee is
# removed" a thing the gate demonstrates rather than a thing its author claims.

stub() {
  local variant="$1" dir="$2"
  case "$variant" in
    guarded)
      cat >"$dir/stub.rs" <<'RUST'
pub mod render {
    pub struct PreparedPuppet;
    #[derive(Clone, Copy)]
    pub struct Framing;
    pub struct PosedTree;
    #[derive(Debug)]
    pub struct FramingRefused;
    pub struct RenderStage;

    /// What begin_frame returns, borrowing the stage it came from.
    pub struct Recorder<'stage>(&'stage mut RenderStage);

    impl RenderStage {
        pub fn begin_frame(&mut self, _framing: Framing) -> Result<Recorder<'_>, FramingRefused> {
            Ok(Recorder(self))
        }
        fn record(&mut self, _prepared: &PreparedPuppet, _posed: PosedTree) {}
    }

    impl Recorder<'_> {
        pub fn record(&mut self, prepared: &PreparedPuppet, posed: PosedTree) {
            self.0.record(prepared, posed)
        }
    }
}
RUST
      ;;
    record_still_public)
      # The guard intact, and recording left reachable on the stage beside it.
      # The likeliest regression by far: nothing about the sanctioned route
      # changes, every acceptance test still passes, and the discarded-refusal
      # shape is writable again.
      cat >"$dir/stub.rs" <<'RUST'
pub mod render {
    pub struct PreparedPuppet;
    #[derive(Clone, Copy)]
    pub struct Framing;
    pub struct PosedTree;
    #[derive(Debug)]
    pub struct FramingRefused;
    pub struct RenderStage;

    pub struct Recorder<'stage>(&'stage mut RenderStage);

    impl RenderStage {
        pub fn begin_frame(&mut self, _framing: Framing) -> Result<Recorder<'_>, FramingRefused> {
            Ok(Recorder(self))
        }
        pub fn record(&mut self, _prepared: &PreparedPuppet, _posed: PosedTree) {}
    }

    impl Recorder<'_> {
        pub fn record(&mut self, prepared: &PreparedPuppet, posed: PosedTree) {
            self.0.record(prepared, posed)
        }
    }
}
RUST
      ;;
    unguarded)
      # The surface as it was when the defect was measured: a `Result` carrying
      # nothing, and recording as a second public method on the stage.
      cat >"$dir/stub.rs" <<'RUST'
pub mod render {
    pub struct PreparedPuppet;
    #[derive(Clone, Copy)]
    pub struct Framing;
    pub struct PosedTree;
    #[derive(Debug)]
    pub struct FramingRefused;
    pub struct RenderStage;

    impl RenderStage {
        pub fn begin_frame(&mut self, _framing: Framing) -> Result<(), FramingRefused> {
            Ok(())
        }
        pub fn record(&mut self, _prepared: &PreparedPuppet, _posed: PosedTree) {}
    }
}
RUST
      ;;
    token)
      # A token that borrows nothing: stashable, and reusable after a later
      # refusal. Considered and rejected when the guard was built, and this is
      # what keeps that rejection enforced rather than remembered.
      cat >"$dir/stub.rs" <<'RUST'
pub mod render {
    pub struct PreparedPuppet;
    #[derive(Clone, Copy)]
    pub struct Framing;
    pub struct PosedTree;
    #[derive(Debug)]
    pub struct FramingRefused;
    pub struct RenderStage;

    pub struct Recorder;

    impl RenderStage {
        pub fn begin_frame(&mut self, _framing: Framing) -> Result<Recorder, FramingRefused> {
            Ok(Recorder)
        }
        fn record(&mut self, _prepared: &PreparedPuppet, _posed: PosedTree) {}
    }

    impl Recorder {
        pub fn record(&mut self, _prepared: &PreparedPuppet, _posed: PosedTree) {}
    }
}
RUST
      ;;
    absent)
      # Nothing of the surface at all: a gate pointed at the wrong build.
      printf 'pub mod render {}\n' >"$dir/stub.rs"
      ;;
    *)
      echo "stub: no such variant: $variant" >&2
      return 1
      ;;
  esac

  rustc --edition "$EDITION" --crate-type lib --crate-name "$CRATE" \
    --out-dir "$dir" -A warnings "$dir/stub.rs" >/dev/null 2>&1
}

self_test() {
  local tmp rc=0 variant dir rlib
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' RETURN

  # variant|expected verdict|what it stands for
  while IFS='|' read -r variant expected meaning; do
    [ -n "$variant" ] || continue
    dir="$tmp/$variant"
    mkdir -p "$dir"
    if ! stub "$variant" "$dir"; then
      echo "self-test FAILED: the $variant stub does not compile"
      rc=1
      continue
    fi
    rlib="$dir/lib$CRATE.rlib"
    if [ ! -f "$rlib" ]; then
      echo "self-test FAILED: the $variant stub produced no library"
      rc=1
      continue
    fi
    if check_probes "$rlib" >/dev/null 2>&1; then
      if [ "$expected" != "clean" ]; then
        echo "self-test FAILED: $meaning passed the gate — $variant"
        rc=1
      fi
    elif [ "$expected" = "clean" ]; then
      echo "self-test FAILED: $meaning was refused — $variant"
      rc=1
    fi
  done <<'LIST'
guarded|clean|a stage whose recording is reachable only through what begin_frame returned
record_still_public|fails|the guard intact and recording left public on the stage beside it
unguarded|fails|the surface as it was when a discarded refusal appended to a whole frame
token|fails|a recorder that borrows nothing, and so can be stashed across a refusal
absent|fails|a gate pointed at a build carrying none of the surface
LIST

  [ "$rc" -eq 0 ] && echo "recording-only-through-begin-frame: self-test passed — the gate is clean on a guarded stage and red on every planted stage that is not"
  return "$rc"
}

cd "${CLAUDE_PROJECT_DIR:-$PWD}" || exit 1
EDITION="$(edition)"
if [ -z "$EDITION" ]; then
  echo "recording-only-through-begin-frame: FAILED — no edition in Cargo.toml to compile the probes under"
  exit 1
fi

if [ "${1:-}" = "--self-test" ]; then
  self_test
else
  self_test >/dev/null || {
    echo "recording-only-through-begin-frame: the gate's own self-test failed — run --self-test"
    exit 1
  }
  RLIB="$(build_crate)" || exit 1
  check_probes "$RLIB" || exit 1
  echo "recording-only-through-begin-frame: clean — recording is reachable only through what begin_frame returned, and what it returns borrows the stage"
  echo "recording-only-through-begin-frame: scope is callers outside the crate; what the stage does with a refused framing is SURF-6, which is a test"
fi
