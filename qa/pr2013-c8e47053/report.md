# QA PR 2013 at c8e4705398

Pictures: `/mnt/project-files/qa/pr2013-c8e47053/shots` (scenario 20130) and `shots-17102`.

- 20130-library-gaps-palette at 1366x768 and 1920x1080: pass, 0 findings. Place palette: Distribution folder (ATS, busbars, bonding bar, PDU), search `load` (Loads folder symbols), `ups` (UPS first), `solar` (solar panel), `solid`; check_layout clean. Tile names wrap to three lines, no overlap with art or shortcut.
- 17102 circuit chapters in the place palette (existing palette scenario, search and tile layout): pass at both sizes.
- novo-workflow: all 113 lib tests (search tests included) pass with SCATTER_FROM 3; new test `library_gap_words_find_their_symbols_and_nothing_else`.
- Not run: the full scenario set. A three-letter search still lists words that hold the letters in order inside one word ("ups" shows "Controller outputs" and Varistor after the UPS symbols); it no longer matches across words.
- Text conflicts: the stress matrix gained 46 symbols; the new symbols' conflicts are the usual tag/art neighbour overlaps of wide block symbols (baseline moved, not an app bug).
