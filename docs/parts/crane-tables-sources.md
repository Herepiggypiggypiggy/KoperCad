# Crane kit maker tables: sources

`addons/crane-kit/pack/data/parts/crane-tables.parts.toml` holds the rows the drive design picks from (lane L2 of the
crane configurator port). Each row's `provenance.file` is the document its deciding numbers were read from. Reading
rule: only numbers read from a maker document (`maker_datasheet`) or typed by a person are used for a pick; an
`estimated` deciding value is skipped and listed as an open point in the design report.

| Rows | Deciding values | Document |
| --- | --- | --- |
| Schneider Electric TeSys D contactors LC1D09 to LC1D95 (11) | AC-3 current at 440 V | LC1-D contactor data sheet (Telemecanique), copy hosted by CERN: https://sy-dep-epc-lpc.web.cern.ch/components/datasheets/epc-lpc%20(converters)/LC1-D_Breaker%20Contactor_Telemecanique.pdf |
| Schneider Electric TeSys GV2ME motor breakers GV2ME01 to GV2ME32 (15) | thermal setting range | TeSys motor starters and protectors catalogue: https://productinfo.se.com/nadigest/5c51d645347bdf0001f1f280/Master/17718_MAIN%20(bookmap)_0000058904.xml/$/_17718033_82397 |
| Schneider Electric Altivar Machine ATV320 380 to 500 V, 0.37 to 15 kW (12) | nominal output current at 4 kHz, maximum line current at 380 V | ATV320 catalogue: https://www.newark.com/site/binaries/content/assets/common/sc/schneider/schneider-mro/altivar-machine-atv320-drives-catalog.pdf |

Read on 2026-12-18. Not read: the line current at other voltages, the breaking capacity of the GV2ME, frame sizes,
dimensions, power loss, coil data (the contactor order number needs a coil code that the person adds), ATV320 sizes
above 15 kW. Those stay out of the rows rather than being guessed. Rows hold no price and no customer or order data.

How the numbers are used (`crates/novo-examples/src/crane_profile/tables.rs`): the generator reads every parts file of
the kit, builds the sizing's catalogue from the rows by their data keys (`ac3_current_a`; `setting_min_a` and
`setting_max_a`; `output_current_a` and `input_current_380v_a`) and falls back to the generic ladders of the rule file for
a kind that has no row. Every picked value shows the row it came from (design report column "Table row", `design.csv`
column `source`). The factors stay in the kit's rule file `data/rules/crane-drive.rules.toml` (editable, each with a
basis); the contactor and drive factors are marked `assumed` there and are adjustable defaults, not maker values.
