#!/usr/bin/env python3
"""Writes a feeder-based example (ventilation unit, water treatment plant) into examples/<id>/.

Usage: python3 scripts/examples/gen_feeder_plant.py <preset> [out-dir]

The output is ordinary spec data (see docs/examples/BUILDING.md); the folder is what ships, this script
only saves typing. Edit the generated files by hand if you prefer, but regenerate before changing a preset.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import feeders as F
from specgen import Spec

HERE = os.path.dirname(os.path.abspath(__file__))

CABINET = """free_space = 0.2
duct_allowance = 0.2
ambient_max_c = 35.0
inside_max_c = 40.0
front_clearance_mm = 1000.0
auto_entries = true
"""

# Group: (count, kind, name, mpcb, contactor, motor, cable, drive, motor mm2, cable length m)
DOL22 = lambda n, name, l: (n, "dol", name, "mpcb_5", "k_4kw", "m_22", "cable_4g15", None, 1.5, l)
DOL4 = lambda n, name, l: (n, "dol", name, "mpcb_10", "k_4kw", "m_4", "cable_4g15", None, 1.5, l)
VFD22 = lambda n, name, l: (n, "vfd", name, "mpcb_5", "k_4kw", "m_22", "cable_4g15s", "vfd_22", 1.5, l)
SD11 = lambda n, name, l: (n, "stardelta", name, "mpcb25", "k25", "m_11", "cable_7g6", None, 6.0, l)
VFD75 = lambda n, name, l: (n, "vfd", name, "mpcb25", "k25", "m_75", "cable_5g4s", "vfd_75", 6.0, l)

# Feeder sections that share a safety area: its control supply is switched by that area's safety relay chain
AREA = {"+CAB2": 1, "+CAB3": 2, "+CAB4": 3, "+CAB5": 3, "+CAB6": 4, "+CAB7": 4, "+CAB8": 4, "+CAB9": 4}
AREA_TITLE = {1: "raw water pumps", 2: "process pumps", 3: "blower halls", 4: "mixers, conveyors and utilities"}

PRESETS = {
    "ventilation-unit": dict(
        name="Ventilation unit (example)", plant="=VNT", ik_ka=10.0, switch="SD-3P-40A", switch_a=40,
        supply_mm2=10.0, supply_cable="CABLE-5G10",
        description="Air handling unit for a workshop: 40 A incoming switch, 24 V DC control, a supply fan on a frequency "
        "drive and an extract fan direct-on-line, one emergency stop, a laid-out cabinet with heat and parts list. Maker "
        "parts are from the starter catalogue; parts marked generic have planning values only. The 400 V / 10 kA supply, "
        "ratings and cable lengths are planning values to replace with your own. Illustration only, not a verified design.",
        groups=[VFD22(1, "Supply fan", 18.0), DOL22(1, "Extract fan", 22.0)], power_per_page=1),
    "water-treatment-plant": dict(
        name="Water treatment plant (example)", plant="=WTP", ik_ka=10.0, switch="SD-3P-63A", switch_a=63,
        supply_mm2=16.0, supply_cable="CABLE-5G16",
        description="Water treatment plant: 63 A incoming switch, 24 V DC control, six motor feeders (two direct-on-line "
        "transfer pumps, one direct-on-line dosing mixer, two process pumps and one blower on frequency drives with screened "
        "motor cables), one emergency stop per bay of three feeders, a laid-out cabinet with heat and parts list. Maker parts "
        "are from the starter catalogue; parts marked generic have planning values only. The 400 V / 10 kA supply, ratings "
        "and cable lengths are planning values to replace with your own. Illustration only, not a verified design.",
        groups=[DOL22(2, "Transfer pump", 30.0), DOL4(1, "Dosing mixer", 20.0), VFD22(2, "Process pump", 35.0),
                VFD75(1, "Blower", 45.0)]),
    "production-hall-mcc": dict(
        name="Production hall MCC (example)", plant="=PHM", ik_ka=25.0, switch="SD-3P-125A", switch_a=125,
        supply_mm2=35.0, supply_cable="CABLE-5G35",
        description="Production hall motor control centre in one enclosure: 125 A incoming switch, 24 V DC control, 21 motor "
        "feeders (11 direct-on-line, 10 on frequency drives with screened motor cables), one emergency stop per bay of three "
        "feeders, seven power pages and seven control pages, a laid-out cabinet with heat and parts list. Maker parts are from "
        "the starter catalogue; parts marked generic have planning values only. The 400 V / 25 kA supply, ratings and cable "
        "lengths are planning values to replace with your own. Illustration only, not a verified design.",
        psu=("Generic", "GEN-PSU-24V20A"), cabinet={"duct_allowance": 0.3, "front_clearance_mm": 1800.0},
        groups=[DOL22(7, "Conveyor", 30.0), DOL4(4, "Extraction fan", 40.0), VFD22(6, "Process pump", 35.0),
                VFD75(4, "Blower", 45.0)]),
    "process-site": dict(
        name="Process site (example)", plant="=PRS", ik_ka=50.0, switch="SD-3P-400A", switch_a=400,
        supply_mm2=120.0, supply_cable="CABLE-5G120",
        description="A whole process site in one cabinet lineup: an incoming section with the 400 A main switch and the 24 V "
        "supply, and seven feeder sections of eight motors (four in each blower hall) and a ninth section of three 11 kW compressors on star-delta starters, 51 motors in all, and a PLC section (CPU, 16 running-feedback inputs, 8 field inputs, 8 outputs, 4 analog inputs) and a safety relay section (one two-channel emergency stop chain per plant area, a manual reset and two redundant contactors that drop the area's control supply) (raw water and process pumps and blowers on "
        "frequency drives with screened motor cables, mixers, conveyors and fans direct-on-line). Each section is its own "
        "enclosure (+CAB1 to +CAB11), sized from its parts, heat-checked and given its own cable entries and busbar; one "
        "emergency stop per bay of three feeders drops the control circuits of that bay. Maker parts are from the starter "
        "catalogue; parts marked generic have planning values only. The 400 V / 50 kA supply, ratings and cable lengths "
        "are planning values to replace with your own. Illustration, not a safety design.",
        psu=("Generic", "GEN-PSU-24V20A"), cabinet={"duct_allowance": 0.3, "front_clearance_mm": 1800.0},
        sections=[("+CAB2", "Raw water pumps", [VFD22(8, "Raw water pump", 48.0)]),
                  ("+CAB3", "Process pumps", [VFD22(8, "Process pump", 36.0)]),
                  ("+CAB4", "Blowers hall A", [VFD75(4, "Blower", 28.0)]),
                  ("+CAB5", "Blowers hall B", [VFD75(4, "Blower", 28.0)]),
                  ("+CAB6", "Mixers and scrapers", [DOL4(8, "Mixer", 40.0)]),
                  ("+CAB7", "Conveyors", [DOL22(8, "Conveyor", 52.0)]),
                  ("+CAB8", "Fans and utilities", [DOL4(4, "Extraction fan", 32.0), DOL22(4, "Utility drive", 24.0)]),
                  ("+CAB9", "Large motors, star-delta", [SD11(3, "Compressor", 26.0)]),
                  ("+CAB10", "PLC and I/O", "plc"),
                  ("+CAB11", "Safety relays", "safety")]),
}


def feeders_title(what, first, count):
    """"Power: feeders 11 to 13", or "Power: feeder 11" when the page holds one."""
    return f"{what}: feeder {first}" if count == 1 else f"{what}: feeders {first} to {first + count - 1}"


def main(preset, out):
    p = PRESETS[preset]
    if "sections" in p:
        return main_sections(preset, out)
    s = Spec(preset, p["name"], p["description"], p["plant"], ik_ka=p["ik_ka"])
    s.article("SD-3P-40A", "Switch-disconnector 3 pole, 40 A, lockable handle", (54, 90, 70), 6.0,
              {"max_ambient_c": 60.0, "poles": 3.0, "rated_current_a": 40.0})
    s.article("SD-3P-63A", "Switch-disconnector 3 pole, 63 A, lockable handle", (54, 90, 70), 9.0,
              {"max_ambient_c": 60.0, "poles": 3.0, "rated_current_a": 63.0})
    s.article("MCB-2P-C6", "Miniature circuit breaker 2 pole, C 6 A, 10 kA", (36, 90, 70), 3.0,
              {"max_ambient_c": 60.0, "poles": 2.0, "rated_current_a": 6.0})
    s.article("SD-3P-125A", "Switch-disconnector 3 pole, 125 A, lockable handle", (90, 150, 100), 25.0,
              {"max_ambient_c": 60.0, "poles": 3.0, "rated_current_a": 125.0})
    s.article("CABLE-5G35", "Power cable 5G35 mm\u00b2", (0, 0, 0), 0.0)
    s.article("CABLE-5G10", "Power cable 5G10 mm²", (0, 0, 0), 0.0)
    s.article("CABLE-5G16", "Power cable 5G16 mm²", (0, 0, 0), 0.0)
    F.planning_articles(s)

    x0s = s.strip(0)
    s.strips[x0s] = 5
    x1 = s.strip(1)
    page = s.page("Incoming supply and 24 V")
    s.blocks.append(dict(kind="supply", page=page, strip=x0s, mm2=p["supply_mm2"]))
    s.device(s.tag("Q0"), f"Main switch {p['switch_a']} A", article=p["switch"])
    s.device(s.tag("Q10"), "Control supply breaker", article="MCB-2P-C6")
    s.device(s.tag("G1"), "24 V DC power supply", catalog=p.get("psu", ("Phoenix Contact", "2904601")))
    s.cable_parts.append((f"{s.plant}-W0", p["supply_cable"], None))  # the supply block draws the cable itself

    feeders = []
    for count, kind, name, mp, kont, motor, cab, drive, mm2m, length in p["groups"]:
        for i in range(count):
            feeders.append((kind, f"{name} {i + 1}" if count > 1 else name, mp, kont, motor, cab, drive, mm2m,
                            length))
    cabs = {"cable_4g15": ("catalog", F.CAT["cable_4g15"]), "cable_4g15s": ("article", "CABLE-4G1.5-SCREENED"),
            "cable_5g4s": ("article", "CABLE-4G6-SCREENED")}

    per = p.get("power_per_page", 3)
    for chunk in range(0, len(feeders), per):  # power pages
        group = feeders[chunk:chunk + per]
        page = s.page(feeders_title("Power", chunk + 11, len(group)))
        for j, (kind, name, mp, kont, motor, cab, drive, mm2m, length) in enumerate(group):
            n = chunk + j + 11  # tags from 11: Q0, Q10 and G1 belong to the supply page
            mm2_in = 2.5 if mm2m < 4 else 6.0
            cable, cores, shields = F._pe_and_power(s, page, 40.0 + 110.0 * j, n, x1, kind, mm2_in, mm2m, None)
            ck, cv = cabs[cab]
            s.cable(cable, cores, mm2m, length, f"{name} motor cable", article=cv if ck == "article" else None,
                    catalog=cv if ck == "catalog" else None, shields=shields)
            if mp == "mpcb25":
                s.device(s.tag(f"Q{n}"), f"{name} motor protection", article="MPCB-20-25A")
                s.device(s.tag(f"K{n}"), f"{name} contactor", article="CONT-3P-25A-24VDC")
                if drive:
                    s.device(s.tag(f"U{n}"), f"{name} frequency drive", catalog=F.CAT[drive])
                s.device(f"{s.plant}+FLD-M{n}", name, catalog=F.CAT[motor])
                for t, d, key in ((f"S{n}1", "stop", "stop"), (f"S{n}2", "start", "start"),
                                  (f"H{n}", "running", "lamp")):
                    s.device(s.tag(t), f"{name} {d}", catalog=F.CAT[key])
            else:
                F.feeder_devices(s, n, kind, mp, kont, motor, cab, drive, name)

    for chunk in range(0, len(feeders), 3):  # control pages: one emergency stop per page
        group = feeders[chunk:chunk + 3]
        page = s.page(feeders_title("Control", chunk + 11, len(group)))
        zone = f"S0{chunk // 3 + 1}"
        s.device(s.tag(zone), f"Emergency stop bay {chunk // 3 + 1}", article="ESTOP-22MM-2NC")
        for j, f in enumerate(group):
            n = chunk + j + 11
            c = F.control_column(s, page, 40.0 + 110.0 * j, n, j == 0, zone, f[1])
            F.wire_control(s, page, c, ("11", "12") if j == 0 else (f"{j + 1}1", f"{j + 1}2"))

    cab = CABINET
    for k, v in p.get("cabinet", {}).items():
        cab = "".join(f"{k} = {v}\n" if l.startswith(k + " ") else l + "\n" for l in cab.splitlines())
    s.write(out, cab, open(os.path.join(HERE, "readme", preset + ".md"), encoding="utf-8").read())
    write_walkthrough(out, feeders)


def main_sections(preset, out):
    """A lineup: +CAB1 takes the incoming supply, every other section holds feeders of its own."""
    p = PRESETS[preset]
    s = Spec(preset, p["name"], p["description"], p["plant"], cabinet="+CAB1", ik_ka=p["ik_ka"])
    s.article("SD-3P-400A", "Switch-disconnector 3 pole, 400 A, lockable handle", (180, 260, 140), 60.0,
              {"max_ambient_c": 60.0, "poles": 3.0, "rated_current_a": 400.0})
    s.article("MCB-2P-C6", "Miniature circuit breaker 2 pole, C 6 A, 10 kA", (36, 90, 70), 3.0,
              {"max_ambient_c": 60.0, "poles": 2.0, "rated_current_a": 6.0})
    s.article("CABLE-5G120", "Power cable 5G120 mm\u00b2", (0, 0, 0), 0.0)
    F.planning_articles(s)
    x0s = s.strip(0)
    s.strips[x0s] = 5
    page = s.page("Incoming supply and 24 V")
    s.blocks.append(dict(kind="supply", page=page, strip=x0s, mm2=p["supply_mm2"]))
    s.device(s.tag("Q0"), f"Main switch {p['switch_a']} A", article=p["switch"])
    s.device(s.tag("Q10"), "Control supply breaker", article="MCB-2P-C6")
    s.device(s.tag("G1"), "24 V DC power supply", catalog=p["psu"])
    s.cable_parts.append((f"{s.plant}-W0", p["supply_cable"], None))
    cabs = {"cable_4g15": ("catalog", F.CAT["cable_4g15"]), "cable_4g15s": ("article", "CABLE-4G1.5-SCREENED"),
            "cable_5g4s": ("article", "CABLE-4G6-SCREENED"), "cable_7g6": ("article", "CABLE-7G6")}
    n = 11
    bay = 0
    sd = []
    ktags = []  # line contactors of the drive feeders, for the PLC running feedback
    feeders = []
    sections = []
    for loc, title, groups in p["sections"]:
        s.cur = s.plant + loc
        sections.append((loc, title))
        if groups == "safety":
            for area in (1, 2, 3, 4):
                F.safety_area(s, area, AREA_TITLE[area])
            # The cog (relay model and its program text) is kept in crates/novo-examples/src/lineup (the Rust generator embeds it); the crane example
            # that it was first copied from moved into the crane kit.
            s.properties["cog:safety-relay-2ch.cog.toml"] = open(os.path.join(HERE, "..", "..", "crates", "novo-examples", "src", "lineup", "safety-relay-2ch.cog.toml"), encoding="utf-8").read()
            s.properties["cog:safety-relay-2ch.cog.toml:st"] = open(os.path.join(HERE, "..", "..", "crates", "novo-examples", "src", "lineup", "safety-relay-2ch.cog.st"), encoding="utf-8").read()
            continue
        if groups == "plc":
            F.plc_articles(s)
            F.plc_section(s, ktags[:16])
            continue
        x1 = s.strip(1)
        pot = f"AREA{AREA[loc]}.24V"
        mine = []
        for count, kind, name, mp, kont, motor, cab, drive, mm2m, length in groups:
            for i in range(count):
                mine.append((kind, f"{name} {i + 1}", mp, kont, motor, cab, drive, mm2m, length))
        pages = []  # a star-delta starter takes a power page and a control page of its own
        for f, k in zip(mine, range(len(mine))):
            if f[0] == "stardelta" or not pages or pages[-1][0][0] == "stardelta" or len(pages[-1]) == 3:
                pages.append([])
            pages[-1].append((f, k))
        for pi, group in enumerate(pages):
            page = s.page(f"{title}: power {pi + 1}")
            for j, (f, k) in enumerate(group):
                kind, name, mp, kont, motor, cab, drive, mm2m, length = f
                m = n + k
                if kind == "vfd":
                    ktags.append((s.tag(f"K{m}"), name))
                mm2_in = 2.5 if mm2m < 4 else 6.0
                if kind == "stardelta":
                    cable, cores, shields = F.star_delta_power(s, page, 40.0, m, x1, mm2m)
                    s.cable(cable, cores, mm2m, length, f"{name} motor cable", article="CABLE-7G6", shields=shields)
                    F.star_delta_devices(s, m, name)
                    continue
                cable, cores, shields = F._pe_and_power(s, page, 40.0 + 110.0 * j, m, x1, kind, mm2_in, mm2m, None)
                ck, cv = cabs[cab]
                s.cable(cable, cores, mm2m, length, f"{name} motor cable", article=cv if ck == "article" else None,
                        catalog=cv if ck == "catalog" else None, shields=shields)
                if mp == "mpcb25":
                    s.device(s.tag(f"Q{m}"), f"{name} motor protection", article="MPCB-20-25A")
                    s.device(s.tag(f"K{m}"), f"{name} contactor", article="CONT-3P-25A-24VDC")
                    if drive:
                        s.device(s.tag(f"U{m}"), f"{name} frequency drive", catalog=F.CAT[drive])
                    s.device(f"{s.plant}+FLD-M{m}", name, catalog=F.CAT[motor])
                    for tg, d, key in ((f"S{m}1", "stop", "stop"), (f"S{m}2", "start", "start"),
                                       (f"H{m}", "running", "lamp")):
                        s.device(s.tag(tg), f"{name} {d}", catalog=F.CAT[key])
                else:
                    F.feeder_devices(s, m, kind, mp, kont, motor, cab, drive, name)
        for pi, group in enumerate(pages):
            page = s.page(f"{title}: control {pi + 1}")
            bay += 1
            zone = f"S0{bay}" if bay < 10 else f"S{bay}"
            s.device(s.tag(zone), f"Emergency stop bay {bay}", article="ESTOP-22MM-2NC")
            for j, (f, k) in enumerate(group):
                if f[0] == "stardelta":
                    F.star_delta_control(s, page, 40.0, n + k, zone, f[1], pot)
                    sd.append((n + k, zone, f[1]))
                    continue
                c = F.control_column(s, page, 40.0 + 110.0 * j, n + k, j == 0, zone, f[1], pot)
                F.wire_control(s, page, c, ("11", "12") if j == 0 else (f"{j + 1}1", f"{j + 1}2"))
        n += len(mine)
        feeders += mine
    cab = CABINET
    for k, v in p.get("cabinet", {}).items():
        cab = "".join(f"{k} = {v}\n" if l.startswith(k + " ") else l + "\n" for l in cab.splitlines())
    for loc, title in sections:
        cab += f'\n[[section]]\nlocation = "{loc}"\ndescription = "{title}"\nauto_entries = true\n'
        if title not in ("PLC and I/O", "Safety relays"):
            cab += "busbar_a = 250.0\n"
    s.write(out, cab, open(os.path.join(HERE, "readme", preset + ".md"), encoding="utf-8").read())
    write_walkthrough(out, feeders)
    if sd:
        write_star_delta_walkthrough(out, sd[0])
    if any(g == "safety" for _, _, g in p["sections"]):
        write_safety_walkthrough(out, feeders)


def write_star_delta_walkthrough(out, sd):
    """The first star-delta starter: mains and star pull in, the timer changes over to delta, the bay emergency stop drops it."""
    import json
    n, zone, name = sd
    chk = lambda t, dev, on, note=None: dict(
        t=t, do="expect", check={"what": "coil", "device": dev, "on": on}, **({"note": note} if note else {}))
    op = lambda t, dev, on, note=None: dict(t=t, do="operate", device=dev, operated=on, **({"note": note} if note else {}))
    steps = [
        op(0.2, "-S54", True, "RESET of the safety relay of the area (mixers, conveyors, utilities)"), op(0.4, "-S54", False),
        chk(0.5, f"-K{n}", False, "everything is off at rest"),
        op(1.0, f"-S{n}2", True, f"{name} START"), op(1.2, f"-S{n}2", False),
        chk(1.5, f"-K{n}", True, "mains contactor in"),
        chk(1.5, f"-K{n}1", True, "star contactor in"),
        chk(1.5, f"-K{n}2", False, "delta waits for the timer"),
        chk(40.0, f"-K{n}1", False, "after the timer the star contactor drops"),
        chk(40.0, f"-K{n}2", True, "and the delta contactor pulls in"),
        chk(40.0, f"-K{n}", True),
        op(41.0, f"-{zone}", True, "emergency stop of the bay"),
        chk(41.5, f"-K{n}", False), chk(41.5, f"-K{n}2", False),
    ]
    doc = dict(format=1, name="Star-delta start",
               description=f"The star-delta starter of {name} pulls in its mains and star contactors, changes over to delta after "
                           "the timer, and the bay emergency stop drops it.", tail=0.5, steps=steps)
    with open(os.path.join(out, "walkthroughs", "star-delta.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(doc, f, indent=2)
        f.write("\n")


def write_safety_walkthrough(out, feeders):
    """Area 1: no start without the reset, the emergency stop of the chain drops the area supply and needs a new reset."""
    import json
    chk = lambda t, what, dev, key, val, note=None: dict(
        t=t, do="expect", check={"what": what, "device": dev, key: val}, **({"note": note} if note else {}))
    op = lambda t, dev, on, note=None: dict(t=t, do="operate", device=dev, operated=on, **({"note": note} if note else {}))
    steps = [
        op(0.5, "-S112", True, "START without a reset"), op(0.7, "-S112", False),
        chk(1.0, "coil", "-K11", "on", False, "the area supply is dead: nothing starts before the safety relay is reset"),
        chk(1.0, "coil", "-K91", "on", False),
        op(1.5, "-S51", True, "RESET"), op(1.7, "-S51", False),
        chk(2.0, "coil", "-K91", "on", True, "the relay is active: both safety contactors pull in"),
        chk(2.0, "coil", "-K92", "on", True),
        op(2.5, "-S112", True, f"{feeders[0][1]} START"), op(2.7, "-S112", False),
        chk(3.0, "coil", "-K11", "on", True, "the feeder runs on the area supply"),
        op(3.5, "-S41", True, "emergency stop 1 of the chain"),
        chk(4.0, "coil", "-K91", "on", False, "the relay drops both safety contactors"),
        chk(4.0, "coil", "-K92", "on", False),
        chk(4.0, "coil", "-K11", "on", False, "and the area supply with them"),
        op(4.5, "-S41", False, "emergency stop released"),
        chk(5.0, "coil", "-K91", "on", False, "releasing it does not close the chain: a reset is needed"),
    ]
    doc = dict(format=1, name="Safety relay chain",
               description="The safety relay of the raw water area needs a reset before the area supply is live; an emergency stop "
                           "of the chain drops both safety contactors and the area supply, and releasing it needs a new reset.",
               tail=0.5, steps=steps)
    with open(os.path.join(out, "walkthroughs", "safety-chain.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(doc, f, indent=2)
        f.write("\n")


def write_walkthrough(out, feeders):
    """A walk-through the example gate runs in the simulation: start, seal-in, stop and bay emergency stop."""
    import json
    first, second = 11, 12  # both in bay 1
    chk = lambda t, what, dev, key, val, note=None: dict(
        t=t, do="expect", check={"what": what, "device": dev, key: val}, **({"note": note} if note else {}))
    op = lambda t, dev, on, note=None: dict(t=t, do="operate", device=dev, operated=on, **({"note": note} if note else {}))
    steps = [
        op(0.2, "-S51", True, "RESET of the raw water safety relay (area 1)"), op(0.4, "-S51", False),
        chk(0.5, "coil", f"-K{first}", "on", False, "everything is off at rest"),
        op(1.0, f"-S{first}2", True, f"{feeders[0][1]} START"), op(1.2, f"-S{first}2", False),
        chk(1.5, "coil", f"-K{first}", "on", True, "sealed in after the button is released"),
        chk(1.5, "lamp", f"-H{first}", "lit", True),
        chk(1.5, "coil", f"-K{second}", "on", False, "the other feeder stays off"),
        op(2.0, f"-S{second}2", True, f"{feeders[1][1]} START"), op(2.2, f"-S{second}2", False),
        chk(2.5, "coil", f"-K{second}", "on", True),
        op(3.0, f"-S{first}1", True, f"{feeders[0][1]} STOP"), op(3.2, f"-S{first}1", False),
        chk(3.5, "coil", f"-K{first}", "on", False),
        chk(3.5, "lamp", f"-H{first}", "lit", False),
        chk(3.5, "coil", f"-K{second}", "on", True, "the other feeder keeps running"),
        op(4.0, "-S01", True, "emergency stop of bay 1"),
        chk(4.5, "coil", f"-K{second}", "on", False, "the emergency stop drops the bay"),
        chk(4.5, "lamp", f"-H{second}", "lit", False),
    ]
    doc = dict(format=1, name="Start, stop and emergency stop",
               description="A feeder starts on its START button, seals in and stops on its STOP button; the bay emergency "
                           "stop drops every feeder of the bay.", tail=0.5, steps=steps)
    os.makedirs(os.path.join(out, "walkthroughs"), exist_ok=True)
    with open(os.path.join(out, "walkthroughs", "start-stop.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(doc, f, indent=2)
        f.write("\n")


if __name__ == "__main__":
    preset = sys.argv[1]
    main(preset, sys.argv[2] if len(sys.argv) > 2 else os.path.join(HERE, "..", "..", "examples", preset))
