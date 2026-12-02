#!/usr/bin/env bash
# Tests of the gate scripts themselves: a gate must FAIL when it should, never pass vacuously.
#   scripts/gates/test-gates.sh [--no-build]    (--no-build skips the G5 checks that build the example project)
# Cases: G2 fails when `cargo metadata` fails; G5 fails when an output hash differs from the baseline
# (the baseline file is changed for the test and always restored); G5 fails with no baseline.
source "$(dirname "$0")/common.sh"
nobuild=0; for a in "$@"; do [ "$a" = --no-build ] && nobuild=1; done
fails=0
expect_fail() { # name, command...
  local name=$1; shift
  if out=$("$@" 2>&1); then echo "NOT OK: $name passed but must fail"; fails=$((fails + 1)); else echo "ok: $name fails as it must"; fi
}

# G2: a cargo whose `metadata` fails must give FAIL, not "nothing to test".
shim=$(mktemp -d); trap 'rm -rf "$shim"' EXIT
cat > "$shim/cargo" <<'SH'
#!/usr/bin/env bash
[ "${1:-}" = metadata ] && exit 1
exec "$REAL_CARGO" "$@"
SH
chmod +x "$shim/cargo"
export REAL_CARGO; REAL_CARGO=$(command -v cargo)
expect_fail "G2 with a failing cargo metadata" env PATH="$shim:$PATH" scripts/gates/g2-tests.sh --list novo-core

# G5: a changed baseline must fail the gate, and the baseline must be restored.
base=qa/gates/golden-outputs.sha256
if [ -f "$base" ] && [ -x scripts/golden-outputs.sh ] && [ "$nobuild" = 0 ]; then
  cp "$base" "$shim/baseline.orig"
  trap 'cp "$shim/baseline.orig" "$base" 2>/dev/null || true; rm -rf "$shim"' EXIT
  first=$(head -c 1 "$base")
  flip=$([ "$first" = 0 ] && echo 1 || echo 0)
  { printf '%s' "$flip"; tail -c +2 "$base"; } > "$shim/baseline.mut"
  cp "$shim/baseline.mut" "$base"
  expect_fail "G5 with one changed hash" scripts/gates/g5-golden-outputs.sh
  cp "$shim/baseline.orig" "$base"
  mv "$base" "$shim/baseline.moved"
  expect_fail "G5 with no baseline" scripts/gates/g5-golden-outputs.sh
  mv "$shim/baseline.moved" "$base"
else
  echo "skipped: G5 cases (no baseline, no golden-outputs.sh, or --no-build)"
fi
[ "$fails" = 0 ] && echo "gate tests: ok" || { echo "gate tests: $fails FAILED"; exit 1; }
