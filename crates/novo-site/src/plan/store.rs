//! Keeping the plan geometry in the project, as the second block `plan` of the add-on
//! `novo-site`. One edit is one undo step; without the add-on the project stays valid.

use novo_core::{AddonBlock, Document, ModelError, Project, Result, Tx};

use super::{PLAN_FORMAT, PlanData, PlanError};
use crate::model::store::ADDON;

/// Block name of the plan inside the add-on data.
pub const BLOCK: &str = "plan";

fn refuse(reason: impl ToString) -> ModelError {
    ModelError::Refused {
        what: "Site plan".into(),
        reason: reason.to_string(),
    }
}

/// The plan of a project: `Ok(None)` when it has none, an error when the block was written by a
/// newer program or cannot be read (it is then left untouched).
pub fn load(project: &Project) -> std::result::Result<Option<PlanData>, String> {
    let Some(block) = project.info().addon_data.get(ADDON, BLOCK) else {
        return Ok(None);
    };
    if block.format > PLAN_FORMAT {
        return Err(format!(
            "The site plan was written by a newer program (format {}, this one reads {PLAN_FORMAT})",
            block.format
        ));
    }
    serde_json::from_str(&block.text)
        .map(Some)
        .map_err(|e| format!("The site plan cannot be read: {e}"))
}

/// Writes `plan` inside a transaction of the caller's.
pub fn save_in(tx: &mut Tx<'_>, plan: &PlanData) -> Result<()> {
    let block = AddonBlock {
        format: PLAN_FORMAT,
        text: serde_json::to_string(plan).map_err(refuse)?,
    };
    tx.set_addon_block(ADDON, BLOCK, block)
}

/// Runs `edit` on the plan (a new one if there is none) as one undo step. When the closure
/// fails nothing is written.
pub fn edit<R>(
    doc: &mut Document,
    label: &str,
    edit: impl FnOnce(&mut PlanData) -> std::result::Result<R, PlanError>,
) -> Result<R> {
    let mut plan = load(doc.project()).map_err(refuse)?.unwrap_or_default();
    let value = edit(&mut plan).map_err(refuse)?;
    let block = AddonBlock {
        format: PLAN_FORMAT,
        text: serde_json::to_string(&plan).map_err(refuse)?,
    };
    doc.transact(label, |tx| tx.set_addon_block(ADDON, BLOCK, block))?;
    Ok(value)
}
