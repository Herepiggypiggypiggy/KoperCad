# MCC kit: Siemens part rows, sources

File `addons/mcc-kit/pack/data/parts/mcc-siemens.parts.toml`: 3RW5225-1AC05, 3VA1116-4GF46-0AA0, 3KD4232-0PE10-0, 8US1923-5CA02.

Every value is our own planning figure, marked `estimated`. No maker data sheet is used: Siemens' terms have not been
read, and part of the earlier figures came from pages that refuse automated access or from copies on other sites.
Current and power figures that the order number names (63 A, 160 A, 400 A, 360 A) are kept so the rows still match.
Check the data sheet of the article you buy. The lineup check uses its own planning figures
(`crates/novo-examples/src/lineup/rows.rs`), not these rows.
