# Example specs

Each folder is one shipped example, written as data and built into a project by
`kopercad-cli example build examples/<id> --output <id>.kopercad` (the app builds the embedded copy of the
same files). Design: `docs/examples/PIPELINE.md`.

New example: `kopercad-cli example new <id>` writes the skeleton. Files:

| File | Holds |
| --- | --- |
| `example.toml` | schema version, name, plant and cabinet tags, supply, potentials, pages, terminal strips |
| `devices.toml` | generic articles (`generic = true` with a reason), device descriptions and properties, cable parts |
| `drawing.toml` | symbols, feeds, terminals and junctions by page and millimetre position; control rungs; recipe blocks |
| `wiring.toml` | wires as `id:pin` to `id:pin` (`#0` is the first pin; a junction takes no pin) and cables |
| `cabinet.toml` | the intent (free plate, duct share, ambient); the enclosure size is derived from the parts |

Unknown keys, a schema this build does not read, unknown references and cables whose core count differs
from their wires are errors that name the file. Roller door is the first example built this way.

## Defect projects (design review course)

`examples/<id>/defects.toml` plants defects into the clean example for the Koper design-review
course (`docs/learning/CURRICULUM.md` KOP-401). Today: `motor-starter` and `pump-station`, six each.

```
kopercad-cli example defects pump-station                          # how many defects of each kind
kopercad-cli example defects pump-station -o flawed.kopercad       # build the flawed project
kopercad-cli example defects pump-station --grade findings.toml    # found, missed, false (--reveal names the misses)
```

A findings file is `[[finding]]` blocks with `subject` (`=PMP+CAB-U1`, or short `-U1`), an optional `kind`
(calculation, safety, naming, layout, heat, emc, documentation; a wrong kind makes the finding false) and
`text`. Score is the percent found less 10 per false finding. A defect is a list of edits (`core_mm2`,
`remove_wire`, `set_tag`, `set_description`, `set_property`, `unplace`) applied to a fresh build through
the document's commands; the clean example and its golden files are never changed.
