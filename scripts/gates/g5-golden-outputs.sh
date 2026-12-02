#!/usr/bin/env bash
# Gate G5, golden outputs: kopercad-cli on the example project, hashes of every deterministic export
# (wire list, BOM, device list, check results, command table, keymap). The script that does it is
# scripts/golden-outputs.sh (restructure lane 7); this is the one entry point.
#
#   scripts/gates/g5-golden-outputs.sh [--dry-run] [ARGS for golden-outputs.sh]
source "$(dirname "$0")/common.sh"
[ -x scripts/golden-outputs.sh ] || gate_skip G5 "scripts/golden-outputs.sh is not in this checkout yet (lane 7)"
args=(); for a in "$@"; do [ "$a" = --dry-run ] || args+=("$a"); done
run scripts/golden-outputs.sh "${args[@]}"
gate_done G5
