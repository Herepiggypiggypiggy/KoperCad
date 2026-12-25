# Factory builder night run (2026-12-24/25): pull request stack in merge order

1. #3555 `claude/site-showcase` (ready for review, head e9b657a4, both privacy screeners cleared it)
2. #3592 `claude/site-reports` (draft): load balance and cable schedule
3. #3599 `claude/site-sld` (draft): generated single-line diagram of the site
4. #3605 `claude/site-throughput` (draft): throughput simulation with bottleneck
5. #3625 `claude/site-energy` (draft): energy per machine and per product
6. #3741 `claude/site-cost` (draft): cost estimate with editable rates

Each is stacked on the one before. All live behind Simulate > Factory builder > Site report.
Before pushing anything that touches the crane or the examples built on it, ask both privacy screeners.

## Still to do, in order
1. (done, #3741) Cost estimate.
2. Site templates for five more industries: written on local branch `claude/site-industry-templates`, NOT compiled;
   patch in `/mnt/project-files/handoff/factory-builder-night/industry-templates-uncompiled.patch` (apply on `claude/site-cost`).
3. Site view that joins machines by power, control and network (layer filter on the plan).
4. Walk through the site in 3D (`novo-scene3d` / `novo-view3d`).
5. Rest of the plan (`/mnt/project-files/handoff/kits/factory-builder-plan.md`): site sequencer and cause-and-effect
   matrix, commissioning plan and test sheets from the site, site documents (I/O list, bus topology), fault injection,
   generators the builder cannot draw yet (process tank, packaging cell, MCC lineup), scorecard rows and defect projects.

## Notes
- Scenarios 32255/32256 walk every Site report tab (only 32255 has been run; 32256 is the 1920x1080 copy).
- Rebuild disk: `/tmp/tgt` grows past 40 GB; delete old hashed test binaries in `debug/deps`.
