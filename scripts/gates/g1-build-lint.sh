#!/usr/bin/env bash
# Gate G1, build and lint: the same checks as the `lint` job in .github/workflows/ci.yml, so a
# green G1 here is a green lint job there (keep the two lists identical).
#
#   scripts/gates/g1-build-lint.sh [--dry-run] [--windows-exe DIR|ZIP]
#
# --windows-exe also runs scripts/check-windows-imports.sh on an unpacked or zipped Windows build
# (needs objdump); without it that check is listed as not run, because a Linux box has no .exe.
source "$(dirname "$0")/common.sh"
exe=""
while [ $# -gt 0 ]; do
  case $1 in --windows-exe) exe=${2:?--windows-exe needs a DIR or ZIP}; shift ;; esac
  shift
done
run cargo fmt --all --check
run cargo clippy --workspace --all-targets -- -D warnings
run python3 tools/third-party-notices.py --check
run cargo check -p novo-editor --all-targets --no-default-features
run cargo check -p novo-editor --all-targets --no-default-features --features art
if [ -n "$exe" ]; then
  run scripts/check-windows-imports.sh "$exe"
else
  echo "note: check-windows-imports.sh not run (pass --windows-exe DIR|ZIP with a Windows build)" >&2
fi
gate_done G1
