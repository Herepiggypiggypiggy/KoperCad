# Fix controller import and PLC export bugs: roadmap

Scope: the role-A findings of IMP J-L (handoff/feature-tests/IMP/J-L-A.md) on the controller import wizard,
PLC export, parts import report and maker guide.

Done (PR from `claude/project-thread-j5ftny`):
- Wizard buttons stay on screen at 1366x768 (modal_fill + fill_above); paste box takes the keyboard on open.
- `kopercad-cli export plc` replaces only its own earlier files (mark per format), keeps others, names the new one `... 2`.
- Studio 5000 leaves out channels of a card without a slot and says so.
- Dutch "Hijsen neer": a single combined word gives way to a direction word of its own.
- Maker guide "files found" only for makers whose inbox folder holds a file (`novo_parts::makers_with_files`).
- `scripts/qa.sh` installs wasm32-unknown-unknown per user via rustup, or says what to do.

Next: see HANDOFF.md (scenarios 639 and 1581 verdicts).
