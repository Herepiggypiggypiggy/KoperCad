<!-- What's new: newest first. Each entry is `## id · Title`, then a
"Where:" line naming where the user finds it, then one or two sentences.
The id is a date and a letter; the top entry is the newest one a person has
seen once they open the list. Add an entry when a feature PR merges. -->

## 2026-12-04-a · Macros and moved parts stay on the grid, and Snap to grid repairs old drawings
Where: Edit > Snap to grid (or Ctrl+K "snap to grid"), and every macro placement and move.
A placed macro now lands with every symbol, connection point and wire corner on the 4 mm grid, so auto-connect works and a wire between two of its devices runs straight. Moving, nudging, pasting and duplicating put parts on the grid by their position, not only by the distance moved, so a part that stood slightly off the grid no longer stays off it. For a drawing that already has parts off the grid, Edit > Snap to grid puts the selection (or the whole page when nothing is selected) on the grid in one undo step and joins pins that now face each other.

## 2026-10-29-c · Docked panels share their edge, and the Pages column can sit on the right
Where: the right or left edge when two panels are docked, and the arrow beside the pin in the header of the pinned Pages column and the Reports list.
Drag the line between two docked panels to give one more room (each keeps a minimum), double click it to make them equal again. Docking or floating a panel refits the drawing into what is left of the window. The arrow in the Pages column header moves the column, and the Reports list, to the other side of the window. A title bar tells you what a double click does: "Double click to maximise" or "Double click to restore". View > Reset panel layout puts everything back.

## 2026-10-29-b · Dock a panel at the left, right or bottom edge
Where: the title bar of the Inspector (schematic and cabinet), the wire card, the 3D Heat panel, the wire runs list and the Review notes.
Two arrows in a panel's title bar dock it at the left or the right edge; drag the title bar to an edge and the edge lights up, let go and it docks. A docked panel takes a full strip beside the drawing, so nothing lies over it; drag the strip's edge to widen it, double click the edge for its usual width. In the docked title bar the arrows move it to another edge and the corner button floats it again. Two panels in one edge share it. View > Reset panel layout floats everything again.

## 2026-10-29-a · Double click maximises a window, double click on an edge resets it
Where: the title bar of any window or dialog, and the edge of the Pages column, the report list, the drawer and the detail columns.
Double click a window's title bar and it fills the canvas (a dialog fills the window); double click again and it goes back to where it was. A window no longer folds up on a double click, use its arrow. Double click the edge you drag a column or drawer by and it gets its usual size back. View > Reset panel layout still puts everything back.

## 2026-10-28-a · Every window moves and resizes
Where: Pages (the navigator), the tool dock, every dialog, and View > Reset panel layout.
The navigator is a window you drag by its title and resize from its edges, or a column you widen by its edge when it is pinned. The tool dock and the 3D tool cards are dragged by their background. Questions and forms (About, Preferences, Project rules, the imports) open centered, can be moved and resized, and open where you left them. View > Reset panel layout puts everything back.

## 2026-10-22-a · The single-line diagram: supply data, lamps, overload relays
Where: Reports > Single-line diagram.
The diagram has an "Enter supply data" button that opens the Electrical inputs, and the example project now states an illustrative 400 V, 6 kA supply (replace it with yours) so it shows figures. Lamps and sounders on a mains feeder are drawn; a load on one line conductor is taken at the phase voltage (231 V from 400 V). An overload relay in a feeder is drawn as a box on the wire. Lamps on 24 V circuits stay off and are named in a note.

## 2026-10-21-f · Wires between two cabinets are drawn to each entry
Where: 3D workspace, click a wire that ends in another cabinet.
When both cabinets have an entry point, each cabinet draws its own part of the wire to its entry, and the Run card names the other cabinet. The run between the two entries is not drawn, and no length is invented for it. Each leg counts toward the duct fill of its own cabinet.

## 2026-10-21-e · Which wall the cabinet entry is in
Where: Cabinet workspace, Routes panel, "Gland in the" (and the 3D view).
State the wall the gland is in; the 3D view draws the way out from the entry through that edge of the plate. Not stated, the nearest edge is drawn dashed as a guess.

## 2026-10-21-d · Bend radius and heat checks on the Run card
Where: 3D workspace, click a wire; Settings rules "Bend radius", "Gap to hot devices", "Hot from".
The card says whether the wire or cable can take the duct corners of its path (a red cross marks a tight one) and which devices losing heat it passes close to. Both are models, and the card says what they do not know.

## 2026-10-21-c · Pick a duct to list its runs
Where: 3D workspace, click a duct.
The Wire runs panel shows how full the duct is and every run in it; click a run for its Run card, or "Select its runs" to read them together.

## 2026-10-21-a · Cable runs in 3D
Where: 3D workspace, click a wire (or Ctrl+K, "wire runs", then a row).
The Run card shows the path lit up along its ducts, how the length was found, how full each duct is and where the cabinet entry is; "Select all cores of the cable" lights a whole cable.

## 2026-10-16-d · Calculations view
Where: Ctrl+K, "Calculations".
Electrical inputs and calculation inputs for the project, with the results beside them.

## 2026-10-16-c · Cable editing
Where: the cable list on a cable page, or Ctrl+K, "cable".
Rename, delete and retype cables, edit cores and wire numbers, and accept proposals.

## 2026-10-16-b · Heat follows moved parts
Where: Cabinet workspace, the Heat panel.
Moving a part marks the heat and airflow result out of date and solves it again.

## 2026-10-16-a · Right-click menus
Where: right-click in the schematic, the Cabinet or the 3D view.
Each view offers the commands that fit what you clicked, with their keys.
