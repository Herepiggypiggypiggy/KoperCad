//! A certificate of completion as a one-page PDF, for a finished course or level. It is a record
//! of practice in the built-in lessons, and says so.

use std::path::PathBuf;

use novo_reports::{Align, Line, PageLayout, TextBox};

use crate::app::learn::today;
use crate::app::{Level, NovoApp};

/// A4 landscape, mm.
const WIDTH: f64 = 297.0;
const HEIGHT: f64 = 210.0;
/// Lesson titles listed: two columns of this many.
const ROWS: usize = 15;

/// What a certificate is for: a course (`LEA-101`) or a level.
pub(super) struct Certificate {
    pub title: String,
    /// The titles of its lessons, all completed.
    pub lessons: Vec<String>,
}

/// The words around the facts, in the lesson language.
struct Words {
    heading: String,
    certifies: String,
    completed: String,
    more: String,
    issued: String,
    note: String,
}

fn page(certificate: &Certificate, name: &str, words: &Words) -> PageLayout {
    let mut texts = Vec::new();
    let mut lines = Vec::new();
    let mut text = |x: f64, y: f64, width: f64, mm: f64, align, bold, s: &str| {
        texts.push(TextBox {
            x,
            y,
            width,
            height: mm * 1.6,
            text: s.to_owned(),
            text_mm: mm,
            align,
            bold,
        });
    };
    let mut centred = |y: f64, mm: f64, bold: bool, s: &str| {
        text(20.0, y, WIDTH - 40.0, mm, Align::Center, bold, s);
    };
    centred(20.0, 5.0, true, "KoperCAD");
    centred(32.0, 11.0, true, &words.heading);
    centred(56.0, 4.5, false, &words.certifies);
    centred(66.0, 9.0, true, name);
    centred(84.0, 4.5, false, &words.completed);
    centred(93.0, 7.0, true, &certificate.title);
    centred(180.0, 4.0, false, &words.issued);
    centred(189.0, 2.8, false, &words.note);

    let room = ROWS * 2;
    let total = certificate.lessons.len();
    // The last place says how many did not fit.
    let shown = if total > room { room - 1 } else { total };
    let mut list: Vec<&str> = certificate.lessons[..shown]
        .iter()
        .map(String::as_str)
        .collect();
    if total > shown {
        list.push(&words.more);
    }
    let rows = list.len().div_ceil(2);
    for (i, title) in list.iter().enumerate() {
        let (column, row) = (i / rows, i % rows);
        text(
            30.0 + column as f64 * 122.0,
            108.0 + row as f64 * 4.6,
            115.0,
            3.0,
            Align::Left,
            false,
            title,
        );
    }

    let mut frame = |inset: f64, heavy: bool| {
        let (l, t, r, b) = (inset, inset, WIDTH - inset, HEIGHT - inset);
        for (from, to) in [
            ((l, t), (r, t)),
            ((r, t), (r, b)),
            ((r, b), (l, b)),
            ((l, b), (l, t)),
        ] {
            lines.push(Line { from, to, heavy });
        }
    };
    frame(10.0, true);
    frame(12.0, false);
    // Where to write the name by hand when none was typed.
    if name.is_empty() {
        lines.push(Line {
            from: (88.0, 79.0),
            to: (209.0, 79.0),
            heavy: false,
        });
    }
    PageLayout {
        width: WIDTH,
        height: HEIGHT,
        texts,
        lines,
        rows: Vec::new(),
    }
}

impl NovoApp {
    /// Writes the certificate into the `Certificates` folder beside the projects and says where.
    /// Returns the file.
    pub(super) fn write_certificate(&mut self, certificate: &Certificate) -> Option<PathBuf> {
        let learn = &self.learn;
        let name = learn.progress().certificate_name.trim().to_owned();
        let count = certificate.lessons.len().to_string();
        let words = Words {
            heading: learn.say("certificate_heading"),
            certifies: learn.say("certificate_certifies"),
            completed: match certificate.lessons.len() {
                1 => learn.say("certificate_completed_one"),
                _ => learn.say_with("certificate_completed", &[("n", &count)]),
            },
            more: learn.say_with(
                "certificate_more",
                &[(
                    "n",
                    &certificate
                        .lessons
                        .len()
                        .saturating_sub(ROWS * 2 - 1)
                        .to_string(),
                )],
            ),
            issued: learn.say_with("certificate_issued", &[("date", &today())]),
            note: learn.say("certificate_note"),
        };
        let pdf = novo_pdf::export_layouts_pdf(
            &[page(certificate, &name, &words)],
            &format!("{} - {}", words.heading, certificate.title),
            &[],
        );
        let dir = self
            .learn
            .certificate_dir
            .clone()
            .or_else(|| crate::app::projects_dir().map(|d| d.join("Certificates")));
        let written = dir
            .ok_or_else(|| "could not find the Documents folder".to_owned())
            .and_then(|dir| {
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let stem = crate::app::workshop::clean(&certificate.title);
                // Never over an earlier one.
                let path = (1..)
                    .map(|n| match n {
                        1 => dir.join(format!("Certificate - {stem}.pdf")),
                        n => dir.join(format!("Certificate - {stem} {n}.pdf")),
                    })
                    .find(|p| !p.exists())
                    .expect("an unused name");
                std::fs::write(&path, pdf).map_err(|e| e.to_string())?;
                Ok(path)
            });
        match written {
            Ok(path) => {
                let line = self.learn.say_with(
                    "certificate_saved",
                    &[("path", &path.display().to_string())],
                );
                self.learn.certificate_line = Some(line.clone());
                self.message(Level::Info, line);
                Some(path)
            }
            Err(why) => {
                let line = self.learn.say_with("certificate_failed", &[("why", &why)]);
                self.learn.certificate_line = Some(line.clone());
                self.message(Level::Error, line);
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> Words {
        Words {
            heading: "Certificate of completion".into(),
            certifies: "c".into(),
            completed: "d".into(),
            more: "and 3 more".into(),
            issued: "i".into(),
            note: "n".into(),
        }
    }

    #[test]
    fn a_long_course_keeps_to_the_page_and_says_what_is_left_out() {
        let certificate = Certificate {
            title: "LEA-101".into(),
            lessons: (1..=32).map(|n| format!("Lesson {n}")).collect(),
        };
        let page = page(&certificate, "Ada", &words());
        let has = |s: &str| page.texts.iter().any(|t| t.text == s);
        assert!(has("Ada") && has("LEA-101") && has("Lesson 29") && has("and 3 more"));
        assert!(!has("Lesson 30"));
        assert!(page.bottom() <= HEIGHT);
        assert!(page.texts.iter().all(|t| t.x + t.width <= WIDTH));
    }
}
