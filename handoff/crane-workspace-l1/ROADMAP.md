# Crane workspace (lane L1 of the crane configurator port)

Plan: `/mnt/project-files/handoff/crane-configurator-port/PLAN.md` (lanes, gap table). Scope of this thread: the shell.

Done
- The "Crane project" wizard (generator `generate.crane_std`) opens as a workspace: answer rail, page set, explain pane, problems strip.

Next, in order
1. Rail: drawn icons per group and a per-group colour; keyboard flow (arrows between groups, Tab inside).
2. Saved answers as a crane profile (house standard plus defaults) from the workspace; "Update the project already made".
3. Centre: the live drawing of the selected page (lane L5 owns the renderer; the slot is the page tree today).
4. Brand-to-controller filtering and the "not yet connected" note (gap table B6).
5. Detach the preview to a second window.
6. Make the layout a wizard field (`layout = "workspace"`) instead of keying on the generator id.

Open questions
- Whether Create may go ahead with points to check: today it needs a tick on the strip ("I have looked at the N points to check").
