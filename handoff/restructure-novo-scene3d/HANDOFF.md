# Handoff: novo-scene3d

Merged as #2349. Follow-up: claude/register-novo-scene3d (registration only). Remaining optional: point novo-interop at novo-scene3d and drop its novo-view3d dependency.
Done: files moved with git mv (history kept); tests/build.rs moved to novo-scene3d/tests; view3d re-exports; clippy -D warnings and fmt clean; tests 210 (view3d) + 91 (scene3d) = 301 as before; interop 444 unchanged.
Small non-move edits, all forced by the crate boundary: `MeshData::add_box` pub(crate) -> pub; `Shape` lost `#[non_exhaustive]` (renderer.rs matches it exhaustively and lane 4D has that file open); `scene::BOUNDS_CALLS` is visible to view3d's cost test through feature `bounds-counter` (dev-dependency only, release code unchanged); view3d dev-dependency on novo-layout for tests/gpu.rs.
novo-scene3d is a path dependency of novo-view3d (not in `[workspace.dependencies]`, CLAUDE.md says the coordinator registers crates).
Evidence: headless GPU image hashes (lane 4D harness, lavapipe) and the 360-frame widget run identical on main and branch; QA gate numbers on the mount under qa/pr<N>-<sha8>/.
Avoid while open: crates/novo-view3d/src/render/renderer.rs (#2339), widget/show.rs (#2340), novo-app view3d.rs (#2334).
Resume: `CARGO_TARGET_DIR=/tmp/kt cargo test -p novo-scene3d -p novo-view3d -p novo-interop`.
