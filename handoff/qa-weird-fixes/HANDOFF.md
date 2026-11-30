# Handoff: qa-weird fixes

Branch claude/project-thread-tv7su2, one PR from main. Tests: crates/novo-app/src/app/open_clean_tests.rs.
Decision: opening a file never adds generated report pages (NovoApp::opening_file). They still arrive on New project, project rules and Reports > Add as page. Three older tests that expected pages on open were updated.
Not reproduced: edits written to the file without Save (backend writes saved files only at Save; autosave goes to the recovery file), cabinet without routes after reopen (seen once).
Open question for WS-02: allow "-" in cabinet/level names (needs tag format change).
