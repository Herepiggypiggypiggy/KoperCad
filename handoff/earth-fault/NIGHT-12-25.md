# Night work on the calculations, 12-24/25

## PR stack, in merge order
- PR 3615 single-phase ampacity (ready).
- PR 3564 every conductor judged on its own current. Merge after PR 3503. Head ce2972fe pushed;
  707ddb87 (3503's format fix, clears the lint failure) is local, screener A cleared it, B pending.
  Push only after B clears it, then mark ready when CI is green.
  Screening files: project files handoff/privacy-screen/incoming/pr3564-707ddb87/.
- PR 3854 which check decided the suggested section.
- PR 3859 calculation report (on 3854).
- PR 3878 Power quality tab: harmonics and neutral.
- PR 3881 current transformer burden (on 3878).
- PR 3886 capacitor resonance (on 3881).
- PR 3893 generator: instantaneous trip that cannot fire.
- PR 3903 earth fault loop through a terminal (bug fix).
Also open: PR 3519 (RCD through potentials), synced to 57da3cb8 on 12-25 05:40Z and sent to Main B.
It changes the same walk in earth_fault.rs as PR 3903: merge 3519 first, then merge main into 3903.

3564, 3615, 3854 and 3859 touch calc_checks.rs / calc_view.rs: expect small merges.
Stacked drafts keep their base branch until the one below merges; retarget to main then.

## Before ready
- 3878 to 3886: a screenshot of the Power quality tab (1366x768 and 1920x1080).
- ALU-308 lessons (harmonics, metering-ct, power-factor, generator-supply) can now use these; tell the
  lessons writer once merged.

## Ideas left
- Generator: sub-transient fault currents as a supply mode, decrement, changeover interlock rule.
- Harmonics from the drives of the project instead of typed currents.
