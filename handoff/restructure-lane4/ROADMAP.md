# Restructure lane 4A: split the app shell

Scope: `crates/novo-app/src/app.rs` (4,898 lines: 631 lines of `mod`, `NovoApp` with 51 fields, a 2,600-line `impl NovoApp`, 1,200 lines of unit tests) and `app/workbench.rs` (`Workbench`, ~75 fields). No behaviour change. Proof for every PR: identical workspace test counts, identical `scripts/public-items.sh` output, QA gate scenarios equal to clean main at 1366x768 and 1920x1080.

## Target module layout (4B and 4C build on this)

Everything stays under `crate::app`. Paths of existing items do not change (`pub(crate) use` re-exports at the old places), so area code (`app/<area>/...`) keeps compiling.

| File | Holds |
| --- | --- |
| `app.rs` | doc comment, `mod modules;`-style declarations only for the shell files below, `use` lines, `pub(crate) use` re-exports. Target: under 150 lines. New feature files are declared in `app/modules.rs`, never in `app.rs`. |
| `app/modules.rs` | the `mod x;` list of every area/feature file and test file (the conflict magnet). Included from `app.rs` so child modules still see `app` as their parent. |
| `app/state.rs` | `NovoApp` (fields `pub(super)`), `Level`, `Message`, `MessageAction`, `OutlineMode`, `Leaving`, `UpdateCheck`, shell consts. |
| `app/construct.rs` | `NovoApp::new`, `with_settings`, `open_on_start`, accessors. |
| `app/messages.rs` | `message`, `log_only`, `raise`, `raise_with`, `toasts`, helpers `describe_error`, `ago`. |
| `app/lifecycle.rs` | leave/save/open/recover/close: `leave_then`, `do_leave`, `open_path_as`, `save_*`, `document_replaced`, recovery dialog. |
| `app/dispatch.rs` | `run`, `is_enabled`, `undo_redo`, `execute`. |
| `app/frame.rs` | `eframe::App for NovoApp`, `show`, `tick`, `after_canvas`, title, layout of the frame. |
| `app/chrome.rs` | `top_bar`, `breadcrumb`, outline glue and flyout, `hud`, about dialog, update check. |
| `app/shell_tests.rs`, `app/fit_tests.rs` | the `mod tests` and `mod fit_tests` blocks of `app.rs`. |
| `app/workbench/` | 4A-2: `Workbench` split into per-area window groups (`windows_*.rs`) behind the same `wb.<field>` paths first, then grouped sub-structs. |

## Steps (one PR open at a time, new branch each)

1. 4A-1: move the two test modules out of `app.rs`, and the `mod` list into `app/modules.rs`. Needs the freeze on `app.rs`.
2. 4A-2: `state.rs` (struct and enums).
3. 4A-3: split the `impl NovoApp` by concern into construct, messages, lifecycle, dispatch, frame, chrome (one or two PRs).
4. 4A-4: `Workbench` split.

## Freeze

Only 4A-1 needs a freeze on `app.rs` (mod-line edits). After it merges, new files go in `app/modules.rs`; later steps touch only code blocks that feature PRs rarely edit; each is rebased on main right before READY.
