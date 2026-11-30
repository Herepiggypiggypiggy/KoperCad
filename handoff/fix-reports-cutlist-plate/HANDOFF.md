# Handoff: fix reports, cut list and plate drawing output

Branch claude/project-thread-vvz95h (kopercad). One PR from main. Evidence in qa/pr<N>-<sha8>/.
Resume: read ROADMAP.md here, run `scripts/qa.sh --only "Bench output: the body"` and the EMC net classes scenarios 154/155.
Traps: disk fills fast (use CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 and a target dir outside the repo; delete it when full). Wire list cell text is "~ estimate" / "~ free air" now (tests and nl.json updated).
