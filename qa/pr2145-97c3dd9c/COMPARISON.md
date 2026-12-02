# PR #2145 evidence, code at git 97c3dd9c9ef4a08ab0b1fba8751fc09eca546c0e (HEAD.txt)

Baseline: clean main 6e238a4daaeab1486710a2be053c15a8bc27b72d. Sets run on both sides at 1366x768 and 1920x1080: safety, emc (101 scenarios), 9107.

- 113 runs exist on both sides; 89 have the same result.
- Red on this head and not on main: none.
- Green on this head and red on main: 24 runs. They are the EMC fix-preview scenarios that lost their caveat text on main (150, 150b, 222, 420, 421, 450, 452, 460, 461, 470, 471, 1584) and the two new scenarios 91070 (DCavg 120 stays 120 and the project is not marked changed) and 91071 (26 chips wrap).
- Red on both: 70-safety-plc-network-symbols at 1920x1080 (symbol iec/safety/light_curtain_rx missing in the project data). Not touched by this PR.
- Pictures from main for the new scenarios: main-6e238a4d/shots/. Summary files of both runs are in this folder.
- Unit tests added in crates/novo-checks/tests/safety_functions.rs: unknown labels are not rated and raise a problem; a function with no blocks says so.
- Note: the branch is based on main 5dbcade, which is newer than the baseline checkout 6e238a4d; no file this PR changes was touched between them.
