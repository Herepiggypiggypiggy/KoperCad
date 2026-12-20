#!/usr/bin/env python3
"""Writes the three-phase coil transformer (IEC) and the NFPA coil
transformers from the IEC coil files. Run from the repository root:
    python3 handoff/transformer-coils/gen_coils.py
NFPA (ANSI Y32.2) draws the iron core as two parallel lines between the
windings; the connection ids, order and roles equal the IEC file's."""
import re, pathlib

root = pathlib.Path("crates/novo-symbols/symbols")
PART = '  { role = "part", at = [-3, 28], align = "right" },\n'


def add_part(text):
    if 'role = "part"' in text:
        return text
    return re.sub(r'(  \{ role = "tag"[^\n]*\n)', lambda m: m.group(1) + PART, text, count=1)


# IEC: the part anchor on every coil file.
for f in (root / "iec/transformers").glob("transformer_1ph_coil*.toml"):
    f.write_text(add_part(f.read_text()))


def arcs(cx0, n, y, up):
    s, e = (180, 360) if up else (0, 180)
    return [f'  {{ kind = "arc", center = [{cx0 + 4 * i + 2}, {y}], r = 2, start = {s}, end = {e} }},\n' for i in range(n)]


def line(a, b, dashed=False):
    d = ', stroke = "dashed"' if dashed else ""
    return f'  {{ kind = "line", from = [{a[0]}, {a[1]}], to = [{b[0]}, {b[1]}]{d} }},\n'


# ---- IEC three-phase coil transformer
conn = ""
for i, ph in enumerate("UVW"):
    conn += f'  {{ id = "1{ph}", at = [{16 * i}, 0], dir = "up" }},\n'
for i, ph in enumerate("UVW"):
    conn += f'  {{ id = "2{ph}", at = [{16 * i}, 40], dir = "down" }},\n'


def three_phase(pack, core):
    g = ""
    for i in range(3):
        x = 16 * i
        g += line((x, 0), (x, 12)) + "".join(arcs(x, 3, 12, True))
        g += line((x, 40), (x, 28)) + "".join(arcs(x, 3, 28, False))
    if core:
        g += line((-2, 19.5), (46, 19.5)) + line((-2, 20.5), (46, 20.5))
    std = "IEC 60617" if pack == "iec" else "NFPA 79 / ANSI Y32.2"
    desc = ("Three-phase transformer drawn as coil windings, one per phase. "
            "Rename the pins to the terminal marks of the part.")
    kw = '["transformer", "3 phase", "power transformer", "coil", "windings"]'
    aliases = '["tr3coil"]'
    return f'''format = 1
id = "{pack}/transformers/transformer_3ph_coil"
name = "Three-phase transformer"
description = "{desc}"
standard = "{std}"
category = "transformers"
function = "transformer.3ph"
keywords = {kw}
aliases = {aliases}

connections = [
{conn}]

anchors = [
  {{ role = "tag", at = [-3, 20], align = "right" }},
  {{ role = "part", at = [-3, 28], align = "right" }},
]

graphics = [
{g}]

[behavior]
kind = "transformer"
ports = [["1U", "1V", "1W"], ["2U", "2V", "2W"]]
'''


(root / "iec/transformers/transformer_3ph_coil.toml").write_text(three_phase("iec", False))
(root / "nfpa/transformers/transformer_3ph_coil.toml").write_text(three_phase("nfpa", True))

# ---- NFPA single-phase coil variants from the IEC coil files
for f in sorted((root / "iec/transformers").glob("transformer_1ph_coil*.toml")):
    t = f.read_text()
    t = t.replace("iec/transformers", "nfpa/transformers").replace('standard = "IEC 60617"', 'standard = "NFPA 79 / ANSI Y32.2"')
    t = t.replace("Coil-style", "Coil-style (NFPA, with iron core)")
    shield = 'stroke = "dashed" }' in t
    core = (line((-2, 16.5), (18, 16.5)) + line((-2, 17.5), (18, 17.5))) if shield \
        else (line((-2, 19.5), (18, 19.5)) + line((-2, 20.5), (18, 20.5)))
    t = t.replace("]\n\n[behavior]", core + "]\n\n[behavior]", 1)
    # The core spans the widest winding of the file.
    xs = [int(m) for m in re.findall(r'center = \[(\d+), (?:12|28)\]', t)]
    if xs:
        right = max(xs) + 2 + 2
        t = t.replace("(18, ", f"({right}, ")
        t = t.replace(", 16.5], to = [18, 16.5]", f", 16.5], to = [{right}, 16.5]")
        t = t.replace(", 17.5], to = [18, 17.5]", f", 17.5], to = [{right}, 17.5]")
        t = t.replace(", 19.5], to = [18, 19.5]", f", 19.5], to = [{right}, 19.5]")
        t = t.replace(", 20.5], to = [18, 20.5]", f", 20.5], to = [{right}, 20.5]")
    (root / "nfpa/transformers" / f.name).write_text(t)
