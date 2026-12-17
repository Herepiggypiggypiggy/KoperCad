# Machine safety (lane D) roadmap

Scope: IEC 62061 SIL route beside ISO 13849-1, stop category per safety function (IEC 60204-1 9.2.2), ISO 13850 emergency stop rules, control circuit fault behaviour (60204-1 9.4), device colours (10.2/10.3, already built, see below).

Done on branch claude/project-thread-dx3w5w (not yet a PR; waits for lane A PR 2518):
- novo-safety: `sil.rs` (Sil, Arch A/B/C/D, beta from CCF score, PFH formulas, SFF/HFT claim limit, series combine), `stop.rs` (StopCategory, stop_findings).
- novo-checks::safety: SafetyFunction fields route, required_sil, kind, stop_category, stop_delay_s, reset, restart_on_reset, latching (all serde default; old projects read). Rating has sil_blocks, sil_total, stop.
- standards: iec60204.estop-reset and iec60204.coil-return (shared/machine.rs).
- Safety window (Check > Safety functions): Route, required SIL, stop function, category, reset fields.

Next, in order:
1. After PR 2518 merges: rebase, give the two new rules clause entries in IEC_CLAUSES (reference.rs), open the PR (name where the user finds it).
2. Negative test for coil-return (golden with the 0 V return moved into a contact).
3. Copy-as-text and the PDF sheets (app/safety/report.rs, rating_text) still print the PL route only; add the SIL route.
4. Colours: pushbutton and indicator rules exist (iec60204.pushbutton-colour, indicator-colour); add flashing and start-not-red review against 60204-1 10.2/10.3 once the 2018 copy is read.
5. Cogs relay models (thread cmsg_01TV2QyH4AYw9X2aTmgUsuhCG4k2jKhJ5QETfBLuv2kJ7H) to feed safety-function simulation.
6. Evidence: real-app QA at 1366x768 and 1920x1080, guard scenario failing on main, 114-run gate on head and main, golden --check, 4 to 5 verification passes.

Open: IEC 62061:2005 (EN, +C1) and ISO 13850:2006 (NL) ARE in the owner's norm folder (norms-folder-review.md); the formulas and tables still need reading against them (ask the norms thread). Beta table, SFF/HFT table, PFH formulas and the PL to SIL mapping are our own copies to confirm in a licensed edition.

2026-12-07: norms thread read IEC 62061:2005, ISO 13850:2006 and 60204-1:2018: formulas, beta steps, SFF table, PFH bands and PL to SIL confirmed; clause pointers fixed (estop-reset 9.2.3.4.2, coil-return 9.4.3.1.2, both Checked). Not modelled: 13850 4.1.1 priority and 4.4.4 device-fault rule; coil-return exception for protective device contacts. Siemens published case still on the backlog.
