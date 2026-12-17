# Factory site model (lane S3) roadmap

Plan: `handoff/kits/factory-builder-plan.md` section 3 and 11 (S3), owner decisions section 13.

- [x] Site data model in `crates/novo-site/src/model/`: supply (labelled typical), areas, instances with descriptor snapshot, links, ownership marks.
- [x] Stored as one project data block (`novo-site/site`), one undo step per edit, survives without any add-on.
- [x] Regeneration engine: plan (create, update, keep, remove, forget, conflict), per-group accept, conflicts wait for a choice, hand edits never overwritten.
- [x] Site-level safety model and structural checks SAF-01..16, cross-machine stop matrix with CSV.
- [ ] Adopt S1's `ModuleId`/`PortId` and descriptor types in place of the snapshot strings.
- [ ] Wire the site checks (S5) and the site-world scheduler (M1) to this model.
- [ ] Safety: ATEX/hazardous-area rules, muting sequences timing, SS1 ramp from the drive engine, PL values from `novo-safety`, validation records from the sim.
- [ ] Generators of the site builder (S8) implement `regen::Generator`.
