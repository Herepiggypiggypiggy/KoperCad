#!/usr/bin/env bash
# Records what a built program was made from, so a picture run can tell "built before the commit, same
# content" from "built from other code" without comparing times (docs/testing/qa-suite.md).
#
#   scripts/build-inputs.sh build [cargo build args]   build app and CLI, then record next to kopercad
#   scripts/build-inputs.sh check PROGRAM              0: same content, 1: other content, 2: not recorded
#   scripts/build-inputs.sh hash                       hash of the build inputs in the working tree
#   scripts/build-inputs.sh head [REV]                 the same hash for a commit (default HEAD)
#
# The hash covers every file git tracks or would add (uncommitted changes included), except what can never
# go into the program: qa/scenarios, qa/gates, handoff and .github.
set -euo pipefail
cd "$(dirname "$0")/.."

# inputs_hash work | inputs_hash rev REV. A throwaway index, so the real one is never touched.
inputs_hash() {
  local tmp real
  tmp=$(mktemp -d "${TMPDIR:-/tmp}/build-inputs.XXXXXX")
  local code=0
  (
    real=$(git rev-parse --git-path index)
    export GIT_INDEX_FILE="$tmp/index"
    # Chained by hand: `set -e` is off when the caller tests the result, and half an index has a hash too.
    if [ "$1" = work ]; then
      cp "$real" "$GIT_INDEX_FILE" && git add -A -- . >/dev/null
    else
      git read-tree "$2"
    fi &&
    git ls-files -s -- . ':(exclude)qa/scenarios' ':(exclude)qa/gates' ':(exclude)handoff' ':(exclude).github' \
      | sha256sum | cut -d' ' -f1
  ) || code=$?
  rm -rf "$tmp"
  return "$code"
}

file_hash() { sha256sum < "$1" | cut -d' ' -f1; }

case ${1:-} in
  hash) inputs_hash work ;;
  head) inputs_hash rev "${2:-HEAD}" ;;
  check)
    program=${2:?usage: build-inputs.sh check PROGRAM}
    [ -f "$program" ] && [ -f "$program.inputs" ] || exit 2
    { read -r inputs; read -r built; } < "$program.inputs" || exit 2
    # A record of another program (rebuilt without recording) says nothing about this one.
    [ "$built" = "$(file_hash "$program")" ] || exit 2
    now=$(inputs_hash work) || exit 2
    [ "$inputs" = "$now" ] || exit 1
    ;;
  build)
    shift
    profile=debug
    for a in "$@"; do [ "$a" = --release ] && profile=release; done
    target=$(cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')
    target=${target//\\\\/\/}
    # Without a record the run judges by the times, so a checkout that cannot be hashed still builds.
    before=$(inputs_hash work) || before=""
    cargo build -p novo-app -p novo-cli "$@"
    program=$target/$profile/kopercad
    [ -f "$program" ] || program=$program.exe
    rm -f "$program.inputs"
    # A file edited while cargo ran may or may not be in the program: record nothing then.
    after=$(inputs_hash work) || after=""
    if [ -n "$before" ] && [ "$before" = "$after" ]; then
      printf '%s\n%s\n' "$before" "$(file_hash "$program")" > "$program.inputs"
    else
      echo "build-inputs.sh: the sources changed during the build or cannot be hashed, nothing recorded" >&2
    fi
    ;;
  *) echo "usage: $0 build [cargo args] | check PROGRAM | hash | head [REV]" >&2; exit 2 ;;
esac
