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
