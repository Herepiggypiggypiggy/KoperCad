# PR 2116 QA evidence (macro library fixes)

Source at git 448285ee27e8fbf8d1d26c2e32ae9ab926c73975 (PR head, code sha 448285ee). Pictures: `/mnt/project-files/qa/pr2116-448285ee/` (not committed, repo is public).
Scenario 21160, `scripts/qa.sh --only 21160`, check_layout in both runs, Linux, xvfb.

## With the PR: 2 of 2 pass (source at git 448285ee27e8fbf8d1d26c2e32ae9ab926c73975)

| Size | Result |
|---|---|
| 1366x768 | pass |
| 1920x1080 | pass |

- Both error rows are on screen above the list: `Future.kcmacro: made by a newer KoperCAD (format 99, this one reads 2)` and `Broken.kcmacro: not a macro file (...)`.
- Typing "Power supply" in Search narrows the list and "Power supply 24 V" selects. Rename then types into the rename field (`click_text "" TextInput #2` picked the right field: Search still reads "Power supply", the rename field took "../../evil"). Status line: `Rename failed: '../../evil' cannot be a macro or folder name: it must not start with a dot (the library hides such files)`. Picture `head/...-03-rename-refused.png` at both sizes.
- check_layout reports S4 "2 pair(s) of controls may overlap" in the first picture at both sizes. I looked at the pictures: the controls are separate and fully visible, a false positive from the scrolling list. Not a blocking finding.

## Baseline on clean main 24d144cc (guard must fail): 2 of 2 fail

Main app code at 24d144ccf5 (source at git 24d144ccf5) with only the PR's test files added (crates/novo-cli QA step `macro_library`, scenario 21160, fixture qa/fixtures/macros-broken), because the step does not exist on main.

| Size | Result | Failed expects |
|---|---|---|
| 1366x768 | FAIL | Broken row, Future row, "must not start with a dot" not on screen |
| 1920x1080 | FAIL | the same three |

So the scenario fails on main and passes on the PR head. Pictures in `baseline-main-24d144cc/`.

No app bugs found.
