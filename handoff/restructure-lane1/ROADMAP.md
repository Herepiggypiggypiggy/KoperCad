# restructure-lane1: Roadmap

Lane 1 of the restructure plan: documents describe the repository as it is. Docs only, no Rust, no behaviour change. One branch and one PR each from main.

1. #2212 `docs/README.md` index, `docs/audit/AMBITION-REVIEW.md`, release notes index.
2. #2213 handoff archive (334 folders to `handoff/archive/`), `handoff/README.md` refresh, 32 stubs.
3. This PR: `docs/ARCHITECTURE.md`, `novo-cfd` and `novo-safety` in the CLAUDE.md crate table (coordinator-owned, flagged in the PR).

Left for later: after #2212 merges, add `ARCHITECTURE.md` to `docs/README.md` and the root README map; move `TEST_REPORT.md` and `PRO-PANEL-GAP-ANALYSIS.md` to `docs/audit/` together with a comment-only change in 11 Rust files that cite them; a link-check script.
