# Lane 7 handoff
State: done. PR 1 #2217, PR 2 #2254 (gate), PR 3 #2257 (golden outputs, public items) merged; follow-up PR empties the pending list (gate is 64 scenarios, green on main 16f3fcbb, both sizes, 2611 s).
Use: scripts/qa-gate.sh --out /mnt/project-files/qa/pr<N>-<sha8> (G4), scripts/qa-gate.sh smoke --prove --out DIR (self-test), scripts/golden-outputs.sh --check (G5), scripts/public-items.sh --out/--diff (G3), scripts/qa-index.sh (INDEX.md), scripts/qa-alias.sh (old scenario names).
Traps: the gate takes about 44 minutes (software GL, 4 cores); Linux needs xvfb openbox mesa-vulkan-drivers libxkbcommon-x11-0. Evidence stays on the mount, never in qa/. qa/gates/timings.tsv changes when a PR legitimately changes scenarios. The golden-outputs hash file is gone (2026-12-11): G5 compares with the base commit; an intended output change uses the label `golden-outputs-change`.
Coordinator: session_015gECXVBWao14BXkuJTVNx2.
