#!/usr/bin/env bash
# Rewrites addons/crane-kit/pack/data/examples/default-crane from the crane page templates
# (folder with core/ and options/) and the crane-kit symbol map.
# Usage: scripts/regenerate-crane-example.sh <templates dir>
set -euo pipefail
templates="${1:?usage: $0 <templates dir holding core/ and options/>}"
root="$(cd "$(dirname "$0")/.." && pwd)"
CRANE_TEMPLATES_DIR="$templates" \
CRANE_SYMBOL_MAP="$root/addons/crane-kit/pack/data/symbols/crane-basic.symbols.toml" \
CRANE_EMIT_DIR="$root/addons/crane-kit/pack/data/examples/default-crane" \
  cargo test -p novo-examples --lib the_default_crane_is_emitted_as_a_spec_that_parses
