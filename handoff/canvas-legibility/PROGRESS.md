2026-12-07 16:xx UTC canvas legibility PR 1: horizontal cabinet tags with leaders, closer schematic fit (57% to 83% on the example), theme tag colour.
2026-12-07 UTC fit change taken out of #2531 (16 scenarios shift, card overlap); tags and colour only.

## 2026-12-31 big page speed test
Placing 10k notes was quadratic since #4037 (every note looked through 20k changed boxes); fixed with `geom::ChangedBoxes`. `model_perf` debug limits are now in units of a reference run and by growth (2.5k vs 10k), not wall time.
