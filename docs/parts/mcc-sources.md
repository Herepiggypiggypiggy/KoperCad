# MCC kit: part sources

File: `addons/mcc-kit/pack/data/parts/mcc.parts.toml` (kit thread T5), written by `addons/mcc-kit/tools/gen_mcc_parts.py`.
Only public sources; no maker catalogue is copied. Every value carries `maker_datasheet`, `typed` or `estimated`.

## Maker rows: none in this file

Two Siemens rows (3RW5225-1AC05 soft starter, 63 A; 3VA1116-4GF46-0AA0 MCCB, 160 A) were drafted and left out of this PR until the Siemens terms of use are read. Public sources: Siemens data sheet of the soft starter, 11/18/2023 (`docs.rs-online.com/6233/A700000007242700.pdf`, numbers checked by hand against it) and the Siemens Industry Mall page of the MCCB (could not be opened; unchecked). A follow-up PR adds them, marked `estimated` with a public-source note unless the terms allow `maker_datasheet`.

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

- **No outside source in this file:** every row is a planning article, our own sizes and rough figures. No customer or private data, nothing copied from a maker or a standard (no table, text or drawing).
- **Terms:** nothing to clear for this file. For the held Siemens rows: the Siemens terms page gave only headings (A.4 right of use of information, software and documentation; A.5 intellectual property), clause text unread. RS's website conditions reserve all rights in site content, allow personal copies and extracts, prohibit reproduction and require a licence for commercial use; they do not name data sheets. Neither clearly allows or forbids reusing bare facts, so the follow-up must read A.4 and A.5 in a browser first.
