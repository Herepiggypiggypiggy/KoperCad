# Handoff: norms lane A

Branch `claude/project-thread-v72k35` in kopercad. Verified against the Dutch IEC 60204-1:2018 copy at C:\Users\tvelzel\Documents\Normen\NEN-EN (read through a linked device, never copied into the repo). Private clause summaries: project mount `handoff/norms/`.

Where the user finds it: Check > Standards check (rule list, report and compliance document show the edition, clause and clause check status; three new rules).

Resume
- `cargo test -p novo-checks` (standards tests live in `crates/novo-checks/tests/standards/`).
- Project inputs added: `machine.phase_sequence_risk`, `machine.earth_fault_protection`, `machine.control_insulation_method`, device flags `phase_sequence_monitor`, `insulation_monitor`, `earth_fault_protection`, `rcd_type`, motor `power_kw`.

Traps
- The golden test machine must pass with nothing unknown, so it states the new inputs.
- A pointer is only "Checked" when the clause was read; add every new IEC rule to `IEC_CLAUSES` (a test enforces it).
