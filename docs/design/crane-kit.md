# Crane kit: the first real add-on

Status: design (draft). Owner: crane-kit thread. Related: [addons.md](addons.md), [drive-crane-simulation.md](drive-crane-simulation.md), [crane-sim-example.md](crane-sim-example.md), the catalogue repo `kopercad-addons` (own thread).

## Decision

Tadjiro (2026-12-10): the hoist and crane simulation becomes an optional add-on, a complete **crane kit** with its own examples and configurators. Add-ons are never bundled with the installer; they install on demand from the catalogue.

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
- Decided: all seven kinds are add-on API 3 (`manifest::API_VERSION` 2 to 3; `MIN_API_VERSION` stays 1; the wasm `HOST_API_VERSION` stays 1). A manifest using a kind under `api_version` below 3 is refused with the same message style as the API 2 panel kinds, and an older program refuses an API 3 add-on whole. The first host PR bumps the constant; later kind PRs reuse 3 (no further bump until the set is frozen). Existing add-ons and `requires_app` ranges are unaffected.
- Signing: the real KoperVonk key is still not made (see addons-signing.md); the kit ships unsigned until then.
