//! The open project as text for the visual test user (`scene` in control
//! mode): what is on the page, what is selected, the nets, and the cabinet
//! layouts, so canvas content can be checked without reading pixels.
//! Read only; nothing here changes the model.

use serde_json::{Value, json};

use super::NovoApp;

impl NovoApp {
    /// What the Heat view of the Cabinet shows for this layout while it is on, as the same
    /// readings the badges and the hot-spot cards print, so a scenario can check what a lesson
    /// says ("the hottest place sits on -T1") against the picture. `null` while Heat is off.
    fn heat_summary(
        &self,
        project: &novo_core::Project,
        layout: &novo_layout::state::CabinetLayout,
        tag: &dyn Fn(u64) -> String,
    ) -> Value {
        if !self.cabinet.heat.on {
            return Value::Null;
        }
        let items = super::heat::items_of(project, layout, tag);
        let input = super::heat::Input {
            plate: (layout.plate.width, layout.plate.height),
            ambient: self.sizing.request().ambient_max,
            items,
            solution: self.cabinet.heat.solution(),
            kept: None,
            air_rise_k: self.cabinet.heat.preview_air.latest(),
        };
        let temps = super::heat::drawn_temps(&input);
        let hottest = input
            .items
            .iter()
            .zip(&temps)
            .filter(|(i, _)| i.loss_known && i.loss_w > 0.0)
            .max_by(|a, b| a.1.total_cmp(b.1));
        let total: f64 = input
            .items
            .iter()
            .filter(|i| i.loss_known)
            .map(|i| i.loss_w)
            .sum();
        let cards = super::heat::drawn_peak_tags(&input);
        json!({
            "source": if input.solution.is_some() { "solver" } else { "preview" },
            "total_loss_w": total,
            "devices": input.items.iter().zip(&temps)
                .map(|(i, t)| json!({"device": i.tag, "loss_w": i.loss_w, "temp_c": (t * 10.0).round() / 10.0}))
                .collect::<Vec<_>>(),
            "hot_spot_cards": cards,
            // One token a scenario can look for with `expect_scene`.
            "summary": format!(
                "heat {}: hottest {} first card {} total {:.0} W peak {:.0} C",
                if input.solution.is_some() { "solver" } else { "preview" },
                hottest.map_or("none", |(i, _)| i.tag.as_str()),
                cards.first().map_or("none", String::as_str),
                total,
                hottest.map_or(0.0, |(_, t)| *t),
            ),
        })
    }

    /// Learn space: whether the page body is centred in its area (2 % of the width of slack),
    /// so a QA scenario can tell a page that hugs the left edge from a centred one.
    fn learn_space_json(&self) -> Option<Value> {
        let [l, r, al, ar] = self.learn.space_block?;
        let centred = ((l - al) - (ar - r)).abs() <= 0.02 * (ar - al);
        Some(json!({
            "block": [l, r],
            "area": [al, ar],
            "centred": centred,
            "summary": if centred { "learn page is centred" } else { "learn page is off centre" },
            // The course map: names written for the courses on it, and hover tags that left the view.
            "course_map": crate::app::learn::suite::space_pages::map_drawn_line(),
        }))
    }

    /// How far the open lesson is, so a QA walk can fail when it stops short of the Done card.
    fn lesson_json(&self) -> Option<Value> {
        let run = self.learn.run.as_ref()?;
        let id = &run.lesson().id;
        let total = run.lesson().steps.len();
        let done = run.phase() == novo_learn::Phase::Finished;
        let summary = if done {
            format!(
                "lesson {id} finished: {total} steps, {} skipped",
                run.skipped().len()
            )
        } else {
            format!("lesson {id} stopped at step {} of {total}", run.index() + 1)
        };
        Some(json!({"finished": done, "summary": summary}))
    }

    pub(crate) fn scene_json(&self, ctx: &eframe::egui::Context) -> Value {
        let Some(doc) = self.document() else {
            let mut d = json!({"project": null, "workspace": format!("{:?}", self.workspace)});
            if let Some(v) = self.learn_space_json() {
                d["learn_space"] = v;
            }
            return d;
        };
        let p = doc.project();
        let page = self.current_page();
        let tag_of = |sym: &novo_core::SymbolInstance| match &sym.role {
            novo_core::SymbolRole::Device { device, .. } => {
                p.device(*device).map(|d| d.tag.to_string())
            }
            novo_core::SymbolRole::Terminal { terminals } => {
                terminals.first().and_then(|t| p.terminal_designation(*t))
            }
            novo_core::SymbolRole::Interruption { name } => Some(format!("ip {name}")),
            novo_core::SymbolRole::PotentialFeed { potential } => p
                .potential(*potential)
                .map(|pot| format!("feed {}", pot.name)),
            novo_core::SymbolRole::Unassigned => None,
        };
        let mut symbols: Vec<Value> = p
            .symbols()
            .filter(|s| Some(s.page) == page)
            .map(|s| {
                json!({
                    "id": s.id.raw(),
                    "symbol": s.symbol.0,
                    "tag": tag_of(s),
                    "at_mm": [s.placement.origin.x, s.placement.origin.y],
                    "rotation": format!("{:?}", s.placement.rotation),
                    "mirrored": s.placement.mirrored,
                    "pins": s.pins.len(),
                    // The middle of the left edge of the symbol's box (its biggest rectangle) on the
                    // sheet, when it has one: a block is picked on its ink or its label, not in the
                    // empty middle, so this is where a person clicks a PLC card (`click_device`).
                    "body_mm": body_centre(self, &s.symbol.0).map(|c| {
                        let at = s.placement.apply(novo_core::Point::new(c[0], c[1]));
                        [at.x, at.y]
                    }),
                    // Where each pin is on the sheet, for `click_sheet` and `drag_sheet`.
                    "pins_mm": (0..s.pins.len())
                        .map(|i| s.pin_position(i as u16).map(|p| [p.x, p.y]))
                        .collect::<Vec<_>>(),
                    // The designation of each pin (`-K1:A1`) or null, for `click_pin`.
                    "pin_names": (0..s.pins.len())
                        .map(|i| {
                            u16::try_from(i)
                                .ok()
                                .and_then(|i| p.pin_designation(novo_core::PinRef::new(s.id, i)))
                        })
                        .collect::<Vec<_>>(),
                })
            })
            .collect();
        symbols.sort_by_key(|v| v["id"].as_u64());
        let selected: Vec<u64> = self
            .canvas
            .schematic_ref()
            .map(|v| v.selection().iter().map(|id| id.raw()).collect())
            .unwrap_or_default();
        // Text conflicts of the open page (docs/TEXT-PLACEMENT.md, stage 0).
        let text_audit = self
            .canvas
            .schematic_ref()
            .and_then(|v| v.scene())
            .map(|s| {
                let a = novo_canvas::text_audit::audit(s.scene());
                json!({
                    "labels": a.labels,
                    // How often each short text (a pin name such as `1g`) is drawn, as tokens
                    // for `expect_scene`: `text 1g x1`.
                    "texts_drawn": short_texts_drawn(s.scene()),
                    // How often each device tag is drawn, as tokens for `expect_scene` (a
                    // quote cannot be typed in a scenario): `drawn -K1 x1`.
                    "tags_drawn": symbols
                        .iter()
                        .filter_map(|v| v["tag"].as_str())
                        .collect::<std::collections::BTreeSet<_>>()
                        .into_iter()
                        .map(|tag| {
                            let n = s
                                .scene()
                                .iter()
                                .flat_map(|(_, it)| it.labels.iter())
                                .filter(|l| l.text == tag)
                                .count();
                            format!("drawn {tag} x{n}")
                        })
                        .collect::<Vec<_>>(),
                    // How often each device's part number is drawn: `part Siemens 3RT2015-1BB41 x1`.
                    "parts_drawn": self
                        .backend
                        .document()
                        .map(|d| {
                            d.project()
                                .devices()
                                .filter_map(|dev| d.project().part_number_text(dev.id))
                                .collect::<std::collections::BTreeSet<_>>()
                                .into_iter()
                                .map(|text| {
                                    let n = s
                                        .scene()
                                        .iter()
                                        .flat_map(|(_, it)| it.labels.iter())
                                        .filter(|l| l.text == text)
                                        .count();
                                    format!("part {text} x{n}")
                                })
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default(),
                    // Part numbers the placement left off for lack of room: `parts left off 0 end`.
                    "parts_left_off": format!("parts left off {} end", s.parts_left_off()),
                    // One token for `expect_scene`: every text conflict of the page added up.
                    "text_conflicts": format!(
                        "text conflicts {} end",
                        a.text_on_text.len()
                            + a.text_on_ink.len()
                            + a.text_on_wire.len()
                            + a.tight.len()
                            + a.outside_sheet.len()
                    ),
                    "text_on_text": a.text_on_text.len(),
                    "text_on_symbol": a.text_on_ink.len(),
                    "text_on_wire": a.text_on_wire.len(),
                    "texts_too_close": a.tight.len(),
                    "text_outside_sheet": a.outside_sheet.len(),
                    "conflicts": a.describe(),
                })
            });
        // Whether what the page draws sits on the grid of the editor: the origin of each symbol
        // and each of its pins (what auto-connect and a straight wire need), the junctions and
        // the corners of the wires, as one token for `expect_scene`.
        let grid = self.canvas.schematic_ref().map_or(0.0, |v| v.editor.grid);
        let off = |at: novo_core::Point| {
            grid > 0.0
                && [at.x, at.y]
                    .iter()
                    .any(|c| ((c / grid).round() * grid - c).abs() > 1e-6)
        };
        let mut off_grid: Vec<String> = Vec::new();
        for s in p.symbols().filter(|s| Some(s.page) == page) {
            let pin_off = (0..s.pins.len()).any(|i| s.pin_position(i as u16).is_some_and(off));
            if off(s.placement.origin) || pin_off {
                off_grid.push(format!(
                    "{}@{:.1},{:.1}",
                    s.symbol.0, s.placement.origin.x, s.placement.origin.y
                ));
            }
        }
        for j in p.junctions().filter(|j| Some(j.page) == page) {
            if off(j.position) {
                off_grid.push(format!("junction@{:.1},{:.1}", j.position.x, j.position.y));
            }
        }
        for w in p.wires().filter(|w| Some(w.page) == page) {
            if let Some(c) = w.route.iter().find(|c| off(**c)) {
                off_grid.push(format!("wire corner@{:.1},{:.1}", c.x, c.y));
            }
        }
        // Symbols whose drawing starts on the ruler, outside the frame (the frame's inner edge is
        // 10 mm from the sheet's corner).
        let outside_frame = self.library().map_or(0, |library| {
            p.symbols()
                .filter(|s| Some(s.page) == page)
                .filter(|s| {
                    library.get(&s.symbol.0).is_some_and(|sym| {
                        let lo = sym.bounds().0;
                        s.placement.origin.x + lo[0] < 10.0 || s.placement.origin.y + lo[1] < 10.0
                    })
                })
                .count()
        });
        let turned = p
            .symbols()
            .filter(|s| Some(s.page) == page)
            .filter(|s| format!("{:?}", s.placement.rotation) != "R0")
            .count();
        let grid_summary = format!(
            "off grid: {}, symbols: {}, grid {grid} mm, outside frame: {outside_frame}, turned: {turned}",
            off_grid.len(),
            symbols.len()
        );
        let branch_dots = self
            .canvas
            .schematic_ref()
            .and_then(|v| v.scene())
            .map_or(0, |s| s.branch_dot_count(p));
        let end_markers = self
            .canvas
            .schematic_ref()
            .and_then(|v| v.scene())
            .map_or((0, 0, 0), |s| s.end_marker_counts(p));
        // The editor's last message and whether the status bar shows it as a refusal (warning
        // icon and tint).
        let notice = self.canvas.schematic_ref().map_or_else(String::new, |v| {
            format!(
                "notice: {}, refusal: {}",
                v.editor.notice().unwrap_or("none"),
                v.editor.notice_is_refusal()
            )
        });
        let mut cabinets = Vec::new();
        let undrawn = novo_routing::model::undrawn_wires(p);
        for s in p.structures().filter(|s| s.plate.is_some()) {
            let Some(layout) = novo_layout::model::load(p, s.id) else {
                continue;
            };
            let tag = |id: u64| {
                p.devices()
                    .find(|d| d.id.raw() == id)
                    .map_or_else(|| id.to_string(), |d| d.tag.to_string())
            };
            let report = layout.report();
            let heat = self.heat_summary(p, &layout, &tag);
            let legacy_heat = [
                novo_core::LEGACY_OPENINGS_KEY,
                novo_core::LEGACY_INSIDE_FANS_KEY,
                novo_core::LEGACY_SHELL_KEY,
            ]
            .iter()
            .filter(|k| s.properties.contains_key(**k))
            .count();
            let (wires_drawn, wires_outside_ducts) =
                crate::app::cabinet::routes::drawn_in_ducts(p, s.id);
            cabinets.push(json!({
                "undrawn": format!("not drawn {undrawn};"),
                "wires": format!(
                    "drawn in ducts {wires_drawn}, outside ducts {wires_outside_ducts};"
                ),
                "location": s.tag.to_string(),
                "enclosure": s.enclosure,
                "plate_mm": [layout.plate.width, layout.plate.height],
                "rails": layout.rails.iter().map(|r| json!({
                    "id": r.id, "at_mm": [r.x, r.y], "length_mm": r.length,
                    "vertical": r.vertical})).collect::<Vec<_>>(),
                "ducts": layout.ducts.iter().map(|d| json!({
                    "id": d.id, "at_mm": [d.x, d.y], "length_mm": d.length,
                    "width_mm": d.width, "vertical": d.vertical})).collect::<Vec<_>>(),
                "heat": heat,
                "heat_setup": s.heat,
                "legacy_heat_properties": legacy_heat,
                "placed": layout.placements.iter().map(|pl| json!({
                    "device": tag(pl.id), "at_mm": [pl.x, pl.y],
                    "size_mm": [pl.size.width, pl.size.height],
                    "rotated": pl.rotated, "rail": pl.rail,
                    "surface": layout.off_plate.get(&pl.id)})).collect::<Vec<_>>(),
                "problems": {
                    "collisions": report.collisions.iter()
                        .map(|&(a, b)| format!("{} / {}", tag(a), tag(b))).collect::<Vec<_>>(),
                    "outside": report.outside.iter().map(|&i| tag(i)).collect::<Vec<_>>(),
                    "too_close": report.too_close.len(),
                    "rail_overflows": report.rail_overflows.len(),
                    "duct_overlaps": report.duct_overlaps.len(),
                    "busbar_hits": report.busbar_hits.len(),
                    "busbars": format!("busbars {}; devices over a busbar {};", layout.busbars.len(), report.busbar_hits.len()),
                    "off_rail_centre": report.off_centre.len(),
                    "guessed_size": report.guessed.iter().map(|&i| tag(i)).collect::<Vec<_>>(),
                },
            }));
        }
        // The tool in hand, so a scenario can say a wire is under way (the step strip is painted
        // text it cannot read).
        let tool = self.canvas.schematic_ref().map(|v| match v.editor.tool() {
            novo_editor::Tool::Select => "select",
            novo_editor::Tool::Place(_) => "place",
            novo_editor::Tool::Wire(w) if w.start.is_some() || !w.corners.is_empty() => {
                "wire_in_progress"
            }
            novo_editor::Tool::Wire(_) => "wire",
            novo_editor::Tool::Move(_) => "move",
            novo_editor::Tool::Cable(_) => "cable",
            novo_editor::Tool::Paste(_) => "paste",
            novo_editor::Tool::Text => "text",
        });
        // The stored junction dots of the page, so a scenario can tell a dragged dot moved.
        let junctions: Vec<String> = page.map_or_else(Vec::new, |pg| {
            p.page_contents(pg)
                .junctions
                .iter()
                .filter_map(|&j| p.junction(j))
                .map(|j| format!("junction at {:.1}, {:.1} mm", j.position.x, j.position.y))
                .collect()
        });
        // One line per wire on the page with its bends, so a scenario can see
        // whether a route went round something.
        let wire_bends: Vec<String> = page.map_or_else(Vec::new, |id| {
            p.wires()
                .filter(|w| w.page == id)
                .map(|w| {
                    let bends = novo_editor::geometry::wire_points(p, w.id).unwrap_or_default();
                    let inner = bends.get(1..bends.len().saturating_sub(1)).unwrap_or(&[]);
                    if inner.is_empty() {
                        "wire bends: none".to_owned()
                    } else {
                        let list: Vec<String> = inner
                            .iter()
                            .map(|b| format!("{:.1}, {:.1}", b.x, b.y))
                            .collect();
                        format!("wire bends: {} mm", list.join(" | "))
                    }
                })
                .collect()
        });
        // Each wire on the page that runs from pin to pin, with its drawn route, for `click_wire`.
        let page_wires: Vec<Value> = page.map_or_else(Vec::new, |id| {
            p.wires()
                .filter(|w| w.page == id)
                .filter_map(|w| {
                    let points = novo_editor::geometry::wire_points(p, w.id)?;
                    Some(json!({
                        "pins": [wire_end_name(p, &w.from)?, wire_end_name(p, &w.to)?],
                        "points_mm": points.iter().map(|q| [q.x, q.y]).collect::<Vec<_>>(),
                    }))
                })
                .collect()
        });
        let wire_potentials: Vec<String> = page.map_or_else(Vec::new, |id| {
            let netlist = p.netlist();
            p.wires()
                .filter(|w| w.page == id)
                .map(|w| {
                    let names: Vec<&str> = netlist
                        .net_of_wire(w)
                        .map(|n| netlist.net(n).potentials.clone())
                        .unwrap_or_default()
                        .into_iter()
                        .filter_map(|pot| p.potential(pot))
                        .map(|pot| pot.name.as_str())
                        .collect();
                    let name = if names.is_empty() {
                        "none".to_owned()
                    } else {
                        names.join(", ")
                    };
                    format!("wire potential: {name}")
                })
                .collect()
        });
        let (spots_3d, flags_3d_n) = crate::app::view3d::flags::drawn();
        let flags_3d = format!(
            "3d flags: {spots_3d} badges for {flags_3d_n} flags ({})",
            if spots_3d <= crate::app::view3d::flags::CROWD_SPOTS {
                "few"
            } else {
                "many"
            }
        );
        // Every flag the store holds, drawn or not (a triangle out of the camera's frame still counts).
        let flags_store = format!("flags in store: {}", self.wb.flags.store.list(false).len());
        let (plate_n, plate_flags) = crate::app::cabinet::flags::drawn();
        let flags_plate = format!(
            "plate flags: {plate_n} badges for {plate_flags} flags ({})",
            if plate_n <= crate::app::cabinet::flags::CROWD_SPOTS {
                "few"
            } else {
                "many"
            }
        );
        // The labels the Cabinet plate draws (device tags): so a scenario can check
        // they stay horizontal and where they sit, which pixels cannot say.
        let cabinet_labels: Vec<Value> = self
            .cabinet
            .scene
            .scene()
            .iter()
            .flat_map(|(_, item)| item.labels.iter())
            .map(|l| {
                json!({
                    "text": l.text,
                    "rotation_deg": (l.rotation.to_degrees() * 10.0).round() / 10.0,
                    "beside_box": l.anchor != novo_canvas::text::Anchor::Center,
                })
            })
            .collect();
        let rotated = cabinet_labels
            .iter()
            .filter(|l| l["rotation_deg"].as_f64().is_some_and(|r| r != 0.0))
            .count();
        let beside = cabinet_labels
            .iter()
            .filter(|l| l["beside_box"] == json!(true))
            .count();
        let cabinet_tags = format!(
            "cabinet tags: {} drawn, {rotated} rotated, {beside} beside the box",
            cabinet_labels.len()
        );
        // How big the schematic view is: the zoom the status bar shows, as a token.
        let schematic_view = self.canvas.schematic_ref().map(|v| {
            let (centre, zoom) = v.canvas.view();
            format!(
                "schematic view: zoom {:.0}% centre {:.0},{:.0} mm",
                zoom / (96.0 / 25.4) * 100.0,
                centre.x,
                centre.y
            )
        });

        // The Drive run window over the docked Live card hides its buttons.
        let live_covered = {
            let run = ctx.memory(|m| m.area_rect(eframe::egui::Id::new(Some("Drive run"))));
            match (super::drive_run::live_card_left(ctx), run) {
                (Some(left), Some(run))
                    if self.wb.live.on && self.wb.sim_windows.drive_run.open =>
                {
                    if run.right() > left {
                        "drive run covers the live card"
                    } else {
                        "drive run beside the live card"
                    }
                }
                _ => "drive run and live card not both open",
            }
        };
        let mut dump = json!({
            "cabinet_labels": cabinet_labels,
            "cabinet_tags": cabinet_tags,
            "schematic_view": schematic_view,
            "tool": tool,
            "docks": super::panel_dock::dump(ctx),
            "live_card_cover": live_covered,
            "pin_feedback": self.canvas.schematic_ref().map(|v| {
                let (ring, landing) = v.pin_feedback();
                format!(
                    "pin ring {} px, landing pins {landing}",
                    ring.map_or_else(|| "none".to_owned(), |r| format!("{r:.0}"))
                )
            }),
            "junctions": junctions,
            "wire_bends": wire_bends,
            "wire_potentials": wire_potentials,
            "page_wires": page_wires,
            "live_coils": self.wb.live.energized_tags(p),
            "workspace": format!("{:?}", self.workspace),
            "project": novo_py::info_json(p, self.backend.file().as_deref()),
            "saved": !self.backend.is_dirty(),
            "page": page.and_then(|id| p.page(id)).map(|pg| json!({
                "id": pg.id.raw(), "name": pg.name, "title": pg.title})),
            "pages": novo_py::pages_json(p),
            "page_symbols": symbols,
            "grid_mm": grid,
            "grid_summary": grid_summary,
            "grid_dots": self
                .canvas
                .schematic_ref()
                .and_then(|v| v.canvas.grid_dots_drawn())
                .map_or_else(
                    || "grid dots: none".to_string(),
                    |[minor, major, ppp]| {
                        format!("grid dots: minor {minor} px, major {major} px, scale {ppp}")
                    },
                ),
            "editor_notice": notice,
            // Hoist in 3D (model): whether the trolley and what it carries clear the end-limit flags.
            "crane_3d_ends": match self.wb.sim_windows.hoist.three_d.ends_clear {
                Some(true) => "crane ends: trolley clear",
                Some(false) => "crane ends: trolley touches an end truck",
                None => "crane ends: none",
            },
            "crane_3d_flags": match self.wb.sim_windows.hoist.three_d.flags_clear {
                Some(true) => "crane flags: trolley clear",
                Some(false) => "crane flags: trolley touches a flag",
                None => "crane flags: none",
            },
            // 3D: the triangles the last paint drew and the flags under them (crowd rule: a busy cabinet merges them into a few count badges).
            "flags_3d": flags_3d,
            "flags_plate": flags_plate,
            "flags_store": flags_store,
            // How many problem triangles the page draws (quiet policy: none for unfinished work until asked).
            "problem_marks": self
                .canvas
                .schematic_ref()
                .map_or_else(
                    || "problem marks: none".to_string(),
                    |v| {
                        let n = v
                            .canvas
                            .marks
                            .list
                            .iter()
                            .filter(|m| {
                                matches!(
                                    m.kind,
                                    novo_canvas::MarkKind::Warning
                                        | novo_canvas::MarkKind::Error
                                        | novo_canvas::MarkKind::Unchecked
                                )
                            })
                            .count();
                        format!("problem marks: {n}")
                    },
                ),
            "branch_dots": format!("branch dots: {branch_dots}"),
            "end_markers": format!(
                "end markers: junction dots {}, pin dots {}, open ends {}",
                end_markers.0, end_markers.1, end_markers.2
            ),
            "off_grid": off_grid,
            "contents_summary": self.contents_summary(),
            "text_audit": text_audit,
            // Where each coil's contact table sits against its device, as tokens for `expect_scene`.
            "contact_tables": self
                .canvas
                .schematic_ref()
                .and_then(|v| v.scene())
                .map(|s| contact_tables(p, s))
                .unwrap_or_default(),
            "selected_ids": selected,
            "devices": novo_py::devices_json(p),
            "wires": novo_py::wires_json(p),
            "nets": novo_py::nets_json(p),
            "cabinets": cabinets,
            // The wires the Cabinet plate drew with Route all: one hover line each (number,
            // conductor, size), the one under the pointer and the picked one.
            "wires_drawn": self.cabinet.wires_seen.0,
            "wire_basis": self.cabinet.wire_basis,
        });
        // Kept out of the `json!` above: it is at the macro's recursion limit.
        dump["live_badges"] = json!(if self.wb.live.on {
            self.wb
                .live
                .badge_dump
                .iter()
                .map(|(tag, kind, group, x, y)| {
                    json!({"tag": tag, "kind": kind, "group": group, "at_mm": [x, y]})
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        });
        dump["measure"] = json!({
            "on": self.wb.live.on && self.wb.live.measure.on,
            "reading": self.wb.live.measure.reading.as_ref().map(|r| r.text.clone()),
            "taken": self.wb.live.measure.taken_facts().len(),
        });
        let recorder = &self.wb.live.recorder;
        if self.wb.live.on && recorder.open {
            // The chart is painted, not widgets: its rows are named here.
            dump["recorder"] = json!({
                "seconds": recorder.rec.now(),
                "paused": recorder.rec.paused(),
                "view": format!("recorder view {:?}", recorder.view),
                "rows": recorder
                    .shown
                    .iter()
                    .map(|n| format!("recorder row {n}"))
                    .collect::<Vec<_>>(),
            });
        }
        dump["lesson_log"] = json!({
            "open": self.learn.log_open,
            "marked": self.learn.log_marked,
        });
        // Present only while a wire is under the pointer or picked, so a scenario can tell.
        if let Some(h) = &self.cabinet.wires_seen.1 {
            dump["wire_hovered"] = json!(h);
        }
        if let Some(h) = &self.cabinet.wires_seen.2 {
            dump["wire_picked_now"] = json!(h);
        }
        // Where the open sheet is on screen, so `click_sheet`, `move_sheet` and `drag_sheet` of the
        // QA harness can aim at sheet millimetres and survive a moved canvas: window point =
        // `x0 + mm_x * scale`, `y0 + mm_y * scale`. Present only while a sheet is on screen.
        if self.workspace == super::workspace::Workspace::Schematic
            && let (Some(view), Some((_, canvas))) =
                (self.canvas.schematic_ref(), self.wb.pointer.canvas_area)
        {
            let vp = &view.canvas.viewport;
            let origin = vp.world_to_screen(novo_canvas::Vec2::ZERO);
            dump["sheet_view"] = json!({
                "x0": canvas.min.x + origin.x,
                "y0": canvas.min.y + origin.y,
                "scale": vp.zoom,
            });
        }
        // Where the controls a lesson points at (`ui_click` anchors) are drawn now, as window
        // points, for `click_anchor` of the QA harness: id -> [x, y] of the middle. A control
        // folded away is listed under the control that opens it (the lesson's own fallback).
        let mut anchors = serde_json::Map::new();
        for id in self.learn_anchor_ids() {
            if let Some(r) = self.learn_anchor(&id) {
                let c = r.center();
                anchors.insert(id, json!([c.x, c.y]));
            }
        }
        // Where the devices of the 3D view are drawn (window points), by tag, for the QA steps
        // `click_device3d` and `drag_device3d`.
        let at3d: Option<Vec<(u64, [f32; 2])>> =
            ctx.data(|d| d.get_temp(eframe::egui::Id::new("qa_view3d_devices")));
        if let (Some(at3d), Some(doc)) = (at3d, self.backend.document()) {
            let mut m = serde_json::Map::new();
            for (raw, p) in at3d {
                if let Some(dev) = doc
                    .project()
                    .get::<novo_core::Device>(novo_core::DeviceId::from(raw))
                {
                    m.insert(dev.tag.to_string(), json!([p[0], p[1]]));
                }
            }
            dump["view3d_devices"] = serde_json::Value::Object(m);
        }
        let rows = self.learn_rows_json();
        if !rows.is_empty() {
            dump["learn_rows"] = serde_json::Value::Array(rows);
        }
        if let Some(v) = self.learn_space_json() {
            dump["learn_space"] = v;
        }
        if let Some(v) = self.lesson_json() {
            dump["lesson"] = v;
        }
        if let Some(v) =
            ctx.data(|d| d.get_temp::<String>(eframe::egui::Id::new("parts_status_place")))
        {
            // For `expect_scene`: where the docked Parts import line lies in its pane.
            dump["parts_status"] = serde_json::Value::String(v);
        }
        if let Some(v) =
            ctx.data(|d| d.get_temp::<String>(eframe::egui::Id::new("protection_chart_place")))
        {
            // For `expect_scene`: whether the Protection chart lies whole inside its pane.
            dump["protection_chart"] = serde_json::Value::String(v);
        }
        if let Some(v) =
            ctx.data(|d| d.get_temp::<String>(eframe::egui::Id::new("protection_verdict")))
        {
            // For `expect_scene`: the worst verdict word of the devices the Protection chart draws.
            dump["protection_verdict"] = serde_json::Value::String(v);
        }
        if !anchors.is_empty() {
            dump["learn_anchors"] = serde_json::Value::Object(anchors);
        }
        dump
    }
}

/// How often each short text (a pin name such as `1g`) is drawn, as
/// `text 1g x1` tokens for `expect_scene`.
fn short_texts_drawn(scene: &novo_canvas::Scene) -> Vec<String> {
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    for l in scene.iter().flat_map(|(_, it)| it.labels.iter()) {
        if l.text.chars().count() <= 6 {
            *counts.entry(l.text.as_str()).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .map(|(t, n)| format!("text {t} x{n}"))
        .collect()
}

/// How far each contact table (a coil's or an overload relay's contact image) sits from its
/// device, as tokens for `expect_scene`: `contacttable:-F2:gap00` (millimetres, two digits), and
/// `contacttablesfar:0` counting the tables more than 12 mm off their device. A table that
/// wandered to a far side of the symbol reads as belonging to another contact.
fn contact_tables(
    p: &novo_core::Project,
    page_scene: &novo_canvas::model::PageScene,
) -> Vec<String> {
    let scene = page_scene.scene();
    let mut out = Vec::new();
    let mut far = 0;
    for note in page_scene.notes().filter(|n| !n.rows.is_empty()) {
        let Some(sym) = p.symbol(note.symbol) else {
            continue;
        };
        let Some(item) = scene.get(novo_canvas::model::item_id(note.symbol)) else {
            continue;
        };
        // The table's text starts at the first row's pin name.
        let first = note.rows[0].pins.split('-').next().unwrap_or_default();
        let Some(from) = item.labels.iter().position(|l| l.text == first) else {
            continue;
        };
        let table = item.labels[from..]
            .iter()
            .map(|l| l.bounds())
            .fold(novo_canvas::Aabb::EMPTY, |b, l| b.union(&l));
        // The device: the box of its pins.
        let pins: Vec<_> = (0..sym.pins.len())
            .filter_map(|i| sym.pin_position(i as u16))
            .collect();
        if pins.is_empty() {
            continue;
        }
        let (x0, x1) = pins.iter().fold((f32::MAX, f32::MIN), |(a, b), q| {
            (a.min(q.x as f32), b.max(q.x as f32))
        });
        let (y0, y1) = pins.iter().fold((f32::MAX, f32::MIN), |(a, b), q| {
            (a.min(q.y as f32), b.max(q.y as f32))
        });
        let dx = (x0 - table.max.x).max(table.min.x - x1).max(0.0);
        let dy = (y0 - table.max.y).max(table.min.y - y1).max(0.0);
        let gap = dx.hypot(dy);
        if gap > 12.0 {
            far += 1;
        }
        let tag = match &sym.role {
            novo_core::SymbolRole::Device { device, .. } => {
                p.device(*device).map(|d| d.tag.to_string())
            }
            _ => None,
        };
        out.push(format!("contactgap:{:02}", (gap.round() as i64).min(99)));
        let side = if table.max.x <= x0 + 0.5 {
            "left"
        } else if table.min.x >= x1 - 0.5 {
            "right"
        } else if table.min.y >= y1 - 0.5 {
            "below"
        } else {
            "above"
        };
        out.push(format!("contactside:{side}"));
        out.push(format!(
            "contacttable:{}:gap{:02}",
            tag.unwrap_or_else(|| "?".into()),
            (gap.round() as i64).min(99)
        ));
    }
    out.push(format!("contacttablesfar:{far}"));
    out
}

/// The middle of the left edge, in the symbol's own coordinates, of the biggest rectangle of its artwork.
fn body_centre(app: &NovoApp, key: &str) -> Option<[f64; 2]> {
    let library = app.canvas.schematic_ref()?.editor.catalog.library();
    let symbol = library.get(key)?;
    symbol
        .graphics
        .iter()
        .filter_map(|g| match g {
            novo_symbols::Graphic::Rect { at, size, .. } => Some((
                size[0].abs() * size[1].abs(),
                [at[0], at[1] + size[1] / 2.0],
            )),
            // A motor or a lamp is a circle: its ring at the left edge is ink to pick.
            novo_symbols::Graphic::Circle { center, r, .. } => Some((
                std::f64::consts::PI * r * r,
                [center[0] - r.abs(), center[1]],
            )),
            _ => None,
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, c)| c)
}

/// The name `click_wire` knows a wire's end by: `-K1:1` for a device pin,
/// `feed:+24V` for a potential arrow, which has no tag. Junction ends have none.
fn wire_end_name(p: &novo_core::Project, end: &novo_core::Endpoint) -> Option<String> {
    let novo_core::Endpoint::Pin { symbol, pin } = end else {
        return None;
    };
    match &p.symbol(*symbol)?.role {
        novo_core::SymbolRole::PotentialFeed { potential } => {
            Some(format!("feed:{}", p.potential(*potential)?.name))
        }
        _ => p.pin_designation(novo_core::PinRef::new(*symbol, *pin)),
    }
}

#[cfg(test)]
mod tests {
    use super::wire_end_name;
    use novo_core::{Endpoint, SymbolRole};

    #[test]
    fn a_wire_that_ends_on_a_potential_arrow_can_be_named() {
        let mut doc = crate::backend::new_document("Example").unwrap();
        crate::app::example::build_example(&mut doc).unwrap();
        let p = doc.project();
        let mut arrow_ends = 0;
        for end in p.wires().flat_map(|w| [w.from, w.to]) {
            let Endpoint::Pin { symbol, .. } = end else {
                continue;
            };
            let SymbolRole::PotentialFeed { potential } = &p.symbol(symbol).unwrap().role else {
                continue;
            };
            let name = &p.potential(*potential).unwrap().name;
            assert_eq!(wire_end_name(p, &end), Some(format!("feed:{name}")));
            arrow_ends += 1;
        }
        assert!(arrow_ends > 0, "the example has wires on potential arrows");
    }
}
