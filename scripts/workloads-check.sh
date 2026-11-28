#!/usr/bin/env bash
# The generated workloads still come out of the generator byte for byte.
#
# The same job scripts/fixtures-check.sh does for the hand-authored corpus, with
# the one difference that makes this script exist: the hand-authored corpus is
# committed and these workloads are not. `reference` and `stress` are hundreds of
# megabytes for files a program reproduces exactly, so what is committed is
# crates/rigel-workload/digests.txt — one row per workload, carrying the SHA-256
# and the size — and this is what holds the rows to the generator.
#
# A failure here is one of two things. Either the generator changed and the
# manifest was not regenerated — rerun with --record — or the generator is not
# deterministic, which is a defect in the generator and the thing the whole
# arrangement rests on.
#
#   scripts/workloads-check.sh            compare the manifest against the generator
#   scripts/workloads-check.sh --record   rewrite the manifest from the generator
#
# --record is a flag rather than a second script for the reason
# scripts/allocation-bounded.sh carries --self-test: the writer and the reader of
# a file like this have to agree about its format, and one program is how they
# stay agreed.
#
# Exit 0 clean, 1 with findings.
set -uo pipefail
cd "${CLAUDE_PROJECT_DIR:-$PWD}" || exit 1

MANIFEST=crates/rigel-workload/digests.txt

record=0
case "${1:-}" in
  --record) record=1 ;;
  '') ;;
  *)
    echo "usage: $0 [--record]"
    exit 2
    ;;
esac

fail=0
note() { printf '  %s\n' "$*"; }
section() { printf '\n%s\n' "$*"; }
problem() {
  fail=1
  note "$*"
}

section "Generated workloads"

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

if ! cargo run --quiet --locked -p rigel-workload -- "$scratch" >/dev/null; then
  echo "the workload generator did not run"
  exit 1
fi

if [ "$record" -eq 1 ]; then
  {
    cat <<'HEADER'
# What each declared workload comes to, SHA-256 and bytes.
#
# The generator is committed and its output is not: `reference` and `stress` are
# hundreds of megabytes for files `cargo run -p rigel-workload -- <directory>`
# reproduces exactly. These rows are what makes a change in those bytes visible,
# and scripts/workloads-check.sh is what reads them.
#
# Written by scripts/workloads-check.sh --record. Do not edit by hand: a row
# edited to match a changed generator records nothing.
#
# sha256  bytes  file
HEADER
    while IFS= read -r path; do
      printf '%s  %s  %s\n' \
        "$(sha256sum "$path" | cut -d' ' -f1)" \
        "$(wc -c <"$path" | tr -d ' ')" \
        "$(basename "$path")"
    done < <(find "$scratch" -maxdepth 1 -type f | sort)
  } >"$MANIFEST"
  note "wrote $MANIFEST"
  exit 0
fi

if [ ! -f "$MANIFEST" ]; then
  echo "no $MANIFEST — run $0 --record"
  exit 1
fi

# The manifest, as rows. Comments and blank lines are skipped; everything else
# must be three fields, or the manifest itself is malformed and says so rather
# than silently checking fewer workloads than it lists.
seen=""
while IFS= read -r line; do
  case "$line" in '#'* | '') continue ;; esac
  # shellcheck disable=SC2086 # the row is three whitespace-separated fields
  set -- $line
  if [ "$#" -ne 3 ]; then
    problem "malformed row in $MANIFEST: $line"
    continue
  fi
  declared_digest="$1"
  declared_bytes="$2"
  name="$3"
  seen="$seen $name"
  path="$scratch/$name"
  if [ ! -e "$path" ]; then
    problem "in the manifest but not produced: $name"
    continue
  fi
  found_digest="$(sha256sum "$path" | cut -d' ' -f1)"
  found_bytes="$(wc -c <"$path" | tr -d ' ')"
  if [ "$found_digest" != "$declared_digest" ]; then
    problem "digest differs: $name — manifest $declared_digest, generator $found_digest"
  elif [ "$found_bytes" != "$declared_bytes" ]; then
    # Reached only when two different sizes hash alike, which is why it is an
    # `elif`: a size mismatch under a matching digest is a broken checker rather
    # than a changed generator.
    problem "size differs under a matching digest: $name — $declared_bytes against $found_bytes"
  fi
done <"$MANIFEST"

# Produced but not in the manifest: a declaration added without recording what
# it comes to, which is the half a digest check cannot catch by comparing rows
# it does not have.
while IFS= read -r path; do
  name="$(basename "$path")"
  case " $seen " in *" $name "*) continue ;; esac
  problem "produced but not in the manifest: $name"
done < <(find "$scratch" -maxdepth 1 -type f | sort)

if [ "$fail" -eq 0 ]; then
  note "every workload in $MANIFEST reproduces byte for byte"
else
  note ""
  note "to regenerate: $0 --record"
fi

exit "$fail"
