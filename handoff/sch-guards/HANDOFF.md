# Schematic guards handoff

Everything above is on main or in PRs #2147 and #2149 (see ROADMAP). Code: crates/novo-editor/src/{tool,row,view}.rs (guards, junction drag), novo-checks house_rules.rs (RedundantWire), novo-app inspector.rs, terminals.rs, macro_actions.rs, preferences.rs, scene_dump.rs, learn.rs (signal terminals_bridged), novo-canvas viewport.rs and model.rs tests.
QA scenarios 21211-21217, 21221-21225, 21231-21232, 21241-21242 (each has a 1920 twin or runs at both sizes). Evidence for each PR in qa/pr<N>-<sha8>.
Method that worked: guard scenarios must fail on a clean main worktree; for a check that reads a new scene-dump field, apply only that field to the main copy.
Disk: use CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0; a full novo-app test build fills the cloud disk otherwise. CI test (workspace) can hit its 30 minute limit during doc tests; one re-run of failed jobs is the fix.
Open: see ROADMAP.
