# Lane 4D-UI: split giant UI functions (extra lane under 4D)

Scope: giant UI functions (>200 lines) from the END of handoff/codebase-map/long-functions.csv, as pure moves (strings identical, no public change). Lane 4D takes the front (examples). Skip view3d_show, cabinet_show, app.rs, app/state.rs, and areas lanes 4B/4C are moving (leaf areas: lesson, crane, assembly, template, standards, safety, calculations, cable, rail, addons, eplan, wire; heat/view3d/cabinet last).
Evidence: QA gate at 1366x768 and 1920x1080 from the exact PR head vs clean main, on the mount qa/pr<N>-<sha8>/ only.

Claims (in order)
1. print_preview.rs `preview_area` (201 lines)  -> claimed 2026-12-03
Next candidates: inspector.rs `inspector` (203), `inspector_body` (213), live_anim.rs `paint` (212), numbering_window (199, numbering area), project_settings_dialog (198).
