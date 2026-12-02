# PR 2174 evidence

Code head 98274e51c9b308d286d8de865946dee9075ef18d (HEAD.txt), source at git 98274e51c9; sizes 1366x768 and 1920x1080; check_layout in every run.

- 2062-heat-preview-follows-enclosure-size: pass at both sizes (report-2062-head.md), picture in shots/ (T1 about 122 C in the preview).
- 530-learn-heat-claims (regression, preview summary): pass at both sizes (report-530-head.md).
- Baseline on clean main ca6bd95: 2062 fails at both sizes because the scene summary has no `peak` token (baseline-main-ca6bd95-2062.md). The size of the peak is guarded by the unit tests `the_preview_follows_the_enclosure_size_on_a_big_cabinet` and `without_the_enclosure_the_preview_overshoots_a_big_cabinet` (before: T1 preview 140.5 C vs 2D 116.8 C; after: 120.3 C).
