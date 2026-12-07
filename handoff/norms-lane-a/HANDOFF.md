# Handoff: norms lane A

Branch `claude/project-thread-v72k35` in kopercad. Verified against the Dutch IEC 60204-1:2018 copy at C:\Users\tvelzel\Documents\Normen\NEN-EN (read through a linked device, never copied into the repo). Private clause summaries: project mount `handoff/norms/`.

Where the user finds it: Check > Standards check (rule list, report and compliance document show the edition, clause and clause check status; three new rules).

Resume
- `cargo test -p novo-checks` (standards tests live in `crates/novo-checks/tests/standards/`).
- Project inputs added: `machine.phase_sequence_risk`, `machine.earth_fault_protection`, `machine.control_insulation_method`, device flags `phase_sequence_monitor`, `insulation_monitor`, `earth_fault_protection`, `rcd_type`, motor `power_kw`.

Traps
- The golden test machine must pass with nothing unknown, so it states the new inputs.
- A pointer is only "Checked" when the clause was read; add every new IEC rule to `IEC_CLAUSES` (a test enforces it).

Merged as PR 2518 (2026-12-07). Known limits, from the review:
- `estop-contact` moved from 10.7 to 10.7.2 (the clause points on to IEC 60947-5-5, not read).
- `control-insulation-fault` methods a and c only check that a protective-earth potential exists; b checks an `insulation_monitor` device; d is accepted as declared. Nothing traces the earthed common conductor.
- `earth-fault-protection` and `control-insulation-fault` are covered by unit tests only, not walked in the app (QA scenarios 616200, 616200b, 616201, 616201b cover edition text, inputs and phase sequence).
- Follow-up worth doing: trace method a (common conductor on a PE net) and method c (centre tap), and add app scenarios for both rules.
