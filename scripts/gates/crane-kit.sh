#!/usr/bin/env bash
# Kit gate for the crane kit: builds the package, checks it installs into a throwaway add-on store
# and lists as enabled, and that a second build gives the same bytes (reproducible, so the catalogue
# hash is stable). Later kit threads extend this with the example gates and scorecard over
# addons/crane-kit/pack/data/examples (gate runner extra example root).
#   scripts/gates/crane-kit.sh
# Needs target/debug/kopercad-cli (cargo build -p novo-cli) or KOPERCAD_CLI.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cli="${KOPERCAD_CLI:-${CARGO_TARGET_DIR:-$root/target}/debug/kopercad-cli}"
[ -x "$cli" ] || { echo "build kopercad-cli first (cargo build -p novo-cli)" >&2; exit 1; }
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
for i in 1 2; do
  CRANE_KIT_CLI="$cli" CRANE_KIT_DIST="$tmp/dist$i" "$root/scripts/build-crane-kit-addon.sh" >/dev/null
done
a=$(ls "$tmp"/dist1/crane-kit-*.kcaddon); b=$(ls "$tmp"/dist2/crane-kit-*.kcaddon)
cmp "$a" "$b" || { echo "package is not reproducible" >&2; exit 1; }
# The QA fixture is this package (scenarios install it); rebuild it when the kit changes:
#   CRANE_KIT_DIST=/tmp/d scripts/build-crane-kit-addon.sh && cp /tmp/d/crane-kit-*.kcaddon qa/fixtures/addons/
cmp "$a" "$root/qa/fixtures/addons/$(basename "$a")" || { echo "qa/fixtures/addons/$(basename "$a") is stale" >&2; exit 1; }
"$cli" addons install "$a" --root "$tmp/store" --trust-unsigned
"$cli" addons list --root "$tmp/store" | tee "$tmp/list.txt"
grep -Eq "^crane-kit[[:space:]].*[[:space:]](enabled|on)$" "$tmp/list.txt"
# Never bundled: the installer, zip and latest-build recipes must not mention the kit.
if grep -rIl "crane-kit" "$root/packaging" "$root/.github/workflows/package-windows.yml" "$root/.github/workflows/experimental.yml" 2>/dev/null; then echo "crane-kit must not be bundled" >&2; exit 1; fi
echo "crane-kit gate: ok ($(wc -c < "$a") bytes)"
