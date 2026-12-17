# KOP-409 handoff

Norm-derived statements: none (W37 not triggered). No lesson quotes a standard.

## Claims per lesson (tests in crates/novo-app/src/app/lesson/claims_kop409_tests.rs, registered in assets/lessons/claims.toml)
- cogs: shipped cog names and "5 example cogs added"/"0 ... 5 already there"; the lesson's four edits turn on-delay-relay into a cog that fits -K13 (pins 23-24, no %QX0.1 output) and it loads via Cog::from_texts.
- custom-parts: creator slug custom/dosing-pump, load letter E, empty figure listed as no loss data.
- macros: revisions rise on save, pack export; {name} filled on placement (block.rs source check).
- addons: manifest packs with `pack_dir`, installs through Store with the trust option.
- generator: spec builds, `check` is clean, drops to two "not connected" warnings when one wire is removed.

## Walks
qa/scenarios/4490-4494. 4493 is generated; 4490, 4491, 4492, 4494 are started from the generator and edited by hand (header says so) because the generator cannot type into forms or the Cogs window. Evidence: /mnt/project-files/handoff/lessons-kop409/qa/<n>/.
Terminal and file-dialog steps (cog files, kcaddon install, example build) cannot be walked by input; they are manual steps walked with Skip and backed by claims tests.

## Bugs the walks found (fixed in lessons)
- custom-parts: Kind label is "Load (consumes energy)"; Save and place leaves placing active, so the lesson now says to click the page and press Esc before selecting.
- macros: Save as macro name box is prefilled, so the lesson says to select all; button is "Add parameter", not "Add"; unverified "unanswered" claim removed.
- Walk generator: a step with no solve ops has the button "Skip step", not "Do it for me" (fixed in lesson_qa.rs).
