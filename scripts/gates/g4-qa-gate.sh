#!/usr/bin/env bash
# Gate G4, QA gate: the restructure subset of the QA scenarios (qa/gates/restructure.list, lane 7)
# at 1366x768 and 1920x1080. Evidence goes to the project mount, never into qa/ (see qa/README.md).
#
#   scripts/gates/g4-qa-gate.sh [--dry-run] --out /mnt/project-files/qa/<name>
#
# Needs a screen (Xvfb on Linux, see scripts/qa.sh for the package list). Compare the result with
# a run on clean main and name that sha in the report.
source "$(dirname "$0")/common.sh"
list=qa/gates/restructure.list
[ -f "$list" ] || gate_skip G4 "$list is not in this checkout yet (lane 7); the interim subset is scenarios 01 to 08, 20 and 30"
out=""
while [ $# -gt 0 ]; do
  case $1 in --out) out=${2:?--out needs a folder}; shift ;; --dry-run) ;; *) echo "unknown option $1" >&2; exit 2 ;; esac
  shift
done
[ -n "$out" ] || { echo "g4-qa-gate.sh: --out FOLDER is required (a folder on the project mount)" >&2; exit 2; }
# One scenario name per line, '#' comments allowed; qa.sh --only matches a name or title.
rc=0
for size in 1366x768 1920x1080; do
  while IFS= read -r name; do
    run scripts/qa.sh run --only "$name" --size "$size" --out "$out/$size/$name" || rc=1
  done < <(sed -e 's/#.*//' -e 's/[[:space:]]*$//' "$list" | grep -v '^$')
done
[ "$rc" = 0 ] || { echo "GATE G4: FAIL"; exit 1; }
gate_done G4
