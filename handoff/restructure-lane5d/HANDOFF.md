# Lane 5d handoff

PR 1: #2221 merged (lib.rs split).
PR 2: qa.rs split into src/qa/{mod,scenario,checks,steps,runner,report,tests}.rs. Generator used: line ranges of qa.rs at main 6f828e9e (script kept in this folder as golden/split-qa-gen.py is not needed again; the move is committed).
Proof recipe: build main and head cli (cp each as `kopercad-cli` in its own dir), `golden/golden.sh <bin> <outdir>` (needs /tmp/5d/example.kopercad from novo_tests::motor_starter) and compare `cat files.sums run.sums | sha256sum`; qa smoke: `kopercad-cli qa run qa/scenarios/{01..08,20,30}-*.qa --app <kopercad> --root <repo> --out <dir>` with each cli, compare results.json without timings. Needs apt: openbox mesa-vulkan-drivers libvulkan1 libxkbcommon-x11-0 (apt-get update first).
Traps: cloud disk fills (set CARGO_PROFILE_DEV_DEBUG=0, delete target/debug/incremental and big test binaries); branch push for PR 2 needs a branch other than the READY PR 1 branch.
Open items: lane 5d done after PR 2 merges. Optional later: move addons/audit/eplan/macros/parts/testuser into commands/.
