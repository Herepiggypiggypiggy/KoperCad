# LEA-105 handoff

Files: assets/lessons/first-{checks,generated-pages,bom,pdf,handover}/lesson.toml, path in paths.toml, programme link in programmes.toml, claims in claims.toml and crates/novo-app/src/app/lesson/claims_lea105_tests.rs, walks qa/scenarios/285xx-*.qa (28500b is the 1920 variant of first-checks).

App fix in this branch: checks.rs `issues_list_rows` reserves room for the Waived section; at 1920x1080 the Restore buttons were pushed off the panel.

Traps:
- `show_problems = true` is needed or the pill says "No issues".
- Titles must be unique (palette picks the first match); two were renamed.
- Use `click_anchor handover.anyway`, not click_text.
- The Issues list closes between steps; step text says to reopen it.
- Right-click and reason-box positions differ at 1366 and 1920, hence two checks walks.
- Reading steps cannot carry a solve or manual.
- Rebuild after lesson edits: touch crates/novo-app/build.rs.
- Cloud disk: rm target/debug/incremental and run scripts/free-disk.sh.
No norms are quoted (W37).
