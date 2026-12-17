# MCC kit: Siemens part rows, sources

File `addons/mcc-kit/pack/data/parts/mcc-siemens.parts.toml` (follow-up of the MCC kit parts file, PR 2986). It is merged into `mcc-sources.md` when both are on main.

**Owner decision (Tadjiro, 2026-12-16, decision card 14:29Z):** kit parts files may include values read from maker data sheets, as facts with a source link. A value we could not read ourselves is `estimated`.

| Article | Values | Source and status |
| --- | --- | --- |
| Siemens 3RW5225-1AC05 | 63 A at 40 C, 30 kW at 400 V 40 C, 200 to 600 V, 31 W loss at 40 C after startup, -25..+60 C, 24 V AC/DC control, integrated bypass, 185 x 306 x 203 mm | `maker_datasheet`. Read by hand from the downloaded Siemens data sheet dated 11/18/2023: https://docs.rs-online.com/6233/A700000007242700.pdf (each value is in its Power Electronics, Control circuit, Installation and Ambient sections). |
| Siemens 3VA1116-4GF46-0AA0 | 160 A, 4 pole, Icu 36 kA at 415 V, TM240, Ir 112..160 A, Ii 5..10 x In | `estimated`. The Siemens Industry Mall page and RS shop pages returned 403, so a page summary is the only source and nothing was read by us. Upgrade to `maker_datasheet` after reading https://mall.industry.siemens.com/mall/en/kr/Catalog/Product/3VA1116-4GF46-0AA0 . |

Only single numbers in our own keys and wording are used; no table, text block or drawing is copied. The Siemens terms of use clause text (A.4, A.5) was never retrievable; the owner decision above covers the use.
