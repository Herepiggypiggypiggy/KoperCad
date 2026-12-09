# Examples ladder: roadmap

Scope: new shipped examples of rising size, from a small unit to a whole site in one project, built from specs
through the example pipeline (docs/examples/PIPELINE.md) with real catalogue parts where they exist.

Done:
- Spec generator `scripts/examples/` (specgen.py library, feeders.py templates, gen_feeder_plant.py presets).
- Small: ventilation unit (`ventilation-unit`, 19 devices). Medium: water treatment plant (`water-treatment-plant`,
  46 devices, six motor feeders, two on drives).

Next, in order:
1. Large and site examples need several cabinet sections. The one-enclosure builder places and routes at most about
   200 wires (8 feeders): above that `novo_routing` reports one `OverfullDuct` and the build refuses. A separate
   thread extends the builder to sections (+CAB1..N); when it merges, add a `sections` option to the generator and
   build: production hall MCC (24 feeders, DOL / star-delta / drive), site cabinet (incoming, main breaker, busbars,
   transformers, ~60 feeders, PLC and I/O, safety, terminals, entries, cooling).
2. Star-delta and soft-starter feeder templates in feeders.py (copy examples/motor-control-centre pages 3 and 5).
3. PLC cards on the site example (see examples/plc-cabinet/devices.toml `[[card]]`, `Element::Channel`).
4. Lessons that open the new examples (M5 thread).

Open questions: how the multi-section spec is written (new `[[section]]` keys or several cabinets); whether the
duct planner should be fixed first so a bigger single box routes.
