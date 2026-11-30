# Router widening QA

Source at git 73af8f7d (HEAD.txt has the full sha). Pictures: `/mnt/project-files/qa/pr-router-73af8f7d/router/shots/`, 1366x768 and 1920x1080.

- 2020-router-busy-rows: smoke only (an accepted facing wire is drawn, no "run along" refusal), pass at both sizes, check_layout clean. The busy-rows case itself is the unit test `a_busy_band_of_rows_is_crossed_at_the_nearest_free_row` (rows taken three steps either way: route takes the next free row; all twelve taken: still refused).
- novo-editor tests pass; novo-app lib tests 2422 passed, 0 failed.
- Not shown in a picture: the lighthouse refusal itself (no project file for it).
- main at 5bc7ecbc did not compile (novo-checks ALL length 78 vs 79 entries); this PR carries that one-line fix.
