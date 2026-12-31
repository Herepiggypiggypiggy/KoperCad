//! Where each part of the project is used: the devices and cables that carry it, the
//! terminals built with it and the terminal strip styles that name it.

use novo_core::{CableId, DeviceId, PartId, Project, TerminalId, natural_cmp};

use crate::assign::strip_styles;

/// One part of the project and what carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartUse {
    pub id: PartId,
    pub manufacturer: String,
    pub order_number: String,
    pub description: String,
    /// The devices that list the part, in tag order.
    pub devices: Vec<(DeviceId, String)>,
    /// The cables of this type, in tag order.
    pub cables: Vec<(CableId, String)>,
    /// The terminals built with it, their own or by their strip's style, as `-X1:3`.
    pub terminals: Vec<(TerminalId, String)>,
    /// Strips whose style names it while no terminal of that strip is built with it.
    pub strips: Vec<(DeviceId, String)>,
}

impl PartUse {
    pub fn count(&self) -> usize {
        self.devices.len() + self.cables.len() + self.terminals.len() + self.strips.len()
    }
}

/// Every part of the project, by maker and order number; a part nothing carries is listed too.
pub fn where_used(project: &Project) -> Vec<PartUse> {
    let styles = strip_styles(project);
    let built: Vec<_> = project
        .terminals()
        .filter_map(|t| {
            let part = novo_terminals::terminal_part(project, t.id)?;
            let strip = project.device(t.strip)?;
            Some((part, t.strip, t.id, format!("{}:{}", strip.tag, t.name)))
        })
        .collect();
    let mut parts: Vec<PartUse> = project
        .parts()
        .map(|p| {
            let mut devices: Vec<(DeviceId, String)> = project
                .devices()
                .filter(|d| d.parts.contains(&p.id))
                .map(|d| (d.id, d.tag.to_string()))
                .collect();
            devices.sort_by(|a, b| natural_cmp(&a.1, &b.1));
            let mut cables: Vec<(CableId, String)> = project
                .cables()
                .filter(|c| c.part == Some(p.id))
                .map(|c| (c.id, c.tag.to_string()))
                .collect();
            cables.sort_by(|a, b| natural_cmp(&a.1, &b.1));
            let mut terminals: Vec<(TerminalId, String)> = built
                .iter()
                .filter(|(part, ..)| *part == p.id)
                .map(|(_, _, id, name)| (*id, name.clone()))
                .collect();
            terminals.sort_by(|a, b| natural_cmp(&a.1, &b.1));
            let mut strips: Vec<(DeviceId, String)> = styles
                .iter()
                .filter(|(strip, _, part)| {
                    *part == p.id && !built.iter().any(|b| b.0 == p.id && b.1 == *strip)
                })
                .filter_map(|(strip, ..)| Some((*strip, project.device(*strip)?.tag.to_string())))
                .collect();
            strips.sort_by(|a, b| natural_cmp(&a.1, &b.1));
            strips.dedup();
            PartUse {
                id: p.id,
                manufacturer: p.manufacturer.clone(),
                order_number: p.order_number.clone(),
                description: p.description.clone(),
                devices,
                cables,
                terminals,
                strips,
            }
        })
        .collect();
    parts.sort_by(|a, b| {
        natural_cmp(&a.manufacturer, &b.manufacturer)
            .then_with(|| natural_cmp(&a.order_number, &b.order_number))
    });
    parts
}

#[cfg(test)]
mod tests {
    use novo_core::Document;

    use super::*;
    use crate::{AssignMode, Catalog, assign_part};

    #[test]
    fn a_part_lists_the_devices_that_carry_it() {
        let catalog = Catalog::starter();
        let part = catalog.parts()[0].clone();
        let mut doc = Document::new(Project::new("used"));
        let ids: Vec<DeviceId> = ["-K2", "-K10"]
            .iter()
            .map(|tag| {
                let id = doc
                    .transact("add", |tx| tx.add_device(tag.parse().unwrap(), ""))
                    .unwrap();
                id.0
            })
            .collect();
        let command = assign_part(doc.project(), &ids, &part, AssignMode::Replace).unwrap();
        doc.execute(command).unwrap();
        let used = where_used(doc.project());
        assert_eq!(used.len(), 1);
        assert_eq!(used[0].count(), 2);
        let tags: Vec<&str> = used[0].devices.iter().map(|d| d.1.as_str()).collect();
        assert_eq!(tags, ["-K2", "-K10"]);
    }
}
