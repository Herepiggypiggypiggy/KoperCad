#!/usr/bin/env bash
# Where did a renamed QA scenario go? (qa/scenarios/numbers-alias.txt, Restructure lane 7)
#   scripts/qa-alias.sh 09-safety-sheets     current name of an old scenario name (with or without .qa)
#   scripts/qa-alias.sh 09                   every old name that started with this number
set -euo pipefail
cd "$(dirname "$0")/.."
[ $# -eq 1 ] || { echo "usage: scripts/qa-alias.sh <old scenario name or number>" >&2; exit 2; }
q=${1%.qa}
grep -v '^#' qa/scenarios/numbers-alias.txt | awk -v q="$q" '{o=$1; sub(/\.qa$/,"",o); n=$2; sub(/\.qa$/,"",n); if (o==q || index(o,q"-")==1) print o " -> " n}' | grep . || { echo "$q was not renamed (still current, or unknown)"; exit 1; }
