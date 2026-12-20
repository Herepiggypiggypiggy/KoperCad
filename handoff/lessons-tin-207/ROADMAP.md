# TIN-207 Machine safety I (Tin lane): roadmap

Scope (coordinator brief 2026-12-16): the Tin course TIN-207, as far as it does not overlap the safety lane
(thread ...29cdNhBwQYrtWLav14cSaZ), which wrote `safety-risk-to-required-level` and `safety-reset-in-the-window`
(path machine-safety-1, QA 29550-29554). Mine: QA block 29555-29599.

Done in this branch
- tin207-risk-estimate: Check > Risk assessment, limits, a hazard, estimate before and after a safe-design measure.
- tin207-estop-circuit: hoist-basic page 4, predict the stop, Standards check IEC 60204-1, stations and label.
- tin207-check-yourself: five predictions (break contact, order of measures, bypass, stop category, what a pass proves).

Held (written down, not built)
- tin207-guard-circuit (basic guard door circuit): no shipped example has a guard door, the symbol exists
  (`iec/safety/door_switch_nc`), and the engine's interlock checks follow ISO 14119, which is NOT held. Needs the
  safety lane's `estop-machine` example or a spec-built guard example first, and only 60204-1 9.2.3.2 / 9.3.1 and
  ISO 12100 6.3.2 content may be used.
- Folding my three lessons into the safety lane's `machine-safety-1` path and the TIN-207 `path =` line in
  `programmes.toml` (both PRs touch those lines; whoever merges second does it).
- Stop category lesson: the safety lane owns it.

Norm rule: only content from held readings (handoff/norms/iso-13850.md, iec-60204-1-2018-control-circuits.md,
iso-12100-2010-reading.md). The risk estimate table is KoperCAD's own and the lessons say so; ISO 12100 has no scale.
