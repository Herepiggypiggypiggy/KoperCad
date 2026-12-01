# PR 2069 evidence, source at git da8c17c2b704f07372db2f199978d9181e901e21

Merged head (main merged in, conflicts in 135, 135b, 636 resolved to main's version plus this PR's wording). Sizes 1366x768 and 1920x1080, check_layout in each scenario.

- 2047-heat: 1 run(s): 1 passed, 0 failed
- 2048-heat: 1 run(s): 1 passed, 0 failed
- 135-3d: 1 run(s): 1 passed, 0 failed
- 135b-3d: 1 run(s): 1 passed, 0 failed
- 636-heat: 2 run(s): 2 passed, 0 failed
- 18110-status: 2 run(s): 2 passed, 0 failed
- 1631-sim: 2 run(s): 2 passed, 0 failed

## Regressions
None on this head. 18110 and 1631 expect 'Heat not converged' only where a run was cancelled and 'Heat done' for a converged run; 636 expects 'Nothing to heat'. 135 and 135b dropped the 'Cooling selection' open and scroll steps because Cooler layout is reachable without them now.
Pictures are small JPEGs (project mount refused writes).
