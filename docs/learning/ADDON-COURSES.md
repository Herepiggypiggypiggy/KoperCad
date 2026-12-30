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

The card's colour, drawing and name are in the program (`novo_theme::metals::addon`,
`novo_theme::addon_art`, `addon_name_<id>` in `assets/lessons/ui.toml`). A new kit is added
there and in `KITS` (`crates/novo-app/src/app/learn/suite/addons.rs`).

## Pilot: Process and pumping

PR 4823 brings a path of ten pumping lessons, "Pumps and air". The pilot course is that path,
with one new lesson in second place:

1. `pumping-float-control` (exists): fill and empty the pit, see the floats and the alternation.
2. `pumping-configure-station` (new): from `@blank`, run "Configure pump station" (a level
   station, 2 pumps with one standby), read the sizing report, find the power page, the control
   page and the cabinet, run Check.
3. `pump-jammed-takeover` (exists), then the rest of the path in its own order.
