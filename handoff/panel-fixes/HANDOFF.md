# Handoff: panel fixes
Branch claude/project-thread-58qo3n, PR from main. Scenarios qa/scenarios/2492 (Preferences beside Inspector), 2493 (cabinet Esc), 2494 (Project rules Esc).
Resume: scripts/qa.sh --only 249 (needs xvfb openbox mesa-vulkan-drivers). Key code: panel.rs (modal_impl docked branch, fill_above, ModalOut::should_close), panel_dock.rs (MIN_CANVAS), workbench.rs (command_field focus release, yield_escape).
Open: drawer resize/docking at 1920 untested; duplicate letters only flagged, not refused.
