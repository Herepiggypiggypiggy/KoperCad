//! Everything the safety documentation sheets print, read from the
//! project: one row per safety function with its required and achieved
//! level, and the findings about what is not rated.

use novo_core::Project;

use crate::safety::{SafetyFunction, functions, rate};

/// One safety function as the pack prints it.
#[derive(Debug, Clone)]
pub struct FunctionDoc {
    pub function: SafetyFunction,
    pub required: String,
    pub achieved: Option<String>,
    pub pfhd: Option<f64>,
    pub met: Option<bool>,
}

/// The pack.
#[derive(Debug, Clone)]
pub struct Pack {
    pub functions: Vec<FunctionDoc>,
    /// Findings, plain sentences.
    pub notes: Vec<String>,
}

impl Pack {
    /// Nothing to print.
    pub fn is_empty(&self) -> bool {
        self.functions.is_empty()
    }

    /// One word for the project: "Not met" when a function misses its
    /// level, "Complete" when every function is rated and met, else "Open".
    pub fn overall(&self) -> &'static str {
        if self.functions.iter().any(|f| f.met == Some(false)) {
            "Not met"
        } else if !self.functions.is_empty()
            && self.functions.iter().all(|f| f.met == Some(true))
            && self.notes.is_empty()
        {
            "Complete"
        } else {
            "Open"
        }
    }
}

/// Reads the pack from the project.
pub fn read_pack(project: &Project) -> Pack {
    build(project, &functions(project))
}

/// Builds the pack from functions.
pub fn build(project: &Project, list: &[SafetyFunction]) -> Pack {
    let mut notes = Vec::new();
    let docs = list
        .iter()
        .map(|f| {
            let rating = rate(project, f);
            if rating.met().is_none() {
                notes.push(format!("{}: not rated yet", f.name));
            }
            FunctionDoc {
                required: if rating.sil_route {
                    rating.required_sil.to_string()
                } else {
                    rating.required.to_string()
                },
                achieved: if rating.sil_route {
                    rating.sil_total.as_ref().map(|t| t.sil.to_string())
                } else {
                    rating.total.as_ref().map(|t| t.pl.to_string())
                },
                pfhd: if rating.sil_route {
                    rating.sil_total.as_ref().map(|t| t.pfh)
                } else {
                    rating.total.as_ref().map(|t| t.pfhd)
                },
                met: rating.met(),
                function: f.clone(),
            }
        })
        .collect();
    Pack {
        functions: docs,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use novo_core::Document;

    #[test]
    fn an_unrated_function_is_named_and_the_pack_stays_open() {
        let doc = Document::default();
        let p = build(doc.project(), &[SafetyFunction::new("Door")]);
        assert_eq!(p.notes, ["Door: not rated yet"]);
        assert_eq!(p.overall(), "Open");
        assert!(!p.is_empty());
        assert!(build(doc.project(), &[]).is_empty());
    }
}
