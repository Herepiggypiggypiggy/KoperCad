//! Messages and toasts: `message`, `raise`, the log.

use super::*;

impl NovoApp {
    pub(super) fn message(&mut self, level: Level, text: impl Into<String>) {
        // A command that ends in an error did not do its job: its lesson step must not tick.
        let text = text.into();
        if level == Level::Error {
            self.learn_refused_running();
            // an add-on wizard that is being run stays open with this as the reason
            self.wb.addons.refusal = Some(text.clone());
        }
        self.raise(level, text, None);
    }

    /// Takes the "it is locked" refusals off once the page is unlocked, so they do not read as
    /// if the unlock failed (PC2-149).
    pub(super) fn dismiss_lock_refusals(&mut self) {
        for m in &mut self.messages {
            if m.text.contains("unlock it to edit") {
                m.dismissed = true;
            }
        }
    }

    /// Takes the "Not placed: ..." notices of an earlier Place all off the
    /// screen: a new result says what is placed now, and the old line would
    /// stand next to it saying the opposite. They stay in the log.
    pub(super) fn dismiss_not_placed(&mut self) {
        for m in &mut self.messages {
            if m.text.starts_with("Not placed") {
                m.dismissed = true;
            }
        }
    }

    /// Takes every toast off the screen (they stay in the log). A dialog that
    /// opens calls this so an old error does not sit over it.
    pub(super) fn dismiss_toasts(&mut self) {
        for m in &mut self.messages {
            m.dismissed = true;
        }
    }

    /// Reports a file that was written: the toast names it and offers to
    /// open its folder.
    pub(super) fn message_file(&mut self, text: impl Into<String>, file: &Path) {
        let text = text.into();
        self.record_output(file, &text);
        self.raise(Level::Info, text, Some(file.to_owned()));
    }

    /// Like [`NovoApp::message_file`], for a result the person has to find again: the toast
    /// stays until it is clicked away (PC2-97).
    pub(super) fn message_package(&mut self, text: impl Into<String>, folder: &Path) {
        self.message_file(text, folder);
        if let Some(m) = self.messages.last_mut() {
            m.stays = true;
        }
    }

    /// Puts a message in the log only (no toast): a failed job shows as a flag.
    /// Returns the plain words it logged. Never touches another message.
    pub(super) fn log_only(&mut self, level: Level, text: String) -> String {
        match level {
            Level::Info => log::info!("{text}"),
            Level::Warning => log::warn!("{text}"),
            Level::Error => log::error!("{text}"),
        }
        let text = error_words::plain(&text);
        self.messages.push(Message {
            level,
            text: text.clone(),
            at: Instant::now(),
            dismissed: true,
            count: 1,
            file: None,
            more_files: 0,
            action: None,
            stays: false,
        });
        if self.messages.len() > MESSAGE_HISTORY {
            let excess = self.messages.len() - MESSAGE_HISTORY;
            self.messages.drain(..excess);
        }
        text
    }

    /// An info toast with a button.
    pub(super) fn raise_action(&mut self, text: String, action: MessageAction) {
        self.raise_with(Level::Info, text, None, Some(action));
    }

    pub(super) fn raise(&mut self, level: Level, text: String, file: Option<PathBuf>) {
        // A message that names a file says it was written.
        if file.is_some() && level != Level::Error {
            self.learn_file(crate::app::learn::files::FileWork::Written, "");
        }
        self.raise_with(level, text, file, None);
    }

    pub(super) fn raise_with(
        &mut self,
        level: Level,
        text: String,
        file: Option<PathBuf>,
        action: Option<MessageAction>,
    ) {
        match level {
            Level::Info => log::info!("{text}"),
            Level::Warning => log::warn!("{text}"),
            Level::Error => log::error!("{text}"),
        }
        // The log keeps the raw error; the person gets plain words.
        let text = error_words::plain(&text);
        // The same message again (a failing export tried twice) renews the
        // one on screen instead of stacking a copy.
        let same = self
            .messages
            .iter()
            .rposition(|m| {
                !m.dismissed
                    && m.level == level
                    && m.text == text
                    && m.file == file
                    && m.action == action
            })
            .filter(|&i| {
                let m = &self.messages[i];
                m.expiry().is_none_or(|e| m.at.elapsed() < e)
            });
        if let Some(i) = same {
            // It becomes the newest message: the status line shows the last
            // one, so an older twin must not leave a different one on top.
            let mut m = self.messages.remove(i);
            m.count += 1;
            m.at = Instant::now();
            self.messages.push(m);
            return;
        }
        // Refusals in a row (three rejected files) show the newest one, not
        // a stack of red boxes; the older ones stay in the log.
        if level == Level::Error && file.is_none() && action.is_none() {
            for m in &mut self.messages {
                if m.level == Level::Error
                    && m.file.is_none()
                    && m.action.is_none()
                    && m.at.elapsed() < REFUSAL_BURST
                {
                    m.dismissed = true;
                }
            }
        }
        // Files written together into one folder (a workshop pack) share one toast, so the
        // pile does not cover the table behind it (R2B35-1). Each stays in the log. The message
        // that names the folder itself (the workshop pack's summary) is one of them.
        let mut more_files = 0;
        if level == Level::Info
            && action.is_none()
            && let Some(dir) = file.as_deref().and_then(toast_folder)
        {
            for m in &mut self.messages {
                if !m.dismissed
                    && m.level == Level::Info
                    && m.action.is_none()
                    && m.at.elapsed() < FILE_BURST
                    && m.file.as_deref().and_then(toast_folder) == Some(dir)
                {
                    more_files += 1 + m.more_files;
                    m.dismissed = true;
                }
            }
        }
        self.messages.push(Message {
            level,
            text,
            at: Instant::now(),
            dismissed: false,
            count: 1,
            file,
            more_files,
            action,
            stays: false,
        });
        if self.messages.len() > MESSAGE_HISTORY {
            let excess = self.messages.len() - MESSAGE_HISTORY;
            self.messages.drain(..excess);
        }
    }

    // ------------------------------------------------------------------
    // Project lifecycle
}

/// The folder a written file belongs to for the shared toast: itself when the message names a
/// folder, else the folder it lies in.
fn toast_folder(path: &Path) -> Option<&Path> {
    if path.is_dir() {
        Some(path)
    } else {
        path.parent()
    }
}
