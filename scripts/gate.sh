#!/usr/bin/env bash
# Restructure gates G1 to G5 (plan: handoff/codebase-map/RESTRUCTURE-PLAN.md section 1).
#
#   scripts/gate.sh g1|g2|g3|g4|g5 [ARGS]     one gate (ARGS go to scripts/gates/gN-*.sh)
#   scripts/gate.sh all [--dry-run]           G1, G2, G3, G5 in order (G4 needs --out, run it by hand)
#   scripts/gate.sh list                      what each gate runs
#
# Exit 0 pass, 1 fail, 3 skipped (the script behind the gate is not in this checkout). `all` stops
# at the first FAIL, reports skips, and ends with one summary line per gate.
set -uo pipefail
cd "$(dirname "$0")/.."
g=scripts/gates
case ${1:-list} in
  g1) shift; exec $g/g1-build-lint.sh "$@" ;;
  g2) shift; exec $g/g2-tests.sh "$@" ;;
  g3) shift; exec $g/g3-public-items.sh "$@" ;;
  g4) shift; exec $g/g4-qa-gate.sh "$@" ;;
  g5) shift; exec $g/g5-golden-outputs.sh "$@" ;;
  all)
    shift; rc=0; summary=()
    for n in g1-build-lint g2-tests g3-public-items g5-golden-outputs; do
      "$g/$n.sh" "$@"; r=$?
      summary+=("$n: $([ $r = 0 ] && echo PASS || { [ $r = 3 ] && echo SKIPPED || echo FAIL; })")
      [ $r = 0 ] || [ $r = 3 ] || { rc=1; break; }
    done
    echo "--"; printf '%s\n' "${summary[@]}"; exit $rc ;;
  list) sed -n 's/^# Gate \(G[0-9]\), \([^:]*\): \(.*\)/\1 \2: \3/p' $g/g*.sh | head -20 ;;
  *) echo "usage: scripts/gate.sh g1|g2|g3|g4|g5|all|list" >&2; exit 2 ;;
esac
