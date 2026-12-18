#!/usr/bin/env bash
# Builds the crane kit package target/addons/crane-kit-<version>.kcaddon from addons/crane-kit/pack.
# The kit is data only (no engine). The [[contribute]] tables are generated here from the files found
# under data/, by the file-name rule of novo_addons::manifest::CONTENT_KINDS:
#   data/examples/<id>/example.toml        kind example (the folder belongs to the contribution)
#   data/templates/*.template.toml         kind template
#   data/lessons/<id>/lesson-pack.toml     kind lesson-pack
#   data/cogs/*.cog.toml                   kind cogs-library
#   data/parts/*.parts.toml                kind parts
#   data/wizards/*.wizard.toml             kind wizard
#   data/safety/*.safety-set.toml          kind safety-function-set
#   data/simulations/*.simulation.toml     kind simulation
#   data/modules/*.module.toml             kind machine-module (Factory builder descriptors)
#   data/standards/*.standard.toml         kind standard-profile
#   data/rules/*.rules.toml                kind rule-set
#   data/modules/*.module-set.toml         kind module-set
#   data/symbols/*.symbols.toml            kind symbol-map
# Used by CI and by hand; no admin rights, no network. Signing as for the controllers add-on:
#   KOPERCAD_SIGN_KEY_ID=koper-1 KOPERCAD_SIGN_SEED_FILE=seed.hex scripts/build-crane-kit-addon.sh
# Environment: CRANE_KIT_STAGE (work folder), CRANE_KIT_DIST (output folder, default target/addons),
# CRANE_KIT_CLI (path of a built kopercad-cli; default: cargo run -p novo-cli).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
stage="${CRANE_KIT_STAGE:-$(mktemp -d)}"
dist="${CRANE_KIT_DIST:-$root/target/addons}"
mkdir -p "$stage" "$dist"
cp -r "$root/addons/crane-kit/pack/." "$stage/"
find "$stage" -name .gitkeep -delete
find "$stage" -type d -empty -delete

contribute() { # kind, file relative to the stage
  printf '\n[[contribute]]\nkind = "%s"\nfile = "%s"\n' "$1" "$2" >> "$stage/manifest.toml"
}
n=0
scan() { # kind, find pattern
  local kind="$1" pat="$2" f
  while IFS= read -r f; do
    [ -n "$f" ] || continue
    contribute "$kind" "${f#"$stage"/}"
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
scan standard-profile '*.standard.toml'
scan rule-set '*.rules.toml'
scan module-set '*.module-set.toml'
scan symbol-map '*.symbols.toml'
echo "contributions: $n"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$stage/manifest.toml" | head -1)
out="$dist/crane-kit-$version.kcaddon"
sign=()
if [ -n "${KOPERCAD_SIGN_KEY_ID:-}" ] && [ -n "${KOPERCAD_SIGN_SEED_FILE:-}" ]; then
  sign=(--key-id "$KOPERCAD_SIGN_KEY_ID" --seed-file "$KOPERCAD_SIGN_SEED_FILE")
fi
if [ -n "${CRANE_KIT_CLI:-}" ]; then
  "$CRANE_KIT_CLI" addons pack "$stage" --output "$out" "${sign[@]+"${sign[@]}"}"
else
  cargo run -q -p novo-cli --manifest-path "$root/Cargo.toml" -- addons pack "$stage" --output "$out" "${sign[@]+"${sign[@]}"}"
fi
echo "$out"
