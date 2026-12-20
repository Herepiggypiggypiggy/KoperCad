#!/usr/bin/env python3
"""Writes the crane kit example `two-crane-runway` (two overhead cranes on one runway with
anti-collision) from the kit's own `crane-cabinet` spec folder.

    python3 addons/crane-kit/tools/gen_two_crane_runway.py

Each crane is the crane-cabinet cabinet (six pages, own enclosure +CAB1 / +CAB2, field devices
+FLD1 / +FLD2, own 48 V control, own interruption-point names `C1.*` / `C2.*`; the runway supply
L1 L2 L3 PE is shared) plus one page of anti-collision: a distance unit on the bridge end with two
fail-safe relay outputs (closed = clear), a slow-down zone relay -K91 and a stop zone relay -K92 that
cut the travel direction towards the other crane (crane 1 forward, crane 2 backward). Standard
library only; the output is the committed spec folder, this script is how it was made.
"""
import os
import re
import tomllib

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "../pack/data/examples/crane-cabinet")
OUT = os.path.join(HERE, "../pack/data/examples/two-crane-runway")
SHARED = {"L1", "L2", "L3", "PE"}


def q(s):
    return '"' + str(s).replace("\\", "\\\\").replace('"', '\\"') + '"'


def val(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, (int, float)):
        return repr(float(v)) if isinstance(v, float) else str(v)
    if isinstance(v, str):
        return q(v)
    if isinstance(v, list):
        return "[" + ", ".join(val(x) for x in v) + "]"
    raise TypeError(v)


def table(name, d, array=True):
    out = [f"[[{name}]]" if array else f"[{name}]"]
    sub = {}
    for k, v in d.items():
        if isinstance(v, dict):
            sub[k] = v
        else:
            out.append(f"{k} = {val(v)}")
    for k, v in sub.items():
        out.append(f"[{name}.{k}]")
        out += [f"{kk if re.fullmatch(r'[A-Za-z0-9_-]+', kk) else q(kk)} = {val(vv)}" for kk, vv in v.items()]
    return "\n".join(out) + "\n"


def load(name):
    with open(os.path.join(SRC, name), "rb") as f:
        return tomllib.load(f)


def tags(s, c):
    return s.replace("+CAB-", f"+CAB{c}-").replace("+FLD-", f"+FLD{c}-")


def net(s, c):
    """Potential or interruption-point name of crane c."""
    if s in SHARED:
        return s
    if s.startswith("="):
        return tags(s, c)
    return f"C{c}.{s}"


def cable(t, c):
    n = t.split("-W")[1]
    return f"=CRN-W{c}{n:0>2}"


def eid(i, c):
    return f"c{c}_{i}"


def clone(c, ex, dr, wr, dv, page_base):
    """The crane-cabinet of crane `c` as pieces of the new spec."""
    pages, pot, strips = [], [], []
    for p in ex["page"]:
        pages.append(dict(name=str(int(p["name"]) + page_base),
                          title=f"Crane {c}: {p['title']}", structure=p["structure"] + str(c)))
    for p in ex["potential"]:
        if p["name"] not in SHARED:
            pot.append(dict(name=net(p["name"], c), kind=p["kind"]))
    for s in ex["strip"]:
        strips.append(dict(tag=tags(s["tag"], c), blocks=s["blocks"]))
    els = []
    for e in dr["element"]:
        e = dict(e)
        e["id"] = eid(e["id"], c)
        e["page"] = str(int(e["page"]) + page_base)
        if "tag" in e:
            e["tag"] = tags(e["tag"], c)
        if "strip" in e:
            e["strip"] = tags(e["strip"], c)
        if "potential" in e:
            e["potential"] = net(e["potential"], c)
        if e["kind"] == "interruption":
            e["name"] = net(e["name"], c)
        els.append(e)
    wires = []
    for w in wr["wire"]:
        w = dict(w)
        w["page"] = str(int(w["page"]) + page_base)
        for k in ("from", "to"):
            i, _, pin = w[k].partition(":")
            w[k] = eid(i, c) + (":" + pin if pin else "")
        if "cable" in w:
            w["cable"] = cable(w["cable"], c)
        wires.append(w)
    cables = []
    for k in wr["cable"]:
        k = dict(k)
        k["tag"] = cable(k["tag"], c)
        cables.append(k)
    devs = []
    for d in dv["device"]:
        d = dict(d)
        d["tag"] = tags(d["tag"], c)
        devs.append(d)
    cps = []
    for cp in dv["cable_part"]:
        cp = dict(cp)
        cp["tag"] = cable(cp["tag"], c)
        cps.append(cp)
    return pages, pot, strips, els, wires, cables, devs, cps


def rename_interruption(els, c, page, old, new):
    """The producer end of a net moves to `new`; the chain of the anti-collision page puts a
    contact between `new` and `old`."""
    hits = [e for e in els if e["kind"] == "interruption" and e["page"] == page
            and e["name"] == net(old, c) and not e.get("leaves_down")]
    assert len(hits) == 1, (old, hits)
    hits[0]["name"] = net(new, c)


def anti_collision(c, page, dirn, els, wires, cables, devs, cps, pots, strips, pages):
    """The anti-collision page of crane c. `dirn` is "FW" (towards the crane further along the
    runway, crane 1) or "BK" (crane 2)."""
    P = str(page)
    cab, fld = f"=CRN+CAB{c}", f"=CRN+FLD{c}"
    x4 = f"{cab}-X4"
    pages.append(dict(name=P, title=f"Crane {c}: Anti-collision, {'forward' if dirn == 'FW' else 'backward'} stops",
                      structure=cab))
    strips.append(dict(tag=x4, blocks=4))
    cab_w = f"=CRN-W{c}30"
    n = [0]

    def add(kind, **kw):
        n[0] += 1
        i = f"c{c}_ac{n[0]}"
        els.append(dict(kind=kind, page=P, id=i, **kw))
        return i

    def wire(a, b, mm2=0.75, via=None, cable=None):
        w = dict(page=P, **{"from": a}, to=b, mm2=mm2)
        if via:
            w["via"] = via
        if cable:
            w["cable"] = cable
        wires.append(w)

    # supply of the unit and the two outputs, through the strip X4 and the cable to the bridge end
    ip = add("interruption", name=net("E48", c), at=[40.0, 40.0], leaves_down=True)
    t_com = add("terminal", strip=x4, name="COM", symbol="terminal", at=[40.0, 56.0])
    b2 = add("symbol", symbol="iec/controllers/outputs_6", at=[20.0, 96.0], tag=f"{fld}-B2")
    wire(f"{ip}:1", f"{t_com}:1")
    wire(f"{t_com}:2", f"{b2}:COM", cable=cab_w)
    t1 = add("terminal", strip=x4, name="Z1", symbol="terminal", at=[20.0, 140.0])
    t2 = add("terminal", strip=x4, name="Z2", symbol="terminal", at=[48.0, 140.0])
    t3 = add("terminal", strip=x4, name="Z3", symbol="terminal", at=[76.0, 140.0])
    wire(f"{b2}:1", f"{t1}:1", cable=cab_w)
    wire(f"{b2}:2", f"{t2}:1", via=[[28.0, 128.0], [48.0, 128.0]], cable=cab_w)
    wire(f"{b2}:3", f"{t3}:1", via=[[36.0, 132.0], [76.0, 132.0]], cable=cab_w)
    k91 = add("symbol", symbol="iec/coils/relay", at=[20.0, 160.0], tag=f"{cab}-K91")
    k92 = add("symbol", symbol="iec/coils/relay", at=[48.0, 160.0], tag=f"{cab}-K92")
    k93 = add("symbol", symbol="iec/coils/relay", at=[76.0, 160.0], tag=f"{cab}-K93")
    wire(f"{t1}:2", f"{k91}:A1")
    wire(f"{t2}:2", f"{k92}:A1")
    wire(f"{t3}:2", f"{k93}:A1")
    for k, x in ((k91, 20.0), (k92, 48.0), (k93, 76.0)):
        f = add("feed", potential=net("0V48", c), at=[x, 184.0])
        wire(f"{k}:A2", f"{f}:1", via=[[x, 180.0], [x + 8, 180.0], [x + 8, 196.0], [x, 196.0]])

    # chains in the 48 V paths of the travel direction towards the other crane
    def chain(x, source, contacts, sink):
        i0 = add("interruption", name=net(source, c), at=[x, 32.0], leaves_down=True)
        prev, y = f"{i0}:1", 40.0
        for tag in contacts:
            s = add("symbol", symbol="iec/contacts/no", at=[x, y], tag=tag)
            wire(prev, f"{s}:#0")
            prev, y = f"{s}:#1", y + 24.0
        o = add("interruption", name=net(sink, c), at=[x, y])
        wire(prev, f"{o}:1")

    chain(130.0, f"B.{dirn}1.RX", [f"{cab}-K92", f"{cab}-K93"], f"B.{dirn}1")
    chain(170.0, f"B.{dirn}2.RX", [f"{cab}-K92", f"{cab}-K93", f"{cab}-K91"], f"B.{dirn}2")
    # lamp: the slow-down zone relay dropped (also while the stop zone is on)
    il = add("interruption", name=net("E48", c), at=[230.0, 32.0], leaves_down=True)
    nc = add("symbol", symbol="iec/contacts/nc", at=[230.0, 40.0], tag=f"{cab}-K91")
    lamp = add("symbol", symbol="iec/signalling/lamp_amber", at=[230.0, 64.0], tag=f"{cab}-H3")
    f = add("feed", potential=net("0V48", c), at=[230.0, 80.0])
    wire(f"{il}:1", f"{nc}:#0")
    wire(f"{nc}:#1", f"{lamp}:X1")
    wire(f"{lamp}:X2", f"{f}:1", via=[[230.0, 76.0], [238.0, 76.0], [238.0, 92.0], [230.0, 92.0]])

    devs += [
        dict(tag=f"{fld}-B2", description=f"Crane {c} anti-collision unit: distance to the other crane, three fail-safe relay outputs (closed = clear)",
             article="ACOL-UNIT-48VAC"),
        dict(tag=f"{cab}-K91", description="Anti-collision zone 1 relay (slow down)", article="RELAY-2CO-48VAC"),
        dict(tag=f"{cab}-K92", description="Anti-collision zone 2 relay, channel A (stop)", article="RELAY-2CO-48VAC"),
        dict(tag=f"{cab}-K93", description="Anti-collision zone 2 relay, channel B (stop)", article="RELAY-2CO-48VAC"),
        dict(tag=f"{cab}-H3", description="Anti-collision lamp (other crane in zone 1)", article="LAMP-22-A-48VAC"),
    ]
    cables.append(dict(tag=cab_w, cores=["COM", "Z1", "Z2", "Z3"], mm2=0.75, length_m=6.0,
                       description="Anti-collision unit cable 4x0.75"))
    cps.append(dict(tag=cab_w, article="CABLE-4X0.75"))


CRANE3D = {
    "crane3d.runway_m": 24.0,
    "crane3d.span_m": 12.0,
    "crane3d.rail_m": 8.0,
    "crane3d.hook_start_m": 3.0,
    "crane3d.load": True,
    "crane3d.bridge_m": 3.0,
    "crane3d.trolley_m": 6.0,
    "crane3d.bridge_axis": "=CRN+FLD1-M21",
    "crane3d.trolley_axis": "=CRN+FLD1-M22",
    "crane3d.unit.slow": "=CRN+CAB1-K91",
    "crane3d.unit.stop": "=CRN+CAB1-K92,=CRN+CAB1-K93",
    "crane3d.second": True,
    "crane3d.second.bridge_m": 21.0,
    "crane3d.second.trolley_m": 6.0,
    "crane3d.second.follow": 0,
    "crane3d.second.bridge_axis": "=CRN+FLD2-M21",
    "crane3d.second.trolley_axis": "=CRN+FLD2-M22",
    "crane3d.second.unit.slow": "=CRN+CAB2-K91",
    "crane3d.second.unit.stop": "=CRN+CAB2-K92,=CRN+CAB2-K93",
    "crane3d.zone_slow_m": 3.0,
    "crane3d.zone_stop_m": 1.0,
}


def main():
    ex, dr, wr, dv = load("example.toml"), load("drawing.toml"), load("wiring.toml"), load("devices.toml")
    pages, pots, strips, els, wires, cables, devs, cps = [], [], [], [], [], [], [], []
    for c in (1, 2):
        base = 0 if c == 1 else 7
        pg, pt, st, el, wi, cb, de, cp = clone(c, ex, dr, wr, dv, base)
        # the receiver contacts of the direction towards the other crane now end on `.RX` nets
        d = "FW" if c == 1 else "BK"
        pg5 = str(5 + base)
        rename_interruption(el, c, pg5, f"B.{d}1", f"B.{d}1.RX")
        rename_interruption(el, c, pg5, f"B.{d}2", f"B.{d}2.RX")
        for nm in (f"B.{d}1.RX", f"B.{d}2.RX"):
            pt.append(dict(name=net(nm, c), kind="signal"))
        for nm in (f"B.{d}1", f"B.{d}2"):
            pass
        pages += pg; pots += pt; strips += st; els += el; wires += wi; cables += cb; devs += de; cps += cp
        anti_collision(c, 7 + base, d, els, wires, cables, devs, cps, pots, strips, pages)
    arts = list(dv["article"])
    arts += [
        dict(id="ACOL-UNIT-48VAC", description="Anti-collision distance unit with laser sensor head, 48 V AC supply, three relay outputs",
             size=[120.0, 90.0, 70.0], loss_w=4.0, generic=True,
             reason="crane anti-collision unit: the starter catalogue has no distance sensor; planning article, the two zones are set on the unit",
             props=dict(max_ambient_c=50.0)),
        dict(id="LAMP-22-A-48VAC", description="Indicator lamp 22 mm, amber, LED, 48 V AC",
             size=[30.0, 30.0, 40.0], loss_w=0.5, generic=True,
             reason="48 V AC lamp: the starter catalogue lamps are 24 V AC/DC", props=dict(max_ambient_c=55.0)),
        dict(id="CABLE-4X0.75", description="Control cable 4x0.75 mm²", size=[0.0, 0.0, 0.0], loss_w=0.0, generic=True,
             reason="sensor cable: planning article, the starter catalogue holds only 4G1.5 and 5G1.5 Lapp cables",
             props={}),
    ]

    os.makedirs(OUT, exist_ok=True)
    w = lambda name, text: open(os.path.join(OUT, name), "w", encoding="utf-8", newline="\n").write(text)

    desc = ("Two overhead cranes on one runway with anti-collision: each crane is a complete crane cabinet "
            "(two-speed hoist with spring brake, bridge and crab on frequency drives, 48 V AC control, radio with two "
            "steps per motion, phase monitor and two-channel emergency stop, six pages and its own laid-out enclosure "
            "+CAB1 and +CAB2) and carries a distance unit on the bridge end whose two fail-safe zones drop the fast "
            "step and then both steps of the travel towards the other crane. Crane 1 forward and crane 2 backward "
            "approach each other. 1 t hoists, 24 m runway, 400 V / 10 kA supply: planning values to replace with your "
            "own. A model of the wiring, not a safety function.")
    out = ['schema = 1', 'id = "two-crane-runway"', f'name = {q("Two cranes on one runway (example)")}',
           f"description = {q(desc)}", 'plant = "=CRN"', 'cabinet = "+CAB1"',
           f"supply_v = {val(ex['supply_v'])}", f"short_circuit_ka = {val(ex['short_circuit_ka'])}", ""]
    out.append(safety(1)); out.append(safety(2))
    for p in ex["potential"]:
        if p["name"] in SHARED:
            out.append(table("potential", p))
    for p in pots:
        out.append(table("potential", p))
    for p in pages:
        out.append(table("page", p))
    for s in strips:
        out.append(table("strip", s))
    out.append("[properties]")
    for k, v in ex["properties"].items():
        if not k.startswith("crane3d."):
            out.append(f"{q(k)} = '''{v}'''")
    # Hoist in 3D: both bridges on the runway, each on its own drive axes (the travel motors
    # -M21 bridge and -M22 crab of its field box), zones lit from the relays of each crane's
    # distance unit (closed while the way is clear, so a dropped relay is its zone).
    for k, v in CRANE3D.items():
        out.append(f"{q(k)} = {val(v)}")
    w("example.toml", "\n".join(out) + "\n")

    out = []
    for a in arts:
        out.append(table("article", a))
    for d in devs:
        out.append(table("device", d))
    for cp in cps:
        out.append(table("cable_part", cp))
    w("devices.toml", "\n".join(out))
    w("drawing.toml", "\n".join(table("element", e) for e in els))
    w("wiring.toml", "\n".join([table("wire", x) for x in wires] + [table("cable", k) for k in cables]))
    w("cabinet.toml", open(os.path.join(SRC, "cabinet.toml")).read() +
      'auto_entries = true\n\n[[section]]\nlocation = "+CAB2"\ndescription = "Crane 2 control cabinet"\nauto_entries = true\n')


def safety(c):
    cab, fld = f"=CRN+CAB{c}", f"=CRN+FLD{c}"
    name = "Anti-collision" if c == 1 else "Anti-collision (2)"

    def part(n, dev, basis, value):
        return (f'[[safety_function.blocks.channel1]]\nname = {q(n)}\ndevice = {q(dev)}\nbasis = {q(basis)}\nvalue = {value}\n')

    def block(role, n, cat, dc, ccf, ch1, ch2):
        t = (f'[[safety_function.blocks]]\nrole = {q(role)}\nname = {q(n)}\ncategory = {q(cat)}\n'
             f'dc_percent = {dc}\nccf = {ccf}\n' + ("channel2 = []\n" if not ch2 else ""))
        return t + "".join(f'[[safety_function.blocks.channel1]]\nname = {q(a)}\ndevice = {q(d)}\nbasis = {q(b)}\nvalue = {v}\n' for a, d, b, v in ch1) + \
            "".join(f'[[safety_function.blocks.channel2]]\nname = {q(a)}\ndevice = {q(d)}\nbasis = {q(b)}\nvalue = {v}\n' for a, d, b, v in ch2)

    head = (f'[[safety_function]]\nname = {q(name)}\nseverity = "S2"\nfrequency = "F2"\navoidance = "P1"\n'
            'days = 220.0\nhours = 16.0\ncycle_s = 600.0\nroute = "pl"\nkind = "protective"\nstop_category = 1\nstop_delay_s = 3.0\n'
            'reset = "auto"\nrestart_on_reset = false\nlatching = false\n')
    sensor = block("sensor", "Distance unit, zone 2 outputs", "3", 90.0, 65,
                   [("Zone 2 output A", f"{fld}-B2", "mttfd", 30.0)], [("Zone 2 output B", f"{fld}-B2", "mttfd", 30.0)])
    logic = block("logic", "Stop zone relays", "3", 90.0, 65,
                  [("Relay A", f"{cab}-K92", "b10d", 1000000.0)], [("Relay B", f"{cab}-K93", "b10d", 1000000.0)])
    act = block("actuator", "Travel drive", "3", 90.0, 65,
                [("Bridge drive, direction input", f"{cab}-U21", "mttfd", 40.0)],
                [("Bridge drive, direction input (second route: radio step relays)", f"{cab}-K23" if c == 1 else f"{cab}-K24", "b10d", 1000000.0)])
    return head + "\n" + sensor + "\n" + logic + "\n" + act


def walkthrough():
    import json
    steps = []
    t = [0.0]

    def at(dt):
        t[0] = round(t[0] + dt, 2)

    def op(dev, pin, on, note=None):
        s = dict(t=t[0], do="operate", device=dev, operated=on)
        if pin:
            s["pin"] = pin
        if note:
            s["note"] = note
        steps.append(s)

    def ex(what, dev, key, val, note=None):
        s = dict(t=t[0], do="expect", check={"what": what, "device": dev, key: val})
        if note:
            s["note"] = note
        steps.append(s)

    def coil(dev, on, note=None):
        ex("coil", dev, "on", on, note)

    def lamp(dev, lit, note=None):
        ex("lamp", dev, "lit", lit, note)

    def D(c, tag):
        return f"=CRN+CAB{c}-{tag}"

    def F(c, tag):
        return f"=CRN+FLD{c}-{tag}"

    at(0.5)
    for c in (1, 2):
        op(D(c, "S1"), None, True, f"crane {c}: reset button pressed once (monitored start)" if c == 1 else None)
    at(0.2)
    for c in (1, 2):
        op(D(c, "S1"), None, False)
    at(0.8)
    for c in (1, 2):
        op(D(c, "A1"), "E1", True, "emergency-stop chain of the radio closes" if c == 1 else None)
        op(D(c, "A1"), "M1", True, "main key on the radio" if c == 1 else None)
    at(1.0)
    for c in (1, 2):
        coil(D(c, "K0"), True, f"crane {c}: main contactor in")
    at(0.5)
    for c in (1, 2):
        for z in (1, 2, 3):
            op(F(c, "B2"), str(z), True, "the anti-collision units report the other crane far away: all three outputs closed" if (c, z) == (1, 1) else None)
    at(0.5)
    for c in (1, 2):
        for k in ("K91", "K92", "K93"):
            coil(D(c, k), True)
        lamp(D(c, "H3"), False, f"crane {c}: zone lamp dark" )

    # crane 1 drives towards crane 2 (forward) at the fast step
    at(0.5)
    op(D(1, "A2"), "1", True, "crane 1: bridge forward, fast step (both receiver outputs)")
    op(D(1, "A2"), "2", True)
    at(0.5)
    coil(D(1, "K23"), True, "bridge forward relay")
    coil(D(1, "K25"), True, "bridge fast relay")
    coil(D(2, "K23"), False, "crane 2 stands still")
    # zone 1 (slow down)
    at(0.5)
    op(F(1, "B2"), "1", False, "crane 1: the other crane is inside the slow-down distance")
    at(0.5)
    coil(D(1, "K91"), False)
    lamp(D(1, "H3"), True, "zone lamp lights")
    coil(D(1, "K25"), False, "the fast step is dropped")
    coil(D(1, "K23"), True, "the slow step keeps running")
    # zone 2, channel A only (single fault)
    at(0.5)
    op(F(1, "B2"), "2", False, "stop distance, output A only (the other output stuck closed)")
    at(0.5)
    coil(D(1, "K92"), False)
    coil(D(1, "K93"), True)
    coil(D(1, "K23"), False, "one channel is enough to stop the forward travel")
    at(0.5)
    op(F(1, "B2"), "2", True)
    op(F(1, "B2"), "3", False, "stop distance, output B only")
    at(0.5)
    coil(D(1, "K92"), True)
    coil(D(1, "K93"), False)
    coil(D(1, "K23"), False, "the other channel stops it as well")
    # the stop zone, both channels: the way back is free
    at(0.5)
    op(F(1, "B2"), "2", False, "both stop outputs open")
    op(D(1, "A2"), "1", False)
    op(D(1, "A2"), "2", False)
    at(0.5)
    op(D(1, "A2"), "3", True, "crane 1: bridge backward, slow step (away from crane 2)")
    at(0.5)
    coil(D(1, "K24"), True, "backward travel is not cut")
    coil(D(1, "K23"), False)
    at(0.5)
    op(D(1, "A2"), "3", False)
    for z in (1, 2, 3):
        op(F(1, "B2"), str(z), True, "crane 2 has moved away: all outputs closed again" if z == 1 else None)
    at(0.5)
    op(D(1, "A2"), "1", True, "forward again")
    at(0.5)
    coil(D(1, "K23"), True)
    coil(D(1, "K25"), False, "slow step only, as commanded")
    op(D(1, "A2"), "1", False)

    # crane 2 drives towards crane 1 (backward)
    at(0.5)
    op(D(2, "A2"), "3", True, "crane 2: bridge backward, fast step")
    op(D(2, "A2"), "4", True)
    at(0.5)
    coil(D(2, "K24"), True)
    coil(D(2, "K25"), True)
    at(0.5)
    op(F(2, "B2"), "1", False, "crane 2: crane 1 is inside the slow-down distance")
    at(0.5)
    lamp(D(2, "H3"), True)
    coil(D(2, "K25"), False, "fast step dropped")
    coil(D(2, "K24"), True)
    at(0.5)
    op(F(2, "B2"), "2", False, "stop distance, both outputs")
    op(F(2, "B2"), "3", False)
    at(0.5)
    coil(D(2, "K24"), False, "backward travel of crane 2 stopped")
    at(0.5)
    op(D(2, "A2"), "3", False)
    op(D(2, "A2"), "4", False)
    op(D(2, "A2"), "1", True, "crane 2: bridge forward, away from crane 1")
    at(0.5)
    coil(D(2, "K23"), True, "forward travel is not cut")
    op(D(2, "A2"), "1", False)

    # a lost unit (power or cable) looks like all outputs open
    at(0.5)
    for z in (1, 2, 3):
        op(F(1, "B2"), str(z), True)
    at(0.5)
    op(D(1, "A2"), "1", True, "crane 1 forward")
    at(0.5)
    coil(D(1, "K23"), True)
    at(0.5)
    for z in (1, 2, 3):
        op(F(1, "B2"), str(z), False, "unit lost or its cable cut: every output opens" if z == 1 else None)
    at(0.5)
    coil(D(1, "K23"), False, "fail-safe: crane 1 stops, it does not drive on blind")
    # the emergency stop still takes everything out
    at(0.5)
    op(D(1, "A1"), "E1", False, "emergency-stop chain of crane 1 opens")
    at(0.5)
    coil(D(1, "K0"), False)
    coil(D(2, "K0"), True, "crane 2 is not affected")
    walk = dict(format=1,
                name="Two cranes: fast step dropped and travel stopped towards each other, backward free, fail-safe",
                description="Both cranes start through the radio and the monitored reset. The anti-collision units report the other crane far away (outputs closed). Crane 1 drives forward at the fast step: the slow-down zone drops the fast step, either stop output alone stops the travel, backward stays free. Crane 2 does the same backward. A dead unit opens every output and the crane stops. The emergency stop of crane 1 takes only crane 1 out. A model of the wiring, not a safety function.",
                tail=0.5, steps=steps)
    os.makedirs(os.path.join(OUT, "walkthroughs"), exist_ok=True)
    with open(os.path.join(OUT, "walkthroughs/anti-collision.json"), "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(walk, indent=2, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
    walkthrough()
