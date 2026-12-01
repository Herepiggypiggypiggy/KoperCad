# KoperCAD QA run

Platform linux, window sizes 1366x768, 1920x1080. 8 run(s): 8 passed, 0 failed; 0 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target/debug/kopercad`, built 1796101316 (unix time), source at git 973f22b7a3.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Cabinet Routes: a stated wire outside the entry raises the rows of the supply leads (2103-routes-stated-outside) | Cabinet | 1366x768 | pass | - | 3 |
| Cabinet Routes (1920): a stated wire outside the entry raises the rows of the supply leads (2104-routes-stated-outside-1920) | Cabinet | 1920x1080 | pass | - | 3 |
| Cabinet Routes panel: each chip stays whole on its own line (2172-routes-chips-one-per-line) | Cabinet | 1366x768 | pass | - | 1 |
| Cabinet Routes panel: each chip stays whole on its own line (2172-routes-chips-one-per-line) | Cabinet | 1920x1080 | pass | - | 1 |
| Cabinet Routes panel: warnings are count chips with a fix button (9510-routes-count-chips) | Cabinet | 1366x768 | pass | - | 2 |
| Cabinet Routes panel: warnings are count chips with a fix button (9510-routes-count-chips) | Cabinet | 1920x1080 | pass | - | 2 |
| Cabinet Routes header: routed count with more in the project (PR 2003) (9832-routes-header-count) | Cabinet | 1366x768 | pass | - | 1 |
| Cabinet Routes header: routed count with more in the project (PR 2003) (9832-routes-header-count) | Cabinet | 1920x1080 | pass | - | 1 |

## Findings

None.


Severity: S1 data loss, crash or cannot start. S2 a core workflow cannot be finished, a wrong number is shown as fact, or the window is blank. S3 everything else that is wrong or confusing. S4 polish and accessibility.

---- Scenario 2173 (Print preview > Workshop pack, cabinet-huge-enclosure.novo, 32 pages) ----

Platform linux, window sizes 1366x768, 1920x1080. 2 run(s): 2 passed, 0 failed; 1 finding(s) (0 blocking, S1 to S3).

Program: `/home/user/target/debug/kopercad`, built 1796101316 (unix time), source at git 973f22b7a3.

App: 1366.0x768.0 points at scale 1.0.

## Scenarios

| Scenario | Area | Size | Result | Findings | Pictures |
|---|---|---|---|---|---|
| Print preview Workshop: a template of over 30 pages says so and names the drawing scale (2173-print-workshop-large-template-note) | Reports | 1366x768 | pass | - | 1 |
| Print preview Workshop: a template of over 30 pages says so and names the drawing scale (2173-print-workshop-large-template-note) | Reports | 1920x1080 | pass | F-001 | 2 |

## Findings

| # | Sev | Area | Size | Title | Evidence |
|---|---|---|---|---|---|
| F-001 | S4 | Reports | 1920x1080 | 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture) | shots/2173-print-workshop-large-template-note-1920x1080-02-finding-1.png |

### F-001 S4 1 pair(s) of controls may overlap (dialogs and docks can stack on purpose; check the picture)

Scenario `2173-print-workshop-large-template-note` at 1920x1080. Kind: layout-maybe.

Steps:

1. `open qa/fixtures/cabinet-huge-enclosure.novo`
2. `wait 20`
3. `key ctrl+k`
4. `wait 5`
5. `text print`
6. `wait 10`
7. `key enter`
8. `wait 30`
9. `click_text Workshop`
10. `wait 15`
11. `expect "pages at 1:1"`
12. `expect "Plate drawing: one A3 sheet at"`
13. `shot workshop-large-template`
