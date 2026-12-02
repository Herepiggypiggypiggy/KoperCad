# Escape PR evidence, source at git 0cefcf326b0b5dd916f82d886536c160ea081a75

Head: 9 runs, 0 failed. 20920 opens Preferences (docked at 1366x768), F10 + Enter opens the File menu, Escape must close only the menu
(Preferences still on screen), the next Escape closes Preferences. Regression: 20913, 1101, 1142, 186710, 37 pass.
Clean main = 697cd60c39ac5c728b47bc43cfdaadf06892967d (the commit the head branched from, 0cefcf32^; its crates/ swapped into the work tree, scenarios kept; the report's git line shows the work-tree HEAD): 20920 FAILS at 1366x768
(the first Escape also closed Preferences, finding F-001). At 1920x1080 Preferences opens as a floating window and passes on main too, so
the guard is the 1366x768 run. Unit test escape_closes_the_open_menu_before_a_docked_preferences_pane covers the same.
