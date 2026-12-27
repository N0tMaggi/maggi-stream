//! Loads one file after the other.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::sync::PoisonError;
use std::time::{Duration, Instant};

use maggi_jellyfin::{Client, Error as ServerError};

use crate::index::Entry;
use crate::{Job, Problem, Shared, State};

/// Stays free on the disk, whatever the limit says.
const RESERVE: u64 = 5 << 30;
const FIRST_RETRY: Duration = Duration::from_secs(5);
const LAST_RETRY: Duration = Duration::from_secs(300);

enum Step {
    Plan(Client, Job),
    Load(Client, Entry),
}

enum Error {
    Server(ServerError),
    Disk,
    Space,
    /// Nobody wants the file any more.
    Unwanted,
}

impl From<ServerError> for Error {
    fn from(error: ServerError) -> Self {
        Self::Server(error)
    }
}

impl From<io::Error> for Error {
    fn from(_: io::Error) -> Self {
        Self::Disk
    }
}

impl Shared {
    pub fn run(&self) {
        while let Some(step) = self.next_step() {
            let (result, item) = match step {
                Step::Plan(client, job) => (self.plan(&client, &job).map_err(Error::from), None),
                Step::Load(client, entry) => {
                    (self.load(&client, entry.clone()), Some(entry.item_id))
                }
            };
            let mut state = self.lock();
            match result {
                Ok(()) => {
                    state.failures = 0;
                    state.problem = state.problem.filter(|p| *p != Problem::Connection);
                }
                Err(Error::Unwanted) => {}
                Err(Error::Space) => state.problem = Some(Problem::Space),
                Err(Error::Disk) => state.problem = Some(Problem::Disk),
                Err(Error::Server(ServerError::NotFound | ServerError::Forbidden)) => {
                    // The other ones may still work.
                    match item {
                        Some(item) => {
                            state.wanted.retain(|wanted| *wanted != item);
                            state.entries.retain(|e| e.done || e.item_id != item);
                            self.save(&mut state);
                        }
                        None => drop(state.jobs.pop_front()),
                    }
                }
                Err(Error::Server(_)) => {
                    let wait = FIRST_RETRY * 2_u32.pow(state.failures.min(8));
                    state.failures += 1;
                    state.problem = Some(Problem::Connection);
                    state.retry_at = Some(Instant::now() + wait.min(LAST_RETRY));
                }
            }
        }
    }

    /// Waits for something to do. `None` when the app ends.
    fn next_step(&self) -> Option<Step> {
        let mut state = self.lock();
        loop {
            if state.closing {
                return None;
            }
            let wait = state
                .retry_at
                .map(|at| at.saturating_duration_since(Instant::now()));
            if wait.is_none_or(|wait| wait.is_zero())
                && let Some(step) = state.step()
            {
                state.retry_at = None;
                return Some(step);
            }
            state = match wait.filter(|wait| !wait.is_zero()) {
                Some(wait) => {
                    let waited = self.wake.wait_timeout(state, wait);
                    waited.unwrap_or_else(PoisonError::into_inner).0
                }
                None => {
                    let woken = self.wake.wait(state);
                    woken.unwrap_or_else(PoisonError::into_inner)
                }
            };
        }
    }

    fn load(&self, client: &Client, mut entry: Entry) -> Result<(), Error> {
        let details = client.item(&entry.item_id)?;
        let version = details.versions.first().ok_or(ServerError::NotFound)?;
        if entry.version_id != version.id || entry.listed != version.size_bytes {
            // New, or another file since the last attempt: what is here does not fit.
            let _ = fs::remove_file(self.folder.join(entry.file()));
            entry.stored = 0;
            entry.version_id.clone_from(&version.id);
            entry.listed = version.size_bytes;
            entry.size = version.size_bytes.unwrap_or(0);
            self.update(&entry)?;
        }
        self.make_room(&entry)?;

        fs::create_dir_all(&self.folder)?;
        // Not for appending: Windows would refuse to shorten the file then.
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.folder.join(entry.file()))?;
        entry.stored = file.seek(SeekFrom::End(0))?;
        if entry.stored == 0 || entry.stored != entry.size {
            let mut download = client.download(&entry.item_id, &entry.version_id, entry.stored)?;
            let size = download.total.unwrap_or(entry.size);
            if size == 0 {
                return Err(ServerError::NotFound.into());
            }
            if entry.stored > 0 && size != entry.size {
                // Another file by now, so what is here does not fit.
                file.set_len(0)?;
                file.rewind()?;
                entry.stored = 0;
                download = client.download(&entry.item_id, &entry.version_id, 0)?;
            } else if download.from != entry.stored {
                file.set_len(0)?;
                file.rewind()?;
                entry.stored = 0;
            }
            if size != entry.size {
                entry.size = size;
                self.update(&entry)?;
                self.make_room(&entry)?;
            }
            let mut buffer = vec![0; 256 * 1024];
            while entry.stored < entry.size {
                self.wait_for_film(&entry)?;
                // Never more than there is room for, whatever the server sends.
                let left = usize::try_from(entry.size - entry.stored).unwrap_or(usize::MAX);
                let room = left.min(buffer.len());
                let read = download
                    .body
                    .read(&mut buffer[..room])
                    .map_err(|error| ServerError::Unreachable(error.to_string()))?;
                if read == 0 {
                    return Err(ServerError::Unreachable("closed too early".into()).into());
                }
                file.write_all(&buffer[..read])?;
                entry.stored += read as u64;
            }
        }
        // The file must be complete on the disk before the list says so.
        file.sync_all()?;
        drop(file);
        self.finish(entry)
    }

    /// Takes over the progress. Pauses while the film on screen needs the connection.
    fn wait_for_film(&self, entry: &Entry) -> Result<(), Error> {
        let mut state = self.lock();
        loop {
            // Something more urgent has come up.
            let interrupted = state.closing || state.client.is_none() || !state.jobs.is_empty();
            let known = state.entries.iter_mut().find(|e| e.id == entry.id);
            let known = known.filter(|_| !interrupted).ok_or(Error::Unwanted)?;
            if std::mem::replace(&mut known.stored, entry.stored) < entry.stored {
                state.failures = 0;
                state.problem = None;
            }
            if !state.busy {
                return Ok(());
            }
            state = self
                .wake
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn update(&self, entry: &Entry) -> Result<(), Error> {
        let mut state = self.lock();
        let known = state.entries.iter_mut().find(|e| e.id == entry.id);
        let known = known.ok_or(Error::Unwanted)?;
        // It may have been asked for by hand meanwhile.
        let keep = known.keep;
        *known = Entry {
            keep,
            ..entry.clone()
        };
        self.save(&mut state);
        Ok(())
    }

    fn finish(&self, entry: Entry) -> Result<(), Error> {
        let part = self.folder.join(entry.file());
        let done = Entry {
            done: true,
            ..entry
        };
        // Together, so that nobody sees one without the other.
        let mut state = self.lock();
        let known = state.entries.iter_mut().find(|e| e.id == done.id);
        let known = known.ok_or(Error::Unwanted)?;
        fs::rename(part, self.folder.join(done.file()))?;
        let keep = known.keep;
        *known = Entry { keep, ..done };
        self.save(&mut state);
        Ok(())
    }

    /// Older episodes that nobody asked for by hand make room for this one.
    fn make_room(&self, entry: &Entry) -> Result<(), Error> {
        let mut state = self.lock();
        loop {
            let others: u64 = state
                .entries
                .iter()
                .filter(|e| e.id != entry.id)
                .map(|e| e.stored)
                .sum();
            // The size comes from the server and may be anything.
            let fits_limit = others.saturating_add(entry.size) <= state.limit.unwrap_or(0);
            let missing = entry.size.saturating_sub(entry.stored);
            let fits_disk = (self.free_space)(&self.folder)
                .is_none_or(|free| free >= missing.saturating_add(RESERVE));
            if fits_limit && fits_disk {
                return Ok(());
            }
            let State {
                entries,
                wanted,
                current,
                ..
            } = &mut *state;
            let oldest = entries
                .iter()
                .filter(|e| {
                    e.done
                        && !e.keep
                        && !wanted.contains(&e.item_id)
                        && current.as_ref() != Some(&e.item_id)
                })
                .map(|e| e.id)
                .min()
                .ok_or(Error::Space)?;
            entries.retain(|e| e.id != oldest);
            self.save(&mut state);
        }
    }
}

impl State {
    fn step(&self) -> Option<Step> {
        let client = self.client.clone().filter(|_| self.limit.is_some())?;
        if let Some(job) = self.jobs.front() {
            return Some(Step::Plan(client, job.clone()));
        }
        if self.busy || matches!(self.problem, Some(Problem::Space | Problem::Disk)) {
            return None;
        }
        let open = |entry: &&Entry| {
            !entry.done
                && entry.server == client.server()
                // It comes from the server anyway.
                && self.current.as_ref() != Some(&entry.item_id)
        };
        let mut wanted = self.wanted.iter();
        let next = wanted.find_map(|item| {
            let mut entries = self.entries.iter().filter(open);
            entries.find(|entry| entry.item_id == *item)
        });
        let next = next.or_else(|| self.entries.iter().filter(open).find(|entry| entry.keep));
        next.cloned().map(|entry| Step::Load(client, entry))
    }
}
