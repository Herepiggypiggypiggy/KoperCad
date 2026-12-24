//! Symbol search for placing (Q opens the command field in place mode):
//! find a symbol in a few letters, with no insert centre to browse.
//!
//! - The library's aliases (`no`, `nc`, `coil`, `mcb3`, `mpcb`, `ol`, `m3`,
//!   `pb`, `lamp`, `term`, ...; [`Library::by_alias`]) are the top match.
//! - Names, keywords, functions and categories from the symbol library
//!   match fuzzily; recently used symbols rank higher.
//! - Nine favourite slots; 1 to 9 picks one, so common parts are I then
//!   one digit. The library's other favourites follow without a digit.
//! - A device tag with a mnemonic (`no K1`, or `K1 no`) places a child
//!   symbol of that device: a contact of `-K1`.
//!
//! [`letter_code`] gives the IEC 81346-2 letter for the next free tag
//! (`-K1`, `-K2`, ...) of a placed symbol.

use novo_symbols::{Library, Pack, Symbol};

use crate::fuzzy;

/// Slots 1 to 9 when the user has not chosen their own: the library
/// favourites a control cabinet designer places most, in that order.
pub const DEFAULT_FAVOURITES: [&str; 9] = [
    "iec/contacts/no",
    "iec/contacts/nc",
    "iec/coils/relay",
    "iec/contactors/main_3p",
    "iec/protection/motor_protection_breaker",
    "iec/protection/overload_relay",
    "iec/motors/motor_3ph",
    "iec/operators/pushbutton_no",
    "iec/terminals/terminal_end",
];

/// The symbol `id` names in `library`: the symbol itself, else the same
/// device in the library's pack, so favourites and recents saved with IEC
/// ids still work in an NFPA project and the other way round.
fn resolve<'l>(library: &'l Library, id: &str) -> Option<&'l Symbol> {
    library.get(id).or_else(|| {
        let pack = library.pack()?;
        library.get(&Pack::counterpart(id, pack)?)
    })
}

/// A child placement read from a query: a symbol search plus the device
/// it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildQuery<'a> {
    /// The device, as typed (`K1`, `-K1`, `=A1-K1`).
    pub parent: &'a str,
    /// What to search symbols for (`no`).
    pub text: &'a str,
}

/// The ways a query can name a child symbol: `no K1` (verb, then the
/// device, as the command field's grammar reads it) and `K1 no`. Both
/// readings are returned when both fit (`m3 K1`); the caller keeps the one
/// whose device exists.
pub fn child_queries(query: &str) -> Vec<ChildQuery<'_>> {
    let query = query.trim();
    let mut out = Vec::new();
    if let Some((rest, last)) = query.rsplit_once(char::is_whitespace)
        && looks_like_tag(last)
        && !rest.trim().is_empty()
    {
        out.push(ChildQuery {
            parent: last,
            text: rest.trim(),
        });
    }
    if let Some((first, rest)) = query.split_once(char::is_whitespace)
        && looks_like_tag(first)
        && !rest.trim().is_empty()
    {
        out.push(ChildQuery {
            parent: first,
            text: rest.trim(),
        });
    }
    out
}

/// A device code (`K1`, `-K1`) or a full tag (`=A1+CAB-K1`).
fn looks_like_tag(word: &str) -> bool {
    if word.starts_with(['=', '+']) {
        return novo_core::DeviceTag::parse(word).is_ok_and(|t| !t.product.is_empty());
    }
    let word = word.strip_prefix('-').unwrap_or(word);
    let (letters, number, suffix) = novo_core::split_code(word);
    !letters.is_empty()
        && letters.chars().all(|c| c.is_ascii_alphabetic())
        && number.is_some()
        && suffix.is_empty()
}

/// The symbol an alias names exactly (`no`, `mcb3`), ignoring case.
pub fn mnemonic<'l>(library: &'l Library, word: &str) -> Option<&'l Symbol> {
    library.by_alias(&word.trim().to_lowercase())
}

/// One row of the insert search.
#[derive(Debug, Clone, PartialEq)]
pub struct SymbolHit<'l> {
    pub symbol: &'l Symbol,
    pub score: i32,
    /// The alias that matched exactly, shown next to the name.
    pub mnemonic: Option<&'l str>,
}

/// The insert search over a symbol library.
#[derive(Debug, Clone)]
pub struct InsertSearch {
    /// Symbol ids, most recent first.
    recent: Vec<String>,
    favourites: [String; 9],
}

/// How many recent symbols are remembered.
pub const RECENT_LIMIT: usize = 20;

impl Default for InsertSearch {
    fn default() -> Self {
        InsertSearch {
            recent: Vec::new(),
            favourites: DEFAULT_FAVOURITES.map(str::to_owned),
        }
    }
}

impl InsertSearch {
    /// Notes that a symbol was placed, for the recents ranking.
    pub fn used(&mut self, symbol_id: &str) {
        self.recent.retain(|s| s != symbol_id);
        self.recent.insert(0, symbol_id.to_owned());
        self.recent.truncate(RECENT_LIMIT);
    }

    pub fn recent(&self) -> &[String] {
        &self.recent
    }

    pub fn favourites(&self) -> &[String; 9] {
        &self.favourites
    }

    /// Sets favourite `slot` (1 to 9). Out-of-range slots are ignored.
    pub fn set_favourite(&mut self, slot: usize, symbol_id: &str) {
        if let Some(f) = slot.checked_sub(1).and_then(|i| self.favourites.get_mut(i)) {
            *f = symbol_id.to_owned();
        }
    }

    /// The favourite in `slot` (1 to 9), if it is in the library.
    pub fn favourite<'l>(&self, library: &'l Library, slot: usize) -> Option<&'l Symbol> {
        let id = self.favourites.get(slot.checked_sub(1)?)?;
        resolve(library, id)
    }

    /// Symbols matching `text`, best first. An empty text lists recents and
    /// then favourites.
    pub fn search<'l>(&self, library: &'l Library, text: &str) -> Vec<SymbolHit<'l>> {
        let text = text.trim();
        if text.is_empty() {
            let mut out: Vec<SymbolHit<'l>> = Vec::new();
            let ids = self.recent.iter().chain(self.favourites.iter());
            for (rank, id) in ids.enumerate() {
                let Some(symbol) = resolve(library, id) else {
                    continue;
                };
                if out.iter().any(|h| h.symbol.id == symbol.id) {
                    continue;
                }
                out.push(SymbolHit {
                    symbol,
                    score: -i32::try_from(rank).unwrap_or(i32::MAX),
                    mnemonic: None,
                });
            }
            return out;
        }

        let lower = text.to_lowercase();
        let mut scored: Vec<(SymbolHit<'l>, Option<i32>, bool, bool)> = library
            .iter()
            .filter_map(|symbol| {
                let mnemonic = symbol
                    .aliases
                    .iter()
                    .find(|a| **a == lower)
                    .map(String::as_str);
                let last = symbol.id.rsplit('/').next().unwrap_or(&symbol.id);
                let names = [symbol.name.as_str(), last, symbol.function.as_str()];
                let texts: Vec<&str> = names
                    .into_iter()
                    .chain(symbol.keywords.iter().map(String::as_str))
                    .collect();
                let by_name = fuzzy::best_score(text, names);
                let mut score = fuzzy::best_score(text, texts.iter().copied());
                // A keyword is a hint, not a name: remember when only a keyword matched exactly.
                // A name that starts with the word is a name match ("Load, three-phase" for
                // "load"), whatever its other keywords say.
                let keyword_only = by_name.is_none_or(|n| n < 500)
                    && symbol
                        .keywords
                        .iter()
                        .any(|k| fuzzy::score(text, k) == Some(1000));
                // "power contactor": every word must hit some text.
                if score.is_none() && lower.contains(char::is_whitespace) {
                    score = lower
                        .split_whitespace()
                        .map(|w| fuzzy::best_score(w, texts.iter().copied()))
                        .try_fold(i32::MAX, |low, s| s.map(|s| low.min(s)))
                        .map(|s| s / 2);
                }
                // The category alone matches weakly ("protection").
                if score.is_none() {
                    score = fuzzy::score(text, &symbol.category).map(|s| s / 4);
                }
                if mnemonic.is_some() {
                    score = Some(10_000);
                }
                let mut score = score?;
                // The common size of a family leads its siblings (3-pole).
                if symbol.favorite {
                    score += 20;
                }
                // A word that names a device ranks the device above its
                // auxiliary contact ("overload" finds the relay, not the
                // contact that belongs to it); typed aliases still win.
                // A contact the user placed before keeps its rank.
                if mnemonic.is_none()
                    && !self.recent.contains(&symbol.id)
                    && is_child_function(symbol)
                    && symbol.function != "contact.main"
                {
                    score -= 150;
                }
                if let Some(rank) = self
                    .recent
                    .iter()
                    .position(|r| Pack::same_device(r, &symbol.id))
                {
                    score += 200 - i32::try_from(rank * 10).unwrap_or(200);
                }
                Some((
                    SymbolHit {
                        symbol,
                        score,
                        mnemonic,
                    },
                    by_name,
                    keyword_only && mnemonic.is_none() && !symbol.favorite,
                    symbol.favorite,
                ))
            })
            .collect();
        // An exact keyword (the `main` of a receiver's dry contact) does not outrank a common part
        // (a family's favourite) whose name matches the word (the contactor's main contacts): it
        // ranks just below that one.
        let best_named = scored
            .iter()
            .filter(|(_, _, _, favourite)| *favourite)
            .filter_map(|(_, n, _, _)| *n)
            .max();
        if let Some(best) = best_named {
            for (hit, _, keyword_only, _) in &mut scored {
                if *keyword_only {
                    hit.score = hit.score.min(best.max(0) - 1);
                }
            }
        }
        let mut out: Vec<SymbolHit<'l>> = scored.into_iter().map(|(hit, ..)| hit).collect();
        out.sort_by(|a, b| b.score.cmp(&a.score).then(a.symbol.id.cmp(&b.symbol.id)));
        keep_pairs_in_order(&mut out);
        out
    }
}

/// A transmitter and its receiver have nearly the same name: whichever was placed last must not
/// swap them on the next open, so the transmitter always comes first.
fn keep_pairs_in_order(hits: &mut [SymbolHit<'_>]) {
    for i in 1..hits.len() {
        let pair = hits[i].symbol.id.strip_suffix("_tx");
        if let Some(stem) = pair
            && hits[i - 1].symbol.id.strip_suffix("_rx") == Some(stem)
        {
            hits.swap(i - 1, i);
        }
    }
}

/// The IEC 81346-2 letter code a new device for this symbol is tagged with
/// (the classic single letters most cabinet builders use). `None` for
/// symbols that are not devices of their own (interruption points,
/// potential feeds, bridges, earth).
pub fn letter_code(symbol: &Symbol) -> Option<&'static str> {
    novo_symbols::letter_code(&symbol.function)
}

/// The tag a newly placed symbol's device gets: the next free number for
/// its letter code within `structure` (the page's function and location
/// aspects). `None` for symbols that are not devices of their own.
pub fn next_tag(
    project: &novo_core::Project,
    structure: &novo_core::DeviceTag,
    symbol: &Symbol,
) -> Option<novo_core::DeviceTag> {
    let code = letter_code(symbol)?;
    let number = project.next_tag_number(structure, code);
    let mut tag = structure.clone();
    tag.product.push(format!("{code}{number}"));
    Some(tag)
}

/// The name a newly placed potential feed gets: the first of `L1`, `L2`,
/// `L3`, ... that no feed on the page (or in the project) already carries,
/// so a row of feeds reads L1, L2, L3. `taken` are the names in use.
pub fn next_feed_name<'a>(taken: impl IntoIterator<Item = &'a str>) -> String {
    let taken: Vec<&str> = taken.into_iter().collect();
    (1u32..)
        .map(|n| format!("L{n}"))
        .find(|name| !taken.iter().any(|t| t.eq_ignore_ascii_case(name)))
        .expect("an unbounded range has a free name")
}

/// Whether a symbol is normally a function of another device (an auxiliary
/// contact of a contactor) rather than a device of its own. Such symbols
/// typed without a parent get a device of their own, and the checker flags
/// them as having no coil (J2).
pub fn is_child_function(symbol: &Symbol) -> bool {
    let f = symbol.function.as_str();
    f == "contact.no"
        || f == "contact.nc"
        || f == "contact.co"
        || f == "contact.main"
        || f.starts_with("contact.no.delay")
        || f.starts_with("contact.nc.delay")
        || f.starts_with("contact.no.thermal")
        || f.starts_with("contact.nc.thermal")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library() -> Library {
        Library::builtin().unwrap()
    }

    #[test]
    fn potential_feeds_count_up_from_l1() {
        assert_eq!(next_feed_name([]), "L1");
        assert_eq!(next_feed_name(["L1"]), "L2");
        assert_eq!(next_feed_name(["L1", "L2", "N"]), "L3");
        assert_eq!(next_feed_name(["l1", "L3"]), "L2");
        assert_eq!(next_feed_name(["L1", "L2", "L3"]), "L4");
    }

    #[test]
    fn a_name_that_starts_with_the_word_beats_other_loads_with_the_keyword() {
        // "Load, three-phase" also has the keyword "load": that must not push it below the
        // symbols whose function only starts with "load." (doors, fans, heaters).
        let lib = library();
        let hits = InsertSearch::default().search(&lib, "load");
        let top: Vec<&str> = hits.iter().take(10).map(|h| h.symbol.id.as_str()).collect();
        assert!(top.contains(&"iec/loads/load_3ph"), "{top:?}");
    }

    #[test]
    fn default_slots_are_library_favourites() {
        let lib = library();
        for id in DEFAULT_FAVOURITES {
            assert!(lib.get(id).is_some_and(|s| s.favorite), "{id}");
        }
    }

    #[test]
    fn a_name_that_starts_with_the_word_beats_an_exact_keyword() {
        let lib = library();
        let hits = InsertSearch::default().search(&lib, "main");
        assert_eq!(
            hits[0].symbol.id, "iec/contactors/main_3p",
            "first: {}",
            hits[0].symbol.name
        );
    }

    #[test]
    fn a_light_curtain_pair_keeps_its_order_after_placing_one() {
        let library = library();
        let mut search = InsertSearch::default();
        let ids = |s: &InsertSearch| -> Vec<String> {
            s.search(&library, "light curtain")
                .iter()
                .map(|h| h.symbol.id.clone())
                .filter(|id| id.contains("light_curtain"))
                .collect()
        };
        let before = ids(&search);
        search.used("iec/safety/light_curtain_rx");
        assert_eq!(ids(&search), before);
        assert!(before[0].ends_with("_tx"), "{before:?}");
    }

    #[test]
    fn aliases_are_the_top_match() {
        let lib = library();
        let search = InsertSearch::default();
        for symbol in lib.iter() {
            for alias in &symbol.aliases {
                let hits = search.search(&lib, alias);
                assert_eq!(hits[0].symbol.id, symbol.id, "{alias}");
                assert_eq!(hits[0].mnemonic, Some(alias.as_str()));
            }
        }
        for word in [
            "no", "nc", "coil", "mcb", "mpcb", "ol", "m3", "pb", "lamp", "term",
        ] {
            assert!(mnemonic(&lib, word).is_some(), "{word}");
        }
    }

    #[test]
    fn names_and_keywords_match() {
        let lib = library();
        let search = InsertSearch::default();
        // "contactor" finds the coil (the device itself) or the main contacts.
        let first = &search.search(&lib, "contactor")[0].symbol.category;
        assert!(first == "coils" || first == "contactors", "{first}");
        assert!(
            search
                .search(&lib, "normally open")
                .iter()
                .take(3)
                .any(|h| h.symbol.id == "iec/contacts/no")
        );
        assert!(search.search(&lib, "zzzz").is_empty());
    }

    #[test]
    fn library_gap_words_find_their_symbols_and_nothing_else() {
        let lib = library();
        let search = InsertSearch::default();
        for (query, id) in [
            ("ups", "iec/sources/ups_1ph"),
            ("solar panel", "iec/sources/pv_module"),
            ("mppt", "iec/supplies/mppt_charge_controller"),
            ("battery bank", "iec/sources/battery_bank"),
            ("pv inverter", "iec/supplies/pv_inverter_1ph"),
            (
                "isolation transformer",
                "iec/transformers/transformer_isolation",
            ),
            ("insulation monitor", "iec/measuring/insulation_monitor"),
            ("bonding bar", "iec/distribution/bonding_bar"),
            ("dimmer", "iec/loads/dimmer"),
            ("humidity", "iec/sensors/humidity"),
            ("oxygen", "iec/sensors/oxygen"),
            ("damper", "iec/loads/damper_actuator"),
            ("bacnet", "iec/network/bacnet_controller"),
            ("transfer switch", "iec/distribution/ats_3p"),
            ("ssr", "iec/loads/ssr"),
            ("vibration", "iec/contacts/vibration_co"),
        ] {
            let hits = search.search(&lib, query);
            assert!(
                hits.iter().take(3).any(|h| h.symbol.id == id),
                "{query} does not find {id}: {:?}",
                hits.iter()
                    .take(4)
                    .map(|h| &h.symbol.id)
                    .collect::<Vec<_>>()
            );
        }
        // A short word is not scattered over other names: "ups" must not
        // list a push button because it holds a u, a p and an s. Only a
        // word that holds the letters in order can follow the real hits.
        let hits = search.search(&lib, "ups");
        for hit in hits.iter().take(3) {
            let s = hit.symbol;
            let text = format!(
                "{} {} {} {}",
                s.name,
                s.id,
                s.function,
                s.keywords.join(" ")
            )
            .to_lowercase();
            assert!(text.contains("ups"), "ups lists {}", s.id);
        }
    }

    #[test]
    fn safety_plc_and_network_words_find_their_symbols() {
        let lib = library();
        let search = InsertSearch::default();
        for (query, id) in [
            ("safety relay", "iec/safety/relay"),
            ("veiligheidsrelais", "iec/safety/relay"),
            ("light curtain", "iec/safety/light_curtain_rx"),
            ("lichtgordijn", "iec/safety/light_curtain_tx"),
            ("guard door", "iec/safety/door_switch_nc"),
            ("emergency stop 2 channel", "iec/safety/emergency_stop_2ch"),
            ("plc cpu", "iec/plc/cpu"),
            ("remote io", "iec/plc/remote_io"),
            ("ethernet switch", "iec/network/ethernet_switch_5"),
            ("profibus", "iec/network/port_rs485"),
            ("canopen", "iec/network/port_can"),
            ("terminating resistor", "iec/network/bus_terminator"),
        ] {
            let hits = search.search(&lib, query);
            assert!(
                hits.iter().take(2).any(|h| h.symbol.id == id),
                "{query} does not find {id}: {:?}",
                hits.iter()
                    .take(4)
                    .map(|h| &h.symbol.id)
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn overload_words_find_the_relay_before_its_contact() {
        let lib = library();
        let search = InsertSearch::default();
        for query in ["overload", "thermal"] {
            let hits = search.search(&lib, query);
            assert_eq!(
                hits[0].symbol.id,
                "iec/protection/overload_relay",
                "{query}: {:?}",
                hits.iter()
                    .take(4)
                    .map(|h| &h.symbol.id)
                    .collect::<Vec<_>>()
            );
        }
        // The motor protection breaker is a device of that name too; the
        // relay is offered right after it.
        let hits = search.search(&lib, "motor protection");
        assert!(
            hits.iter()
                .take(3)
                .any(|h| h.symbol.id == "iec/protection/overload_relay")
        );
        // The contact is still listed, and its alias still finds it first.
        assert!(
            search
                .search(&lib, "overload")
                .iter()
                .any(|h| h.symbol.id == "iec/contacts/thermal_nc")
        );
    }

    #[test]
    fn a_contactor_search_offers_coil_power_contacts_and_aux_contacts() {
        let lib = library();
        let search = InsertSearch::default();
        for query in ["contactor", "power contactor", "main contacts"] {
            let ids: Vec<&str> = search
                .search(&lib, query)
                .iter()
                .take(8)
                .map(|h| h.symbol.id.as_str())
                .collect();
            assert!(ids.contains(&"iec/contactors/main_3p"), "{query}: {ids:?}");
            if query == "contactor" {
                assert_eq!(ids[0], "iec/coils/contactor");
                assert_eq!(ids[1], "iec/contactors/main_3p", "{ids:?}");
                assert!(ids.contains(&"iec/contacts/no"), "{ids:?}");
                assert!(ids.contains(&"iec/contacts/nc"), "{ids:?}");
            }
        }
    }

    #[test]
    fn recents_rank_first_and_fill_the_empty_search() {
        let lib = library();
        let mut search = InsertSearch::default();
        search.used("iec/signalling/lamp");
        let empty = search.search(&lib, "");
        assert_eq!(empty[0].symbol.id, "iec/signalling/lamp");
        assert_eq!(empty.len(), 10);
        search.used("iec/contacts/nc_delay_on");
        let hits = search.search(&lib, "nc d");
        assert_eq!(hits[0].symbol.id, "iec/contacts/nc_delay_on");
    }

    #[test]
    fn favourites_by_digit() {
        let lib = library();
        let mut search = InsertSearch::default();
        assert_eq!(search.favourite(&lib, 1).unwrap().id, "iec/contacts/no");
        search.set_favourite(9, "iec/signalling/lamp");
        assert_eq!(search.favourite(&lib, 9).unwrap().id, "iec/signalling/lamp");
        assert!(search.favourite(&lib, 0).is_none());
        assert!(search.favourite(&lib, 10).is_none());
    }

    #[test]
    fn plc_channel_words_find_their_symbols() {
        // docs/design/plc.md section 4: di, dq, ai, aq, ro, and the Dutch
        // words ingang and uitgang.
        let lib = library();
        for (word, id) in [
            ("di", "iec/plc/digital_input"),
            ("dq", "iec/plc/digital_output"),
            ("ai", "iec/plc/analog_input"),
            ("aq", "iec/plc/analog_output"),
            ("ro", "iec/plc/relay_output"),
        ] {
            assert_eq!(mnemonic(&lib, word).unwrap().id, id, "{word}");
        }
        let search = InsertSearch::default();
        let top = |q: &str| search.search(&lib, q)[0].symbol.id.clone();
        // Dutch words find the PLC channels (the inputs tie on rank).
        assert!(top("ingang").ends_with("_input"));
        assert!(top("uitgang").starts_with("iec/plc/"));
    }

    #[test]
    fn child_queries_read_both_orders() {
        let q = |parent, text| ChildQuery { parent, text };
        assert_eq!(child_queries("no K1"), [q("K1", "no")]);
        assert_eq!(child_queries("K1 no"), [q("K1", "no")]);
        assert_eq!(child_queries("nc =A1+CAB-K12"), [q("=A1+CAB-K12", "nc")]);
        // Both words look like tags: both readings, verb first.
        assert_eq!(child_queries("m3 K1"), [q("K1", "m3"), q("m3", "K1")]);
        assert!(child_queries("no").is_empty());
        assert!(child_queries("K1").is_empty());
        assert!(child_queries("motor three").is_empty());
        let lib = library();
        assert_eq!(mnemonic(&lib, "NO").unwrap().id, "iec/contacts/no");
        assert_eq!(
            mnemonic(&lib, "contactor").unwrap().id,
            "iec/coils/contactor"
        );
    }

    #[test]
    fn letter_codes_match_the_gate_1_project() {
        let lib = library();
        let code = |id: &str| letter_code(lib.get(id).unwrap());
        assert_eq!(code("iec/protection/fuse_3p"), Some("F"));
        assert_eq!(code("iec/contactors/main_3p"), Some("K"));
        assert_eq!(code("iec/coils/relay"), Some("K"));
        assert_eq!(code("iec/protection/overload_relay"), Some("F"));
        assert_eq!(code("iec/terminals/terminal"), Some("X"));
        assert_eq!(code("iec/motors/motor_3ph"), Some("M"));
        assert_eq!(code("iec/protection/mcb_1p"), Some("F"));
        assert_eq!(code("iec/protection/motor_protection_breaker"), Some("Q"));
        assert_eq!(code("iec/protection/motor_circuit_protector"), Some("Q"));
        assert_eq!(code(lib.by_alias("mpcb").unwrap().id.as_str()), Some("Q"));
        assert_eq!(code("iec/operators/pushbutton_no"), Some("S"));
        assert_eq!(code("iec/connectivity/interruption_point"), None);
        // Every device symbol gets some code.
        for symbol in lib.iter() {
            if let Some(c) = letter_code(symbol) {
                assert!(!c.is_empty());
            }
        }
    }

    #[test]
    fn ten_contactors_get_ten_tags_without_input() {
        let lib = library();
        let coil = lib.get("iec/coils/relay").unwrap();
        let structure = novo_core::DeviceTag::parse("=A1+CAB").unwrap();
        let mut project = novo_core::Project::new("p");
        let mut tags = Vec::new();
        for _ in 0..10 {
            let tag = next_tag(&project, &structure, coil).unwrap();
            project
                .transact("Place", |tx| tx.add_device(tag.clone(), ""))
                .unwrap();
            tags.push(tag.to_string());
        }
        assert_eq!(tags[0], "=A1+CAB-K1");
        assert_eq!(tags[9], "=A1+CAB-K10");
        let arrow = lib.get("iec/connectivity/interruption_point").unwrap();
        assert!(next_tag(&project, &structure, arrow).is_none());
    }

    #[test]
    fn auxiliary_contacts_are_child_functions() {
        let lib = library();
        assert!(is_child_function(lib.get("iec/contacts/no").unwrap()));
        assert!(is_child_function(
            lib.get("iec/contacts/thermal_nc").unwrap()
        ));
        assert!(!is_child_function(
            lib.get("iec/operators/pushbutton_no").unwrap()
        ));
        assert!(!is_child_function(lib.get("iec/coils/relay").unwrap()));
    }
}
