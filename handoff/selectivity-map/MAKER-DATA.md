# Maker selectivity data: who publishes it, and what we may do with it

For the owner's decision on data. Found by web search 2026-12-10; nothing downloaded, nothing copied into the repo.

Published as free downloads (tables of selectivity limits per upstream/downstream pair, cascading/back-up tables, some with type 2 coordination):
- ABB: instantaneous selectivity guide (DET760 series) and the technical application paper on low-voltage selectivity (1SDC007100G0204); discrimination tables 1SDC007004D0201.
- Schneider Electric: Selectivity, Cascading and Coordination Guide (LVPED318033EN) with modular breaker pairs (iC60 over iDPN and so on).
- Eaton: circuit breaker selective coordination tables (IA01200002E); moulded-case, US-oriented (UL).
- Siemens: an old blog post points to tables, no direct current URL found. Hager and Legrand: nothing found in this search, check their own sites.

What this does and does not allow:
- "Free to download" is not a licence to redistribute. These tables are the makers' tested data, probably copyrighted compilations. Do not commit them or ship them in the program without the maker's written permission.
- What works today without any licence question: the user imports their own copy. The Map reads `selectivity_pairs`, `backup_pairs`, `coordination_pairs` on parts and `protection-tables.csv` (lines `selective,up,down,kA|T`).
- Options for the owner: (1) keep the program empty and let users bring tables (current); (2) ask a maker for permission to ship a subset (needs him to contact them, never us); (3) a helper that reads the maker's own PDF/Excel tables on the user's machine and writes the CSV.
- Tables are valid only for the exact types, voltage and test standard (IEC 60947-2 versus UL 489). The pair CSV does not hold voltage yet (follow-up).
