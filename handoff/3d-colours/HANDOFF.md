# Handoff: 3D colours (PR 2063) and big STEP progress

Branch `claude/project-thread-g2mdfl`, PR 2063 (STEP colours 3D-506, PE stripe 3D-494). Evidence: `qa/pr2063-34b55bdc/`.

Design:
- STEP colours: `novo-interop` `style.rs` reads solid and face colours, `build.rs` paints triangles (`Soup::tri_rgb`), `mesh.rs::levels_painted` simplifies per colour, cache format algorithm version 4, `novo-view3d` `MeshData::colors` -> vertex colour -> `scene.wgsl`. A model's colours show while `Item.tint == Item.class_tint`; a later tint (heat, EMC) paints over. Highlights move the colour by `Instance.shift`.
- PE stripe: `device_shape::pe_geometry`, runs from `build::model::pe_runs`, registered in `Scene::pe_strips`.

Note: PE band is by terminal order with equal widths, so a render, not exact width. The far level of detail of a PE strip is a plain box. The crane model does not take STEP colours.

Next: 3D-541 progress and Stop when the crane model reads a big STEP (`novo-app` `crane_model_load.rs`, `crane_model_state.rs`), separate PR from main, test with the 81 MB maker crane model (not in the repo).

Traps: cloud disk fills; build with `CARGO_PROFILE_DEV_DEBUG=0`, delete `debug/deps` executables. A full 3D QA sweep is about 3 minutes per run.
