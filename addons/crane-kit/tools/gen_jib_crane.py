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
    # Slew machine data: an equivalent linear model at the pitch circle of the slew ring (radius 1.0 m).
    text = text.replace("trav_gear_ratio = 45.0", "trav_gear_ratio = 150.0")
    text = text.replace("trav_limit_fwd_m = 15.0", "trav_limit_fwd_m = 4.5")
    text = text.replace("trav_limit_rev_m = -2.0", "trav_limit_rev_m = -4.5")
    text = text.replace("trav_mass_kg = 12000.0", "trav_mass_kg = 50000.0")
    text = text.replace("trav_wheel_radius_m = 0.125", "trav_wheel_radius_m = 0.1")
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
    ex = re.sub(r'(tag = "=CRN\+CAB-X2"\nblocks = )8', r"\g<1>4", ex)
    ex = re.sub(r'(tag = "=CRN\+CAB-X3"\nblocks = )6', r"\g<1>3", ex)
    # crane3d: the picture has no slew, only the hoist
    ex = re.sub(r'(?m)^"crane3d\.(bridge_axis|bridge_m|trolley_axis|trolley_m|span_m|runway_m|rail_m)" = .*\n', "", ex)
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
    (out / "cabinet.toml").write_text((SRC / "cabinet.toml").read_text())
    (out / "walkthroughs").mkdir()
    (out / "walkthroughs" / "radio-drive.json").write_text(json.dumps(walkthrough(), indent=2) + "\n")
    print("elements", len(els), "wires", len(wires), "strips", counts)


if __name__ == "__main__":
    main()
