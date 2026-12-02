# Architecture

One page: the crates, the layers they sit in, and where a new feature goes. Measured on `main` ad13d132 (2026-12-02): 40 crates, about 777,000 lines of Rust. Crate owners and one-line purposes are in [`../CLAUDE.md`](../CLAUDE.md); the interface is described in [`DESIGN.md`](DESIGN.md).

## Rules that shape everything

- `novo-core` holds the model and is the single source of truth. Other crates read it through queries and change it only through commands, so undo, scripts and AI edits share one path. Only the data-model workstream changes its public API.
- Engines are pure (no UI dependencies) and testable without a window. The program shell (`novo-app`) stays thin over engines; an engine without a UI entry is not done.
- Python (`novo-py`) and the command line (`novo-cli`) are integration layers, never the core. `unsafe` is denied workspace-wide.

## Layers (regular dependencies, no cycles)

Read from the bottom up; a crate depends only on crates in its own layer or below, with the exceptions listed under "Known odd edges".

| Layer | Crates | Role |
| --- | --- | --- |
| Shells | `novo-app`, `novo-cli`, `novo-py`, `novo-ai` | The program, the command line, the Python module, the assistant. `novo-app` depends on almost everything and is 33% of the code. |
| Outputs and interchange | `novo-pdf`, `novo-interop`, `novo-revisions`, `novo-commissioning` | PDF export, DXF/EPLAN/STEP/Excel, revisions and diff, commissioning mode. |
| Results and checks | `novo-reports`, `novo-checks`, `novo-view3d`, `novo-heatview` | Generated pages and lists, design checks and standards rules, the 3D cabinet view, heat visuals. |
| Domain engines | `novo-editor`, `novo-plc`, `novo-sim`, `novo-emc`, `novo-cfd`, `novo-thermal`, `novo-routing`, `novo-cables`, `novo-terminals`, `novo-xref`, `novo-numbering`, `novo-parts`, `novo-workflow`, `novo-learn`, `novo-machine`, `novo-layout` | The electrical and cabinet logic: editing tools, PLC and I/O, simulation, EMC rules, thermal and flow solvers, wire routing, cables, terminals, cross references, wire numbering, part catalog, keyboard commands, lessons, crane model, cabinet layout. |
| Foundation | `novo-core`, `novo-symbols`, `novo-storage`, `novo-canvas`, `novo-drive`, `novo-controller`, `novo-addons`, `novo-flags`, `novo-safety`, `novo-theme`, `novo-util` | Model, IEC 60617 symbols, SQLite project file, GPU canvas (needs only core and symbols), drive and motor, virtual controller, add-on manager, problem flags, functional safety calculation, design tokens, shared helpers (slug, CSV, number formatting, three-vector math). Most of these have no internal dependencies. |
| Test support | `novo-tests` | Fixtures and cross-crate tests (also used by `novo-app` today, see below). |
| Examples | `novo-examples` | Shipped example projects; `novo-core` only. |

Most depended on: `novo-core` (28 dependants), `novo-symbols` (15), `novo-layout` (14), then `novo-parts` and `novo-storage` (8 each).

## Where to add a feature

1. **A new fact in the project** (a property, a kind of object): model change, asked from the data-model workstream (`novo-core`), stored by `novo-storage` (migration if the file format changes; see [`FILE-COMPATIBILITY.md`](FILE-COMPATIBILITY.md)).
2. **A new calculation or rule**: a pure engine crate if it is big (add the crate through the coordinator, the crate list is fixed), otherwise a module in the nearest engine (`novo-checks` for problems, `novo-reports` for lists, `novo-emc` for EMC rules, `novo-thermal` or `novo-cfd` for heat, `novo-sim` for simulation). Findings reach the user through `novo-checks`.
3. **A new editing action**: a command (the one path that undo, scripts and AI share), registered in `novo-workflow`'s command table with its default key, so `Ctrl+K` finds it.
4. **A new symbol or part**: `novo-symbols` (symbols and connection points) or `novo-parts` (catalog, circuits, part geometry).
5. **A new export or import**: `novo-interop` for foreign formats, `novo-pdf` for PDF, `novo-reports` for lists and Excel.
6. **Its screen**: a thin module in `novo-app/src/app/`, styled with `novo-theme` tokens, with one entry point (menu, panel or command) named in the pull request, and a QA scenario in `qa/scenarios/`.
7. **Script and CLI access**: a verb in `novo-cli` and, where useful, a function in `novo-py`.

## Known odd edges (restructure candidates, see the restructure plan)

- `novo-app` depends on `novo-tests` as a regular dependency (the example project builder lives there).
- `novo-ai` depends on `novo-py` for JSON snapshot helpers.
- `novo-interop` depends on `novo-view3d` (STEP import uses the scene and mesh model).
- `novo-pdf` and `novo-interop` link the GPU canvas crate for drawing primitives.
- `novo-plc` depends on `novo-editor` for the wiring routine.
- `novo-checks` (10 internal dependencies) and `novo-reports` (9) sit in the middle, so changes there recompile most of the stack.

## Where the code is large

`novo-app` (253,000 lines; 160 files each carry `impl NovoApp`, every feature keeps its state as fields on the one `NovoApp` struct), then `novo-parts`, `novo-interop`, `novo-checks`, `novo-reports`, `novo-layout`, `novo-cfd`, `novo-workflow`, `novo-view3d`, `novo-editor`. Features added to `novo-app` should keep their state in their own struct inside their own module folder so the shell stays thin.

## Keeping this page true

When a pull request adds, removes or moves a crate or a top-level module, or changes a dependency edge in a `Cargo.toml`, it updates the table above. Per-feature designs live in [`design/`](design/); the repository's documents are grouped in the docs index once it is merged (`docs/README.md`).
