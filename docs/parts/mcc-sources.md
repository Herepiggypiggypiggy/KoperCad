# MCC kit: part sources

File: `addons/mcc-kit/pack/data/parts/mcc.parts.toml` (kit thread T5), written by `addons/mcc-kit/tools/gen_mcc_parts.py`.
Only public sources; no maker catalogue is copied. Every value carries `maker_datasheet`, `typed` or `estimated`.

## Maker rows (2)

| Article | Values | Source |
| --- | --- | --- |
| Siemens 3RW5225-1AC05 | 63 A at 40 C, 30 kW at 400 V, 200 to 600 V, 31 W loss at rated current (40 C), -25..+60 C, 24 V AC/DC control, integrated bypass, 185 x 306 x 203 mm (all `maker_datasheet`) | Siemens data sheet of the article, dated 11/18/2023, RS copy `docs.rs-online.com/6233/A700000007242700.pdf`. Read by hand from the downloaded PDF text. |
| Siemens 3VA1116-4GF46-0AA0 | 160 A, 4 pole, Icu 36 kA at 415 V, TM240 thermal-magnetic, Ir 112..160 A, Ii 5..10 x In (all `estimated`) | A web page summary of the Siemens Industry Mall page. The page itself could not be opened from the build environment (403), so nothing was checked by hand and every value is `estimated` until someone reads the data sheet. |

## Planning articles (maker "Planning article")

Size steps of lineup parts so a configurator has something to pick before a maker is chosen: withdrawable and fixed
feeder units (quarter to triple module), section frames, main and distribution busbars, incomers and bus couplers
(ACB from 800 A, MCCB below), feeder MCCBs, soft starters and drives, form of separation kits (2b, 3b, 4b), heaters,
thermostat, roof fan, power meter and current transformers.

- Sizes, classes, ratings and the standard series (630..4000 A, 5 A secondary) are `typed`: a design choice.
- Power loss, fan airflow and burden are `estimated` from simple rules in the generator (load-squared terms for
  breakers and busbars, per kW for drives and starters). They feed heat planning only as a first guess.
- Left out on purpose, blank rather than guessed: short-time withstand (Icw), peak withstand, arc classification,
  temperature rise of units, breaking capacity of planning breakers. A type-tested assembly's values come from the
  maker; the program does not verify a tested assembly (plan section 4).
- The withdrawable-unit maker catalogue is undecided (plan section 7, item 5); these rows stay planning articles.

## Source audit (2026-12-16, against docs/PARTS-LIBRARY-DESIGN.md section 2a)

- **Public:** the soft starter values come from a Siemens data sheet that RS publishes openly (no login, no customer or private data). The MCCB row cites the public Siemens Industry Mall page, but its values are unchecked and `estimated`. Planning articles have no outside source: they are our own sizes and rough figures.
- **No verbatim copying:** only single numbers (current, power, voltage, loss, size, ambient) and one yes/no feature are taken, in our own keys and our own description wording. No table, text block or drawing is copied.
- **Terms:** bare technical facts are not copyrightable like text and files are, and the design doc says so. Open: the Siemens terms of use (clauses A.4 and A.5, right of use of information and documentation) have not been read, and RS's copy terms were not read either. Until someone reads them, the Siemens rows are the only exposure; removing the two maker rows leaves the file complete and the test needs only its maker count changed. No Schneider or other maker content is used.
