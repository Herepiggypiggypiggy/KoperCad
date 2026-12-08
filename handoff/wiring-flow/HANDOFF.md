# Wiring flow: handoff

Done: PR 1 #2530 (pin menu on kit rows, merged). PR 2 branch `claude/wiring-hover-targets`: pin hover and landing-pin highlight, connect flash.

Code: `crates/novo-editor/src/view/menus.rs` (menu); `view/render.rs` (`update_preview` rings, `paint_connect_flash`); `view.rs` (`ring_mm`, `PIN_RING_PX`, `PIN_TARGET_PX`, `pin_feedback`, flash detection at the start of `show`); `novo-app/.../scene_dump.rs` (`pin_feedback` line for scenarios).
Select-tool hover deliberately shows no text label (existing test); only the ring grows.

Resume:
```
export CARGO_TARGET_DIR=/home/user/kcad-target
cargo test -p novo-editor
scripts/qa.sh --only pin-hover --out /mnt/project-files/qa/pr<N>-<sha8>/
```
Next: keyboard flow (Enter finishes, Esc, Tab), end markers, cross-page jumps; see ROADMAP.md. Cloud disk: delete `debug/examples` and test binaries in `deps` before full runs; a full `cargo test --workspace` does not fit, CI runs it.
