# PR 2148 evidence addendum

Code b20bbb29b5dc20e7f540b744d71194a41a083e68 (HEAD.txt), source at git b20bbb29. Answers Main A's scope fix.

- Change: a report export is refused only when the project has no devices (`refuse_empty_report`, the helper from #2138); a project with devices exports any report, including an all-clear one with no rows. The wording is the helper's: "Nothing to report: the project has no devices yet, so no <report> file was written".
- New test `an_empty_report_of_a_project_with_devices_still_exports` (example project, empty I/O list still exports); `an_empty_project_exports_no_report_file_and_says_why` now expects the new wording. `cargo test -p novo-app --lib -- designer reports_view empty_export`: 34 pass.
- Scenario 2237 re-run at both sizes on this code: 2 of 2 pass (shots here). The earlier full runs in `qa/pr2148-7083611f/` (reports 44, bench 32, labels 16, 2235, 2236) used code that differs only in this export check, so they stand.
- Scenario 2235's comment now says it passes on main and is picture-only.
