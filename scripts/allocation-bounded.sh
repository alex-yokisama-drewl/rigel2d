#!/usr/bin/env bash
# Gate 5: every allocation sized from a file-derived length is preceded by a
# limit check on that length.
#
# Asserts the entry *Every allocation sized from a file-derived length is
# preceded by a limit check on that length* in docs/concerns/security.md.
#
# WHY THIS EXISTS. The S2b review found four unbounded allocations by hand — a
# parameter's axes, and a physics node's output sources and output scales — and
# one of them only because an agent looked past what it had been told to check.
# Every one of them is this shape: a length taken out of the file reserving
# capacity with nothing checked first. That is the evasion load limits exist to
# close, it is mechanical to find, and until this script existed nothing looked.
#
# WHAT IT LOOKS FOR. In each scanned file, for each capacity reservation —
# `Vec::with_capacity(..)`, `.reserve(..)`, `.reserve_exact(..)`, `vec![x; n]`
# and `.collect()` — it takes the sizing expression and requires every name in
# it to have appeared inside a `within(LimitKind::_, ..)` call **earlier in the
# same function**. A constant sizes nothing from the file and passes; anything
# else must have been refused against a declared figure first.
#
# Same function, not same file, deliberately: a bound one call frame up is a
# bound nobody rechecks when the callee grows a second caller. Where that is
# genuinely the design, it is an ALLOWED entry below with the reason written
# out — a stated exception, where a looser pattern would be an unstated one.
#
# SCOPE. decode.rs and archive.rs: the two modules that build collections out of
# a file before anything downstream has bounded it. Not json.rs, whose parse
# tree is bounded by the charge-based `ParseTreeBytes` budget rather than by a
# per-collection check, and not load.rs, validate.rs or save.rs, which work over
# a puppet decode has already bounded. A scanned file that has gone missing
# fails the gate rather than passing it, so this cannot pass by having stopped
# looking.
#
#   usage: scripts/allocation-bounded.sh [--self-test]
set -uo pipefail

SCANNED=(
  crates/rigel-format/src/decode.rs
  crates/rigel-format/src/archive.rs
)

# Sites that size from something other than a constant and are nonetheless
# bounded. Each entry: <file>###<function>###<sizing expression>###<why>.
#
# An entry here is a claim that someone checked, not a way to quiet the gate. A
# site that merely has no limit yet does not belong here; it belongs in
# LimitKind, and the figure belongs in the FIGURES table.
#
# Nothing here is excused for the keypoint/keyframe arity `[open]` in
# docs/format.md *Validation*. The three coordinate lists that question is about
# — a keypoint's `position`, a keyframe's `value` and a control point's `value`
# — all run through `Decoder::coordinate_list`, which refuses against
# LimitKind::CoordinateCount before it reserves anything, so they pass this gate
# on their own. CoordinateCount is deliberately far above every answer the arity
# question could have and asserts nothing about it, which is why bounding those
# sites did not require settling it.
ALLOWED=(
  'archive.rs###refuse_overlap###archive.len()###the entry count is refused against LimitKind::ArchiveEntries in open(), which is this function'"'"'s only caller and calls it after that check'
  'archive.rs###produce###retain.min(CHUNK)###capped at the constant CHUNK. `retain` is the entry'"'"'s declared size, already refused against LimitKind::DecompressedPayloadBytes by the caller, and the cap means a file that merely claims sixty-four megabytes reserves a chunk'
  'archive.rs###produce###retain - kept.len()###reached only once the stream has actually produced that many bytes, so the declared size bounds the buffer and never reserves itself; the comment at the site says why neither half is incidental'
  'decode.rs###at###path.iter().map(|step| (*step).to_owned()).collect()###`path` is a &[&str] of member names built from string literals in this crate, not a length read out of a file'
)

scan() {
  local found=0 file rc=0
  local -a files=("$@")

  for file in "${files[@]}"; do
    if [ ! -f "$file" ]; then
      echo "allocation-bounded: FAILED — no $file"
      echo "  This gate names the files it reads. One that has gone missing is not a pass:"
      echo "  the decoding path moved and nothing is being scanned. Re-point SCANNED."
      return 1
    fi
  done

  local report
  report="$(
    awk '
      function note(kind, text) {
        printf "%s\t%s\t%s\t%s\t%s\n", FILENAME, fname, FNR, kind, text
      }

      # Maximal dotted name runs starting lowercase: "items.len", "retain.min",
      # "self.keyframes_seen". Primitives and keywords are not names.
      function names(text, out,   n, i, parts, tok) {
        delete out
        gsub(/[^A-Za-z_0-9.]/, " ", text)
        n = split(text, parts, " ")
        for (i = 1; i <= n; i++) {
          tok = parts[i]
          sub(/^\.+/, "", tok); sub(/\.+$/, "", tok)
          if (tok !~ /^[a-z_][A-Za-z_0-9]*(\.[A-Za-z_0-9]+)*$/) continue
          if (tok ~ /^(as|usize|isize|u8|u16|u32|u64|u128|i8|i16|i32|i64|i128|f32|f64|bool|mut|let|true|false)$/) continue
          out[tok] = 1
        }
      }

      # The text between the first "(" after an anchor and the last ")" on the line.
      function argument(line, anchor,   at, rest, stop, i) {
        at = index(line, anchor)
        if (at == 0) return ""
        rest = substr(line, at + length(anchor))
        stop = 0
        for (i = length(rest); i >= 1; i--) {
          if (substr(rest, i, 1) == ")") { stop = i; break }
        }
        if (stop == 0) return rest
        return substr(rest, 1, stop - 1)
      }

      BEGIN { fname = "<file scope>" }
      FNR == 1 { fname = "<file scope>"; delete checked; capturing = 0 }

      # A function heading resets what has been checked. Doc comments are not code.
      /^[[:space:]]*\/\// { next }
      /^[[:space:]]*(pub([[:space:]]*\([^)]*\))?[[:space:]]+)?(const[[:space:]]+)?(unsafe[[:space:]]+)?(async[[:space:]]+)?fn[[:space:]]+[a-z_][A-Za-z_0-9]*/ {
        line = $0
        sub(/^.*fn[[:space:]]+/, "", line)
        sub(/[^A-Za-z_0-9].*$/, "", line)
        fname = line
        delete checked
      }

      # A within(..) call, over however many lines it spans. Every dotted name
      # inside it counts as refused against a declared figure.
      capturing == 1 {
        names($0, got)
        for (k in got) if (k ~ /\./) checked[k] = 1
        if ($0 ~ /\)[[:space:]]*\??[;,]?[[:space:]]*$/ || $0 ~ /\)\?/) capturing = 0
        next
      }
      /within[[:space:]]*\(/ {
        names($0, got)
        for (k in got) if (k ~ /\./) checked[k] = 1
        if ($0 !~ /\)\?/ && $0 !~ /\)[[:space:]]*;[[:space:]]*$/) capturing = 1
        next
      }

      {
        expr = ""
        if ($0 ~ /with_capacity[[:space:]]*\(/)        expr = argument($0, "with_capacity(")
        else if ($0 ~ /\.reserve_exact[[:space:]]*\(/) expr = argument($0, ".reserve_exact(")
        else if ($0 ~ /\.reserve[[:space:]]*\(/)       expr = argument($0, ".reserve(")
        else if ($0 ~ /\.collect[[:space:]]*(::<[^>]*>)?[[:space:]]*\(/) {
          expr = $0
          sub(/^[[:space:]]*/, "", expr)
          sub(/[;,][[:space:]]*$/, "", expr)
        }
        else if ($0 ~ /vec!\[[^]]*;[^]]*\]/) {
          expr = $0
          sub(/^.*vec!\[[^]]*;/, "", expr)
          sub(/\].*$/, "", expr)
        }
        if (expr == "") next

        gsub(/^[[:space:]]+|[[:space:]]+$/, "", expr)
        names(expr, want)
        unbounded = ""
        for (k in want) if (!(k in checked)) unbounded = unbounded (unbounded == "" ? "" : ", ") k
        if (unbounded != "") note(unbounded, expr)
      }
    ' "${files[@]}"
  )"
  if [ "$?" -ne 0 ]; then
    echo "allocation-bounded: FAILED — the scanner itself did not run"
    echo "  An awk that errors produces no finding, which would otherwise read as clean."
    return 1
  fi

  local path fn line unbounded expr base entry key why allowed
  while IFS=$'\t' read -r path fn line unbounded expr; do
    [ -n "$path" ] || continue
    base="$(basename "$path")"
    allowed=0
    for entry in "${ALLOWED[@]}"; do
      key="${entry%%###*}"
      local rest="${entry#*###}"
      local efn="${rest%%###*}"
      rest="${rest#*###}"
      local eexpr="${rest%%###*}"
      why="${rest#*###}"
      if [ "$base" = "$key" ] && [ "$fn" = "$efn" ] && [ "$expr" = "$eexpr" ]; then
        allowed=1
        break
      fi
    done
    [ "$allowed" -eq 1 ] && continue

    if [ "$found" -eq 0 ]; then
      echo "allocation-bounded: FAILED — an allocation is sized from a length the file controls"
      echo
    fi
    found=1
    echo "  $path:$line, in $fn()"
    echo "      reserves  $expr"
    echo "      unchecked $unbounded — no within(LimitKind::_, ..) on it earlier in this function"
  done <<< "$report"

  if [ "$found" -ne 0 ]; then
    echo
    echo "Refuse the length against its declared figure before reserving:"
    echo
    echo "      crate::archive::within(LimitKind::<kind>, items.len() as u64, \"what\")?;"
    echo "      let mut out = Vec::with_capacity(items.len());"
    echo
    echo "If no kind fits, the collection has no load limit and LIM-8 says it must —"
    echo "add the kind and its figure to crates/rigel-format/src/limits.rs. Widening the"
    echo "pattern here, or adding an ALLOWED entry for a site that is simply unbounded,"
    echo "turns this gate into the thing docs/concerns/README.md calls worse than no entry."
    rc=1
  else
    echo "allocation-bounded: clean — every sizing expression in ${#files[@]} scanned file(s) is a constant or a checked length"
    echo "allocation-bounded: scope is the sizing expression; what a loop then pushes is not covered"
  fi
  return "$rc"
}

self_test() {
  local tmp rc=0
  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' RETURN

  # Permitted: a checked length, a multi-line check, a constant, a separate
  # function's own check, and a length checked under a different name in the
  # same function.
  cat > "$tmp/ok.rs" <<'RS'
    fn nodes(&mut self) -> Result<Vec<Node>, Rejection> {
        let items = self.array(value, "nodes")?;
        crate::archive::within(LimitKind::NodeCount, items.len() as u64, "nodes")?;
        let mut nodes = Vec::with_capacity(items.len());
        Ok(nodes)
    }

    fn track(&mut self) -> Result<Track, Rejection> {
        let keyframe_items = self.array(value, "keyframes")?;
        crate::archive::within(
            LimitKind::KeyframesPerTrack,
            keyframe_items.len() as u64,
            "keyframes",
        )?;
        let mut keyframes = Vec::with_capacity(keyframe_items.len());
        let mut pair: Vec<ControlPoint> = Vec::with_capacity(2);
        let mut scratch = vec![0u8; CHUNK];
        Ok(keyframes)
    }
RS

  # Each of these is one real failure shape, one file each.
  cat > "$tmp/unchecked.rs" <<'RS'
    fn parameters(&mut self) -> Result<Vec<Parameter>, Rejection> {
        let items = self.array(value, "parameters")?;
        let mut out = Vec::with_capacity(items.len());
        Ok(out)
    }
RS

  # The S2b shape exactly: a check on one length, a reservation on another.
  cat > "$tmp/wrong-length.rs" <<'RS'
    fn physics(&mut self) -> Result<Node, Rejection> {
        crate::archive::within(LimitKind::AxisCount, axes.len() as u64, "axes")?;
        let mut out = Vec::with_capacity(sources.len());
        Ok(out)
    }
RS

  # Checked in the caller, reserved in the callee.
  cat > "$tmp/other-function.rs" <<'RS'
    fn open(path: &Path) -> Result<Container, Rejection> {
        within(LimitKind::ArchiveEntries, archive.len() as u64, "entries")?;
        Ok(container)
    }

    fn regions(archive: &ZipArchive<File>) -> Result<(), Rejection> {
        let mut regions = Vec::with_capacity(archive.len());
        Ok(())
    }
RS

  # Sized from a declared count rather than from a slice length.
  cat > "$tmp/declared-size.rs" <<'RS'
    fn payload(entry: &Entry) -> Result<Vec<u8>, Rejection> {
        let declared = entry.size();
        let mut kept = Vec::with_capacity(declared);
        Ok(kept)
    }
RS

  cat > "$tmp/reserve.rs" <<'RS'
    fn textures(&mut self) -> Result<Vec<TextureRecord>, Rejection> {
        let mut out = Vec::new();
        out.reserve(items.len());
        Ok(out)
    }
RS

  cat > "$tmp/collect.rs" <<'RS'
    fn bindings(&mut self) -> Result<Vec<Binding>, Rejection> {
        let out: Vec<Binding> = items.iter().map(decode_one).collect();
        Ok(out)
    }
RS

  cat > "$tmp/vec-repeat.rs" <<'RS'
    fn colours(&mut self) -> Result<Vec<u8>, Rejection> {
        let mut colour = vec![0u8; items.len()];
        Ok(colour)
    }
RS

  # A check written *after* the reservation, which is the defect the entry in
  # docs/concerns/security.md names: the limit is on the value, not the
  # allocation.
  cat > "$tmp/check-after.rs" <<'RS'
    fn coordinates(&self) -> Result<Vec<f64>, Rejection> {
        let mut out = Vec::with_capacity(items.len());
        crate::archive::within(LimitKind::VertexCount, items.len() as u64, "vertices")?;
        Ok(out)
    }
RS

  scan "$tmp/ok.rs" >/dev/null 2>&1 || {
    echo "self-test FAILED: a correctly bounded file was refused"
    scan "$tmp/ok.rs"
    rc=1
  }

  local f
  for f in unchecked wrong-length other-function declared-size reserve collect vec-repeat check-after; do
    if scan "$tmp/$f.rs" >/dev/null 2>&1; then
      echo "self-test FAILED: $f passed the gate"
      rc=1
    fi
  done

  # A scanned file that is not there fails rather than passing.
  if scan "$tmp/absent.rs" >/dev/null 2>&1; then
    echo "self-test FAILED: a missing file passed the gate"
    rc=1
  fi

  [ "$rc" -eq 0 ] && echo "allocation-bounded: self-test passed — an unchecked length, a check on the wrong length, a check in the caller, a declared size, a reserve, a collect, a vec! repeat, a check written after the reservation and a missing file all fail, and a bounded file passes"
  return "$rc"
}

cd "${CLAUDE_PROJECT_DIR:-$PWD}" || exit 1
if [ "${1:-}" = "--self-test" ]; then
  self_test
else
  self_test >/dev/null || { echo "allocation-bounded: the gate's own self-test failed — run --self-test"; exit 1; }
  scan "${SCANNED[@]}"
fi
