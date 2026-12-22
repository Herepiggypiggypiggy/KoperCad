#!/usr/bin/env bash
# Builds the process-pumping package target/addons/process-pumping-<version>.kcaddon. A thin wrapper so the add-on catalogue's
# publish workflow (scripts/build-<id>-addon.sh with no argument) can build it; the work is in
# scripts/build-site-kit-addon.sh.
set -euo pipefail
exec "$(dirname "$0")/build-site-kit-addon.sh" process-pumping "$@"
