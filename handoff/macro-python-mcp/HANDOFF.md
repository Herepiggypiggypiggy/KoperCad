# Handoff: macro, Python, MCP fixes

PRs: #2116 (even, macros, head 374327dc, not READY: needs qa/pr2116-*), #2117 (odd, Python), #2118 (even, MCP/QA/signing, also holds this handoff), #2119 (odd, CSV).
Do not push to #2116 until its evidence thread has reported.

Resume: `git checkout claude/project-thread-y0u5v1-<macros|python|mcp|csv>`; test with
`CARGO_TARGET_DIR=/tmp/ct CARGO_PROFILE_DEV_DEBUG=0 cargo test -p <crate>`.

Traps:
- Cloud disk is small: use one target dir under /tmp, debug info off.
- This box has no openbox or Vulkan driver, so QA scenarios cannot run here; use a box with a display.
- Script calls in novo-py now refuse repeated tags; tests that need a duplicate use `execute_json` with the raw command.
- CSV choice (reasoned in #2119): plain `-K1` stays clean; `=A1+CAB-K1`, `+`, `@`, `-24 V`, `-SUM(1)` get an apostrophe; `--excel-text` writes `="..."`.
- Scenario number 21160 and the QA step `macro_library FOLDER` are in #2116; #2118 touches the same files (qa.rs, testuser.rs) in other places.
