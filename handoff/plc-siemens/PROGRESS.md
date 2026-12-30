2026-12-23 14:14 UTC Siemens library built (222 rows, module list, scenarios); running tests before PR
2026-12-23 16:30 UTC Draft PR 3288 at d4f4de7. Full workspace tests: 1 failure, novo-cli lesson quality ratchet on alu309-* (lessons from main, not this PR). Paused on the coordinator's request.

## 2026-12-23 ready for review
PR 3288 marked ready at 99d16759325f626649bf44dbc2a9f213c0fe01cf; sent to Main A. Evidence qa/pr3288-99d16759/. Do not push to this branch after READY; follow-ups go in a new PR.

## 2026-12-23 merged
PR 3288 merged 22:57:52Z (26365162). Open: the public add-on catalogue still has plc-kit 0.1.0 only; 0.3.0 needs publishing (reported to coordinator).

## 2026-12-23 Schneider
Library built on claude/project-thread-h2gzxm (98 parts from Schneider hardware guides on download.se.com; www.se.com data sheets are blocked). Do NOT open the PR until 3232 is merged; then rebuild qa/fixtures plc-kit fixture (keep version 0.3.0 unless published), add a QA scenario, full tests. Next makers: Beckhoff, WAGO, Phoenix, Rockwell, Mitsubishi, Omron.

## 2026-12-23 Schneider re-check
Compared all 98 rows with the guides again (scripted page-by-page extraction; dimension drawings read by eye).
Pages: EIO0000003125 p45-159, EIO0000003131 p38-97, EIO0000003083 controller overviews and dimension pages
p79-138, EIO0000003659 dimension pages p72-102 and the module-count table, EIO0000003353/3635/3143/3113/3137/
3155/3699 electrical and dimension tables. Order numbers: all found in their guide. Corrections: 15 rows
(8 relay modules lacked the current per common; TM3DQ16U/UG drawing shows a connector module, width and depth
now stated as estimated; TM3DI8A heat now includes input power; TM3XFHSC202/XHSC202 and G height 90.1).
Terminal type (screw, spring, HE10) checked for the G and K variants.

## 2026-12-24 Beckhoff
254 parts built from the "Technical data" pages on infosys.beckhoff.com (www.beckhoff.com and download.beckhoff.com
refuse automated access; robots.txt of infosys allows the content, crawled with 5 s delay). Not included yet:
TwinSAFE terminals (no technical data page found), EK couplers other than the EK110x pages, power measurement
variants without tables, and terminals outside the families crawled. Waiting on 3232 to open the PR.

### Beckhoff second check (2026-12-24)
All 254 rows re-read with a second table parser against the saved source pages: dimensions, E-bus current, power
contact current, channel counts, channel current and ambient maximum. Corrections made: CX7000 gained its onboard
DI8 DQ4 and its E-bus supply went from 2.0 to 1.5 A; the five EL3403 rows changed from comm to analog input (AI6,
count inferred from three-phase); EL1008, EL1018, EL1088, EL1098 and EL6614 now say their ambient maximum is for
horizontal installation. Not re-checked by script: relay current choice (DC value) and power supply terminal outputs
(spot read only). Heat figures are estimates.

**Gap: TwinSAFE terminals (EL19xx, EL29xx, EL69xx) are not in the library** (no technical data page found). The set
is partial and is labelled so in the manifest, the family name and the README.

## 2026-12-24 WAGO (branch claude/project-thread-h2gzxm, stacked on Schneider and Beckhoff)
286 rows from WAGO data sheets (wago.com/wagoweb/documentation/{750,753}/eng_dat/), height and depth from the module
manuals where there is one, else estimated. **Gaps:** 18 controllers (750-8xx, no parsed currents), couplers 750-306/325/332/346/362/363/366
(current figures not parsed), modules whose sheet gives no 5 V current, order variants (/xxx). Parsed by script; a
second check like Schneider's and Beckhoff's is still to do.

### WAGO second check (2026-12-24)
All 286 rows re-read from a second text extraction of the data sheets: 5 V, field side, supply and coupler output
currents, channel counts (against the order table or title), channel current and width. No value differed. Three
widths (750-482, 753-482, 750-657) confirmed by eye. Role corrections: 750-493/494/495 power measurement changed to
analog input (AI6, AI6, AI7, as the sheet counts measurement inputs); 750-610/611 supply modules to accessory.
Not covered: heights and depths were not re-read.

## 2026-12-24 Phoenix Contact
15 Axioline F rows. phoenixcontact.com answers 403 to automated reading (not evaded); values come from Phoenix
data sheets hosted by DigiKey and RS, linked per row. **Gaps:** almost all of the range (no Inline, no PLCnext
controllers, most analog modules). A full set needs a person to download data sheets in a browser.

## Values no one but the builder has confirmed (2026-12-24, after PR 3417 merged)
The app marks a single value "(estimated)" from its `sources` entry. Sizes have no such entry, so the parts
view shows them unmarked; only the row's source note (shown as "Licence") says where they come from.
| Values | Source needed to confirm them |
| --- | --- |
| Schneider width, height, depth | dimension drawings in EIO0000003125/3131 (TM3), EIO0000003083 (M241), EIO0000003659 (M262) on download.se.com, read by eye by a second person |
| WAGO height and depth | WAGO module manual or CAD drawing per article; the data sheets give width only |
| M262 controller own supply current 0.5 A | already marked estimated; needs a Schneider figure for the controller alone (guide EIO0000003659 gives 82 W total) |
| Phoenix Contact Axioline F values not in the reviewer's sample | current Phoenix data sheets (phoenixcontact.com refuses automated reading; the rows cite distributor copies) |
## Size marks (2026-12-24, branch claude/part-size-source)
Rows now carry `dimensions_source`; no mark shows "not confirmed". maker_datasheet: Beckhoff (all), and the
six sizes a second reader checked (TM241CE40T, TM3AI4, TM262M25MESS8T, Phoenix 2688459/2688491/2688349).
estimated: rows whose note already said so. Unmarked: the other Schneider, Phoenix and WAGO rows, and all Siemens
rows (read by script from the Siemens sheets, not re-checked for size).
