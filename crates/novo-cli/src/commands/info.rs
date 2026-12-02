//! `kopercad-cli info` and `compare`.
use std::io::Write;
use std::path::{Path, PathBuf};

use novo_core::Project;

use crate::commands::{print, read};
use crate::{Failure, exit};

pub(crate) fn info_text(p: &Project, path: &Path) -> String {
    let mut lines = vec![
        format!("Project:     {}", p.info().name),
        format!("File:        {}", path.display()),
    ];
    if !p.info().description.is_empty() {
        lines.push(format!("Description: {}", p.info().description));
    }
    let pages = p.pages_in_order();
    lines.push(format!("Pages:       {}", pages.len()));
    for page in pages {
        if page.title.is_empty() {
            lines.push(format!("  {}", page.name));
        } else {
            lines.push(format!("  {}  {}", page.name, page.title));
        }
    }
    lines.push(format!("Devices:     {}", p.devices().count()));
    lines.push(format!("Symbols:     {}", p.symbols().count()));
    lines.push(format!("Wires:       {}", p.wires().count()));
    lines.push(format!("Nets:        {}", p.netlist().nets().len()));
    lines.push(format!("Potentials:  {}", p.potentials().count()));
    lines.push(format!("Terminals:   {}", p.terminals().count()));
    lines.push(format!("Cables:      {}", p.cables().count()));
    lines.push(format!("Parts:       {}", p.parts().count()));
    lines.join("\n")
}

/// `info`.
pub(crate) fn info(file: PathBuf, json: bool, out: &mut dyn Write) -> Result<i32, Failure> {
    let project = read(&file)?;
    let info = novo_py::info_json(&project, Some(&file));
    if json {
        let mut value = info;
        value["page_list"] = novo_py::pages_json(&project);
        print(out, &format!("{value:#}"))?;
    } else {
        print(out, &info_text(&project, &file))?;
    }
    Ok(exit::OK)
}

/// `compare`.
pub(crate) fn compare(
    before: PathBuf,
    after: PathBuf,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let (a, b) = (read(&before)?, read(&after)?);
    let c = novo_interop::compare::compare_projects(&a, &b);
    print(out, &c.text())?;
    Ok(if c.is_equal() {
        exit::OK
    } else {
        exit::PROBLEMS
    })
}
