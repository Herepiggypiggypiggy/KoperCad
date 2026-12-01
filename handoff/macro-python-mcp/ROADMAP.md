# Macro library, Python and MCP fixes: roadmap

Scope: findings from handoff/feature-tests/MAC (role A and B).

Done (PRs open, branches `claude/project-thread-y0u5v1-<theme>`):
- #2116 macro names (no hidden files), pack member checks, error rows in the Macros window, cached list.
- #2117 Python layer validation (KoperError), rotation -90.
- #2118 test-user MCP tools/list and missing arguments, QA size cap, sign-addon.sh.
- #2119 CSV: plain tags clean, formula-like text guarded, `--excel-text` option.

Next:
- Place window error row for unreadable macros, after #2102 merges (macro_actions.rs).
- Evidence for #2116 (scenario 21160) is made by the evidence thread.
