use crate::{
    Document, Folder,
    disk::{State, encode, state},
};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::mpsc::{Receiver, Sender, channel},
    thread::JoinHandle,
};

struct Job {
    file: &'static str,
    bytes: Vec<u8>,
    state: fn(&Path) -> State,
}

/// Writes on its own thread, so a slow disk never holds a frame. Dropping it waits for the last write.
pub struct Writer {
    jobs: Option<Sender<Job>>,
    errors: Receiver<String>,
    thread: Option<JoinHandle<()>>,
}

impl Writer {
    pub fn new(folder: Folder) -> Self {
        let (jobs, inbox) = channel::<Job>();
        let (report, errors) = channel();
        let thread = std::thread::spawn(move || {
            while let Ok(first) = inbox.recv() {
                // Only the newest version of each file matters.
                let mut latest = BTreeMap::from([(first.file, first)]);
                latest.extend(inbox.try_iter().map(|j| (j.file, j)));
                for job in latest.into_values() {
                    if let Err(e) = folder.write(job.file, &job.bytes, job.state) {
                        let _ = report.send(e.to_string());
                    }
                }
            }
        });
        Self {
            jobs: Some(jobs),
            errors,
            thread: Some(thread),
        }
    }

    pub fn save<T: Document>(&self, value: &T) {
        if let (Ok(bytes), Some(jobs)) = (encode(value), &self.jobs) {
            let _ = jobs.send(Job {
                file: T::FILE,
                bytes,
                state: state::<T>,
            });
        }
    }

    /// The latest failed write, if any happened since the last call.
    pub fn error(&self) -> Option<String> {
        self.errors.try_iter().last()
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
