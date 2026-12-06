#!/usr/bin/env bash
# The soak: counters and resident bytes flat over four hours of stream.
#
# docs/requirements/platform.md: "A soak run at accelerated time, headless,
# with synthetic input, shows counters and resident bytes flat over a stream's
# length. This is what catches the leak that only matters after three hours,
# which is exactly when it is most expensive to discover." The stream length it
# targets is four hours.
#
# Not a push gate. docs/testing.md: the soak "is marked ignored by default and
# run on its own schedule -- nightly, and before a release", and platform.md
# carries the arithmetic for why: at sixty frames a second four hours is 864,000
# advances, so folding it into the workspace run would put minutes onto every
# ordinary run and it would be turned off.
#
# WHY THIS BUILDS RELEASE
#
# Accelerated time means the timestep is simulated, not that the work is
# skipped: the soak really does advance and record 864,000 frames. Measured on
# a development machine, that is about a minute optimised and about twenty
# unoptimised -- the same frames, the same counters, the same verdict. Nothing
# the soak asserts is a wall-clock figure, and nothing in it depends on debug
# assertions, so the only thing a debug build buys here is nineteen minutes.
#
# This is also why the soak is not run through scripts/test-record.sh: that
# records the ordinary suite's outcome keyed by commit, and a release-profile
# run of one ignored test is not that suite.
#
#   scripts/soak.sh              run the soak
#   scripts/soak.sh --self-test  prove the flatness rule can fail
#
# The self-test is the ordinary suite's share of this file: the flatness rule
# is exercised over synthetic series -- a ramp, a sawtooth that returns to
# where it began, a floor that drops, a series flat at zero -- so that a check
# which has never been seen to fail is not the thing four hours rests on. It
# needs no soak and takes no measurable time, which is why it also runs under
# gate 2 with everything else in that binary.
#
# Exit 0 clean, 1 with findings.
set -uo pipefail
cd "${CLAUDE_PROJECT_DIR:-$PWD}" || exit 1

SOAK=the_stream_leaves_every_series_flat_over_four_simulated_hours

if [[ "${1:-}" == "--self-test" ]]; then
  # The rule's own tests, and the counting allocator's. Both live in the soak
  # binary and both are what stop a flat series meaning nothing: an allocator
  # nobody registered reports zero, and a flatness check nobody has seen fail
  # reports flat.
  if cargo test --quiet --locked -p rigel-runtime --test soak; then
    echo "soak: self-test passed — the flatness rule is caught failing over a ramp, a sawtooth that returns, a dropping floor, a series flat at zero and a flat non-zero allocation"
    exit 0
  fi
  echo "soak: SELF-TEST FAILED — the flatness rule or the counting allocator is not behaving" >&2
  exit 1
fi

if [[ $# -gt 0 ]]; then
  echo "usage: $0 [--self-test]"
  exit 2
fi

echo
echo "The soak — four simulated hours over the reference workload"

# Before the measurement, not after: a soak whose verdict rests on a rule
# nobody has seen fail is four hours of nothing, and finding that out first
# costs seconds.
if ! "$0" --self-test; then
  echo "soak: refusing to run four hours against a rule that cannot be shown to fail" >&2
  exit 1
fi

# A filter matching nothing exits zero — see scripts/counter-baseline.sh for
# the same guard and the reason it is not optional.
soaked="$(cargo test --release --quiet --locked -p rigel-runtime --test soak \
  -- --ignored --exact "$SOAK" 2>&1)" && ran=0 || ran=$?
echo "$soaked"
if [[ "$ran" -eq 0 ]]; then
  if ! grep -qE '^test result: ok\. 1 passed' <<<"$soaked"; then
    echo "soak: ran no test — '$SOAK' matched nothing in the soak target." >&2
    echo "  A renamed or moved test leaves this green and blind." >&2
    exit 1
  fi
  echo "  every counter, resident bytes and the playing set are flat across the stream"
  exit 0
fi

cat >&2 <<'WHY'

  The stream is not flat. Every figure in the failure above is compared
  against the first measured segment of the same run, on the same build and
  the same machine, so a difference is something accumulating and not noise.

  What this catches, and what each looks like at any single moment:
    - a looping playhead accumulated rather than wrapped — correct until the
      float runs out of precision, hours in;
    - held animations accumulating with nothing stopping them — one more
      playing animation than last frame;
    - resident bytes growing — a few bytes, against a hundred megabytes.

  None of them fails gate 3, CNT-5 or WARM-1, which is why this exists.
WHY
exit 1
