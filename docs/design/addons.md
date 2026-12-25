# Add-ons: the add-on manager, the package format and how to write one

Lane C0b. Plan: `plans/controller-live-view.md` section 5b (project files). Where add-ons appear in the program and how they look: [visual-redesign-addons.md](visual-redesign-addons.md). Crate: `novo-addons` (pure; no UI, no network, no admin rights).

## What it is, in one paragraph

Some features are not part of the base program. They are **add-ons**: a file ending in `.kcaddon` that the person installs, turns on and off, updates, rolls back and removes in **File > Add-ons...** (also Ctrl+K, "Add-ons"). Everything is per user, under `%LOCALAPPDATA%\KoperCAD\addons`, works offline and needs no administrator rights. The base program knows nothing about any particular add-on: an add-on adds rows to tables the program already owns (commands, panels, icons, data files for kinds the program reads) and never adds a surface of its own.

## Where the user finds it

| Where | What |
| --- | --- |
| File > Add-ons... | The Manage add-ons window (a resizable centre window, 960 by 640). Lane V2b moves the entry to the app-menu footer; the command id `addons.manage` stays |
| Ctrl+K "Add-ons" (also "plugin", "extension", "install") | The same window |
| Available, Refresh, Install in the window | The catalogue ([addons-catalogue.md](addons-catalogue.md)): Refresh reads the index, Install downloads, checks the checksum and shows the install prompt |
| Install from file... in the window, or drop a `.kcaddon` on the window | The install prompt: publisher, permissions asked for, fingerprint, and the "I trust this file" tick for a file no trusted publisher signed |
| The foot of a menu area, under the label "Add-ons" | Rows an enabled add-on put there (at most 4 per area) |
| Ctrl+K | Commands of enabled add-ons, with "Add-on: <name>" after the label |
| A floating panel | A panel an enabled add-on declares, drawn by the program with `panel.rs` (move, resize, remembered) |
| `kopercad-cli addons list / inspect / install / enable / disable / remove / rollback / pack` | The same from a script or CI |
| `kopercad-cli addons keygen / sign / verify` (and `scripts/sign-addon.ps1`) | The publisher's side: make a signing key, sign a `.kcaddon`, check a signature. See [addons-signing.md](addons-signing.md) |
| `kopercad.addons_list()`, `addons_install()`, `addons_set_enabled()`, `addons_remove()` (Python) | The same from Python |

Not yet in the app, and listed so nobody looks for them: the rail slot and flyout (lane V3a draws the rail; the rows are ready in `Extensions::rail_rows`), the app-menu footer (V2b), the add-on chip in Ctrl K (V5), the drawn-icon painter for add-on icons (V0; the add-on glyph stands in), and the controller add-on's live-view card (the add-on itself, its engine and panel are in `addons/controllers`, see its README).

## The package

A `.kcaddon` is a zip:

```
manifest.toml       required; see below
signature           optional; Ed25519 over the manifest
engine.wasm         optional; the sandboxed engine (see "The engine")
data/...            panel layouts, profiles, symbols, word lists, icons, help
LICENSE             optional
```

`manifest.toml` lists the SHA-256 of **every other file** under `[files]`. A file that is not listed, a listed file that is missing and a file whose hash differs each refuse the package. Because the manifest names every hash, one signature covers the whole package.

```toml
[addon]
id = "controllers"                  # 2-48 chars: a-z, 0-9, hyphen; starts with a letter
name = "Controllers"
version = "0.1.0"
publisher = "KoperVonk"
description = "Virtual operator controllers for the live view."
requires_app = ">=0.1.0, <0.3"      # the program versions it works with
api_version = 2                     # add-on API generation (this program speaks 1 to 3)
permissions = ["menu", "floating-panel"]

[[command]]                         # one command per row it adds
id = "panel"                        # registry id becomes addon.controllers.panel
label = "Controller panel"          # at most 28 characters
description = "Open the virtual controller panel."
icon = "controllers.radio"          # own icon, a built-in name, else the add-on glyph
keywords = ["radio", "pendant"]
key = "Shift+L"                     # a wish; a key the program uses wins
home = "menu"                       # menu | rail | palette-only
menu = "Simulate"                   # for home = menu: File Edit Draw View Check Reports Simulate Help
opens = "radio"                     # a declared panel; without it the engine handles the command

[[panel]]
id = "radio"
title = "Radio"
slot = "floating"                   # floating | live-view-card
file = "data/panels/radio.panel.toml"

[[contribute]]                      # a data file for something the program already reads
kind = "controller-profile"
file = "data/generic-radio.controller.toml"

[engine]                            # optional; see "The engine"
file = "engine.wasm"
host_api = 1
```

### Permissions

Each is declared in `permissions`, listed in the install prompt and in Details, and checked: a command that sits in a menu needs `menu`, a rail row `rail-item`, a panel `live-view-card` or `floating-panel`. Also defined for what C2/C3 will ask: `read-project`, `write-bindings`, `add-symbols`, `add-checks`, `input-devices`. A permission an add-on does not declare is refused when its manifest is read.

### Limits (all checked at install and at every start)

| What | Limit |
| --- | --- |
| Package file | 64 MiB |
| `engine.wasm` | 4 MiB (refused at install and at load) |
| Entries / one file after expansion / all files after expansion | 1,000 / 32 MiB / 128 MiB |
| Expansion of a file over 1 MiB | at most 200 times its compressed size |
| `manifest.toml` | 256 KiB |
| Rows per add-on | 4 per menu area, 6 per workspace rail flyout |
| Icons | 64 per add-on, 48 shapes each, every coordinate within 0 to 24, no fill except a dot of radius 1.5 or less |
| Panel | 200 widgets, nesting 2 deep, text 200 characters, no colours (meanings only: neutral, accent, ok, warn, error, info) |
| Names | relative `/` paths; no `..`, drive letters, `:`, `\`, control characters, Windows device names, trailing dot or space, symbolic links, or two names differing only in case |

### Panels

`*.panel.toml` describes a panel as data. The program draws it with its own widgets and palette (the same painters the Controller card uses), so dark, light and High contrast work without the add-on knowing; an add-on cannot paint a pixel, set a colour or open a window.

| Kind | API | What it is | Sends to the engine |
| --- | --- | --- | --- |
| `heading`, `label`, `separator` | 1 | Text and a rule | nothing |
| `button` (`id`, `text`, `hint`) | 1 | A push button; greyed with a tooltip when the add-on has no engine | `id` |
| `lamp` (`id`, `text`, `state`, `lit`) | 1 | A filled or hollow mark **and** its text, never colour alone; the engine sets it with `lamps` | nothing |
| `row` (`widgets`) | 1 | Widgets side by side | nothing |
| `rocker` (`id`, `text`, `steps` 1 to 3, `spring`, `plus`, `minus`) | 2 | One stack of step zones per labelled direction, `plus = { name = "fwd", text = "Forward" }`. `spring = true` holds while the pointer is down and lets go to off; otherwise it stays and a second click on the same zone sets it off | `<id>-<dir><step>`, `<id>-off` |
| `joystick` (`id`, `text`, `axes`, `spring`) | 2 | A pad (one axis is a strip) with a dot per detent; an axis is `{ name, plus, minus, detents 1 to 3 }`. Springs back to the middle unless `spring = false` | `<id>-<axis>-<dir><n>`, `<id>-<axis>-off` |
| `selector` (`id`, `text`, `options`, `rotary`) | 2 | One of 2 to 12 positions, as choices or with a rotary knob | `<id>-<option>` |
| `keymap` (`text`, `rows` of `{ key, text }`) | 2 | A read-only table of key caps and what they do | nothing |
| `table` (`text`, `columns`, `rows`) | 2 | A read-only table of text, at most 8 columns and 60 rows | nothing |
| `tabs` (`tabs` of `{ id, text, widgets }`) | 2 | 2 to 6 tabs, only at the top of a panel | whatever is inside |
| `bar` (`id`, `text`, `min`, `max`, `value`, `unit`, `state`) | 2 | A meter; the value is always in the text too. The engine sets it with `bars` | nothing |

Every control sends an ordinary button id, the same op as a `button` (`{"panel","id"}`), so an engine needs no new op: the Controllers add-on's rocker `set-hoist` sends `set-hoist-up2`, which the engine already reads as "set control hoist to position up2". An id a widget makes may not be another widget's id (checked at install, `PanelLayout::events` lists them all). An engine's answer can set lamp states (`lamps`), bar values (`bars`, `{"<id>": 12.5}`) and show a message (`notice`); only ids the add-on's own panels declare are kept.

Limits, all checked at install with a plain message: 200 widgets in a panel (nested ones count), nesting of 2 (a row in a row, or a row in a tab, but not deeper), 200 characters of text, ids of 1 to 32 characters (`a-z`, `0-9`, hyphen), each id once, 128 KiB per file, unknown fields (a colour, a URL) refused.

**Versions.** The kinds marked API 2 need `api_version = 2` in the manifest; a layout that uses one under `api_version = 1` is refused ("a rocker needs add-on API 2, but this add-on declares API 1"). This program speaks API 1 to 3. API 3 adds the content kinds `example`, `template`, `lesson-pack`, `cogs-library`, `parts`, `wizard`, `safety-function-set`, `simulation`, `machine-module`, `plc-library` and `site-template` (a scene and its simulation model, run by the program's engines) for `[[contribute]]` (each file has a required name suffix, see `manifest::CONTENT_KINDS`; the folder of the listed file comes along; design in [crane-kit.md](crane-kit.md)). A program that does not read a kind yet ignores it; the manifest check already refuses a kind under API below 3. A program that only speaks API 1 refuses an API 2 add-on whole ("built for add-on API 2; this KoperCAD speaks API ..., update KoperCAD"), and an unknown kind is refused at install, so an older program never shows half a panel.

### Lesson packs and safety function sets (API 3, read by the program)

**Lesson pack** (`kind = "lesson-pack"`, listed file `lesson-pack.toml`). The folder of that file has the layout of the program's lessons folder: `lesson-pack.toml` (`[pack] id, title, summary`), optional `tracks.toml`, `paths.toml`, `glossary.toml`, and one folder per lesson (`<id>/lesson.toml`, `<id>/project.json`). Learn lists the lessons of every running pack next to the built-in ones, in the pack's own tracks. A pack only adds: a lesson, track, path or glossary word the program (or an earlier pack) already has is refused with a note in the Learn window, a file such as `programmes.toml` or `ui.toml` is not read, and the person's own lessons folder still wins. Turn the add-on off and its lessons leave Learn; progress already made stays in the progress file. Lessons of a pack are checked by the pack's own gate, not by the program's lesson baseline. Code: `novo_addons::AddonSet::content`, `novo_learn::pack::merge`.

**Safety function set** (`kind = "safety-function-set"`, a file ending `.safety-set.toml`). `[set] id, title` and `[[function]]` rows (name, kind estop/protective/other, severity, frequency, avoidance, stop_category, stop_delay_s, reset, latching, feedback, series_devices, test_interval_days, a `requirement` sentence in the author's words, and `[[function.block]]` rows with role, name, category, dc_percent, ccf, channels). It carries structure only: no part data, so B10d and MTTFd still come from the devices the person binds. Check > Safety functions > **From add-on set** adds one row as a new function (name made unique); it is a calculation aid, never a certification. Code: `novo_checks::safety_set`. An add-on whose engine stopped this run (see Details) adds no lessons and no function sets either, like its commands and panels, until it is turned off and on again.

### Icons

`data/icons.toml` (optional): icons as shape data on the 24 grid (`line`, `poly`, `rect`, `circle`, `arc`), named `<add-on id>.<name>`. Never pixels or SVG. Until lane V0's painter lands the program shows the add-on glyph (a puzzle piece) in their place; nothing else changes.

## Trust

| State | Meaning | Install |
| --- | --- | --- |
| Signed | `signature` verifies with a key this PC trusts | no tick |
| Unsigned | no `signature` file | needs "I trust this file" |
| Unknown key | signed, but with a key this PC does not know | needs "I trust this file" |
| Revoked | signed with a key on the revocation list | refused, no tick |
| Does not match | names a trusted key but does not fit the manifest (changed after signing) | refused, no tick |

Keys: built-in keys (`novo_addons::trust::BUILTIN_KEYS` and the embedded data file `addons/keys/kopervonk.pub`, **both empty until the KoperVonk key is generated**; the private key never enters the repository) and keys the person adds in `%LOCALAPPDATA%\KoperCAD\addons\trusted-keys.toml` (`[[key]]` with `id`, `owner`, `public` as 64 hex digits, optional `valid_from`; `[[revoked]]` with `id`, `reason`). The signed message is `kopercad-addon-manifest-v1\n` followed by the manifest bytes (v2 adds a signed date). Making keys, signing, rotation, revocation and the release workflow: [addons-signing.md](addons-signing.md).

Honest limits: a signature says who made the file, not that it is good. An add-on's engine runs in a sandbox: no file, network, clock or thread access, a step budget and a memory limit. Each engine runs on its own thread, so a slow call never freezes the window. What it can do is limited to computing, so the worst case is wrong results inside what its permissions allow, which is why the permissions are listed in plain words. The `.kcaddon` format is new; nothing outside this repository reads it.

## The engine

An add-on may carry `engine.wasm`: a WebAssembly module the program runs in the `wasmi` interpreter (pure Rust, no `unsafe` in our crates, binary modules only). Source: `crates/novo-addons/src/host.rs`, tests `crates/novo-addons/tests/host.rs`.

| Rule | How |
| --- | --- |
| No access to the PC | The module gets one import, `kopercad.log(ptr, len)`. Any other import (files, WASI, clock, threads) refuses the add-on when it loads, naming what it asked for |
| Endless loops end | Every call (and the start-up) has a step budget of 50 million interpreter steps; a `kopercad.log` call costs 2 000 steps on top (a host call is not free), so a loop of log calls ends as fast as any loop; running out stops the add-on |
| Memory and stack | 32 MiB of linear memory (a failed grow is seen by the engine, a bigger start is refused), recursion depth 512, messages at most 1 MiB, log text at most 8 KiB kept |
| A broken engine stops alone | A trap, a bad reply, a budget overrun or a start that fails *stops* that add-on for the session: its menu rows, commands and panels go, Details says why, a message names it, and the program goes on. Turning it off and on in the manager starts it again |
| Deterministic | No clock or random source exists for it; the same calls cost the same steps |
| Honest limit | The engine can still compute a wrong answer inside what its permissions allow; and WebAssembly floating point may differ in NaN bit patterns between machines |

Host API 1, as the engine sees it (`[engine] host_api = 1`):

| Export | Signature | What |
| --- | --- | --- |
| `memory` | memory | the messages go through it |
| `kc_alloc` | `(len: i32) -> i32` | a buffer the host writes the request into |
| `kc_call` | `(ptr: i32, len: i32) -> i64` | handle it; return `(reply_ptr << 32) \| reply_len` |
| `kc_free` | `(ptr: i32, len: i32)` | optional; the host frees the request and the reply with it |

Request `{"api":1,"op":"<name>","data":{...}}`, reply `{"ok":true,"data":{...}}` or `{"ok":false,"error":"words"}` (a refusal: the add-on stays on). Ops sent today: `hello` (once at start, answer `{"api":1}`), `command` (`{"id":"<command>"}`, for a command without a panel) and `button` (`{"panel","id"}`). Replies may carry `lamps` (`{"<id>":{"state":"ok","lit":true}}`) and `notice`. Lane C3 adds ops for the controller; the transport does not change. Build an engine from Rust with `cargo build --target wasm32-unknown-unknown` (not needed to use the host: the fixture engine `qa/fixtures/addons/engine-src/demo-engine.wat` is WebAssembly text).

## Install, update, roll back, remove

- **Install** reads the file in memory first (every check above), then writes `<root>/<id>/<version>/` through a staging folder and updates `<root>/registry.toml` atomically. A refused file writes nothing.
- **Update** from a newer file keeps the old version beside the new one; the on/off state is kept. **Roll back** swaps the two (and can be undone the same way). One previous version is kept.
- **Same version, same content**: "already installed". **Same version, other content**: refused (raise the version). **Older than installed**: refused (roll back or remove first). **Installed copy broken**: the same file repairs it.
- **Remove** deletes every version. Projects keep any data they stored for the add-on, untouched.
- **At every start** each installed add-on is checked again: manifest fingerprint, the hash of every file, the signature against the current keys, the icon and panel data, compatibility. One that fails shows as *Failed* with the reason and does not load; the others are unaffected. A damaged `registry.toml` is set aside as `registry.toml.damaged` and the program starts with none.
- **Compatibility**: `requires_app` and `api_version` (this program accepts API 1 to 3; a newer API is refused with the version named). An add-on the program has outgrown stays installed and shows "Needs another version", off.

## For code that adds features

- Ask `app.addon_enabled("id")` before offering anything that belongs to an add-on (installed, intact, compatible, on). Never test for the add-on by its files.
- Menus, the command search and panels read `Extensions` (built from the running add-ons whenever one is installed, turned on or off, removed). Nothing else should list add-on commands.
- Data files for a `kind` your feature understands: `AddonSet::contributions(kind)` then `AddonSet::read_file(id, path)` (hash checked again on every read).
- Tests: `crates/novo-addons/tests/` (hostile packages, install flow), `crates/novo-tests/tests/addons_fixtures.rs` (the fixtures and the CLI), `crates/novo-app/src/app/addons_tests.rs` (the window), QA scenarios `qa/scenarios/560-addons-manager.qa` and `561-addons-engine.qa`.
- Fixtures: sources in `qa/fixtures/addons/src/<name>/`, packed files beside them. Rebuild with `KOPERCAD_REGENERATE=1 cargo test -p novo-tests --test addons_fixtures`.

## Content: templates, wizards and parts (API 3)

Three of the content kinds of API 3 are read by `novo_addons::kit_content` and `novo_parts::addon_rows`. A file that fails its checks is left out and the reason is logged (`add-ons: <name>: <file>: <why>`); the add-on's other rows stay.

| Kind | File | What the program does with it |
| --- | --- | --- |
| `template` | `*.template.toml` | A card under the add-on's name in File > Templates and examples (after the program's own), and a Ctrl K row "New from template: ...". It opens one of the add-on's wizards (`wizard = "<id>"`) or runs a generator at once (`generator` and `[template.params]`). |
| `wizard` | `*.wizard.toml` | A form drawn with the program's UI kit. Field kinds: `number` (unit, min, max, step; a short whole range is drawn as segments), `choice`, `toggle`, `table` (repeating rows; column kinds `number`, `text`, `choice` with options, `toggle`; a column can have a default for new rows; the form has Add row, Remove and Paste rows, which reads spreadsheet or CSV text and checks every row like a typed one). A field can be shown only when an earlier answer says so (`visible_if`). The button hands the answers to **one generator the program exposes**; the wizard has no code. |
| `parts` | `*.parts.toml` | Rows in the parts catalogue, between the starter parts and the user's own file (the user's edits win). **Every `data` value needs a source** (`maker_datasheet`, `typed` or `estimated`) and every row a `provenance`, so no number arrives without its origin. A removed or turned-off add-on leaves no row behind. |

Generators of this program version (`novo_addons::kit_content::generators::GENERATORS`): `generate.crane_project` (`hoist_units` 1 to 4, `hoist_drive`, `travel_drive`: `two_speed` or `frequency`) and `generate.plant_project` (`plant`, `count` 1 to 8, `frequency`, `extra`). A wizard is checked when the add-on is read: every field fills a parameter of its generator, ranges lie inside what the generator accepts, every choice is one the generator knows, `visible_if` names an earlier field. Adding a parameter later is additive (it has a default); a generator the program lacks makes the wizard unavailable instead of half-working. The optional `engine` field of a wizard is reserved for a later sandboxed step; this program refuses a wizard that sets it.

```toml
# overhead.template.toml
format = 1
[template]
id = "overhead-crane"
name = "Overhead crane"
description = "Girder, hoists and radio."
wizard = "configure"
keywords = ["crane"]

# configure.wizard.toml
format = 1
[wizard]
id = "configure"
title = "New crane project"
generator = "generate.crane_project"
[[field]]
id = "units"
label = "Hoist units"
kind = "number"
param = "hoist_units"
min = 1
max = 4
default = 1
```

Where the person finds it: **File > Templates and examples** (the add-on's own section at the foot of the list), Ctrl K ("New from template: ..."), and for parts the usual part search and pickers. Fixture: `qa/fixtures/addons/src/kit-demo` (rebuild with `KOPERCAD_REGENERATE=1 cargo test -p novo-tests --test addons_fixtures`). Tests: `crates/novo-addons/tests/content.rs`, the unit tests in `kit_content/`, `crates/novo-parts/src/addon_rows.rs`, `crates/novo-app/src/app/addons/tests/content.rs`.

## Project data

An add-on keeps its data in the project with `Tx::set_addon_block(addon_id, block_name, AddonBlock { format, text })` and reads it with `project.info().addon_data.get(addon_id, block_name)`. It is one undo step, it saves and opens with the project file (no schema change; it lives in the project info), and the program never looks inside the text: `format` is the add-on's own version number of it.

- Names are 1 to 64 of `a-z 0-9 - _ .`; a block is at most 8 MB; empty text removes the block.
- The block stays when the add-on is not installed, is off, or is newer than this program, and a save from such a session writes it back unchanged. Nothing deletes it but the person: **File > Add-ons**, section **Data in this project** (left column), lists every add-on id the open project holds data for, installed or not, with a *Remove...* button (one undo step).
- The controller add-on stores its instances and bindings in block `controllers` / `project`. Projects written before the block kept the same text in the property `controllers.project`; that is read as a fallback and replaced by the block at the next write.
- Tests: `crates/novo-core/tests/it/addon_data.rs`, `crates/novo-storage/tests/addon_data.rs`, `crates/novo-app/src/app/addons_tests.rs`.

## Follow-ups (not in this lane)

| Follow-up | Where |
| --- | --- |
| Gate the controller import wizard (File > Import > Controller profile) behind the controller add-on, once that package exists | after C3 packages the add-on |
| ~~Build the controller as `engine.wasm` and pack it in CI~~ done: `addons/controllers`, `scripts/build-controllers-addon.sh`, CI job `controllers add-on`. Signing the released file: see [addons-signing.md](addons-signing.md) | C3 / release |
| ~~Project data blocks tagged with the add-on id, kept untouched when the add-on is missing~~ done: `ProjectInfo::addon_data`, see below | WS-02/WS-04 |
| Rail slot and flyout, app-menu footer with count badge, add-on chip and "Turn on" row in Ctrl K, drawn icons | V3a, V2b, V5, V0 |
| ~~Release signing key and signing in CI~~ tools, workflow, rotation and revocation done ([addons-signing.md](addons-signing.md)); **the real KoperVonk key still has to be generated by the owner**, then one line goes in `addons/keys/kopervonk.pub` | owner |

## Companions, machine modules and the capability registry (API 3)

Added for the Factory builder (plan `handoff/kits/factory-builder-plan.md`, section 6). Everything here is pure data and host code; no add-on calls another.

**Dependencies.** An API 3 manifest may have `[dependencies]` with two lists of `{ id, version }` (version is a range as in `requires_app`, default any):

```toml
[dependencies]
requires   = [{ id = "plc-kit", version = ">=0.2" }]
recommends = [{ id = "crane-kit" }, { id = "conveyor-kit" }]
```

- `requires` is a hard rule. At every scan (`Store::scan`, then `deps::enforce`) an add-on whose required add-ons are not all installed, running and in range is left off with status *Incompatible* and a sentence such as "needs plc-kit >=0.2, which is not installed" or "needs Crane kit, which is switched off". A chain settles in a few rounds; a cycle of installed add-ons stays on. Nothing is installed or switched on automatically.
- `recommends` never switches anything off. The add-on must work without them (the Factory builder runs with stand-in machines). They show in the details and in the catalogue.
- Rules checked at install: API 3 or newer, valid ids, no self reference, no id twice, readable ranges, at most 16 per list.
- `deps::check(manifest, entries)` gives the per-companion state (met, missing, not running, wrong version) for the details page.

**Catalogue.** A row of `index.json` may carry `requires` and `recommends` (same shape; the older `requires_addons` ids still work and mean "any version"). `Catalogue::install_plan(selected, app, running)` returns the ordered list behind "Install selected": requirements first, each once, what already runs in range skipped, too-old ones as updates. A requirement the catalogue cannot meet for this program blocks the add-on that needs it, with the reason. `Catalogue::recommended_for(id, ...)` lists the companions to tick. The plan is a list of separate installs, each with its own prompt, hash and signature check; add-ons are never bundled.

**New content kinds** (file name suffix required, API 3): `machine-module` (`*.module.toml`), `plc-library` (`*.plc-library.toml`) and `site-template` (`*.site-template.toml`). The host reads the raw files with `AddonSet::content(kind)`; what a machine descriptor means is decided by the crate that reads it (the site crate, schema `module_interface`).

**Capability registry.** `Capabilities::load(&set)` lists what the running add-ons offer by name, from the identity header of each of the three kinds: `[module]`, `[library]` or `[template]` with `id` (lower-case letters, digits, `-`, `_`, `.`), optional `version` (default 1.0.0), `name` and `domain` (`crane`, `pump-station`, `conveyor`, `packaging`, `mcc`, `plc`, `building`, `generic`). Callers ask `has(kind, "crane.overhead")` or `has_version(kind, id, ">=0.2")` and never name an add-on. A switched-off, failed or removed add-on offers nothing, so "kit not installed" is simply "no answer". A bad header or a repeated id leaves that one file out and is named in `problems`; the add-on's other files stay.
