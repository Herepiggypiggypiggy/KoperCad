# Progress
- 2026-12-03: analysis published; PR 1 (novo-ai only): in-frame default placement, engineer/layout.rs audit in run_checks and change set card,
  drawing_area_mm in outline, box and pin positions in place_symbol answer, prompt rule.
- 2026-12-03: #2359 merged (in-frame placement, layout audit). #2365 merged (view_page picture tool, program-computed 0-100 build score, 12-prompt benchmark in crates/novo-ai/eval/bench, room above placed circuits). #2371 merged (build_circuit: columns of devices plus pin-to-pin connections in, grid placement and routed wires out, all or nothing). Docs test steps updated.
- Lanes started by the coordinator: claude-edit-pages, claude-cabinet, claude-machines (handoffs under handoff/).
- 2026-12-04: PR 3: system prompt section NAMES, PAGES AND OPEN PINS (exact tags and page counts, no moves of untouched parts, resolve open pins); eval device-exists check accepts a located tag (+FLD-M1 for -M1) because the prompt tells Claude to put field devices in location FLD.
