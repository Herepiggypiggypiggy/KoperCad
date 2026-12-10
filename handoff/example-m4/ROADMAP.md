# Roadmap: M4 distribution and EMC examples

Scope: motor control centre, EMC example and the three project templates, per `docs/examples/PIPELINE.md` section 6.

Done
- MCC as a spec folder (`examples/motor-control-centre/`), built by the generic builder.
- EMC example as a spec folder (`examples/emc/`), the lesson project is built from it.
- Spec format: `[[entry]]` in `cabinet.toml` (named cable entries, position as share along a wall).
- Templates: Start centre command ids, READMEs, goldens.
- 15 starter-catalogue parts got `max_ambient_c` (estimated), so heat limits exist for pushbuttons, terminals, PSU, MCBs.

Next
- Rebase on #2592 (right-sized cabinets) and the E2-E4 entry work; re-run goldens and baseline.
- MCC heat: add a fan or a steel enclosure once the spec can model vents/fans (heat gate stays partial, margin 2.3 K).
- EMC: draw bus, motor and sensor, use a real PLC card part (needs a `plc.toml` in the spec) to reach G-wiring and G-checks.
- Templates: parts and numbering are left open on purpose (ratings are chosen per project); decide with the coordinator whether the gates should say n/a for templates.
