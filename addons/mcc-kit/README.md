# The MCC and switchgear kit add-on (packaging, T3)

An optional add-on (`mcc-kit-<version>.kcaddon`, add-on API 3). It is **never** bundled with the
installer, the zip or latest-build: people install it from the catalogue
(`Herepiggypiggypiggy/kopercad-addons`, File > Add-ons > Available). Plan:
`handoff/kits/mcc-kit-plan.md` (what stays in core, what the kit holds, threads T1 to T17).

## Where content goes

Content threads (T4 and T7 configurators, T5 parts, T6 safety set and bay stop Cogs, T15 examples,
T16 lessons ...) only add files under `pack/data/`. They never edit `pack/manifest.toml`:
`scripts/build-mcc-kit-addon.sh` writes one `[[contribute]]` table per file it finds, by the
file-name rule of the host (`novo_addons::manifest::CONTENT_KINDS`):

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

## Licence and maker data

The kit is `MIT OR Apache-2.0` (manifest `license`, `pack/LICENSE`), the same as the repository.

Maker rows under `pack/data/parts/` carry their source on every row (`provenance.licence_note`) and per
value (`sources`). Values are facts read by hand from public maker data sheets, with the link; no
catalogue is copied and no maker text or image is included. Today there are two Siemens rows
(`mcc-siemens.parts.toml`, sources in `docs/parts/mcc-siemens-sources.md`):

- 3RW5225-1AC05 soft starter: values read from the public data sheet dated 11/18/2023,
  https://docs.rs-online.com/6233/A700000007242700.pdf, marked `maker_datasheet`.
- 3VA1116-4GF46-0AA0 circuit breaker: the data sheet could not be read (pages returned 403), so every value is
  marked `estimated` until it is read; the public product page is only linked.

## What is not moved yet

The production hall MCC example (`examples/production-hall-mcc`, command `file.example_hall`,
scenario 26242, golden and registry rows) stays in core until T1 (`generate.mcc_lineup`) lets the core
scale tests stop using it. The move is the next change on this kit (plan section 2).

## Build, check, publish

```
cargo build -p novo-cli
scripts/build-mcc-kit-addon.sh          # target/addons/mcc-kit-<version>.kcaddon (unsigned unless KOPERCAD_SIGN_* are set)
scripts/gates/mcc-kit.sh                # kit gate: reproducible pack, install into a throwaway store, never bundled
```

CI job `MCC kit add-on` runs the build and the gate on every pull request that touches `addons/`.
The package is data only (no engine), so it needs no wasm target.

Publishing (not before the first content exists): in `Herepiggypiggypiggy/kopercad-addons` run
Actions > publish with add-on `mcc-kit`; it needs the folder `addons/mcc-kit/README.md` and the line
`mcc-kit` in the catalogue README (a catalogue PR).
