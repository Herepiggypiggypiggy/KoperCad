# Documentation index

Start with [`TESTER-README.md`](TESTER-README.md) if you use the program, [`DESIGN.md`](DESIGN.md) if you change the interface, and [`ARCHITECTURE.md`](ARCHITECTURE.md) (crates, layers, where to add a feature) if you change the code. [`ROADMAP.md`](ROADMAP.md) says where the project is.

## Using KoperCAD

| Document | What |
| --- | --- |
| [`TESTER-README.md`](TESTER-README.md) | First page for test users (also shipped in the release zip) |
| [`FIRST-DAY.md`](FIRST-DAY.md) | First day at work, plain steps, about 20 minutes |
| [`manual/`](manual/README.md) | The manual: first hour, files, motor starter, cabinet, workshop, handover, numbers, glossary, troubleshooting |
| [`BUILD-MODE.md`](BUILD-MODE.md) | Guided assembly and wiring at the plate |
| [`CUSTOM-DEVICES.md`](CUSTOM-DEVICES.md) | Making a device the library lacks |
| [`CIRCUIT-LIBRARY.md`](CIRCUIT-LIBRARY.md) | The standard circuit library (TOML) |
| [`QUERIES.md`](QUERIES.md) | Project queries and "My reports" |
| [`PLATE-DRAWING.md`](PLATE-DRAWING.md) | Mounting-plate drawing and drill table |
| [`PROTECTION.md`](PROTECTION.md) | Cable and protection calculations |
| [`EMC-FIELD.md`](EMC-FIELD.md) | EMC magnetic field estimate |
| [`busbar-impedance.md`](busbar-impedance.md) | Busbar and cable impedance |
| [`functional-safety.md`](functional-safety.md) | Functional safety calculation aid (`novo-safety`) |
| [`CLAUDE-ASSISTANT-TEST.md`](CLAUDE-ASSISTANT-TEST.md) | Trying the Claude assistant with your own API key |
| [`CLI-AUDIT.md`](CLI-AUDIT.md) | `kopercad-cli audit`, checks for scripts and CI |
| [`NETWORK.md`](NETWORK.md) | What uses the network |
| [`FILE-COMPATIBILITY.md`](FILE-COMPATIBILITY.md) | Project file compatibility between builds |

## Parts and data import

| Document | What |
| --- | --- |
| [`PARTS-LIBRARY-DESIGN.md`](PARTS-LIBRARY-DESIGN.md) | Parts library design (Wago, Phoenix Contact, Schneider, Siemens) |
| [`PARTS-BULK-IMPORT.md`](PARTS-BULK-IMPORT.md) | Bulk import, `kopercad-cli parts` |
| [`PARTS-TABLE-IMPORT.md`](PARTS-TABLE-IMPORT.md) | CSV and Excel parts tables with a mapping step |
| [`PARTS-MAKER-XML.md`](PARTS-MAKER-XML.md) | Maker parts XML import |
| [`RITTAL.md`](RITTAL.md) | Rittal enclosures and mounting plates |

## Design and plans

| Document | What |
| --- | --- |
| [`DESIGN.md`](DESIGN.md) | The single design reference for UI work |
| [`WORKFLOW.md`](WORKFLOW.md) | Pointer to `DESIGN.md` (old name) |
| [`design/`](design/) | One design per feature (PLC, wiring modes, 3D, heat, add-ons, learning, ...) and mock-ups |
| [`ONBOARDING-DESIGN.md`](ONBOARDING-DESIGN.md) | Example project and first-run walk-through |
| [`TEXT-PLACEMENT.md`](TEXT-PLACEMENT.md) | Text placement plan |
| [`EMC.md`](EMC.md) | EMC plan and scope (rules EMC-01..20) |
| [`thermal-validation.md`](thermal-validation.md) | Thermal solver validation against known cases |
| [`ROADMAP.md`](ROADMAP.md) | Roadmap summary |
| [`ARCHITECTURE.md`](ARCHITECTURE.md) | Crates, layers and where to add a feature |

## Tester and Windows hands-on checks

| Document | What |
| --- | --- |
| [`testing/`](testing/qa-suite.md) | QA suite, tester playbook, visual test user, Windows hand-offs |
| [`WINDOWS-CHECK.md`](WINDOWS-CHECK.md) | What only a person on Windows can confirm |
| [`WINDOWS-CLEAN-PROFILE.md`](WINDOWS-CLEAN-PROFILE.md) | Installer and first start on a clean PC |
| [`HANDS-ON-STANDARD.md`](HANDS-ON-STANDARD.md), [`HANDS-ON-WHEEL.md`](HANDS-ON-WHEEL.md) | Short hands-on checks |
| [`TEST_REPORT.md`](TEST_REPORT.md) | The tester's rounds and gate results (source comments cite this path) |
| [`lessons/`](lessons/COVERAGE.md) | Learning module coverage and gaps |
| [`examples/`](examples/) | Sample data |

## Audits and reviews

| Document | What |
| --- | --- |
| [`audit/AMBITION-REVIEW.md`](audit/AMBITION-REVIEW.md) | Is KoperCAD special and complete yet (2026-10-15) |
| [`audit/ui-coverage-cabinet-3d-sim.md`](audit/ui-coverage-cabinet-3d-sim.md) | UI coverage of cabinet, 3D and simulation |
| [`PRO-PANEL-GAP-ANALYSIS.md`](PRO-PANEL-GAP-ANALYSIS.md) | Panel building gap analysis (source comments cite this path) |
| [`design/visual-audit-2026-10-16.md`](design/visual-audit-2026-10-16.md), [`design/3d-panels-audit.md`](design/3d-panels-audit.md) | Visual audits, kept beside their screenshots |

## Building and releasing

| Document | What |
| --- | --- |
| [`LOCAL-BUILDS.md`](LOCAL-BUILDS.md) | Building without GitHub Actions minutes |
| [`release-notes/`](release-notes/README.md) | Release notes, one page per release candidate, and where the beta overview lives |
