#!/usr/bin/env bash
# One entry point for the test and screenshot suite (docs/testing/qa-suite.md).
# Builds the app and kopercad-cli when missing, then runs `kopercad-cli qa`.
#
#   scripts/qa.sh                     run the quick scenarios at 1366x768 and 1920x1080
#   scripts/qa.sh --slow              also the sweeps (every command, every lesson)
#   scripts/qa.sh --only cabinet      scenarios whose name or title contains "cabinet"
#   scripts/qa.sh --size 1366x768 --out /mnt/project-files/qa/my-run
#   scripts/qa.sh --shard 2/4         every 4th scenario starting at the 2nd (run the 4 shards on 4 machines)
#   scripts/qa.sh list                what scenarios exist
set -euo pipefail
cd "$(dirname "$0")/.."
# The folder cargo really builds into (CARGO_TARGET_DIR or .cargo/config can move it away from ./target):
# running a stale kopercad from ./target/debug instead of the fresh build gave wrong pictures.
if [ -z "${KOPERCAD_BIN_DIR:-}" ]; then
  tdir=$(cargo metadata --format-version 1 --no-deps 2>/dev/null | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')
  tdir=${tdir//\\\\/\/}   # JSON doubles the backslashes of a Windows path
  bin=${tdir:-${CARGO_TARGET_DIR:-target}}/debug
else
  bin=$KOPERCAD_BIN_DIR
fi
# Linux without a screen needs a virtual one: name what is missing before the run fails.
if [ "$(uname -s)" = Linux ] && [ -z "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
  missing=""
  command -v Xvfb >/dev/null || missing="$missing xvfb"
  command -v openbox >/dev/null || missing="$missing openbox"
  ls /usr/share/vulkan/icd.d/lvp_icd.json >/dev/null 2>&1 || missing="$missing mesa-vulkan-drivers libvulkan1"
  { ldconfig -p 2>/dev/null | grep libxkbcommon-x11.so >/dev/null; } || missing="$missing libxkbcommon-x11-0"
  if [ -n "$missing" ]; then
    echo "qa.sh: missing on this Linux box:$missing" >&2
    echo "  sudo apt-get update && sudo apt-get install -y$missing   (as root: drop sudo)" >&2
    echo "  no admin rights: ask for these packages in the environment setup script instead" >&2
    exit 3
  fi
fi
# Own build: always bring it up to date (incremental, cheap), so a run never tests an old binary.
# The lessons are embedded at build time and cargo can miss a changed lesson file: force the embed
# to rebuild when any lesson is newer than the program.
if [ -z "${KOPERCAD_BIN_DIR:-}" ]; then
  if [ -x "$bin/kopercad" ] && [ -n "$(find assets/lessons -type f -newer "$bin/kopercad" -print -quit)" ]; then
    touch crates/novo-app/build.rs
  fi
  # ... and record what it was built from, so the run does not call it stale for a later commit.
  scripts/build-inputs.sh build >&2
elif [ ! -x "$bin/kopercad" ] || [ ! -x "$bin/kopercad-cli" ]; then
  echo "qa.sh: no kopercad and kopercad-cli in $bin" >&2
  exit 3
fi
echo "qa.sh: program $bin/kopercad (built $(date -r "$bin/kopercad" '+%F %T' 2>/dev/null || echo unknown)), git $(git rev-parse --short=10 HEAD 2>/dev/null || echo unknown)" >&2
# After our own build the program is newer than everything it was built from. cargo lists those
# files in kopercad.d (tests, examples and docs are not in it and never rebuild the program).
if [ -z "${KOPERCAD_BIN_DIR:-}" ]; then
  if [ -f "$bin/kopercad.d" ]; then
    stale=$(sed -e ':a' -e '/\\$/N;s/\\\n//;ta' "$bin/kopercad.d" | sed 's/^[^:]*: //' | tr ' ' '\n' | while read -r f; do
      [ -n "$f" ] && [ -f "$f" ] && [ "$f" -nt "$bin/kopercad" ] && { echo "$f"; break; }
    done) || true
  else
    stale=$(find crates/*/src crates/*/build.rs crates/*/Cargo.toml assets/lessons Cargo.lock -type f -newer "$bin/kopercad" -print -quit 2>/dev/null) || true
  fi
  if [ -n "$stale" ]; then
    echo "qa.sh: REFUSING to run: $bin/kopercad is older than $stale, so the pictures would show old code." >&2
    echo "  cargo built into another folder? Set KOPERCAD_BIN_DIR to the folder with the fresh kopercad and kopercad-cli." >&2
    exit 4
  fi
fi
# Scenarios 5620 and 1580 install the Controllers add-on from target/addons. Without that file the
# file picker answers nothing and the run dies at the "I trust this file" step, which looks like a
# trust-flow regression. Build the package when it is missing or older than its sources.
pkg=target/addons/controllers-0.2.0.kcaddon
case ${1:-run} in list|report) ;; *)
  if [ ! -f "$pkg" ] || [ -n "$(find addons/controllers crates/novo-controller/src -type f -newer "$pkg" -print -quit 2>/dev/null)" ]; then
    # The add-on engine is built for WebAssembly. rustup puts the target under the user's own
    # ~/.rustup (no admin rights); a Rust without rustup has to be given the target by hand.
    if command -v rustup >/dev/null 2>&1 && ! rustup target list --installed 2>/dev/null | grep -qx wasm32-unknown-unknown; then
      echo "qa.sh: installing the Rust target wasm32-unknown-unknown for you (per user, no admin rights)" >&2
      rustup target add wasm32-unknown-unknown >&2 || echo "qa.sh: could not install wasm32-unknown-unknown: run \"rustup target add wasm32-unknown-unknown\" yourself" >&2
    fi
    echo "qa.sh: building $pkg for the add-on scenarios" >&2
    scripts/build-controllers-addon.sh >&2 || echo "qa.sh: could not build the Controllers add-on: it needs the Rust target wasm32-unknown-unknown (rustup target add wasm32-unknown-unknown, per user, no admin rights)" >&2
  fi
  # Without the package those scenarios die at "I trust this file" / "Add-on action failed", which
  # reads as an app regression (it was reported as red on main). Refuse a run that would include them.
  if [ ! -f "$pkg" ]; then
    only=""; prev=""
    for a in "$@"; do [ "$prev" = "--only" ] && only=$a; prev=$a; done
    case $only in
      "")
        echo "qa.sh: WARNING: $pkg is missing: scenarios 5620, 5630, 1580 and 1581 will fail at \"I trust this file\" for that reason, not as app regressions." >&2 ;;
      *5620* | *5630* | *1580* | *1581*)
        echo "qa.sh: REFUSING to run: $pkg is missing, so the add-on scenarios (5620, 5630, 1580, 1581) would fail for the wrong reason." >&2
        echo "  rustup target add wasm32-unknown-unknown && scripts/build-controllers-addon.sh, or pick other scenarios with --only." >&2
        exit 5 ;;
    esac
  fi ;;
esac
# The @slow scale scenarios (1905-big-lists, 21077-scale-frames) open big generated projects under target/
# that are not committed. Make them when the run would include those scenarios and they are missing.
case ${1:-run} in list|report) ;; *)
  want=0; only=""; prev=""
  for a in "$@"; do
    [ "$a" = "--slow" ] && want=1
    [ "$prev" = "--only" ] && only=$a
    prev=$a
  done
  case $only in *1905* | *big-lists* | *scale-frames* | *40-scale*) want=1 ;; esac
  if [ "$want" = 1 ] && { [ ! -f target/dense5000.novo ] || [ ! -f target/p1000.novo ] || [ ! -f target/scale600.novo ]; }; then
    echo "qa.sh: writing the generated scale projects under target/ (scripts/qa-generate.sh)" >&2
    scripts/qa-generate.sh >&2
  fi ;;
esac
case ${1:-run} in
  list) shift; exec "$bin/kopercad-cli" qa list "$@" ;;
  report) shift; exec "$bin/kopercad-cli" qa report "$@" ;;
  run) [ $# -gt 0 ] && shift; exec "$bin/kopercad-cli" qa run "$@" ;;
  *) exec "$bin/kopercad-cli" qa run "$@" ;;
esac
