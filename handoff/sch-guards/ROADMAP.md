# Schematic wire and placement guards: roadmap

Scope: findings from SCH Test B (A-C, D-F, G-O, P-R, S-U, V-X).

Merged: #2121 (duplicate and self-shorting wires refused and flagged as Check kind RedundantWire; symbols kept on the sheet, off the title block, terminals not stacked; strip Up/Down keep focus; inspector tag reason under the field; Accept proposal off screen; Place macro search takes and keeps focus; zoom limits 0.2..80 px/mm), #2122 (SCH-092: a bridge over a terminal is refused, DESIGN.md wins; terminal-strips lesson rewired so 5 and 6 are neighbours), #2144 (the lesson connect step ticks on signal `terminals_bridged`, so a refused bridge leaves it open; canvas test for an old project with a jumper over a skipped terminal).

In review: #2147 (SCH-143: a running lesson forces Draw mode; Preferences now greys Auto connections and says so; SCH-143 itself did not reproduce in a clean project), #2149 (SCH-137: a junction dot can be dragged; scene dump lists junctions).

Done elsewhere: SCH-194 R on free text (fixed by #2016, checked in the app); SCH-169 paste keeps original tags belongs to the pages/paste/text thread.

Open: Ctrl+D placing off the sheet (same guard as placing; no scenario yet), SCH-085/SCH-098b terminal name limits, SCH-104b wire drag released over the status bar or dock.

Catalog corrections: SCH-092 expectation is "refuse" (DESIGN.md); the lesson was changed, not the rule. SCH-143 only reproduces while a lesson runs.
