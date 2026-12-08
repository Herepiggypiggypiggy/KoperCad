#!/usr/bin/env bash
# Compares two QA runs (the folders scripts/qa-gate.sh wrote): the head's and clean main's, over the scenarios
# both ran. Prints sorted findings and failures, and what is NEW on the head, what is FIXED, what is the SAME.
# Exit 0 when the head has nothing new (same or fewer findings and failures), 1 when it has, 2 usage.
#
#   scripts/qa-compare.sh HEAD_DIR MAIN_DIR [--all]
#
# Typical use (selective gate, docs/testing/selective-gate.md):
#   scripts/qa-gate.sh --select --out /mnt/project-files/qa/pr<N>-<sha8>/head      # on the PR head
#   scripts/qa-gate.sh --list-file <that dir>/selected.list --out .../main          # on clean main, same scenarios
#   scripts/qa-compare.sh .../head .../main
# S4 notes ("may overlap, check the picture") are listed but never make the compare fail; S1 to S3 and failed runs do.
set -euo pipefail
[ $# -ge 2 ] || { sed -n '2,12p' "$0" >&2; exit 2; }
head=$1; main=$2; all=0; [ "${3:-}" = --all ] && all=1
for d in "$head" "$main"; do [ -f "$d/results.json" ] || { echo "qa-compare: no results.json in $d" >&2; exit 2; }; done
command -v python3 >/dev/null || { echo "qa-compare: python3 is needed" >&2; exit 2; }
python3 -I - "$head/results.json" "$main/results.json" "$all" <<'PY'
import json, sys
def load(p):
    d = json.load(open(p))
    out = {}
    for s in d["scenarios"]:
        key = (s["name"], s["size"])
        items = set()
        if s["status"] != "pass":
            items.add(("FAILED", "run " + s["status"], ""))
        fid = {f["id"]: f for f in d.get("findings", [])}
        for i in s.get("findings", []):
            f = fid.get(i, {})
            items.add((f.get("severity", "S?"), f.get("title", i), f.get("kind", "")))
        out[key] = items
    return out
h, m = load(sys.argv[1]), load(sys.argv[2])
show_all = sys.argv[3] == "1"
both = sorted(set(h) & set(m))
only_h = sorted(set(h) - set(m)); only_m = sorted(set(m) - set(h))
new, fixed, same = [], [], []
for k in both:
    for it in sorted(h[k] - m[k]): new.append((k, it))
    for it in sorted(m[k] - h[k]): fixed.append((k, it))
    for it in sorted(h[k] & m[k]): same.append((k, it))
def blocking(it): return it[0] in ("FAILED", "S1", "S2", "S3")
def fmt(k, it): return "%-60s %-10s %-6s %s" % (k[0], k[1], it[0], it[1][:110])
print("compared %d runs on both sides; head only: %d, main only: %d" % (len(both), len(only_h), len(only_m)))
for title, rows in (("NEW on the head", new), ("FIXED on the head", fixed), ("SAME on both", same)):
    if rows and (title != "SAME on both" or show_all): print("\n%s (%d):" % (title, len(rows)))
    elif rows: print("\n%s: %d (use --all to list)" % (title, len(rows)))
    if title != "SAME on both" or show_all:
        for k, it in rows: print("  " + fmt(k, it))
if only_h: print("\nRan on the head only (not compared): " + ", ".join("%s@%s" % k for k in only_h[:10]))
bad = [(k, it) for k, it in new if blocking(it)]
print("\nRESULT: %s" % ("FAIL: %d new finding(s) or failed run(s) on the head" % len(bad) if bad else "PASS: nothing new on the head"))
sys.exit(1 if bad else 0)
PY
