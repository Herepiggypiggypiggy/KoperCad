# Norms lane E: documents and designations

Scope: generated documents and reference designations against IEC 61666 (terminal identification), IEC 60204-1:2018 clauses 16 and 17 (marking, technical documentation), IEC 81346, IEC 61082-1 and IEC 60445 where a summary allows. Own summaries only, never norm text in the repo; summaries are on the project mount in handoff/norms/.

Basis on file: IEC 61666:2010 (read), IEC 60204-1:2018 NL cl. 16/17 and Annex I (summary by the norms thread), 60204-32:2008 summary. Not on file: IEC 60445, 81346-1/-2, 61082-1, 62023, 62027, 60617. Checks that would need those say so and are not built.

Done
- PR 1 (#2554, MERGED 2026-12-08): DuplicatePin check (61666 4.1), rules iec60204.installation-data and iec60204.main-document (17.2), basis item iec.documentation.

Done (all merged)
- #2583 16.4 marking fields; #2808 16.5 enclosure labels; #2811 document kind column on the contents page (Annex I words; "which kinds are missing" was not built: Annex I does not say which a machine needs); #2815 entry point designations (61666 Annex A); #2820 17.3 documents listed with number and title (parts list class 62027 not judged).

Parked
- Checks that need IEC 60445, 81346, 61082-1, 62023 or 62027: marking letters, device letter codes (coordinate with the parts thread), document presentation. Start only when private summaries exist in handoff/norms/.
