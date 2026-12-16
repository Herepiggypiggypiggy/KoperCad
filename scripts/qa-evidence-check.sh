#!/usr/bin/env bash
# Check a QA evidence folder before sending the pull request to review.
#
#   scripts/qa-evidence-check.sh /mnt/project-files/qa/pr<N>-<sha8> [--fix]
#
# Reviewers send a pull request back for the same few mistakes; this finds them locally:
#   - HEAD.txt and MAIN.txt hold a full 40-character sha, and HEAD.txt starts with the folder's sha8
#   - compare.txt is real scripts/qa-compare.sh output (first line "compared N runs on both sides",
#     last line "RESULT: PASS...") and not a hand-written note
#   - golden.txt exists and says every output matches ("all N outputs match")
#   - both window sizes (1366x768 and 1920x1080) appear in the head and main results
#   - no app.log, *.log or results.json left in the folder (the mount has a 50,000 entry limit and
#     these hold paths and names that must not be published)
# --fix deletes the banned files (app.log, *.log, results.json) and then checks again; it only runs on
# a folder named pr<N>-<sha8>. A golden.txt that lists differing outputs is a warning (PRs with the
# golden-outputs-change label), not a failure.
# Exit 0 when the folder is clean, 1 otherwise. Needs only bash and find.
set -u
dir=${1:-}; fix=${2:-}
[ -d "$dir" ] || { echo "usage: $0 <evidence folder> [--fix]" >&2; exit 2; }
# Only evidence folders: pr<N>-<sha8> (so a typo or "/" can never reach the --fix deletion).
base=$(basename "$(cd "$dir" && pwd)"); want=${base##*-}
[[ $base =~ ^pr[0-9]+-[0-9a-f]{8}$ ]] || { echo "qa-evidence-check: '$base' is not an evidence folder name (pr<N>-<sha8>); refusing" >&2; exit 2; }
bad=0
fail() { echo "FAIL: $*"; bad=1; }

if [ "$fix" = "--fix" ]; then
  find "$dir" \( -name app.log -o -name '*.log' -o -name results.json \) -type f -print -delete | sed 's/^/removed: /'
fi

for f in HEAD.txt MAIN.txt; do
  if [ ! -f "$dir/$f" ]; then fail "$f is missing"; continue; fi
  sha=$(tr -d '[:space:]' < "$dir/$f")
  [[ $sha =~ ^[0-9a-f]{40}$ ]] || fail "$f must hold one full 40-character sha (has: ${sha:0:60})"
  if [ "$f" = HEAD.txt ] && [ "${sha:0:8}" != "$want" ]; then fail "HEAD.txt starts ${sha:0:8} but the folder name says $want"; fi
done

if [ ! -f "$dir/compare.txt" ]; then
  fail "compare.txt is missing (run scripts/qa-compare.sh head main > compare.txt)"
else
  head -1 "$dir/compare.txt" | grep -q '^compared [0-9]* runs on both sides' || fail "compare.txt does not start like qa-compare output ('compared N runs on both sides'); do not write or edit it by hand"
  tail -1 "$dir/compare.txt" | grep -q '^RESULT: PASS' || fail "compare.txt does not end with RESULT: PASS (last line: $(tail -1 "$dir/compare.txt" | cut -c1-80))"
fi

if [ ! -f "$dir/golden.txt" ]; then
  fail "golden.txt is missing (scripts/golden-outputs check against the base)"
else
  if grep -q 'all [0-9]* outputs match' "$dir/golden.txt"; then :
  elif grep -qi 'differs' "$dir/golden.txt"; then echo "WARN: golden.txt reports a difference; fine only when the PR has the golden-outputs-change label"
  else fail "golden.txt does not say 'all N outputs match' (or name the outputs that differ)"; fi
fi

for size in 1366x768 1920x1080; do
  found=$(find "$dir" -type f \( -name "*$size*" -o -name report.md -o -name summary.md \) 2>/dev/null | head -200 | while read -r f; do case $f in *"$size"*) echo y; break ;; *) grep -qs "$size" "$f" && { echo y; break; } ;; esac; done)
  [ -n "$found" ] || fail "nothing for $size in $dir (the gate runs both sizes)"
done

junk=$(find "$dir" \( -name app.log -o -name '*.log' -o -name results.json \) -type f 2>/dev/null)
[ -z "$junk" ] || fail "banned files (run with --fix to delete): $(echo "$junk" | head -5 | tr '\n' ' ')"

[ "$bad" -eq 0 ] && echo "ok: $dir"
exit "$bad"
