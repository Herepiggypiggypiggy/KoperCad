# Night work on the calculations, 12-24 (paused 23:55Z at the coordinator's request)

## PR stack, in merge order
1. PR 3503 (crane kit, not ours).
2. PR 3564, every conductor judged on its own current (claude/judge-every-conductor). Draft.
   Head ce2972fe (screened by both, pushed 12-25 00:08Z). Mark ready once CI is green; merge after 3503.
3. PR 3615, single-phase ampacity (claude/single-phase-ampacity, from main). Draft. Run the
   example gates and goldens before ready: the voltage drop of control circuits can change.
   It touches calc_checks.rs like 3564, so expect a small conflict.

Also open: PR 3519 (RCD through potentials).

## Remaining list, one PR each
- Cable sizing helper: smallest section that passes every check, naming the deciding check.
- Calculation report with every formula and input.
- Harmonics and neutral loading (NEN 1010 table 52.E.1 and 524.2, handoff/norms/).
- Generator supply (first check which held standard notes cover it).
- Gaps in selectivity curves, fault currents and motor-start drop (these mostly exist).
- Check: earth_fault.rs walk treats a jump across a terminal as free and may skip that cable's
  resistance. Write a failing test first.
