# PR 2075 evidence

Source at git 1cee0a66b73609a7e0de11d7c9e045d41386944b (clean tree, built and run from this head).

Where: Export PDF with options > 3D picture of the cabinet > Heat picture too (needs a heat result from 3D > Heat).

| Scenario | 1366x768 | 1920x1080 |
|---|---|---|
| 186911 heat picture (new) | pass | pass |
| 186853 3D picture | pass | pass |
| 186871 print preview picture | pass | pass |
| 186891 view and door | pass | pass |
| 21-print-preview | pass | pass |
| 51-pdf-options-eplan-files | pass | pass |

check_layout runs in 186911 at both sizes; the only note is S4 (stacked docks at 1366, on purpose). No scenario failed, so no regression needed baselining on main. heat-page-in-pdf.png is page 2 of the kept PDF: devices tinted, colour key 35 to 97 C, estimate and render notes.
