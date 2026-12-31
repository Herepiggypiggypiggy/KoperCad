//! The site dossier: every report of the site in one printable HTML file.
//!
//! The sections are built from the same figures the screens show; this only lays them out.

use super::Ratings;
use super::throughput::Throughput;
use crate::model::Site;

/// What a section of the dossier holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Body {
    /// CSV text with a header row, shown as a table.
    Table(String),
    /// A drawing in SVG.
    Drawing(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub title: String,
    pub body: Body,
}

impl Section {
    pub fn table(title: &str, csv: String) -> Self {
        Self {
            title: title.into(),
            body: Body::Table(csv),
        }
    }

    pub fn drawing(title: &str, svg: String) -> Self {
        Self {
            title: title.into(),
            body: Body::Drawing(svg),
        }
    }
}

/// The rows of a CSV text, with quoted fields taken apart.
fn rows(csv: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = csv.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => row.push(std::mem::take(&mut field)),
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field));
                out.push(std::mem::take(&mut row));
            }
            '\r' if !quoted => {}
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        out.push(row);
    }
    out
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The machines of the site as a table.
pub fn machines(site: &Site, ratings: &Ratings) -> Section {
    let mut csv = String::from("tag,machine,area,module,rated\n");
    for i in site.instances.values() {
        let area = i
            .area
            .and_then(|a| site.areas.get(&a))
            .map(|a| a.name.clone())
            .unwrap_or_default();
        let rated = if ratings.contains_key(&i.snapshot.module_id) {
            "yes"
        } else {
            "no"
        };
        let row = [
            super::tag(site, i.id),
            i.name.clone(),
            area,
            i.snapshot.module_id.clone(),
            rated.to_string(),
        ];
        csv.push_str(&row.map(|f| super::csv_field(&f)).join(","));
        csv.push('\n');
    }
    Section::table("Machines", csv)
}

/// The throughput of the site as a table.
pub fn throughput_table(t: &Throughput) -> Section {
    let mut csv =
        String::from("machine,output,rate,working %,starved %,blocked %,broken %,limits\n");
    for s in &t.stations {
        let row = [
            format!("{} {}", s.tag, s.name),
            format!("{:.1} {}", s.output, s.unit.per_min()),
            format!("{:.1} {}", s.rate, s.unit.per_min()),
            format!("{:.0}", s.shares.working * 100.0),
            format!("{:.0}", s.shares.starved * 100.0),
            format!("{:.0}", s.shares.blocked * 100.0),
            format!("{:.0}", s.shares.down * 100.0),
            if t.bottlenecks.contains(&s.instance) {
                "bottleneck".into()
            } else {
                String::new()
            },
        ];
        csv.push_str(&row.map(|f| super::csv_field(&f)).join(","));
        csv.push('\n');
    }
    Section::table("Throughput", csv)
}

/// The whole dossier as one HTML page. Sections without rows are left out.
pub fn html(site: &Site, sections: &[Section]) -> String {
    let kept: Vec<&Section> = sections
        .iter()
        .filter(|s| match &s.body {
            Body::Table(csv) => rows(csv).len() > 1,
            Body::Drawing(svg) => !svg.is_empty(),
        })
        .collect();
    let name = escape(&site.name);
    let mut out = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Site dossier: {name}</title>\
         <style>body{{font:12px sans-serif}}table{{border-collapse:collapse;width:100%}}\
         td,th{{border:1px solid #888;padding:3px 5px;text-align:left}}\
         h2{{break-before:page}}svg{{max-width:100%;height:auto}}</style></head><body>\
         <h1>Site dossier: {name}</h1>\
         <p>{} machines, {} links, {} areas. Every figure is a planning value; see the \
         assumptions in each report.</p><ol>",
        site.instances.len(),
        site.links.len(),
        site.areas.len()
    );
    for (n, s) in kept.iter().enumerate() {
        out.push_str(&format!(
            "<li><a href=\"#s{n}\">{}</a></li>",
            escape(&s.title)
        ));
    }
    out.push_str("</ol>");
    for (n, s) in kept.iter().enumerate() {
        out.push_str(&format!("<h2 id=\"s{n}\">{}</h2>", escape(&s.title)));
        match &s.body {
            Body::Drawing(svg) => out.push_str(svg),
            Body::Table(csv) => {
                out.push_str("<table>");
                for (r, row) in rows(csv).iter().enumerate() {
                    let cell = if r == 0 { "th" } else { "td" };
                    out.push_str("<tr>");
                    for f in row {
                        out.push_str(&format!("<{cell}>{}</{cell}>", escape(f)));
                    }
                    out.push_str("</tr>");
                }
                out.push_str("</table>");
            }
        }
    }
    out.push_str("</body></html>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::testing::{add, ratings};

    #[test]
    fn quoted_fields_and_markup_survive() {
        assert_eq!(
            rows("a,b\n\"x, \"\"y\"\"\",z\n"),
            vec![vec!["a", "b"], vec!["x, \"y\"", "z"]]
        );
        let mut site = Site::new("A <plant>");
        add(&mut site, "core.pump", "P1", 0.0);
        let page = html(
            &site,
            &[
                machines(&site, &ratings()),
                Section::table("Empty", "only,a,header\n".into()),
                Section::drawing("Single line", "<svg></svg>".into()),
            ],
        );
        assert!(page.contains("A &lt;plant&gt;") && page.contains("<td>-P1</td>"));
        assert!(!page.contains("Empty"));
        assert!(page.contains("<svg></svg>"));
    }
}
