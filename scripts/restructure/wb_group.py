#!/usr/bin/env python3
"""Lane 4A-4: group fields of `Workbench` into a sub-struct, by script (re-run on fresh main after a conflict).

  python3 scripts/restructure/wb_group.py <group>      groups: all (= ORDER, the wave not yet applied; wave 1 was #2397), or one or more of the names in GROUPS

Moves the named fields (with their doc comments) from `struct Workbench` into `pub(crate) struct <Struct>`
in `app/workbench/<file>.rs`, moves their initialisers into that struct's `Default`, adds one field
`<field>: <Struct>` to Workbench, and rewrites every `wb.<old>` / `.wb.<old>` use in novo-app to
`wb.<field>.<new>` (also across a line break from rustfmt). Nothing else changes.
"""
import re, sys, pathlib
ROOT = pathlib.Path(__file__).resolve().parents[2]
SRC = ROOT / "crates/novo-app/src"
WB = SRC / "app/workbench.rs"

GROUPS = {
    "macros": dict(
        file="macros", struct="MacroWindows", field="macro_windows",
        doc="The macro windows: the browser, Save as macro, Place macro and the parameter editor.",
        fields={"macros": "browser", "macro_save": "save", "macro_place": "place", "macro_editor": "editor"},
    ),
    "revisions": dict(
        file="revisions", struct="RevisionWindows", field="revisions",
        doc="The revision windows: Issue revision, Restore page, Handover and Compare revisions.",
        fields={"issue": "issue", "restore_ask": "restore", "handover_ask": "handover",
                "handover_notes": "handover_notes", "compare": "compare"},
    ),
    "project": dict(
        file="project", struct="ProjectWindows", field="project",
        doc="The project windows: settings, information, rules, pin templates, the new crane and plant projects, languages.",
        fields={"project_settings": "settings", "project_info": "info", "project_rules": "rules",
                "pin_templates_text": "pin_templates_text", "crane_new": "crane_new",
                "plant_new": "plant_new", "languages": "languages"},
    ),
    "sim_windows": dict(
        file="sim_windows", struct="SimWindows", field="sim_windows",
        doc="The fault, hoist, drive, winch and motor frequency windows and their runs.",
        fields={"faults": "faults", "add_fault": "add_fault", "hoist": "hoist", "drive_run": "drive_run",
                "winches": "winches", "motor_freq": "motor_freq"},
    ),
    "engineering": dict(
        file="engineering", struct="EngineeringWindows", field="engineering",
        doc="The engineering windows: calculations, electrical, safety, numbering, device renumber, net trace, selection sheet.",
        fields={"calculations": "calculations", "electrical": "electrical", "safety": "safety",
                "numbering": "numbering", "number_prompt": "number_prompt",
                "device_renumber": "device_renumber", "net_trace": "net_trace",
                "selection_sheet": "selection_sheet"},
    ),
    "pointer": dict(
        file="pointer", struct="PointerState", field="pointer",
        doc="The pointer and the place wheel: wheel, held keys, Space pan, pointer in the world, hover and canvas area.",
        fields={"wheel": "wheel", "place_hold": "place_hold", "place_latch": "place_latch",
                "space_down": "space_down", "space_pan": "space_pan", "pointer_world": "world",
                "last_pointer": "last", "hover_preview": "hover_preview", "canvas_area": "canvas_area"},
    ),
    "issues": dict(
        file="issues", struct="IssueState", field="issue_ui",
        doc="The issue pill and problem list: results, the check job, row layout, flash and waiving.",
        fields={"problems": "problems", "check_job": "check_job", "check_failed": "check_failed",
                "check_started": "check_started", "last_issue_total": "last_total",
                "pill_rect": "pill_rect", "outline_asked": "outline_asked", "job_pill_rect": "job_pill_rect",
                "issue_filter": "filter", "issue_row_heights": "row_heights",
                "issue_row_width": "row_width", "problem_at": "at", "problem_flash": "flash",
                "waiving": "waiving"},
    ),
    "exports": dict(
        file="exports", struct="ExportState", field="exports",
        doc="PDF export: the last export, sheet exports, workshop paper, options, print preview and folder.",
        fields={"last_export": "last", "sheet_exports": "sheets", "workshop_paper": "paper",
                "pdf_options": "pdf_options", "print_preview": "print_preview", "pdf_dir": "pdf_dir"},
    ),
    "plc": dict(
        file="plc", struct="PlcWindows", field="plc",
        doc="The PLC windows: renumber I/O, tag import, I/O list review, card form and overview.",
        fields={"renumber": "renumber", "plc_import": "import", "plc_list": "list",
                "plc_card": "card", "plc_overview": "overview"},
    ),
    "parts_ui": dict(
        file="parts_ui", struct="PartsWindows", field="parts_ui",
        doc="The parts windows: browser, picker catalog, bulk assign, auto assign, parts pass, pin offers and the parts table.",
        fields={"parts": "window", "part_catalog": "catalog", "parts_bulk": "bulk", "auto_assign": "auto_assign",
                "parts_pass": "pass", "last_part_by_class": "last_by_class", "pin_offer": "pin_offer",
                "company_pin_offer": "company_pin_offer", "parts_table": "table"},
    ),
    "navigation": dict(
        file="navigation", struct="Navigation", field="jump",
        doc="Jumping: the history, pending jumps and items, occurrences and the terminal proposals shown.",
        fields={"nav": "nav", "pending": "pending", "deferred_jump": "deferred", "pending_item": "item",
                "pending_items": "items", "occurrences": "occurrences", "proposal": "proposal",
                "proposal_revealed": "proposal_revealed"},
    ),
    "modes": dict(
        file="modes", struct="Modes", field="modes",
        doc="The modes that take over the window: bench, build, autopilot, commissioning and the designer.",
        fields={"bench": "bench", "build": "build", "autopilot": "autopilot", "commissioning": "commissioning",
                "designer": "designer"},
    ),
    "changes_ui": dict(
        file="changes_ui", struct="ChangesState", field="changes_ui",
        doc="The changes view and whether it was closed.",
        fields={"changes": "mode", "changes_closed": "closed"},
    ),
    "shell": dict(
        file="shell", struct="ShellWindows", field="shell",
        doc="The shell windows: preferences, shortcut sheet, icon gallery, page switcher, app menu and the Export or Import centre.",
        fields={"preferences": "preferences", "preferences_3d": "preferences_3d", "shortcuts": "shortcuts",
                "icon_gallery": "icon_gallery", "page_switcher": "page_switcher", "app_menu": "app_menu",
                "centre": "centre"},
    ),
    "interop": dict(
        file="interop", struct="InteropWindows", field="interop",
        doc="The import windows: AML, DXF report, DWG job, EPLAN import, parts and export, controller wizard, describe dialog.",
        fields={"aml_import": "aml", "dxf_report": "dxf", "dwg_job": "dwg_job", "eplan_import": "eplan_import",
                "eplan_parts": "eplan_parts", "eplan_parts_job": "eplan_parts_job", "eplan_export": "eplan_export",
                "eplan_export_last": "eplan_export_last", "eplan_guide": "eplan_guide",
                "controller_wizard": "controller_wizard", "describe": "describe"},
    ),
    "sheets": dict(
        file="sheets", struct="SheetWindows", field="sheet_windows",
        doc="The page form, sheet import, variant options, generate and place list windows.",
        fields={"page_form": "page_form", "sheet_import": "import", "sheet": "sheet", "options": "options",
                "generate": "generate", "place_list": "place_list"},
    ),
}
QUALIFY = {
    "egui::": "eframe::egui::", "PathBuf": "std::path::PathBuf", "Problem": "novo_checks::Problem",
    "AnyId": "novo_core::AnyId", "PageId": "novo_core::PageId", "Place": "novo_xref::Place",
    "Reference": "novo_xref::Reference", "Navigator": "novo_xref::Navigator", "Drawer": "crate::app::workbench::Drawer",
}
WAVE1 = ["macros", "revisions", "project", "sim_windows", "engineering", "pointer", "issues", "exports", "plc"]  # done (#2397)
ORDER = ["parts_ui", "navigation", "modes", "changes_ui", "shell", "interop", "sheets"]  # wave 2

def take_struct_fields(text, names):
    """Cut the field blocks (docs + decl) of `names` out of the Workbench struct; return (text, {name: block})."""
    start = text.index("pub(crate) struct Workbench {")
    end = text.index("\n}\n", start)
    lines = text[start:end].split("\n")
    out, blocks, i = [], {}, 0
    while i < len(lines):
        m = re.match(r"    pub\(super\) (\w+):", lines[i])
        if m and m.group(1) in names:
            j = len(out)
            while j > 0 and re.match(r"\s*(///|#\[)", out[j - 1]):
                j -= 1
            doc = out[j:]
            del out[j:]
            decl = [lines[i]]
            while not decl[-1].rstrip().endswith(","):
                i += 1
                decl.append(lines[i])
            blocks[m.group(1)] = (doc, decl)
        else:
            out.append(lines[i])
        i += 1
    return text[:start] + "\n".join(out) + text[end:], blocks

def take_default_inits(text, names):
    start = text.index("impl Default for Workbench {")
    end = text.index("\n}\n", start)
    lines = text[start:end].split("\n")
    out, inits, i = [], {}, 0
    while i < len(lines):
        m = re.match(r"            (\w+): ", lines[i])
        if m and m.group(1) in names:
            j = len(out)
            while j > 0 and re.match(r"\s*#\[", out[j - 1]):
                j -= 1
            attrs = out[j:]
            del out[j:]
            expr = [lines[i]]
            while not expr[-1].rstrip().endswith(","):
                i += 1
                expr.append(lines[i])
            inits[m.group(1)] = attrs + expr
        else:
            out.append(lines[i])
        i += 1
    return text[:start] + "\n".join(out) + text[end:], inits

global_n = [0]


def main(name):
    g = GROUPS[name]
    names = list(g["fields"])
    text = WB.read_text()
    text, blocks = take_struct_fields(text, names)
    text, inits = take_default_inits(text, names)
    assert set(blocks) == set(names) == set(inits), (set(blocks), set(inits))
    # the group field in Workbench, where the first moved field was
    text = text.replace("pub(crate) struct Workbench {\n",
        f"pub(crate) struct Workbench {{\n    /// {g['doc']}\n    pub(super) {g['field']}: {g['struct']},\n", 1)
    text = text.replace("        Workbench {\n", f"        Workbench {{\n            {g['field']}: Default::default(),\n", 1)
    text = text.replace("\nmod accessors;", f"\nmod {g['file']};\nmod accessors;", 1)
    text = text.replace("pub(crate) use command_table::app_runs;",
        f"pub(crate) use command_table::app_runs;\npub(crate) use {g['file']}::{g['struct']};", 1)
    WB.write_text(text)
    # the new file
    def last_expr(e):
        return " ".join(x.strip() for x in e if not x.strip().startswith("#[")).split(":", 1)[1].strip()
    trivial = all(last_expr(e) in ("None,", "Vec::new(),", "false,", "0,", "String::new(),") or last_expr(e).endswith("::default(),") or last_expr(e) == "Default::default()," for e in inits.values())
    body = [f"//! {g['doc']}", "", f"/// {g['doc']}"] + (["#[derive(Default)]"] if trivial else []) + [f"pub(crate) struct {g['struct']} {{"]
    for old, new in g["fields"].items():
        doc, decl = blocks[old]
        body += doc
        decl = [re.sub(rf"pub\(super\) {old}:", f"pub(in crate::app) {new}:", decl[0])] + decl[1:]
        body += decl
    body += ["}", ""]
    if not trivial:
        body += [f"impl Default for {g['struct']} {{", "    fn default() -> Self {", "        Self {"]
        for old, new in g["fields"].items():
            expr = [re.sub(rf"^            {old}:", f"            {new}:", x) for x in inits[old]]
            body += expr
        body += ["        }", "    }", "}", ""]
    out = "\n".join(body).replace("super::", "crate::app::")
    # names the Workbench file imports are written out in full, so the new file needs no `use` lines
    for short, full in QUALIFY.items():
        out = re.sub(rf"(?<![:\w]){short}\b", full, out)
    (SRC / f"app/workbench/{g['file']}.rs").write_text(out)
    # the uses
    pat = re.compile(r"(\bwb\s*)\.(" + "|".join(names) + r")\b(?!\s*\()")
    n = 0
    for p in SRC.rglob("*.rs"):
        if p == WB or p == SRC / f"app/workbench/{g['file']}.rs":
            s0 = p.read_text() if p != WB else text
        else:
            s0 = p.read_text()
        def sub(m):
            global_n[0] += 1
            return f"{m.group(1)}.{g['field']}.{g['fields'][m.group(2)]}"
        s1 = pat.sub(sub, s0)
        if s1 != s0 and p != WB:
            p.write_text(s1)
    print("rewrote", global_n[0], "uses")


if __name__ == "__main__":
    for name in (ORDER if sys.argv[1] == "all" else sys.argv[1:]):
        main(name)
    # single-name `use` lines of workbench.rs that nothing in it uses any more
    t = WB.read_text()
    code = lambda: "\n".join(l for l in t.split("\n") if not l.lstrip().startswith("//"))
    for m in re.finditer(r"^use [\w:]+::(\w+);\n", t, re.M):
        if len(re.findall(rf"(?<!::)\b{m.group(1)}\b", code())) == 1:
            t = t.replace(m.group(0), "", 1)
    def brace(m):
        items = [x.strip() for x in m.group(2).split(",") if x.strip()]
        keep = [x for x in items if len(re.findall(rf"(?<!::)\b{x}\b", code())) > 1]
        return f"use {m.group(1)}{{{', '.join(keep)}}};\n" if keep else ""
    t = re.sub(r"^use ([\w:]+::)\{([^{};]*)\};\n", brace, t, flags=re.M)
    for m in re.finditer(r"^use [\w:]+::(\w+);\n", t, re.M):
        if len(re.findall(rf"(?<!::)\b{m.group(1)}\b", code())) == 1:
            t = t.replace(m.group(0), "", 1)
    WB.write_text(t)
