# LEA-108 (PR 2956) closed as superseded, 2026-12-20

Main already has the same four faults (fault-wont-hold, fault-wont-stop, fault-welded-contactor, fault-lost-phase, and tin-fault-*), and LEA-108 became TIN-218. Nothing was ported. Branch claude/project-thread-h9aii0 still holds my versions (head 032c9118) and qa/scenarios/28200-28203(b) walks, if the lesson writer wants to compare.

Things in my versions that may be better than main's, for the lesson writer to adopt or ignore:
- first-welded: three poles welded (plant -K1 pins 1, 3, 5), so the learner repairs the same device three times; the repair step has a hint "repeat until the card lists none". Check whether fault-welded-contactor / tin-fault-welded-pole do this.
- first-lost-phase: plants contact_stuck_open -K1 pin 5 (no conductor fault, W38.3), with a reading step "count the coloured terminals on -M1" before the predict step.
- Each lesson's verify step checks both a start and a stop where it matters (first-welded verify-start and verify-stop; motor lit U1 and not lit).
- Walk recipe that works at 1366 and 1920 (float via click_text "Float this panel" #3, dropdown by typing the device plus Enter) is in the 28200-28203 scenarios; the done state shows "All lessons", not the Done step title.
- Known gaps in any of these: W10 live card says the motor hums while a phase fault is hidden; the DEFECT INJECTED chip spoils fault lessons.
