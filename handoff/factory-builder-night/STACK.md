# Factory builder night run (2026-12-24/25): pull request stack in merge order

1. #3555 `claude/site-showcase` (ready for review, head e9b657a4, both privacy screeners cleared it)
2. #3592 `claude/site-reports` (draft): load balance and cable schedule
3. #3599 `claude/site-sld` (draft): generated single-line diagram of the site
4. #3605 `claude/site-throughput` (draft): throughput simulation with bottleneck
5. #3625 `claude/site-energy` (draft): energy per machine and per product
6. `claude/site-cost` (draft): cost estimate with editable rates

Each is stacked on the one before. All live behind Simulate > Factory builder > Site report.
The site view by power, control and network is #3797; the 3D walk (`claude/site-walk`) is stacked on it.
Then, in order: #3818 3D walk, #3830 I/O and bus, #3837 cause and effect, #3845 test sheets,
#3858 what-if faults, #3862 dossier, `claude/site-variants`.

## To do after #3855 (another thread's cost estimate) merges
Agreed one source for part prices: the part catalog, computed by `novo_reports::CostEstimate::of(project, price)`.
The site cost's machine lines should take that total for a machine that has a generated project with parts
(count and state the lines without a price); otherwise keep the site rate and label it a planning figure.
Before pushing anything that touches the crane or the examples built on it, ask both privacy screeners.

## Still to do, in order
1. Rest of the plan (sheets, cause and effect, bus and I/O, faults and dossier are done) (`/mnt/project-files/handoff/kits/factory-builder-plan.md`): site sequencer and cause-and-effect
   matrix, commissioning plan and test sheets from the site, site documents (I/O list, bus topology), fault injection,
   generators the builder cannot draw yet (process tank, packaging cell, MCC lineup), scorecard rows and defect projects.

## Notes
- Scenarios 32255/32256 walk every Site report tab (only 32255 has been run; 32256 is the 1920x1080 copy).
- Rebuild disk: `/tmp/tgt` grows past 40 GB; delete old hashed test binaries in `debug/deps`.
