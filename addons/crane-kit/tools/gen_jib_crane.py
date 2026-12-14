#!/usr/bin/env python3
"""Derives the jib crane examples (hoist + slewing) of the crane kit from the crane simulation spec.

The jib crane has no crab and no second travel: the bridge drive becomes the slew drive, the crab
drive and its radio block, relays, limits, cable and 3D axis are removed. What differs by design is
written below (devices, machine data, texts). Run from the repository root:
    python3 addons/crane-kit/tools/gen_jib_crane.py
Then regenerate the goldens: kopercad-cli example update-golden jib-crane (see README of the example).
"""
import json, re, shutil, tomllib
from pathlib import Path

EX = Path("addons/crane-kit/pack/data/examples")
SRC = EX / "crane-simulation"

DEV_REMOVE = {"Q22", "K22", "U22", "M22", "A3", "K26", "K27", "K28", "S23", "S24"}
CABLE_REMOVE = {"=CRN-W22"}
POT_REMOVE = {"24V.U22", "U22:FWD", "U22:REV", "U22:FAST"}


def tag_short(tag):
    return tag.split("-")[-1]


def blocks(text):
    """Splits a toml text into the header part and the [[...]] table blocks (sub tables stay with them)."""
    parts, cur, inside = [], [], None
    for line in text.splitlines(keepends=True):
        if inside is None and line.startswith("[["):
            parts.append("".join(cur))
            cur = []
        cur.append(line)
        for q in ("'" * 3, '"' * 3):
            n = line.count(q)
            if inside is None and n % 2 == 1:
                inside = q
            elif inside == q and n % 2 == 1:
                inside = None
    parts.append("".join(cur))
    return parts[0], parts[1:]


def profile_two(prof):
    """The 3-motion radio profile cut down to hoist and slew (the bridge control becomes the slew)."""
    head, rest = prof.split('"""\n', 1)
    body, tail = rest.rsplit('"""', 1)
    h, tabs = blocks(body)
    out = []
    for t in tabs:
        if "trolley" in t.lower():
            continue
        t = t.replace('id = "bridge"', 'id = "slew"').replace('label = "Bridge"', 'label = "Slew"')
        t = t.replace('control = "bridge"', 'control = "slew"')
        t = t.replace("BRIDGE_FWD", "SLEW_CW").replace("BRIDGE_BACK", "SLEW_CCW")
        out.append(t)
    return head + '"""\n' + h + "".join(out) + '"""' + tail


def walkthrough():
    w = json.loads((SRC / "walkthroughs" / "radio-drive.json").read_text())
    st = w["steps"]
    head, tail = st[:16], st[20:]  # up to the slow slew step; from the emergency-stop chain opening on
    op = lambda t, dev, pin, on, note=None: {"t": t, "do": "operate", "device": dev, **({"pin": pin} if pin else {}), "operated": on, **({"note": note} if note else {})}
    ex = lambda t, dev, on, note=None: {"t": t, "do": "expect", "check": {"what": "coil", "device": dev, "on": on}, **({"note": note} if note else {})}
    mid = [
        op(5.0, "-A2", "1", False),
        op(5.0, "-A2", "3", True, "slew counter-clockwise, slow step"),
        ex(5.5, "-K24", True, "slew counter-clockwise relay"),
        ex(5.5, "-K23", False, "slew clockwise stays out (interlock)"),
        op(6.0, "-A2", "3", False),
        op(6.0, "-A2", "2", True, "slew clockwise, fast step (the receiver closes the fast output only)"),
        op(6.0, "-A2", "1", True),
        ex(6.5, "-K25", True, "fast relay"),
        op(7.0, "-FLD-S21".replace("-FLD", ""), None, True, "clockwise end limit reached"),
        ex(7.5, "-K25", False, "the end limit drops the fast step"),
        ex(7.5, "-K23", True, "the slow step is still allowed past the limit"),
        op(8.0, "-S21", None, False),
        op(8.0, "-A2", "2", False),
        op(8.0, "-A2", "1", False),
        op(8.5, "-A2", "3", True, "slew counter-clockwise, slow step"),
        ex(9.0, "-K24", True),
    ]
    for x in tail:
        x["t"] = round(x["t"] + 4.0, 3)
        if x.get("check", {}).get("device") == "-K27":
            x["check"]["device"] = "-K24"
    w["steps"] = head[:13] + [op(4.0, "-A2", "1", True, "slew clockwise, slow step"), ex(4.5, "-K23", True, "slew clockwise relay"), ex(4.5, "-K24", False, "slew counter-clockwise stays out (interlock)")] + mid + tail
    w["name"] = "Radio: reset, main on, hoist up, slew both ways, end limit, emergency stops, phase failure"
    w["description"] = ("The radio closes the emergency-stop chain and main contacts: the main contactor pulls in. Hoist up pulls in the drawn "
        "relays and contactors, the slew answers its own receiver outputs in both directions, the end limit drops the fast step only, and releasing "
        "the emergency-stop chain drops everything. The phase monitoring relay (a cog) and the two-channel safety relay (a cog) behave as in the crane cabinet.")
    return w


def keep_block(b):
    m = re.match(r'\[\[(\w+)\]\]', b)
    kind = m.group(1)
    t = re.search(r'(?m)^tag = "([^"]+)"', b)
    if kind in ("device", "cable_part", "cable") and t:
        if kind == "device":
            return tag_short(t.group(1)) not in DEV_REMOVE
        return t.group(1) not in CABLE_REMOVE
    if kind == "potential":
        n = re.search(r'(?m)^name = "([^"]+)"', b).group(1)
        return n not in POT_REMOVE
    return True


def main():
    out = EX / "jib-crane"
    readme = (out / "README.md").read_text() if (out / "README.md").exists() else None
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)

    # --- drawing and wiring: drop the crab, then every wire and element it leaves loose
    draw = tomllib.loads((SRC / "drawing.toml").read_text())
    wire = tomllib.loads((SRC / "wiring.toml").read_text())
    els = draw["element"]
    drop = set()
    for e in els:
        tg = e.get("tag")
        if tg and tag_short(tg) in DEV_REMOVE:
            drop.add(e["id"])
        if e["kind"] == "terminal" and e["name"].startswith("22"):
            drop.add(e["id"])
        if e["kind"] == "terminal" and e["name"].startswith("U22"):
            drop.add(e["id"])
        if e["kind"] == "interruption" and e["name"].startswith("C."):
            drop.add(e["id"])
        if e["kind"] == "feed" and e["potential"] in POT_REMOVE:
            drop.add(e["id"])
    wires = wire["wire"]
    ref = lambda w: [w["from"].split(":")[0], w["to"].split(":")[0]]
    wires = [w for w in wires if not set(ref(w)) & drop]
    # loose feeds, junctions and interruptions (a connector that had wires and lost them all)
    changed = True
    while changed:
        changed = False
        used = {i for w in wires for i in ref(w)}
        for e in els:
            if e["id"] in drop or e["kind"] not in ("feed", "junction", "interruption"):
                continue
            if e["id"] not in used:
                drop.add(e["id"]); changed = True
        wires = [w for w in wires if not set(ref(w)) & drop]
    els = [e for e in els if e["id"] not in drop]

    # --- jib additions: slew brake block (copied from the hoist brake), slip ring, brake rung
    bk_ids = {"s185", "s186", "s188", "s192", "s196", "s202", "s204", "s208"}
    ren = {"=CRN+CAB-Q12": "=CRN+CAB-Q23", "=CRN+CAB-K16": "=CRN+CAB-K27",
           "=CRN+CAB-G2": "=CRN+CAB-G3", "=CRN+FLD-Y11": "=CRN+FLD-Y21"}
    allels = {e["id"]: e for e in draw["element"]}
    dx = -40.0
    new_els, new_wires = [], []
    for i in sorted(bk_ids):
        e = dict(allels[i])
        e["page"] = "3"
        e["id"] = "jb" + i
        e["at"] = [e["at"][0] + dx, e["at"][1]]
        if "tag" in e:
            e["tag"] = ren[e["tag"]]
        if e["kind"] == "terminal":
            e["strip"] = "=CRN+CAB-X2"
            e["name"] = "21" + e["name"]
        new_els.append(e)
    allw = wire["wire"]
    for x in allw:
        a, b = x["from"].split(":")[0], x["to"].split(":")[0]
        if a in bk_ids and b in bk_ids:
            y = dict(x)
            y["page"] = "3"
            y["from"] = "jb" + x["from"]
            y["to"] = "jb" + x["to"]
            if "via" in y:
                y["via"] = [[p[0] + dx, p[1]] for p in y["via"]]
            if y.get("cable") == "=CRN-W12":
                y["cable"] = "=CRN-W23"
            new_wires.append(y)
    # brake rung on page 5: E48 -> drive brake output R2 (a contact of the drive U21) -> brake contactor
    new_els += [
        {"kind": "interruption", "page": "5", "id": "jbr1", "name": "E48", "at": [250.0, 32.0], "leaves_down": True},
        {"kind": "symbol", "page": "5", "id": "jbr2", "symbol": "iec/contacts/no", "at": [250.0, 40.0], "tag": "=CRN+CAB-U21"},
        {"kind": "symbol", "page": "5", "id": "jbr3", "symbol": "iec/coils/contactor", "at": [250.0, 64.0], "tag": "=CRN+CAB-K27"},
        {"kind": "feed", "page": "5", "id": "jbr4", "potential": "0V48", "at": [250.0, 88.0]},
    ]
    new_wires += [
        {"page": "5", "from": "jbr1:1", "to": "jbr2:13", "mm2": 0.75},
        {"page": "5", "from": "jbr2:14", "to": "jbr3:A1", "mm2": 0.75},
        {"page": "5", "from": "jbr3:A2", "to": "jbr4:1", "mm2": 0.75, "via": [[250.0, 84.0], [258.0, 84.0], [258.0, 100.0], [250.0, 100.0]]},
    ]
    # slip ring on the slew column (strip -X5): the hoist motor and hoist brake cables pass through it
    ring = []
    for k, w in enumerate(list(wires)):
        if w.get("cable") not in ("=CRN-W11", "=CRN-W12") or w["page"] != "2":
            continue
        a = w["from"].split(":")[0]
        src = allels[a]
        x0, y0 = src["at"]
        y1 = y0 + (20.0 if w["cable"] == "=CRN-W11" else 20.0)
        rid = f"jsr{len(ring)}"
        ring.append({"kind": "terminal", "page": "2", "id": rid, "strip": "=CRN+FLD-X5", "name": src["name"], "symbol": "terminal_pe" if src["name"] == "PE" else "terminal", "at": [x0, y1]})
        w1 = {"page": "2", "from": w["from"], "to": rid + ":1", "mm2": w["mm2"], "cable": w["cable"]}
        w2 = dict(w)
        w2["from"] = rid + ":2"
        w2["cable"] = "=CRN-W13" if w["cable"] == "=CRN-W11" else "=CRN-W14"
        if "via" in w2 and w["cable"] == "=CRN-W12":
            w2["via"] = [list(p) for p in w2["via"]]
        wires.remove(w)
        wires += [w1, w2]
    new_els += ring
    els = els + new_els
    wires = wires + new_wires

    def dump_value(v):
        if isinstance(v, bool):
            return "true" if v else "false"
        if isinstance(v, str):
            return json.dumps(v, ensure_ascii=False)
        if isinstance(v, float):
            return repr(v)
        if isinstance(v, list):
            return "[" + ", ".join(dump_value(x) for x in v) + "]"
        return str(v)

    def table(name, d):
        return f"[[{name}]]\n" + "".join(f"{k} = {dump_value(v)}\n" for k, v in d.items()) + "\n"

    (out / "drawing.toml").write_text("".join(table("element", e) for e in els))
    cables = [c for c in wire["cable"] if c["tag"] not in CABLE_REMOVE]
    for c in cables:
        if c["tag"] == "=CRN-W21":
            c["description"] = "Slew motor cable, screened"
            c["length_m"] = 12.0
    cables += [
        {"tag": "=CRN-W13", "cores": ["1U", "1V", "1W", "2W", "2V", "2U", "GNYE"], "mm2": 2.5, "length_m": 6.0, "description": "Hoist motor cable on the jib, from the slip ring 7G2.5"},
        {"tag": "=CRN-W14", "cores": ["B1", "B2"], "mm2": 1.5, "length_m": 6.0, "description": "Hoist brake cable on the jib, from the slip ring 2x1.5"},
        {"tag": "=CRN-W23", "cores": ["B1", "B2"], "mm2": 1.5, "length_m": 8.0, "description": "Slew brake cable 2x1.5"},
    ]
    for c in cables:
        if c["tag"] == "=CRN-W11":
            c["description"] = "Hoist motor cable to the slip ring 7G2.5"
        if c["tag"] == "=CRN-W12":
            c["description"] = "Hoist brake cable to the slip ring 2x1.5"
    (out / "wiring.toml").write_text(
        "".join(table("wire", w) for w in wires) + "".join(table("cable", c) for c in cables)
    )

    # --- devices
    head, bl = blocks((SRC / "devices.toml").read_text())
    text = head + "".join(b for b in bl if keep_block(b))
    text = text.replace('"Bridge travel drive 3 kW"', '"Slew drive 3 kW"')
    text = text.replace('"Bridge travel motor 3 kW"', '"Slew motor 3 kW, geared to the slew ring"')
    text = text.replace('"Bridge drive protection"', '"Slew drive protection"')
    text = text.replace('"Bridge drive line contactor"', '"Slew drive line contactor"')
    text = text.replace('"Bridge back"', '"Slew counter-clockwise"').replace('"Bridge forward"', '"Slew clockwise"')
    text = text.replace('"Bridge fast"', '"Slew fast"')
    text = text.replace("Bridge forward end limit (drops the fast step)", "Slew clockwise end limit (drops the fast step)")
    text = text.replace("Bridge back end limit (drops the fast step)", "Slew counter-clockwise end limit (drops the fast step)")
    text = text.replace("Radio receiver output module: bridge travel", "Radio receiver output module: slew")
    # Slew machine data (rotational, read by novo_machine::travel_spec::slew_overlay): inertia of the
    # jib (600 kg, centre 3 m), hoist and trolley (400 kg at 5 m) and 1 t load at 6 m about the axis,
    # slew ring pitch radius 0.9 m, pinion pitch radius 0.09 m, gear 120 from the motor to the pinion.
    text = text.replace("trav_gear_ratio = 45.0", "slew_inertia_kgm2 = 51400.0\nslew_ring_radius_m = 0.9\nslew_friction_nm = 150.0\nslew_limit_cw_deg = 258.0\nslew_limit_ccw_deg = -258.0\ntrav_gear_ratio = 120.0\ntrav_accel_s = 6.0\ntrav_decel_s = 6.0\ntrav_driven_share = 1.0")
    text = re.sub(r"trav_limit_fwd_m = .*\n", "", text)
    text = re.sub(r"trav_limit_rev_m = .*\n", "", text)
    text = re.sub(r"trav_mass_kg = .*\n", "", text)
    text = text.replace("trav_wheel_radius_m = 0.125", "trav_wheel_radius_m = 0.09")
    text += """
[[device]]
tag = "=CRN+CAB-Q23"
description = "Slew brake supply breaker"
article = "MCB-2P-C6"

[[device]]
tag = "=CRN+CAB-K27"
description = "Slew brake contactor (follows the drive brake output R2)"
catalog = ["Siemens", "3RT2016-1AH02"]

[[device]]
tag = "=CRN+CAB-G3"
description = "Slew brake rectifier"
article = "RECT-BRAKE-400V"

[[device]]
tag = "=CRN+FLD-Y21"
description = "Slew holding brake"
article = "BRAKE-SPRING-180VDC"

[[cable_part]]
tag = "=CRN-W13"
article = "CABLE-7G1.5"

[[cable_part]]
tag = "=CRN-W14"
article = "CABLE-2X1.5"

[[cable_part]]
tag = "=CRN-W23"
article = "CABLE-2X1.5"
"""
    text = text.replace('trav_mains = "=CRN+CAB-K21"', 'trav_mains = "=CRN+CAB-K21"\ntrav_brake_relay = "=CRN+CAB-U21"\ntrav_brake_feed = "=CRN+CAB-K27"\ntrav_brake_switching = "dc"')
    text = text.replace("trav_wheel_radius_m = 0.09\n", "trav_wheel_radius_m = 0.09\ntrav_brake_torque_nm = 40.0\n")
    (out / "devices.toml").write_text(text)

    # --- example.toml: potentials, strips, texts, 3D setup, radio
    ex = (SRC / "example.toml").read_text()
    head, bl = blocks(ex)
    keep = []
    for b in bl:
        if b.startswith("[[potential]]") and not keep_block(b):
            continue
        keep.append(b)
    ex = head + "".join(keep)
    ex = ex.replace('id = "crane-simulation"', 'id = "jib-crane"')
    ex = ex.replace('name = "Overhead crane simulation (example)"', 'name = "Jib crane, hoist and slewing (example)"')
    ex = re.sub(r'(?m)^description = ".*"$', 'description = "Slewing jib crane you can run: a radio (Simulate > Controller panel) closes the contacts of two receiver blocks, the drawn relays and contactors answer, the two-speed hoist and the slewing drive move. Wall-mounted jib, 1 t at 6 m outreach, slewing about 260 degrees between two end limits, over six pages and a laid-out cabinet. 400 V / 10 kA supply, ratings and the machine data are planning values to replace with your own. A model of the wiring and the mechanics, not a safety function."', ex, count=1)
    ex = ex.replace('"Overhead crane cabinet"', '"Jib crane cabinet"')
    ex = re.sub(r'title = "Hoist: two-speed motor and brake"', 'title = "Hoist: two-speed motor and brake"', ex)
    ex = ex.replace('title = "Travel: bridge and crab drives"', 'title = "Slew: drive and motor"')
    ex = ex.replace('title = "Control 48 V: travel relays"', 'title = "Control 48 V: slew relays"')
    # strips: terminals left per strip are counted by the builder; blocks follow the drawing
    counts = {}
    for e in els:
        if e["kind"] == "terminal":
            counts[e["strip"]] = counts.get(e["strip"], 0) + 1
    ex = re.sub(r'(tag = "=CRN\+CAB-X2"\nblocks = )8', r"\g<1>6", ex)
    ex = ex.replace('[[strip]]\ntag = "=CRN+CAB-X3"', '[[strip]]\ntag = "=CRN+FLD-X5"\nblocks = 9\n\n[[strip]]\ntag = "=CRN+CAB-X3"')
    ex = re.sub(r'(tag = "=CRN\+CAB-X3"\nblocks = )6', r"\g<1>3", ex)
    # crane3d: the picture has no slew, only the hoist
    ex = re.sub(r'(?m)^"crane3d\.(bridge_axis|bridge_m|trolley_axis|trolley_m|span_m|runway_m|rail_m)" = .*\n', "", ex)
    ex = ex.replace('"crane3d.hook_start_m" = 3.0\n', '"crane3d.hook_start_m" = 3.0\n"crane3d.kind" = "jib"\n"crane3d.mast_m" = 6.0\n"crane3d.outreach_m" = 5.5\n"crane3d.reach_m" = 7.0\n"crane3d.slew_axis" = "=CRN+FLD-M21"\n"crane3d.slew_start_deg" = 0.0\n')
    # radio profile: two motions (hoist, slew)
    ex = ex.replace("generic-radio-3x2", "generic-radio-2x2").replace("Radio, 3 motions, 2-step", "Radio, hoist and slew, 2-step")
    ex = ex.replace('bridge = "off"\n', 'slew = "off"\n').replace('trolley = "off"\n', "")
    # bindings of the crab block and the trolley signals go
    ex_head, ex_blocks = blocks(ex)
    nb = []
    for b in ex_blocks:
        if b.startswith("[[addon_block]]"):
            # split the project text into its tables
            pre, rest = b.split("text = '''\n", 1)
            body, post = rest.split("\n'''", 1)
            _, tabs = blocks(body)
            t2 = []
            prof = ""
            for t in tabs:
                if "\n[profile]" in t:
                    t, prof = t.split("\n[profile]", 1)
                    prof = "\n[profile]" + prof
                if "TROLLEY" in t or "A3:" in t:
                    continue
                t2.append(t)
            t2.append(profile_two(prof))
            t2s = "".join(t2).replace("BRIDGE_FWD", "SLEW_CW").replace("BRIDGE_BACK", "SLEW_CCW")
            b = pre + "text = '''\n" + body.split("[[instance]]")[0] + t2s + "\n'''" + post
        nb.append(b)
    ex = ex_head + "".join(nb)
    (out / "example.toml").write_text(ex)
    if readme:
        (out / "README.md").write_text(readme)
    (out / "cabinet.toml").write_text((SRC / "cabinet.toml").read_text() + "auto_entries = true\n")
    (out / "walkthroughs").mkdir()
    (out / "walkthroughs" / "radio-drive.json").write_text(json.dumps(walkthrough(), indent=2) + "\n")
    print("elements", len(els), "wires", len(wires), "strips", counts)


if __name__ == "__main__":
    main()
