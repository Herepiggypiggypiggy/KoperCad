#!/usr/bin/env bash
# Gate G2, tests: `cargo test` for every crate the branch changed and every workspace crate that
# depends on one of them, then the pass, fail and ignored counts to compare before and after.
#
#   scripts/gates/g2-tests.sh [--dry-run] [--workspace] [--list] [CRATE...]
#
#   (no args)    crates under crates/ changed since the merge base with origin/main (BASE_REF
#                overrides), plus their dependants; a change outside crates/ tests the workspace
#   CRATE...     these crates plus their dependants instead of the diff
#   --workspace  cargo test --workspace (the run required once before READY)
#   --list       print the crates it would test and stop
#
# novo-cfd is skipped on the workspace run as in CI (minutes per test; ci.yml runs it in shards)
# unless it is named. The counts line is `TESTS passed=N failed=N ignored=N`; a restructure PR
# shows the line from clean main and from its head and the numbers must match.
source "$(dirname "$0")/common.sh"
all=0 list=0 crates=()
for a in "$@"; do
  case $a in --dry-run) ;; --workspace) all=1 ;; --list) list=1 ;; -*) echo "unknown option $a" >&2; exit 2 ;; *) crates+=("$a") ;; esac
done

if [ "$all" = 0 ] && [ ${#crates[@]} -eq 0 ]; then
  base=$(base_ref)
  while IFS= read -r f; do
    case $f in
      crates/*) crates+=("$(echo "$f" | cut -d/ -f2)") ;;
      handoff/* | docs/* | *.md) ;;      # no test reads these (same rule as windows-pr.yml)
      *) all=1 ;;
    esac
  done < <(git diff --name-only "$base" HEAD; git diff --name-only HEAD; git ls-files --others --exclude-standard)
fi

if [ "$all" = 0 ] && [ ${#crates[@]} -gt 0 ]; then
  # Add the dependants (normal, dev and build edges) among the workspace crates.
  meta=$(cargo metadata --format-version 1 --no-deps) || { echo "GATE G2: FAIL (cargo metadata failed)"; exit 1; }
  deps=$(printf '%s' "$meta" | python3 -I -c '
import json, sys
meta = json.load(sys.stdin)
names = {p["name"] for p in meta["packages"]}
deps = {p["name"]: {d["name"] for d in p["dependencies"] if d["name"] in names} for p in meta["packages"]}
want = set(sys.argv[1:])
unknown = want - names
if unknown:
    sys.exit("not a workspace crate: " + ", ".join(sorted(unknown)))
changed = True
while changed:
    changed = False
    for n, d in deps.items():
        if n not in want and d & want:
            want.add(n); changed = True
print("\n".join(sorted(want)))' "${crates[@]}") || { echo "GATE G2: FAIL (could not work out the dependants)"; exit 1; }
  [ -n "$deps" ] || { echo "GATE G2: FAIL (the dependants list came back empty)"; exit 1; }
  mapfile -t crates <<<"$deps"
fi

if [ "$all" = 1 ]; then
  args=(--workspace --exclude novo-cfd)
  echo "testing: whole workspace (without novo-cfd)" >&2
elif [ ${#crates[@]} -eq 0 ]; then
  [ "$list" = 1 ] && exit 0
  gate_skip G2 "no crate changed; nothing to test"
else
  args=(); for c in "${crates[@]}"; do args+=(-p "$c"); done
  echo "testing: ${crates[*]}" >&2
fi
[ "$list" = 1 ] && { [ "$all" = 1 ] && echo workspace || printf '%s\n' "${crates[@]}"; exit 0; }

log=$(mktemp)
trap 'rm -f "$log"' EXIT
rc=0
echo "+ cargo test ${args[*]} --no-fail-fast" >&2
if [ "$DRY_RUN" != 1 ]; then
  cargo test "${args[@]}" --no-fail-fast 2>&1 | tee "$log" || rc=${PIPESTATUS[0]}
  awk '/^test result:/ { p += $4; f += $6; i += $8 } END { printf "TESTS passed=%d failed=%d ignored=%d\n", p, f, i }' "$log"
fi
[ "$rc" = 0 ] || { echo "GATE G2: FAIL"; exit 1; }
gate_done G2
