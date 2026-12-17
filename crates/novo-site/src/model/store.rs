//! Keeping the site in the project. The site is one block of project data, written through
//! the document so every edit is one undo step and the project stays a valid ordinary
//! project when no add-on is installed.

use novo_core::{AddonBlock, Document, ModelError, Project, Result, Tx};

use super::regen::{self, Accept, ApplyReport, Desired, Generator, Owner, Plan};
use super::site::{SITE_FORMAT, Site};
use std::collections::BTreeSet;

/// Owner id and block name under which the site is stored. Reserved for the core.
pub const ADDON: &str = "novo-site";
pub const BLOCK: &str = "site";

fn refuse(reason: impl ToString) -> ModelError {
    ModelError::Refused {
        what: "Site".into(),
        reason: reason.to_string(),
    }
}

/// The site of a project: `Ok(None)` when it has none, an error when the block cannot be read
/// (for example written by a newer program: it is then left untouched).
pub fn load(project: &Project) -> std::result::Result<Option<Site>, String> {
    let Some(block) = project.info().addon_data.get(ADDON, BLOCK) else {
        return Ok(None);
    };
    if block.format > SITE_FORMAT {
        return Err(format!(
            "The site was written by a newer program (format {}, this one reads {SITE_FORMAT})",
            block.format
        ));
    }
    serde_json::from_str(&block.text)
        .map(Some)
        .map_err(|e| format!("The site data cannot be read: {e}"))
}

fn encode(site: &Site) -> Result<AddonBlock> {
    Ok(AddonBlock {
        format: SITE_FORMAT,
        text: serde_json::to_string(site).map_err(refuse)?,
    })
}

/// Writes the site inside a transaction.
pub fn save_in(tx: &mut Tx<'_>, site: &Site) -> Result<()> {
    tx.set_addon_block(ADDON, BLOCK, encode(site)?)
}

/// Runs `edit` on the project's site (a new one if there is none) as one undo step. When the
/// closure fails, nothing is written.
pub fn edit<R>(
    doc: &mut Document,
    label: &str,
    edit: impl FnOnce(&mut Site) -> std::result::Result<R, super::site::SiteError>,
) -> Result<R> {
    let mut site = load(doc.project())
        .map_err(refuse)?
        .unwrap_or_else(|| Site::new(&doc.project().info().name));
    let value = edit(&mut site).map_err(refuse)?;
    let block = encode(&site)?;
    doc.transact(label, |tx| tx.set_addon_block(ADDON, BLOCK, block))?;
    Ok(value)
}

/// Plans a regeneration for the given owners against the stored site.
pub fn plan(
    project: &Project,
    desired: &[Desired],
    scope: &BTreeSet<Owner>,
) -> std::result::Result<Plan, String> {
    let site = load(project)?.ok_or_else(|| "The project has no site".to_string())?;
    Ok(regen::plan(&site.ownership, desired, project, scope))
}

/// Applies a plan as one undo step: the generated objects and the marks change together.
pub fn apply(
    doc: &mut Document,
    label: &str,
    plan: &Plan,
    desired: &[Desired],
    accept: &Accept,
    generator: &mut dyn Generator,
) -> Result<ApplyReport> {
    let mut site = load(doc.project())
        .map_err(refuse)?
        .ok_or_else(|| refuse("The project has no site"))?;
    let (report, _) = doc.transact(label, |tx| {
        let report = regen::apply(tx, &mut site.ownership, plan, desired, accept, generator)?;
        save_in(tx, &site)?;
        Ok(report)
    })?;
    Ok(report)
}
