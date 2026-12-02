PR 2219, code head 112212f6ad17842ece1299daa10c74fbdfd873e7 (112212f6). Evidence rebuilt from this exact head; HEAD.txt is the code sha.
Main baseline: 262bff8e4683da9493139c8c40132cf8dc617dbf. Its crates were swapped into the work tree, so main/report.md prints the work-tree sha 112212f6.

| Scenario | clean main | this head |
|---|---|---|
| 20921 (Touch, 1366x768, guard) | FAIL (Simulate on screen, Help missing) | pass |
| 20922 (Touch, 1920x1080, full search field and Help stay) | pass | pass |
| 725-menu-trim 1366x768 and 1920x1080 | FAIL Section plane on screen | FAIL Section plane on screen (same finding, red on main too: main/report.md) |

Pictures are on the project mount at qa/pr2219-112212f6/ (shots-head, main/shots).
