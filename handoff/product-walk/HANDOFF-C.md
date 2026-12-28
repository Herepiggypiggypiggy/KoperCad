# Product walk C: every button and install (handoff)

State 2026-12-25 13:45Z. Full files (findings, step list, command table, pictures) are on the project mount under `handoff/product-walk/`: FINDINGS-C.md, SURFACES.md, COMMANDS.md.

## Roadmap
1. Commands from the command field, nothing selected (done, 417 of 418; `file.quit` not run).
2. Fix findings (PR 4097).
3. Menus, rails, right-click menus, dialogs, settings, import/export with good, wrong and cancelled input, add-on window (not started as a walk of their own).
4. Commands with a selection, and 1920x1080 (not started).
5. Installs on DESKTOP-CGVT84E (parked).

## Progress
- PR 4097 (branch `claude/project-thread-8srkgd`) fixes PW-C-001, 004, 005, 007 to 012, 014 to 017.
- Open: PW-C-002, 003, 006, 013, 018, 019.
- PC: portable zip of main d62b35bc4 works; seven add-on packages install, off, on and remove by the command line. Not walked: installer, file associations, update, repair, uninstall, first start.
- PC walk waits on the owner: Allow on the screen card, and yes to two downloads (experimental setup exe and Inno Setup 6, per user).

## How to walk in the cloud
`kopercad --control` under Xvfb with openbox and lavapipe; drive it over the control port. Build with `CARGO_PROFILE_DEV_DEBUG=0` or the disk fills.
