# Wiring and terminal fixes: roadmap

Scope: bugs from the feature tests (handoff/feature-tests/SCH and WIR, role A reports).

Done in the first PR: free wire open at both ends, a feed wired onto another feed's net, Accept all proposals,
non-neighbour bridges, terminal placed before the first, Reset PE override, PE on potential change, rename clash
text, name N/PE sets the kind, no-room message names the wire, F2 on a wire, Esc after a free wire, Colour check,
macro wire numbers, Declined names, feed menu Rename and Number automatically.

Next / open:
- Strip Up/Down keys that "stop after once" (SCH-088): not reproduced headless; needs a real-window look.
- Warning triangle on the first pin steals the finish click: fixed by open PR 2010 (tool_active guard).
- Status text "renumbered -X1:1..4" after a terminal is placed before the first (the renumber itself is done).
- Jumper across PE and feed-through terminals gets no warning (WIR-M-O issue 10).
- Tab breaks wire proposal acceptance (WIR-G-I issue 2).
