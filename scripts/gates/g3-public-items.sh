#!/usr/bin/env bash
# Gate G3, public surface: the `pub` items of the branch equal those of its base, crate by crate. Fails on any difference.
# The list is made by scripts/public-items.sh (restructure lane 7); this builds both lists (base in a temporary worktree, head here) and diffs them.
#
#   scripts/gates/g3-public-items.sh [--dry-run] [CRATE...]     default: every crate
#
# BASE_REF overrides the base (default: merge base with origin/main). A PR that is meant to change the public API says so and lists the items.
source "$(dirname "$0")/common.sh"
[ -x scripts/public-items.sh ] || gate_skip G3 "scripts/public-items.sh is not in this checkout yet (lane 7)"
crates=(); for a in "$@"; do [ "$a" = --dry-run ] || crates+=("$a"); done
base=$(base_ref)
tmp=$(mktemp -d)
trap 'git worktree remove --force "$tmp/base" >/dev/null 2>&1 || true; rm -rf "$tmp"' EXIT
if [ "$DRY_RUN" = 1 ]; then
  run git worktree add --detach "$tmp/base" "$base"
  run scripts/public-items.sh --out "$tmp/before" "${crates[@]}"
  run scripts/public-items.sh --out "$tmp/after" "${crates[@]}"
  run scripts/public-items.sh --diff "$tmp/before" "$tmp/after"
  gate_done G3; exit 0
fi
git worktree add -q --detach "$tmp/base" "$base"
# The head's script lists both trees, so a base without the script (or an older one) still works.
cp scripts/public-items.sh "$tmp/base/scripts/public-items.sh"
(cd "$tmp/base" && scripts/public-items.sh --out "$tmp/before" "${crates[@]}")
scripts/public-items.sh --out "$tmp/after" "${crates[@]}"
scripts/public-items.sh --diff "$tmp/before" "$tmp/after" || { echo "GATE G3: FAIL"; exit 1; }
gate_done G3
