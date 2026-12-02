Start screen tile keys follow the user's keymap. Code head 80744acf45e891200b08bd31acaebfc4453fcb08.
Clean main baseline: origin/main cb9b65b8e8d91ab3553910e0560e187c7812031c (crates swapped into the work tree, so main/report.md prints the head's work-tree sha).

- Guard: unit test userkeymap::tests::the_start_screen_tiles_show_the_remapped_key. With file.new = Ctrl+Shift+N in keymap.txt the New project tile key must read Ctrl+Shift+N; it fails with the old logic (the tile read the built-in Ctrl+N) and passes now.
- Scenario 21301 (profile qa/fixtures/keymap-new-profile): the key chip is painted, not a widget, so no text step can read it; the scenario passes on both and is the picture. 1366x768 main: New project shows Ctrl+N; head: Ctrl+Shift+N (see shots).
Pictures: project mount qa/pr-shell-startkeys-80744acf/ (shots-head, main/shots).
