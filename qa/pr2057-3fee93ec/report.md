# PR 2057 evidence, head 3fee93ec9f97bd75bb4ef0372a911cf7085db342

Source at git 3fee93ec9 (the app was built from this exact head). Window sizes 1366x768 and 1920x1080 (the place palette also at 800x600 and 680x400). `check_layout` is in every scenario.

| Scenario | Size | Result |
|---|---|---|
| 186720 folder symbol drawn after save and reopen | 1366x768 | pass, before/after pictures show the same symbol |
| 186722 same at 1920x1080 | 1920x1080 | pass |
| 186721 place palette fits a small window | 800x600, 680x400 | pass; one S4 "controls may overlap" note: the palette floats over the tool rail on purpose |
| 34-reopen-fit (reopen regression check) | 1366x768, 1920x1080 | pass |

Not rerun: the whole scenario suite. The changes touch the symbol folder loader, the place palette size, the Parts quality tab and the custom device save; baseline failures on clean main were not recomputed for scenarios outside these areas.

Pictures are in `shots/`.
