# Handoffs

This folder is a copy of the project mount's `handoff/` (refreshed 2026-12-02; before that the snapshot was 2026-10-14), committed so cloud sessions without `/mnt/project-files` can continue. Thread folders use short names here (`ws1` = WS-01 app shell, `ws3` = WS-03 canvas, ...); paths inside the files such as `handoff/ws-03-canvas/next-pr/*.patch` refer to the files in the matching short-name folder.

Every thread keeps its own folder here, `handoff/<thread-slug>/`, with three files. If a session dies or hits its usage limit, a fresh cloud session must be able to continue from these files alone.

- `ROADMAP.md`: the thread's scope, done items, next items in order, and open questions. Update it whenever the plan changes.
- `HANDOFF.md`: the current state, rewritten as a whole each time. Cover the branch, open PR and head SHA, review state, what is half-done and where, how to resume (commands), who to talk to (session ids from coordination/threads.md), traps and decisions already made. Keep it under 80 lines.
- `PROGRESS.md`: an append-only log with one line per meaningful step, starting `YYYY-MM-DD HH:MM UTC`. Append after every push, review verdict, merge, decision or blocker.

Rule: update PROGRESS.md and HANDOFF.md before ending every turn in which something changed.

The main handoff for the whole project is `handoff/MAIN-HANDOFF.md`.

## Layout and archive

- `handoff/<thread>/`: threads that are live or were active in the last 14 days, plus a few folders that code or docs link to by path (for example `scale-2`, `heat-research`, `emc`).
- `handoff/archive/<thread>/`: threads that ended. A folder moves there when nothing in it, here or on the project mount, is dated in the last 14 days and no file outside `handoff/` links to it. The move keeps the history; nothing is deleted. A thread that resumes moves its folder back with `git mv`.
- Folders with no dated entry at all stay in place, because their state cannot be told from the files.
- A thread that did not keep one of the three files gets a stub saying so; replace the stub when the thread starts writing again.
- `MAIN-HANDOFF.md` and `RESUME-2320.md` are the project-wide notes from October and are history; the current project state is kept by the coordinator on the project mount.
- The project mount's own `handoff/` folder is a separate copy and is not changed from this repository.

Archive rule for the next tidy: list folders by the latest `YYYY-MM-DD` inside them, archive those older than 14 days that are not linked from outside `handoff/` (`grep -rn "handoff/<name>"`), in one pull request.
