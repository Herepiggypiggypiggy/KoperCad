# Handoff ALU-301 (Aluminium lead thread)
State 2026-12-15 22:10Z. Branch `claude/project-thread-ffyjkg` on Herepiggypiggypiggy/kopercad, built on the safety thread's PR 2895 head (6d4846e5a). Draft PR 2922 (base = the 2895 branch, retargets to main when 2895 merges; un-draft and post the head SHA then; assigned to the owner, review request not possible as author).

Landed on the branch (all tested, clippy clean):
- Engine: `safety` check reads one block (`block = "sensor|logic|actuator"`) and computed rating fields (`achieved_pl`, `required_pl`, `achieved_sil`, `required_sil`, `met`) through `Facts.safety_ratings`; solve op `set_safety` (unused by the five lessons, kept and tested); `ctrl+a` style keys in solves; QA generator writes `type_text` steps.
- App: anchors `safety.<sensor|logic|actuator>.category.<b|1|2|3|4>`, `.dc`, `.ccf`, `.value`, `safety.duty.cycle`, `safety.result`, `safety.limited_by`, `safety.copy`; the Safety window scrolls a control the open lesson step points at into view.
- Lessons (status early) in assets/lessons: alu301-pl-calc, alu301-parts-data, alu301-sil-route, alu301-two-routes, alu301-estimate-honesty; path alu-301 in paths.toml, programmes.toml ALU-301 path; claims in crates/novo-app/src/app/lesson/claims_alu_301_tests.rs (incl. a Table 6 comparison); QA scenarios 4300-4304 (block 4300-4319 is mine).
- All five start from `@example` and its stored function "Motor stop ..." (illustrative values, stop button B10d 150 000, contactor 1 300 000); no new example needed.

Norm rule kept: levels quoted are compared with ISO 13849-1 Table 6 in a test; cells where the engine and Table 6 differ (category 2 DC low, category 3 DC 99 %) are not quoted. The "Limited by" sentences of the app come from norms we do not hold (ISO 14119 etc.), so no lesson quotes them.

QA: walks 4300-4304 pass at 1366 and 1920 (qa/alu301-walk4 on the mount; findings in FINDINGS.md). Open: full workspace tests and full QA gate (crates/novo-cli touched), status early -> ready after the laptop walk, held-back list for the whole level (sent to coordinator, not all threads reported), IEC 61508 and 61000-6-2 notes not written.
Traps: typing into a number field appends unless Ctrl+A first (solves do `ctrl+a`); quality --strict shows 82 pre-existing findings on this base (not alu301); run `touch crates/novo-app/build.rs` after lesson edits.
