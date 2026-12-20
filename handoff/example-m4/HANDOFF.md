# Handoff: M4 (MCC, EMC, templates)

Branch `claude/project-thread-fmql89`. Built on main plus the M1 branch's commits (pump station spec, exporter, safety functions), cherry-picked because the M1 PR was not open yet; when M1 merges, rebase and drop the duplicate commits.

Where things are
- MCC: `examples/motor-control-centre/*.toml`, walkthrough `walkthroughs/feeders-and-star-delta.json`, `crates/novo-examples/src/gallery/mcc.rs` is a wrapper over `spec::embedded::motor_control_centre()`. QA scenario `qa/scenarios/26172-gallery-motor-control-centre.qa`.
- EMC: `examples/emc/*.toml`, `gallery/emc_demo.rs` wraps `spec::embedded::emc()`; `assets/lessons/emc-net-classes/project.json` is regenerated with `UPDATE_LESSONS=1 cargo test -p novo-examples --lib emc_net_classes`. Scenario 26173.
- Entries: `EntrySpec` in `spec.rs`, written in `build.rs` after the size is derived, validated in `spec_validate.rs`.
- Templates: ids in `registry.rs` (`tpl`), READMEs and goldens under `examples/template-*`.

Traps
- Any change to `crates/novo-parts/catalog/starter.json` changes every example's project JSON: rerun `update-golden` for roller-door, pump-station, MCC, EMC and the lesson project.
- Branching two wires out of one pin along the same first segment is an overlap: use a junction (MCC star-delta contactors).
- Each cable that leaves the cabinet needs its own entry; one gland holds one cable.
- Exporter writes `entry = []` into cabinet.toml for old builds; remove that line (now skipped when empty).
- The exported MCC had pushbuttons S11/S21/S31 described as "start" (they are the NC stop buttons); fixed in `devices.toml`.
