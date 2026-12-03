# Restructure lane 5e: split oversize leaf-crate files

Scope: pure moves, no behaviour change, public paths unchanged (`pub use`), identical test counts. One file per PR, no stacked PRs, at most two open PRs from this lane. Not touched: novo-canvas model.rs (5a), novo-workflow commands (5b), novo-editor (5c), novo-cli (5d), novo-app (lane 4).

Done (merged): novo-pdf workpack (#2232), novo-view3d widget (#2236), novo-checks single_line (#2237), novo-parts dataportal (#2265), novo-checks standards/shared (#2267), novo-view3d render/mod (#2274), tests: novo-reports (#2275), novo-terminals (#2280), novo-core (#2282).

Complete as of 2026-12-03. Done since the list above: novo-layout workpack (#2290), novo-parts cadmatch (#2292), novo-cfd flow/solver (#2344). Original next-list, now done:
1. novo-cfd/src/flow/solver.rs (1,900): split the file only, no numerics change; `solver/steady/` is a deliberate second path. Waits for #2239.
2. novo-parts/src/cadmatch.rs (1,833). Waits for #2238.
In review: novo-layout/workpack.rs (#2290). Later candidates from the biggest-files list: novo-core/project.rs (WS-02 owns), novo-workflow/language.rs (lane 5b area, ask first).
