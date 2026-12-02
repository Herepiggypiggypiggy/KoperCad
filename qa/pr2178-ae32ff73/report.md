# PR 2178 evidence

Code head ae32ff73e196e606ddd72b00279104179032c340 (HEAD.txt); sizes 1366x768 and 1920x1080; check_layout in every run.

- 2062-heat-preview-follows-enclosure-size (now waits 40 s for the worker): pass at both sizes, source at git ae32ff73e1 (report-2062-head.md), picture in shots/.
- 530-learn-heat-claims (regression): pass at both sizes (report-530-head.md).
- No failing-on-main guard: a worker panic cannot be provoked from a scenario. The unit test `a_worker_that_panics_is_not_retried_for_that_cabinet_but_the_next_edit_respawns` is the guard. Regressions baselined on clean main (#2177 merged, both scenarios pass there).
