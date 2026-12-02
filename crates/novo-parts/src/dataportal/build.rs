//! Part of the former single-file `dataportal.rs`; no behaviour change.

use super::*;

impl Build {
    pub(super) fn unknown(&mut self, kind: &str, name: &str) {
        *self
            .out
            .unrecognised
            .entry(format!("{kind}/{name}"))
            .or_default() += 1;
    }

    pub(super) fn manufacturer(&mut self, el: &Node) {
        let mut records: Vec<&Node> = vec![el];
        if !el.children.is_empty() {
            records = el.children.iter().collect();
        }
        for r in records {
            let mut short = None;
            let mut long = None;
            for (k, v) in &r.attrs {
                let k = norm(k);
                if k.contains("short") || k == "id" || k == "code" {
                    short = Some(v.clone());
                } else if k.contains("long") || k == "name" || k == "manufacturername" {
                    long = Some(v.clone());
                }
            }
            if let (Some(s), Some(l)) = (short, long)
                && !s.is_empty()
                && !l.is_empty()
            {
                self.makers.insert(s.to_ascii_uppercase(), l);
            }
        }
    }

    pub(super) fn property_definition(&mut self, el: &Node) {
        let mut records: Vec<&Node> = vec![el];
        if !el.children.is_empty() {
            records = el.children.iter().collect();
        }
        for r in records {
            let id = r.attr("id").or_else(|| r.attr("propertyid"));
            let name = r
                .attr("name")
                .or_else(|| r.attr("displayname"))
                .or_else(|| r.attr("text"));
            if let (Some(i), Some(n)) = (id, name) {
                self.prop_names.insert(i.to_owned(), n.to_owned());
            }
        }
    }

    pub(super) fn part(&mut self, file: &str, el: &Node, units: &Units, default_maker: &str) {
        // Attributes of the part and its `property` children.
        let mut props: Vec<(String, String)> = el.attrs.clone();
        for c in &el.children {
            if matches!(c.name.as_str(), "property" | "prop" | "attribute") {
                let key = ["id", "propertyid", "name", "key"]
                    .iter()
                    .find_map(|a| c.attr(a));
                let value = c
                    .attr("value")
                    .map(str::to_owned)
                    .or_else(|| (!c.text.is_empty()).then(|| c.text.clone()));
                if let (Some(k), Some(v)) = (key, value) {
                    let k = self
                        .prop_names
                        .get(k)
                        .cloned()
                        .unwrap_or_else(|| k.to_owned());
                    props.push((k, v));
                }
            } else {
                self.unknown("part", &c.name);
            }
        }

        let mut f: BTreeMap<&'static str, String> = BTreeMap::new();
        let mut rest: Vec<(String, String)> = Vec::new();
        for (k, v) in props {
            if v.is_empty() {
                continue;
            }
            match part_field(&norm(&k)) {
                Some(name) => {
                    f.entry(name).or_insert(v);
                }
                None => rest.push((k, v)),
            }
        }

        // Identity.
        let partnr = f
            .get("partnr")
            .cloned()
            .or_else(|| f.get("order").cloned())
            .unwrap_or_else(|| stem_of(file));
        let (prefix, article) = split_id(&partnr);
        let order = f
            .get("order")
            .cloned()
            .unwrap_or_else(|| article.to_owned());
        if order.trim().is_empty() {
            self.out.skipped.push(format!(
                "{file} (line {}): the part has no part number",
                el.line
            ));
            return;
        }
        let maker = f
            .get("manufacturer")
            .map(|m| m.trim().to_owned())
            .filter(|m| !m.is_empty())
            .map(|m| {
                self.makers
                    .get(&m.to_ascii_uppercase())
                    .cloned()
                    .or_else(|| maker_for_code(&m))
                    .unwrap_or(m)
            })
            .or_else(|| prefix.and_then(|p| self.makers.get(&p.to_ascii_uppercase()).cloned()))
            .or_else(|| prefix.and_then(maker_for_code))
            .or_else(|| (!default_maker.trim().is_empty()).then(|| default_maker.trim().to_owned()))
            .or_else(|| prefix.map(str::to_owned));
        let Some(maker) = maker else {
            self.out.skipped.push(format!(
                "{file} (line {}): no manufacturer in the part, its number or the file name; choose one for the import",
                el.line
            ));
            return;
        };
        let maker = canonical_maker(&maker);
        if prefix.is_some() && !f.contains_key("manufacturer") && !default_maker.trim().is_empty() {
            note_once(
                &mut self.out.assumed,
                "Parts whose file names a maker code (like WAGO.…) and no manufacturer took the maker chosen for the import.",
            );
        }

        let mut part = CatalogPart::new(maker, order.trim());
        part.type_number = f.get("type").cloned().unwrap_or_default();

        // Text in several languages.
        let mut texts: Vec<(String, String)> = Vec::new();
        for key in ["descr1", "descr2", "descr3"] {
            if let Some(v) = f.get(key) {
                let t = multilingual(v);
                if key == "descr1" {
                    texts = t;
                } else if let Some((_, extra)) = preferred(&t) {
                    part.data
                        .insert(format!("eplan.{key}"), Value::Text(extra.clone()));
                }
            }
        }
        if let Some((chosen, text)) = preferred(&texts) {
            part.description = text.clone();
            for (lang, t) in &texts {
                if lang != chosen && !lang.is_empty() {
                    let short = lang
                        .split(['_', '-'])
                        .next()
                        .unwrap_or(lang)
                        .to_ascii_lowercase();
                    part.data
                        .insert(format!("description_{short}"), Value::Text(t.clone()));
                }
            }
        }

        // Identification.
        if let Some(g) = f.get("gtin") {
            let digits: String = g.chars().filter(char::is_ascii_digit).collect();
            if !digits.is_empty() {
                part.data.insert("gtin".into(), Value::Text(digits));
            }
        }
        if let Some(u) = f.get("datasheet") {
            part.data
                .insert("datasheet_url".into(), Value::Text(u.clone()));
        }
        if let Some(e) = f.get("eclass") {
            part.class.eclass = Some(e.trim().to_owned());
        }
        if let Some(e) = f.get("erp") {
            part.data
                .insert("eplan.erpnr".into(), Value::Text(e.clone()));
        }
        for key in ["picture", "macro", "productgroup"] {
            if let Some(v) = f.get(key) {
                part.data
                    .insert(format!("eplan.{key}"), Value::Text(v.clone()));
            }
        }
        part.data
            .insert("eplan.partnr".into(), Value::Text(partnr.clone()));

        // Size and weight.
        let dim = |k: &str| f.get(k).and_then(|v| length_mm(v, units.length));
        match (dim("width"), dim("height"), dim("depth")) {
            (Some(width_mm), Some(height_mm), Some(depth_mm)) => {
                part.dimensions = Some(Dimensions {
                    width_mm,
                    height_mm,
                    depth_mm,
                });
            }
            (w, h, d) => {
                for (key, v) in [("width_mm", w), ("height_mm", h), ("depth_mm", d)] {
                    if let Some(v) = v {
                        part.data.insert(key.into(), Value::Float(v));
                    }
                }
            }
        }
        if let Some(w) = f.get("weight").and_then(|v| {
            let q = parse_quantity(v)?;
            let f = match q.unit.as_str() {
                "" => units.weight,
                "kg" => 1.0,
                "g" => 0.001,
                _ => return None,
            };
            Some(q.low * f)
        }) {
            part.data.insert("weight_kg".into(), Value::Float(w));
        }

        // Electrical data and everything else.
        for (k, v) in rest {
            if !self.electrical(&mut part, &k, &v) {
                self.unknown("part", &k);
                part.data
                    .insert(format!("eplan.{}", key_text(&k)), Value::Text(v));
            }
        }

        let mut ids = BTreeSet::new();
        ids.insert(normalize_code(&partnr));
        ids.insert(normalize_code(&part.order_number));
        ids.insert(normalize_code(&stem_of(file)));
        let mut list_refs = BTreeSet::new();
        for (k, v) in &el.attrs {
            if norm(k).contains("accessor") {
                for name in v.split([';', ',']) {
                    let n = normalize_code(name.trim());
                    if !n.is_empty() {
                        list_refs.insert(n);
                    }
                }
            }
        }
        part.provenance = Some(Provenance {
            source: PORTAL_SOURCE.into(),
            file: file.to_owned(),
            imported: self.today.clone(),
            licence_note: "Maker data from the user's own file; not for redistribution.".into(),
        });
        let index = self.drafts.len();
        for id in &ids {
            self.by_id
                .entry(id.clone())
                .and_modify(|e| {
                    if *e != Some(index) {
                        *e = None;
                    }
                })
                .or_insert(Some(index));
        }
        self.drafts.push(Draft {
            part,
            list_refs,
            file: file.to_owned(),
        });
    }

    /// Maps an electrical value to a catalog key. Returns false when the
    /// attribute is not one it knows.
    pub(super) fn electrical(&self, part: &mut CatalogPart, key: &str, value: &str) -> bool {
        let k = norm(key);
        let put = |part: &mut CatalogPart, name: &str, dim: Dim| -> bool {
            match quantity_in(value, dim) {
                Some((low, _)) => {
                    part.data.insert(name.into(), Value::Float(low));
                    part.sources.insert(name.into(), DataSource::MakerDatasheet);
                    true
                }
                None => false,
            }
        };
        if k.contains("coil") {
            let name = if k.contains("freq") || k.ends_with("hz") {
                // `50`, `50/60` or `50 Hz`: kept as the maker wrote it when
                // it is not one number.
                let t = value
                    .trim()
                    .trim_end_matches("Hz")
                    .trim_end_matches("hz")
                    .trim();
                if !t.chars().any(|c| c.is_ascii_digit()) {
                    return false;
                }
                let v = number(t)
                    .filter(|_| !t.contains('/'))
                    .map_or_else(|| Value::Text(t.to_owned()), Value::Float);
                part.data.insert(keys::COIL_HZ.into(), v);
                part.sources
                    .insert(keys::COIL_HZ.into(), DataSource::MakerDatasheet);
                return true;
            } else if k.contains("voltage") {
                eng::COIL_VOLTAGE_V
            } else if k.ends_with("type") || k.ends_with("kind") {
                // Only a current type (AC, DC, AC/DC, UC); `coilcurrent="20 mA"`
                // is a current, not a type.
                let t = value.trim();
                let up = t.to_ascii_uppercase();
                if !matches!(up.as_str(), "AC" | "DC" | "AC/DC" | "DC/AC" | "UC") {
                    return false;
                }
                part.data
                    .insert(keys::COIL_KIND.into(), Value::Text(t.to_owned()));
                return true;
            } else {
                return false;
            };
            return put(part, name, Dim::Voltage);
        }
        if matches!(
            k.as_str(),
            "poles" | "numberofpoles" | "polecount" | "polenumber"
        ) {
            return match count(value) {
                Some(n) => {
                    part.data
                        .insert(eng::POLES.into(), Value::Int(i64::from(n)));
                    part.sources
                        .insert(eng::POLES.into(), DataSource::MakerDatasheet);
                    true
                }
                None => false,
            };
        }
        if k.contains("contact") {
            let aux = k.contains("aux");
            // Ratings such as `auxcontactsbreakingcapacity="10 A"` are not counts.
            let rating = ["capacity", "current", "rating", "voltage"]
                .iter()
                .any(|w| k.contains(w));
            let nc = !rating && (k.ends_with("nc") || k.ends_with("normallyclosed"));
            let no = !rating && (k.ends_with("no") || k.ends_with("normallyopen"));
            let name = match (aux, no, nc) {
                (true, true, false) => Some(keys::AUX_NO),
                (true, false, true) => Some(keys::AUX_NC),
                (false, true, false) if k.contains("main") || !k.contains("aux") => {
                    Some(keys::MAIN_NO)
                }
                _ => None,
            };
            // A count carries no unit.
            let plain = value.trim().chars().all(|c| c.is_ascii_digit());
            return match (name, count(value).filter(|_| plain)) {
                (Some(name), Some(n)) => {
                    part.data.insert(name.into(), Value::Int(i64::from(n)));
                    part.sources.insert(name.into(), DataSource::MakerDatasheet);
                    true
                }
                // `1 NO + 1 NC` in one value: the description reads that text.
                (None, _) if aux && !rating && !value.trim().is_empty() => {
                    part.data.insert(
                        "auxiliary_contacts".into(),
                        Value::Text(value.trim().to_owned()),
                    );
                    true
                }
                _ => false,
            };
        }
        if k.contains("powerdissipation") || k.contains("powerloss") {
            return put(part, eng::POWER_LOSS_W, Dim::PowerW);
        }
        if k.contains("current") && (k.contains("iec") || k.contains("rated")) {
            return put(part, eng::RATED_CURRENT_A, Dim::Current);
        }
        if k.contains("voltage") && (k.contains("rated") || k.contains("iec")) {
            return put(part, "rated_voltage_v", Dim::Voltage);
        }
        if (k.contains("crosssection") || k.contains("conductorsection")) && !k.contains("awg") {
            return match bound(&k) {
                Some(Bound::Min) => put(part, "section_min_mm2", Dim::Area),
                Some(Bound::Max) => put(part, "section_max_mm2", Dim::Area),
                None => false,
            };
        }
        false
    }

    /// The draft a companion file belongs to.
    pub(super) fn owner(&self, ids: &[String]) -> Option<usize> {
        for id in ids {
            let n = normalize_code(id);
            if let Some(Some(i)) = self.by_id.get(&n) {
                return Some(*i);
            }
            let (_, rest) = split_id(id);
            if let Some(Some(i)) = self.by_id.get(&normalize_code(rest)) {
                return Some(*i);
            }
        }
        None
    }

    pub(super) fn owner_ids(file: &str, header: &Node) -> Vec<String> {
        let mut ids: Vec<String> = header
            .attrs
            .iter()
            .filter(|(k, _)| {
                matches!(
                    norm(k).as_str(),
                    "partnr"
                        | "partnumber"
                        | "part"
                        | "partid"
                        | "partname"
                        | "article"
                        | "ordernr"
                        | "reference"
                )
            })
            .map(|(_, v)| v.clone())
            .collect();
        ids.push(stem_of(file));
        ids
    }

    pub(super) fn connection_points(&mut self, file: &str, el: &Node, units: &Units) {
        let ids = Self::owner_ids(file, el);
        let mut records: Vec<&Node> = Vec::new();
        if el.children.is_empty() {
            records.push(el);
        } else {
            el.leaves(&mut records);
        }
        let mut terminals = Vec::new();
        for r in records {
            if let Some(t) = self.terminal(r, units) {
                terminals.push(t);
            }
        }
        let Some(i) = self.owner(&ids) else {
            self.unattached(file, Kind::ConnectionPoints, &ids);
            return;
        };
        let draft = &mut self.drafts[i];
        // A second file for the same part replaces nothing: names that are
        // already there are skipped.
        for t in terminals {
            if draft.part.terminals.iter().any(|x| x.name == t.name) {
                continue;
            }
            draft.part.terminals.push(t);
        }
        // Estimated, not the maker's, until the reader has met a real maker
        // file: the wire checks then only warn about a too-large wire.
        if draft.part.terminals.iter().any(|t| t.wire_mm2.is_some()) {
            draft
                .part
                .sources
                .insert("connection_data".into(), DataSource::Estimated);
        }
    }

    pub(super) fn terminal(&mut self, r: &Node, units: &Units) -> Option<PartTerminal> {
        let mut t = PartTerminal::default();
        let mut pos: [Option<f64>; 3] = [None; 3];
        let mut dir: [Option<f64>; 3] = [None; 3];
        let (mut s_lo, mut s_hi): (Option<f64>, Option<f64>) = (None, None);
        let (mut a_lo, mut a_hi): (Option<f64>, Option<f64>) = (None, None);
        let (mut t_lo, mut t_hi): (Option<f64>, Option<f64>) = (None, None);
        for (key, v) in &r.attrs {
            if v.is_empty() {
                continue;
            }
            let k = norm(key);
            let axis = |c: char| match c {
                'x' => 0,
                'y' => 1,
                _ => 2,
            };
            match terminal_field(&k) {
                Some(TField::Name) => t.name = v.clone(),
                Some(TField::Pos(c)) => pos[axis(c)] = length_mm(v, units.length),
                Some(TField::Dir(c)) => dir[axis(c)] = number(v),
                Some(TField::Strip) => t.strip_mm = length_mm(v, units.length),
                Some(TField::Torque) => {
                    if let Some((lo, hi)) = torque_nm(v) {
                        match bound(&k) {
                            Some(Bound::Min) => t_lo = Some(lo),
                            Some(Bound::Max) => t_hi = Some(hi),
                            None => {
                                t_lo = Some(lo);
                                t_hi = Some(hi);
                            }
                        }
                    }
                }
                Some(TField::Awg) => {
                    if let Some(q) = parse_quantity(v) {
                        match bound(&k) {
                            Some(Bound::Min) => a_lo = Some(q.low),
                            Some(Bound::Max) => a_hi = Some(q.high),
                            None => {
                                a_lo = Some(q.low);
                                a_hi = Some(q.high);
                            }
                        }
                    }
                }
                Some(TField::Section) => {
                    if let Some((lo, hi)) = quantity_in(v, Dim::Area) {
                        match bound(&k) {
                            Some(Bound::Min) => s_lo = Some(lo),
                            Some(Bound::Max) => s_hi = Some(hi),
                            None => {
                                s_lo = Some(lo);
                                s_hi = Some(hi);
                            }
                        }
                    }
                }
                Some(TField::WireCount) => {
                    t.max_wires = count(v).and_then(|n| u8::try_from(n).ok())
                }
                Some(TField::Kind) => t.kind = connection_kind(v),
                None => {
                    self.unknown("connection point", key);
                    t.extra.insert(key.clone(), v.clone());
                }
            }
        }
        if t.name.is_empty() {
            return None;
        }
        if let [Some(x), Some(y), Some(z)] = pos {
            t.maker_position_mm = Some([x, y, z]);
        } else if let [Some(x), Some(y), None] = pos {
            t.maker_position_mm = Some([x, y, 0.0]);
        }
        if let [Some(x), Some(y), Some(z)] = dir {
            t.direction = Some([x, y, z]);
        }
        t.wire_mm2 = match (s_lo, s_hi) {
            (Some(a), Some(b)) => Some((a.min(b), a.max(b))),
            (Some(a), None) | (None, Some(a)) => Some((a, a)),
            _ => None,
        };
        t.awg = match (a_lo, a_hi) {
            (Some(a), Some(b)) => Some((a, b)),
            (Some(a), None) | (None, Some(a)) => Some((a, a)),
            _ => None,
        };
        t.torque_nm = match (t_lo, t_hi) {
            (Some(a), Some(b)) => Some((a.min(b), a.max(b))),
            (Some(a), None) | (None, Some(a)) => Some((a, a)),
            _ => None,
        };
        Some(t)
    }

    pub(super) fn construction(&mut self, file: &str, el: &Node, units: &Units) {
        let ids = Self::owner_ids(file, el);
        let mut records: Vec<&Node> = Vec::new();
        if el.children.is_empty() {
            records.push(el);
        } else {
            el.leaves(&mut records);
        }
        let mut holes = Vec::new();
        for r in records {
            match self.hole(r, units) {
                Some(h) => holes.push(h),
                None => {
                    for (k, _) in &r.attrs {
                        self.unknown("construction", k);
                    }
                }
            }
        }
        let Some(i) = self.owner(&ids) else {
            self.unattached(file, Kind::Construction, &ids);
            return;
        };
        let draft = &mut self.drafts[i];
        if draft.part.drilling.is_empty() && !holes.is_empty() {
            draft.part.drilling = holes;
            // The hand drilling plan labels these rows as the maker's data.
            draft
                .part
                .data
                .insert("drill_basis".into(), Value::Text("maker".into()));
        }
    }

    pub(super) fn hole(&mut self, r: &Node, units: &Units) -> Option<DrillHole> {
        let mut h = DrillHole::default();
        let (mut x, mut y) = (None, None);
        let (mut count_n, mut dx, mut dy) = (None, None, None);
        let mut any_spacing = false;
        for (key, v) in &r.attrs {
            if v.is_empty() {
                continue;
            }
            let k = norm(key);
            if matches!(k.as_str(), "x" | "posx" | "xpos" | "positionx") {
                x = length_mm(v, units.length);
            } else if matches!(k.as_str(), "y" | "posy" | "ypos" | "positiony") {
                y = length_mm(v, units.length);
            } else if k.contains("diameter") || matches!(k.as_str(), "d" | "dia" | "drill") {
                h.diameter_mm = length_mm(v, units.length);
            } else if matches!(
                k.as_str(),
                "type" | "kind" | "holetype" | "drilltype" | "name"
            ) {
                h.kind = v.clone();
            } else if (k.contains("repeat")
                || k.contains("distance")
                || k.contains("spacing")
                || k.contains("pitch")
                || k.contains("step"))
                && (k.ends_with('x') || k.contains("x"))
                && !k.contains("count")
                && !k.contains("number")
            {
                dx = length_mm(v, units.length);
                any_spacing = true;
            } else if (k.contains("repeat")
                || k.contains("distance")
                || k.contains("spacing")
                || k.contains("pitch")
                || k.contains("step"))
                && k.contains('y')
                && !k.contains("count")
                && !k.contains("number")
            {
                dy = length_mm(v, units.length);
                any_spacing = true;
            } else if k.contains("repeat")
                || k.contains("count")
                || k.contains("number")
                || k.contains("quantity")
            {
                count_n = count(v);
            } else {
                self.unknown("construction", key);
            }
        }
        let (x, y) = (x?, y?);
        h.x_mm = x;
        h.y_mm = y;
        if let Some(n) = count_n.filter(|n| *n > 1) {
            if n > MAX_REPEAT {
                self.unknown("construction", "repeat count over 1000");
            } else {
                h.repeat = Some(DrillRepeat {
                    count: n,
                    dx_mm: dx.unwrap_or(0.0),
                    dy_mm: dy.unwrap_or(0.0),
                });
            }
        } else if any_spacing && count_n.is_none() {
            self.unknown("construction", "repeat spacing without a count");
        }
        Some(h)
    }

    pub(super) fn accessory_list(&mut self, file: &str, el: &Node) {
        let ids = Self::owner_ids(file, el);
        let mut records: Vec<&Node> = Vec::new();
        if el.children.is_empty() {
            records.push(el);
        } else {
            el.leaves(&mut records);
        }
        let mut found: Vec<Accessory> = Vec::new();
        for r in records {
            if let Some(a) = self.accessory(r, &ids) {
                found.push(a);
            }
        }
        // Lists the parts name, then the list that carries the part's own name.
        let list_names: Vec<String> = ids.iter().map(|i| normalize_code(i)).collect();
        let mut owners: Vec<usize> = self
            .drafts
            .iter()
            .enumerate()
            .filter(|(_, d)| list_names.iter().any(|n| d.list_refs.contains(n)))
            .map(|(i, _)| i)
            .collect();
        if owners.is_empty()
            && let Some(i) = self.owner(&ids)
        {
            owners.push(i);
        }
        if owners.is_empty() {
            self.unattached(file, Kind::AccessoryList, &ids);
            return;
        }
        for i in owners {
            let draft = &mut self.drafts[i];
            for a in &found {
                if !draft.part.accessories.iter().any(|x| x.part == a.part) {
                    draft.part.accessories.push(a.clone());
                }
            }
        }
    }

    pub(super) fn accessory(&mut self, r: &Node, owner_ids: &[String]) -> Option<Accessory> {
        let mut number = None;
        let mut maker = None;
        let mut quantity = None;
        for (key, v) in &r.attrs {
            let k = norm(key);
            if matches!(
                k.as_str(),
                "partnr"
                    | "partnumber"
                    | "part"
                    | "partid"
                    | "accessory"
                    | "accessorypartnr"
                    | "article"
                    | "ordernr"
            ) {
                number = Some(v.clone());
            } else if k.contains("manufacturer") {
                maker = Some(v.clone());
            } else if matches!(k.as_str(), "quantity" | "count" | "number" | "amount") {
                quantity = count(v);
            } else {
                self.unknown("accessory", key);
            }
        }
        let number = number.filter(|n| !n.is_empty())?;
        let (prefix, article) = split_id(&number);
        let own_prefix = owner_ids
            .iter()
            .find_map(|o| split_id(o).0.map(str::to_owned));
        let manufacturer = maker
            .or_else(|| prefix.and_then(maker_for_code))
            .or_else(|| prefix.map(str::to_owned))
            .or_else(|| own_prefix.and_then(|p| maker_for_code(&p).or(Some(p))))
            .map(|m| canonical_maker(&m))
            .unwrap_or_default();
        Some(Accessory {
            part: PartRef {
                manufacturer,
                order_number: article.to_owned(),
            },
            quantity,
            offset_mm: None,
        })
    }

    pub(super) fn placement(&mut self, file: &str, el: &Node, units: &Units) {
        let ids = Self::owner_ids(file, el);
        let mut records: Vec<&Node> = Vec::new();
        if el.children.is_empty() {
            records.push(el);
        } else {
            el.leaves(&mut records);
        }
        let Some(i) = self.owner(&ids) else {
            self.unattached(file, Kind::AccessoryPlacement, &ids);
            return;
        };
        let mut offsets: Vec<(String, [f64; 3])> = Vec::new();
        for r in records {
            let mut number = None;
            let mut off = [0.0f64; 3];
            let mut any = false;
            for (key, v) in &r.attrs {
                let k = norm(key);
                match k.as_str() {
                    "partnr" | "partnumber" | "part" | "accessory" | "accessorypartnr"
                    | "article" => {
                        number = Some(v.clone());
                    }
                    "x" | "dx" | "spacingx" | "distancex" => {
                        off[0] = length_mm(v, units.length).unwrap_or(0.0);
                        any = true;
                    }
                    "y" | "dy" | "spacingy" | "distancey" => {
                        off[1] = length_mm(v, units.length).unwrap_or(0.0);
                        any = true;
                    }
                    "z" | "dz" | "spacingz" | "distancez" => {
                        off[2] = length_mm(v, units.length).unwrap_or(0.0);
                        any = true;
                    }
                    _ => self.unknown("accessory placement", key),
                }
            }
            if let (Some(n), true) = (number, any) {
                offsets.push((n, off));
            }
        }
        let draft = &mut self.drafts[i];
        for (n, off) in offsets {
            let (_, article) = split_id(&n);
            let want = normalize_code(article);
            if let Some(a) = draft
                .part
                .accessories
                .iter_mut()
                .find(|a| normalize_code(&a.part.order_number) == want)
            {
                a.offset_mm = Some(off);
            }
        }
    }

    pub(super) fn unattached(&mut self, file: &str, kind: Kind, ids: &[String]) {
        let who = ids.last().cloned().unwrap_or_default();
        self.out.unattached.push(format!(
            "{file}: {} for \"{who}\", but no part with that number is among the files (pick its part file too)",
            kind.label()
        ));
    }

    pub(super) fn finish(mut self) -> PortalRead {
        let mut out = std::mem::take(&mut self.out);
        for d in &self.drafts {
            let p = &d.part;
            out.counts.parts += 1;
            if !p.terminals.is_empty() {
                out.counts.parts_with_terminals += 1;
                out.counts.terminals += p.terminals.len();
                out.counts.with_wire_range +=
                    p.terminals.iter().filter(|t| t.wire_mm2.is_some()).count();
                out.counts.with_torque +=
                    p.terminals.iter().filter(|t| t.torque_nm.is_some()).count();
            }
            if !p.drilling.is_empty() {
                out.counts.parts_with_drilling += 1;
                out.counts.holes += p
                    .drilling
                    .iter()
                    .map(|h| h.positions().len())
                    .sum::<usize>();
            }
            if !p.accessories.is_empty() {
                out.counts.parts_with_accessories += 1;
                out.counts.accessories += p.accessories.len();
            }
        }
        if out.counts.terminals > 0 || out.counts.holes > 0 {
            note_once(
                &mut out.assumed,
                "Connection point and hole positions are kept in the maker's own frame, as written. The corner they are measured from is not known, so wire routing does not use them yet.",
            );
        }
        if out.counts.terminals > 0 {
            note_once(
                &mut out.assumed,
                "The side a terminal faces is not worked out from its direction; the direction is kept as written.",
            );
        }
        // Parts with the same key from two files: the later file wins.
        let mut seen: HashMap<PartKey, usize> = HashMap::new();
        let mut parts: Vec<CatalogPart> = Vec::new();
        let mut dupes: Vec<String> = Vec::new();
        for d in self.drafts {
            let key = d.part.key();
            if let Some(&at) = seen.get(&key) {
                dupes.push(format!(
                    "{} {}: in {} and in {}; the later file was used",
                    d.part.manufacturer,
                    d.part.order_number,
                    parts[at]
                        .provenance
                        .as_ref()
                        .map_or("", |p| p.file.as_str()),
                    d.file
                ));
                parts[at] = d.part;
            } else {
                seen.insert(key, parts.len());
                parts.push(d.part);
            }
        }
        for d in dupes.iter().take(NOTES_PER_KIND) {
            out.skipped.push(d.clone());
        }
        if dupes.len() > NOTES_PER_KIND {
            out.skipped.push(format!(
                "and {} more parts in more than one file",
                dupes.len() - NOTES_PER_KIND
            ));
        }
        out.counts.parts = parts.len();
        out.parts = parts;
        out
    }
}
