//! Drives the co-engineer's tool surface from a JSON-lines file, the way the model does.
//!   cargo run -p novo-ai --example drive -- calls.jsonl out.pdf
//! Each line: {"tool": "...", "input": {...}}. Prints each answer, then the draft's pages as a PDF.
use novo_ai::consent::DataScope;
use novo_ai::engineer::snapshot::snapshot_of;
use novo_ai::engineer::{EngineerHost, Resources};
use novo_ai::tools::ToolHost;
use novo_core::{Document, Project};
use serde_json::Value;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let text = std::fs::read_to_string(&a[0]).unwrap();
    let doc = Document::new(Project::new("Drive"));
    let mut host = EngineerHost::new(
        doc.project().clone(),
        Vec::new(),
        DataScope::Project,
        Resources::new(Vec::new()),
        Box::new(|p| snapshot_of(p, &[], DataScope::Project)),
    );
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(line).unwrap();
        let r = host.call(v["tool"].as_str().unwrap(), &v["input"]);
        let t: String = r.text.chars().take(1500).collect();
        println!(
            "> {} {}\n{}{}\n",
            v["tool"],
            v["input"],
            if r.is_error { "ERROR: " } else { "" },
            t
        );
    }
    if let Some(page) = host.draft().pages().next() {
        let lib = novo_ai::engineer::host::library();
        if let Some((png, _)) = novo_ai::engineer::render::page_png(host.draft(), lib, page) {
            std::fs::write(a[1].replace(".pdf", ".png"), png).unwrap();
        }
    }
    let pdf = novo_pdf::export_pdf(host.draft(), &novo_pdf::PdfOptions::default()).unwrap();
    std::fs::write(&a[1], pdf).unwrap();
}
