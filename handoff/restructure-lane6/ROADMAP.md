# Restructure lane 6: test layout and speed
Scope: faster, tidier tests with identical coverage. Never delete, skip or weaken a test; G2 needs identical test counts (8781 run, 48 ignored on main c0fbaee, excluding novo-cfd).
Done: PR 1 baseline measurement (docs/testing/test-speed.md).
Next, in order:
1. CI test jobs: debug info off (CARGO_PROFILE_DEV_DEBUG=0). Touches ci.yml (lane 9 owns it after #2206: coordinate).
2. novo-app tests: cache repeated heavy set-up (heat_whatif_tests answered(), lesson replays) per binary.
3. Shared test helper module (drive_with_cabinet from view3d_tests.rs, 127 refs) before lane 4B moves view3d.
4. Fold many small integration binaries of novo-tests into fewer binaries only with identical counts.
5. Split gate1_tests.rs and cabinet_tests.rs by topic; docs/testing tier notes.
Open: tests under app/*_tests.rs move with lane 4B, not separately.
