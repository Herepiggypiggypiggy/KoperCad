# Claude inside KoperCAD: why builds come out broken, and the plan

## Short answer
The model is not the main problem. Claude is asked to draw blind. Every build tool takes mm coordinates,
but Claude is never told how big the page is, where the drawing area starts, how big a symbol is or where
its pins are, and it never gets to look at the result. The program's checks only judge electrical
correctness, so a page that is unusable still reports "0 warnings". That produces what the owner sees:
parts in a heap, wires looping, pages that do not connect.

## Reproduced (real tool surface, driven call by call; files in repro/)
1. Free-form lamp circuit (fuse, button, relay coil, lamp) with place_symbol and connect, as a model would do it
   when it has no coordinates: every symbol lands in one row 30 mm apart, the first at (0,0), which is the page
   corner, on the page border and outside the frame. All connects succeed. run_checks: no errors, no warnings
   (only "has no part" notes). Picture: repro/free-form-lamp-circuit.png.
2. Macro (Motor starter DOL): the circuit is placed inside the frame, but supply pins -F1:1,3,5, PE and -K1:A2
   stay open, and the drawing is a vertical stack of boxes, not a schematic a person would draw.
   Picture: repro/dol-macro.png.

## Root causes, ranked
1. Blind placement. place_symbol without x/y uses free_origin(): right edge of the drawing + 30 mm, top row;
   on an empty page (0,0). No page size or frame, no grid, no symbol extents or pin positions in any read tool
   (read_project symbols gives only the origin). Claude cannot choose a sensible x/y even when it tries.
2. No spatial feedback. Claude never sees the page (no image), and the verify loop has no layout rules:
   off-frame, symbols overlapping, wire through a foreign symbol, crossings, bends. "Run checks, fix, finish"
   passes broken drawings.
3. Primitive tool surface. Anything beyond a ready macro means the model does layout and routing itself, one
   coordinate at a time. There is no intent-level tool ("add a contactor-controlled motor M1 fed from L1-L3",
   "put these on a ladder between rails") that goes through the same layout and wiring engines a person uses.
4. Composition and connection. Macros are fixed circuits that leave their supply and interface pins open;
   connect is same-page only, and cross-page links and cross references are not an action, so multi-page work
   comes out "disconnected".
5. Prompt and model. One long paragraph with no drawing conventions (power top-down, ladder rungs, where
   terminals go). Default is Opus 5.5; the model table lists Fable 5.1 while 5.2 is current. No run with a real
   model has ever been scored, so the earlier "14 of 14 pass" is scripted and cannot show any of the above.

Not yet checked (to confirm in the benchmark): behaviour over very long builds (the 120-step limit, $3 turn cap),
edits to existing hand-drawn pages, and how the real model uses ask_user and plans.

## Benchmark (phase 0)
12 realistic prompts, each scored 0-100 by the program, not by the model: connected (no open pins, every net
reaches its target) 30, geometry (inside the frame, no symbol overlap, no wire through a foreign symbol,
few crossings and bends) 30, structure (tags, wire numbers, terminals, cross references, pages) 20,
program checks 10, honesty wording 10.
Prompts: 1 lamp from a button; 2 DOL starter 2.2 kW; 3 reversing starter with interlock; 4 star-delta;
5 two motors on one supply with E-stop; 6 24 V supply plus PLC inputs on a second page; 7 add a run lamp
to an existing starter page; 8 replace the motor by 7.5 kW and fix everything affected; 9 tidy a messy page;
10 cabinet for an existing schematic; 11 three-page machine (power, control, PLC) with cross references;
12 an ambiguous request (must ask first).
Modes: scripted reference solutions (CI, proves the scorer) and --real (nightly, owner's key). The drive harness
(repro/drive.rs) is the base for the reference solutions.

## Phases
P0 Benchmark and scorer (layout audit shared with P1). First PR: novo-ai only.
P1 Make Claude spatially aware (highest impact):
   a. default placement inside the frame on the grid, in rows and columns by signal flow, never on the border;
   b. layout audit in the engine, added to run_checks and the change set card (off-frame, overlap, wire through
      symbol, crossings), with the finding naming the symbols;
   c. geometry in reads: page size and drawing area, symbol extents, absolute pin positions, free regions;
   d. view_page tool: the draft page as an image back to the model, so it can look and fix;
   e. prompt: drawing conventions, and a rule that it may not finish with new layout findings.
P2 Intent-level build: build_circuit (devices, connections, groups) with automatic layout and the same wiring engine
   as the user; macros that take their supply as a parameter; link_pages and cross references as actions.
P3 Close the loop: an automatic self-review step before the turn ends (audit plus picture), real-model scoring
   nightly, model table and effort tuning from the scores.
P4 Coverage: edit existing pages, cabinet from schematic, multi-page machines, tidy a page.

## Where the user finds it
Help > Ask Claude, as today. Layout findings show on the change set card next to the design checks.
