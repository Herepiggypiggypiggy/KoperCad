# The add-on catalogue

Add-ons are never bundled with the installer, the portable zip or the latest build. They live in a separate public repository, `Herepiggypiggypiggy/kopercad-addons`, and the Add-ons window (File > Add-ons..., Ctrl+K "Add-ons") lists them under **Available**.

## What the person sees

- **Available** at the foot of the add-on list, with a **Refresh** button. Nothing is fetched until Refresh is pressed; Install downloads one package.
- A row shows name and version; hover shows the description and, when it needs another add-on, "Also needs: ...".
- Install downloads the package, checks size and SHA-256 against the index, then shows the normal install prompt (publisher, permissions, fingerprint, "I trust this file" for an unsigned package). Signature and trust rules are unchanged.
- Offline, or with the catalogue gone: the window says so and Install from file... still works. `KOPERCAD_ADDON_INDEX` (an https address or a file path) replaces the index address, for tests and for a company mirror.
- Per user, no admin rights: the download is kept under `%LOCALAPPDATA%\KoperCAD\downloads`, the install under `%LOCALAPPDATA%\KoperCAD\addons`.

## Index (`index.json`, format 1)

Read by `novo_addons::catalogue`. One row per published version; the program offers the newest version it can run (`requires_app`, `api_version`). A bad row is left out and named, the rest stay usable.

```json
{ "format": 1, "updated": "2026-12-10",
  "addons": [ { "id": "controllers", "name": "Controllers", "version": "0.2.0",
                "publisher": "KoperVonk", "description": "Virtual operator controllers.",
                "requires_app": ">=0.1.0", "api_version": 2,
                "requires_addons": [],
                "size": 123456, "sha256": "<64 hex digits>",
                "url": "https://github.com/Herepiggypiggypiggy/kopercad-addons/releases/download/controllers-0.2.0/controllers-0.2.0.kcaddon" } ] }
```

Rules the program enforces: https only, and the download address must start with the catalogue repository's release page; size at most 64 MiB; the index at most 1 MiB; `format` newer than the program reads is refused with "update KoperCAD". The index is not signed in format 1: trust comes from each package's own signature (see [addons-signing.md](addons-signing.md)) plus the checksum, and an unsigned package still needs the explicit tick. A signed index can be added as format 2 once the KoperVonk key exists.

## Repository layout (`kopercad-addons`)

```
index.json            the list above (main branch; the program reads it raw)
addons/<id>/README.md one folder per add-on: what it does, link to its source
.github/workflows/    publish.yml: on a tag <id>-<version>, attach the .kcaddon to a release and
                      add its row (size, sha256, url) to index.json in a commit
```

Packages are built and signed from the main repository (`scripts/build-controllers-addon.sh`, `addons/<id>/`) and uploaded to a release of the catalogue repository. Add-ons that depend on others (the crane kit needs `controllers`) list them in `requires_addons`; Install says what is missing.
