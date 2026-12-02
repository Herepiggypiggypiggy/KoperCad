#!/usr/bin/env bash
# G5 of the restructure safety net (Restructure lane 7): hashes of the outputs that must not change
# when code only moves. Builds the example project (the Gate 1 motor starter), runs kopercad-cli on
# it and hashes wire list, BOM, device list, terminals, cables, table of contents, check results,
# project info, the XLSX workbooks (cell content, not zip metadata), the command table and the
# default keymap.
#
#   scripts/golden-outputs.sh                       write the hashes to stdout
#   scripts/golden-outputs.sh --check               compare with qa/gates/golden-outputs.sha256 (exit 1 on a difference)
#   scripts/golden-outputs.sh --update              rewrite qa/gates/golden-outputs.sha256 (only for a PR that is meant to change an output)
#   scripts/golden-outputs.sh --keep DIR            also leave the exported files in DIR
#
# Needs cargo, a sha256 tool (sha256sum, shasum or certutil from Git Bash) and python3 for the XLSX
# content hash (skipped with a note when python3 is missing). No admin rights.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=print; keep=""
while [ $# -gt 0 ]; do
  case $1 in
    --check) mode=check; shift ;;
    --update) mode=update; shift ;;
    --keep) keep=$2; shift 2 ;;
    *) echo "golden-outputs: unknown option $1" >&2; exit 2 ;;
  esac
done
baseline=qa/gates/golden-outputs.sha256
if [ -z "${KOPERCAD_BIN_DIR:-}" ]; then
  tdir=$(cargo metadata --format-version 1 --no-deps 2>/dev/null | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')
  tdir=${tdir//\\\\/\/}
  bin=${tdir:-${CARGO_TARGET_DIR:-target}}/debug
  cargo build -q -p novo-cli >&2
else
  bin=$KOPERCAD_BIN_DIR
fi
exe=""; [ "$(uname -s | cut -c1-5)" = MINGW ] && exe=.exe
cli=$bin/kopercad-cli$exe
dir=${keep:-$(mktemp -d)}
mkdir -p "$dir"
[ -n "$keep" ] || trap 'rm -rf "$dir"' EXIT
hash_file() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
  elif command -v shasum >/dev/null 2>&1; then shasum -a 256 "$1" | cut -d' ' -f1
  else certutil -hashfile "$1" SHA256 | sed -n 2p | tr -d ' \r'; fi
}
# The example project and the two dumps come from a small example program of the tester crate.
cargo run -q -p novo-tests --example golden_dump -- project "$dir/example.novo" >&2
cargo run -q -p novo-tests --example golden_dump -- commands > "$dir/commands.tsv"
cargo run -q -p novo-tests --example golden_dump -- keymap > "$dir/keymap.tsv"
p=$dir/example.novo
"$cli" export wires "$p" -o "$dir/wires.csv" >&2
"$cli" export bom "$p" -o "$dir/bom.csv" >&2
"$cli" export devices "$p" -o "$dir/devices.csv" >&2
"$cli" export devices "$p" -o "$dir/devices.xlsx" >&2
"$cli" export terminals "$p" -o "$dir/terminals.csv" >&2
"$cli" export cables "$p" -o "$dir/cables.csv" >&2
"$cli" export toc "$p" -o "$dir/toc.csv" >&2
"$cli" export cutlist "$p" -o "$dir/cutlist.csv" >&2
"$cli" export reports "$p" -o "$dir/reports.xlsx" >&2
"$cli" check --json "$p" > "$dir/check.json" || true   # exit 1 means problems found, which is data here
"$cli" info --json "$p" | grep -v '"path"' > "$dir/info.json"   # the path differs per run
"$cli" check --json qa/fixtures/chk-golden.kopercad > "$dir/check-golden.json" || true   # a fixture with known problems
for x in devices reports; do
  if command -v python3 >/dev/null 2>&1; then
    python3 -I - "$dir/$x.xlsx" > "$dir/$x.xlsx.content" <<'PY'
import sys, zipfile
z = zipfile.ZipFile(sys.argv[1])
for n in sorted(z.namelist()):
    if n.startswith("docProps/"):
        continue  # creation time
    sys.stdout.write("== %s\n" % n)
    sys.stdout.write(z.read(n).decode("utf-8", "replace") + "\n")
PY
  else
    echo "golden-outputs: python3 missing, $x.xlsx content not hashed" >&2
  fi
done
out=$dir/hashes.txt
: > "$out"
for f in wires.csv bom.csv devices.csv devices.xlsx.content terminals.csv cables.csv toc.csv cutlist.csv reports.xlsx.content check.json check-golden.json info.json commands.tsv keymap.tsv; do
  [ -f "$dir/$f" ] && echo "$(hash_file "$dir/$f")  $f" >> "$out"
done
case $mode in
  print) cat "$out" ;;
  update) cp "$out" "$baseline"; echo "golden-outputs: wrote $baseline ($(wc -l < "$out") hashes)" >&2 ;;
  check)
    if diff -u "$baseline" "$out" >&2; then echo "golden-outputs: all $(wc -l < "$out") outputs match $baseline"
    else echo "golden-outputs: DIFFERENT from $baseline (a PR that only moves code must not change these)" >&2; exit 1; fi ;;
esac
