# PR 2082 evidence (source at git 18fab0c3082aa260f8d1603937471377af55bde1)

Built from this head (code identical to 534c887a, only scenario files differ after it). 1366x768 and 1920x1080. Pictures: /mnt/project-files/qa/pr2082-18fab0c3/shots/

20 runs, 0 failed. check_layout ran in every scenario.

| Claim | Scenario | Result |
| --- | --- | --- |
| Import spreadsheet panel: "?" present, filter row wraps, Rejected not clipped | 186727 | pass, both sizes |
| "Outdated, preview again" and Preview again after a project change, then the notice clears | 186730 | pass, both sizes |
| Generate pages: explanation behind its "?", Windows-1252 CSV reads | 186726 | pass, both sizes |
| Workbook with macros refused with a sentence (failed-job popover) | 186729 | pass, both sizes |
| hoist-feeder.aml plan lists "devices without a footprint", hint behind the "?" | 186728, 06 | pass, both sizes |
| Step-health flow, same at both widths | 1870 (1366), 186725 (1920) | pass; the two files differ only in the @sizes line, the title and the click point of the detail icon (275,302 vs 275,286, where the icon sits at each width) |

No scenario was edited to hide an app bug: 1870 failed on main only because the Parts window moved lower; the icon is where the picture shows it.

Engine claims (hoist-feeder.aml keeps PE/N and has no coil warning; PXF never writes an empty text; crane guess) are covered by unit tests: crates/novo-tests/tests/aml_import_checks.rs, crates/novo-interop/tests/pxf_write.rs.
