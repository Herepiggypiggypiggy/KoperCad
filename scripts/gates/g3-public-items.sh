#!/usr/bin/env bash
# Gate G3, public surface: the list of `pub` items before and after is identical. The script that
# makes the list is scripts/public-items.sh (restructure lane 7); this is the one entry point.
#
#   scripts/gates/g3-public-items.sh [--dry-run] [CRATE...]     compares the branch with its base
source "$(dirname "$0")/common.sh"
[ -x scripts/public-items.sh ] || gate_skip G3 "scripts/public-items.sh is not in this checkout yet (lane 7)"
args=(); for a in "$@"; do [ "$a" = --dry-run ] || args+=("$a"); done
run scripts/public-items.sh "${args[@]}"
gate_done G3
