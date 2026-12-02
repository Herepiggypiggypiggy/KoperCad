#!/usr/bin/env bash
# Fails when a pull request adds files under qa/ other than qa/scenarios/,
# qa/fixtures/, qa/replay/, qa/README.md and qa/.gitignore. Evidence goes to the
# project mount (/mnt/project-files/qa/pr<N>-<sha8>/), see docs/testing/qa-suite.md.
#
#   scripts/check-qa-evidence.sh <base-ref> [created-at]
#
# Pull requests created before CUTOFF only get a warning (they already carry
# evidence folders and drop them in a one-line rebase); newer ones fail.
set -euo pipefail
base="${1:?base ref, for example origin/main}"
created="${2:-}"
CUTOFF="2026-12-03T00:00:00Z"
bad=$(git diff --name-only --diff-filter=AR "$base"...HEAD -- qa \
  | grep -v -E '^qa/(scenarios/|fixtures/|replay/|gates/|README\.md$|\.gitignore$)' || true)
[ -z "$bad" ] && { echo "qa/: only scenarios, fixtures and replay files added."; exit 0; }
if [ -n "$created" ] && [[ "$created" < "$CUTOFF" ]]; then
  echo "::warning::This pull request (created $created) adds evidence under qa/. Move it to the project mount before it merges:"
  echo "$bad"; exit 0
fi
echo "::error::Evidence must not be committed under qa/. Put it on the project mount (/mnt/project-files/qa/pr<N>-<sha8>/) and commit nothing but code. Files:"
echo "$bad"; exit 1
