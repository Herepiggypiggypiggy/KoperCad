# Restructure lane 6: test layout and speed
Rule kept: no test deleted, skipped or weakened; every split proved by an exact id mapping from `cargo nextest list`.
DONE (all merged): #2244 baseline doc, #2246 count corrections, #2343 third-party crates at opt-level 2 in dev, #2355 Windows job 60 min,
#2360 shared test_support (drive_with_cabinet), #2362 44 novo-tests files into one binary (tests/suite), #2437 gate1_tests split (8 topics),
#2454 cabinet tests split (8 topics), #2462 view3d tests split (6 topics), #2465 novo-core at opt-level 2 (text-conflict tests 120 s to 17 s),
#2466 identity cache test no longer wall-clock dependent.
NOT DONE, on purpose: heat what-if tests (23 tests, about 200 s of CPU): the time is the novo-thermal solver itself (already opt 3, novo-layout opt 3 changed nothing);
speeding them up needs a cheaper quick() ladder (changes what is tested) or serialising the solver result across processes (touches novo-thermal types). Coordinator said leave them.
IDEAS if more speed is wanted: hostile_inputs (about 50 to 90 s) and learn replay (about 50 s) are single long tests; check which crate they spend time in with the same opt-level experiment (add `[profile.dev.package.<crate>] opt-level = 2`, time one test alone).
