# Handoff: safe stop
Merged: PR 2668 (safe distance, interlock checks, STO/SS1 model; Check > Safety functions > tab "Safe distance and stop"; inputs in project key `safety.stopping`).
Follow-up PR (this branch): `app/safety/stopping_sim.rs` runs the novo-drive closed-loop winch (STO or fast stop) for stop time and hook travel; "Run" and "Use for the distance" in the view; results are stored in the project. Scenarios 26341/26341b.
Resume: `cargo test -p novo-safety`; `cargo test -p novo-app --lib safe`; scripts/fmt.sh; qa scenarios 26340/26341 (tab buttons are real buttons; collapsing headers are not in the widget tree).
Traps: the layout check counts rows beyond the visible window, so keep the view short; do not push to a READY PR; evidence needs the exact committed head with main merged first; INDEX.md is gone from main.
Constants cross-checked with handoff/research/safety-knowledge-base.md; still need licensed ISO 13855/14119/61800-5-2.
