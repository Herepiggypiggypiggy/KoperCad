# Crane kit: the first real add-on

Status: design (draft). Owner: crane-kit thread. Related: [addons.md](addons.md), [drive-crane-simulation.md](drive-crane-simulation.md), [crane-sim-example.md](crane-sim-example.md), the catalogue repo `kopercad-addons` (own thread).

## Decision

The owner (2026-12-10): the hoist and crane simulation becomes an optional add-on, a complete **crane kit** with its own examples and configurators. Add-ons are never bundled with the installer; they install on demand from the catalogue.

## The split

**Stays in core** (other machines need them): motor and drive simulation (`novo-drive`), crane kinematics engine and the fixed-step loop (`novo-machine`), Cogs, hoist and brake safety checks, the live view, the controller add-on host, generic parts (contactors, relays, motors). Core keeps one small teaching example of a hoist (a single hoist motor with brake, no travel).

**Moves into the kit:**

| Part | Today | In the kit |
| --- | --- | --- |
| Examples | `examples/crane-cabinet`, `examples/crane-simulation`, `examples/template-crane` | the same three, as example folders in the package |
| Template and options window | `template/crane.rs`, `template/crane_window.rs`, `app/crane/*` (setup, state, ui, load) | the configurator (below) |
| Crane parts | Siemens 3RT/3RV/3UG, Pilz PNOZ X3P rows used by the cranes (`docs/parts/crane-sources.md`) | a parts file contributed by the kit |
| Cogs models | phase monitor relay, 2-channel E-stop safety relay, crane limit models | a cogs library in the kit |
| Safety function sets | hoist, travel, E-stop, overload, slack rope, end limits | a safety-function set file |
| Lessons | `assets/lessons/crane-hoist` and crane walks | a lesson pack (own programme track) |
| Radio profiles | the generic 3-motion radio profile | stays with the `controllers` add-on; the kit depends on it |

## What the kit adds (user view)

- **Simulate > Crane kit** menu group: Configurator, Examples, Duty class check.
- **Configurator** (a wizard window, one per crane, output is a full project): hoist (capacity, falls, lift height, speeds, pole-changing or drive), trolley and bridge travel (span, runway length, speeds, drives), duty class (FEM 9.511 or ISO 4301 group, M-class from load spectrum and starts per hour), control (radio, pendant), supply. It sizes motors, brake, drives, contactors, protection and cables with the core engines, and generates the schematic, cabinet layout, 3D scene and a wired live simulation bound to the radio.
- Every number the configurator shows is labelled estimate or exact and carries its source, as the rest of the program does.
- Ctrl+K finds "crane" commands only while the kit is enabled.

## What the host needs first (core PR, small)

Add-ons today contribute commands, panels and data files for kinds the program reads (`[[contribute]] kind`). The kit needs new kinds, each additive and API 3:

1. `example`: an example folder (same format as `examples/<id>/`), listed under Examples with "Crane kit" as the source.
2. `template`: a template entry that opens a wizard declared as a panel (see 6).
3. `lesson-pack`: lessons in the existing lesson format plus programme metadata.
4. `cogs-library`: `*.cog.toml` files, trust from the package hash (the package install prompt replaces the per-cog Allow prompt; the cog sandbox stays).
5. `parts`: part rows in the catalogue format, with source tags.
6. `wizard`: declarative wizard (fields, ranges, units, validation, outputs), rendered by the program with the UI kit; the generation step runs the kit's engine (wasm) or a declared core generator. The wizard may only call generators the program exposes (`generate.crane_project`), so the kit carries data and rules, not code that edits projects.
7. `safety-function-set`: rows the safety link reads.
8. `simulation`: a 3D scene and its simulation model (bodies, joints, sensors, actuators, signal bindings) as declarative data; the engines (`novo-machine`, `novo-drive`, `novo-view3d`) run it. Shared by the crane, PLC, conveyor, process and building kits. The crane kit's hoist, trolley and bridge scene is the first user.

A kit that is not installed leaves no trace in the UI. A project made with the kit opens without it (the generated project is ordinary data); the kit-only items (wizard re-run, lesson) show "needs Crane kit" with an install link.

## Migration and tests

- Move in this order so main stays green: (1) host kinds, with the controllers add-on as the test user; (2) generate the kit package from `addons/crane-kit/` in CI (same pack step as `controllers`); (3) switch the example registry and templates to read from the installed kit, with a **bundled-for-tests** path so `cargo test` and the QA gate still see the crane (tests install the kit from the repo build, not the catalogue); (4) delete the moved sources from core; (5) lessons: the core lesson and scenario tests that use the crane either switch to the small core hoist example or install the kit in their fixture. Lessons in the kit are checked by the kit's own gate.
- Golden outputs, example gates and the scorecard keep running over the kit examples (gate runner takes the kit folder as an extra example root).
- Physics: the kit adds known-case tests (hoist speed and time against hand calculation, brake torque margin, FEM class table values, motor sizing against catalogue rows) next to the engine tests in core.

## Work split (threads)

1. **Host kinds** (core, small PRs): example, template, lesson-pack, cogs-library, parts, wizard, safety-function-set.
2. **Kit packaging and CI**: `addons/crane-kit/`, pack, sign, publish to the catalogue (coordinates with the catalogue thread).
3. **Move**: examples, parts, cogs, lessons; core keeps the small hoist example.
4. **Configurator**: duty class, sizing, project generation.
5. **Safety function sets and lessons** for the crane.

## Open questions

- Decided (2026-12-10): the wizard is declarative and calls core generators. The wizard manifest has an optional `engine` field reserved for a later sandboxed wasm step (host API 1 already runs sandboxed engines), so adding code later does not break kits written now.
- Decided: all eight kinds are add-on API 3 (`manifest::API_VERSION` 2 to 3; `MIN_API_VERSION` stays 1; the wasm `HOST_API_VERSION` stays 1). A manifest using a kind under `api_version` below 3 is refused with the same message style as the API 2 panel kinds, and an older program refuses an API 3 add-on whole. The first host PR bumps the constant; later kind PRs reuse 3 (no further bump until the set is frozen). Existing add-ons and `requires_app` ranges are unaffected.
- Signing: the real KoperVonk key is still not made (see addons-signing.md); the kit ships unsigned until then.

---

# Plan (2026-12-10, per the owner: one kit needs many threads)

Plan only for the kit content; the host-kinds work in core continues (every kit needs it). Same shape as the other kit plans in `handoff/kits/`.

## 1. Rule of the split
Engines, checks, simulation, safety and standards stay in core. Crane examples, templates, configurators, part libraries, cogs and lessons are the kit. Add-ons are never bundled; they install from the catalogue.

## 2. Stays in core
- `novo-drive` (motor, drive, brake, rope, hoist logic, closed loop), `novo-machine` (crane kinematics, co-simulation loop, bindings), Cogs, controller host, live view, 3D hoist view (`hoist_3d`, `novo-view3d crane_user`), hoist and brake checks, `novo-safety`, wire sizing, selectivity, heat, start dip.
- Generic parts (contactors, motors, breakers, drives, transformers, relays, generic radio profile).
- ONE small teaching example `hoist-basic` (one hoist, brake, two limits, E-stop; no travel) so core lessons, progression tests and the start centre need no add-on.
- New core engine modules the kit relies on, written once and tested against hand calculations: duty class and mechanism class (ISO 4301-1 / FEM 1.001), wheel and rope load, travel resistance and drive sizing, brake sizing and stopping distance, skew and acceleration limits. They are general mechanics, so other machines use them.

## 3. Moves out of core
- `examples/crane-cabinet`, `examples/crane-simulation`, `examples/template-crane` (spec folders, goldens, walkthroughs, READMEs, defects).
- Code builders: `novo-examples gallery/template/crane.rs`, `app/template/crane_window.rs`, `app/crane/*` (setup, state, ui, load). The kit uses spec folders and the wizard instead.
- Lessons `assets/lessons/crane-hoist` and the crane rows in `registry.json`, paths and claims; crane scenarios in QA (move to the kit gate).
- Parts named by the crane examples (Siemens 3RT/3RV/3UG, Pilz PNOZ X3P, `docs/parts/crane-sources.md`), plus the still-generic rows listed in `example-m2-cranes` (pole-changing motor, brake rectifier, radio receiver, VFD, 48 V relay and lamp, limit buttons, cables) replaced by real maker rows with source tags.
- Command ids `file.example_crane*` become kit-contributed (start centre count, `registry.json`, golden `commands.tsv`, information-architecture table: the known recurring trap).
- Core tests that use the crane (`radio_hoist`, `travel`, `radio_machine`, `eplan_verify`, `route_through_ducts`, `starter_macros_clean`, lesson progression): switch to `hoist-basic`, or install the kit in the fixture (tests install from the repo build, not the catalogue).

## 4. What the kit contains
- **Examples** (each with walkthrough, golden, README, defect project for fault-finding): overhead single-girder crane (radio, pole-changing hoist, VFD travel), double-girder crane with VFD hoist and encoder, jib/slewing crane, gantry crane, hoist-only (monorail), 2 cranes on one runway with anti-collision, crane on the safety kit's STO/SS1 functions.
- **Templates**: overhead crane, gantry, jib crane (open the configurator).
- **Parts file**: hoist motors (pole-change, VFD-rated), brake motors and brake rectifiers, crane drives, travel gear motors, radio receivers and transmitters, limit switch blocks (rotary and lever), overload and load cells, festoon and conductor rail, crane contactors and relays, with source and estimate/exact tag on every row.
- **Cogs library**: phase monitor, 2-channel E-stop relay, slack-rope, overload cut-out, two-speed hoist logic, anti-collision, travel skew, brake test.
- **Safety function set**: E-stop, hoist upper and lower ultimate limits, overload, slack rope, travel end limits and buffers, brake monitoring, STO/SS1 on VFD hoist, anti-collision, radio loss. Requirements per function come from the core safety spec; levels are calculation aids, never certification.
- **Lessons** (programme track Machines): crane anatomy, sizing a hoist, duty class, two-speed hoist control, VFD hoist and brake logic, travel and skew, limits and ultimate limits, radio control, safety functions of a crane, fault finding (welded contactor, lost phase, brake not lifting), commissioning and load test, retrofit of an old crane.
- **Reports**: crane data sheet, duty class and sizing report, test and inspection checklist (ISO 9927 style), mechanism class table. Dutch/English via core language packs.

## 5. Configurators (declarative wizards calling core generators)
A. **Crane configurator** (first slice built: kit card "Overhead crane (configurator)" under File > Templates and examples and Ctrl+K, generator `generate.crane_configured`, engine `novo_drive::sizing::crane_config`; the rest below follows) (Simulate > Crane kit > Configure): type, capacity, class, hoisting (height, speed, falls, rope), trolley and bridge (span, runway, speeds, drives), control (radio/pendant), supply, options (anti-collision, load display, second hoist). Sizes motors, brakes, drives, protection, cables and cabinet with core engines, then generates schematic, cabinet, 3D scene, wired live simulation, report and the matching safety function set.
B. **Duty class and motor check** (built: kit template "Crane check: Duty class and motor check", generator `generate.crane_duty_check`, engine `novo_drive::sizing::duty_check`; reads the answers the configurator keeps as `crane.config.*`): load spectrum, starts per hour, FEM / ISO 4301 group and mechanism class; motor and brake thermal check against `novo-drive`.
C. **Retrofit helper**: read an existing crane's data (motor plates, drives) and propose the controls upgrade.
D. **Runway and 3D scene editor**: bridge, runway, hook and approach distances (for clearance and end-limit tuning).
Needs host wizard fields: number with unit and range, choice, table (repeating rows), and conditional visibility. The wizard asks only generators the program exposes (`generate.crane_project`, `size.hoist`, `size.travel`).

## 6. Honest limits
Planning and teaching models with generic numbers unless a row says otherwise. Not a safety function certification and not a lifting-equipment design approval (EN 13001, EN 15011, EN 14492 and national rules apply). No customer data in the repo. Every estimate is tagged.

## 7. Build threads
Wave 0 (core, parallel, from main): K1 host kinds (example, cogs-library; in progress), K2 host kinds (template, wizard, parts), K3 host kinds (lesson-pack, safety-function-set), K4 core engines for duty class, rope and wheel loads, travel and brake sizing (hand-calculation tests), K5 `hoist-basic` example plus switching core tests and lessons off the crane.
Wave 1: K6 kit package skeleton, CI pack and sign, catalogue publish (with the catalogue thread), kit gate (examples gates, scorecard over kit roots), K7 parts file (real rows, sources), K8 cogs library.
Wave 2 (needs K1 to K3, K6): K9 move the three examples into the kit (spec folders, goldens, command ids, start centre), K10 delete moved sources from core and fix every core reference (last PR of the move), K11 crane configurator A, K12 duty class and motor check B.
Wave 3: K13 safety function set and wiring checks for cranes, K14 further examples (double girder VFD, jib, gantry, monorail, two cranes), K15 lessons (several threads by track), K16 reports and checklists, K17 retrofit helper C, K18 runway and 3D scene editor D, K19 QA evidence and walkthrough per example (cabinet fit, heat, 3D).
Order: K1..K5 any order, then K6, K7, K8, then K9, K10 after the others in wave 1, K11/K12 after K2, K13 after K3. No stacked PRs: each from main.

## 8. Decisions and open questions
- Decided (coordinator, 2026-12-10): the 3D hoist view becomes a general machine view in core (new thread in wave 0, K20); the kit supplies scenes through the `simulation` kind.
- Class tables (FEM / ISO 4301, mechanism class) are editable tables tagged `unverified` until the owner supplies licensed copies of EN 13001, EN 15011 and ISO 4301. Only formulas in our own words go into the repo, never norm text.
- Which crane makers and part families first (Siemens/Pilz rows exist; drives and radios still generic).
