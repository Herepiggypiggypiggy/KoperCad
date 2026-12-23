#!/usr/bin/env bash
# Builds a kit package target/addons/<kit>-<version>.kcaddon from addons/<kit>/pack for the kits that so far
# carry Factory builder machine modules and the content of their own (process-pumping, conveyor-kit). The kits
# are data only. The [[contribute]] tables are generated here from the files found under data/, by the
# file-name rule of novo_addons::manifest::CONTENT_KINDS (as scripts/build-mcc-kit-addon.sh):
#   data/examples/<id>/example.toml, data/templates/*.template.toml, data/lesson-packs, data/cogs/*.cog.toml,
#   data/parts/*.parts.toml, data/wizards/*.wizard.toml, data/safety/*.safety-set.toml,
#   data/simulations/*.simulation.toml, data/modules/*.module.toml
# Usage: scripts/build-site-kit-addon.sh process-pumping|conveyor-kit
# Environment: SITE_KIT_STAGE (work folder), SITE_KIT_DIST (output folder, default target/addons),
# SITE_KIT_CLI (path of a built kopercad-cli; default: cargo run -p novo-cli). Signing as for the controllers
# add-on: KOPERCAD_SIGN_KEY_ID=koper-1 KOPERCAD_SIGN_SEED_FILE=seed.hex. No admin rights, no network.
set -euo pipefail
kit="${1:?usage: build-site-kit-addon.sh process-pumping|conveyor-kit}"
root="$(cd "$(dirname "$0")/.." && pwd)"
[ -f "$root/addons/$kit/pack/manifest.toml" ] || { echo "no kit $kit under addons/" >&2; exit 2; }
stage="${SITE_KIT_STAGE:-$(mktemp -d)}"
dist="${SITE_KIT_DIST:-$root/target/addons}"
mkdir -p "$stage" "$dist"
cp -r "$root/addons/$kit/pack/." "$stage/"
find "$stage" -name .gitkeep -delete
find "$stage" -type d -empty -delete

n=0
scan() { # kind, find pattern
  local kind="$1" pat="$2" f
  while IFS= read -r f; do
    [ -n "$f" ] || continue
    printf '\n[[contribute]]\nkind = "%s"\nfile = "%s"\n' "$kind" "${f#"$stage"/}" >> "$stage/manifest.toml"
    n=$((n + 1))
  done < <(find "$stage/data" -type f -name "$pat" 2>/dev/null | LC_ALL=C sort)
}
scan example example.toml
scan template '*.template.toml'
scan lesson-pack lesson-pack.toml
scan cogs-library '*.cog.toml'
scan parts '*.parts.toml'
scan wizard '*.wizard.toml'
scan safety-function-set '*.safety-set.toml'
scan simulation '*.simulation.toml'
scan machine-module '*.module.toml'
echo "contributions: $n"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$stage/manifest.toml" | head -1)
out="$dist/$kit-$version.kcaddon"
sign=()
if [ -n "${KOPERCAD_SIGN_KEY_ID:-}" ] && [ -n "${KOPERCAD_SIGN_SEED_FILE:-}" ]; then
  sign=(--key-id "$KOPERCAD_SIGN_KEY_ID" --seed-file "$KOPERCAD_SIGN_SEED_FILE")
fi
if [ -n "${SITE_KIT_CLI:-}" ]; then
  "$SITE_KIT_CLI" addons pack "$stage" --output "$out" "${sign[@]+"${sign[@]}"}"
else
  cargo run -q -p novo-cli --manifest-path "$root/Cargo.toml" -- addons pack "$stage" --output "$out" "${sign[@]+"${sign[@]}"}"
fi
echo "$out"
