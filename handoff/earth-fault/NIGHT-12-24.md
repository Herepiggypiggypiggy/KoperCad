# Night work on the calculations, 12-24 (paused 23:55Z at the coordinator's request)

## PR stack, in merge order
1. PR 3503 (crane kit, not ours).
2. PR 3564, every conductor judged on its own current (claude/judge-every-conductor). Draft.
   Local head ce2972fe (main + 3503 head 8832afa6 merged) is NOT pushed: both privacy screeners
   must clear it first. Screening files: project files handoff/privacy-screen/incoming/pr3564-ce2972fe.*
   After clearance: push, add "Privacy: both screeners cleared <head>" and "merge after 3503" to the
   body (the crane paragraph there is out of date: 3503 fixes the thin leads), mark ready.
   If the container was lost, fetch the commit from the .bundle in that folder.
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
