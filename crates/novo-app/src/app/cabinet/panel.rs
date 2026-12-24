//! A section for the Cabinet inspector: the panel-building data of a placed
//! device (power loss, mounting type and the four clearances), editable in
//! place. The inspector (`inspector.rs`) calls [`show`] inside its
//! device block and passes the edit on as `Ask::SetPanelValue`; [`command`]
//! turns it into the validated one-undo-step command, through
//! `novo_parts::PropertySheet`.

use eframe::egui;
use novo_core::{AnyId, Device, DeviceId, Project};
use novo_parts::{PanelData, keys};

/// The fields in the order they are shown: key, label, unit.
const NUMBERS: [(&str, &str, &str); 8] = [
    (keys::POWER_LOSS_W, "Power loss", "W"),
    (keys::LOAD_FACTOR, "Load factor", "0 to 1"),
    (keys::MAX_AMBIENT_C, "Max ambient", "°C"),
    (keys::MAX_SURFACE_C, "Max surface", "°C"),
    (keys::CLEARANCE_ABOVE_MM, "Space above", "mm"),
    (keys::CLEARANCE_BELOW_MM, "Space below", "mm"),
    (keys::CLEARANCE_LEFT_MM, "Space left", "mm"),
    (keys::CLEARANCE_RIGHT_MM, "Space right", "mm"),
];

/// Text buffers of the inspector, one per field (the numbers, then the
/// mounting type).
#[derive(Default)]
pub(in crate::app) struct PanelFields {
    text: [String; 8],
    /// Set once a field's text was handed on after it lost focus. egui reports
    /// the loss on two frames in a row after Enter, which sent the edit (and a
    /// refusal) twice; typing in the field or focusing it again clears the mark.
    sent: [bool; 8],
    /// The device the buffers belong to; they are cleared when it changes.
    device: Option<u64>,
}

/// One edit asked for: the device, the property key and the typed text.
pub(in crate::app) struct PanelEdit {
    pub device: u64,
    pub key: &'static str,
    pub text: String,
}

fn shown(value: Option<f64>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}

/// The panel-building values a device has, its own over its part's.
pub(in crate::app) fn panel_data(project: &Project, device: &Device) -> PanelData {
    let part = device
        .parts
        .first()
        .and_then(|p| project.part(*p))
        .map(|p| &p.properties);
    PanelData::of_device(&device.properties, part)
}

/// Draws the section for a placed device and returns the edit the user just
/// committed (Enter or leaving the field), if any.
pub(in crate::app) fn show(
    ui: &mut egui::Ui,
    fields: &mut PanelFields,
    project: &Project,
    id: u64,
) -> Option<PanelEdit> {
    let device = project.get::<Device>(DeviceId::from(id))?;
    if fields.device != Some(id) {
        *fields = PanelFields {
            device: Some(id),
            ..Default::default()
        };
    }
    let data = panel_data(project, device);
    let current = [
        shown(data.power_loss_w),
        shown(data.load_factor),
        shown(data.max_ambient_c),
        shown(data.max_surface_c),
        shown(data.clearances.above_mm),
        shown(data.clearances.below_mm),
        shown(data.clearances.left_mm),
        shown(data.clearances.right_mm),
    ];
    let mut edit = None;
    let mut picked: Option<String> = None;
    let set = current.iter().filter(|v| !v.is_empty()).count()
        + usize::from(data.mounting.is_some())
        + usize::from(data.loss_estimated);
    novo_theme::widgets::collapsing_section(
        ui,
        ("cabinet_panel_data", id),
        "Panel data",
        &if set == 0 {
            "not set".to_owned()
        } else {
            format!("{set} set")
        },
        set > 0,
        |ui| {
            let ctx = ui.ctx().clone();
            if current.iter().all(String::is_empty) && data.mounting.is_none() {
                crate::app::window_help::add(
                    &ctx,
                    "No data from the part. Type it here, or pick a part with a data sheet.",
                );
            } else {
                crate::app::window_help::add(&ctx, "A value here overrides the part's.");
            }
            crate::app::window_help::add(
                &ctx,
                "Space is measured as the part is drawn, before rotating.",
            );
            ui.add_space(6.0);
            for (i, (key, label, unit)) in NUMBERS.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(*label);
                    let typed = fields.text[i].trim();
                    let temperature = novo_parts::is_temperature_key(key);
                    let (lo, hi) = novo_parts::TEMPERATURE_RANGE_C;
                    let bad = !typed.is_empty()
                        && novo_parts::parse_number(typed).is_none_or(|v| {
                            if temperature {
                                !(lo..=hi).contains(&v)
                            } else {
                                v < 0.0 || (*key == keys::LOAD_FACTOR && v > 1.0)
                            }
                        });
                    let mut field = egui::TextEdit::singleline(&mut fields.text[i])
                        .id_salt(("cabinet_panel_field", id, *key))
                        .hint_text("not set")
                        .desired_width(64.0);
                    if bad {
                        field = field.text_color(ui.visuals().error_fg_color);
                    }
                    let response = ui.add(field);
                    ui.weak(*unit);
                    if bad {
                        response.clone().on_hover_text(if temperature {
                            format!("A temperature from {lo:.0} to {hi:.0} °C")
                        } else if *key == keys::LOAD_FACTOR {
                            "A share from 0 to 1".to_owned()
                        } else {
                            "A number of 0 or more".to_owned()
                        });
                    }
                    if !response.has_focus() && !response.lost_focus() && !bad {
                        fields.text[i] = current[i].clone();
                    }
                    if response.has_focus() || response.changed() {
                        fields.sent[i] = false;
                    }
                    if response.lost_focus()
                        && !fields.sent[i]
                        && fields.text[i].trim() != current[i]
                    {
                        fields.sent[i] = true;
                        edit = Some(PanelEdit {
                            device: id,
                            key,
                            text: fields.text[i].clone(),
                        });
                    }
                });
            }
            if novo_parts::loss_unconfirmed(project, device) {
                ui.weak("Loss figure not confirmed: no second reader has checked it.");
            }
            ui.horizontal(|ui| {
                let mut estimated = data.loss_estimated;
                let r = ui
                    .add_enabled(
                        data.power_loss_w.is_some(),
                        egui::Checkbox::new(&mut estimated, "Loss is an estimate"),
                    )
                    .on_hover_text("Planning figure, not from the maker's data sheet");
                if r.changed() {
                    edit = Some(PanelEdit {
                        device: id,
                        key: keys::POWER_LOSS_SOURCE,
                        text: if estimated {
                            novo_parts::ESTIMATED.to_owned()
                        } else {
                            String::new()
                        },
                    });
                }
            });
            ui.horizontal(|ui| {
                ui.label("Mounting");
                let mounting = data.mounting;
                egui::ComboBox::from_id_salt(("cabinet_panel_mounting", id))
                    .selected_text(mounting.map_or("not set", |m| m.label()))
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(mounting.is_none(), "not set").clicked() {
                            picked = Some(String::new());
                        }
                        for m in novo_parts::Mounting::ALL {
                            if ui
                                .selectable_label(mounting == Some(m), m.label())
                                .clicked()
                            {
                                picked = Some(m.as_str().to_owned());
                            }
                        }
                    });
            });
        },
    );
    let mounting = data.mounting.map_or("", |m| m.as_str());
    if let Some(text) = picked
        && text != mounting
    {
        edit = Some(PanelEdit {
            device: id,
            key: keys::MOUNTING,
            text,
        });
    }
    edit
}

/// The command for an edit, checked like the property sheet checks it. A new
/// or cleared power loss also drops the device's own "estimate" flag: the flag
/// described the old figure, and would come back with the next one typed.
pub(in crate::app) fn command(
    project: &Project,
    edit: &PanelEdit,
) -> Result<Option<novo_core::Command>, novo_parts::EditError> {
    let target = AnyId::from(DeviceId::from(edit.device));
    let sheet = novo_parts::PropertySheet::build(project, &[target]);
    let main = sheet
        .edit(
            project,
            &novo_parts::RowKey::PartData(edit.key.into()),
            &edit.text,
        )
        .map_err(|e| named(e, edit.key))?;
    let own_flag = project
        .get::<Device>(DeviceId::from(edit.device))
        .is_some_and(|d| d.properties.contains_key(keys::POWER_LOSS_SOURCE));
    if edit.key != keys::POWER_LOSS_W || !own_flag {
        return Ok(main);
    }
    let Some(main) = main else {
        return Ok(None);
    };
    let clear = sheet.edit(
        project,
        &novo_parts::RowKey::PartData(keys::POWER_LOSS_SOURCE.into()),
        "",
    )?;
    Ok(Some(match clear {
        Some(clear) => novo_core::Command::Batch {
            label: "Set power loss".into(),
            commands: vec![main, clear],
        },
        None => main,
    }))
}

/// The sheet names a field it has no row for `part.<key>`; the inspector says
/// what its own label says.
fn named(error: novo_parts::EditError, key: &str) -> novo_parts::EditError {
    use novo_parts::EditError;
    let raw = format!("part.{key}");
    let Some((_, label, _)) = NUMBERS.iter().find(|(k, _, _)| *k == key) else {
        return error;
    };
    match error {
        EditError::NotANumber { label: l } if l == raw => EditError::NotANumber {
            label: (*label).into(),
        },
        EditError::Invalid {
            label: l,
            value,
            hint,
        } if l == raw => EditError::Invalid {
            label: (*label).into(),
            value,
            hint,
        },
        other => other,
    }
}
