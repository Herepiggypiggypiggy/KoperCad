#!/usr/bin/env bash
# G3 of the restructure safety net (Restructure lane 7): the `pub` items of each crate as a sorted
# list, so a PR that only moves code can show the list before and after is identical.
#
#   scripts/public-items.sh --out DIR [crate ...]     write DIR/<crate>.txt (all crates when none named)
#   scripts/public-items.sh --diff DIR_BEFORE DIR_AFTER   compare two such folders (exit 1 on a difference)
#
# Typical use: run it on clean main into /tmp/before, on the PR head into /tmp/after, then --diff.
#
# An item is `kind name` (fn, struct, enum, trait, type, const, static, mod, union, macro), with
# how many times it occurs. The file it lives in is left out on purpose: moving an item to another
# file behind `pub use` keeps its path and must not show as a change. Fully public means plain `pub`;
# `pub(crate)`, `pub(super)` and `pub(in ..)` are not public surface. `pub use` re-exports are listed
# as `use <path>` so a removed re-export shows up. Everything after a top-level `#[cfg(test)] mod` and `tests/`,
# `examples/` and `benches/` folders are skipped. Text based (no compiler), so it is fast, works on
# Linux CI and Git Bash on Windows, and needs no nightly toolchain or admin rights.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ "${1:-}" = "--diff" ]; then
  [ $# -eq 3 ] || { echo "usage: public-items.sh --diff BEFORE AFTER" >&2; exit 2; }
  if diff -ru "$2" "$3"; then echo "public-items: identical ($(ls "$2" | wc -l) crates)"; exit 0; fi
  echo "public-items: the public surface differs (a move-only PR must show no change)" >&2; exit 1
fi
out=""; crates=()
while [ $# -gt 0 ]; do
  case $1 in
    --out) out=$2; shift 2 ;;
    -*) echo "public-items: unknown option $1" >&2; exit 2 ;;
    *) crates+=("$1"); shift ;;
  esac
done
[ -n "$out" ] || { echo "usage: public-items.sh --out DIR [crate ...]" >&2; exit 2; }
if [ ${#crates[@]} -eq 0 ]; then for d in crates/*/; do crates+=("$(basename "$d")"); done; fi
mkdir -p "$out"
for c in "${crates[@]}"; do
  [ -d "crates/$c/src" ] || { echo "public-items: no crates/$c/src" >&2; exit 2; }
  find "crates/$c/src" -name '*.rs' | LC_ALL=C sort | while read -r f; do
    awk '
      # a `#[cfg(test)] mod ...` ends the file for our purposes (tests are written last by convention)
      pending { pending = 0; if ($0 ~ /^mod[[:space:]]/) skip = 1 }
      /^#\[cfg\(test\)\]/ { pending = 1 }
      skip { next }
      /^[[:space:]]*\/\// { next }
      {
        line = $0
        if (match(line, /^[[:space:]]*pub[[:space:]]+/) == 0) next
        rest = substr(line, RLENGTH + 1)
        if (rest ~ /^\(/) next                      # pub(crate), pub(super), pub(in ...)
        gsub(/^(unsafe|async|const|extern[[:space:]]+"[^"]*")[[:space:]]+/, "", rest)
        gsub(/^(unsafe|async)[[:space:]]+/, "", rest)
        if (rest ~ /^use[[:space:]]/) {
          sub(/^use[[:space:]]+/, "", rest); gsub(/[[:space:]]+/, " ", rest); sub(/;.*$/, "", rest)
          print "use " rest; next
        }
        if (match(rest, /^(fn|struct|enum|trait|type|const|static|mod|union)[[:space:]]+/)) {
          kind = substr(rest, 1, RLENGTH - 1); gsub(/[[:space:]]/, "", kind)
          name = substr(rest, RLENGTH + 1)
          sub(/^mut[[:space:]]+/, "", name)
          match(name, /^[A-Za-z_][A-Za-z0-9_]*/)
          if (RLENGTH > 0) print kind " " substr(name, 1, RLENGTH)
          next
        }
        # a struct field or enum-less member: `pub name: Type` (fields are surface too)
        if (match(rest, /^[A-Za-z_][A-Za-z0-9_]*[[:space:]]*:/)) {
          name = substr(rest, 1, RLENGTH - 1); gsub(/[[:space:]]/, "", name); print "field " name
        }
      }' "$f"
  done | LC_ALL=C sort | uniq -c | sed -E 's/^ +([0-9]+) (.*)$/\2 x\1/' > "$out/$c.txt"
done
echo "public-items: wrote ${#crates[@]} crate list(s) to $out" >&2
