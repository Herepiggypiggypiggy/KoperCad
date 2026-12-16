# Handoff: unowned lessons (Tin capstone, Koper thesis)
Written: tin-selfcheck-faults, tin-selfcheck-protection, tin-capstone (paths tin-capstone), koper-selfcheck, koper-thesis (path koper-thesis), all graded by engine gates, EN and NL. ALU-304 is not here: PR 2953 owns it.
Walks (real input, each ends on Done): QA 29700-29702, 4516, 4517 (hand-written; the generated ones stop at graded steps).
Traps: a design review opens a flawed project, so a checks gate after a review is unreachable (koper-selfcheck puts checks first; koper-thesis handover reads the review only). The Calculations window toggles with Ctrl+K, so reopen it only after Escape. MCC calcs need breaking capacity, curve and length per circuit.
Tests: claims_tin_graded_tests.rs proves each lesson finishable on its example.
Not written (standards not held): ALU-302 guard locking, two-hand, enabling, muting.
