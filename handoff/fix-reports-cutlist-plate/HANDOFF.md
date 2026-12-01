# Handoff: fix reports, cut list and plate drawing output

Branches claude/reports-followup-N (kopercad), one PR each from main, all merged up to #2046. Evidence in qa/pr<N>-<sha8>/.
Resume: read ROADMAP.md here, run `scripts/qa.sh --only "Bench output: the body"` and the EMC net classes scenarios 154/155.
Traps: disk fills fast (use CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 and a target dir outside the repo; delete it when full). Wire list cell text is "~ estimate" / "~ free air" now (tests and nl.json updated).
Trap: the QA harness `open <file>.novo` can show the starter example instead of the file; check the window title in the picture. After a PR that changes the example project, regenerate assets/lessons/emc-net-classes/project.json (UPDATE_LESSONS=1 cargo test -p novo-app --lib emc_demo). qa --out on the project mount can fail with I/O errors on big folders: run into /home/user and copy the reports.
