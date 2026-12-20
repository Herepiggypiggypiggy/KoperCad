# status-undo-fix handoff (2026-12-09)
Branch claude/project-thread-w11o3o in herepiggypiggypiggy/kopercad, one commit on top of main f8676f6. Evidence on the mount: qa/pr<N>-<sha8>/ (see PROGRESS).

## 87b (app bug, fixed)
raise_with found an older unexpired identical toast and renewed it in place, so after Undo the status still showed "Undone". It now removes the older twin and pushes it as the newest (count+1). Unit test: shell_tests::a_repeated_message_becomes_the_newest_one. User sees it: Cabinet > Rails and ducts > Centre rails on devices, Ctrl+Z, click again: status says Centred ... again.

## 135b-3d (scenario stale, not an app bug)
Since #2536/#2634 the Cooler layout button is in the Heat panel Result section; Setup is open at start and pushes Result out of view, click_text then clicked outside the panel. Scenario scrolls the panel down (a user can; the panel has a scroll area). Button works.

## 21040 (fixed in PR 2645; text below is the earlier investigation)
- "No run" in Hoist in 3D belongs to the separate Hoist run, not the drive run. The status line "last stop 1.07 m from 0.79 m/s" does appear (1791b at 1920 passes, 21040 passes in most runs).
- A stop is only recorded after the drive command goes off, so 21040 must wait 800 frames with S2 held (it waits 400 on main).
- Remaining flake (~1 run in 3 to 5 at 1366x768, with 800): the Live card opens at x=12 or beside the Navigator (x=289..301), and at times the press on Hold to press (S2) is lost (S2 stays released). One run showed the card at 301 in the widget tree and at 12 on the next screenshot: the card moves after it opens, so a press aimed at the old place misses. Looks like a placement jump of an unmoved Left panel when panel_flyout_left (reserve_left in chrome.rs outline_flyout) changes. Not proven.
- I tried a hold_text/release QA step (press by label) and a second Escape; neither made it stable, so both were reverted.
Cause: inspector() returned early without clearing window2::selection, so panel::clear_of_selection kept moving the Live card away from a deselected motor. Fixed in inspector.rs; 21040 waits 800.
