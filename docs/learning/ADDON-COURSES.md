# Add-on courses

Every kit add-on brings one course: an ordered set of lessons that takes a learner through a
complete small job with that kit. The Learn home shows a card per kit under the four levels.
The lesson rules are those of [PIPELINE.md](PIPELINE.md).

## Format

The course lives in the kit's lesson pack (`addons/<kit>/pack/data/lessons/`), so it ships with
the add-on and needs no change to the program.

| File | What it says |
| --- | --- |
| `lesson-pack.toml` | the pack: `id`, `title`, `summary` |
| `tracks.toml` | the topic the lessons are listed under in All lessons |
| `paths.toml` | **the course**: the first `[[path]]` with lessons is what the card opens |
| `<lesson-id>/lesson.toml` | one lesson |

```toml
[[path]]
id = "process-pumping"          # the add-on id
title = "Pumps and air"
title_nl = "Pompen en lucht"
summary = "One sentence: the job the learner can do at the end."
summary_nl = "Dezelfde zin."
lessons = ["first-lesson", "second-lesson"]   # in course order
```

Rules:

- The course reads in order: each lesson's `needs` names what it builds on.
- Every lesson of the kit is in the course. No loose lessons.
- The first lesson needs nothing but the kit; the last one ends the job (a check or a handover).
- About six lessons is a guide, not a limit.
- A lesson starts from an example the kit carries (`@example:<id>`) or `@blank`.
- Dutch twins for every text.
- Each lesson is walked by hand by someone other than its writer.
- A kit with no `paths.toml` shows "Course in preparation" on its card.

The card's element, colour and name are in the program (`novo_theme::metals::addon`,
`addon_name_<id>` in `assets/lessons/ui.toml`). A new kit is added there and in `KITS`
(`crates/novo-app/src/app/learn/suite/addons.rs`).

## Pilot: Process and pumping

The job: **design a duplex pump station, prove it in the live view, and hand it over.**

| # | Lesson | Starts from | The learner does | State |
| --- | --- | --- | --- | --- |
| 1 | Float switches run a pump pit | `sump-pit-duplex` | fills and empties the pit, sees which float starts and stops a pump and why the pumps alternate | exists (`pumping-float-control`) |
| 2 | Configure your own pump station | `@blank` | runs "Configure pump station" (2 pumps, one standby), reads the sizing report and tells formula from estimate, finds the pages and the cabinet | new |
| 3 | Power path and protection of a pump | the station of lesson 2 or `sump-pit-duplex` | follows supply to motor, reads the breaker and contactor choice, trips the motor breaker live and sees the standby take over | new |
| 4 | Stop, reset and start | `sump-pit-duplex` | emergency stop, monitored reset, separate start; checks the kit's safety set against the design and lists what is still open | new |
| 5 | A booster set holds pressure | `booster-set` | works the pressure switches live, reads the vessel volume estimate, sees lead and assist alternate | new |
| 6 | Pumps on drives | `oil-transfer-vfd` | compares a drive feeder with direct-on-line, finds the start signal and the drive fault | new |
| 7 | Hand the station over | `sump-pit-duplex` | runs "Pump documents", checks the pump schedule and instrument list against the drawing, runs the design checks | new |
| 8 | The start order of an air handling unit | `ahu-water-coil` | | exists (`air-handling-start-order`) |
| 9 | A sand filter washes itself | `treatment-skid` | | exists (`filter-backwash-sequence`) |

Lessons 8 and 9 stay at the end as the air and water part of the same kit. Check each new step
against what the app really does; where the app cannot do a row (for example a standby takeover
that the live view does not show), say so in the lesson and report the gap instead of writing
around it.
