# Learn redesign: handoff
Code: `crates/novo-app/src/app/learn/suite/space.rs` (pages, home, header, layout of the path) and `space_pages.rs` (level and course pages). Metal colours: `crates/novo-theme/src/metals.rs` (colour literals are ratcheted by the UI lint, so new colours go there).
- Learn is an overlay flag, `learn.window` means the space is open. `frame.rs` draws `learn_space` in the central panel and hides rail, outline, drawer and HUD. No Workspace variant.
- Pages: Home, Level(id), Course(path id), All. `learn.programme`, `only_path`, `all_lessons` pick the page.
- Branch lanes come from `lane = 1|2` per course in `assets/lessons/programmes.toml`.
- Traps: never call `ctx.*` inside `ctx.input_mut` (deadlock); anchors must be registered (only `switcher.learn` is); every ui.toml key needs a `_nl` twin; regenerate with `UPDATE_ANCHORS_DOC=1 UPDATE_LESSON_REGISTRY=1`.
- Mockups: /mnt/project-files/learn-redesign/.
