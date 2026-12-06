#!/usr/bin/env bash
# Gate 3: every counter against its committed baseline.
#
# docs/requirements/platform.md, *How this is verified*: "Each counter has a
# ceiling in a committed baseline file. CI fails on any counter above its
# baseline unless the baseline changes in the same commit with a stated reason.
# This is the primary gate, and it is exact."
#
# That sentence is two rules, and this script is both of them:
#
#   1. no counter is above its row — the measurement, which lives in
#      crates/rigel-runtime/tests/counters and needs no GPU, no backend and no
#      global allocator;
#   2. a change that moves a figure moves the reason with it, in the same
#      commit. An honour-system rule is weaker than a checked one, so this one
#      is checked: the commit that last touched the baseline must change a
#      `# reason:` line if it changes a `ceiling` row.
#
# Rule 2 is what makes the absence of margin workable. Every figure is the
# measurement exactly, so any increase at all stops here — and what it costs is
# one line saying why, recorded beside the figures rather than in a commit
# message nobody reads back.
#
#   scripts/counter-baseline.sh                   check (this is the gate)
#   scripts/counter-baseline.sh --record REASON   re-measure and rewrite
#   scripts/counter-baseline.sh --self-test       rule 2, over synthetic diffs
#
# --record is a flag rather than a second script for the reason
# scripts/workloads-check.sh carries one: the writer and the reader of a
# committed file have to agree about its format, and one program is how they
# stay agreed. Here that program is the test target, which this script drives
# by name — libtest takes no arguments of its own, so the reason and the date
# travel in the environment.
#
# Exit 0 clean, 1 with findings.
set -uo pipefail
cd "${CLAUDE_PROJECT_DIR:-$PWD}" || exit 1

BASELINE=crates/rigel-runtime/tests/counters/baseline.txt
GATE=gate_3_every_counter_is_within_its_committed_baseline
RECORDER=record_the_baseline

fail=0
note() { printf '  %s\n' "$*"; }
section() { printf '\n%s\n' "$*"; }
problem() {
  fail=1
  note "$*"
}

# ------------------------------------------------------------------- rule 2
#
# Reads a unified diff of the baseline file and answers whether a change that
# moved a figure moved the reason with it.
#
# A figure moving shows as a `ceiling` row added or removed; the reason moving
# shows as an added `# reason:` line. A first commit adds the whole file, so
# both are present and it passes without a special case.
#
# Exit 0 if the change is allowed, 1 if a figure moved with no reason.
reason_accompanies_the_figures() {
  local diff="$1"
  local figures reason
  figures=$(grep -cE '^[+-]ceiling[[:space:]]*\|' "$diff")
  reason=$(grep -cE '^\+# reason:' "$diff")
  if [ "$figures" -gt 0 ] && [ "$reason" -eq 0 ]; then
    return 1
  fi
  return 0
}

self_test() {
  local scratch rc=0
  scratch="$(mktemp -d)"
  trap 'rm -rf "$scratch"' RETURN

  cat >"$scratch/figures-and-reason" <<'DIFF'
--- a/baseline.txt
+++ b/baseline.txt
-# reason: the first baselines, measured on a development machine
+# reason: the composite pass now draws the target back, which is a draw
-ceiling | draw calls | reference | 78
+ceiling | draw calls | reference | 79
DIFF

  cat >"$scratch/figures-alone" <<'DIFF'
--- a/baseline.txt
+++ b/baseline.txt
-ceiling | draw calls | reference | 78
+ceiling | draw calls | reference | 79
DIFF

  cat >"$scratch/reason-alone" <<'DIFF'
--- a/baseline.txt
+++ b/baseline.txt
-# reason: the first baselines, measured on a development machine
+# reason: the same figures, said better
DIFF

  : >"$scratch/nothing"

  # A first commit: the whole file arrives at once, reason line included.
  cat >"$scratch/the-whole-file" <<'DIFF'
--- /dev/null
+++ b/baseline.txt
+# The committed counter ceilings. Gate 3 is what reads them.
+# reason: the first baselines, measured on a development machine
+ceiling | draw calls | reference | 78
DIFF

  check() {
    local name="$1" want="$2"
    reason_accompanies_the_figures "$scratch/$name"
    local got=$?
    if [ "$got" -ne "$want" ]; then
      echo "counter-baseline: self-test FAILED — $name wanted $want, got $got"
      rc=1
    fi
  }

  check figures-and-reason 0
  check figures-alone 1
  check reason-alone 0
  check nothing 0
  check the-whole-file 0

  [ "$rc" -eq 0 ] && echo "counter-baseline: self-test passed — a figure moved without its reason is caught, and a first commit, a reason alone and no change at all are all permitted"
  return "$rc"
}

# The change to the baseline this run should judge, written to $1 as a unified
# diff and described in $SCOPE: the uncommitted one if there is one, so the
# rule bites before the commit rather than after it, and otherwise the commit
# that last touched the file.
#
# **Not called in a command substitution.** A subshell would take `fail` with
# it when it exited, so a run that could not check the rule would report
# nothing and exit zero — which is the shape of a gate that passes because it
# looked at nothing. Found by writing the file and watching this rule stay
# silent over it.
#
# Exit 0 if there is a change to judge, 1 if there is not and the reason has
# been recorded as a finding.
SCOPE=""
pending_or_last_change() {
  local out="$1"
  SCOPE=""
  if ! git rev-parse --git-dir >/dev/null 2>&1; then
    problem "not a git checkout, so the reason rule cannot be checked at all"
    return 1
  fi
  # Untracked: the whole file is arriving at once. Every line is an addition,
  # which is the shape the rule already judges, so it is written as one rather
  # than given a case of its own.
  if ! git ls-files --error-unmatch -- "$BASELINE" >/dev/null 2>&1; then
    sed 's/^/+/' "$BASELINE" >"$out"
    SCOPE="the new, uncommitted $BASELINE"
    return 0
  fi
  if ! git diff HEAD --quiet -- "$BASELINE" 2>/dev/null; then
    git diff HEAD -- "$BASELINE" >"$out"
    SCOPE="the uncommitted change to $BASELINE"
    return 0
  fi
  local sha
  sha="$(git log -1 --format=%H -- "$BASELINE" 2>/dev/null)"
  if [ -z "$sha" ]; then
    problem "no commit in this checkout touches $BASELINE — the history is too shallow to check the reason rule. CI needs fetch-depth: 0"
    return 1
  fi
  git show "$sha" -- "$BASELINE" >"$out"
  if ! grep -qE '^[+-]' "$out"; then
    problem "commit ${sha:0:9} touched $BASELINE and this checkout cannot show the change — the history is shallow. CI needs fetch-depth: 0"
    return 1
  fi
  SCOPE="commit ${sha:0:9}"
  return 0
}

case "${1:-}" in
  --self-test)
    self_test
    exit $?
    ;;
  --record)
    reason="${2:-}"
    if [ -z "$reason" ]; then
      echo "usage: $0 --record \"why the figures changed\""
      echo
      echo "A baseline is recorded with a reason or not at all: the reason is what"
      echo "the person reading the next failure needs, and it is the half this gate"
      echo "cannot derive."
      exit 2
    fi
    RIGEL_BASELINE_REASON="$reason" \
      RIGEL_BASELINE_RECORDED="$(date -u +%Y-%m-%d)" \
      cargo test --quiet --locked -p rigel-runtime --test counters \
      -- --ignored --exact "$RECORDER" --nocapture
    exit $?
    ;;
  '') ;;
  *)
    echo "usage: $0 [--record REASON | --self-test]"
    exit 2
    ;;
esac

section "Gate 3 — the counter baseline"

self_test >/dev/null || {
  echo "counter-baseline: the gate's own self-test failed — run --self-test"
  exit 1
}

if [ ! -f "$BASELINE" ]; then
  problem "no $BASELINE — gate 3 has no subject. Record one with $0 --record \"<reason>\""
  exit 1
fi

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

if pending_or_last_change "$scratch/change"; then
  if reason_accompanies_the_figures "$scratch/change"; then
    note "$SCOPE: no figure moves without a reason"
  else
    problem "$SCOPE: a committed ceiling moves and no '# reason:' line changes with it."
    note "  A baseline change needs a reason in the same commit"
    note "  (docs/requirements/platform.md). Re-record rather than editing:"
    note "    $0 --record \"<why the cost went up>\""
  fi
fi

# The measurement. Its own test target, ignored by default, so an ordinary
# `cargo test --workspace` does not pay for two generated workloads and so a
# counter above its ceiling fails this gate and nothing else.
# **A filter matching nothing exits zero**, so running the test is not evidence
# the test ran: rename it, drop its `#[ignore]`, or move the module, and this
# gate prints success having measured nothing — with no margin in any ceiling
# to catch what then lands. `scripts/tests-ran.sh` guards the same shape one
# gate over and says why; gate 3's job was added without it.
measured="$(cargo test --quiet --locked -p rigel-runtime --test counters \
  -- --ignored --exact "$GATE" 2>&1)" && ran=0 || ran=$?
echo "$measured"
if [[ "$ran" -ne 0 ]]; then
  problem "a counter is above its committed baseline — see the failure above"
elif ! grep -qE '^test result: ok\. 1 passed' <<<"$measured"; then
  problem "gate 3 ran no test: '$GATE' matched nothing in the counters target.
  The name is a bash string here and a Rust symbol there, and nothing binds
  them. A renamed, un-ignored or moved test leaves this gate green and blind."
else
  note "every counter is within its committed ceiling"
fi

exit "$fail"
