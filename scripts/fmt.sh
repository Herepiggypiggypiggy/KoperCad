#!/usr/bin/env bash
# Formats (or with --check, verifies) every tracked .rs file.
#
# `cargo fmt --all` follows `mod` declarations, so it never sees files reached through
# crates/novo-app/src/app/modules.rs (that list is included, not a module path) or other
# `include!`d module lists: those files were unformatted for a while without CI noticing.
# This script runs rustfmt on every tracked .rs file directly instead.
#
#   scripts/fmt.sh            format in place
#   scripts/fmt.sh --check    list differences, exit non-zero when there are any (CI)
#
# Generated files stay as generated (the icon set is `#[rustfmt::skip]` in its parent).
set -euo pipefail
cd "$(dirname "$0")/.."
mode=""
[ "${1:-}" = "--check" ] && mode="--check"
git ls-files '*.rs' \
  | grep -v '^crates/novo-theme/src/drawn/set\.rs$' \
  | xargs -n 50 rustfmt --edition 2024 $mode
