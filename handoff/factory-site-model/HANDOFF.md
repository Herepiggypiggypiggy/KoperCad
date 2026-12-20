# Factory site model handoff

Code: `crates/novo-site/src/model/` (site.rs types and edits, regen.rs, safety.rs, check.rs, store.rs). Tests: `crates/novo-site/tests/model.rs`.

Decisions and traps:
- No change to novo-core. The site is JSON in `ProjectInfo.addon_data` under id `novo-site`, block `site` (reserved for the core; the add-on id `novo-site` must not be used by a real add-on). A newer `format` is refused and left untouched.
- Edit only through `store::edit` / `store::apply` so undo covers the site and the generated objects together.
- Ownership: a mark stores the generator's `content_hash` and the object's `object_hash` (FNV-1a of the record JSON). Any change to the record, including by another engine such as renumbering, counts as a hand edit and is kept, never overwritten. Generators must keep content hashes stable.
- Removing a machine drops its links and marks, keeps the generated objects as ordinary objects, and is refused while a safety function uses it.
- `Site::add_link` checks structure only (port exists, kinds pair, one source per input). Value fit is the matcher's job (S1).
- Safety checks are planning aids, not certification. PL targets are recorded, not computed (`novo-safety` does that). Stop category rule for emergency stop (0 or 1) and the unlock-delay check are structural; cite the held norm notes before quoting clauses in documents.
- Supply numbers default to `Basis::Typical` (owner has no real data).
- SAF-06 (muting), SAF-10 (guard unlock delay, ISO 14119 not held) and SAF-07/13 (PL prompts) are design practice, warnings only, basis says norm not held (reviewer W37/W38). Do not turn them back into errors without a held source.
