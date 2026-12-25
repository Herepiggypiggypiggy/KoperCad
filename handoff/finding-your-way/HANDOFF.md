# Finding your way: handoff (2026-12-25, bundles)

The 44 open single drafts were joined into five bundles and closed (their bodies link to the bundle).
3601 and 3639 had already merged.

## Merge order

| Stack | Order | PR | Head | Joins | State at 11:10Z |
| --- | --- | --- | --- | --- | --- |
| Touch | 1 | 4058 | 8f2ae9ad | touch2-12 | in review (Main A), queue run asked |
| Touch | 2 | 4079 | 76c018ba | touch13-16 | draft until 4058 merges |
| Readability and speed | 1 | 4071 | 53d5154a | view2-11 | in review (Main B), queue run asked |
| Readability and speed | 2 | 4082 | 1a294431 | view12-21 | draft until 4071 merges |
| Readability and speed | 3 | 4092 | 633f29a6 | view22-30 | draft until 4082 merges |

The two stacks are independent. When the lower PR merges (squash), merge main into the next branch,
retarget it to main and mark it ready. Branches: claude/project-thread-cdd4fv-bundle1, 5 (touch) and
2, 3, 4 (readability). Evidence: qa/pr<N>-<sha8>/ in the project folder.

## Tested

Each bundle: clippy with warnings as errors, the touched crates, the whole novo-app lib tests and new scenarios
21671-21675 at both sizes. Nothing tried on touch hardware.

## Trap

Two worktrees sharing one CARGO_TARGET_DIR give stale results; use one target folder per worktree.
Switching branches can leave stale embedded lessons: touch crates/novo-app/build.rs.
