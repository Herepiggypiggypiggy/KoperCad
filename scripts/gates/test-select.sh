#!/usr/bin/env bash
# Tests of the selective QA gate's selector (scripts/qa-select.sh): the map is consistent, docs and tests
# select nothing, shared files select everything, an unknown file selects everything (the safe default), and
# the real change of PR 2594 (bottom tool bar; qa/gates/select-cases/pr2594-bottom-tool-bar.files, the scenario files
# left out) selects the two scenarios that the full gate failed on, 9202 and 2032, through the area map alone.
#   scripts/gates/test-select.sh
cd "$(dirname "$0")/../.."
fails=0
ok()  { echo "ok: $1"; }
bad() { echo "NOT OK: $1"; fails=$((fails + 1)); }
sel() { printf '%s\n' "$@" | scripts/qa-select.sh --files -; }
mode() { printf '%s\n' "$@" | scripts/qa-select.sh --files - --mode; }

scripts/qa-select.sh --check >/dev/null && ok "map, core and extras are consistent" || bad "qa-select --check fails"
[ "$(mode docs/ROADMAP.md handoff/x/PROGRESS.md)" = none ] && [ -z "$(sel docs/ROADMAP.md)" ] && ok "docs only select nothing" || bad "docs only must select nothing"
[ "$(mode crates/novo-app/src/app/standards/tests/wrap.rs)" = none ] && ok "a test file selects nothing" || bad "a test file must select nothing"
for f in crates/novo-core/src/lib.rs crates/novo-theme/src/tokens.rs Cargo.lock scripts/qa.sh crates/novo-cli/src/qa.rs; do
  [ "$(mode "$f")" = full ] && ok "$f runs the full gate" || bad "$f must run the full gate"
done
[ "$(mode crates/novo-app/src/app/never_heard_of_it.rs)" = full ] && ok "an unknown file runs the full gate" || bad "an unknown file must run the full gate"
full=$(grep -v -E '^\s*(#|$)' qa/gates/restructure.list | wc -l)
[ "$(sel crates/novo-core/src/lib.rs | wc -l)" = "$full" ] && ok "full is the whole restructure list" || bad "full must be the whole restructure list"
# the core is always in a selective run
for c in $(grep -v -E '^\s*(#|$)' qa/gates/core.list); do sel crates/novo-app/src/app/heat/mod.rs | grep -qx "$c" || bad "core scenario $c missing from a selective run"; done
sel crates/novo-app/src/app/heat/mod.rs | grep -q '^30-heat-cabinet.qa$' && ok "a heat file selects the heat scenarios" || bad "a heat file must select 30-heat-cabinet"
sel crates/novo-app/src/app/heat/mod.rs | grep -q '^1132-docked' && bad "a heat file must not select docking scenarios" || ok "a heat file leaves the docking scenarios out"
# a fixture selects the scenarios that name it
fx=$(grep -l -F 'qa/fixtures/' qa/scenarios/*.qa | head -1); fxp=$(grep -o -h 'qa/fixtures/[A-Za-z0-9_.-]*' "$fx" | head -1)
if [ -n "$fxp" ]; then sel "$fxp" | grep -qx "$(basename "$fx")" && ok "fixture $fxp selects $(basename "$fx")" || bad "fixture $fxp must select $(basename "$fx")"; fi
# PR 2594, the case that started this
out=$(scripts/qa-select.sh --files qa/gates/select-cases/pr2594-bottom-tool-bar.files)
for c in 9202-terminals-toolbar-one-row.qa 2032-devices-drawer-tick-location-wide.qa; do
  grep -qx "$c" <<< "$out" && ok "PR 2594 change selects $c" || bad "PR 2594 change must select $c"
done
[ "$(sel docs/manual/anything.md | grep -c '^80-manual-help.qa$')" = 1 ] && ok "an embedded manual page selects the Help scenarios" || bad "docs/manual must select the Help scenarios"
# a changed scenario always runs
printf '%s\n' qa/scenarios/01-start-and-example.qa crates/novo-app/src/app/heat/mod.rs | scripts/qa-select.sh --files - | grep -qx 01-start-and-example.qa && ok "a changed scenario runs" || bad "a changed scenario must run"
[ "$fails" = 0 ] && echo "select tests: ok" || { echo "select tests: $fails FAILED"; exit 1; }
