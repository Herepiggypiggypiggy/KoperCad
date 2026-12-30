#!/usr/bin/env python3
"""Writes examples/site-plant/ (the multi-section site cabinet example).

The spec folder is the source; this script only saves typing the 24 feeders. Run it from the
repository root and rebuild the goldens afterwards:
    python3 tools/gen_site_example.py && kopercad-cli example update-golden site-plant
"""
import os

OUT = "examples/site-plant"
PLANT = "=SITE"
def rows(what, kws, first_m):
    return [(what, kw, first_m + 2 * i) for i, kw in enumerate(kws)]


SECTIONS = [  # location, title, motors (what, kW, cable m); six to a section
    ("+CAB2", "Raw water pumps", rows("Raw water pump", [15, 15, 15, 11, 11, 11], 30)),
    ("+CAB3", "Process pumps and dosing", rows("Process pump", [11, 11, 7.5, 7.5, 4, 4], 24)),
    ("+CAB4", "Mixers and scrapers", rows("Mixer", [7.5, 7.5, 7.5, 4, 4, 2.2], 40)),
    ("+CAB5", "Conveyors", rows("Belt", [4, 4, 4, 2.2, 2.2, 2.2], 52)),
    ("+CAB6", "Fans and blowers", rows("Fan", [11, 11, 7.5, 7.5, 7.5, 4], 32)),
    ("+CAB7", "Compressors and utilities", rows("Utility drive", [15, 11, 11, 7.5, 4, 4], 20)),
]
PER_PAGE = 3
FIRST_N = 11
BUSBAR_A = {l: 250 for l, _, _ in SECTIONS}

# kW: (motor article, motor size, rated A, MPCB article, MPCB range text, MPCB loss, MPCB A,
#      contactor article, contactor A, contactor loss, mm2)
CLASSES = {
    1.1: ("1.1KW", (160, 140, 330), 2.6, "MPCB-2.5-4A", "2.5 to 4 A", 4.0, 4.0, "9A", 9, 2.5, 1.5),
    2.2: ("2.2KW", (200, 160, 290), 4.8, "MPCB-4-6.3A", "4 to 6.3 A", 5.0, 6.3, "9A", 9, 2.5, 1.5),
    4.0: ("4KW", (220, 170, 340), 8.5, "MPCB-6.3-10A", "6.3 to 10 A", 7.0, 10.0, "9A", 9, 2.5, 1.5),
    7.5: ("7.5KW", (260, 200, 400), 15.0, "MPCB-10-16A", "10 to 16 A", 9.0, 16.0, "18A", 18, 4.0, 2.5),
    11.0: ("11KW", (290, 220, 450), 21.0, "MPCB-17-23A", "17 to 23 A", 12.0, 23.0, "25A", 25, 5.5, 6.0),
    15.0: ("15KW", (320, 240, 500), 28.0, "MPCB-24-32A", "24 to 32 A", 15.0, 32.0, "32A", 32, 7.0, 10.0),
}

GENERIC = 'generic = true\nreason = "no maker part chosen; planning values only"\n'


SEEN = set()


def article(id_, desc, size, loss, props):
    if id_ in SEEN:
        return ""
    SEEN.add(id_)
    t = f'[[article]]\nid = "{id_}"\ndescription = "{desc}"\nsize = [{size[0]:.1f}, {size[1]:.1f}, {size[2]:.1f}]\nloss_w = {loss:.1f}\n{GENERIC}\n[article.props]\n'
    for k, v in props:
        t += f"{k} = {v}\n"
    return t + "\n"


def main():
    os.makedirs(OUT, exist_ok=True)
    pots = [("L1", "line"), ("L2", "line"), ("L3", "line"), ("N", "neutral"), ("PE", "protective_earth"),
            ("+24V", "dc_positive"), ("0V", "dc_negative")]
    ex = f'''schema = 1
id = "site-plant"
name = "Site cabinet (example)"
description = """A whole small site in one cabinet lineup: an incoming and control section with the 250 A main switch and the 24 V supply, and six feeder sections of six direct-on-line motors each (raw water pumps, process pumps, mixers, conveyors, fans, utilities), 36 motors in all. Each motor has a run selector and a start button; after a trip or a lost supply it waits for a new start, and a start button kept pressed or stuck starts nothing. Each section is its own enclosure (+CAB1 to +CAB7), sized from its parts, heat-checked and given its own cable entries; every feeder section has its busbar, and a 24 V / 0 V control link runs from the incoming section to each feeder section through the side walls of the row. Illustration only: ratings, lengths and the 400 V / 50 kA supply are planning values to replace with your own."""
plant = "{PLANT}"
cabinet = "+CAB1"
supply_v = 400.0
short_circuit_ka = 50.0
default_mm2 = 1.5

'''
    for n, k in pots:
        ex += f'[[potential]]\nname = "{n}"\nkind = "{k}"\n\n'
    ex += f'[[page]]\nname = "1"\ntitle = "Incoming supply and 24 V"\nstructure = "{PLANT}+CAB1"\n\n'
    pages = []
    n = FIRST_N
    page_no = 2
    feeders = []
    for loc, title, motors in SECTIONS:
        for i in range(0, len(motors), PER_PAGE):
            name = str(page_no)
            ex += f'[[page]]\nname = "{name}"\ntitle = "{title} {i // PER_PAGE + 1}"\nstructure = "{PLANT}{loc}"\n\n'
            for j, (what, kw, m) in enumerate(motors[i:i + PER_PAGE]):
                feeders.append((name, loc, n, 40.0 + 80.0 * j, f"{what} {n - FIRST_N + 1}", kw, m))
                n += 1
            page_no += 1
    # One page per section for the start release relays.
    release = {}
    for i, (loc, title, _) in enumerate(SECTIONS):
        release[loc] = f"R{i + 2}"
        ex += f'[[page]]\nname = "{release[loc]}"\ntitle = "{title} start release"\nstructure = "{PLANT}{loc}"\n\n'
    link_page = "1a"
    ex += f'[[page]]\nname = "{link_page}"\ntitle = "24 V control link to the feeder sections"\nstructure = "{PLANT}+CAB1"\n\n'
    ex += f'[[strip]]\ntag = "{PLANT}+CAB1-X0"\nblocks = 5\n\n'
    ex += f'[[strip]]\ntag = "{PLANT}+CAB1-X2"\nblocks = {2 * len(SECTIONS)}\n\n'
    for loc, _, _ in SECTIONS:
        ex += f'[[strip]]\ntag = "{PLANT}{loc}-X2"\nblocks = 2\n\n'
    for loc, _, motors in SECTIONS:
        ex += f'[[strip]]\ntag = "{PLANT}{loc}-X1"\nblocks = {4 * len(motors)}\n\n'
    open(f"{OUT}/example.toml", "w").write(ex)

    dr = '# Page 1 is the supply block; the other pages are motor feeder blocks, three to a page.\n\n'
    dr += f'[[block]]\nkind = "supply"\npage = "1"\nstrip = "{PLANT}+CAB1-X0"\nmm2 = 120.0\n\n'
    for page, loc, n, x, what, kw, m in feeders:
        dr += (f'[[block]]\nkind = "dol"\npage = "{page}"\nstrip = "{PLANT}{loc}-X1"\nlocation = "{loc}"\n'
               f'field = "+FLD"\nmm2 = {CLASSES[kw][10]}\nn = {n}\nx = {x:.1f}\nwhat = "{what}"\nkw = {kw}\ncable_m = {m:.1f}\n'
               f'release_page = "{release[loc]}"\nrelease_x = {40.0 + 60.0 * ((n - FIRST_N) % 6):.1f}\n\n')
    # The 24 V control supply of the incoming section runs to every feeder section: one pair of
    # terminals per section on the incoming side, one pair in the section, joined by a wire that
    # crosses the side wall(s) of the row.
    wires = ["# The feeders are drawn by blocks; the wires below are the 24 V control link between sections.\n"]
    for i, (loc, _, _) in enumerate(SECTIONS):
        for k, (pot, nm) in enumerate((("+24V", "24V"), ("0V", "0V"))):
            x = 45.0 + 60.0 * i + 20.0 * k
            ids = (f"lf{i}{k}", f"ls{i}{k}", f"lr{i}{k}", f"lg{i}{k}")
            dr += (f'[[element]]\nkind = "feed"\npage = "{link_page}"\nid = "{ids[0]}"\npotential = "{pot}"\nat = [{x:.1f}, 24.0]\n\n')
            dr += (f'[[element]]\nkind = "terminal"\npage = "{link_page}"\nid = "{ids[1]}"\nstrip = "{PLANT}+CAB1-X2"\nname = "{nm}.{loc[-1]}"\nsymbol = "terminal"\nat = [{x:.1f}, 48.0]\n\n')
            dr += (f'[[element]]\nkind = "terminal"\npage = "{link_page}"\nid = "{ids[2]}"\nstrip = "{PLANT}{loc}-X2"\nname = "{nm}"\nsymbol = "terminal"\nat = [{x:.1f}, 100.0]\n\n')
            dr += (f'[[element]]\nkind = "feed"\npage = "{link_page}"\nid = "{ids[3]}"\npotential = "{pot}"\nat = [{x:.1f}, 130.0]\ndown = true\n\n')
            wires.append(f'[[wire]]\npage = "{link_page}"\nfrom = "{ids[0]}:1"\nto = "{ids[1]}:1"\nmm2 = 1.5\n')
            wires.append(f'[[wire]]\npage = "{link_page}"\nfrom = "{ids[1]}:2"\nto = "{ids[2]}:1"\nmm2 = 1.5\n')
            wires.append(f'[[wire]]\npage = "{link_page}"\nfrom = "{ids[2]}:2"\nto = "{ids[3]}:1"\nmm2 = 1.5\n')
    open(f"{OUT}/drawing.toml", "w").write(dr)

    dv = "card = []\n\n"
    used = sorted({kw for _, _, ms in SECTIONS for _, kw, _ in ms})
    for kw in used:
        c = CLASSES[kw]
        dv += article(f"CABLE-4G{c[10]:g}", f"Motor cable 4G{c[10]:g} mm²", (0, 0, 0), 0, [])
    dv += article("CABLE-5G120", "Power cable 5G120 mm²", (0, 0, 0), 0, [])
    dv += article("SELECTOR-22MM-2POS", "Selector switch 22 mm, 2 position, 1 NO", (40, 60, 60), 0.0, [])
    dv += article("RELAY-2CO-24VDC", "Interface relay 2 changeover, coil 24 V DC", (16, 80, 75), 0.5, [])
    dv += article("PB-22-1NO1NC", "Push button 22 mm, black, 1 make and 1 break contact", (30, 30, 40), 0.0, []).replace("\n[article.props]", '\ntext_props = { mounting = "door_cutout" }\n[article.props]')
    dv += article("MCB-2P-C10", "Miniature circuit breaker 2 pole, C 10 A, 50 kA", (36, 90, 70), 4.0,
                  [("rated_current_a", 10.0), ("poles", 2.0)])
    for kw in used:
        c = CLASSES[kw]
        dv += article(f"CONT-3P-{c[7]}-24VDC", f"Contactor 3 pole, AC-3 {c[8]} A, coil 24 V DC",
                      (45 + (c[8] > 9) * 10, 85 + (c[8] > 9) * 15, 93), c[9],
                      [("ac3_current_a", float(c[8])), ("poles", 3.0)])
        dv += article(f"MOTOR-{c[0]}-4P-IE3", f"Three phase induction motor {kw:g} kW, 4 pole, IE3", c[1], 0,
                      [("rated_current_a", c[2]), ("rated_power_kw", kw)])
        dv += article(c[3], f"Motor protection circuit breaker, {c[4]}, with trip contact", (45, 97, 97), c[5],
                      [("poles", 3.0), ("rated_current_a", c[6])])
    dv += article("PSU-24V-10A", "Power supply 24 V DC, 10 A, 230 V AC input, DIN rail", (60, 125, 120), 25.0,
                  [("rated_current_a", 10.0), ("output_voltage_v", 24.0)])
    dv += article("SD-3P-250A", "Switch-disconnector 3 pole, 250 A, lockable handle", (140, 200, 110), 60.0,
                  [("poles", 3.0), ("rated_current_a", 250.0)])
    d = lambda tag, desc, art, props="": (f'[[device]]\ntag = "{tag}"\ndescription = "{desc}"\narticle = "{art}"\n{props}\n')
    dv += d(f"{PLANT}+CAB1-Q0", "Main switch", "SD-3P-250A")
    dv += d(f"{PLANT}+CAB1-Q10", "Control supply breaker", "MCB-2P-C10")
    dv += d(f"{PLANT}+CAB1-G1", "24 V DC power supply", "PSU-24V-10A", "\n[device.props]\noutput_voltage_v = 24.0\n")
    for page, loc, n, x, what, kw, m in feeders:
        c = CLASSES[kw]
        dv += d(f"{PLANT}{loc}-Q{n}", f"{what} motor protection", c[3])
        dv += d(f"{PLANT}{loc}-K{n}", f"{what} contactor", f"CONT-3P-{c[7]}-24VDC")
        dv += d(f"{PLANT}{loc}-S{n}", f"{what} run", "SELECTOR-22MM-2POS")
        dv += d(f"{PLANT}{loc}-S{100 + n}", f"{what} start", "PB-22-1NO1NC")
        dv += d(f"{PLANT}{loc}-K{n}8", f"{what} start button released", "RELAY-2CO-24VDC")
        dv += d(f"{PLANT}+FLD-M{n}", f"{what} {kw:g} kW", f"MOTOR-{c[0]}-4P-IE3", f"\n[device.props]\npower_kw = {kw}\n")
    dv += f'[[cable_part]]\ntag = "{PLANT}-W0"\narticle = "CABLE-5G120"\n\n'
    for page, loc, n, x, what, kw, m in feeders:
        dv += f'[[cable_part]]\ntag = "{PLANT}-W{n}"\narticle = "CABLE-4G{CLASSES[kw][10]:g}"\n\n'
    open(f"{OUT}/devices.toml", "w").write(dv)

    open(f"{OUT}/wiring.toml", "w").write("\n".join(wires))

    cab = '''free_space = 0.2
duct_allowance = 0.2
ambient_max_c = 35.0
inside_max_c = 40.0
front_clearance_mm = 1000.0
auto_entries = true
'''
    for loc, title, _ in SECTIONS:
        cab += ('\n# The buttons and selectors are on the doors, so each feeder section\'s box is chosen for its\n'
                '# plate alone (sized with them on the plate, the release relays would push it to 600 x 800).\n' if loc == SECTIONS[0][0] else '\n')
        cab += f'[[section]]\nlocation = "{loc}"\ndescription = "{title}"\nauto_entries = true\nbusbar_a = {BUSBAR_A[loc]:.1f}\nsize = "Polyester 500 x 600 x 250"\n'
    open(f"{OUT}/cabinet.toml", "w").write(cab)


main()
