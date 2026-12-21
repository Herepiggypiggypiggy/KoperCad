#!/usr/bin/env bash
# The G5 base for the nightly run of .github/workflows/restructure-gate.yml.
#
# Old rule: the head of the last SUCCESSFUL scheduled run. One red night then pinned the base for good: every
# output change merged afterwards, labelled `golden-outputs-change` or not, kept the gate red (it was red every
# night from 2026-12-11, base b98024db of 12-10, although the changes were announced on their pull requests).
#
# Rule now: the base is the head of the previous scheduled run, whatever its result, so a night only judges the
# commits merged since the night before. An output file may change in that window only when a pull request merged
# in it carries the label `golden-outputs-change` AND names that file in its description line
# `Golden outputs changed: <file>, reason: <why>`. Any other changed output still fails, so an unrelated change
# cannot ride along on someone else's announcement.
#
#   scripts/gates/nightly-g5-base.sh      prints BASE_REF=<sha> and NIGHTLY_G5_FILES=<announced files> (append to $GITHUB_ENV)
#   scripts/gates/nightly-g5-base.sh --files-from-body    reads PR descriptions on stdin, prints the announced file names
# Needs gh with GH_TOKEN, GITHUB_REPOSITORY and GITHUB_RUN_ID (CI sets them) and a full-history checkout.
set -euo pipefail
announced_files() { # PR descriptions on stdin -> one announced output file per line
  sed -n 's/^[[:space:]]*[Gg]olden [Oo]utputs changed:[[:space:]]*\(.*\)$/\1/p' | sed 's/,[[:space:]]*[Rr]eason:.*$//' \
    | tr ', ' '\n\n' | { grep -v '^$' || true; } | tr -d '\r' | sort -u
}
if [ "${1:-}" = --files-from-body ]; then announced_files; exit 0; fi
repo=${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}
run=${GITHUB_RUN_ID:-0}
prev=$(gh api "repos/$repo/actions/workflows/restructure-gate.yml/runs?event=schedule&status=completed&per_page=10" \
  --jq "[.workflow_runs[] | select(.id != $run and .conclusion != \"cancelled\")][0].head_sha // empty" || true)
if [ -z "$prev" ] || ! git cat-file -e "$prev^{commit}" 2>/dev/null; then prev=$(git rev-parse HEAD~1); fi
files=""; labelled=""
for n in $(git log --format=%s "$prev..HEAD" | sed -n 's/.*(#\([0-9][0-9]*\))$/\1/p'); do
  if gh api "repos/$repo/issues/$n/labels" --jq '.[].name' 2>/dev/null | grep -qx 'golden-outputs-change'; then
    labelled="$labelled #$n"
    files="$files $(gh api "repos/$repo/pulls/$n" --jq '.body // ""' 2>/dev/null | announced_files | tr '\n' ' ')"
  fi
done
echo "G5 base for the nightly run: $prev ($(git rev-list --count "$prev..HEAD") commits since)" >&2
files=$(printf '%s\n' $files | sort -u | tr '\n' ' ' | sed 's/ $//')
if [ -n "$files" ]; then echo "Pull requests with the label golden-outputs-change in this window:$labelled; announced outputs: $files (only these may change)" >&2
else echo "No pull request in this window announces an output change: any output change fails" >&2; fi
echo "BASE_REF=$prev"
echo "NIGHTLY_G5_FILES=$files"
