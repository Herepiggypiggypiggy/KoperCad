# Tin lessons, lane A: handoff

Written: tin201-{clean-schematic,page-structure,naming-and-tags,reuse-macros,review-your-own} (path tin-201), tin213-{numbering-schemes,wire-number-locks,renumber-safely} (path tin-213). Claims tests: crates/novo-app/src/app/lesson/claims_tin201_tests.rs, claims_tin213_tests.rs. QA walks: qa/scenarios/29200-29207.
TIN-214: written by the energy thread (five lessons, `handoff/lessons-tin-214/`). The energy engine (`novo_checks::energy`), the Calculations > Energy tab and the Inspector rows for efficiency, power factor, load profile and standby are built.
Open: needs = [] on TIN lessons until Lead (first-reading) lands; Place macro button has no anchor; wire numbering, terminal and tag renumber windows have no anchors or signals; no macro-saved signal.
Traps: touch crates/novo-app/build.rs after editing lessons; use fresh --out dirs; scripts/qa.sh on Linux needs apt packages openbox mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0 xvfb.

Norms rule (the owner, 2026-12-15): norm content only from norms we hold (handoff/norms). Not held: IEC 81346, 60617 (only a third-party table), NFPA 79, 60034-30; so held back: iec81346-tags, drawing-standard (IEC vs NFPA), motor efficiency classes.
Not ticking by real input: the F2 rename popup sends no command (naming-and-tags rename is a try-it step); the Place macro button has no anchor (reuse-macros place is a reading step).
Capstone tin-capstone and tin-selfcheck: written last, after lanes B to F land.
