#!/usr/bin/env bash
# G5 of the restructure safety net (Restructure lane 7): hashes of the outputs that must not change
# when code only moves. Builds the example project (the Gate 1 motor starter), runs kopercad-cli on
# it and hashes wire list, BOM, device list, terminals, cables, table of contents, check results,
# project info, the XLSX workbooks (cell content, not zip metadata), the command table and the
# default keymap.
#
#   scripts/golden-outputs.sh                       write the hashes to stdout
#   scripts/golden-outputs.sh --check               compare with the same hashes of the base commit (exit 1 on a difference)
#   scripts/golden-outputs.sh --check --base-hashes FILE   compare with a hash file instead of building the base
#   scripts/golden-outputs.sh --keep DIR            also leave the exported files in DIR
#
# There is no committed baseline any more: a committed hash file made every PR that changed an output
# conflict with every other one. --check builds the base commit (merge base with origin/main, or BASE_REF)
# in a temporary worktree and compares. A PR that is meant to change an output sets GOLDEN_ALLOW_CHANGE=1
# (CI: the label `golden-outputs-change`); the differences are then printed and the check passes.
# GOLDEN_ALLOW_FILES="a.csv b.csv" (the nightly run) is narrower: the check passes only when every output
# that differs is named in the list; any other differing output (or a missing one) still fails.
#
# Needs cargo, a sha256 tool (sha256sum, shasum or certutil from Git Bash) and python3 for the XLSX
# content hash (skipped with a note when python3 is missing). No admin rights.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=print; keep=""; basefile=""
while [ $# -gt 0 ]; do
  case $1 in
    --check) mode=check; shift ;;
    --update) echo "golden-outputs: --update is gone: there is no committed baseline; use --check (GOLDEN_ALLOW_CHANGE=1 for an intended change)" >&2; exit 2 ;;
    --base-hashes) basefile=$2; shift 2 ;;
    --keep) keep=$2; shift 2 ;;
    *) echo "golden-outputs: unknown option $1" >&2; exit 2 ;;
  esac
done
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
  check)
    if [ -z "$basefile" ]; then
      if [ -n "${BASE_REF:-}" ]; then ref=$(git rev-parse "$BASE_REF")
      else ref=$(git merge-base HEAD origin/main 2>/dev/null || git rev-parse HEAD~1); fi
      wt=$(mktemp -d); basefile=$dir/base-hashes.txt
      git worktree add -q --detach "$wt" "$ref" >&2
      trap 'git worktree remove --force "$wt" >/dev/null 2>&1 || true; [ -n "$keep" ] || rm -rf "$dir"' EXIT
      echo "golden-outputs: hashing the base ${ref:0:8}" >&2
      # One target directory for both builds: only the crates that differ are rebuilt.
      tdir_all=$(cargo metadata --format-version 1 --no-deps 2>/dev/null | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')
      ( cd "$wt" && CARGO_TARGET_DIR="${tdir_all:-${CARGO_TARGET_DIR:-$OLDPWD/target}}" scripts/golden-outputs.sh ) > "$basefile"
      # Cargo gives a workspace crate the same artifact name in both trees, and it judges "up to date" by
      # file times alone. The base sources were written just now, so the artifacts built from them look newer
      # than the head sources that differ, and a later head build (the next step of the same job) would
      # reuse the base build: it failed with a head crate compiled against the base's older layout crate.
      # Touching the head files that differ from the base makes the next head build rebuild them.
      git diff --name-only --diff-filter=d "$ref" HEAD -- . | while IFS= read -r changed; do
        [ -f "$changed" ] && touch "$changed"
      done
    fi
    if diff -u "$basefile" "$out" >&2; then echo "golden-outputs: all $(wc -l < "$out") outputs match the base"
    elif [ "${GOLDEN_ALLOW_CHANGE:-}" = 1 ]; then echo "golden-outputs: outputs changed, allowed (GOLDEN_ALLOW_CHANGE=1)" >&2
    elif [ -n "${GOLDEN_ALLOW_FILES:-}" ]; then
      # Names of the outputs whose hash differs, appears or is missing.
      changed=$(diff <(sort "$basefile") <(sort "$out") | sed -n 's/^[<>] [^ ]*  //p' | sort -u || true)
      allowed=" $(printf '%s' "$GOLDEN_ALLOW_FILES" | tr ',\n' '  ') "
      bad=""
      for f in $changed; do
        case "$allowed" in *" $f "* | *" ${f%.content} "*) ;; *) bad="$bad $f" ;; esac
      done
      if [ -z "$bad" ]; then echo "golden-outputs: changed outputs are all announced ($(echo $changed)), allowed" >&2
      else echo "golden-outputs: DIFFERENT from the base in outputs no merged pull request announced:$bad (announced: $GOLDEN_ALLOW_FILES)" >&2; exit 1; fi
    else echo "golden-outputs: DIFFERENT from the base (a PR that only moves code must not change these; an intended change sets GOLDEN_ALLOW_CHANGE=1, CI label golden-outputs-change)" >&2; exit 1; fi ;;
esac
