# QA baseline thread: handoff

Branch claude/project-thread-pw690w. One PR with the scenario fixes and the review-note focus fix.
Evidence: qa/pr<N>-<sha8>/ in the PR.
Resume: scripts/qa.sh run qa/scenarios/<files> --out <dir> (needs xvfb openbox mesa-vulkan-drivers libxkbcommon-x11-0; the Controllers add-on wasm build error in qa.sh output is harmless here).
Traps: the 3D Heat panel floats at a different x per window size (1366: about 870, 1920: about 1420), so scroll points are per size. Palette-started windows are drawn disabled for their first frame; a one-shot request_focus is lost.
