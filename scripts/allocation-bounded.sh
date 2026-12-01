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
# and `.collect()` — it takes the sizing expression, **however many lines the
# reservation spans**, and requires every name in it to have appeared inside a
# `within(LimitKind::_, ..)` call earlier in the same function and **in a block
# still open at the reservation**. A constant sizes nothing from the file and
# passes; anything else must have been refused against a declared figure first.
#
# Same function, not same file, deliberately: a bound one call frame up is a
# bound nobody rechecks when the callee grows a second caller. Where that is
# genuinely the design, it is an ALLOWED entry below with the reason written
# out — a stated exception, where a looser pattern would be an unstated one.
#
# Block scope, not function scope, for the same reason at a smaller size. Task
# 5's review found the gate reporting `clean` with a real check deleted: two
# sibling match arms of `Decoder::physics` each bind `items` and each check it,
# so a set of checked names keyed on the function alone let either arm's check
# stand in for the other's. "Output sources and output scales unbounded" is the
# defect this gate was written for, and in that form it could not have found it.
# A name checked inside a block is forgotten when the block closes.
#
# A SITE IT CANNOT READ IS A FINDING. A reservation whose sizing expression
# cannot be extracted — parentheses that do not close inside MOST_SPAN lines —
# is reported, never skipped. The same review found the extractor returning the
# empty string for a reservation rustfmt had wrapped and dropping the site in
# silence, which made one more level of indentation enough to stop checking it.
#
# SCOPE. decode.rs and archive.rs. Not json.rs, whose parse tree is bounded by
# the charge-based `ParseTreeBytes` budget rather than by a per-collection
# check, and not load.rs, validate.rs or save.rs, which work over a puppet
# decode has already bounded. A scanned file that has gone missing fails the
# gate rather than passing it, and a site it cannot read fails it too, so this
# cannot pass by having stopped looking.
#
# THE ARGUMENT FOR THAT SCOPE NO LONGER HOLDS, and the gate has not been
# widened to match. It used to read "the two modules that build collections out
# of a file before anything downstream has bounded it". S4c put two allocations
# outside it that are amplified by a file and bounded by nothing downstream,
# both in rigel-runtime and both found by hand:
#
#   - the derived influence store, built in `Resolved::of` from the tree's
#     nesting and charged at load by LimitKind::DerivedInfluenceBytes;
#   - a cage's grid points, materialised per point into
#     `resolve::rest_vertices` and the pose's two buffers out of the cage's
#     stored `rows` and `columns`, charged by
#     LimitKind::TotalCageGridPointCount.
#
# Both are this gate's own shape — a length out of a file sizing an allocation
# — and neither is in a file it reads, because the install derivation allocates
# in a different crate from the decoder. The limits that close them were
# reasoned out by hand; nothing mechanical would have noticed either one.
#
# So: A PASS HERE SAYS NOTHING ABOUT ANY ALLOCATION OUTSIDE decode.rs AND
# archive.rs, and in particular nothing about rigel-runtime's install. Choosing
# a new scope is a piece of work of its own, not something to improvise in a
# patch to this header: the runtime allocates from counts the loader has
# already refused, so most of what a widened gate found there would be noise
# needing an ALLOWED entry apiece, and a check that reads as covering more than
# it does is worse than no check at all (docs/concerns/README.md).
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
      # How many lines a reservation may span before the gate gives up on
      # reading it and reports it instead.
      BEGIN {
        MOST_SPAN = 12
        fname = "<file scope>"
        depth = 0; pending = 0; capturing = 0; sizing = 0
      }

      function note(kind, text, line) {
        printf "%s\t%s\t%s\t%s\t%s\n", FILENAME, fname, line, kind, text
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

      # A name refused against a declared figure, remembered with the block
      # depth it was refused at. The shallowest wins: a name checked in an
      # enclosing block stays checked inside every block within it.
      function record(text,   k) {
        names(text, got)
        for (k in got) {
          if (k !~ /\./) continue
          if (!(k in checked) || checked[k] > depth) checked[k] = depth
        }
      }

      # Everything checked inside a block that has now closed is forgotten.
      function prune(d,   k) {
        for (k in checked) if (checked[k] > d) delete checked[k]
      }

      # Code only: a brace inside a string literal or a comment closes nothing.
      function code(line) {
        gsub(/"(\\.|[^"\\])*"/, "", line)
        sub(/\/\/.*$/, "", line)
        return line
      }

      function braces(line,   i, c, n) {
        line = code(line)
        n = 0
        for (i = 1; i <= length(line); i++) {
          c = substr(line, i, 1)
          if (c == "{") n++
          else if (c == "}") n--
        }
        return n
      }

      function after(line, anchor,   at) {
        at = index(line, anchor)
        if (at == 0) return ""
        return substr(line, at + length(anchor))
      }

      # Where `buf` first returns to depth zero, counting `open` and `shut`
      # from a depth of one. Zero when it has not closed yet.
      function closes_at(buf, open, shut,   i, c, d) {
        d = 1
        for (i = 1; i <= length(buf); i++) {
          c = substr(buf, i, 1)
          if (c == open) d++
          else if (c == shut) { d--; if (d == 0) return i }
        }
        return 0
      }

      # The sizing expression is in hand: check every name in it.
      function check(expr, line,   k, unbounded) {
        gsub(/^[[:space:]]+|[[:space:]]+$/, "", expr)
        if (expr == "") return
        names(expr, want)
        unbounded = ""
        for (k in want) if (!(k in checked)) unbounded = unbounded (unbounded == "" ? "" : ", ") k
        if (unbounded != "") note(unbounded, expr, line)
      }

      # Begin accumulating a reservation. mode 1 is a parenthesised argument,
      # mode 2 a `vec![value; count]`.
      function open_sizing(text, mode) {
        sizing = mode
        buf = code(text)
        sizing_line = FNR
        sizing_lines = 1
        settle()
      }

      # Try to finish the accumulated reservation.
      function settle(   at, content, semi) {
        if (sizing == 1) {
          at = closes_at(buf, "(", ")")
          if (at == 0) return
          check(substr(buf, 1, at - 1), sizing_line)
          sizing = 0
          return
        }
        at = closes_at(buf, "[", "]")
        if (at == 0) return
        content = substr(buf, 1, at - 1)
        semi = index(content, ";")
        # No semicolon: `vec![a, b]` is a list, not a sized repeat.
        if (semi > 0) check(substr(content, semi + 1), sizing_line)
        sizing = 0
      }

      FNR == 1 {
        fname = "<file scope>"
        delete checked
        capturing = 0; sizing = 0
        depth = 0; pending = 0
      }

      # Block depth, before anything else looks at the line. The delta is
      # applied on the following line, so a line is read at the depth it opens
      # at and a closing brace prunes what its own block checked.
      {
        depth += pending
        if (depth < 0) depth = 0
        pending = 0
        prune(depth)
        pending = braces($0)
      }

      /^[[:space:]]*\/\// { next }

      # A reservation spanning lines. Counted toward MOST_SPAN so an expression
      # that never closes is reported rather than swallowing the rest of the
      # file.
      sizing != 0 {
        buf = buf " " code($0)
        sizing_lines++
        settle()
        if (sizing != 0 && sizing_lines >= MOST_SPAN) {
          note("!unreadable", substr(buf, 1, 120), sizing_line)
          sizing = 0
        }
        next
      }

      # A within(..) call, over however many lines it spans. Every dotted name
      # inside it counts as refused against a declared figure.
      capturing == 1 {
        record($0)
        if ($0 ~ /\)[[:space:]]*\??[;,]?[[:space:]]*$/ || $0 ~ /\)\?/) capturing = 0
        next
      }
      /within[[:space:]]*\(/ {
        record($0)
        if ($0 !~ /\)\?/ && $0 !~ /\)[[:space:]]*;[[:space:]]*$/) capturing = 1
        next
      }

      # A function heading resets what has been checked.
      /^[[:space:]]*(pub([[:space:]]*\([^)]*\))?[[:space:]]+)?(const[[:space:]]+)?(unsafe[[:space:]]+)?(async[[:space:]]+)?fn[[:space:]]+[a-z_][A-Za-z_0-9]*/ {
        line = $0
        sub(/^.*fn[[:space:]]+/, "", line)
        sub(/[^A-Za-z_0-9].*$/, "", line)
        fname = line
        delete checked
      }

      {
        if ($0 ~ /with_capacity[[:space:]]*\(/)        open_sizing(after($0, "with_capacity("), 1)
        else if ($0 ~ /\.reserve_exact[[:space:]]*\(/) open_sizing(after($0, ".reserve_exact("), 1)
        else if ($0 ~ /\.reserve[[:space:]]*\(/)       open_sizing(after($0, ".reserve("), 1)
        else if ($0 ~ /vec![[:space:]]*\[/)            open_sizing(after($0, "["), 2)
        else if ($0 ~ /\.collect[[:space:]]*(::<[^>]*>)?[[:space:]]*\(/) {
          # The whole statement, not an argument: what a collect is sized from
          # is whatever it is iterating.
          expr = $0
          sub(/^[[:space:]]*/, "", expr)
          sub(/[;,][[:space:]]*$/, "", expr)
          check(expr, FNR)
        }
      }

      END {
        if (sizing != 0) note("!unreadable", substr(buf, 1, 120), sizing_line)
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
    if [ "$unbounded" != "!unreadable" ]; then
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
    fi
    [ "$allowed" -eq 1 ] && continue

    if [ "$found" -eq 0 ]; then
      echo "allocation-bounded: FAILED — an allocation is sized from a length the file controls"
      echo
    fi
    found=1
    if [ "$unbounded" = "!unreadable" ]; then
      echo "  $path:$line, in $fn()"
      echo "      reserves  $expr"
      echo "      unreadable — the sizing expression does not close within this gate's reach,"
      echo "      so nothing was checked. A site this gate cannot read is a finding and never"
      echo "      a skip: reword the reservation so its argument is readable."
    else
      echo "  $path:$line, in $fn()"
      echo "      reserves  $expr"
      echo "      unchecked $unbounded — no within(LimitKind::_, ..) on it earlier in this function"
    fi
  done <<< "$report"

  if [ "$found" -ne 0 ]; then
    echo
    echo "Refuse the length against its declared figure before reserving:"
    echo
    echo "      crate::archive::within(LimitKind::<kind>, items.len() as u64, \"what\")?;"
    echo "      let mut out = Vec::with_capacity(items.len());"
    echo
    echo "...in the same block, not merely the same function: a check in a sibling"
    echo "match arm bounds that arm and nothing else."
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
  # function's own check, a length checked under a different name in the same
  # function, and a reservation rustfmt has wrapped onto its own line.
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

    fn extensions(&mut self) -> Result<Extensions, Rejection> {
        let namespaces = self.object(marker, "x")?;
        crate::archive::within(
            LimitKind::ExtensionNamespaceCount,
            namespaces.len() as u64,
            "extension namespaces on one object",
        )?;
        let mut entries = Vec::with_capacity(
            namespaces.len(),
        );
        let mut seen = Vec::new();
        seen.reserve(
            namespaces.len(),
        );
        let mut marks = vec![
            0u8;
            namespaces.len()
        ];
        Ok(entries)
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

  # The S2b shape as it is actually written: two sibling arms, each binding
  # `items`, one of them having lost its check. A set of checked names keyed on
  # the function alone reports this file clean.
  cat > "$tmp/shadowed.rs" <<'RS'
    fn physics(&mut self) -> Result<Node, Rejection> {
        let sources = match self.optional(fields, "output_source") {
            Some(value) => {
                let items = self.array(value, "output_source")?;
                crate::archive::within(LimitKind::AxisCount, items.len() as u64, "sources")?;
                let mut out = Vec::with_capacity(items.len());
                out
            }
            None => Vec::new(),
        };
        let scales = match self.optional(fields, "output_scale") {
            Some(value) => {
                let items = self.array(value, "output_scale")?;
                let mut out = Vec::with_capacity(items.len());
                out
            }
            None => Vec::new(),
        };
        Ok(node)
    }
RS

  # The same two arms with both checks in place, which must pass: the pruning
  # must not throw away a check the reservation beside it relies on.
  cat > "$tmp/shadow-ok.rs" <<'RS'
    fn physics(&mut self) -> Result<Node, Rejection> {
        let sources = match self.optional(fields, "output_source") {
            Some(value) => {
                let items = self.array(value, "output_source")?;
                crate::archive::within(LimitKind::AxisCount, items.len() as u64, "sources")?;
                let mut out = Vec::with_capacity(items.len());
                out
            }
            None => Vec::new(),
        };
        let scales = match self.optional(fields, "output_scale") {
            Some(value) => {
                let items = self.array(value, "output_scale")?;
                crate::archive::within(LimitKind::AxisCount, items.len() as u64, "scales")?;
                let mut out = Vec::with_capacity(items.len());
                out
            }
            None => Vec::new(),
        };
        Ok(node)
    }
RS

  # Unchecked, and wrapped the way rustfmt wraps a reservation one level deeper
  # than the one in decode.rs. An extractor reading only the anchor's own line
  # drops all three of these without saying so.
  cat > "$tmp/wrapped.rs" <<'RS'
    fn extensions(&mut self) -> Result<Extensions, Rejection> {
        let namespaces = self.object(marker, "x")?;
        let mut entries = Vec::with_capacity(
            namespaces.len(),
        );
        Ok(entries)
    }
RS

  cat > "$tmp/wrapped-reserve.rs" <<'RS'
    fn textures(&mut self) -> Result<Vec<TextureRecord>, Rejection> {
        let mut out = Vec::new();
        out.reserve(
            items.len(),
        );
        Ok(out)
    }
RS

  cat > "$tmp/wrapped-vec.rs" <<'RS'
    fn colours(&mut self) -> Result<Vec<u8>, Rejection> {
        let mut colour = vec![
            0u8;
            items.len()
        ];
        Ok(colour)
    }
RS

  # A reservation whose argument never closes. Nothing was checked, so it is a
  # finding rather than a site quietly dropped.
  cat > "$tmp/unreadable.rs" <<'RS'
    fn sprawling(&mut self) -> Result<Vec<u8>, Rejection> {
        let mut out = Vec::with_capacity(
            one
            two
            three
            four
            five
            six
            seven
            eight
            nine
            ten
            eleven
            twelve
            thirteen
        );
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

  local good
  for good in ok shadow-ok; do
    scan "$tmp/$good.rs" >/dev/null 2>&1 || {
      echo "self-test FAILED: a correctly bounded file ($good) was refused"
      scan "$tmp/$good.rs"
      rc=1
    }
  done

  local f
  for f in unchecked wrong-length shadowed wrapped wrapped-reserve wrapped-vec \
    unreadable other-function declared-size reserve collect vec-repeat check-after; do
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

  [ "$rc" -eq 0 ] && echo "allocation-bounded: self-test passed — an unchecked length, a check on the wrong length, a check in a sibling block, a check in the caller, a declared size, a reserve, a collect, a vec! repeat, each of those wrapped over several lines, a sizing expression this gate cannot read, a check written after the reservation and a missing file all fail, and two correctly bounded files pass"
  return "$rc"
}

cd "${CLAUDE_PROJECT_DIR:-$PWD}" || exit 1
if [ "${1:-}" = "--self-test" ]; then
  self_test
else
  self_test >/dev/null || { echo "allocation-bounded: the gate's own self-test failed — run --self-test"; exit 1; }
  scan "${SCANNED[@]}"
fi
