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

## State at 2026-12-25 05:20Z (paused: no session slots)
#3555 is merged. #3592 is READY at 16e32cfc, base main, evidence qa/pr3592-16e32cfc, waits for a full run: leave that head alone.
The rest are drafts, each stacked on the one before, up to date with main as of 9237d7e4:
#3599 single line, #3605 throughput, #3625 energy, #3741 cost, #3789 industry templates, #3797 site views,
#3818 3D walk, #3830 I/O and bus, #3837 cause and effect, #3845 test sheets, #3858 what-if, #3862 dossier,
#3875 variants, #3890 layout drawing, #3909 wire the gaps, #3937 user guide, then `claude/site-import` (machine list).
After #3592 merges: merge main into claude/site-sld (merge-base = 16e32cfc if squashed), then up the stack.
Each needs its evidence folder (scripts/qa-evidence-build.sh <PR>) before it is marked ready.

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
