# 3D scene build off the window thread: design note (T15, 2026-12-07)

For the dedicated 3D thread. Owner of the area: 3D lane (WS-29, restructure lane 4D). T15 only measured it.

## Measured (release, one container, 600-page project, 29 cabinets)
- One cabinet scene with routed wires: 48 ms. Route the whole project plus one cabinet: 57 ms (`scale_bench`, row "3d rebuild after an edit", budget 400 ms in CI).
- All 29 cabinets: 1.0 to 1.3 s. No app path does this: the view builds only the cabinet shown, once per project revision (or per layers, hidden items, build-order step, wire-it step, duct-fill or model change).
- So a frame that rebuilds costs about 50 to 60 ms plus drawing; at 600 pages a rebuild after every edit is one dropped frame. Bigger cabinets or the Wires layer on a 2,000-wire cabinet cost more (routing is the slow part, `routing_ms` in `mode.stats.build`).

## Where it runs today
`crates/novo-app/src/app/view3d/mod.rs`, in the frame function, block `if stale { ... }` (about lines 485 to 600):
1. `novo_routing::model::route_project(project)` (only with Wires layer or duct fill, only for a new revision).
2. `duct_fill`, `model::wires_with`, `hot_devices`, `wires::facts` into `mode.duct_fill`, `mode.wires`, `mode.wire_facts`.
3. `model::scene(project, id, &options)` then `mode.models.plan/apply`, `surfaces::summarize`, `surface_devices::push`, `duct_fill::tint`.
4. Layers, hidden items, build-order step, `build::refresh(&mut current, shown)` against the old scene, `device_shape::ensure` into the shared `mode.library`, `mode.models.prune`.
5. Stores `mode.built = Some((id, revision, Arc<Scene>))` and the `built_*` markers that decide `stale`.
Stale test reads: `mode.models.revision`, `built`, `built_layers`, `built_assembly`, `built_wire_it`, `built_hidden`, `built_duct_fill`.

## Proposed design
- A `SceneJob` like `CheckJob` (`app/checks.rs`) and `PdfJob` (`app/pdf/mod.rs`): one worker at a time, request key = `(id, revision, layers, assembly, wire_it, hidden, duct_fill, models.revision)`.
- The worker gets: a `Project` clone (cheap, shared valid cache entries), the key, the previous `Arc<Scene>` for `build::refresh`, and a clone of `mode.library` (an `Arc<MeshLibrary>`; `Arc::make_mut` copies on write). Models (`mode.models`: STEP and maker meshes) are the hard part: `plan`/`apply` take an egui context (texture upload?). Split planning (pure, in the worker) from upload (on the UI thread when the bundle lands).
- Result bundle: `scene`, `wires`, `wire_facts`, `duct_fill`, `assembly_steps`, `library`, `routing_ms`, `scene_ms`, the key. The UI thread swaps all fields in one step and sets the `built_*` markers from the key. A result whose key no longer matches is dropped (a newer one is already queued).
- While a job runs the old scene stays on screen (no blank, no spinner on small cabinets); show the small "updating" dot only after about 150 ms. A first build with nothing to show uses the existing empty state plus the dot.
- Small cabinets: keep the synchronous path under a threshold (like `BACKGROUND_FROM` for checks and PDFs) so QA scenarios and tests that read `mode.built` right after a frame stay deterministic. Suggested: background when the last build took over 25 ms.
- Panics in the worker come back as text and fall back to the synchronous build for that key (same as `checks.rs`), never an endless "updating".

## Tests to write
- Pure: bundle built on a worker equals the synchronous build (same `Scene` items) for the motor starter and a generated cabinet; key mismatch drops the result.
- App: big cabinet (use `big_project`) shows the old scene, then the new one within N frames; two edits in a burst cost one job in flight, not two.
- QA scenario with `frame_stats` on a 600-page project in 3D (`target/scale600.novo`, like `21077-scale-frames.qa`): worst UI pass under 50 ms right after an edit.
- Budget row exists: `3d rebuild after an edit` (400 ms), so a regression shows in `perf.yml`.

## Traps
- `mode.library` is shared with the renderer; never mutate it from the worker without cloning.
- Pick state and `pending_select` read `mode.built` right after the build; keep them on the UI thread and tolerate "not built yet".
- Wire-it and build-order steps change the key on every click: coalesce, do not queue.
- The Cabinet view has its own scene path (`app/cabinet`); this note covers the 3D workspace only.
