# Lead 108 (fault finding basics): roadmap

Goal: course LEA-108 of the Lead programme (docs/learning/CURRICULUM.md), path `lea-108`, on the shipped motor starter (`@example`).

- [x] first-fault (written by the Lead lesson writer, PR 2688): conductor open at -K1:A1, start does nothing
- [x] first-wont-hold: self-hold contact -K1:13 stuck open, motor runs only while start is held
- [x] first-wont-stop: stop contact -S0:11 welded closed
- [x] first-welded: the three main poles of -K1 welded (coil drops, motor stays live)
- [x] first-lost-phase: phase lost at -F1:4
- [ ] QA walks 28200-28203 at 1366x768 and 1920x1080 with screenshots read
- [ ] Merge after PR 2688 (stacked on it)
- [ ] Later: a "why is it lit or dead" lesson (Why? button) and a double-fault lesson (needs the walk of the five above first)
