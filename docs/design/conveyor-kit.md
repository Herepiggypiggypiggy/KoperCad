# Conveyor and packaging kit

Status: design (draft). Owner: conveyor-kit thread. Related: [crane-kit.md](crane-kit.md) (host kinds and migration pattern, followed here), [addons.md](addons.md), the catalogue repo `kopercad-addons`.

## Decision

Tadjiro (2026-12-10): conveyors and packaging lines become an optional add-on, the **conveyor kit**, with its own examples, templates, parts, lessons and a line configurator. Add-ons are never bundled with the installer; they install on demand from the catalogue. Engines, checks, simulation and safety stay in core.

## The split

**Stays in core:** motor and drive simulation (`novo-drive`), the live view and controller host, Cogs, PLC runtime and I/O checks (the `plc` add-on owns the PLC kits), safety checks (interlocks, stop categories, safe distance, e-stop pull cords), start-time and voltage-dip calculations, wire sizing, selectivity, heat. Generic parts (contactors, motor breakers, power supplies, motors, drives, photoelectric and inductive sensors as generic rows). The generic start sequence block (`kind = "dol"` with interlock delay) used by every machine. Pull cord symbols (`novo-symbols`, IEC and NFPA).

**Core keeps one small teaching example** (`belt-pair`: two belts, sequence start, a stop and an e-stop) so the machine learning path, the progression tests and the "first sequence" lesson need no add-on. It reuses the code the conveyor example is built from today.

**Moves into the kit:**

| Part | Today | In the kit |
| --- | --- | --- |
| Examples | `examples/conveyor-line`, `examples/bottle-filling-line` (with `plc/program.st`), new `examples/packaging-line` | three example folders in the package |
| Builders | `novo-examples/src/gallery/{conveyor,filling}.rs`, `app/example/{conveyor,filling}` | spec folders only (the builder reads the spec; code builders are deleted) |
| Defect projects | `examples/conveyor-line/defects.toml` and the conveyor entry in `novo-examples/src/defects.rs` | `defects.toml` in the kit |
| Lessons | `assets/lessons/conveyor-line`, the conveyor entries of `parts-library`, the machine path row in `paths.toml` | a lesson pack with its own programme track (Machines) |
| Parts | generic planning rows named in `devices.toml` (belt gear motors, photoelectric sensors, zero-pressure roller drive cards) as real maker rows with source tags | a parts file contributed by the kit |
| AI bench cases | `novo-ai/eval/bench/machine-conveyor-3-motors.json`, `machine-packaging-line.json`, `three-page-conveyor.json`, `create-plc-conveyor.json` | stay in core as generic machine prompts (they test the assistant, not the kit); expectations stop naming kit-only parts |
| Template and options window | none today | configurator (below) |

## What the kit adds (user view)

- **Simulate > Conveyor kit** menu group (visible only while the kit is enabled): Line configurator, Examples, Throughput check.
- **Configurator** (declarative wizard, output is a full project): one window per line.
  - Sections: list of belt sections in flow order; per section length, width, belt or roller type, incline, load per metre (kg/m or unit load and pitch), speed.
  - Drives: direct-on-line, soft starter or frequency drive per section (the configurator proposes from starting torque and starts per hour); drive ratio and gear efficiency are inputs with defaults marked estimate.
  - Sensors: photoelectric, inductive or light barrier per section (end of belt, accumulation, jam, count); PNP or NPN; shown as the two-wire contact form the simulation can switch, or as a PLC input.
  - Accumulation: none, zero-pressure (each section stops when the next is full, released from the discharge end), or sequenced release; jam timeout and run-on time.
  - Speeds: nominal, slow (for transfer or merge), and the ramp.
  - Interlocks: start sequence from the discharge end, reverse stop delay, e-stop zones along the line (pull cords per zone), guard doors, run-on after stop.
  - Control: relay logic or PLC (uses the `plc` add-on when present; otherwise relay logic only, no hidden dependency).
  - Supply: voltage, short-circuit current, control voltage.
  Output: schematic pages per section, motor protection and cable sizing through the core engines, cabinet layout, 3D scene, a wired live simulation, a throughput and power report.
- Every number is labelled estimate or exact with its source.
- Ctrl+K finds "conveyor" and "packaging" commands only while the kit is enabled.

## Sizing physics (core engines, tested against hand calculation)

Belt and roller power from the standard rolling resistance form: `F = f * g * (m_belt + m_load) * cos(a) + (m_load) * g * sin(a)`, `P_shaft = F * v`, `P_motor = P_shaft / eta_gear / eta_motor`, plus acceleration force for the start. Starting torque against load torque gives the drive choice; starts per hour and duty feed the existing thermal and overload checks. Accumulation back-pressure on a roller conveyor uses a friction coefficient for the slipping roller and is flagged as an estimate band. Throughput is `v * fill / pitch` with a gap rule per product length. Known-case tests: a level belt with a given load against a hand calculation, a 10 degree incline, a zero-pressure line with three sections stepped through its release sequence, and the existing example numbers (1.1, 1.1 and 2.2 kW) reproduced by the configurator.

## What the host needs first

The same seven host kinds the crane kit asks for (`example`, `template`, `lesson-pack`, `cogs-library`, `parts`, `wizard`, `safety-function-set`, add-on API 3). This kit adds no new kind; it is the second user of them. One more decision needed from the crane-kit host work: a wizard field type for a **repeating list** (sections), which the crane wizard does not need. The conveyor thread proposes it as an additive extension of the `wizard` kind (`list` field with row schema, min and max rows) and sends it to the host thread through the coordinator.

A kit that is not installed leaves no trace in the UI. A project made with the kit opens without it (the generated project is ordinary data); kit-only items (wizard re-run, lesson) show "needs Conveyor kit" with an install link.

## Migration and tests

Same order as the crane kit so main stays green:

1. Wait for the host kinds (crane kit step 1). Nothing moves before the kinds exist.
2. Add the core `belt-pair` example and switch the machine path, `lessons/progression.rs` (`MACHINE`), `packaging_tests`, `example/tests/new.rs`, `autopilot/tests.rs` and the QA scenarios that open the conveyor example to it (or to a kit fixture where the scenario is about the kit itself). Move the golden hash lines and the `registry.json` entries (see the lessons recorded for new example commands: golden-outputs commands.tsv, lesson registry, start centre count, information-architecture table).
3. `addons/conveyor-kit/` with the pack step (shared with `controllers` and `crane-kit`); examples as spec folders; the gate runner takes the kit folder as an extra example root, so example gates, golden outputs and the scorecard keep running over the kit examples. `cargo test` and the QA gate install the kit from the repo build (bundled-for-tests path), not from the catalogue.
4. Switch the registry, templates and the start centre example list to the installed kit; delete `gallery/conveyor.rs`, `gallery/filling.rs`, `app/example` conveyor and filling modules, and the moved assets.
5. Lessons move to the kit pack and are checked by the kit gate; core keeps `belt-pair` lessons.
6. Configurator after the host `wizard` kind: sizing in the core engines first (pure, tested), then the wizard manifest and generator, then the packaging example (the first project the configurator makes, kept as a golden).

## Work split (threads, one PR each, none stacked)

1. **Core prep**: the `belt-pair` example and the switch of core tests, lessons and scenarios (can start now, independent of the host kinds).
2. **Sizing engine**: belt power, starting torque, accumulation, throughput in a core engine module with known-case tests (pure, can start now).
3. **Kit packaging and move**: `addons/conveyor-kit/`, examples, defects, lessons, parts, delete the moved sources (after the host kinds).
4. **Configurator**: wizard manifest, section list field, generator, generated schematic, cabinet, 3D and live simulation.
5. **Packaging line example and lessons**: new example (infeed, accumulation, labeller or filler, case packer, outfeed) and its lessons, built with the configurator output.
6. **Parts**: real maker rows with sources for drive cards, gear motors and sensors (cloud network is full; maker sites that block the cloud use distributor pages as in the crane parts).

## Open questions

- Which PLC family the filling line's `plc/program.st` targets: today a generic structured text program run by the core PLC runtime; the kit keeps that and adds vendor kits only through the `plc` add-on.
- Whether the packaging example uses a PLC or relay logic by default: proposal is PLC with the `plc` add-on as a declared dependency (`requires`), and the relay variant as the configurator's fallback.
- Signing: the KoperVonk key is not made yet (see addons-signing.md); the kit ships unsigned until then.
