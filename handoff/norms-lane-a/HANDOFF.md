# Handoff: norms lane A

Branch `claude/project-thread-v72k35` in kopercad. Verified against the Dutch IEC 60204-1:2018 copy at C:\Users\tvelzel\Documents\Normen\NEN-EN (read through a linked device, never copied into the repo). Private clause summaries: project mount `handoff/norms/`.

Where the user finds it: Check > Standards check (rule list, report and compliance document show the edition, clause and clause check status; three new rules).

Resume
- `cargo test -p novo-checks` (standards tests live in `crates/novo-checks/tests/standards/`).
- Project inputs added: `machine.phase_sequence_risk`, `machine.earth_fault_protection`, `machine.control_insulation_method`, device flags `phase_sequence_monitor`, `insulation_monitor`, `earth_fault_protection`, `rcd_type`, motor `power_kw`.

Traps
- The golden test machine must pass with nothing unknown, so it states the new inputs.
- A pointer is only "Checked" when the clause was read; add every new IEC rule to `IEC_CLAUSES` (a test enforces it).

Merged as PR 2518 (2026-12-07); follow-up deepened the checks. State now:
- `estop-contact` moved from 10.7 to 10.7.2 (the clause points on to IEC 60947-5-5, not read).
- `control-insulation-fault` is traced: a) every 0 V, L- or neutral net with control devices must be on PE, b) an `insulation_monitor` device and the common not on PE, c) a transformer/supply pin named CT, MID or CENTRE on PE (unknown when none is drawn), d) accepted as declared. The golden machine states d.
- App scenarios 616200/616200b (edition text, inputs), 616201/616201b (phase sequence), 616202/616202b (earth fault), 616203/616203b (method a) walk the rules at both sizes.
- Still open: method d is not verified (nothing tests that no transformer feeds the control circuit); the earth-fault rule does not check the trip current or time.
