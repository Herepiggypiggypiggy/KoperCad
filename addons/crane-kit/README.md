# The crane kit add-on (packaging, K6)

An optional add-on (`crane-kit-<version>.kcaddon`, add-on API 3). It is **never** bundled with the
installer, the zip or latest-build: people install it from the catalogue
(`Herepiggypiggypiggy/kopercad-addons`, File > Add-ons > Available). Plan: `docs/design/crane-kit.md`.

## Where content goes

Content threads (K7 parts, K8 cogs, K9 examples, K11 wizard, K13 safety set, K15 lessons ...) only add
files under `pack/data/`. They never edit `pack/manifest.toml`: `scripts/build-crane-kit-addon.sh`
writes one `[[contribute]]` table per file it finds, by the file-name rule of the host
(`novo_addons::manifest::CONTENT_KINDS`):

| Folder | File the build looks for | Kind |
| --- | --- | --- |
| `pack/data/examples/<id>/` | `example.toml` | example |
| `pack/data/templates/` | `*.template.toml` | template |
| `pack/data/lessons/<id>/` | `lesson-pack.toml` | lesson-pack |
| `pack/data/cogs/` | `*.cog.toml` | cogs-library |
| `pack/data/parts/` | `*.parts.toml` | parts |
| `pack/data/wizards/` | `*.wizard.toml` | wizard |
| `pack/data/safety/` | `*.safety-set.toml` | safety-function-set |
| `pack/data/simulations/` | `*.simulation.toml` | simulation |

Other files in those folders (golden outputs, walkthroughs, images) travel with the package and are
hashed under `[files]`. `LICENSE` is `MIT OR Apache-2.0`.

## Build, check, publish

```
cargo build -p novo-cli
scripts/build-crane-kit-addon.sh        # target/addons/crane-kit-<version>.kcaddon (unsigned unless KOPERCAD_SIGN_* are set)
scripts/gates/crane-kit.sh              # kit gate: reproducible pack, install into a throwaway store, never bundled
```

CI job `crane kit add-on` runs the build and the gate on every pull request that touches `addons/`.
The package is data only (no engine), so it needs no wasm target.

Publishing (not before K1 to K5 content exists, and signing is still open): in
`Herepiggypiggypiggy/kopercad-addons` run Actions > publish with add-on `crane-kit`. That builds
the package with this script, attaches it to the release `crane-kit-<version>`, and adds the row to
`index.json`. It needs the folder `addons/crane-kit/README.md` and the line `crane-kit` in the
catalogue README (a catalogue PR). Without Actions the same result is the raw route:
`python3 scripts/update_index.py PKG --raw` plus the package committed under `packages/`.
