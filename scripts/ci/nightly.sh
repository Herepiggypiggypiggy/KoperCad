#!/usr/bin/env bash
# The nightly runs on main are started by hand (workflow_dispatch) at 21:05 UTC, because GitHub starts its schedules
# hours late. The schedule (22:00 UTC and later) is only the fallback for a night nobody started.
#
#   scripts/ci/nightly.sh tonight WORKFLOW          run=false when a run was already started by hand since 21:00 UTC;
#                                                   run=true when GitHub cannot be asked (better twice than never)
#   scripts/ci/nightly.sh previous WORKFLOW STATUS  head of the newest earlier main run that really ran something
#                                                   (STATUS: success or completed); a fallback that skipped itself
#                                                   ends as "success" and does not count
# Needs gh with GH_TOKEN (`actions: read`) and GITHUB_REPOSITORY; GITHUB_RUN_ID is left out when set.
set -euo pipefail
repo=${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}
runs() { gh api "repos/$repo/actions/workflows/$1/runs?branch=main&per_page=30${2:-}" --jq "$3"; }
case "${1:-}" in
  tonight)
    since=$(date -u -d "@$(($(date -u -d "${NOW:-now}" +%s) - 75600))" +%Y-%m-%dT21:00:00Z)   # NOW: for tests
    n=$(runs "$2" "&event=workflow_dispatch" "[.workflow_runs[] | select(.created_at >= \"$since\" and .conclusion != \"cancelled\")] | length") || n=unknown
    if [[ $n =~ ^[1-9][0-9]*$ ]]; then echo run=false; else echo run=true; fi
    echo "Runs of $2 started by hand since $since: $n" >&2 ;;
  previous)
    # not a pipe into the loop: stopping at the first hit must not fail the script
    list=$(runs "$2" "&status=$3" ".workflow_runs[] | select(.event != \"pull_request\" and .id != ${GITHUB_RUN_ID:-0} and .conclusion != \"cancelled\") | \"\(.id) \(.head_sha)\"")
    while read -r id sha; do
      [ -n "$id" ] || continue
      ran=$(gh api "repos/$repo/actions/runs/$id/jobs?per_page=100" --jq '[.jobs[] | select(.name != "night" and .name != "gate" and (.conclusion == "success" or .conclusion == "failure"))] | length')
      if [ "$ran" != 0 ]; then echo "$sha"; break; fi
    done <<< "$list" ;;
  *) echo "usage: nightly.sh tonight WORKFLOW | previous WORKFLOW success|completed" >&2; exit 2 ;;
esac
