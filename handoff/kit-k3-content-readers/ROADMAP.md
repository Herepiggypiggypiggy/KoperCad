# K3: lesson-pack and safety-function-set readers (crane kit plan, wave 0)

Scope: the program reads two of the eight add-on API 3 content kinds. Plan: `handoff/kits/crane-plan.md` (project mount) and `docs/design/crane-kit.md`.

Done (PR on branch claude/project-thread-hnxxpo):
- `novo_addons::AddonSet::content(kind)`: text files of a running add-on's contributions, hash checked again, folder kinds (example, lesson-pack) give the folder.
- `novo_learn::pack::merge`: lesson packs add lessons, tracks, paths, glossary words to the Learn files; never replace.
- `novo_checks::safety_set`: parser of `*.safety-set.toml`; Check > Safety functions > From add-on set adds a function.
- Fixture add-on `qa/fixtures/addons/src/kit-content`, scenario 27660, design text in `docs/design/addons.md`.

Next (other threads, not K3): K9 moves the crane lessons into a kit lesson pack (needs `lesson-pack.toml`, `tracks.toml` with track `machines`-like id of its own); K13 writes the crane safety set file. Readers for `example`, `cogs-library` are K1; `template`, `wizard`, `parts` are K2.

Open questions: lessons of a pack are not part of `assets/lessons/baseline.txt` or the lesson registry; the kit's own gate must lint them (the `kopercad-cli lesson` commands read a folder). Programmes (`programmes.toml`) cannot be extended by a pack yet.
