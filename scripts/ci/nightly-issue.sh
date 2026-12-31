#!/usr/bin/env bash
# Opens (or updates) the tracker row for a red nightly run: a GitHub issue "<title> <date> (<sha8>)" that names the
# failing jobs, the pull requests merged since the last green nightly run and the run link.
#
#   scripts/ci/nightly-issue.sh --workflow ci.yml --title "Nightly CI red" --run RUN_ID --head SHA [--dry-run]
#
# Needs gh with GH_TOKEN (`issues: write`, `actions: read`) and git history (fetch-depth 0). One open issue per
# night and workflow; a second red run the same night comments on it. --dry-run prints the text and opens nothing
# (it still needs GH_TOKEN to read the run). Used by ci.yml and perf.yml.
set -euo pipefail
wf=""; title=""; run=""; head=""; dry=0; repo="${GITHUB_REPOSITORY:-}"
while [ $# -gt 0 ]; do
  case $1 in
    --workflow) wf=$2; shift 2 ;; --title) title=$2; shift 2 ;; --run) run=$2; shift 2 ;;
    --head) head=$2; shift 2 ;; --repo) repo=$2; shift 2 ;; --dry-run) dry=1; shift ;;
    *) echo "nightly-issue: unknown option $1" >&2; exit 2 ;;
  esac
done
[ -n "$wf" ] && [ -n "$title" ] && [ -n "$run" ] && [ -n "$head" ] && [ -n "$repo" ] || { echo "nightly-issue: --workflow, --title, --run, --head (and GITHUB_REPOSITORY or --repo) are required" >&2; exit 2; }
failed=$(gh api --paginate "repos/$repo/actions/runs/$run/jobs?per_page=100" --jq '.jobs[] | select(.conclusion == "failure" or .conclusion == "cancelled" or .conclusion == "timed_out") | "- " + .name + " (" + .conclusion + ", " + .html_url + ")"' || true)
[ -n "$failed" ] || failed="- (no failed job found; open the run)"
prev=$(gh api "repos/$repo/actions/workflows/$wf/runs?branch=main&event=schedule&status=success&per_page=1" --jq '.workflow_runs[0].head_sha // empty' || true)
if [ -n "$prev" ] && git cat-file -e "$prev^{commit}" 2>/dev/null; then range="$prev..$head"; since="since the last green nightly run ${prev:0:8}"
else range="--since=24.hours.ago $head"; since="in the last 24 hours (no green nightly run found)"; fi
# shellcheck disable=SC2086
suspects=$(git log --format='%h %s' $range 2>/dev/null | grep -oE '^[0-9a-f]+ .*\(#[0-9]+\)$' | sed -E 's/^([0-9a-f]+) (.*) \(#([0-9]+)\)$/- #\3 \2 (\1)/' || true)
# GitHub refuses an issue text over 65,536 characters (HTTP 422: no issue on 29 and 30 December 2026). The newest
# suspects are kept; the range in the text gives the rest.
if [ "${#suspects}" -gt 55000 ]; then
  total=$(printf '%s\n' "$suspects" | wc -l)
  suspects=$(printf '%s' "${suspects:0:55000}" | sed '$d')
  suspects="$suspects
- ... $((total - $(printf '%s\n' "$suspects" | wc -l))) older ones left out: git log $range"
fi
day=$(date -u +%F)
ititle="$title $day (${head:0:8})"
body="The $wf run $run failed on main at \`$head\`.

**Failing jobs**
$failed

**Pull requests merged $since** (the suspects, newest first)
${suspects:-- none found in that range}

Run: ${GITHUB_SERVER_URL:-https://github.com}/$repo/actions/runs/$run

Find the failing test or lint in the run (a job marked cancelled hit its time limit), check the suspect pull requests that touch it, and fix it in a pull request that names this issue. A pull request only ran the tests it added or changed (docs/testing/ci-tiers.md), so a break that shows only here is expected now and then. Close this issue when the next nightly run is green."
if [ "$dry" = 1 ]; then printf '%s\n\n%s\n' "$ititle" "$body"; exit 0; fi
existing=$(gh api "repos/$repo/issues?state=open&per_page=100" --jq "[.[] | select(.pull_request == null) | select(.title | startswith(\"$title $day\"))][0].number // empty")
if [ -n "$existing" ]; then
  gh api -X POST "repos/$repo/issues/$existing/comments" -f body="Red again (run $run).

$body" >/dev/null; echo "nightly-issue: commented on #$existing"
else
  n=$(gh api -X POST "repos/$repo/issues" -f title="$ititle" -f body="$body" --jq .number); echo "nightly-issue: opened #$n"
fi
