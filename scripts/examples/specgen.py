"""Small helper library that writes a KoperCAD example spec folder (example.toml, devices.toml,
drawing.toml, wiring.toml, cabinet.toml) from feeder templates. Standard library only.

The templates copy the drawing idioms of the hand-built examples (`examples/motor-control-centre`,
`examples/pump-station`): motor protection breaker, contactor, terminals, motor; control column with
stop, start, hold contact, breaker auxiliary contact, coil and running lamp.
"""
import os

REASON = "no maker part chosen; planning values only (the starter catalogue holds no article of this rating)"


def q(s):
    return '"' + str(s).replace("\\", "\\\\").replace('"', '\\"') + '"'


def num(v):
    return repr(float(v))


class Spec:
    def __init__(self, ident, name, description, plant, cabinet="+CAB", supply_v=400.0, ik_ka=10.0,
                 default_mm2=0.75):
        self.id, self.name, self.description = ident, name, description
        self.plant, self.cabinet = plant, cabinet
        self.supply_v, self.ik_ka, self.default_mm2 = supply_v, ik_ka, default_mm2
        self.potentials = []
        self.pages = []
        self.strips = {}
        self.elements = []
        self.wires = []
        self.cables = []
        self.articles = {}
        self.devices = []
        self.cable_parts = []
        self.blocks = []
        self.cards = []
        self.properties = {}  # project properties (cog programs): name -> literal text
        self.rungs = []
        self.n = 0
        self.cab = plant + cabinet
        self.cur = self.cab  # the section whose tags, pages and strips are being drawn
        for pot, kind in [("L1", "line"), ("L2", "line"), ("L3", "line"), ("N", "neutral"),
                          ("PE", "protective_earth"), ("+24V", "dc_positive"), ("0V", "dc_negative")]:
            self.potentials.append((pot, kind))

    # -- identity -----------------------------------------------------------------------------
    def eid(self, prefix="e"):
        self.n += 1
        return f"{prefix}{self.n}"

    def tag(self, letter_number):
        return f"{self.cur}-{letter_number}"

    # -- structure ----------------------------------------------------------------------------
    def page(self, title):
        name = str(len(self.pages) + 1)
        self.pages.append((name, title, self.cur))
        return name

    def strip(self, number):
        tag = f"{self.cur}-X{number}"
        self.strips.setdefault(tag, 0)
        return tag

    def potential(self, name, kind="signal"):
        if all(p[0] != name for p in self.potentials):
            self.potentials.append((name, kind))

    # -- elements -----------------------------------------------------------------------------
    def sym(self, page, symbol, at, tag):
        i = self.eid("s")
        self.elements.append(dict(kind="symbol", page=page, id=i, symbol=symbol, at=at, tag=tag))
        return i

    def feed(self, page, pot, at, down=False, pe=False):
        i = self.eid("f")
        e = dict(kind="feed", page=page, id=i, potential=pot, at=at)
        if down:
            e["down"] = True
        if pe:
            e["pe"] = True
        self.elements.append(e)
        return i

    def supply(self, page, pot, at, down=False):
        """A feed, or for an area supply (`AREAn.24V`) an interruption point: the safety output
        reaches the feeders by name and is not a source."""
        if not pot.startswith("AREA"):
            return self.feed(page, pot, at, down=down)
        i = self.eid("f")
        e = dict(kind="interruption", page=page, id=i, name=pot, at=at)
        if not down:
            e["leaves_down"] = True
        self.elements.append(e)
        return i

    def term(self, page, strip, name, at, symbol="terminal"):
        i = self.eid("t")
        self.strips[strip] = self.strips.get(strip, 0) + 1
        e = dict(kind="terminal", page=page, id=i, strip=strip, name=name, at=at)
        if symbol != "terminal":
            e["symbol"] = symbol
        self.elements.append(e)
        return i

    def channel(self, page, card, channel, symbol, at):
        """A PLC channel symbol (`DI 3`, `DQ 0`, `AI 1`) of a card declared with `plc_card`."""
        i = self.eid("s")
        self.elements.append(dict(kind="channel", page=page, id=i, card=card, channel=channel, symbol=symbol, at=at))
        return i

    def junction(self, page, at):
        i = self.eid("j")
        self.elements.append(dict(kind="junction", page=page, id=i, at=at))
        return i

    def wire(self, page, a, b, mm2=None, via=None, cable=None):
        self.wires.append(dict(page=page, a=a, b=b, mm2=mm2, via=via or [], cable=cable))

    # -- parts --------------------------------------------------------------------------------
    def article(self, aid, description, size, loss_w, props=None):
        self.articles[aid] = (description, size, loss_w, props or {})
        return aid

    def device(self, tag, description, article=None, catalog=None, props=None, text_props=None):
        self.devices.append((tag, description, article, catalog, props or {}, text_props or {}))

    def plc_card(self, tag, description, channels, order, part_description, loss_w, slot):
        self.cards.append((tag, description, channels, order, part_description, loss_w, slot))

    def cable(self, tag, cores, mm2, length, description, article=None, catalog=None, shields=None):
        self.cables.append((tag, cores, mm2, length, description, shields or []))
        self.cable_parts.append((tag, article, catalog))

    # -- output -------------------------------------------------------------------------------
    def write(self, folder, cabinet_text, readme):
        os.makedirs(folder, exist_ok=True)
        w = lambda name, text: open(os.path.join(folder, name), "w", encoding="utf-8", newline="\n").write(text)
        out = ["schema = 1", f"id = {q(self.id)}", f"name = {q(self.name)}",
               f"description = {q(self.description)}", f"plant = {q(self.plant)}",
               f"cabinet = {q(self.cabinet)}", f"supply_v = {num(self.supply_v)}",
               f"short_circuit_ka = {num(self.ik_ka)}", f"default_mm2 = {num(self.default_mm2)}", ""]
        for name, kind in self.potentials:
            out += ["[[potential]]", f"name = {q(name)}", f"kind = {q(kind)}", ""]
        for name, title, where in self.pages:
            out += ["[[page]]", f"name = {q(name)}", f"title = {q(title)}",
                    f"structure = {q(where)}", ""]
        for tag, blocks in self.strips.items():
            out += ["[[strip]]", f"tag = {q(tag)}", f"blocks = {blocks}", ""]
        if self.properties:
            out += ["[properties]"]
            for k, v in self.properties.items():
                out += [f"{q(k)} = '''{v}'''"]
            out.append("")
        w("example.toml", "\n".join(out))

        out = []
        for aid, (desc, size, loss, props) in self.articles.items():
            out += ["[[article]]", f"id = {q(aid)}", f"description = {q(desc)}",
                    "size = [" + ", ".join(num(x) for x in size) + "]", f"loss_w = {num(loss)}",
                    "generic = true", f"reason = {q(REASON)}", ""]
            if props:
                out.append("[article.props]")
                out += [f"{k} = {num(v)}" for k, v in props.items()]
                out.append("")
        for tag, desc, art, cat, props, tprops in self.devices:
            out += ["[[device]]", f"tag = {q(tag)}", f"description = {q(desc)}"]
            if art:
                out.append(f"article = {q(art)}")
            else:
                out.append(f"catalog = [{q(cat[0])}, {q(cat[1])}]")
            if props:
                out.append("[device.props]")
                out += [f"{k} = {num(v)}" for k, v in props.items()]
            if tprops:
                out.append("[device.text_props]")
                out += [f"{q(k)} = {q(v)}" for k, v in tprops.items()]
            out.append("")
        for tag, desc, channels, order, pdesc, loss, slot in self.cards:
            out += ["[[card]]", f"tag = {q(tag)}", f"description = {q(desc)}", f"channels = {q(channels)}",
                    f"order = {q(order)}", f"part_description = {q(pdesc)}", f"loss_w = {num(loss)}",
                    'station = ""', f"slot = {slot}", ""]
        for tag, art, cat in self.cable_parts:
            out += ["[[cable_part]]", f"tag = {q(tag)}"]
            out.append(f"article = {q(art)}" if art else f"catalog = [{q(cat[0])}, {q(cat[1])}]")
            out.append("")
        w("devices.toml", "\n".join(out))

        out = []
        for b in self.blocks:
            out += ["[[block]]"] + [f"{k} = {q(v) if isinstance(v, str) else num(v)}" for k, v in b.items()] + [""]
        for e in self.elements:
            out.append("[[element]]")
            for k in ("kind", "page", "id", "card", "channel", "symbol", "potential", "strip", "name"):
                if k in e:
                    out.append(f"{k} = {q(e[k])}")
            if "tag" in e:
                out.append(f"tag = {q(e['tag'])}")
            if "symbol" in e and e["kind"] == "terminal":
                pass
            out.append(f"at = [{num(e['at'][0])}, {num(e['at'][1])}]")
            if e["kind"] == "channel":
                out.append("rotation = 0")
            if e.get("leaves_down"):
                out.append("leaves_down = true")
            if e.get("down"):
                out.append("down = true")
            if e.get("pe"):
                out.append("pe = true")
            out.append("")
        w("drawing.toml", "\n".join(out))

        out = []
        for wr in self.wires:
            out += ["[[wire]]", f"page = {q(wr['page'])}", f"from = {q(wr['a'])}", f"to = {q(wr['b'])}"]
            if wr["mm2"] is not None:
                out.append(f"mm2 = {num(wr['mm2'])}")
            if wr["via"]:
                out.append("via = [" + ", ".join(f"[{num(x)}, {num(y)}]" for x, y in wr["via"]) + "]")
            if wr["cable"]:
                out.append(f"cable = {q(wr['cable'])}")
            out.append("")
        for tag, cores, mm2, length, desc, shields in self.cables:
            out += ["[[cable]]", f"tag = {q(tag)}", "cores = [" + ", ".join(q(c) for c in cores) + "]",
                    f"mm2 = {num(mm2)}", f"length_m = {num(length)}", f"description = {q(desc)}"]
            if shields:
                out.append("shields = [" + ", ".join(q(c) for c in shields) + "]")
            out.append("")
        w("wiring.toml", "\n".join(out))
        w("cabinet.toml", cabinet_text)
        w("README.md", readme)
