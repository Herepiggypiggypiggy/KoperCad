2026-12-02 13:40 UTC investigated: walls drawn but on the shared scale; added outer field, Faces menu, own wall scale, hover readout, Look at rear; tests green, QA running
2026-12-02 14:40 UTC PR #2239 opened, head 3e8a4d55, QA 2230 passes at both sizes, evidence in qa/pr2239-3e8a4d55; waiting on odd lead and Main B
2026-12-03 #2239 merged. #2334 (Peel and Section in the Faces menu; Peel off by default, Section keeps its last plane) open, CI green at d3402abb, evidence for code b1a848b1 in the tarball pr2334-b1a848b1 (scenarios 75, 1810, 1641, 50 also fail on clean main b02a5eb0, not from this PR).
2026-12-04 Rear wall behind the plate: PR from claude/heat-rear-wall-map (solver field plate_wall, drawing, hover, own scale, Faces entry "Wall behind plate", off until asked); QA 2251 passes at both sizes, fails on clean main.
2026-12-04 All three merged: #2334 Peel and Section in the Faces menu, #2409 rear wall behind the plate ("Wall behind plate" in Faces), #2410 held colour scale kept in the project. Known main failures in the heat family, not from these PRs: scenarios 75, 1810, 1641, 50 (and 110 at 1920x1080 times out in the debug build).

2026-12-04 Follow-up PR: root causes of scenarios 75, 1810, 1641, 50 (see HANDOFF). 110 passes with a 2400 s limit (0 failed at both sizes); it is slow in the debug build, not broken.
