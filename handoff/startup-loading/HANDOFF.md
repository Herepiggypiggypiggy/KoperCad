# Startup loading screen

Branch `claude/project-thread-ax6tdp`. Code: `crates/novo-app/src/splash/` (the screen is a child process,
`kopercad --splash`, told the progress over stdin) and `display::maximize_later` (the flicker).

Flicker cause: winit's `set_maximized` on a hidden Windows window calls `ShowWindow(SW_MAXIMIZE)` then
`SW_HIDE` (`winit` `window_state.rs`, `apply_diff`), and eframe asks for it several times at creation.
The owner's log shows a maximized window and about 9 s from start to first frame.

Open: nobody has seen either part on Windows. Check on the owner's PC: no flicker, the screen appears
quickly, no console or taskbar entry, the main window comes up maximized and in front.
