#!/usr/bin/env bash
# Tests of the gate scripts themselves: a gate must FAIL when it should, never pass vacuously.
#   scripts/gates/test-gates.sh [--no-build]    (--no-build skips the G5 checks that build the example project)
# Cases: G2 fails when `cargo metadata` fails; G5 fails when an output hash differs from the base hashes
# (a mutated hash file is given with --base-hashes) or an output is missing; equal hashes pass; GOLDEN_ALLOW_CHANGE=1 lets a change pass.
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

# G5: outputs that differ from the base hashes must fail the gate, and a base with a missing line too.
if [ -x scripts/golden-outputs.sh ] && [ "$nobuild" = 0 ]; then
  scripts/golden-outputs.sh > "$shim/head.txt"
  first=$(head -c 1 "$shim/head.txt")
  flip=$([ "$first" = 0 ] && echo 1 || echo 0)
  { printf '%s' "$flip"; tail -c +2 "$shim/head.txt"; } > "$shim/base.mut"
  expect_fail "G5 with one changed hash" scripts/golden-outputs.sh --check --base-hashes "$shim/base.mut"
  tail -n +2 "$shim/head.txt" > "$shim/base.short"
  expect_fail "G5 with a missing output" scripts/golden-outputs.sh --check --base-hashes "$shim/base.short"
  if scripts/golden-outputs.sh --check --base-hashes "$shim/head.txt" > /dev/null 2>&1; then echo "ok: G5 passes on equal hashes"; else echo "NOT OK: G5 fails on equal hashes"; fails=$((fails + 1)); fi
  if GOLDEN_ALLOW_CHANGE=1 scripts/golden-outputs.sh --check --base-hashes "$shim/base.mut" > /dev/null 2>&1; then echo "ok: GOLDEN_ALLOW_CHANGE=1 lets a change pass"; else echo "NOT OK: GOLDEN_ALLOW_CHANGE=1 did not let a change pass"; fails=$((fails + 1)); fi
else
  echo "skipped: G5 cases (no golden-outputs.sh, or --no-build)"
fi
# The label needs a reason line in the description (no build needed).
PR_BODY="" expect_fail "golden-reason with an empty description" scripts/gates/golden-reason.sh
PR_BODY="Golden outputs changed: commands.tsv, reason: " expect_fail "golden-reason with no reason" scripts/gates/golden-reason.sh
if PR_BODY=$'text\nGolden outputs changed: commands.tsv, reason: new command' scripts/gates/golden-reason.sh > /dev/null 2>&1; then echo "ok: golden-reason passes with a reason"; else echo "NOT OK: golden-reason failed with a reason"; fails=$((fails + 1)); fi
[ "$fails" = 0 ] && echo "gate tests: ok" || { echo "gate tests: $fails FAILED"; exit 1; }
