# PR 2069 evidence, source at git db1b82c90a9fa7da8b108c54d7ce4b8d5ee6a527

Sizes: 1366x768 and 1920x1080, check_layout in every scenario; app built from this head (scenario-only commits after de5c85cf).

- 2047-heat: 1 run(s): 1 passed, 0 failed
- 2048-heat: 1 run(s): 1 passed, 0 failed
- 135-3d: 1 run(s): 1 passed, 0 failed
- 135b-3d: 1 run(s): 1 passed, 0 failed
- 2041-heat: 1 run(s): 1 passed, 0 failed
- 18110-status: 2 run(s): 2 passed, 0 failed
- 636-heat: 2 run(s): 2 passed, 0 failed
- 1631-sim: 2 run(s): 2 passed, 0 failed

## Regressions
First runs of 18110, 636 and 1631 failed on wording this PR changes on purpose (cancelled run says 'Heat not converged', empty cabinet says 'Nothing to heat'); the scenarios were updated and now pass. 1631 also clicked the top Simulate menu by mistake at one size; fixed to the panel button. 1631b is a rerun record of that earlier failure, not kept.

Pictures (small JPEG) are in shots/ because the project mount refused writes; full-size shots and the other scenarios are in the run folders and can be copied to the mount when it is back.
