# Window framework v2 (T2) roadmap

Scope: readiness plan section 5.3. Four classes (docked, floating, dialog, centre), one header, one rule book.

Done (M1 slice, behind the old UI): `crates/novo-app/src/app/window2/` with class/spec, pure rules, layout memory per workspace, toast policy, header, dialog keys.

Next, in order:
1. Egui show functions per class that wrap panel.rs/panel_dock.rs (floating, dialog, docked) and read/write `LayoutBook` in app settings.
2. Move the Inspector to docked class (first visible change; names the place in the PR).
3. Centre class host (back button, replaces canvas area).
4. Lint test: no raw `egui::Window` outside the framework (warning mode first).
5. Conformance scenario at 1366x768 / 1920x1080, 125% and 150% scaling.
6. Swap `header::show` to the kit header when T1 lands it in novo-theme.
