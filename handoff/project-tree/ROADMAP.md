# Project tree: roadmap

Readiness plan phase 1 (section 4.5 of handoff/readiness-plan/PLAN.md): one project tree with pages and cabinet items under each location.

Done
- M1 model (merged #2474, #2479): `crates/novo-app/src/app/project_tree/` (pure, tested): locations, function groups, pages, cabinet, surfaces, rails and ducts; open target, breadcrumb, filters, landing rule.

Done (PR 2482, Navigator step 1)
- Locations view (old Cabinets) lists each enclosure's cabinet, plate, rails, ducts and surfaces under its location; a click opens Cabinet on it. `outline/cabinet_rows.rs`, `RowKind::Item`, `Act::OpenCabinetItem`.

Next, in order
1. Finish the Navigator move: make Locations the default view and retire Groups/Cabinets switch; All|Schematic|Cabinet filter from `ProjectTree::filtered`; one selection for both workspaces (a page row also highlights in Cabinet only when it is the shown page).
2. Breadcrumb and open-project landing from `ProjectTree::landing` (a cabinet-only project opens in Cabinet).
3. Context menus per node kind (reuse outline::tree edits).
4. Generated pages branch with stale marker; unplaced devices list.
5. Move the model to a pure crate if the coordinator approves one.

Open questions
- Pages with a function but no location sit at the top level; confirm with design.
- Sheets of generated pages are one node each for now.
