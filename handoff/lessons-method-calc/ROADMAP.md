# Method and calculation lessons: roadmap

Scope (owner chose "deeper first, then merge" on the overlap audit, 2026-12-17): the deeper lessons of
OVERLAP-AUDIT section 4: fault-finding by method, the Lead/Tin calculation path, design-choice lessons with a
defended answer, documentation for a stranger.

Done in PR (this branch):
- `fault-half-split`: read the middle point, throw away half of the path (stop button contact planted, two readings).
- `calc-load-from-power`: motor power to load current by hand, enter it, read Overload, choose the breaker (defended: 10, 16 or 20 A).
- `calc-long-run`: 200 m run, predict the drop (8 x 0.7 %), tempting fix (bigger breaker) changes nothing, fix with the section the window names (2.5 mm2).

Next, in order:
1. Cable-size lesson on a different load (grouping/method) once the Wire panel anchors exist for real typing.
2. Design choice: DOL or star-delta by the motor-start dip (engine: motor-start-dip, see memory `motor-start-dip.md`); learner defends the pick with the dip percentage.
3. Design choice: fuse or breaker (needs the selectivity map lesson text, Protection > Map).
4. Documentation for a stranger at intermediate level: needs a base with planted blank descriptions (the defect projects are not loadable as a lesson base) or a `description` solve op. KOP-408 `documentation-that-survives-the-author` already teaches the advanced version.
5. A second fault-method lesson on a fault in the main circuit (needs a held start button: waits on PR 2965 hold support).
Open questions: where the three lessons sit in the Lead path (writer thread `...AWDDr8VLjPdxVx9VNvijP5`): proposed slots are step 5 (fault-half-split after first-fault) and step 6 (calculation after first-overload, replacing circuit-protects-cable as the calculation).
