# Lane 4D handoff

Branch claude/project-thread-0kufd5 (one PR per function; restart the branch from main for each).
State: plan_pxf merged (#2245); single_line merged (#2263); kit_plan PR open (workpack::build merged #2271) (see PROGRESS.md). At most 2 open PRs per lane (coordinator rule 2026-12-02). Gates for a pure-engine function: fmt, clippy -D warnings, test counts before/after identical (record `cargo test -p <crate>` result lines before editing), no `pub` line in the diff.
Method: copy the original file aside, write a small script that splices original line ranges into new functions (bodies verbatim), run cargo fmt, fix compile errors. Group parameters in tuples to stay at 7 or fewer (clippy too_many_arguments).
view3d_show: the worked generator is on the mount (handoff/restructure-lane4d/gen_view3d_show.py); it was built against main 81cef43 and needs its line numbers redone after #2239 merges. Result was clippy clean for novo-app. G4 (QA scenarios pixel compare) still to run: Xvfb is installed, software Vulkan and openbox were not checked.

## Lesson (2026-12-03, #2311)
A generator that renames identifiers with a regex must never touch string literals or comments. #2311 turned the skip reason "supply voltage" into "pass.supply voltage". Before every push, compare the multiset of string literals and `//` comments of the original file and the new file (script in the thread scratchpad: regex `"(?:[^"\\]|\\.)*"` and `//[^\n]*`); both differences must be empty apart from doc-comment conversions.
