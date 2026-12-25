//! Lesson steps that need a file. The command or button reports itself before the
//! file is handled, so for those the report is held back until the file really was
//! written or read: a cancelled dialog or a failed write leaves the step open.

use novo_learn::Event;

/// What shows that a command or button did its file work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum FileWork {
    /// A file was written and named to the person (`message_file`).
    Written,
    /// The project was saved.
    Saved,
    /// The chosen file was read.
    Read,
}

/// The commands (`Event::Command`) that need a file.
/// `export.handover` is not here: it first checks the design and asks, and the lessons that wait
/// for it are about opening that check.
const COMMANDS: &[(&str, FileWork)] = &[
    ("export.aml", FileWork::Written),
    ("export.bench_packet", FileWork::Written),
    ("export.bom", FileWork::Written),
    ("export.change_report", FileWork::Written),
    ("export.drill_plan", FileWork::Written),
    ("export.dxf_all", FileWork::Written),
    ("export.dxf_page", FileWork::Written),
    ("export.glb", FileWork::Written),
    ("export.pdf", FileWork::Written),
    ("export.plate", FileWork::Written),
    ("export.plate_dxf", FileWork::Written),
    ("export.png_page", FileWork::Written),
    ("export.svg_all", FileWork::Written),
    ("export.png_all", FileWork::Written),
    ("export.safety_sheets", FileWork::Written),
    ("export.scale_check", FileWork::Written),
    ("export.sheets", FileWork::Written),
    ("export.spec", FileWork::Written),
    ("export.step", FileWork::Written),
    ("export.svg_page", FileWork::Written),
    ("export.variant_pdf", FileWork::Written),
    ("export.workpack", FileWork::Written),
    ("export.workshop", FileWork::Written),
    ("file.eplan_export_script", FileWork::Written),
    ("macro.export_pack", FileWork::Written),
    ("macro.save", FileWork::Written),
    ("file.save", FileWork::Saved),
    ("file.save_as", FileWork::Saved),
    ("file.import_aml", FileWork::Read),
    ("file.import_dxf_background", FileWork::Read),
    ("file.import_eplan", FileWork::Read),
    ("file.import_pages", FileWork::Read),
    ("draw.picture", FileWork::Read),
    ("revision.compare_file", FileWork::Read),
    ("file.open_read_only", FileWork::Read),
    ("import.spreadsheet", FileWork::Read),
    ("parts.import_table", FileWork::Read),
    ("macro.import", FileWork::Read),
];

/// The buttons (`Event::Clicked`) that need a file.
const BUTTONS: &[(&str, FileWork)] = &[
    ("build_order.print_step", FileWork::Written),
    ("commissioning.field_export", FileWork::Written),
    ("commissioning.report", FileWork::Written),
    ("commissioning.test_pdf", FileWork::Written),
    ("handover.anyway", FileWork::Written),
    ("kitting.export", FileWork::Written),
    ("macros.export", FileWork::Written),
    ("safety.export_validation", FileWork::Written),
    ("standards.save_pdf", FileWork::Written),
    ("wire_it.print", FileWork::Written),
    ("commissioning.field_import", FileWork::Read),
];

fn work_of(event: &Event) -> Option<FileWork> {
    let (table, id) = match event {
        Event::Command(id) => (COMMANDS, id),
        Event::Clicked(id) => (BUTTONS, id),
        _ => return None,
    };
    table.iter().find(|(i, _)| i == id).map(|(_, w)| *w)
}

/// A piece of file work: its kind and, for a read, which command or button did it.
type Done = (FileWork, &'static str);

/// Events held back until their file work is done. A button may write before it
/// reports its click, so what was done in this frame is remembered too.
#[derive(Debug, Default)]
pub(in crate::app) struct FileGate {
    waiting: Vec<Event>,
    done: Vec<Done>,
    /// The lesson replay cannot answer a file dialog, so there a dialog counts as
    /// answered. Writes that need no dialog still have to happen.
    #[cfg(test)]
    pub dialogs_answered: bool,
}

impl FileGate {
    fn satisfied(event: &Event, (work, which): Done) -> bool {
        let id = match event {
            Event::Command(id) | Event::Clicked(id) => id,
            _ => return false,
        };
        // A write or a save counts for whatever asked for one; a read only for its own.
        work_of(event) == Some(work) && (work != FileWork::Read || id == which)
    }

    /// The event to pass on now, or `None` while it waits for its file.
    pub fn report(&mut self, event: Event) -> Option<Event> {
        if work_of(&event).is_none() || self.done.iter().any(|&d| Self::satisfied(&event, d)) {
            return Some(event);
        }
        if !self.waiting.contains(&event) {
            self.waiting.push(event);
        }
        None
    }

    /// File work was done: the events that waited for it.
    pub fn did(&mut self, work: FileWork, which: &'static str) -> Vec<Event> {
        let done = (work, which);
        self.done.push(done);
        let (ready, waiting) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|e| Self::satisfied(e, done));
        self.waiting = waiting;
        ready
    }

    /// The command could not do its job.
    pub fn failed(&mut self, id: &str) {
        self.waiting
            .retain(|e| !matches!(e, Event::Command(i) if i == id));
    }

    /// The end of a frame. A cancelled dialog ends every wait. Returns the events that
    /// still go on (only in the lesson replay).
    pub fn end_frame(&mut self, cancelled: bool) -> Vec<Event> {
        self.done.clear();
        if !cancelled {
            return Vec::new();
        }
        let waiting = std::mem::take(&mut self.waiting);
        #[cfg(test)]
        if self.dialogs_answered {
            return waiting;
        }
        drop(waiting);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(id: &str) -> Event {
        Event::Command(id.into())
    }

    #[test]
    fn an_export_waits_until_its_file_is_written() {
        let mut gate = FileGate::default();
        assert_eq!(gate.report(command("export.bom")), None);
        assert_eq!(gate.did(FileWork::Written, ""), vec![command("export.bom")]);
    }

    #[test]
    fn a_cancelled_dialog_ends_the_wait() {
        let mut gate = FileGate::default();
        gate.report(command("export.bom"));
        gate.end_frame(true);
        assert!(gate.did(FileWork::Written, "").is_empty());
    }

    #[test]
    fn a_save_is_not_an_export_and_a_read_counts_for_its_own_command_only() {
        let mut gate = FileGate::default();
        gate.report(command("export.bom"));
        gate.report(command("file.import_aml"));
        assert!(gate.did(FileWork::Saved, "").is_empty());
        assert!(gate.did(FileWork::Read, "parts.import_table").is_empty());
        assert_eq!(
            gate.did(FileWork::Read, "file.import_aml"),
            vec![command("file.import_aml")]
        );
    }

    #[test]
    fn a_button_that_wrote_before_it_reported_counts() {
        let mut gate = FileGate::default();
        gate.did(FileWork::Written, "");
        let click = Event::Clicked("standards.save_pdf".into());
        assert_eq!(gate.report(click.clone()), Some(click));
    }

    #[test]
    fn a_command_without_a_file_passes_at_once() {
        let mut gate = FileGate::default();
        assert_eq!(
            gate.report(command("tool.place")),
            Some(command("tool.place"))
        );
    }
}
