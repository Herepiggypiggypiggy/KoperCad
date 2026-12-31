#!/usr/bin/env bash
# Builds the PLC kit package target/addons/plc-kit-<version>.kcaddon from addons/plc-kit/pack.
# The kit is data only (no engine). The [[contribute]] tables are generated here from the files found
# under data/, by the file-name rule of novo_addons::manifest::CONTENT_KINDS:
#   data/templates/*.template.toml         kind template (cards that open a wizard)
#   data/parts/*.parts.toml                kind parts (module rows, docs/parts/plc-modules.md)
#   data/wizards/*.wizard.toml             kind wizard
#   data/families/*.family.toml            kind plc-family (family profiles)
#   data/cogs/*.cog.toml                   kind cogs-library (with their .st programs)
#   data/modules/*.module.toml             kind machine-module (Factory builder machine descriptors)
#   data/examples/<id>/example.toml  kind example (generated; crates/novo-tests/tests/plc_kit_examples.rs)
# Used by CI and by hand; no admin rights, no network. Signing as for the controllers add-on:
#   KOPERCAD_SIGN_KEY_ID=koper-1 KOPERCAD_SIGN_SEED_FILE=seed.hex scripts/build-plc-kit-addon.sh
# Environment: PLC_KIT_STAGE (work folder), PLC_KIT_DIST (output folder, default target/addons),
# PLC_KIT_CLI (path of a built kopercad-cli; default: cargo run -p novo-cli).
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
stage="${PLC_KIT_STAGE:-$(mktemp -d)}"
dist="${PLC_KIT_DIST:-$root/target/addons}"
mkdir -p "$stage" "$dist"
cp -r "$root/addons/plc-kit/pack/." "$stage/"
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
scan template '*.template.toml'
scan parts '*.parts.toml'
scan wizard '*.wizard.toml'
scan plc-family '*.family.toml'
scan machine-module '*.module.toml'
scan example example.toml
scan cogs-library '*.cog.toml'
echo "contributions: $n"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$stage/manifest.toml" | head -1)
out="$dist/plc-kit-$version.kcaddon"
sign=()
if [ -n "${KOPERCAD_SIGN_KEY_ID:-}" ] && [ -n "${KOPERCAD_SIGN_SEED_FILE:-}" ]; then
  sign=(--key-id "$KOPERCAD_SIGN_KEY_ID" --seed-file "$KOPERCAD_SIGN_SEED_FILE")
fi
if [ -n "${PLC_KIT_CLI:-}" ]; then
  "$PLC_KIT_CLI" addons pack "$stage" --output "$out" "${sign[@]+"${sign[@]}"}"
else
  cargo run -q -p novo-cli --manifest-path "$root/Cargo.toml" -- addons pack "$stage" --output "$out" "${sign[@]+"${sign[@]}"}"
fi
echo "$out"
