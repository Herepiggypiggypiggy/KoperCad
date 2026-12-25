//! PDF export: the last export, sheet exports, workshop paper, options, print preview and folder.

/// PDF export: the last export, sheet exports, workshop paper, options, print preview and folder.
pub(crate) struct ExportState {
    /// The last PDF written, for tests and the toast.
    pub(in crate::app) last: Option<std::path::PathBuf>,
    /// The PDF export running on a worker thread, while one runs.
    pub(in crate::app) pdf_job: Option<crate::app::pdf::PdfJob>,
    /// Hash of each spreadsheet export this session wrote, by path: only a
    /// file still identical to what we wrote is replaced by the next export.
    pub(in crate::app) sheets: std::collections::BTreeMap<std::path::PathBuf, u64>,
    /// Paper of the workshop pack's drilling template.
    pub(in crate::app) paper: novo_layout::template::Paper,
    /// PDFs of parts of the installation that wait for the one being written.
    pub(in crate::app) pdf_queue: crate::app::pdf::split::Queue,
    /// The PDF options dialog (File > Export print > Export PDF with options...), while open.
    pub(in crate::app) pdf_options: Option<crate::app::pdf::options::PdfOptionsState>,
    /// The print preview and plot sets window (File > Export print > Print preview and plot sets...), while open.
    pub(in crate::app) print_preview: Option<Box<crate::app::print_preview::PrintPreview>>,
    /// The export command that ran last: a file reported after it is
    /// recorded as its output, even when a dialog finishes the job later.
    pub(in crate::app) command: String,
    /// Test hook: what the last "Open" button would have opened.
    #[cfg(test)]
    pub(in crate::app) opened: Option<std::path::PathBuf>,
    /// Test hook: the folder PDFs go to instead of `<Documents>\KoperCAD`.
    #[cfg(test)]
    pub(in crate::app) pdf_dir: Option<std::path::PathBuf>,
}

impl Default for ExportState {
    fn default() -> Self {
        Self {
            last: None,
            pdf_job: None,
            sheets: Default::default(),
            paper: novo_layout::template::Paper::A4,
            pdf_queue: Default::default(),
            pdf_options: None,
            print_preview: None,
            command: String::new(),
            #[cfg(test)]
            opened: None,
            #[cfg(test)]
            pdf_dir: None,
        }
    }
}
