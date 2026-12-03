#!/usr/bin/env bash
# Gate G4, QA gate: the restructure subset of the QA scenarios (qa/gates/restructure.list) at 1366x768 and 1920x1080, passing on every one. Evidence goes to a folder outside the repository.
# The work is done by scripts/qa-gate.sh (restructure lane 7: list, timings, gate.md with the commit sha, --prove); this is the one entry point and passes its options through.
#
#   scripts/gates/g4-qa-gate.sh [--dry-run] --out /mnt/project-files/qa/<name> [--prove] [--with-pending]
#
# Needs a screen (Xvfb on Linux, see scripts/qa.sh for the package list); about 40 minutes. Compare with a run on clean main and name that sha in the report. CI runs it too: .github/workflows/restructure-gate.yml, label `restructure-gate`.
source "$(dirname "$0")/common.sh"
[ -x scripts/qa-gate.sh ] || gate_skip G4 "scripts/qa-gate.sh is not in this checkout"
args=(); for a in "$@"; do [ "$a" = --dry-run ] || args+=("$a"); done
[ ${#args[@]} -gt 0 ] || { echo "g4-qa-gate.sh: --out FOLDER is required (a folder outside the repository)" >&2; exit 2; }
run scripts/qa-gate.sh "${args[@]}" || { echo "GATE G4: FAIL"; exit 1; }
gate_done G4
