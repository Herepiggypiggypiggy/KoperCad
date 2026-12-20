# ALU-313 Retrofit, change and handover: course notes

Path `alu-313`, track `aluminium`, orders 3131-3135, all `status = "ready"`, all with Dutch twins.
Claims tests: `crates/novo-app/src/app/lesson/claims_alu313_tests.rs` (3 tests). Not yet in `claims.toml`: no lesson quotes a number, so the scorecard shows n/a.
Engine change: `novo-learn` checks `revisions = N` and `page_locked = "<page>"` (see ENGINE-CHANGES.md).
QA walks 31301-31305 (both sizes), hand-finished so every step is real input except where noted.

## Lessons
| id | base | teaches (real feature) | ticks | manual |
| --- | --- | --- | --- | --- |
| alu-313-as-found | example motor-starter | Issue revision A "As found" with the lock box, see the lock, unlock one page (revision.issue, revision.unlock_page) | select -M1, revisions=1, not page_locked | problems reading step (pill) |
| alu-313-import-ways | blank | Import centre: DXF background, spreadsheet, EPLAN, parts table, and the import report (tile picks) | file.import_centre, 4 tile clicks (cmd.*) | none (file dialogs are not driven) |
| alu-313-reuse-parts | example template-pump-station | Assign parts: only Certain rows ticked, Likely stays open | command parts.auto_assign, field -M1 part set, -Q1 part unset | none |
| alu-313-change-and-compare | example motor-starter | Unlock, delete -F1, change marks, Compare, restore page to A | revisions, symbol count 15/16, view.changes, revision.compare | read step |
| alu-313-cut-over | example motor-starter | Retag -M1 to -M10, change report (before issuing B), issue B, compare A B, handover | revisions=2, command checks | change report (writes a PDF) |

## Gaps (feature not drivable by a lesson)
- Options/variants for a cut-over cannot be defined by a lesson (no solve op, no anchors): not taught.
- Imports go through file dialogs: lessons show the Import centre tiles only.
- Scorecard `finished` stays missing for lessons without drawing change (W23).
- `needs = read-an-example` is used; first-reading is on PR 2688, not main.

## Walk findings and fixes (rule in brackets)
1. as-found: click_device hit a wire, use click_sheet. Lock box wording changed to the UI label **Lock the released pages** (W6). "list" vs pill "No issues" reworded (W8). 1 S4 overlap (Ctrl+K highlight).
2. import-ways: Parts tile below fold at 1366: how text says scroll or type "table"; walk scrolls. App: canvas hint "Press Q to place a symbol" bleeds through the Import centre at 1366.
3. reuse-parts: window ticks only Certain rows (motors), so the lesson uses -M1 and leaves -Q1 (Likely). Modal covers the lesson card; clicking Next closes it, so reading and assign are one step.
4. change-and-compare: -K1 sits on two pages, retag failed on locked page 2, so -F1 (single page) is used. Page restore does not restore device tags, so checks use symbol counts. Compare list cut off at 1366 by stacked panes: how line says expand the pane. Palette "restore A" ignores the argument: use the pane button.
5. cut-over: change report compares the latest revision, so after B it says nothing changed: report step moved before issue B (W6). Walk typed the wrong palette text: "compare A B". Handover shows a cabinet-door warning while the pill says No issues: text mentions it.

## Replay gate note
`every_shipped_lesson_replays_from_its_own_solve` replays all lessons in one app and silently stops after the first dirty lesson. `..._alone_on_a_fresh_app` is the real gate. Both pass.
