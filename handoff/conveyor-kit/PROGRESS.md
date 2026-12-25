# Conveyor kit thread: progress

- 2026-12-23: read plan and kit review (KQ-03: kit held modules only). Built the line configurator: belt sizing engine with hand-calculation tests, generator for 1 to 12 belts (relay control, sequence start from the discharge end, end-of-belt sensors, emergency stop, DOL or drive per belt, incoming switch sized from the demand), wizard and template in the kit, kit gate, fixture, CI job, QA scenarios 27994 to 27997 at both sizes.
- 2026-12-24: conveyor safety function set (6 functions) and generate.conveyor_section (into_site true; belt and heavy-roller descriptors point at it). Tested: kit_conveyor, conveyor_kit_wizard, site_builder, add-on content and every-generator start tests, kit gate. Still open from the plan: sourced parts file (needs data sheets read), packaging line example, lessons, cogs, simulation bound to plant::flow, Dutch strings.
- 2026-12-24: three kit examples (conveyor-line-three-belts, conveyor-incline-feed, conveyor-long-line-six) written by the generator; test `the_kit_examples_are_what_the_generator_writes` keeps the folders equal (`CONVEYOR_KIT_WRITE=1` rewrites). They pass the example drawing and gate scorecard tests. Next: lessons (Machines track), cogs, simulation bound to plant::flow, parts file from data sheets, Dutch strings.

## Night stack (2026-12-24 to 25), merge order
1. PR 3520 examples (claude/conveyor-kit-examples)
2. claude/conveyor-sorting: sorting model, energy per day, zero-pressure accumulation, merging lanes, line plan report (wizard plan-conveyor-line, generator generate.conveyor_plan, Ctrl+K "Conveyor line plan"), stacked on 3520
3. claude/conveyor-transfer: lifts and turntables (motion profile, power, cycle, overhang check), added to the line plan report; stacked on claude/conveyor-sorting
4. claude/conveyor-safety-zones: safety zone plan (stop propagation, pull cords, run-on), wizard plan-conveyor-zones; stacked on claude/conveyor-transfer
5. claude/conveyor-overview: overview state model (cards, bottleneck, totals); screen wiring still to do; stacked on claude/conveyor-safety-zones
6. claude/conveyor-lessons: track conveyor-kit, lesson conveyor-safety-set-coverage (project @example:conveyor-line-three-belts); stacked on claude/conveyor-overview
7. claude/conveyor-cell: packaging cell plan (row rate, limiting machine, buffer belts), wizard plan-packaging-cell; stacked on claude/conveyor-lessons
