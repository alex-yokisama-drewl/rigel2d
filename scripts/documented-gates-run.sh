#!/usr/bin/env bash
# Every check docs/stack.md names as a gate is actually invoked by a workflow.
#
# This exists because a named check that nobody runs is indistinguishable from
# one that runs and passes, and this repository has now produced two of them:
# scripts/no-outbound.sh during S1, and scripts/every-creation-is-counted.sh
# during S6 — the latter described at length in stack.md, recorded in a feature
# document as "run as a gate-5 step", and present in no workflow file at all.
# It guarded the counter I5 is asserted on. A bug found twice is a process
# failure (CLAUDE.md), so the second one buys a check rather than another fix.
#
# What it compares: every scripts/*.sh path named in docs/stack.md above its
# "What runs off the push path" heading, against every scripts/*.sh path a file in .github/workflows
# invokes. A script named in the documentation and run by nothing is the
# failure. The reverse — run but undocumented — is deliberately not an error
# here; docs-check.sh owns documentation completeness.
#
#   scripts/documented-gates-run.sh              check the tree
#   scripts/documented-gates-run.sh --self-test  prove it catches the gap
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Only the gate half of stack.md. The document also has a section for checks
# that deliberately run off the push path, and a check named there is not
# claiming to be wired into a workflow — requiring one would make this script
# refuse the very distinction that section exists to draw.
GATES_END='^### What runs off the push path'

named_in() {
  sed "/$GATES_END/,\$d" "$1" 2>/dev/null \
    | grep -ho "scripts/[a-z0-9-]*\.sh" | sort -u
}

run_by() {
  # Every workflow file, not a fixed list: a gate moved to a new workflow is
  # still run, and a check that hardcoded one file would report it missing.
  #
  # **Only `run:` lines count.** Grepping whole files counted a mention in a
  # YAML comment as evidence the step existed — which is this script's own
  # blind spot wearing its own disguise: delete a gate step and leave the
  # comment above it, and the check written to catch a documented-but-unrun
  # gate would call it run. Found at the S6 review, 2026-12-06.
  find "$1" -type f \( -name '*.yml' -o -name '*.yaml' \) -print0 2>/dev/null \
    | xargs -0 -r grep -h '^[[:space:]]*\(-[[:space:]]*\)\?run:' 2>/dev/null \
    | grep -ho "scripts/[a-z0-9-]*\.sh" | sort -u
}

check() {
  local doc="$1" workflows="$2" label="$3"
  local missing
  missing="$(comm -23 <(named_in "$doc") <(run_by "$workflows"))"
  if [[ -n "$missing" ]]; then
    echo "documented-gates-run: a check $label names is run by no workflow:" >&2
    while read -r one; do [[ -n "$one" ]] && echo "  $one" >&2; done <<<"$missing"
    echo >&2
    echo "  Either wire it into a workflow, or stop $label calling it a gate." >&2
    echo "  A named check nobody runs reads exactly like one that passes." >&2
    return 1
  fi
  return 0
}

if [[ "${1:-}" == "--self-test" ]]; then
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  mkdir -p "$tmp/wf"

  # A gate that is named and run: must pass.
  printf '| 5 | `scripts/present.sh` over the tree |\n' > "$tmp/doc.md"
  printf 'jobs:\n  a:\n    steps:\n      - run: scripts/present.sh\n' > "$tmp/wf/push.yml"
  if ! check "$tmp/doc.md" "$tmp/wf" "the fixture" >/dev/null 2>&1; then
    echo "documented-gates-run: SELF-TEST FAILED — a wired gate was reported missing" >&2
    exit 1
  fi

  # A gate named and run by nothing: must fail. This is the real case.
  printf '| 5 | `scripts/present.sh` and `scripts/orphan.sh` |\n' > "$tmp/doc.md"
  if check "$tmp/doc.md" "$tmp/wf" "the fixture" >/dev/null 2>&1; then
    echo "documented-gates-run: SELF-TEST FAILED — an unrun gate was not caught" >&2
    exit 1
  fi

  # Mentioned in a comment and invoked by nothing: must still fail. The step
  # deleted and its comment left behind is the shape a whole-file grep passes.
  printf 'jobs:\n  a:\n    steps:\n      # scripts/orphan.sh used to run here\n      - run: scripts/present.sh\n' > "$tmp/wf/push.yml"
  if check "$tmp/doc.md" "$tmp/wf" "the fixture" >/dev/null 2>&1; then
    echo "documented-gates-run: SELF-TEST FAILED — a commented-out gate read as run" >&2
    exit 1
  fi
  printf 'jobs:\n  a:\n    steps:\n      - run: scripts/present.sh\n' > "$tmp/wf/push.yml" 

  # Found in a second workflow file, not the first: must pass. A gate moved
  # between workflows is still run, and a check reading one file would not say so.
  printf 'jobs:\n  b:\n    steps:\n      - run: scripts/orphan.sh\n' > "$tmp/wf/other.yaml"
  if ! check "$tmp/doc.md" "$tmp/wf" "the fixture" >/dev/null 2>&1; then
    echo "documented-gates-run: SELF-TEST FAILED — a gate in a second workflow was missed" >&2
    exit 1
  fi

  echo "documented-gates-run: self-test passed — an unrun gate is caught, a wired one is not"
  exit 0
fi

check "$root/docs/stack.md" "$root/.github/workflows" "docs/stack.md"
echo "documented-gates-run: clean — every check docs/stack.md names is invoked by a workflow"
