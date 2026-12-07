# Canvas legibility (readiness plan T6)

Scope: novo-canvas drawing and zoom (plan section 4.4 item 2, 5.5).

Done (PR 1, #2531):
- Cabinet tags always horizontal; outside the box with a leader when the text does not fit (`plan_tags` in cabinet.rs).
- Cabinet tag colour from the theme text colour (light theme contrast).

Next, in order:
1. Drawing-first first view (own PR). Tried in #2531 and taken out: `FIT_SHEET_ALWAYS` 2.0 to 1.3 and margin 64 to 40 lifts the example from 57 % to 83 % (126 % at 1920 with the Pages column), but
   - 16 QA scenarios click hard-coded pixels on the example/fixtures and need remapping (list in PROGRESS.md),
   - with the floating Live potentials card open the shift logic (`make_room_for_card`) leaves the drawing under the card and cut off at the top,
   - acceptance A-07 (first_view_tests, reopen_fit_tests) asks for the whole sheet and must be changed on purpose.
   Do the card interplay first, then the remap with an affine per size.
2. Line weights per element class distinct at every zoom.
3. Remember zoom per page.
4. Minimum text size exists (`declutter::MIN_TEXT_PX` 9): replace hidden text by a simplified mark.
5. Light theme parity: baselines in both themes; heat callouts overlapping in light.
6. Cabinet plate fit: plate is height-limited and small at 1366.
