//! `kopercad-cli manual`.
use std::io::Write;
use std::path::Path;

use crate::{Failure, exit};

/// `manual`: writes the site, with the screenshots found in `images`.
pub(crate) fn manual(
    dir: &Path,
    images: Option<&Path>,
    out: &mut dyn Write,
) -> Result<i32, Failure> {
    let mut found: Vec<(String, Vec<u8>)> = Vec::new();
    if let Some(images) = images {
        let entries = std::fs::read_dir(images)
            .map_err(|e| Failure::new(exit::READ, format!("{}: {e}", images.display())))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "png")
                && let (Some(stem), Ok(bytes)) = (
                    path.file_stem().and_then(|s| s.to_str()),
                    std::fs::read(&path),
                )
            {
                found.push((stem.to_string(), bytes));
            }
        }
        found.sort();
    }
    let borrowed: Vec<(&str, &[u8])> = found
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    let index = novo_workflow::manual::write_site(dir, env!("CARGO_PKG_VERSION"), &borrowed)
        .map_err(|e| Failure::new(exit::WRITE, format!("{}: {e}", dir.display())))?;
    writeln!(out, "Manual written: {}", index.display())
        .map_err(|e| Failure::new(exit::WRITE, e.to_string()))?;
    Ok(exit::OK)
}
