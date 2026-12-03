# QA triage thread: handoff
Branches: claude/project-thread-75m6x6 (#2308, app fix, even), claude/stale-schematic-scenarios (scenario fixes, see PROGRESS for the PR number).
Evidence on the mount: /mnt/project-files/qa/pr2308-9bb94e0d/ and the scenario PR's folder. Nothing under qa/pr* in git (guard).
Resume: build with one shared CARGO_TARGET_DIR, `scripts/qa.sh --out DIR qa/scenarios/<files>`; failing list in handoff/qa-triage/KNOWN-FAILING.md.
Traps: scenario pictures are taken before a gliding scroll ends; pointer position decides where a circuit lands; shots and report must say "source at git <code sha>".
Reviewers: even PR to even lead and Main A, odd to odd lead and Main B; the coordinator relays heads.
