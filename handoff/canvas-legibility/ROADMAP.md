# Canvas legibility (readiness plan T6)

Scope: novo-canvas drawing and zoom (plan section 4.4 item 2, 5.5).

Done (PR 1):
- Cabinet tags always horizontal; outside the box with a leader when the text does not fit (`plan_tags` in cabinet.rs).
- Schematic first view: fit to the drawing more often (`FIT_SHEET_ALWAYS` 2.0 to 1.3, margin 64 to 40); example opens at 83 % (was 57 %).
- Cabinet tag colour from the theme text colour (light theme contrast).

Next, in order:
1. Line weights per element class (wires, symbols, frames, annotation) distinct at every zoom.
2. Remember zoom per page.
3. Minimum text size already exists (`declutter::MIN_TEXT_PX` 9): replace hidden text by a simplified mark.
4. Light theme parity: baselines in both themes; heat callouts overlapping in light.
5. Cabinet plate fit: plate is height-limited and small at 1366.

Open question: acceptance A-07 asked for the whole sheet incl. title block on first view; T6 changed it (title block may be off screen; zoom to sheet command exists).
