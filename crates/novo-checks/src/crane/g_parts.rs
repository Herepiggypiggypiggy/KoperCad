//! Group G: parts.

use super::{DeviceClass, Model, Sink};

pub(super) fn check(model: &Model, sink: &mut Sink<'_>) {
    for d in model
        .tagged
        .iter()
        .filter(|d| d.class == DeviceClass::Device)
    {
        if d.in_cabinet && d.part_type.is_none() {
            sink.add("G01", &d.tag, "cabinet device has no part");
        }
        if let Some(part) = &d.part_type
            && !d.type_text.trim().is_empty()
            && !part.trim().eq_ignore_ascii_case(d.type_text.trim())
        {
            sink.add(
                "G02",
                &d.tag,
                format!(
                    "type text `{}` does not match the part `{part}`",
                    d.type_text
                ),
            );
        }
        if let (Some(coil), Some(ctl)) = (d.part_coil_voltage, d.control_voltage)
            && (coil - ctl).abs() > 1e-9
        {
            sink.add(
                "G03",
                &d.tag,
                format!("coil voltage {coil} V does not match the control voltage {ctl} V"),
            );
        }
        if d.part_preferred == Some(false) {
            sink.add("G04", &d.tag, "part is not one of the preferred parts");
        }
    }
}
