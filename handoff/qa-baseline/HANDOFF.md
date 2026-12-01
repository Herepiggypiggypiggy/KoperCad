# QA baseline thread: handoff

Branch claude/project-thread-pw690w. One PR with the scenario fixes and the review-note focus fix.
Evidence: qa/pr<N>-<sha8>/ in the PR.
Resume: scripts/qa.sh run qa/scenarios/<files> --out <dir> (needs xvfb openbox mesa-vulkan-drivers libxkbcommon-x11-0; the Controllers add-on wasm build error in qa.sh output is harmless here).
Traps: the 3D Heat panel floats at a different x per window size (1366: about 870, 1920: about 1420), so scroll points are per size. Palette-started windows are drawn disabled for their first frame; a one-shot request_focus is lost.

Batch 2 traps: 3D click points depend on the camera and the right dock width (1366: cube front face 975,124, K1 376,360 in the front view); a pick opens the docked Position panel, a dock change refits the view (now the whole cabinet). Painted text (wire step strip) cannot be matched by expect; use expect_scene. Heat opens with an automatic Thorough run: scenarios that edit Vents first click Cancel and switch Auto off.
