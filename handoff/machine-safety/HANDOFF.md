# Machine safety (lane D) handoff, 2026-12-07

Branch claude/project-thread-dx3w5w in kopercad, two commits pushed, no PR yet (no stacked PRs: wait for lane A PR 2518, head 805b8e9, to merge, then rebase).

State: engines, project checks, two rules and the Safety window fields are built and tested (novo-safety 28 tests, novo-checks safety_functions 16, standards 88). novo-app builds. Not yet run: workspace clippy, full workspace tests, real-app QA, gate, golden --check.

Resume: `export CARGO_TARGET_DIR=/tmp/tgt; cargo test -p novo-safety -p novo-checks`; app build takes ~12 min cold.
Where the user finds it: Check > Safety functions (Route, Stop function, Reset), Issues list, Standards report (rules estop-reset, coil-return) when IEC 60204-1 is selected.
Estimates: SIL route is labelled estimate; formulas are the usual closed forms, validated by hand-computed cases in crates/novo-safety/tests/iec62061.rs, not against SISTEMA or a licensed copy.
Traps: new SafetyFunction defaults to kind estop (needs a stop category or it raises a problem); example project function is set to kind other. `Block` literals exist in app/example, so do not add Block fields without updating it. Golden s0 now has latching=true.
Contacts: norms thread cmsg_01TV2QyH4AYw9X2aTmgUsuhCR76eLNMqcm8t9cHPwwVJzo checks clause claims; Cogs thread for relay models.

Update 2026-12-07 (later): coil-return failing/unknown tests, SIL route in copy-as-text and PDF report and sheets (own disclaimer), fix hints for the two rules, two independent SIL cross-checks (exact 1oo2 average, beta-times-lambda). Clippy clean on safety, checks, reports, app; lib and standards tests pass.
Still open: a PUBLISHED worked example. Web hosts (manualsdir.com for the Beckhoff TwinSAFE manual, ez.analog.com) were not reachable from the cloud session; the Beckhoff relay-pair examples (beta 10 percent, PFH = beta*(PFH1+PFH2)/2 style) are the lead. Needs an allowed host or a PDF on the mount.

Backlog (the owner, 2026-12-07): the Siemens SIL 3 E-stop example (S7-1500F, doc 21064024, detection PFHD 1.19e-10, reaction two contactors 7.30e-9, CCF 0.1, 175000 h) is a LATER check; he has no Siemens account now. Do not wait on it. Add it as a test when the PDF is on the mount under research/, and look for other published cases meanwhile.

2026-12-07: norms thread read IEC 62061:2005, ISO 13850:2006 and 60204-1:2018: formulas, beta steps, SFF table, PFH bands and PL to SIL confirmed; clause pointers fixed (estop-reset 9.2.3.4.2, coil-return 9.4.3.1.2, both Checked). Not modelled: 13850 4.1.1 priority and 4.4.4 device-fault rule; coil-return exception for protective device contacts. Siemens published case still on the backlog.
2026-12-07 follow-up: coil-return exception for protective devices (overload, breaker, fuse) done; nits (no SIL wording, route banner) done. Remaining: 13850 4.1.1 priority and 4.4.4 device fault, Siemens case, Cogs relay models.
2026-12-07: stations and label rules done. Remaining: Siemens case, Cogs relay models into safety simulation.
2026-12-07: estop-priority rule done (own summary /mnt/project-files/handoff/norms/iso-13850.md; 2006 edition, a newer exists). Remaining: per-station device count (4.4.2, needs station data), actuator labels 5638 (4.4.6), Siemens case, Cogs relay models.
