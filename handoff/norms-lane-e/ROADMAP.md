# Norms lane E: documents and designations

Scope: generated documents and reference designations against IEC 61666 (terminal identification), IEC 60204-1:2018 clauses 16 and 17 (marking, technical documentation), IEC 81346, IEC 61082-1 and IEC 60445 where a summary allows. Own summaries only, never norm text in the repo; summaries are on the project mount in handoff/norms/.

Basis on file: IEC 61666:2010 (read), IEC 60204-1:2018 NL cl. 16/17 and Annex I (summary by the norms thread), 60204-32:2008 summary. Not on file: IEC 60445, 81346-1/-2, 61082-1, 62023, 62027, 60617. Checks that would need those say so and are not built.

Done
- PR 1: DuplicatePin design check (61666 4.1), rules iec60204.installation-data and iec60204.main-document (17.2), basis item iec.documentation, honest assumptions on the terminals family.

Next (in order)
1. 16.4 marking data: supplier, type, serial, main document number on the front matter "general information" sheet and as inputs (machine.supplier, machine.type, machine.serial_number, machine.main_document); widen the nameplate rule (supplier required, others where applicable).
2. 16.5: reference designations on the machine equal the documentation: label sheet and device list use the same designation text (compare novo-reports labels with tag display).
3. Annex I table: show on the contents page which document kinds exist (circuit diagram, equipment layout, terminal list, cable list, parts list) and which are missing.
4. 61666 Annex A: multi-entry terminals (-X1:11.1) in the terminal plan; arbitrary designations explained in the document.
5. 60204-32:2008 17.3 cross-reference options and 17.x parts list class (needs reading the summary iec-60204-32-2008-docs-marking.md).
6. When IEC 60445, 81346, 61082 summaries exist: marking letters, device letter codes (coordinate with the parts thread), document presentation.
