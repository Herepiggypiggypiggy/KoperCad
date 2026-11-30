# Fix reports, cut list and plate drawing output

Scope: bugs from the REP/CAB/WIR role-A feature tests (handoff/feature-tests).

Done in this PR: Routes rows add the stated wire outside the entry; cut list "Apply lengths" button and an empty-state sentence; "-0 mm" scrap; plate drawing short tags above devices and ducts drawn; drill plan cells wrap instead of "..", Wire list keeps Colour and Torque (scrolls sideways), stale "not drawn" toast cleared, "?" in Reports, Reports Export menu offers the rail's whole-project exports, Bench output pane docks tall (body was cut off), Routes chips say the next step, cable drawer shows the first detail line, "~" on estimated wire list lengths, EMC net classes keeps its "not a test result" caveat.

Not done / decided: wire sizes stay a user choice (no guessed sizes); wire numbers shared by a connection and its cable core are by design; "Detect pins" needs a part picked (opens Parts); rail cut shorter than devices + 10 mm ends is listed at its drawn length; wiring openings are already cut-outs in the plate drawing table (check in a later pass); 4 mm pilot row for 22 mm hole not added.
