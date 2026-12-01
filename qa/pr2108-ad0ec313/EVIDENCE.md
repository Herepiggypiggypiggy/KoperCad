# PR 2108 evidence

Source at git ad0ec3138be8abbaf13fffb06f960abc8ccafbcd (see HEAD.txt). Baseline: clean main f2edb9c04f, reports in `baseline-main-f2edb9c0/`.
Scenarios 2413, 36, 7371, 7391 and 7391b: all pass at 1366x768 and 1920x1080 on this head (2413 and 7391b are 1920-only, 7391 is 1366-only by their @sizes); all fail on clean main. `check_layout` ran in 7371, 7391 and 2413 and found nothing. Pictures in `shots/`. No results.json or logs committed.
