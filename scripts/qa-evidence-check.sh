#!/usr/bin/env bash
# Check a QA evidence folder before sending the pull request to review.
#
#   scripts/qa-evidence-check.sh /mnt/project-files/qa/pr<N>-<sha8> [--fix]
#
# scripts/qa-evidence-build.sh writes a folder that passes this; run this by hand on one made another way.
# What a pull request shows (docs/testing/selective-gate.md): CI, plus its own new and changed scenarios at both
# window sizes, plus golden outputs only when the pull request changes outputs. No run on clean main.
#   - HEAD.txt holds a full 40-character sha that starts with the folder's sha8; README.md exists
#   - MAIN.txt or BASE.txt, when present, hold a full sha
#   - the scenarios of the pull request (selected.list) ran at both sizes (1366x768, 1920x1080) and gate.md says
#     exit code 0; a README that says "no scenario added or changed" needs no run
#   - golden.txt is optional; when present it says "all N outputs match" (a listed difference is a warning, fine
#     only with the golden-outputs-change label)
#   - compare.txt is optional (older folders); when present it is real qa-compare output ending RESULT: PASS
#   - at most 24 loose pictures; the rest in shots.tar.gz (the mount has a 50,000 entry limit): see
#     scripts/qa-evidence-build.sh --repack FOLDER
#   - no app.log, *.log or results.json (they hold paths and names that must not be published)
# A folder with MAIN.txt or compare.txt (made under the old clean-main rule) only gets warnings for the shape rules.
# --fix deletes the banned files and then checks again; it only runs on a folder named pr<N>-<sha8>.
# Exit 0 when the folder is clean, 1 otherwise, 2 usage. Needs only bash and find.
set -u
dir=${1:-}; fix=${2:-}
[ -d "$dir" ] || { echo "usage: $0 <evidence folder> [--fix]" >&2; exit 2; }
# Only evidence folders: pr<N>-<sha8> (so a typo or "/" can never reach the --fix deletion).
base=$(basename "$(cd "$dir" && pwd)"); want=${base##*-}
[[ $base =~ ^pr[0-9]+-[0-9a-f]{8}$ ]] || { echo "qa-evidence-check: '$base' is not an evidence folder name (pr<N>-<sha8>); refusing" >&2; exit 2; }
bad=0
fail() { echo "FAIL: $*"; bad=1; }
# A folder made under the old rule (MAIN.txt or compare.txt: a run on clean main) is in flight: the shape rules below only
# warn for it; shas, a passing compare.txt and the banned files still fail.
legacy=0; { [ -f "$dir/MAIN.txt" ] || [ -f "$dir/compare.txt" ]; } && legacy=1
shape() { if [ "$legacy" = 1 ]; then echo "WARN (older folder): $*"; else fail "$*"; fi; }

if [ "$fix" = "--fix" ]; then
  find "$dir" \( -name app.log -o -name '*.log' -o -name results.json \) -type f -print -delete | sed 's/^/removed: /'
fi

if [ ! -f "$dir/HEAD.txt" ]; then fail "HEAD.txt is missing"; else
  sha=$(tr -d '[:space:]' < "$dir/HEAD.txt")
  [[ $sha =~ ^[0-9a-f]{40}$ ]] || fail "HEAD.txt must hold one full 40-character sha (has: ${sha:0:60})"
  [ "${sha:0:8}" = "$want" ] || fail "HEAD.txt starts ${sha:0:8} but the folder name says $want"
fi
for f in MAIN.txt BASE.txt; do
  [ -f "$dir/$f" ] || continue
  sha=$(tr -d '[:space:]' < "$dir/$f")
  [[ $sha =~ ^[0-9a-f]{40}$ ]] || fail "$f must hold one full 40-character sha (has: ${sha:0:60})"
done
[ -f "$dir/README.md" ] || shape "README.md is missing (scripts/qa-evidence-build.sh writes it)"

# Scenarios: needed unless the README says none were added or changed.
if grep -qs 'no scenario added or changed' "$dir/README.md"; then
  echo "note: no scenario added or changed, CI is the evidence"
else
  lines=0; [ -f "$dir/selected.list" ] && lines=$(grep -vc '^#\|^$' "$dir/selected.list" || true)
  hasreport=$(find "$dir" -type f \( -name report.md -o -name summary.md \) 2>/dev/null | head -1)
  if [ "$lines" = 0 ] && [ -z "$hasreport" ]; then
    shape "no scenario evidence: selected.list and report.md are missing (run scripts/qa-evidence-build.sh <PR>, or say 'no scenario added or changed' in README.md)"
  else
    for size in 1366x768 1920x1080; do
      found=$(find "$dir" -type f \( -name "*$size*" -o -name report.md -o -name summary.md \) 2>/dev/null | head -200 | while read -r f; do case $f in *"$size"*) echo y; break ;; *) grep -qs "$size" "$f" && { echo y; break; } ;; esac; done)
      if [ -z "$found" ] && [ -f "$dir/shots.tar.gz" ] && tar -tzf "$dir/shots.tar.gz" 2>/dev/null | grep -q -- "$size"; then found=y; fi
      [ -n "$found" ] || shape "nothing for $size in $dir (the scenarios run at both sizes)"
    done
    g=$(find "$dir" -type f -name gate.md 2>/dev/null | head -1)
    if [ -n "$g" ]; then grep -q 'exit code 0' "$g" || shape "gate.md does not say 'exit code 0' (the run failed or was edited)"; fi
  fi
fi

if [ -f "$dir/golden.txt" ]; then
  if grep -q 'all [0-9]* outputs match' "$dir/golden.txt"; then :
  elif grep -qi 'differs' "$dir/golden.txt"; then echo "WARN: golden.txt reports a difference; fine only when the PR has the golden-outputs-change label"
  else fail "golden.txt does not say 'all N outputs match' (or name the outputs that differ)"; fi
fi

if [ -f "$dir/compare.txt" ]; then
  head -1 "$dir/compare.txt" | grep -q '^compared [0-9]* runs on both sides' || fail "compare.txt does not start like qa-compare output ('compared N runs on both sides'); do not write or edit it by hand"
  tail -1 "$dir/compare.txt" | grep -q '^RESULT: PASS' || fail "compare.txt does not end with RESULT: PASS (last line: $(tail -1 "$dir/compare.txt" | cut -c1-80))"
fi

pngs=$(find "$dir" -type f -name '*.png' 2>/dev/null | wc -l)
[ "$pngs" -le 24 ] || shape "$pngs loose pictures (at most 24; the rest in shots.tar.gz): scripts/qa-evidence-build.sh --repack $dir"
entries=$(find "$dir" 2>/dev/null | wc -l)
[ "$entries" -le 200 ] || shape "$entries entries in the folder (the mount has a 50,000 entry limit): scripts/qa-evidence-build.sh --repack $dir"

junk=$(find "$dir" \( -name app.log -o -name '*.log' -o -name results.json \) -type f 2>/dev/null)
[ -z "$junk" ] || fail "banned files (run with --fix to delete): $(echo "$junk" | head -5 | tr '\n' ' ')"

[ "$bad" -eq 0 ] && echo "ok: $dir"
exit "$bad"
