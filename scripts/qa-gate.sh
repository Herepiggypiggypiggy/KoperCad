#!/usr/bin/env bash
# The restructure QA gate (G4, Restructure lane 7): runs the scenarios of qa/gates/<name>.list at
# 1366x768 and 1920x1080 through scripts/qa.sh and exits non-zero when any run fails.
#
#   scripts/qa-gate.sh [restructure] --out DIR   run the gate (default list: restructure)
#   scripts/qa-gate.sh --prove --out DIR          run the gate plus qa/gates/guard-must-fail.qa and
#                                                 require the run to FAIL (proves the gate bites)
#   scripts/qa-gate.sh --with-pending ...         also run <name>-pending.list (known red on main, see that file)
#   scripts/qa-gate.sh --list                     print the scenario files of the list
#   scripts/qa-gate.sh --select [--base REF [--head REF]] ...  the SELECTIVE gate: only the scenarios of the areas the change touches
#                                                 plus the core (scripts/qa-select.sh, docs/testing/selective-gate.md);
#                                                 writes selected.list to DIR. A run with nothing selected passes.
#   scripts/qa-gate.sh --list-file FILE ...       run exactly the scenarios of FILE (use DIR/selected.list of the head's run
#                                                 on clean main, so both sides run the same set; scripts/qa-compare.sh)
#
# DIR gets what scripts/qa.sh writes (report.md, summary.md, results.json) plus gate.md (git sha,
# totals, seconds) and timings.tsv (scenario file, slower of the two sizes in seconds). Put DIR on the
# project mount, not in the repository (docs/testing/qa-suite.md). Same environment as qa.sh:
# KOPERCAD_BIN_DIR, a virtual screen on Linux, Git Bash on Windows, no admin rights.
set -euo pipefail
cd "$(dirname "$0")/.."
name=restructure; out=""; prove=0; list=0; pending=0; select=0; base=""; head=""; listfile=""
while [ $# -gt 0 ]; do
  case $1 in
    --out) out=$2; shift 2 ;;
    --prove) prove=1; shift ;;
    --list) list=1; shift ;;
    --with-pending) pending=1; shift ;;
    --select) select=1; shift ;;
    --base) base=$2; shift 2 ;;
    --head) head=$2; shift 2 ;;
    --list-file) listfile=$2; shift 2 ;;
    -*) echo "qa-gate: unknown option $1" >&2; exit 2 ;;
    *) name=$1; shift ;;
  esac
done
file=qa/gates/$name.list
mode=full
if [ "$select" = 1 ]; then
  [ -z "$listfile" ] || { echo "qa-gate: --select and --list-file exclude each other" >&2; exit 2; }
  sel=()
  [ -z "$base" ] || sel+=(--base "$base")
  [ -z "$head" ] || sel+=(--head "$head")
  mode=$(scripts/qa-select.sh "${sel[@]}" --mode)
  listfile=$(mktemp)
  explainf=$(mktemp)
  scripts/qa-select.sh "${sel[@]}" --explain > "$listfile" 2> "$explainf"
  echo "qa-gate: selective gate, mode $mode, $(grep -c . "$listfile" || true) scenarios"
elif [ -n "$listfile" ]; then
  mode=list-file
  [ -f "$listfile" ] || { echo "qa-gate: no list file $listfile" >&2; exit 2; }
fi
if [ -n "$listfile" ]; then file=$listfile; else [ -f "$file" ] || { echo "qa-gate: no list $file" >&2; exit 2; }; fi
files=()
lists=("$file")
[ "$pending" = 1 ] && [ -z "$listfile" ] && [ -f "qa/gates/$name-pending.list" ] && lists+=("qa/gates/$name-pending.list")
while IFS= read -r l; do
  l=${l%$'\r'}
  case $l in ''|'#'*) continue ;; esac
  if [ ! -f "qa/scenarios/$l" ]; then
    # A list file comes from the head's run: a scenario the change adds is not on clean main. Skip it there, say so.
    if [ -n "$listfile" ] && [ "$mode" = list-file ]; then echo "qa-gate: $l is not in this checkout (added by the change?): skipped" >&2; continue; fi
    echo "qa-gate: $file names $l, which does not exist (renamed? see qa/scenarios/numbers-alias.txt)" >&2; exit 2
  fi
  files+=("qa/scenarios/$l")
done < <(cat "${lists[@]}")
if [ "$list" = 1 ]; then printf '%s\n' "${files[@]#qa/scenarios/}"; exit 0; fi
[ -n "$out" ] || { echo "qa-gate: --out DIR is required" >&2; exit 2; }
[ "$prove" = 1 ] && files+=(qa/gates/guard-must-fail.qa)
start=$(date +%s)
mkdir -p "$out"
[ -z "${explainf:-}" ] || sed 's/^qa-select: //' "$explainf" > "$out/selection.txt"
if [ -n "$listfile" ]; then { echo "# scenarios of this run ($mode); run the same file on clean main: scripts/qa-gate.sh --list-file THIS --out DIR2"; printf '%s\n' "${files[@]#qa/scenarios/}" | grep -v '^qa/gates/'; } > "$out/selected.list"; fi
if [ ${#files[@]} -eq 0 ]; then
  echo "qa-gate: nothing selected (only files that no scenario can notice changed): the gate passes with no runs"
  code=0
else
  set +e
  scripts/qa.sh run "${files[@]}" --out "$out"
  code=$?
  set -e
fi
secs=$(( $(date +%s) - start ))
sha=$(git rev-parse HEAD 2>/dev/null || echo unknown)
{
  if [ "$mode" = full ]; then echo "# Restructure gate: $name"; else echo "# Selective QA gate ($mode)"; fi
  echo
  echo "- source at git $sha"
  echo "- scenarios: ${#files[@]}, exit code $code, wall time ${secs} s"
  [ "$prove" = 1 ] && echo "- prove mode: the guard scenario is in the run, so a pass here is a gate defect"
} > "$out/gate.md"
if command -v python3 >/dev/null 2>&1 && [ -f "$out/results.json" ]; then
  python3 -I - "$out/results.json" > "$out/timings.tsv" <<'PY'
import json, sys
t = {}
for s in json.load(open(sys.argv[1]))["scenarios"]:
    t[s["name"] + ".qa"] = max(t.get(s["name"] + ".qa", 0), s.get("seconds", 0))
for k in sorted(t):
    print("%s\t%.0f" % (k, t[k]))
PY
fi
if [ "$prove" = 1 ]; then
  if [ "$code" -ne 0 ]; then echo "qa-gate: PROVED: the guard scenario made the gate fail (exit $code)"; exit 0; fi
  echo "qa-gate: NOT PROVED: the gate passed with the guard scenario in it" >&2; exit 1
fi
exit "$code"
