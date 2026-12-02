#!/usr/bin/env bash
# Gate G5, golden outputs: kopercad-cli on the example project; every deterministic export (wire list, BOM, device list, check results, command table, keymap) must hash as in qa/gates/golden-outputs.sha256. Fails on any difference.
# The work is done by scripts/golden-outputs.sh (restructure lane 7); this runs it with --check, never without.
#
#   scripts/gates/g5-golden-outputs.sh [--dry-run] [--keep DIR]
#
# A PR that is meant to change an output updates the baseline itself with scripts/golden-outputs.sh --update and says so.
source "$(dirname "$0")/common.sh"
[ -x scripts/golden-outputs.sh ] || gate_skip G5 "scripts/golden-outputs.sh is not in this checkout yet (lane 7)"
[ -f qa/gates/golden-outputs.sha256 ] || { echo "GATE G5: FAIL (qa/gates/golden-outputs.sha256 is missing; a check against nothing proves nothing)"; exit 1; }
args=(); for a in "$@"; do [ "$a" = --dry-run ] || args+=("$a"); done
run scripts/golden-outputs.sh --check "${args[@]}" || { echo "GATE G5: FAIL"; exit 1; }
gate_done G5
