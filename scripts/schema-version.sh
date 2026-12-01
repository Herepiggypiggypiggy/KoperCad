#!/usr/bin/env bash
# Prints the project file schema version a build writes (the highest
# `Migration { to: N` in crates/novo-storage/src/schema.rs), or, with
# `--append NOTES.md [schema.rs]`, adds a "Project file schema N" line to a
# release-notes file that does not name one yet (INS-093). Reads source text
# only: no build needed, so CI release jobs can call it.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
append=""
if [ "${1:-}" = "--append" ]; then append=$(realpath "${2:?usage: schema-version.sh --append NOTES.md [schema.rs]}"); shift 2; fi
file=$(realpath "${1:-$root/crates/novo-storage/src/schema.rs}")
n=$(sed -n 's/.*Migration { to: \([0-9][0-9]*\),.*/\1/p' "$file" | sort -n | tail -1)
[ -n "$n" ] || { echo "no migration list found in $file" >&2; exit 1; }
if [ -z "$append" ]; then echo "$n"; exit 0; fi
if ! grep -qi '^\**project file schema' "$append"; then
  printf '\n**Project file schema %s.** Files this build saves have schema version %s; an older build refuses a newer file untouched and a newer build upgrades an older one on first save (see docs/FILE-COMPATIBILITY.md).\n' "$n" "$n" >> "$append"
fi
