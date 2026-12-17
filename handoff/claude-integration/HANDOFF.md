# Handoff: Claude integration
Goal: Ask Claude builds came out broken and disoriented. Root causes: ANALYSIS.md (blind placement, no spatial feedback, primitive tools, no composition, unscored prompt/model).

Done (all merged): in-frame default placement and layout audit in run_checks (`crates/novo-ai/src/engineer/layout.rs`); `view_page` picture tool (`render.rs`); program-computed score (`score.rs`) shown in the eval report; 12 benchmark prompts (`eval/bench/`, run `ask_claude_eval --bench --real`); `build_circuit` (`build.rs`); prompt prefers build_circuit and view_page.
Repro harness: `crates/novo-ai/examples/drive.rs` (JSON-lines tool calls to a draft, PDF and PNG out); call files and pictures on the mount under handoff/claude-integration/repro/.

Open: no real-model run has ever been scored (needs the owner's key: `ask_claude_eval --bench --real`). Model table lists claude-fable-5-1 while 5.2 is current (prices not verified, left unchanged). Next lanes run in their own threads: editing existing pages, cabinet from schematic, multi-page machines with cross references. build_circuit v1 stacks columns top to bottom: a smarter layout (aligned pins, rungs between rails) is future work.
Do not edit crates/novo-app/src/app.rs while lane 4 holds it.
