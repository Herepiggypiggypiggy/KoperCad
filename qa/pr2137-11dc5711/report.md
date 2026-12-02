# PR 2137 evidence

source at git 11dc571124eae66387831c3ef2b55000949d9ba3 (HEAD.txt)

Unit test only (no UI or app code change), so no screenshots and no QA scenario; CI runs it.

- `cargo test -p novo-app --lib -- lost_focus_tests`: 2 passed.
- Guard on the unguarded code (`committed()` using `response.lost_focus()` as on 0fb03f9268c8fed6053e74f63802672df5e85acf before #2134): the new test fails, left 2, right 1 (two commits for one Enter).

## Sweep of other lost_focus sites (outside inspector.rs)

Sites, and how many of their next lines compare with the shown value (!=), skip an empty text or check changed():

- background_panel.rs: 1 site(s), 0 with a comparison
- cabinet_door.rs: 1 site(s), 1 with a comparison
- cabinet_panel.rs: 2 site(s), 1 with a comparison
- cabinet_rails.rs: 3 site(s), 0 with a comparison
- cabinet_routes.rs: 3 site(s), 0 with a comparison
- cabinet_rules_panel.rs: 2 site(s), 1 with a comparison
- cable_controls.rs: 1 site(s), 0 with a comparison
- cable_cores.rs: 1 site(s), 1 with a comparison
- centre.rs: 1 site(s), 0 with a comparison
- commissioning.rs: 1 site(s), 0 with a comparison
- commissioning_test.rs: 2 site(s), 0 with a comparison
- controller_card.rs: 2 site(s), 0 with a comparison
- custom_device.rs: 1 site(s), 1 with a comparison
- drawers.rs: 1 site(s), 1 with a comparison
- electrical.rs: 1 site(s), 1 with a comparison
- electrical_plant.rs: 2 site(s), 4 with a comparison
- emc.rs: 1 site(s), 0 with a comparison
- eplan_import.rs: 1 site(s), 1 with a comparison
- eplan_parts.rs: 1 site(s), 1 with a comparison
- languages.rs: 1 site(s), 1 with a comparison
- learn_suite.rs: 1 site(s), 0 with a comparison
- macro_actions.rs: 1 site(s), 0 with a comparison
- macro_browser.rs: 1 site(s), 0 with a comparison
- numbering.rs: 3 site(s), 0 with a comparison
- outline.rs: 2 site(s), 0 with a comparison
- project_settings.rs: 1 site(s), 0 with a comparison
- protection.rs: 2 site(s), 1 with a comparison
- revisions.rs: 2 site(s), 0 with a comparison
- sizing.rs: 1 site(s), 1 with a comparison
- standards.rs: 1 site(s), 0 with a comparison
- variants.rs: 2 site(s), 1 with a comparison
- view3d_nudge.rs: 1 site(s), 0 with a comparison
- wire_panel.rs: 3 site(s), 0 with a comparison
