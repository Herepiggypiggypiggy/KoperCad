# PR 2063 evidence: STEP colours and PE terminal strips in 3D

Source at git 34b55bdc. Linux, Xvfb with software Vulkan (llvmpipe), debug build.

## New scenarios (all pass, check_layout 0 findings)

| Scenario | Sizes | Shows |
| --- | --- | --- |
| 20630-3d-step-colours | 1366x768, 1920x1080 | K1 with the synthetic coloured STEP (`qa/fixtures/library-colours`): body blue, one block orange, one face green. Pictures: `shots/20630-*` |
| 20631-3d-pe-terminal-strip | 1366x768 | `qa/fixtures/cabinet-pe-strips.novo`: -X1 has two PE terminals (yellow with green band), -X2 has none (normal colour). Picture `shots/pe1366-near.png` |
| 20632-3d-pe-terminal-strip-1920 | 1920x1080 | same at 1920x1080, `shots/pe1920-near.png` |

The coloured model is generated (a copy of the existing synthetic 3RT2016 model with STYLED_ITEM colours); no vendor CAD file is in the repo. The face colour (green) beats the solid colour on its face only.

Note: PE band is by terminal order with equal widths, so it is a render, not exact width (5 terminals, 2 PE: 4 of 10 ribs).

## Existing 3D scenarios, head against clean main

Same 7 scenarios (11 runs: 52, 7605 x2 sizes, 7630, 18080, 1599 x2, 110 x3, 1730) run with the app built from clean main (1c722a6) and from this head, 1366x768 (some scenarios fix their own other sizes).

- Result: both 11 runs, 0 failed, the same 5 findings, all S4 "controls may overlap" hints, the same text on both.
- Pictures compared pixel by pixel (42 pairs): 27 identical or under 200 pixels apart; 15 differ. The differences are the heat scenarios (110, 1599 heat-on: the solver and its animation are on the wall clock, so frames differ run to run), a status-bar strip (1599 start) and a small panel strip (7605, 309 pixels). Scenes without heat (52, 7630, 18080, 1730) are identical to main.
- A full sweep of all 134 3D scenarios was not run: about 3 minutes per run here.

Not covered: Windows GPU. CI Windows runs clippy and tests only.
