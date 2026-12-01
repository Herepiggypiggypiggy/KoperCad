# PR #2135 evidence, code at git 723d0ac76208159d44136c60d3a76085030e851a (HEAD.txt)

Baseline: clean main 6e238a4daaeab1486710a2be053c15a8bc27b72d, same scenario sets on both sides (calc, protection, standard, sccr, circuit, busbar, 9106), 1366x768 and 1920x1080.

- 90 runs exist on both sides; 88 have the same result.
- Red on this head and not on main: none.
- Red on both (pre-existing, unrelated): 6 runs (busbar and circuit scenarios).
- Red on main only: 91051 at both sizes. That is a leftover copy of scenario 91051 in the baseline checkout, run before #2115 landed there; it is not a change in this PR.
- New scenarios 91060 and 91061 pass on this head at both sizes and FAIL on clean main at both sizes: 91060 expects "4 power components counted" (main counts 3 and treats the 50 kA fuse as a default), 91061 expects "(estimate)" (main shows a lone asterisk). Pictures from main: main-6e238a4d/shots/.
- S4 layout notes in the reports are the stacked dialog and dock, as in earlier PRs.
- Unit tests added: panel rating equal in Calculations and Protection (tests/calc_view.rs), pair-table cap and unmatched names (calc/selectivity.rs, calc/spec.rs), circuit bound-only row (existing calc tests still pass).
