# Lesson lane P1: authoring in the CLI

Goal: an author works on a lesson without opening the app until the last look.
- [x] `kopercad-cli lesson lint [--warnings]` with the app's registry read from `assets/lessons/registry.json`
- [x] `kopercad-cli lesson steps <id>`
- [x] `kopercad-cli lesson preview <id>` (`kopercad --lesson <id>`, `KOPERCAD_LESSONS=<dir>`)
- [x] `kopercad --dump-lesson-registry <file>`
- [ ] Later: `lesson lint --fix` hints, watch mode that re-runs lint on save (not asked for)
