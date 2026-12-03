# Restructure lane 6: test layout and speed
Rule: never delete, skip or weaken a test; G2 needs identical counts.
Done: #2244 baseline, #2246 corrections (merged). #2343 opt-level 2 for third-party crates in the dev profile (open).
Next: shared test helper module (drive_with_cabinet from view3d_tests.rs, 127 refs) before lane 4B moves view3d; fold small integration binaries only with identical counts; split gate1_tests.rs and cabinet_tests.rs by topic; docs/testing tier notes.
Not needed: CI debug info (already line-tables-only). nextest is per-process, so OnceLock caches do not share work between tests (heat_whatif_tests runs a 16 s solver in about 15 tests).
Open: wasmi crash below.
