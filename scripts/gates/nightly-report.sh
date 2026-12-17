#!/usr/bin/env bash
# Turns a red nightly gate into a tracker row: a GitHub issue that names the failing scenarios and the pull
# requests merged since the last green run, so a red night is chased the next morning and not found by accident.
#
#   scripts/gates/nightly-report.sh --results DIR --head SHA [--prev SHA] [--repo OWNER/NAME] [--dry-run]
#
# DIR is the gate output (results.json, gate.md). --prev is the commit of the last green run; without it the
# suspects are the last 24 hours of main. Needs python3, git and (not with --dry-run) gh with GH_TOKEN
# (`issues: write` in the workflow). One open issue per night; a second red run the same night adds a comment.
# Called by .github/workflows/restructure-gate.yml; run it by hand with --dry-run to see the text.
set -euo pipefail
res=""; head=""; prev=""; repo="${GITHUB_REPOSITORY:-}"; dry=0
while [ $# -gt 0 ]; do
  case $1 in
    --results) res=$2; shift 2 ;;
    --head) head=$2; shift 2 ;;
    --prev) prev=$2; shift 2 ;;
    --repo) repo=$2; shift 2 ;;
    --dry-run) dry=1; shift ;;
    *) echo "nightly-report: unknown option $1" >&2; exit 2 ;;
  esac
done
[ -n "$head" ] || { echo "nightly-report: --head SHA is required" >&2; exit 2; }
command -v python3 >/dev/null || { echo "nightly-report: python3 is needed" >&2; exit 2; }

# Pull requests merged since the last green run: the "(#N)" at the end of each squash commit title.
if [ -n "$prev" ] && git cat-file -e "$prev^{commit}" 2>/dev/null; then range="$prev..$head"; since="since the last green run ${prev:0:8}"
else range="--since=24.hours.ago $head"; since="in the last 24 hours (no green run found)"; fi
# shellcheck disable=SC2086
suspects=$(git log --format='%h %s' $range 2>/dev/null | grep -oE '^[0-9a-f]+ .*\(#[0-9]+\)$' | sed -E 's/^([0-9a-f]+) (.*) \(#([0-9]+)\)$/- #\3 \2 (\1)/' || true)

failed=""
if [ -f "$res/results.json" ]; then
  failed=$(python3 -I - "$res/results.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
fid = {f["id"]: f for f in d.get("findings", [])}
rows = {}
for s in d["scenarios"]:
    bad = s["status"] != "pass"
    sev = [fid[i] for i in s.get("findings", []) if i in fid and fid[i].get("severity", "S9") in ("S1", "S2", "S3")]
    if bad or sev:
        r = rows.setdefault(s["name"], [])
        why = "run " + s["status"] if bad else "; ".join("%s %s" % (f["severity"], f.get("title", "")) for f in sev[:2])
        r.append("%s: %s" % (s["size"], why))
for n in sorted(rows):
    print("- `%s.qa`  %s" % (n, " | ".join(rows[n])))
PY
)
fi
[ -n "$failed" ] || failed="- (no results.json in the artifact: the job failed before or outside the scenarios; open the run log)"
day=$(date -u +%F)
title="Nightly gate red $day (${head:0:8})"
run_url="${GITHUB_SERVER_URL:-https://github.com}/$repo/actions/runs/${GITHUB_RUN_ID:-0}"
body=$(cat <<TXT
The nightly gate on main failed at \`$head\`.

**Failing scenarios** (a scenario is listed once, per window size):
$failed

**Pull requests merged $since** (the suspects, newest first):
${suspects:-- none found in that range}

Run: $run_url (artifact \`restructure-gate-qa\`: gate.md, report.md, results.json, kept 14 days).

What to do: find the scenario's area, look at the suspect pull requests that touch it, fix the bug, and if the
selective map did not know the area, fix the rule in \`qa/gates/selective.map\` in the same pull request
(docs/testing/selective-gate.md). Close this issue when a nightly run is green again.
TXT
)
if [ "$dry" = 1 ]; then printf '%s\n\n%s\n' "$title" "$body"; exit 0; fi
[ -n "$repo" ] || { echo "nightly-report: --repo or GITHUB_REPOSITORY is required" >&2; exit 2; }
# The same night twice: comment on the open issue instead of opening a second one.
existing=$(gh api "repos/$repo/issues?state=open&per_page=100" --jq "[.[] | select(.pull_request == null) | select(.title | startswith(\"Nightly gate red $day\"))][0].number // empty")
if [ -n "$existing" ]; then
  gh api -X POST "repos/$repo/issues/$existing/comments" -f body="Red again at \`$head\`.

$body" >/dev/null
  echo "nightly-report: commented on #$existing"
else
  n=$(gh api -X POST "repos/$repo/issues" -f title="$title" -f body="$body" --jq .number)
  echo "nightly-report: opened #$n"
fi
