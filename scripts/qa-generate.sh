#!/usr/bin/env bash
# Writes the big generated projects that the @slow scale scenarios open and that are not committed:
#   target/dense5000.novo, target/p1000.novo   (scenario 1905-big-lists)
#   target/scale600.novo                       (scenario 21077-scale-frames)
# Skips a file that exists. `scripts/qa.sh --slow` runs this first; run it by hand with
#   scripts/qa-generate.sh [--force]
# Release builds (a few minutes the first time); writes only under target/.
set -euo pipefail
cd "$(dirname "$0")/.."
force=0
[ "${1:-}" = "--force" ] && force=1
mkdir -p target
need() { [ "$force" = 1 ] || [ ! -f "$1" ]; }
if need target/dense5000.novo; then
  cargo run --release -p novo-tests --example dense_page -- target/dense5000.novo 5000
fi
if need target/p1000.novo; then
  cargo run --release -p novo-tests --example dense_page -- target/p1000.novo 50000 1000
fi
if need target/scale600.novo; then
  scripts/scale-bench.sh --size large --only generate --save-project target/scale600.novo
fi
