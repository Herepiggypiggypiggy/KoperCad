#!/usr/bin/env bash
# A PR with the label `golden-outputs-change` must say why in its description:
#   Golden outputs changed: <file>, reason: <why>
# The text comes from the PR_BODY environment variable. Exit 1 when the line is missing or has no reason.
if printf '%s\n' "${PR_BODY:-}" | grep -Eiq '^[[:space:]]*Golden outputs changed:[^,]+,[[:space:]]*reason:[[:space:]]*[^[:space:]]'; then
  echo "golden-reason: the description names the moved outputs and a reason"
else
  echo "golden-reason: FAIL. The label golden-outputs-change needs a line 'Golden outputs changed: <file>, reason: <why>' in the PR description" >&2
  exit 1
fi
