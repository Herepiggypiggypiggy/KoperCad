# MCC kit: part sources

File: `addons/mcc-kit/pack/data/parts/mcc.parts.toml` (kit thread T5), written by `addons/mcc-kit/tools/gen_mcc_parts.py`.
Only public sources; no maker catalogue is copied. Every value carries `maker_datasheet`, `typed` or `estimated`.

## Maker rows (2)

| Article | Values | Source |
| --- | --- | --- |
| Siemens 3RW5225-3AC05 | 63 A, 30 kW at 400 V, 200 to 600 V, 31 W loss at rated current, -25..+60 C, 24 V AC/DC control, integrated bypass | Siemens data sheet of the article (Mouser copy, `3RW52253AC05_datasheet_en.pdf`). Dimensions left out: the figures the reader returned (185 x 306 x 203 mm) were not cross-checked. |
| Siemens 3VA1116-4GF46-0AA0 | 160 A, 4 pole, Icu 36 kA at 415 V, TM240 thermal-magnetic, Ir 112..160 A, Ii 5..10 x In | Siemens Industry Mall page of the article. Ics, power loss, ambient and dimensions are not stated there, so they are left out. |

Both rows were read through a page summariser, not by hand: check them against the data sheet before an order.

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
