//! "What it adds" in the person's words: names and counts, not the package's file paths
//! (PW-B-004). The paths stay under "Files, checked at every start".

use novo_addons::manifest::Manifest;

/// Kinds that are listed by name, with their heading.
const NAMED: [(&str, &str); 6] = [
    ("wizard", "Wizards"),
    ("template", "Templates"),
    ("example", "Examples"),
    ("lesson-pack", "Lesson packs"),
    ("simulation", "Simulations"),
    ("safety-function-set", "Safety function sets"),
];

/// One line per sort of thing the add-on's data brings; `read` gives a packaged file.
pub(super) fn lines(manifest: &Manifest, read: impl Fn(&str) -> Option<Vec<u8>>) -> Vec<String> {
    let table = |file: &str| {
        read(file)
            .and_then(|b| String::from_utf8(b).ok())
            .and_then(|s| s.parse::<toml::Table>().ok())
    };
    let of = |kind: &str| {
        manifest
            .contributions
            .iter()
            .filter(|c| c.kind == kind)
            .collect::<Vec<_>>()
    };
    let mut out = Vec::new();
    for (kind, heading) in NAMED {
        let names: Vec<String> = of(kind)
            .iter()
            .filter_map(|c| {
                let t = table(&c.file)?;
                // The name sits in the table named after the kind (`[wizard]`, `[pack]`), or at
                // the top of the file.
                let t = match t.get(kind).or_else(|| t.get("pack")) {
                    Some(toml::Value::Table(inner)) => inner,
                    _ => &t,
                };
                let name = t.get("title").or_else(|| t.get("name"))?.as_str()?;
                Some(name.to_owned())
            })
            .collect();
        let unnamed = of(kind).len() - names.len();
        if !names.is_empty() {
            let more = match unnamed {
                0 => String::new(),
                n => format!(" and {n} more"),
            };
            out.push(format!("{heading}: {}{more}", names.join(", ")));
        } else if unnamed > 0 {
            out.push(format!("{heading}: {unnamed}"));
        }
    }
    let parts: usize = of("parts")
        .iter()
        .filter_map(|c| Some(table(&c.file)?.get("part")?.as_array()?.len()))
        .sum();
    if parts > 0 {
        out.push(format!("{parts} parts for the parts catalogue"));
    }
    for (kind, one) in [
        (
            "cogs-library",
            "Cogs for the cog library (small calculation and control blocks)",
        ),
        (
            "controller-profile",
            "A controller profile for the live view",
        ),
        ("machine-module", "A machine module for the Factory builder"),
    ] {
        if !of(kind).is_empty() {
            out.push(one.to_owned());
        }
    }
    let listed = NAMED.iter().map(|(kind, _)| *kind).chain([
        "parts",
        "cogs-library",
        "controller-profile",
        "machine-module",
    ]);
    let listed: Vec<&str> = listed.collect();
    if manifest
        .contributions
        .iter()
        .any(|c| !listed.contains(&c.kind.as_str()))
    {
        out.push("Other data for its own functions".to_owned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_add_on_adds_reads_as_names_and_counts() {
        let mut manifest = Manifest::parse(
            br#"
[addon]
id = "looktest"
name = "Look test"
version = "1.0.0"
publisher = "KoperVonk"
description = "x"
requires_app = ">=0.1.0"
api_version = 3
license = "MIT"
permissions = []
"#,
        )
        .unwrap();
        for (kind, file) in [
            ("wizard", "data/a.wizard.toml"),
            ("parts", "data/a.parts.toml"),
        ] {
            manifest
                .contributions
                .push(novo_addons::manifest::Contribution {
                    kind: kind.into(),
                    file: file.into(),
                });
        }
        let got = lines(&manifest, |file| {
            Some(match file {
                "data/a.wizard.toml" => b"title = \"24 V budget\"".to_vec(),
                _ => b"[[part]]\n[[part]]\n".to_vec(),
            })
        });
        assert_eq!(
            got,
            ["Wizards: 24 V budget", "2 parts for the parts catalogue"]
        );
    }
}
