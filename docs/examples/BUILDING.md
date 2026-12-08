# Building an example from a spec

A shipped example is a folder of small text files under `examples/<id>/`. The program and the command
line build the same project from it, so a change to a file changes the example everywhere. The design
and gates are in [`PIPELINE.md`](PIPELINE.md); the file list is in [`examples/README.md`](../../examples/README.md).

## Steps

1. `kopercad-cli example new <id>` writes the skeleton under `examples/<id>/`.
2. Fill `example.toml` (name, plant and cabinet tags, supply, potentials, pages, strips) and
   `devices.toml` (articles and device data). A part with no maker data says `generic = true` and why.
3. Put symbols, feeds and terminals on the pages in `drawing.toml`, and the wires in `wiring.toml`
   (`id:pin` to `id:pin`; `#0` is the first pin).
4. `cabinet.toml` holds the intent only. The enclosure size is derived from the parts.
5. `kopercad-cli example build examples/<id> --output <id>.kopercad` builds the project; open it in
   the program to look. A spec error names the file and the key.
6. `kopercad-cli example verify <id>` runs the gates; `scorecard` shows every example at once.
7. `kopercad-cli example update-golden <id>` records the lists the gates compare. The handover set is
   exported as for any project (File > Export).
8. Write `README.md` in the folder: what it shows, where the user finds it, honest limits.

## Lessons on an example

A lesson opens a shipped example with `project = "@example:<id>"` in its `lesson.toml` (today
`roller-door`; `@example` alone is still the motor starter). The replay gate
`every_shipped_lesson_replays_alone_on_a_fresh_app` plays every lesson on a fresh app, so a spec
change that breaks a step fails there. Lesson text quotes only what the example really contains.
Example: `assets/lessons/read-an-example/`, in the app under Learn.

## Where users find examples

Start centre, example gallery. The motor starter keeps its deliberate flaws for teaching and is not
spec-built.
