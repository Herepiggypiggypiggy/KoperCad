# status-undo-fix roadmap
Scope: three scenarios red on main after PR 2632 (87b, 21040, 135b3d) and why.
- 87b: DONE in code. A repeated toast is moved to the end of the message list (messages.rs raise_with).
- 135b-3d: DONE in the scenario. The Heat panel keeps Setup open at start, so the Result section with the Cooler layout button sits below the panel; the scenario folds Setup first.
- 21040: NOT fixed. Drive run is fine; the scenario is intermittently red (see HANDOFF).
Next: someone who owns the Live card should look at why the Hold to press press is sometimes lost at 1366x768.
