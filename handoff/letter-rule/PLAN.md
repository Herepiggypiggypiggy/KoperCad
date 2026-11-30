# Contactor and breaker letter rule (PRT-D-16)

Goal: the project can code contactors Q instead of K and circuit breakers always Q or always F, and a newly placed device gets that letter.

## Model (WS-02, no public API change)
Two project properties, stored in `ProjectInfo.properties` like `tag.rule`: `letter.contactor` = `q` and `letter.breaker` = `q` or `f`. A missing property means the default, so old projects mean what they always meant. No new field in novo-core.

## Editor (novo-editor)
`catalog::letter_rules(project)` reads the two properties into `novo_symbols::LetterRules`; `catalog::letter_for(symbol, project)` returns the letter under them. `edit::place` and the placement preview in `tool.rs` use it when they build a new tag. A typed tag always wins; devices already placed keep their tag.

## Where the user finds it
Project settings > Tag letters: "Contactors are coded K | Q" and "Circuit breakers are coded By purpose | Q | F". One "?" is the window's.

## Honest defaults
- Contactors K: what most panel builders use (relay-style coding). Q follows IEC 81346-2:2019, where a power contactor switches energy. Only contactor coils and main contacts change; relay coils and auxiliary contacts stay K.
- Breakers by purpose: a breaker that protects a circuit is F, one that switches a feeder (motor protection breaker) is Q. Always Q or always F are company choices, not a standard.

## Tests
Unit: rules from properties, default unchanged. Editor: placing a contactor coil under `letter.contactor = q` gives -Q1, relay coil stays -K1. App: the setting persists, one undo step. Scenario 186716 at both sizes.
