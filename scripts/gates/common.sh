# Shared by the gate scripts (sourced, not run). Restructure gates G1 to G5 are defined in
# handoff/codebase-map/RESTRUCTURE-PLAN.md section 1; docs/testing/restructure-gates.md says how to read them.
#
# DRY_RUN=1 (or --dry-run) prints each command instead of running it.
# Every gate prints one last line "GATE Gn: PASS|FAIL|SKIPPED (reason)" and exits 0, 1, or 3 for skipped.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
DRY_RUN=${DRY_RUN:-0}
for a in "$@"; do [ "$a" = --dry-run ] && DRY_RUN=1; done

# run CMD...: echo it, and run it unless this is a dry run.
run() {
  echo "+ $*" >&2
  [ "$DRY_RUN" = 1 ] || "$@"
}

gate_skip() { echo "GATE $1: SKIPPED ($2)"; exit 3; }
gate_done() { echo "GATE $1: PASS"; }

# base_ref: the commit the PR started from (merge base with origin/main, or BASE_REF).
base_ref() {
  if [ -n "${BASE_REF:-}" ]; then git rev-parse "$BASE_REF"; return; fi
  git merge-base HEAD origin/main 2>/dev/null || git rev-parse HEAD~1
}
