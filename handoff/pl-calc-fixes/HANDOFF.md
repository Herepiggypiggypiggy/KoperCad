# PL calculation fixes: handoff
Code: `crates/novo-safety/src/subsystem.rs`, tests `crates/novo-safety/tests/iso13849.rs` (ifa_example_* tests, own numbers, example numbers cited).
- Channels are capped (100 y, 2500 y for cat 4) before symmetrising.
- Cat 3 may reach PL e only with high MTTFd and high DCavg.
- Two-channel PFHd = 1.27 (1-beta)^2 lambda^2 t_ce + beta lambda; the 1.27 is a fit to examples 17, 21 and 22, not Table K.1. Cat 4 anchor 2.47e-8 still within 15 %.
- Users see it in Check > Safety functions (PL, PFHd).
