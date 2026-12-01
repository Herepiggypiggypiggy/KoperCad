# PR 2076 evidence, source at git fff839867bb624f29815058bfaa1c7aa8a34b799

Sizes 1366x768 and 1920x1080, check_layout in 2049/2049b before the edits (the refusal message is transient) and in 2050/2050b.

- 2049-device: 1 run(s): 1 passed, 0 failed
- 2049b-device: 1 run(s): 1 passed, 0 failed
- 2050-heat: 1 run(s): 1 passed, 0 failed
- 2050b-heat: 1 run(s): 1 passed, 0 failed
- 2006a: 1 run(s): 1 passed, 0 failed
- 2006b: 1 run(s): 1 passed, 0 failed

## Regressions
Related scenarios 2006a and 2006b (Size the enclosure, Power loss missing) pass at both sizes. 2006a at 1366x768 lists one non-blocking S4 overlap in the Size the enclosure panel (not touched by this PR; the panel-height item is on the heat list).
Pictures are small JPEGs (project mount refuses writes).
