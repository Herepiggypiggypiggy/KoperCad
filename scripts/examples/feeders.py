"""Feeder templates for the generated examples. Each template draws one motor feeder on a power page
and its control column on a control page, copying the idioms of examples/motor-control-centre."""
from specgen import Spec

# Motor kinds: protection breaker, contactor, motor, cable (catalogue key or generic article).
CAT = {
    "mpcb_5": ("Siemens", "3RV2011-1FA10"),
    "mpcb_10": ("Siemens", "3RV2011-1JA10"),
    "k_4kw": ("Siemens", "3RT2016-1BB41"),
    "k_55kw": ("Siemens", "3RT2017-1BB41"),
    "m_22": ("Siemens", "1LE1003-0EB42-2AA4"),
    "m_4": ("Generic", "GEN-MOT-4K0"),
    "m_75": ("Generic", "GEN-MOT-7K5"),
    "stop": ("Siemens", "3SU1100-0AB20-1CA0"),
    "start": ("Siemens", "3SU1100-0AB40-1BA0"),
    "lamp": ("Generic", "GEN-LAMP-22-G"),
    "cable_4g15": ("Lapp", "00100654"),
    "vfd_22": ("Generic", "GEN-VFD-2K2"),
    "vfd_75": ("Generic", "GEN-VFD-7K5"),
}


def planning_articles(s: Spec):
    s.article("ESTOP-22MM-2NC", "Emergency stop mushroom 22 mm, twist release, 2 NC", (40, 60, 60), 0.0,
              {"max_ambient_c": 60.0})
    s.article("MPCB-20-25A", "Motor protection circuit breaker, 20 to 25 A", (55, 97, 97), 12.0,
              {"max_ambient_c": 60.0, "poles": 3.0, "rated_current_a": 25.0})
    s.article("CONT-3P-25A-24VDC", "Contactor 3 pole, AC-3 25 A / 11 kW at 400 V, coil 24 V DC", (45, 85, 93), 5.5,
              {"max_ambient_c": 60.0, "ac3_current_a": 25.0, "poles": 3.0, "rated_power_kw": 11.0})
    s.article("TIMER-ON-24VDC", "Time relay, on-delay 0.5 to 30 s, 24 V DC, 1 changeover", (22.5, 78, 100), 1.0,
              {"max_ambient_c": 60.0})
    s.article("MOTOR-11KW-4P-IE3", "Three phase induction motor 11 kW, 4 pole, IE3, 400/690 V, 6 terminals",
              (260, 220, 400), 0.0, {"rated_current_a": 21.5, "rated_power_kw": 11.0})
    s.article("CABLE-7G6", "Motor cable 7G6 mm² (6 cores and PE for star-delta)", (0, 0, 0), 0.0)
    s.article("CABLE-4G1.5-SCREENED", "Motor cable 4G1.5 mm², screened, for frequency drives", (0, 0, 0), 0.0)
    s.article("CABLE-4G6-SCREENED", "Motor cable 4G6 mm² plus screen, for frequency drives", (0, 0, 0), 0.0)


def _pe_and_power(s, page, x0, n, strip, kind, mm2_in, mm2_motor, size_key):
    """Breaker, contactor, (drive), terminals, motor of one feeder; returns nothing, wires drawn."""
    L = [s.feed(page, p, (x0 + 8 * i, 24.0)) for i, p in enumerate(("L1", "L2", "L3"))]
    q = s.sym(page, "iec/protection/motor_protection_breaker", (x0, 48.0), s.tag(f"Q{n}"))
    k = s.sym(page, "iec/contactors/main_3p", (x0, 84.0), s.tag(f"K{n}"))
    for i, pin in enumerate(("1", "3", "5")):
        s.wire(page, f"{L[i]}:1", f"{q}:{pin}", mm2_in)
    for i in range(3):
        s.wire(page, f"{q}:{2 * i + 2}", f"{k}:{2 * i + 1}", mm2_in)
    cable = f"{s.plant}-W{n}"
    if kind == "dol":
        fpe = s.feed(page, "PE", (x0 + 24, 24.0), pe=True)
        ty = 124.0
        t = [s.term(page, strip, f"{n}{c}", (x0 + 8 * i, ty)) for i, c in enumerate("UVW")]
        t.append(s.term(page, strip, f"{n}PE", (x0 + 24, ty), "terminal_pe"))
        m = s.sym(page, "iec/motors/motor_3ph", (x0, 160.0), f"{s.plant}+FLD-M{n}")
        for i in range(3):
            s.wire(page, f"{k}:{2 * i + 2}", f"{t[i]}:1", mm2_in)
        s.wire(page, f"{fpe}:1", f"{t[3]}:1", mm2_in)
        for i, pin in enumerate(("U1", "V1", "W1", "PE")):
            s.wire(page, f"{t[i]}:2", f"{m}:{pin}", mm2_motor, cable=cable)
        cores = ["BK", "BN", "GY", "GNYE"]
        shields = []
    else:  # drive between contactor and terminals
        u = s.sym(page, "iec/drives/frequency_converter", (x0, 120.0), s.tag(f"U{n}"))
        for i in range(3):
            s.wire(page, f"{k}:{2 * i + 2}", f"{u}:L{i + 1}", mm2_in)
        fp2 = s.feed(page, "PE", (x0 + 24, 100.0), pe=True)
        s.wire(page, f"{fp2}:1", f"{u}:PE", mm2_in)
        ty = 168.0
        t = [s.term(page, strip, f"{n}{c}", (x0 + 8 * i, ty)) for i, c in enumerate("UVW")]
        t.append(s.term(page, strip, f"{n}PE", (x0 + 24, ty), "terminal_pe"))
        tsh = s.term(page, strip, f"{n}SH", (x0 + 32, ty), "terminal_pe")
        fsh = s.feed(page, "PE", (x0 + 32, 148.0), pe=True)
        m = s.sym(page, "iec/motors/motor_3ph", (x0, 224.0), f"{s.plant}+FLD-M{n}")
        for i, pin in enumerate(("U", "V", "W")):
            s.wire(page, f"{u}:{pin}", f"{t[i]}:1", mm2_motor)
        s.wire(page, f"{u}:PE2", f"{t[3]}:1", mm2_motor)
        for i, pin in enumerate(("U1", "V1", "W1", "PE")):
            s.wire(page, f"{t[i]}:2", f"{m}:{pin}", mm2_motor, cable=cable)
        s.wire(page, f"{fsh}:1", f"{tsh}:1", mm2_motor)
        s.wire(page, f"{tsh}:2", f"{m}:PE", mm2_motor, via=[(x0 + 32, 224.0)], cable=cable)
        cores = ["U", "V", "W", "GNYE", "SH"]
        shields = ["SH"]
    return cable, cores, shields


def control_column(s, page, x0, n, first_on_page, zone_tag, desc, pot="+24V"):
    """Stop, start with hold contact, breaker aux contact, coil and running lamp of feeder n."""
    f24 = s.supply(page, pot, (x0, 24.0))
    if first_on_page:
        s0 = s.sym(page, "iec/operators/emergency_stop", (x0, 40.0), s.tag(zone_tag))
        pin_in, pin_out = "11", "12"
    else:
        s0 = s.sym(page, "iec/contacts/nc", (x0, 40.0), s.tag(zone_tag))
        pin_in, pin_out = None, None
    stop = s.sym(page, "iec/operators/pushbutton_nc", (x0, 64.0), s.tag(f"S{n}1"))
    start = s.sym(page, "iec/operators/pushbutton_no", (x0, 96.0), s.tag(f"S{n}2"))
    hold = s.sym(page, "iec/contacts/no", (x0 + 16, 96.0), s.tag(f"K{n}"))
    qa = s.sym(page, "iec/contacts/nc", (x0, 128.0), s.tag(f"Q{n}"))
    coil = s.sym(page, "iec/coils/contactor", (x0, 152.0), s.tag(f"K{n}"))
    f0 = s.feed(page, "0V", (x0, 176.0))
    j1 = s.junction(page, (x0, 88.0))
    j2 = s.junction(page, (x0, 120.0))
    l24 = s.feed(page, "+24V", (x0 + 48, 24.0))
    lk = s.sym(page, "iec/contacts/no", (x0 + 48, 40.0), s.tag(f"K{n}"))
    lamp = s.sym(page, "iec/signalling/lamp_green", (x0 + 48, 64.0), s.tag(f"H{n}"))
    l0 = s.feed(page, "0V", (x0 + 48, 88.0))
    return dict(f24=f24, s0=s0, stop=stop, start=start, hold=hold, qa=qa, coil=coil, f0=f0, j1=j1, j2=j2,
                l24=l24, lk=lk, lamp=lamp, l0=l0, x0=x0, first=first_on_page)


def wire_control(s, page, c, s0_pins):
    x0 = c["x0"]
    w = lambda a, b, via=None: s.wire(page, a, b, 0.75, via)
    w(f"{c['f24']}:1", f"{c['s0']}:{s0_pins[0]}")
    w(f"{c['s0']}:{s0_pins[1]}", f"{c['stop']}:11")
    w(f"{c['stop']}:12", c["j1"])
    w(c["j1"], f"{c['start']}:13")
    w(c["j1"], f"{c['hold']}:13", [(x0 + 16, 88.0)])
    w(f"{c['start']}:14", c["j2"])
    w(f"{c['hold']}:14", c["j2"], [(x0 + 16, 120.0)])
    w(c["j2"], f"{c['qa']}:11")
    w(f"{c['qa']}:12", f"{c['coil']}:A1")
    w(f"{c['coil']}:A2", f"{c['f0']}:1", [(x0, 172.0), (x0 + 8, 172.0), (x0 + 8, 188.0), (x0, 188.0)])
    xl = x0 + 48
    w(f"{c['l24']}:1", f"{c['lk']}:23")
    w(f"{c['lk']}:24", f"{c['lamp']}:X1")
    w(f"{c['lamp']}:X2", f"{c['l0']}:1", [(xl, 84.0), (xl + 8, 84.0), (xl + 8, 100.0), (xl, 100.0)])


def feeder_devices(s, n, kind, mpcb, kont, motor, cable_cat, vfd=None, desc=""):
    s.device(s.tag(f"Q{n}"), f"{desc} motor protection", catalog=CAT[mpcb])
    s.device(s.tag(f"K{n}"), f"{desc} contactor", catalog=CAT[kont])
    if vfd:
        s.device(s.tag(f"U{n}"), f"{desc} frequency drive", catalog=CAT[vfd])
    s.device(f"{s.plant}+FLD-M{n}", desc, catalog=CAT[motor])
    s.device(s.tag(f"S{n}1"), f"{desc} stop", catalog=CAT["stop"])
    s.device(s.tag(f"S{n}2"), f"{desc} start", catalog=CAT["start"])
    s.device(s.tag(f"H{n}"), f"{desc} running", catalog=CAT["lamp"])


# -- star-delta starter (drawn like examples/motor-control-centre, pages 3 and 5) ---------------------
# Tags per feeder n: Q{n} protection, K{n} mains contactor, K{n}1 star, K{n}2 delta, K{n}3 changeover timer.
def star_delta_power(s, page, x0, n, strip, mm2):
    """Breaker, mains/star/delta contactors, six motor terminals and PE, 6-terminal motor; returns cable data."""
    L = [s.feed(page, p, (x0 + 8 * i, 24.0)) for i, p in enumerate(("L1", "L2", "L3"))]
    fpe = s.feed(page, "PE", (x0 + 24, 24.0), pe=True)
    q = s.sym(page, "iec/protection/motor_protection_breaker", (x0, 48.0), s.tag(f"Q{n}"))
    km = s.sym(page, "iec/contactors/main_3p", (x0, 84.0), s.tag(f"K{n}"))
    ks = s.sym(page, "iec/contactors/main_3p", (x0 + 60, 84.0), s.tag(f"K{n}1"))
    kd = s.sym(page, "iec/contactors/main_3p", (x0 + 120, 84.0), s.tag(f"K{n}2"))
    t_in = [s.term(page, strip, f"{n}{c}", (x0 + 8 * i, 116.0)) for i, c in enumerate(("U1", "V1", "W1"))]
    t_pe = s.term(page, strip, f"{n}PE", (x0 + 24, 116.0), "terminal_pe")
    # the winding ends in the order W2, U2, V2 (as in the example MCC)
    t_out = [s.term(page, strip, f"{n}{c}", (x0 + 60 + 8 * i, 124.0)) for i, c in enumerate(("W2", "U2", "V2"))]
    m = s.sym(page, "iec/motors/motor_3ph_6t", (x0, 160.0), f"{s.plant}+FLD-M{n}")
    jb = [s.junction(page, (x0 + 8 * i, 70.0 + 4 * i)) for i in range(3)]
    jstar = [s.junction(page, (x0 + 60 + 8 * i, 108.0 + 4 * i)) for i in range(3)]
    jdel = [s.junction(page, (x0 + 120 + 8 * i, 76.0)) for i in range(3)]
    for i, pin in enumerate(("1", "3", "5")):
        s.wire(page, f"{L[i]}:1", f"{q}:{pin}", mm2)
    for i in range(3):
        s.wire(page, f"{q}:{2 * i + 2}", jb[i], mm2)
        s.wire(page, jb[i], f"{km}:{2 * i + 1}", mm2)
        s.wire(page, jb[i], f"{ks}:{2 * i + 1}", mm2, [(x0 + 60 + 8 * i, 70.0 + 4 * i)])
        s.wire(page, f"{km}:{2 * i + 2}", f"{t_in[i]}:1", mm2)
        s.wire(page, f"{ks}:{2 * i + 2}", jstar[i], mm2)
        s.wire(page, jstar[i], f"{t_out[i]}:1", mm2)
        s.wire(page, f"{kd}:{2 * i + 2}", jstar[i], mm2, [(x0 + 120 + 8 * i, 108.0 + 4 * i)])
        s.wire(page, f"{kd}:{2 * i + 1}", jdel[i], mm2)
    s.wire(page, jdel[0], jdel[1], mm2)
    s.wire(page, jdel[1], jdel[2], mm2)
    s.wire(page, f"{fpe}:1", f"{t_pe}:1", mm2)
    cable = f"{s.plant}-W{n}"
    for i, pin in enumerate(("U1", "V1", "W1")):
        s.wire(page, f"{t_in[i]}:2", f"{m}:{pin}", mm2, cable=cable)
    for i, pin in enumerate(("W2", "U2", "V2")):
        s.wire(page, f"{t_out[i]}:2", f"{m}:{pin}", mm2, [(x0 + 60 + 8 * i, 200.0 + 4 * i), (x0 + (16, 0, 8)[i], 200.0 + 4 * i)],
               cable=cable)
    s.wire(page, f"{t_pe}:2", f"{m}:PE", mm2, cable=cable)
    return cable, ["U1", "V1", "W1", "W2", "U2", "V2", "GNYE"], []


def star_delta_control(s, page, x0, n, zone_tag, desc, pot="+24V"):
    """Stop/start/seal-in/emergency stop column of the mains contactor plus the changeover: an on-delay timer
    and the star and delta contactor coils with their mutual interlocks."""
    c = control_column(s, page, x0, n, True, zone_tag, desc, pot)
    wire_control(s, page, c, ("11", "12"))
    w = lambda a, b, via=None: s.wire(page, a, b, 0.75, via)

    def coil_return(x, ycoil, coil):
        f0 = s.feed(page, "0V", (x, ycoil + 24.0))
        w(f"{coil}:A2", f"{f0}:1", [(x, ycoil + 20.0), (x + 8, ycoil + 20.0), (x + 8, ycoil + 36.0), (x, ycoil + 36.0)])

    xt = x0 + 96.0  # timer
    f = s.supply(page, pot, (xt, 24.0))
    kc = s.sym(page, "iec/contacts/no", (xt, 40.0), s.tag(f"K{n}"))
    tm = s.sym(page, "iec/coils/timer_on_delay", (xt, 64.0), s.tag(f"K{n}3"))
    w(f"{f}:1", f"{kc}:33")
    w(f"{kc}:34", f"{tm}:A1")
    coil_return(xt, 64.0, tm)
    xs = x0 + 144.0  # star contactor, drops after the delay, locked against delta
    f = s.supply(page, pot, (xs, 24.0))
    kc = s.sym(page, "iec/contacts/no", (xs, 40.0), s.tag(f"K{n}"))
    td = s.sym(page, "iec/contacts/nc_delay_on", (xs, 64.0), s.tag(f"K{n}3"))
    lk = s.sym(page, "iec/contacts/nc", (xs, 88.0), s.tag(f"K{n}2"))
    cs = s.sym(page, "iec/coils/contactor", (xs, 112.0), s.tag(f"K{n}1"))
    w(f"{f}:1", f"{kc}:43")
    w(f"{kc}:44", f"{td}:15")
    w(f"{td}:16", f"{lk}:11")
    w(f"{lk}:12", f"{cs}:A1")
    coil_return(xs, 112.0, cs)
    xd = x0 + 192.0  # delta contactor, pulls in after the delay, locked against star
    f = s.supply(page, pot, (xd, 24.0))
    kc = s.sym(page, "iec/contacts/no", (xd, 40.0), s.tag(f"K{n}"))
    td = s.sym(page, "iec/contacts/no_delay_on", (xd, 64.0), s.tag(f"K{n}3"))
    lk = s.sym(page, "iec/contacts/nc", (xd, 88.0), s.tag(f"K{n}1"))
    cd = s.sym(page, "iec/coils/contactor", (xd, 112.0), s.tag(f"K{n}2"))
    w(f"{f}:1", f"{kc}:53")
    w(f"{kc}:54", f"{td}:17")
    w(f"{td}:18", f"{lk}:11")
    w(f"{lk}:12", f"{cd}:A1")
    coil_return(xd, 112.0, cd)


def star_delta_devices(s, n, desc):
    s.device(s.tag(f"Q{n}"), f"{desc} motor protection", article="MPCB-20-25A")
    for suffix, what in (("", "mains contactor"), ("1", "star contactor"), ("2", "delta contactor")):
        s.device(s.tag(f"K{n}{suffix}"), f"{desc} {what}", article="CONT-3P-25A-24VDC")
    s.device(s.tag(f"K{n}3"), f"{desc} changeover timer", article="TIMER-ON-24VDC")
    s.device(f"{s.plant}+FLD-M{n}", desc, article="MOTOR-11KW-4P-IE3")
    for t, d, key in ((f"S{n}1", "stop", "stop"), (f"S{n}2", "start", "start"), (f"H{n}", "running", "lamp")):
        s.device(s.tag(t), f"{desc} {d}", catalog=CAT[key])


# -- PLC and I/O section (drawn like examples/bottle-filling-line: CPU, cards, channels per page) -------
def plc_articles(s: Spec):
    s.article("PLC-CPU-24VDC", "PLC CPU 24 V DC, Ethernet, serial fieldbus", (45, 100, 75), 6.0,
              {"max_ambient_c": 60.0})
    s.article("MCB-1P-C2-DC", "Miniature circuit breaker 1 pole, C 2 A, 24 V DC", (18, 90, 70), 1.0,
              {"max_ambient_c": 60.0, "poles": 1.0, "rated_current_a": 2.0})
    for aid, desc in (("FLOAT-NC-10M", "Float switch, 1 NC, 10 m cable"),
                      ("PS-NC-6BAR", "Pressure switch 0.5 to 6 bar, 1 NC"),
                      ("FLOW-SWITCH-NC", "Flow switch, 1 NC"),
                      ("TRANSMITTER-420MA", "Process transmitter 4 to 20 mA, 2 wire, 24 V DC"),
                      ("VALVE-SOLENOID-24V", "Solenoid valve coil 24 V DC, 3 W"),
                      ("LAMP-22MM-RED-24V", "Signal lamp 22 mm, red, 24 V DC")):
        s.article(aid, desc, (30, 30, 60), 0.0 if "LAMP" not in aid and "VALVE" not in aid else 0.5, {"max_ambient_c": 60.0})


def plc_section(s, feedback):
    """CPU, two digital input cards (pump running feedback from the contactors of other sections, field switches),
    a digital output card and an analog input card, each channel drawn to its device. `feedback` lists
    (contactor tag, description) of up to 16 feeders."""
    for pot in ("+24V.PLC", "+24V.IN", "+24V.OUT"):
        s.potential(pot, "dc_positive")
    for pot in ("BUS.A", "BUS.B", "BUS.SH", "ETH1", "ETH2"):
        s.potential(pot, "signal")
    # the 24 V branches
    page = s.page("24 V branches for the PLC")
    for i, (pot, desc) in enumerate((("+24V.PLC", "CPU"), ("+24V.IN", "inputs"), ("+24V.OUT", "outputs"))):
        x = 40.0 + 24 * i
        f = s.feed(page, "+24V", (x, 24.0))
        q = s.sym(page, "iec/protection/mcb_1p", (x, 52.0), s.tag(f"Q10{i + 1}"))
        o = s.feed(page, pot, (x, 92.0), down=True)
        s.wire(page, f"{f}:1", f"{q}:1", 1.5)
        s.wire(page, f"{q}:2", f"{o}:1", 1.5)
        s.device(s.tag(f"Q10{i + 1}"), f"24 V branch: {desc}", article="MCB-1P-C2-DC")
    # CPU and card supplies
    page = s.page("PLC and cards")
    x2 = s.strip(2)
    f1 = s.feed(page, "+24V.PLC", (40.0, 24.0))
    f2 = s.feed(page, "0V", (48.0, 24.0))
    f3 = s.feed(page, "PE", (56.0, 24.0), pe=True)
    cpu = s.sym(page, "iec/plc/cpu", (40.0, 60.0), s.tag("A1"))
    s.wire(page, f"{f1}:1", f"{cpu}:L+", 1.5)
    s.wire(page, f"{f2}:1", f"{cpu}:M", 1.5)
    s.wire(page, f"{f3}:1", f"{cpu}:PE", 1.5)
    for i, (pin, name, pot) in enumerate((("A", "A", "BUS.A"), ("B", "B", "BUS.B"), ("SH", "SH", "BUS.SH"))):
        t = s.term(page, x2, name, (40.0 + 8 * i, 112.0))
        d = s.feed(page, pot, (40.0 + 8 * i, 140.0), down=True)
        s.wire(page, f"{cpu}:{pin}", f"{t}:1", 0.75)
        s.wire(page, f"{t}:2", f"{d}:1", 0.75)
    e1 = s.feed(page, "ETH1", (96.0, 60.0))
    e2 = s.feed(page, "ETH2", (96.0, 72.0))
    s.wire(page, f"{cpu}:P1", f"{e1}:1", 0.75, [(88.0, 72.0), (88.0, 66.0), (96.0, 66.0)])
    s.wire(page, f"{cpu}:P2", f"{e2}:1", 0.75, [(88.0, 80.0), (88.0, 78.0), (96.0, 78.0)])
    cards = (("A2", "Digital input card 1: pump running", "DI16", "PLC-DI16-24VDC",
              "Digital input card, 16 channels, 24 V DC", 2.0, "+24V.IN"),
             ("A3", "Digital input card 2: field switches", "DI8", "PLC-DI8-24VDC",
              "Digital input card, 8 channels, 24 V DC", 1.5, "+24V.IN"),
             ("A4", "Digital output card", "DQ8", "PLC-DQ8-24VDC",
              "Digital output card, 8 channels, 24 V DC, 0.5 A", 3.0, "+24V.OUT"),
             ("A5", "Analog input card", "AI4", "PLC-AI4-420MA",
              "Analog input card, 4 channels, 4 to 20 mA", 2.0, "+24V.IN"))
    for i, (tg, desc, ch, order, pdesc, loss, pot) in enumerate(cards):
        x = 150.0 + 40 * i
        a = s.feed(page, pot, (x, 24.0))
        b = s.feed(page, "0V", (x + 8, 24.0))
        ps = s.sym(page, "iec/plc/power_supply", (x, 56.0), s.tag(tg))
        s.wire(page, f"{a}:1", f"{ps}:L+", 1.0)
        s.wire(page, f"{b}:1", f"{ps}:M", 1.0)
        s.plc_card(s.tag(tg), desc, ch, order, pdesc, loss, i + 1)
    s.device(s.tag("A1"), "PLC CPU", article="PLC-CPU-24VDC")
    card = lambda tg: s.tag(tg)

    # A2: pump running feedback, an auxiliary contact of the line contactor of each feeder (other sections)
    n_fb = len(feedback)
    for pg in range(0, n_fb, 8):
        page = s.page(f"Digital inputs: pump running {pg // 8 + 1}")
        for j, (ktag, desc) in enumerate(feedback[pg:pg + 8]):
            x = 40.0 + 36 * j
            f = s.feed(page, "+24V.IN", (x, 24.0))
            k = s.sym(page, "iec/contacts/no", (x, 44.0), ktag)
            ch = s.channel(page, card("A2"), f"DI {pg + j}", "iec/plc/digital_input", (x, 76.0))
            s.wire(page, f"{f}:1", f"{k}:33", 0.75)
            s.wire(page, f"{k}:34", f"{ch}:1", 0.75)
    # A3: field switches on terminals
    x1 = s.strip(1)
    page = s.page("Digital inputs: field switches")
    kinds = ["float_nc", "float_nc", "float_nc", "pressure_nc", "pressure_nc", "flow_nc", "flow_nc", "float_nc"]
    arts = {"float_nc": "FLOAT-NC-10M", "pressure_nc": "PS-NC-6BAR", "flow_nc": "FLOW-SWITCH-NC"}
    names = ["Raw water tank low", "Process tank low", "Process tank high", "Header pressure low",
             "Blower air pressure", "Raw water flow", "Process flow", "Sump high"]
    for j, kind in enumerate(kinds):
        x = 40.0 + 36 * j
        tg = s.tag(f"B{j + 1}")
        f = s.feed(page, "+24V.IN", (x, 24.0))
        t1 = s.term(page, x1, f"B{j + 1}.1", (x, 44.0))
        b = s.sym(page, f"iec/sensors/{kind}", (x, 72.0), tg)
        t2 = s.term(page, x1, f"B{j + 1}.2", (x, 108.0))
        ch = s.channel(page, card("A3"), f"DI {j}", "iec/plc/digital_input", (x, 132.0))
        s.wire(page, f"{f}:1", f"{t1}:1", 0.75)
        s.wire(page, f"{t1}:2", f"{b}:21", 0.75)
        s.wire(page, f"{b}:22", f"{t2}:1", 0.75)
        s.wire(page, f"{t2}:2", f"{ch}:1", 0.75)
        s.device(tg, names[j], article=arts[kind])
    # A4: valves and lamps
    page = s.page("Digital outputs")
    outs = [("iec/coils/solenoid_valve", "Y", "A1", "A2", "VALVE-SOLENOID-24V", f"Dosing valve {i}") for i in range(1, 5)] + \
           [("iec/signalling/lamp_red", "H", "X1", "X2", "LAMP-22MM-RED-24V", d)
            for d in ("Raw water alarm", "Process alarm", "Blower alarm", "Common fault")]
    cnt = {"Y": 0, "H": 0}
    for j, (sym, letter, p1, p2, art, desc) in enumerate(outs):
        x = 40.0 + 36 * j
        cnt[letter] += 1
        tg = s.tag(f"{letter}{cnt[letter]}")
        ch = s.channel(page, card("A4"), f"DQ {j}", "iec/plc/digital_output", (x, 40.0))
        c = s.sym(page, sym, (x, 64.0), tg)
        z = s.feed(page, "0V", (x, 100.0), down=True)
        s.wire(page, f"{c}:{p1}", f"{ch}:1", 0.75)
        s.wire(page, f"{c}:{p2}", f"{z}:1", 0.75)
        s.device(tg, desc, article=art)
    # A5: four transmitters
    page = s.page("Analog inputs")
    tnames = ["Raw water level", "Process tank level", "Header pressure", "Blower air flow"]
    for j in range(4):
        x = 60.0 + 80 * j
        tg = s.tag(f"B{9 + j}")
        f = s.feed(page, "+24V.IN", (x, 24.0))
        tp = s.term(page, x1, f"B{9 + j}+", (x, 44.0))
        tr = s.sym(page, "iec/sensors/transmitter", (x, 76.0), tg)
        tm = s.term(page, x1, f"B{9 + j}-", (x + 24, 100.0))
        ch = s.channel(page, card("A5"), f"AI {j}", "iec/plc/analog_input", (x + 24, 124.0))
        s.wire(page, f"{f}:1", f"{tp}:1", 0.75)
        s.wire(page, f"{tp}:2", f"{tr}:+", 0.75)
        s.wire(page, f"{tr}:-", f"{tm}:1", 0.75, [(x + 8, 68.0), (x + 24, 68.0)])
        s.wire(page, f"{tm}:2", f"{ch}:1", 0.75)
        s.device(tg, tnames[j], article="TRANSMITTER-420MA")


# -- safety relay chains (drawn like examples/crane-cabinet page 1; the relay is the "safety-relay-2ch" cog) ------
def safety_articles(s: Spec):
    s.article("LAMP-22MM-RED-24V", "Signal lamp 22 mm, red, 24 V DC", (30, 30, 60), 0.5, {"max_ambient_c": 60.0})


def safety_area(s, area, title):
    """One page: two dual-channel emergency stops into a safety relay with monitored reset, two contactors
    in redundancy fed from its 13-14 and 23-24, their mirror contacts in the reset loop, and the area supply
    `+24V.S<area>` switched through both contactors."""
    a = area
    pot = f"AREA{a}.24V"
    page = s.page(f"Safety relay: {title}")
    t = s.tag
    k, kc1, kc2 = f"K{a}", f"K{90 + 2 * a - 1}", f"K{90 + 2 * a}"
    e1, e2, rs = f"S{40 + 2 * a - 1}", f"S{40 + 2 * a}", f"S{50 + a}"
    w = lambda p1, p2, via=None: s.wire(page, p1, p2, 0.75, via)
    f24 = s.feed(page, "+24V", (40.0, 70.0))
    f0 = s.feed(page, "0V", (40.0, 140.0), down=True)
    s1 = s.sym(page, "iec/safety/emergency_stop_2ch", (130.0, 30.0), f"{s.plant}+FLD-{e1}")
    s2 = s.sym(page, "iec/safety/emergency_stop_2ch", (190.0, 30.0), f"{s.plant}+FLD-{e2}")
    kr = s.sym(page, "iec/safety/relay", (40.0, 100.0), t(k))
    w(f"{f24}:1", f"{kr}:A1")
    w(f"{kr}:A2", f"{f0}:1")
    w(f"{kr}:S11", f"{s1}:11")
    w(f"{s1}:12", f"{s2}:11")
    w(f"{s2}:12", f"{kr}:S12")
    w(f"{kr}:S21", f"{s1}:21")
    w(f"{s1}:22", f"{s2}:21")
    w(f"{s2}:22", f"{kr}:S22")
    fr = s.feed(page, "+24V", (260.0, 24.0))
    n1 = s.sym(page, "iec/contacts/nc", (260.0, 40.0), t(kc1))
    n2 = s.sym(page, "iec/contacts/nc", (260.0, 64.0), t(kc2))
    rb = s.sym(page, "iec/operators/pushbutton_no", (260.0, 88.0), t(rs))
    w(f"{fr}:1", f"{n1}:11")
    w(f"{n1}:12", f"{n2}:11")
    w(f"{n2}:12", f"{rb}:13")
    w(f"{rb}:14", f"{kr}:S34")
    a13 = s.feed(page, "+24V", (56.0, 140.0), down=True)
    a23 = s.feed(page, "+24V", (72.0, 140.0), down=True)
    w(f"{a13}:1", f"{kr}:13")
    w(f"{a23}:1", f"{kr}:23")
    # The relay's signalling contact 41-42 (closed while the area is stopped) goes to two customer
    # terminals; their field side carries a signal potential of its own, like the bus terminals of the PLC.
    strip = s.strip(1)
    for i, (pin, side) in enumerate((("41", "A"), ("42", "B"))):
        sp = f"STOP{a}.{side}"
        s.potential(sp, "signal")
        tt = s.term(page, strip, f"{a}{side}", (104.0 + 8 * i, 148.0))
        fd = s.feed(page, sp, (104.0 + 8 * i, 176.0), down=True)
        w(f"{kr}:{pin}", f"{tt}:1")
        w(f"{tt}:2", f"{fd}:1")
    c1 = s.sym(page, "iec/coils/contactor", (120.0, 180.0), t(kc1))
    c2 = s.sym(page, "iec/coils/contactor", (150.0, 180.0), t(kc2))
    w(f"{kr}:14", f"{c1}:A1")
    w(f"{kr}:24", f"{c2}:A1")
    for x, sym in ((120.0, c1), (150.0, c2)):
        z = s.feed(page, "0V", (x, 204.0), down=True)
        w(f"{sym}:A2", f"{z}:1")
    fs = s.feed(page, "+24V", (260.0, 150.0))
    p1 = s.sym(page, "iec/contacts/no", (260.0, 166.0), t(kc1))
    p2 = s.sym(page, "iec/contacts/no", (260.0, 190.0), t(kc2))
    out = s.supply(page, pot, (260.0, 222.0), down=True)
    w(f"{fs}:1", f"{p1}:23")
    w(f"{p1}:24", f"{p2}:23")
    w(f"{p2}:24", f"{out}:1")
    s.device(t(k), f"Safety relay {title}", catalog=("Pilz", "777313"),
             text_props={"sim.cog": "safety-relay-2ch.cog.toml"})
    for tg, d in ((e1, "Emergency stop 1"), (e2, "Emergency stop 2")):
        s.device(f"{s.plant}+FLD-{tg}", f"{d} {title}", article="ESTOP-22MM-2NC")
    s.device(t(rs), f"Reset {title}", catalog=CAT["start"])
    for tg, d in ((kc1, "Safety contactor A"), (kc2, "Safety contactor B")):
        s.device(t(tg), f"{d} {title}", catalog=CAT["k_4kw"])
