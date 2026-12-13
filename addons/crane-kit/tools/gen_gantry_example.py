#!/usr/bin/env python3
"""Writes addons/crane-kit/pack/data/examples/gantry-crane/ from the crane-cabinet spec.

The gantry shares the radio, hoist, main contactor and emergency-stop chain of the crane cabinet
and differs in what a gantry is: long travel on two legs (one drive and motor per leg, one radio
command for both), a trolley, a wind monitor that drops long travel in a storm, and a skew switch
that does the same when the two legs run apart. This script saves typing the repeated leg; the
spec folder is the source. Run from the repository root:
    python3 addons/crane-kit/tools/gen_gantry_example.py
    kopercad-cli example update-golden gantry-crane
"""
import os
import re

KIT = "addons/crane-kit/pack/data/examples"
SRC = f"{KIT}/crane-cabinet"
OUT = f"{KIT}/gantry-crane"
DX = 300.0  # leg B column on page 3, relative to leg A


def read(name):
    return open(f"{SRC}/{name}").read().replace("\r\n", "\n")


def blocks(text, head):
    """Splits a spec file into its preamble and the text blocks that start with `head`."""
    parts = re.split(rf"(?m)^(?={re.escape(head)}\n)", text)
    return parts[0], parts[1:]


def field(block, key):
    m = re.search(rf'(?m)^{key} = "?([^"\n]*)"?$', block)
    return m.group(1) if m else None


def shift(block, dx):
    def f(m):
        return f"[{float(m.group(1)) + dx:.1f}, {m.group(2)}]"

    return re.sub(r"\[(-?[\d.]+), (-?[\d.]+)\]", f, block)


def leg(text):
    """Leg A's identifiers become leg B's."""
    for a, b in [("Q21", "Q23"), ("K21", "K29"), ("U21", "U23"), ("M21", "M23"), ("W21", "W23"),
                 ('"21', '"23'), ("21SH", "23SH")]:
        text = text.replace(a, b)
    return text


def main():
    os.makedirs(f"{OUT}/golden", exist_ok=True)
    os.makedirs(f"{OUT}/walkthroughs", exist_ok=True)

    # ---- drawing
    pre, els = blocks(read("drawing.toml"), "[[element]]")
    new = []
    page3_a = [e for e in els if field(e, "page") == "3" and float(re.search(r"at = \[([\d.]+),", e).group(1)) < 150]
    ids = {}
    for e in els:
        i = field(e, "id")
        if field(e, "page") == "5" and i in ("s502", "s503", "s505"):
            continue  # rebuilt below
        new.append(e)
    # leg B on page 3
    for e in page3_a:
        i = field(e, "id")
        b = leg(shift(e, DX)).replace(f'id = "{i}"', f'id = "L{i}"')
        ids[i] = f"L{i}"
        new.append(b)

    def el(**kw):
        keys = ["kind", "page", "id", "symbol", "strip", "name", "potential", "tag", "at"]
        lines = ["[[element]]"]
        for k in keys:
            if k in kw:
                v = kw[k]
                lines.append(f"{k} = [{v[0]:.1f}, {v[1]:.1f}]" if k == "at" else f'{k} = "{v}"')
        for k in ("leaves_down", "down", "pe"):
            if kw.get(k):
                lines.append(f"{k} = true")
        return "\n".join(lines) + "\n\n"

    # page 5: long travel contactors behind wind, skew and the two rail clamp sensors
    new.append(el(kind="interruption", page="5", id="s502", name="E48", at=(352.0, 32.0), leaves_down=True))
    new.append(el(kind="symbol", page="5", id="gw1", symbol="iec/contacts/no", at=(352.0, 40.0), tag="=GNT+CAB-K31"))
    new.append(el(kind="symbol", page="5", id="gsk", symbol="iec/sensors/proximity_nc", at=(352.0, 64.0), tag="=GNT+FLD-S31"))
    new.append(el(kind="symbol", page="5", id="gcl1", symbol="iec/sensors/proximity_nc", at=(352.0, 88.0), tag="=GNT+FLD-S32"))
    new.append(el(kind="symbol", page="5", id="gcl2", symbol="iec/sensors/proximity_nc", at=(352.0, 112.0), tag="=GNT+FLD-S33"))
    new.append(el(kind="junction", page="5", id="gj1", at=(352.0, 136.0)))
    new.append(el(kind="symbol", page="5", id="s503", symbol="iec/coils/contactor", at=(352.0, 144.0), tag="=GNT+CAB-K21"))
    new.append(el(kind="feed", page="5", id="s505", potential="0V48", at=(352.0, 168.0)))
    new.append(el(kind="symbol", page="5", id="gk29", symbol="iec/coils/contactor", at=(412.0, 144.0), tag="=GNT+CAB-K29"))
    new.append(el(kind="feed", page="5", id="gk29f", potential="0V48", at=(412.0, 168.0)))
    new.append(el(kind="interruption", page="5", id="glt", name="LT_OK", at=(330.0, 136.0)))
    # page 6: leg B takes the long-travel commands of leg A
    for n, (cmd, x) in enumerate([("FWD", 280.0), ("REV", 320.0), ("FAST", 360.0)]):
        new.append(el(kind="feed", page="6", id=f"gc{n}a", potential=f"U21:{cmd}", at=(x, 24.0)))
        new.append(el(kind="terminal", page="6", id=f"gc{n}t", strip="=GNT+CAB-X3", name=f"U23.{cmd}", symbol="terminal", at=(x, 64.0)))
    for n, cmd in enumerate(["FWD", "REV", "FAST"]):
        new.append(el(kind="feed", page="6", id=f"gc{n}b", potential=f"U21:{cmd}", at=(280.0 + 40.0 * n, 88.0), down=True))
    # page 7: wind monitor
    new.append(el(kind="feed", page="7", id="w1", potential="48V", at=(40.0, 20.0)))
    new.append(el(kind="terminal", page="7", id="w2", strip="=GNT+CAB-X4", name="B2.1", symbol="terminal", at=(40.0, 44.0)))
    new.append(el(kind="symbol", page="7", id="w3", symbol="iec/sensors/proximity_nc", at=(40.0, 70.0), tag="=GNT+FLD-B2"))
    new.append(el(kind="terminal", page="7", id="w4", strip="=GNT+CAB-X4", name="B2.2", symbol="terminal", at=(40.0, 100.0)))
    new.append(el(kind="symbol", page="7", id="w5", symbol="iec/coils/relay", at=(40.0, 126.0), tag="=GNT+CAB-K31"))
    new.append(el(kind="feed", page="7", id="w6", potential="0V48", at=(40.0, 152.0)))
    new.append(el(kind="feed", page="7", id="w7", potential="48V", at=(120.0, 20.0)))
    new.append(el(kind="symbol", page="7", id="w8", symbol="iec/contacts/nc", at=(120.0, 40.0), tag="=GNT+CAB-K31"))
    new.append(el(kind="symbol", page="7", id="w9", symbol="iec/signalling/lamp_red", at=(120.0, 72.0), tag="=GNT+CAB-H3"))
    new.append(el(kind="feed", page="7", id="w10", potential="0V48", at=(120.0, 100.0), down=True))
    new.append(el(kind="feed", page="7", id="w11", potential="48V", at=(200.0, 20.0)))
    new.append(el(kind="symbol", page="7", id="w12", symbol="iec/contacts/no", at=(200.0, 40.0), tag="=GNT+CAB-K31"))
    new.append(el(kind="symbol", page="7", id="w13", symbol="iec/signalling/lamp_green", at=(200.0, 72.0), tag="=GNT+CAB-H4"))
    new.append(el(kind="feed", page="7", id="w14", potential="0V48", at=(200.0, 100.0), down=True))
    # page 8: rail clamps (spring applied, released while the wind monitor is healthy) and cable reel
    new.append(el(kind="feed", page="8", id="c1", potential="48V", at=(200.0, 20.0)))
    new.append(el(kind="symbol", page="8", id="c2", symbol="iec/contacts/no", at=(200.0, 40.0), tag="=GNT+CAB-K31"))
    new.append(el(kind="junction", page="8", id="c3", at=(200.0, 76.0)))
    new.append(el(kind="symbol", page="8", id="c4", symbol="iec/coils/brake", at=(200.0, 88.0), tag="=GNT+FLD-Y31"))
    new.append(el(kind="feed", page="8", id="c5", potential="0V48", at=(200.0, 120.0)))
    new.append(el(kind="symbol", page="8", id="c6", symbol="iec/coils/brake", at=(260.0, 88.0), tag="=GNT+FLD-Y32"))
    new.append(el(kind="feed", page="8", id="c7", potential="0V48", at=(260.0, 120.0)))
    new.append(el(kind="interruption", page="8", id="r0", name="LT_OK", at=(340.0, 32.0), leaves_down=True))
    new.append(el(kind="symbol", page="8", id="r00", symbol="iec/coils/contactor", at=(340.0, 40.0), tag="=GNT+CAB-K41"))
    new.append(el(kind="feed", page="8", id="r01", potential="0V48", at=(340.0, 64.0)))
    for i, n in enumerate(["L1.1", "L2.1", "L3.1"]):
        new.append(el(kind="interruption", page="8", id=f"r{i + 1}", name=n, at=(40.0 + 8.0 * i, 32.0), leaves_down=True))
    new.append(el(kind="symbol", page="8", id="r4", symbol="iec/protection/motor_protection_breaker", at=(40.0, 48.0), tag="=GNT+CAB-Q41"))
    new.append(el(kind="symbol", page="8", id="r5", symbol="iec/contactors/main_3p", at=(40.0, 84.0), tag="=GNT+CAB-K41"))
    for i, n in enumerate(["41U", "41V", "41W"]):
        new.append(el(kind="terminal", page="8", id=f"r{6 + i}", strip="=GNT+CAB-X2", name=n, symbol="terminal", at=(40.0 + 16.0 * i, 140.0)))
    new.append(el(kind="terminal", page="8", id="r9", strip="=GNT+CAB-X2", name="41PE", symbol="terminal_pe", at=(88.0, 140.0)))
    new.append(el(kind="feed", page="8", id="r10", potential="PE", at=(88.0, 116.0), pe=True))
    new.append(el(kind="symbol", page="8", id="r11", symbol="iec/motors/motor_3ph", at=(40.0, 196.0), tag="=GNT+FLD-M41"))
    new.append(el(kind="junction", page="8", id="r12", at=(64.0, 178.0)))
    drawing = (pre + "".join(new)).replace("=CRN", "=GNT")
    open(f"{OUT}/drawing.toml", "w").write(drawing.rstrip("\n") + "\n")

    # ---- wiring
    pre, ws = blocks(read("wiring.toml"), "[[wire]]")
    new = []
    for w in ws:
        if field(w, "page") == "5" and field(w, "from") == "s502:1":
            continue
        if field(w, "page") == "5" and field(w, "from") == "s503:A2":
            continue
        new.append(w)
    for w in ws:
        if field(w, "page") != "3":
            continue
        fr, to = field(w, "from"), field(w, "to")
        if fr.split(":")[0] in ids or to.split(":")[0] in ids:
            b = leg(shift(w, DX))
            for old, nw in ids.items():
                b = re.sub(rf'"{old}([":])', rf'"{nw}\1', b)
            new.append(b)

    def wire(page, a, b, mm2=0.75, via=None):
        t = f'[[wire]]\npage = "{page}"\nfrom = "{a}"\nto = "{b}"\nmm2 = {mm2}\n'
        if via:
            t += "via = [" + ", ".join(f"[{x:.1f}, {y:.1f}]" for x, y in via) + "]\n"
        return t + "\n"

    new += [
        wire(5, "s502:1", "gw1:13"),
        wire(5, "gw1:14", "gsk:21"),
        wire(5, "gsk:22", "gcl1:21"),
        wire(5, "gcl1:22", "gcl2:21"),
        wire(5, "gcl2:22", "gj1"),
        wire(5, "gj1", "s503:A1"),
        wire(5, "gj1", "gk29:A1", via=[(412.0, 136.0)]),
        wire(5, "gj1", "glt:1"),
        wire(5, "s503:A2", "s505:1"),
        wire(5, "gk29:A2", "gk29f:1"),
    ]
    for n in range(3):
        new += [wire(6, f"gc{n}a:1", f"gc{n}t:1"), wire(6, f"gc{n}t:2", f"gc{n}b:1")]
    new += [
        wire(7, "w1:1", "w2:1"), wire(7, "w2:2", "w3:21"), wire(7, "w3:22", "w4:1"),
        wire(7, "w4:2", "w5:A1"), wire(7, "w5:A2", "w6:1"),
        wire(7, "w7:1", "w8:21"), wire(7, "w8:22", "w9:X1"), wire(7, "w9:X2", "w10:1"),
        wire(7, "w11:1", "w12:33"), wire(7, "w12:34", "w13:X1"), wire(7, "w13:X2", "w14:1"),
    ]
    new += [
        wire(8, "c1:1", "c2:43"), wire(8, "c2:44", "c3"), wire(8, "c3", "c4:A1"),
        wire(8, "c3", "c6:A1", via=[(260.0, 76.0)]), wire(8, "c4:A2", "c5:1"), wire(8, "c6:A2", "c7:1"),
        wire(8, "r0:1", "r00:A1"), wire(8, "r00:A2", "r01:1"),
        wire(8, "r1:1", "r4:1", 1.5), wire(8, "r2:1", "r4:3", 1.5), wire(8, "r3:1", "r4:5", 1.5),
        wire(8, "r4:2", "r5:1", 1.5), wire(8, "r4:4", "r5:3", 1.5), wire(8, "r4:6", "r5:5", 1.5),
        wire(8, "r5:2", "r6:1", 1.5), wire(8, "r5:4", "r7:1", 1.5, via=[(48.0, 130.0), (56.0, 130.0)]),
        wire(8, "r5:6", "r8:1", 1.5, via=[(56.0, 126.0), (72.0, 126.0)]),
        wire(8, "r10:1", "r9:1", 1.5),
    ]
    reel = [("r6:2", "r11:U1", None), ("r7:2", "r11:V1", [(48.0, 156.0)]), ("r8:2", "r11:W1", [(72.0, 160.0), (56.0, 160.0)]),
            ("r9:2", "r12", [(88.0, 164.0), (64.0, 164.0)])]
    for a, b, v in reel:
        t = wire(8, a, b, 1.5, via=v)
        new.append(t.replace("mm2 = 1.5\n", "mm2 = 1.5\n", 1).rstrip("\n") + '\ncable = "=CRN-W41"\n\n')
    new.append(wire(8, "r12", "r11:PE", 1.5))
    wiring = (pre + "".join(new)).replace("=CRN", "=GNT")
    wiring = wiring.replace("Bridge motor cable, screened", "Long travel leg A motor cable, screened")
    wiring = wiring.replace("Crab motor cable, screened", "Trolley motor cable, screened")
    wiring += '''
[[cable]]
tag = "=GNT-W41"
cores = ["U", "V", "W", "GNYE"]
mm2 = 1.5
length_m = 60.0
description = "Cable reel motor cable 4G1.5"

[[cable]]
tag = "=GNT-W23"
cores = ["U", "V", "W", "GNYE", "SH"]
mm2 = 1.5
length_m = 35.0
description = "Long travel leg B motor cable, screened"
shields = ["SH"]
'''
    open(f"{OUT}/wiring.toml", "w").write(wiring.rstrip("\n") + "\n")

    # ---- devices
    d = read("devices.toml")
    renames = [("Bridge drive protection", "Long travel leg A drive protection"),
               ("Bridge drive line contactor", "Long travel leg A drive line contactor"),
               ("Bridge travel drive 3 kW", "Long travel leg A drive 3 kW"),
               ("Bridge travel motor 3 kW", "Long travel leg A motor 3 kW"),
               ("Crab drive protection", "Trolley drive protection"),
               ("Crab drive line contactor", "Trolley drive line contactor"),
               ("Crab travel drive 3 kW", "Trolley travel drive 3 kW"),
               ("Crab travel motor 3 kW", "Trolley travel motor 3 kW"),
               ("Radio receiver output module: bridge travel", "Radio receiver output module: long travel (both legs)"),
               ("Radio receiver output module: crab travel", "Radio receiver output module: trolley travel"),
               ("Bridge back end limit", "Long travel back end limit"),
               ("Bridge forward end limit", "Long travel forward end limit"),
               ("Crab back end limit", "Trolley back end limit"),
               ("Crab forward end limit", "Trolley forward end limit"),
               ("Bridge back", "Long travel back"), ("Bridge forward", "Long travel forward"),
               ("Bridge fast", "Long travel fast"), ("Crab back", "Trolley back"),
               ("Crab forward", "Trolley forward"), ("Crab fast", "Trolley fast")]
    for a, b in renames:
        d = d.replace(a, b)
    d = d.replace("=CRN", "=GNT")
    d = d.replace('[[cable_part]]\ntag = "=GNT-W22"', '[[cable_part]]\ntag = "=GNT-W23"\narticle = "CABLE-4G1.5-SH"\n\n[[cable_part]]\ntag = "=GNT-W41"\narticle = "CABLE-4G1.5-SH"\n\n[[cable_part]]\ntag = "=GNT-W22"', 1)
    d += '''
[[device]]
tag = "=GNT+CAB-Q23"
description = "Long travel leg B drive protection"
catalog = ["Siemens", "3RV2011-1GA10"]


[[device]]
tag = "=GNT+CAB-K29"
description = "Long travel leg B drive line contactor"
catalog = ["Siemens", "3RT2016-1AH02"]


[[device]]
tag = "=GNT+CAB-U23"
description = "Long travel leg B drive 3 kW"
article = "VFD-3KW-400V"


[[device]]
tag = "=GNT+FLD-M23"
description = "Long travel leg B motor 3 kW"
article = "MOTOR-3KW-4P-IE3"

[device.props]
power_kw = 3.0


[[device]]
tag = "=GNT+FLD-S31"
description = "Skew switch (drops long travel when the legs run 30 mm apart, planning value, estimate)"
article = "LIMIT-ROT-1NC"


[[device]]
tag = "=GNT+FLD-B2"
description = "Wind speed switch on the girder (opens at the wind limit or on a broken cable)"
article = "WIND-SWITCH-1NC"


[[device]]
tag = "=GNT+CAB-K31"
description = "Wind relay (drops long travel at the wind limit)"
article = "RELAY-2CO-48VAC"


[[device]]
tag = "=GNT+CAB-H3"
description = "Wind limit lamp"
article = "LAMP-22-R-48VAC"


[[device]]
tag = "=GNT+CAB-H4"
description = "Wind monitor healthy lamp"
article = "LAMP-22-G-48VAC"


[[device]]
tag = "=GNT+FLD-Y31"
description = "Rail clamp leg A (spring applied, released by the coil)"
article = "RAIL-CLAMP-48VAC"


[[device]]
tag = "=GNT+FLD-Y32"
description = "Rail clamp leg B (spring applied, released by the coil)"
article = "RAIL-CLAMP-48VAC"


[[device]]
tag = "=GNT+FLD-S32"
description = "Rail clamp leg A sensor (opens when the clamp is applied)"
article = "LIMIT-ROT-1NC"


[[device]]
tag = "=GNT+FLD-S33"
description = "Rail clamp leg B sensor (opens when the clamp is applied)"
article = "LIMIT-ROT-1NC"


[[device]]
tag = "=GNT+CAB-Q41"
description = "Cable reel motor protection"
catalog = ["Siemens", "3RV2011-1GA10"]


[[device]]
tag = "=GNT+CAB-K41"
description = "Cable reel contactor (runs while long travel is allowed)"
catalog = ["Siemens", "3RT2016-1AH02"]


[[device]]
tag = "=GNT+FLD-M41"
description = "Cable reel torque motor 2.2 kW"
article = "MOTOR-REEL-2.2KW"

[device.props]
power_kw = 2.2
'''
    # new articles go before the first device
    art = '''[[article]]
id = "RAIL-CLAMP-48VAC"
description = "Rail clamp (storm anchor), spring applied, released by a 48 V AC coil"
size = [300.0, 200.0, 250.0]
loss_w = 0.0
generic = true
reason = "rail clamp: the starter catalogue has no crane rail clamps"

[article.props]
max_ambient_c = 60.0

[[article]]
id = "MOTOR-REEL-2.2KW"
description = "Cable reel torque motor 2.2 kW, 4 pole"
size = [200.0, 160.0, 280.0]
loss_w = 0.0
generic = true
reason = "cable reel drive: the starter catalogue has no torque motor for reels"

[article.props]
max_ambient_c = 40.0
rated_current_a = 5.0
rated_power_kw = 2.2

[[article]]
id = "WIND-SWITCH-1NC"
description = "Wind speed switch, cup anemometer with 1 NC contact, adjustable limit"
size = [120.0, 120.0, 180.0]
loss_w = 0.0
generic = true
reason = "wind monitor: the starter catalogue has no anemometer or wind switch"

[article.props]
max_ambient_c = 70.0

[[article]]
id = "LAMP-22-G-48VAC"
description = "Indicator lamp 22 mm, green, LED, 48 V AC"
size = [30.0, 30.0, 40.0]
loss_w = 0.5
generic = true
reason = "48 V AC lamp: the starter catalogue lamps are 24 V AC/DC"

[article.props]
max_ambient_c = 55.0

'''
    d = d.replace("[[device]]", art + "[[device]]", 1)
    open(f"{OUT}/devices.toml", "w").write(d.rstrip("\n") + "\n")

    # ---- example.toml
    e = read("example.toml")
    e = e.replace('id = "crane-cabinet"', 'id = "gantry-crane"')
    e = e.replace('name = "Overhead crane cabinet (example)"', 'name = "Gantry crane cabinet (example)"')
    e = re.sub(r'description = "[^"]*"', 'description = "Gantry crane control cabinet: 2-speed hoist with spring brake, a trolley and long travel on two legs (one frequency drive and motor per leg, one radio command for both), 48 V AC control, a radio receiver with two steps per motion, a wind monitor, a skew switch and two rail clamps that stop long travel, a cable reel, over eight pages and a laid-out cabinet. Ratings, parts without a maker and the 400 V / 10 kA supply are planning values to replace with your own. Illustration only: sizing, heat and simulation figures are estimates."', e, count=1)
    e = e.replace('plant = "=CRN"', 'plant = "=GNT"')
    e = e.replace("=CRN", "=GNT")
    e = e.replace('title = "Travel: bridge and crab drives"', 'title = "Travel: long travel legs A and B, trolley"')
    e = e.replace('title = "Control 48 V: travel relays"', 'title = "Control 48 V: long travel and trolley relays"')
    e = e.replace('[[page]]\nname = "6"\ntitle = "Drive commands"\nstructure = "=GNT+CAB"\n',
                  '[[page]]\nname = "6"\ntitle = "Drive commands"\nstructure = "=GNT+CAB"\n\n[[page]]\nname = "7"\ntitle = "Wind monitor"\nstructure = "=GNT+CAB"\n\n[[page]]\nname = "8"\ntitle = "Rail clamps and cable reel"\nstructure = "=GNT+CAB"\n')
    e = e.replace('tag = "=GNT+CAB-X2"\nblocks = 8', 'tag = "=GNT+CAB-X2"\nblocks = 17')
    e = e.replace('tag = "=GNT+CAB-X3"\nblocks = 6', 'tag = "=GNT+CAB-X3"\nblocks = 9')
    e = e.replace("[[strip]]\ntag = \"=GNT+CAB-X0\"", '[[strip]]\ntag = "=GNT+CAB-X4"\nblocks = 2\n\n[[strip]]\ntag = "=GNT+CAB-X0"', 1)
    e = e.replace("safety_function = []\n", "", 1)
    e = e.replace("[[potential]]", safety_functions() + "[[potential]]", 1)
    open(f"{OUT}/example.toml", "w").write(e)

    open(f"{OUT}/cabinet.toml", "w").write(read("cabinet.toml").rstrip("\n") + "\nauto_entries = true\n")
    walkthrough()


def safety_functions():
    """Functions of the crane kit's safety set, bound to this cabinet's devices, plus wind and skew.

    B10d and MTTFd values are planning figures (estimates), as the set's own starting values are."""

    def part(name, device, basis, value):
        return f'[[safety_function.blocks.channel{{ch}}]]\nname = "{name}"\ndevice = "{device}"\nbasis = "{basis}"\nvalue = {value}\n\n'

    def func(name, kind, sev, freq, avoid, cat, reset, blocks):
        t = (f'[[safety_function]]\nname = "{name}"\nseverity = "{sev}"\nfrequency = "{freq}"\navoidance = "{avoid}"\n'
             f'days = 220.0\nhours = 16.0\ncycle_s = 600.0\nroute = "pl"\nkind = "{kind}"\nstop_category = {cat}\n' +
             (f"stop_delay_s = 2.0\n" if cat == 1 else "") + f'reset = "{reset}"\nrestart_on_reset = false\nlatching = true\n\n')
        for role, bname, category, dc, ch1, ch2 in blocks:
            t += f'[[safety_function.blocks]]\nrole = "{role}"\nname = "{bname}"\ncategory = "{category}"\ndc_percent = {dc}\nccf = 65\n'
            if not ch2:
                t += "channel2 = []\n"
            t += "\n"
            for ch, parts in ((1, ch1), (2, ch2)):
                for pt in parts:
                    t += part(*pt).replace("{ch}", str(ch))
        return t

    b10 = lambda n, d, v: (n, d, "b10d", v)
    mt = lambda n, d, v: (n, d, "mttfd", v)
    out = func("Emergency stop", "estop", "S2", "F1", "P2", 0, "manual", [
        ("sensor", "Emergency stop buttons", "4", 99.0, [b10("Emergency stop", "=GNT+CAB-S0", 100000.0)], [b10("Emergency stop", "=GNT+CAB-S0", 100000.0)]),
        ("logic", "Safety relay", "4", 99.0, [mt("Safety relay", "=GNT+CAB-K1", 100.0)], [mt("Safety relay", "=GNT+CAB-K1", 100.0)]),
        ("actuator", "Main and motion contactors", "3", 90.0, [b10("Main contactor", "=GNT+CAB-K0", 1300000.0)], [b10("Main contactor", "=GNT+CAB-K0", 1300000.0)]),
    ])
    out += func("Travel end limit", "protective", "S2", "F1", "P1", 1, "manual", [
        ("sensor", "Travel end limit switch", "3", 60.0, [b10("Long travel end limit forward", "=GNT+FLD-S21", 1000000.0)], [b10("Long travel end limit back", "=GNT+FLD-S22", 1000000.0)]),
        ("logic", "Travel relays", "3", 90.0, [b10("Forward relay", "=GNT+CAB-K23", 10000000.0)], [b10("Back relay", "=GNT+CAB-K24", 10000000.0)]),
        ("actuator", "Travel contactors", "3", 90.0, [b10("Leg A contactor", "=GNT+CAB-K21", 1300000.0)], [b10("Leg B contactor", "=GNT+CAB-K29", 1300000.0)]),
    ])
    out += func("Radio loss", "protective", "S2", "F2", "P1", 0, "auto", [
        ("sensor", "Radio receiver safety output", "3", 90.0, [mt("Radio receiver", "=GNT+CAB-A1", 50.0)], [mt("Radio receiver", "=GNT+CAB-A1", 50.0)]),
        ("logic", "Safety relay", "3", 90.0, [mt("Safety relay", "=GNT+CAB-K1", 100.0)], [mt("Safety relay", "=GNT+CAB-K1", 100.0)]),
        ("actuator", "Motion contactors", "3", 90.0, [b10("Main contactor", "=GNT+CAB-K0", 1300000.0)], [b10("Main contactor", "=GNT+CAB-K0", 1300000.0)]),
    ])
    out += func("Wind and skew stop (long travel, not in the kit set)", "protective", "S2", "F1", "P1", 0, "auto", [
        ("sensor", "Wind switch and skew switch", "3", 60.0, [b10("Wind switch", "=GNT+FLD-B2", 1000000.0)], [b10("Skew switch", "=GNT+FLD-S31", 1000000.0)]),
        ("logic", "Wind relay", "3", 90.0, [b10("Wind relay", "=GNT+CAB-K31", 10000000.0)], [b10("Wind relay", "=GNT+CAB-K31", 10000000.0)]),
        ("actuator", "Leg contactors", "3", 90.0, [b10("Leg A contactor", "=GNT+CAB-K21", 1300000.0)], [b10("Leg B contactor", "=GNT+CAB-K29", 1300000.0)]),
    ])
    return out


def walkthrough():
    import json

    w = json.loads(read("walkthroughs/radio-drive.json"))
    text = json.dumps(w)
    for a, b in [("bridge", "long travel"), ("crab", "trolley")]:
        text = text.replace(a, b)
    w = json.loads(text)
    w["name"] = "Radio: reset, main on, hoist, long travel on two legs, trolley, wind and skew trips, emergency stops, phase failure"
    w["description"] = (
        w["description"]
        + " Then long travel forward pulls in both leg contactors; the wind switch opening drops both legs"
        " and lights the wind limit lamp while the trolley and the hoist keep running; the skew switch drops"
        " the legs the same way."
    )

    def coil(d, on):
        return {"what": "coil", "device": d, "on": on}

    def lamp(d, lit):
        return {"what": "lamp", "device": d, "lit": lit}

    clock = [w["steps"][-1]["t"]]

    def tick(dt):
        clock[0] += dt
        return clock[0]

    def op(d, on, note=None):
        s = {"t": tick(1.0), "do": "operate", "device": d, "operated": on}
        if note:
            s["note"] = note
        return s

    def ex(c, note=None):
        s = {"t": tick(0.5), "do": "expect", "check": c}
        if note:
            s["note"] = note
        return s

    def radio(pin, on, note=None):
        s = op("-A2", on, note)
        s["pin"] = pin
        return s

    w["steps"] += [
        radio("1", True, "long travel forward, slow step"),
        ex(coil("-K21", True), "leg A line contactor in"),
        ex(coil("-K29", True), "leg B line contactor in"),
        ex(lamp("-H4", True), "wind monitor healthy"),
        op("-B2", True, "wind limit reached: the wind switch opens"),
        ex(coil("-K31", False), "wind relay drops"),
        ex(coil("-K21", False), "leg A out"),
        ex(coil("-K29", False), "leg B out"),
        ex(coil("-K22", True), "the trolley is not stopped by wind"),
        ex(lamp("-H3", True), "wind limit lamp"),
        ex(lamp("-H4", False)),
        op("-B2", False, "wind drops"),
        ex(coil("-K21", True), "both legs back in"),
        ex(coil("-K29", True)),
        ex(lamp("-H3", False)),
        op("-S31", True, "skew switch opens: the legs run apart"),
        ex(coil("-K21", False)),
        ex(coil("-K29", False)),
        ex(coil("-K31", True), "wind relay stays in"),
        op("-S31", False, "legs squared and reset"),
        ex(coil("-K21", True)),
        ex(coil("-K29", True)),
        ex(coil("-Y31", True), "rail clamp leg A released"),
        ex(coil("-Y32", True), "rail clamp leg B released"),
        ex(coil("-K41", True), "cable reel runs with long travel"),
        op("-B2", True, "storm: the wind switch opens again"),
        ex(coil("-Y31", False), "rail clamps close (spring applied)"),
        ex(coil("-Y32", False)),
        ex(coil("-K41", False), "cable reel stops"),
        op("-B2", False),
        op("-S32", True, "clamp A reports applied: long travel blocked"),
        ex(coil("-K21", False)),
        ex(coil("-K29", False)),
        op("-S32", False),
        radio("1", False),
    ]
    json.dump(w, open(f"{OUT}/walkthroughs/radio-drive.json", "w"), indent=2)
    open(f"{OUT}/walkthroughs/radio-drive.json", "a").write("\n")


if __name__ == "__main__":
    main()
