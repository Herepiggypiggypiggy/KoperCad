# Lane 9 handoff
Branch claude/project-thread-y11kgo (kopercad), PR 1 #2235 merged; wrapper-fix PR next. Coordinator: session_015gECXXvdy9U4qirYwji3VR.
Resume: read ROADMAP.md and `git log`; PR 2 starts from main after PR 1 merges (never stacked).
Decisions: gates are bash (Git for Windows per user); G3/G4/G5 report SKIPPED (exit 3) until lane 7's public-items.sh, qa/gates/restructure.list and golden-outputs.sh exist. G2 finds dependants with cargo metadata (python3).
Traps: workflow-only PRs skip the main CI by path rules only for docs/handoff; a change under .github/workflows runs ci.yml (it lists itself in the `changes` regex). Validate workflow edits by actionlint and a manual workflow_dispatch of the experimental workflow.
Open check: scripts/ci/windows-failing-tests.ps1 failing-test path is unproven until a red Windows run; windows-pr summary now also lists "error: could not compile" lines.
Waiting: QA gate CI job needs #2254 (scripts/qa-gate.sh) merged; #2264, #2262, #2235 merged.
