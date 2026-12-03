# Handoff: Claude integration
Thread goal: Ask Claude builds come out broken/disoriented. Root causes in ANALYSIS.md (blind placement, no spatial feedback,
primitive tools, no composition, unscored prompt/model). Repro harness: crates/novo-ai/examples/drive.rs (JSON-lines tool calls
-> draft -> PDF); call files and pictures on the mount under handoff/claude-integration/repro/.
Next: view_page tool (image of draft page), benchmark scorer with 12 prompts, build_circuit. Model table lists claude-fable-5-1; 5.2 is current.
Do not edit crates/novo-app/src/app.rs until lane 4 (app shell split) has merged.
