# Factory builder kit: design

Status: design (draft). Plan and build threads below. Owner: factory-builder thread. Request (his words): "an integration add-on that allows for machine site setups combining pump, crane, conveyor/packaging functionality to create entire completed sites including PLC, a kind of factory builder that can integrate all the add-ons". This is the 7th kit. Pattern and host kinds: `docs/design/crane-kit.md`, `docs/design/addons.md`, `docs/design/plc-kit.md`, and the six plans in this folder (crane, process-pumping, conveyor, mcc, plc, building). Add-ons are never bundled; each installs separately on demand from the catalogue. Ambition: replace suites that cost thousands, with an honest label on every estimate.

Name (decided by the owner 2026-12-16): **Factory builder**, add-on id `factory-builder`.

## 0. What I verified in the repo (main d4ba721) and what I did not

Verified:
- Add-on manifest has `requires_app`, `api_version`, `permissions`, commands, panels, `[[contribute]]`, engine. It has NO field for dependencies on other add-ons (grep of `novo-addons/src/manifest.rs`). The host must add one (section 6).
- Multi-section cabinets exist in core: `[[section]]` examples (`site-plant`: 7 sections, 36 motors, sections share potentials and are not cabled to each other), `docs/design/section-wiring.md` (properties `lineup.name/order/link_y_mm/passage_mm2`, side-wall routing, whole lengths, `OverfullDuct` check). PR 2729 (open) adds the very large "Process site" example: 8 sections, 48 motors, 24 on drives, 1460 wires, built by `scripts/examples/gen_feeder_plant.py process-site`; its own text says no PLC section, safety relays or cabling between sections yet. Build takes ~55-70 s (separate thread fixes the UI freeze).
- Core crates already present that the site needs: `novo-machine` (fixed-step cosim loop, bindings, `port.rs`), `novo-sim`, `novo-plc`, `novo-cables` (proposals at location boundaries), `novo-commissioning` (checks, progress, punch list, test sheets), `novo-tree` (locations), `novo-layout`, `novo-routing`, `novo-drive`, `novo-safety`, `novo-numbering`.
- Not present: `novo-plant` (approved in the PLC and conveyor plans, still to be added by the coordinator in its own PR) and every host kind of API 3 beyond what PR 2746 adds.
Not verified: the exact state of PR 2746 and later kit PRs, the Machine view that K20 of the crane plan generalises, and the "sims on shared panel" thread's API. The plan names them as dependencies and says where an assumption is made.

## 1. Product idea in one paragraph

You open **File > New > Site** (or Simulate > Factory builder), drop machines on a site plan (a pump station, a tank farm, a conveyor line, a packaging cell, a crane bay, an MCC room, a control room with the PLC), connect them by their declared interfaces (power, signals, interlocks, product, fluid, safety, bus), and press Generate. You get one ordinary project: a site single line, per-machine schematics, inter-machine cables and junction boxes, cabinet lineup, site PLC (I/O, tags, program skeleton, sequencer, alarm and HMI lists), a 3D site, a live co-simulation of the whole site, checks, a commissioning plan and the full document pack. Every machine on the site comes from a kit; kits that are not installed show as a grey slot with an install link and a generic stand-in, never as a broken project.

## 2. The integration contract: machine modules and interfaces

The hardest design question is how seven independently installed kits meet without depending on each other. Answer: they meet in **core, through a data schema**, not through each other.

### 2.1 Module descriptor (`module_interface` schema 1, owned by core)
A kit that makes a machine ships a `*.module.toml` per machine type (host kind `machine-module`, API 3). The schema, the loader and the validator live in core (`novo-plant` or a small module next to `novo-tree`; decision in the open questions). Because the schema is core, a kit can ship descriptors with the site builder absent, and the site builder reads descriptors of any kit it finds, including kits written later.

A descriptor holds:
1. **Identity**: id, name, kit id and version, domain (`crane`, `pump-station`, `conveyor`, `packaging`, `mcc`, `plc`, `building`, `generic`), variants and the generator that makes the machine (`generate.crane_project`, `generate.pump_station`, ...), with its wizard field defaults.
2. **Physical**: footprint (mm), height, origin, rotation steps, service clearance, floor load, attach points (cable entry, pipe flange, conveyor transfer edge, runway ends, door), 3D scene id.
3. **Ports**, each typed, directed and named, with a semantic role so the integrator can match without guessing:
   - `power-in` / `power-out`: voltage, phases, earthing system, rated current, peak start current, simultaneity class, feeder kind wanted (breaker + contactor, drive, direct). Matches an MCC feeder (mcc kit) or a core feeder.
   - `signal-in` / `signal-out`: digital or analog, voltage level, PNP/NPN or contact, range (4-20 mA, 0-10 V), role tag (`run_cmd`, `run_fb`, `fault`, `ready`, `remote_select`, `level_hi`, `level_lo`, `flow_pv`, `speed_sp`, `zone_full`, `product_present`), response time class.
   - `interlock`: permissive (this machine may run only if X), inhibit (this machine stops X), sequence (start-after, stop-before), with a named condition. Roles are fixed vocabulary: `permit_run`, `trip_request`, `demand_stop`, `blocked_downstream`, `starved_upstream`, `crane_in_zone`.
   - `safety`: E-stop chain in/out, category, zone name, reset kind, guard door, safe-state definition. Connects to the core safety engines (stop category, ISO 13850 rules, safety function link). Levels remain calculation aids.
   - `bus`: protocol, role (master/slave/node), address range, update time, max nodes. Matches PLC kit families and bus topology wizard.
   - `process-in` / `process-out`: the physical medium crossing the boundary: `fluid` (flow, pressure, temperature, medium), `product` (item type, size, mass, rate, transfer height and direction), `lift-zone` (crane hook can reach here), `air`, `heat`.
4. **Behaviour contract** (what the integrator and the simulation may rely on): per port a one-line behaviour (e.g. `run_cmd -> motor runs after contactor delay 80 ms`, `fault latches until reset`), the machine's **simulation interface** (below), startup/shutdown order hints and failure modes (`trip`, `stuck`, `slow`, `lost`).
5. **Documentation hooks**: tag prefix and numbering scheme, page types it contributes, labels, cause-and-effect rows.
6. **Honest limits and source tags**: each numeric field says exact or estimate, as elsewhere.

### 2.2 Matching rules (the integrator is core logic, not kit code)
- Ports connect only when kind, direction, medium and level fit; a mismatch is shown, with the reason, never forced silently (24 V DC output to a 230 V AC input; 4-20 mA to a digital input; fluid DN mismatch).
- Compatible but not identical (voltage, range) offers a **converter proposal** (interposing relay, signal isolator, level converter, transformer) that is inserted as real parts, chosen from core generic parts or an installed parts kit.
- One connection may fan out (one E-stop to many machines) or be many-to-one (several machines' faults to one PLC summary input); rules in data.
- The matching function `site::connect(module_a.port, module_b.port) -> Proposal` is a core pure function with known-case tests, so every kit can unit-test its own descriptors against it in CI.

### 2.3 Where the kits fill in
| Kit | Modules it ships | Main ports |
| --- | --- | --- |
| Crane | overhead / gantry / jib crane, runway | power-in (festoon or conductor rail), radio and pendant signal, safety zone, `lift-zone` out, travel interlocks (`crane_in_zone`), E-stop |
| Process and pumping | pump station, water treatment unit, ventilation unit, tank, valve | power-in per pump/fan, level and flow signals, fluid in/out, duty/standby alarms, BMS signals, fire damper safety |
| Conveyor and packaging | conveyor line, accumulation, filler, labeller, case packer, palletiser, merge/sort | power, sensor signals, product in/out transfer, pull-cord safety zones, stop/run-on interlocks, jam alarms |
| MCC and switchgear | lineup, main distribution board, generator change-over | power-out per feeder (feeds machine `power-in`), incomer and metering signals, bay stop chain, section structure |
| PLC and controllers | PLC cabinet, remote I/O node, bus topology, HMI panel | `signal` and `bus` endpoints, safety I/O, tag naming, family profile |
| Building | distribution board, lighting and small power, sub-board | power-in/out, RCD policy, room load list |
| Controllers (radio) | pendant and radio profiles | signal roles for the crane |
| Core (no kit) | generic motor-load, generic tank, generic belt, generic E-stop, generic PLC | the stand-ins in section 6 |

## 3. Site model, layout and wiring

### 3.1 Data model (no change to `novo-core` public API; WS-02 asked only if properties are not enough)
A site is an ordinary project with additional structure written through commands (undo works):
- `site.*` properties: site name, tag convention, coordinates, base voltage, supply data (transformer, Ik at the point of supply, earthing system).
- **Areas** (IEC 81346 `+location` levels): control room, MCC room, process hall, yard, crane bay. They map to `novo-tree` locations, so the project tree, cable proposals at location boundaries (`novo-cables`) and cabinet sections (`lineup.*`) use what exists.
- **Module instances**: instance id, module id, kit id and version it was made with, area, placement (x, y, rotation), wizard values, generated page/device/section ids (so regeneration knows what it owns), snapshot of the descriptor used (so the site opens and shows interfaces without the kit).
- **Site links**: port to port, with the cable or bus it became.
Generated content stays ordinary devices, pages, wires and cables. Removing the add-on leaves a valid project.

### 3.2 Site plan page (new core page type, core request C1)
A top-down plan on the canvas (millimetres, grid, snap): building outlines, areas, machine footprints, cable trays and trenches, pipe corridors, conveyor transfer points, crane runway coverage. Links are drawn as typed lines (power, signal, bus, fluid, product, safety) with live length. Cable length comes from the plan routed through trays and trenches, with the same routing engine rules as cabinet ducts (fill, separation of power and signal from the EMC rules, EMC-xx findings reused). Placement help: snap machine attach points together (product transfer edges align; pipe flanges meet), clearance and aisle checks, crane coverage check (every pick/drop point inside a runway).

### 3.3 Wiring between machines and sections
- **Power**: MCC feeders to machine incomers. Feeder sizing, cable, protection, selectivity (core map), voltage drop over the real route, and start dip at the site level use core engines; the integrator only supplies the network (transformer, busbar, feeders, cable lengths).
- **Signals and interlocks**: hard-wired through terminal strips and junction boxes at both ends. The generator produces the pairs of terminals, the multicore cable with core count, core assignment and shield handling (`novo-cables`), and the wire list on both sides. Bus links instead produce the bus topology page (PLC kit) with cable lengths checked against family limits.
- **Safety**: E-stop and guard chains across machines become safety functions (core safety link), with channel count, reset, feedback and the cross-machine stop category matrix. Stop of one machine that must stop another is a named interlock in the cause-and-effect matrix.
- **Between cabinet sections**: uses the section wiring that exists (side-wall passages, whole lengths, `OverfullDuct` check). Missing and needed in core (C3): shared busbar between sections as a real conductor with its own length, inter-section cable-ladder over the roof, and a duct-crossing summary per wall. These are already named as follow-ups in `section-wiring.md`.
- **Proposals, never silent rewrites**: Generate shows a diff (new devices, pages, wires, cables, terminals) the user accepts per group. Re-generate after a change touches only objects the site owns and keeps manual edits through ownership marks; a conflicting manual edit is listed, not overwritten.

### 3.4 Tag and numbering
One site-wide scheme through `novo-numbering`: `=SITE +AREA -DEVICE`, module prefix per instance, wire and potential numbers site-unique, PLC tags derived from the same names so the schematic, I/O list, HMI and program agree. Clash detection across machines when two kits generate overlapping names (the known trap).

## 4. PLC program and tag generation across kits

Goal: the PLC kit's I/O wizard, bus topology and runtime are the machinery; the site builder feeds them every signal of every machine and adds site logic.

1. **Signal collection**: all `signal-*`, `interlock`, `safety` and `bus` ports linked to the controller become a site signal table (name, direction, type, scaling, source machine, wire/cable, alarm class). This is the I/O list at site level, with one address plan.
2. **Hardware allocation** (PLC kit generators `generate.plc_io`, `generate.power_budget`, `generate.bus_topology`): choose family, put signals on central cards or remote I/O nodes near each machine (grouped by area and voltage), spare percent, backplane and 24 V budget, heat, cabinet kit. Remote I/O node placement is a site decision (distance, bus limit) and appears on the site plan.
3. **Tag export**: tag lists per family (TIA, Studio 5000, Codesys, TwinCAT formats from PLC kit family profiles), PLCopen XML, alarm list, HMI tag list.
4. **Program generation** (new, in the site builder, using the core IEC 61131-3 interpreter and Cogs rules from the PLC kit's T17/T18):
   - Each module ships a **function block library entry** (host kind `plc-library`, new, section 6): a standard block (ST source plus its interface to the module's port roles), e.g. `FB_PumpDutyStandby`, `FB_BeltZone`, `FB_HoistPermit`, `FB_Fan`. The kit authors the block; the site builder instantiates one per instance and wires its inputs to the signal table.
   - **Site sequencer**: GRAFCET/SFC (PLC kit T26) for startup, normal run, controlled stop, emergency stop recovery, mode (auto/manual/maintenance), with dependency order derived from interlock ports (start downstream before upstream, stop in reverse). The user edits the sequence graph; generation never invents hidden logic.
   - **Interlock and alarm matrix**: a cause-and-effect table generated from the ports, editable, then generated into logic and into the test bench.
   - **Managed regions**: generated code carries marker comments with a hash; user code outside markers is never touched on re-generation. Editing inside a region shows a "modified" badge and a three-way merge option.
   - Output target: the core runtime (interpreter) for simulation, plus export for the family. Vendor-specific instructions stay unsupported and listed. We do not run vendor tools.
5. **Test bench**: from the cause-and-effect matrix, generate scripted tests (set condition, expect action within time) that run in the co-simulation (section 5) and write the result into the handover pack. Coverage of interlock rows is reported.

## 5. Combined live 3D site simulation

This is the centrepiece, and the point at which the kits stop being separate. Principle: **one clock, several physical domains, exchanging typed variables through ports**, each domain implemented once in core (shared engines) and parameterised by kit data. The kits do not simulate each other; the site wires their ports into a shared world.

### 5.1 Architecture
- **Site world** in core (extends `novo-machine::cosim` and the shared sim panel): a master fixed-step scheduler (default 10 ms, finer sub-steps where a domain asks: drive and current 1 ms, scan 1 to 20 ms by PLC task, flow and thermal 100 ms to 1 s). Deterministic, seed-controlled, replayable.
- **Domains** as plug-in "solvers" with a common trait and typed port variables:
  1. Electrical network: site supply, transformer, MCC busbars, feeders (core transformer regulation, supply Z, short circuit, start dip, selectivity). Machine loads inject current; busbar and incomer see the sum; voltage dip is fed back to each motor's start (couples every kit through one real quantity).
  2. Drives and motors, brakes (`novo-drive`).
  3. Schematic live view (contacts, relays, Cogs, protection trips) per page, as today.
  4. PLC runtime (PLC kit T17/T18): scan, IEC 61131-3, forces, watch, trends, record and replay.
  5. Mechanics: crane kinematics and loads (`novo-machine`), conveyors, actuators.
  6. Process and fluids (`novo-plant` hydraulics module from the process kit): tanks, pumps on system curves, valves, flow, level, pressure, simple thermal and dosing; analog loops with lag and dead time.
  7. Product flow (`novo-plant` product-flow module from the conveyor kit): items on belts, queueing, accumulation, jams, stations as state machines, counts.
  8. Heat per cabinet and room (core heat engine) at slow rate; door open, fan failure, filter clogging.
  9. Bus and network timing model (PLC kit T24), tagged estimate.
- **Couplings** are the descriptors' port pairs. Examples: pump flow out of the pump station module goes into the tank domain; tank level becomes an analog signal into the PLC runtime and the level sensor lamps in the schematic; product transfer moves items from conveyor to the packaging cell; the crane's `lift-zone` picks a pallet item from the product flow and places it; a crane travelling in the zone raises `crane_in_zone`, which interlocks the conveyor discharge.
- **Machine stand-ins** (section 6) implement the same trait with simple deterministic behaviour so a site runs with any subset of kits.

### 5.2 What the user sees and does
- **3D site view** (Simulate > Site > Run; opens the shared panel and the Machine view generalised in core): all machines placed from the site plan; products on belts, tank levels rising, pumps and fans turning, crane hook moving, lamps lit, MCC doors and breakers; camera: overview, per-machine, follow product, follow crane, free; time 1x to 100x; pause, step, reset, record run.
- **Click a thing, see its cause**: click a motor, valve or lamp and the schematic page, the PLC rung or ST line and the cause chain open and highlight live. Signal trace overlay on the 3D (data flowing along cables, colour by state).
- **Operator panels**: a virtual HMI generated from the HMI tag list, and the controllers add-on's radio panel for the crane. Operator can start the site, pick modes, acknowledge alarms.
- **Alarm and event timeline**: first-out, sequence of events with machine, signal and time; export.
- **Scenarios**: scripted production runs (shift, batch, rush), start-up from cold, controlled and emergency stop, power loss and restart (black start with staggered start), mains dip, generator change-over (MCC kit).
- **Fault injection across the site** (core fault engine, kit failure modes from descriptors): sensor stuck, wire break, motor trip, welded contactor, dead PLC channel, bus loss, pump dry run, belt jam, valve stuck, brake fail, E-stop pressed in one zone. Cascade shown (what stops what). Training mode hides the cause for fault-finding lessons, with scoring.
- **KPIs**: throughput, availability, OEE, energy and cost, peak demand, start dips, tank balance, cabinet temperatures; each estimate tagged; comparison between two runs (what-if: second pump, bigger buffer, staggered start).
- **Live checks**: interlock coverage (every `permit_run` is exercised), unsafe states reached, overloaded cables and busbars under the real load profile, selectivity under the real fault current.
- Performance: sim runs on its own thread (EngineWorker pattern), 3D on the 3D worker; level of detail per machine; budget figures set in the plan: 20 machines, 2000 I/O at 10 ms steps on the 4-core container as a gate (to be measured and adjusted by the first thread, not promised).

### 5.3 Validation (known cases, as the project rule demands)
Serial line throughput against the analytic rate; tank fill/drain time against V/Q; pump duty point against the system curve intersection; start dip of N motors against the hand calculation; crane stopping distance against brake and speed; determinism: same seed gives identical run hash; schematic/3D/PLC agreement (a signal's state is equal in all views at every tick); golden run summaries per example; mixed-kit regression: removing a kit and running with its stand-in changes only declared quantities.

## 6. Dependency handling and installing

Hard rules from the owner: add-ons are never bundled, each installs separately, on demand.

### 6.1 Host changes needed (core, small, additive; API 3)
1. Manifest `[dependencies]`: `requires = [{id, version}]` and `recommends = [...]`. The site builder requires **none** (it works with stand-ins only) and recommends the others. The catalogue shows companions and offers "Install selected"; this is a list of separate installs, not a bundle file.
2. Host kinds: `machine-module` (descriptor), `plc-library` (function blocks), `simulation` (already requested by PLC and crane plans), `site-template`, plus the seven kinds of the crane plan.
3. A **capability registry** in core: `site::capabilities()` lists installed modules by id and version, so UI and generators ask "is `crane.overhead` available" instead of naming add-ons.

### 6.2 Behaviour when a kit is missing
- Factory builder shows module cards for kits that are known to the catalogue but not installed, greyed, "needs Crane kit, install". Dragging one onto the plan places a **stub module**.
- **Stub module** = generic stand-in generated from the stored descriptor snapshot or from the catalogue's descriptor summary: a footprint, the declared ports, a generic load (motor load of stated kW, or a tank, a belt of stated speed) and declared simple behaviour. Wires, cables, PLC signals, interlocks and docs all work. The generated machine pages say "placeholder, replace with Crane kit".
- **Upgrade in place**: after the kit installs, "Replace stub" regenerates that module's pages with the real generator through the ownership marks, keeping the port links and PLC tags (the interface is the stable part).
- **Opening a site made with a kit you do not have**: opens as an ordinary project; the site panel lists "built with Crane kit 0.3; not installed", live sim uses the snapshot's stand-in behaviour, with a visible banner and an install link. Nothing is lost.
- **Version skew**: descriptor schema version and module version are recorded per instance; a newer module with a changed port set triggers a migration proposal (diff of ports), never an automatic rewire.
- **Disabling a kit** later behaves as "not installed".
- **No hidden code across add-ons**: kits do not call each other; the site builder calls only generators the program exposes (`generate.*`) and descriptors.
- The site builder works with **zero other kits** using generic stand-ins plus core generic parts (generic motor feeder, tank, belt, E-stop), so it is useful the day it ships and every kit makes it richer.

## 7. What stays in core, what goes in the kit

**Stays in core (the site builder is never the only way to reach them)**
- The approved shared crate **`novo-plant`** (plant models, hydraulics, product flow; added by the coordinator in its own PR) and its known-case tests.
- The **shared sim panel** and the generalised **Machine view** (crane plan K20, "sims on shared panel" thread), the site world scheduler and domain trait (extension of `novo-machine::cosim`), the `module_interface` schema, matcher and capability registry, `site::connect` generators.
- Multi-section cabinets and section wiring (and its follow-ups C3), `novo-tree` locations, `novo-cables` proposals at boundaries, `novo-numbering`, `novo-commissioning`, `novo-checks`, `novo-safety`, selectivity, transformer and start-dip engines, heat, EMC, PLC engines and runtime, fault injection, Cogs, controller host.
- The site plan page type and its routing (core request C1), site-level checks (core C2): unmatched ports, cross-machine tag clash, interlock cycles, unreachable stop, cable not routable, tray fill, unsafe start order.
- One tiny teaching example `mini-site` built from core-only generic modules (pump fills a tank, a belt takes a product) so core lessons, tests and the start centre need no add-on. The existing multi-section examples (`site-plant`, process site #2729) stay in core as fixtures.
- Generic parts and the generic stand-in modules.

**In the kit (data, rules, UI that is site-specific)**
- The Site configurator and site plan tools (UI on top of the core page type and matcher), templates and example sites (below), the site sequencer templates, the cause-and-effect and interlock-matrix editors, the commissioning plan generator for sites, the document pack templates, the site lessons and the stand-in library.

## 8. Commissioning and site documents

**Commissioning (virtual and real)**: uses `novo-commissioning`.
- **Virtual commissioning**: run the generated PLC program against the plant models in the site sim; generated test bench (section 4.5) executes the cause-and-effect matrix; I/O loop checks run with forced values; results become pass/fail rows. Honest label: simulation, not the real plant.
- **FAT/SAT plan** generated from the project: per machine and per area sheets, loop check list per signal (source, cable, terminal, address, expected value, tolerance), motor rotation and direction, insulation and continuity records (core 61439/60204-1 records), safety function tests (stop time vs required, from the safety engine), sequence tests, alarm tests, punch list with photos and red-lines from the existing commissioning engine, progress per area.
- **Retest after change**: a change in the project marks the affected tests stale.
**Documents** (Dutch and English): site single-line, site plan, area layouts, inter-machine cable schedule and junction boxes, site I/O list and PLC tag list, bus topology, interlock and cause-and-effect matrix, functional description generated per sequence, alarm list, power and energy budget with dip results, heat per room, equipment list and BOM aggregated across modules, test records, risk assessment seeds per machine (ISO 12100 module), handover entry, operating instruction draft. All go through the output centre and the handover pack. Every number carries its basis.

## 9. Examples, templates, lessons
- Examples built through the spec pipeline and gates: **Water treatment and packaging site** (pump station + tank + conveyor + filler + PLC + MCC), **Warehouse site** (conveyors + crane bay + palletiser + PLC), **Pumping and ventilation plant**, **Mini site** (core), **Full factory** (all kits, very large, the flagship). Each with walkthroughs, defect projects, golden run summaries, scorecard rows.
- Templates: empty site with control room and MCC room, process-site skeleton, line-plus-crane skeleton.
- Lessons (track "Site design", programme Koper): reading a site, interface thinking, wiring machines, site PLC and sequencing, interlocks and safety across machines, start-up and dip, virtual commissioning, fault finding on a site, retrofit of a machine into a running site, documentation handover. Through the lesson pipeline.

## 10. Honest limits (said in the product)
Planning and teaching models; physics are simplified and labelled; not a safety certification, not a lifting-equipment or pressure-system design approval; PLC code is an interpreter of a standard subset, not vendor firmware; generated code is a starting point the engineer reviews; stand-ins are placeholders; the site sim does not replace a real FAT. No customer data in the repo; no vendor CAD or norm text.

## 11. Build phases and threads

**Phase 0: Prerequisites already planned elsewhere (track, do not duplicate)**: host kinds (crane plan K1-K3), `novo-plant` crate PR (coordinator), PLC kit T0 radio binding, T17/T18 runtime and ST interpreter, K20 Machine view, sims on shared panel, `simulation` host kind, process-site PR 2729 and PR 2664 multi-section.

**Phase 1: Contract in core (starts after the host kinds exist; can write schema now)**
- S1 `module_interface` schema 1 + loader + validator + matcher (`site::connect`) with known-case tests; schema doc in `docs/design/site-modules.md`.
- S2 Host: manifest dependencies/recommends, `machine-module`, `plc-library`, `site-template` kinds, capability registry. (Joins the crane thread's API 3 batch, one PR per kind.)
- S3 Core site data model on properties: areas, instances, links, ownership marks, regeneration engine (diff, apply, conflicts), with undo.
- S4 Stand-in modules in core (generic motor load, tank, belt, E-stop, PLC) implementing the domain trait.
- S5 Site plan page type and routing (C1), site checks (C2), section follow-ups (C3).

**Phase 2: Kits describe themselves (one thread per kit, parallel; each after S1/S2)**
- D1 crane descriptors, D2 process and pumping, D3 conveyor and packaging, D4 MCC feeders and lineup, D5 PLC and bus nodes, D6 building boards, D7 radio profiles. Each: descriptors, CI test that the descriptors pass `site::connect` self-tests, stand-in behaviour.

**Phase 3: Factory builder kit**
- S6 Package `addons/factory-builder`, CI pack/sign, catalogue entry with companions list (with the catalogue thread).
- S7 Site configurator UI: module palette, drop on plan, port matching UI with converter proposals, Generate diff.
- S8 Inter-machine wiring generator: power, signals, safety, bus; cables, junction boxes, terminals; numbering.
- S9 PLC site generation: signal table, I/O allocation via PLC kit generators, tag export, FB instantiation, managed regions.
- S10 Site sequencer (GRAFCET) and cause-and-effect matrix editors, generation to logic.
- S11 Missing-kit behaviour: stubs, replace-in-place, banner, version skew migration; tests for every combination (none, one, all kits).

**Phase 4: Combined simulation (largest; split by domain, run in parallel after S3/S4)**
- M1 Site world scheduler and domain trait (extension of cosim), determinism, record/replay.
- M2 Electrical network domain: site-level load, dip and trip feedback, black start.
- M3 Couplings: process + product flow + crane lift-zone + interlock conditions through port pairs.
- M4 3D site scene builder (from site plan and module scene ids), LODs, camera modes, trace overlay, click-to-cause.
- M5 Operator layer: generated HMI, alarm and event timeline, scenarios scripting, run compare, KPIs and report.
- M6 Cross-machine fault injection and cascade view, training mode and scoring.
- M7 Performance and scale gate (20 machines, 2000 I/O), 3D worker integration.
- M8 Validation suite (section 5.3) and golden runs.

**Phase 5: Commissioning, documents, content**
- C4 Site FAT/SAT plan generator and virtual commissioning runner (test bench from matrix).
- C5 Site document pack (single-line, plan, schedules, matrices, functional description), Dutch/English.
- C6 Examples and templates (five examples, gates, scorecard, defect projects), several threads.
- C7 Lesson pack, several threads by track.
- C8 QA: install/enable/disable matrix (no kit, each kit, all kits), project opens without the add-on, evidence per PR at 1366x768 and 1920x1080.

Order: Phase 0 (others) -> S1,S2 -> S3,S4,S5 -> D1-D7 parallel + S6 -> S7,S8,S9,S10,S11 and M1 -> M2-M8 -> C4-C8. First visible milestone: **Mini site** with stand-ins only (S1-S4, S6, S7 minimal, M1) running a live 3D sim of pump + tank + belt with a PLC; then each kit upgrades its stand-in.

## 12. Where the user finds it
File > New > Site; Simulate > Factory builder (Configurator, Site plan, Run site, Commissioning plan, Documents); Ctrl+K "site"; Learn > Site design. Not installed: no trace, except the catalogue entry; kit-only items in a site project say "needs Factory builder".

## 13. Decisions (the owner, 2026-12-16)
1. Name: Factory builder.
2. New pure crate `novo-site` approved (schema, matcher, site world). The coordinator adds it to the crate list in its own small PR before S1 code starts.
3. A tiny core `mini-site` with stand-ins: yes.
4. Manifest `requires`/`recommends` plus "Install selected" in the catalogue (never bundled): yes.
5. Flagship examples are THREE: (a) water treatment plus packaging site, (b) warehouse with crane, and (c) the owner's addition on top: an integrated pump station feeding fluid packaging (seed oil or chemical plant). Order of build is open; (c) is his own priority pick.
6. PLC families: Siemens first, Schneider second, Beckhoff third. Generated code and tag export target Siemens (TIA) first.
7. Vendor project import: not now. Integration with the PLC kit must be complete (I/O wizard, bus topology, runtime, tags, test bench, HMI).
8. Simulation order accepted: electrical + process + product flow first, crane lift-zone in M3.
9. Site-level safety must be very complete: it is the bread and butter. Scope raised: E-stop chains, zone interlocks, guard locking, light-curtain muting, safe speed/STO/SS1 across machines, safety PLC allocation, cross-machine stop-category matrix, safety function validation in the sim, safety documents. Depends on the core safety research lanes.
10. No real supply data yet: typical values, labelled estimate.
11. Scale target 20 machines / 2000 I/O: yes (to be measured).
12. Dutch and English documents from the first release: yes.

## 14. Chemical / seed oil flagship scope (the owner, 2026-12-16)
- Hazardous areas (ATEX zones, Ex-rated devices): later, not in the first version of the example.
- Fluid properties (viscosity of seed oil, solvents and so on): planning values, labelled estimate.
- Packaging: all named types are in scope: bottles, drums and IBC totes, filled by volume and by weight (filler station models for each; dosing by flow meter and by load cell).
- No open questions remain at this stage.
