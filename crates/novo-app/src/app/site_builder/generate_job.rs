//! Draws the machines' projects for Generate on a worker thread. A big factory takes close to a
//! minute, so the window says which machine it is on and offers Cancel. Nothing is written to the
//! open project until every drawing is ready, so a cancel or a failure leaves it as it was.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;

use super::logic::{self, Built, MachineWork};

enum Msg {
    /// The machine about to be drawn: how many are done, and its name.
    Drawing(usize, String),
    Done(Result<Built, String>),
}

pub(super) struct GenerateJob {
    rx: Receiver<Msg>,
    cancel: Arc<AtomicBool>,
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub started: Instant,
}

impl GenerateJob {
    pub fn start(work: Vec<MachineWork>) -> Result<Self, String> {
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let total = work.len();
        std::thread::Builder::new()
            .name("factory-generate".into())
            // As the example build: drawing a large project goes deep.
            .stack_size(64 << 20)
            .spawn(move || {
                let built = logic::draw(&work, |done, name| {
                    let _ = tx.send(Msg::Drawing(done, name.to_owned()));
                    !stop.load(Ordering::Relaxed)
                });
                let _ = tx.send(Msg::Done(built));
            })
            .map_err(|e| format!("Could not start drawing: {e}"))?;
        Ok(Self {
            rx,
            cancel,
            done: 0,
            total,
            current: String::new(),
            started: Instant::now(),
        })
    }

    /// Takes what the worker has said; the result once it is finished.
    pub fn poll(&mut self) -> Option<Result<Built, String>> {
        loop {
            match self.rx.try_recv() {
                Ok(Msg::Drawing(done, name)) => {
                    self.done = done;
                    self.current = name;
                }
                Ok(Msg::Done(built)) => return Some(built),
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => {
                    return Some(Err("The drawing stopped without an answer".into()));
                }
            }
        }
    }
}

impl Drop for GenerateJob {
    /// Cancel, or the window closing: the worker stops before its next machine.
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
