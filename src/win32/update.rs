//! Asks GitHub once a day whether a newer Wallflex is out, on a thread
//! that only lives as long as that takes. Nothing runs in between: the
//! sensor tick asks whether it's due.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::http;
use crate::log;
use crate::update::{self, Version};

/// Stack size for the thread.
const THREAD_STACK: usize = 512 * 1024;
/// How long after starting to ask first: at sign-in the network may not
/// be up yet, and the PC is busy.
const FIRST: Duration = Duration::from_secs(60);
/// How long an answer is good for.
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// How soon to try again after it failed.
const RETRY: Duration = Duration::from_secs(60 * 60);
/// The answer to a good request.
const HTTP_OK: u32 = 200;

/// The newer version, if there is one, or what went wrong.
type Found = Result<Option<Version>, String>;
/// Where a thread leaves what it found.
type Answer = Arc<Mutex<Option<Found>>>;

/// Knows whether there's a newer version.
#[derive(Default)]
pub struct Checker {
    /// The thread's answer, while one is at it.
    answer: Option<Answer>,
    /// When to ask next; `None` until the first [`Checker::tick`].
    due: Option<Instant>,
    /// The newer version, if there is one.
    newest: Option<Version>,
}

impl Checker {
    /// Takes in an answer that's here, and asks again if it's time to.
    /// With checking turned off (`on` is false) it forgets everything and
    /// asks nothing.
    pub fn tick(&mut self, on: bool) {
        if !on {
            *self = Self::default();
            return;
        }
        let now = Instant::now();
        if let Some(found) = self.take() {
            let wait = match found {
                Ok(newest) => {
                    if let Some(version) = newest
                        && newest != self.newest
                    {
                        log!("Wallflex {version} is out");
                    }
                    self.newest = newest;
                    EVERY
                }
                Err(error) => {
                    log!("can't check for a newer version: {error}");
                    RETRY
                }
            };
            self.due = now.checked_add(wait);
        }
        match self.due {
            None => self.due = now.checked_add(FIRST),
            Some(due) if now >= due && self.answer.is_none() => {
                self.due = now.checked_add(RETRY);
                self.ask();
            }
            Some(_) => {}
        }
    }

    /// The newer version, if there is one.
    pub fn newest(&self) -> Option<Version> {
        self.newest
    }

    /// Starts a thread that asks.
    fn ask(&mut self) {
        let answer = Answer::default();
        let theirs = Arc::clone(&answer);
        let started = thread::Builder::new()
            .name("update".into())
            .stack_size(THREAD_STACK)
            .spawn(move || {
                let found = fetch();
                if let Ok(mut slot) = theirs.lock() {
                    *slot = Some(found);
                }
            });
        match started {
            Ok(_) => self.answer = Some(answer),
            Err(error) => log!("can't start the update thread: {error}"),
        }
    }

    /// The answer, if it's here.
    fn take(&mut self) -> Option<Found> {
        let found = self.answer.as_ref()?.lock().ok()?.take()?;
        self.answer = None;
        Some(found)
    }
}

/// Asks GitHub for the newer version, if there is one. Blocks. Nothing
/// about the PC or its owner is sent.
///
/// # Errors
///
/// A message when GitHub can't be reached or its answer can't be read.
pub fn fetch() -> Found {
    let answer =
        http::request("GET", update::HOST, update::PATH, update::HEADERS, &[])?;
    match answer.status {
        HTTP_OK => update::newer(&answer.body),
        status => Err(format!("GitHub answered {status}")),
    }
}

#[cfg(test)]
mod tests {
    use super::{Checker, fetch};

    #[test]
    fn nothing_is_asked_at_first_or_when_off() {
        let mut checker = Checker::default();
        checker.tick(true);
        assert!(checker.due.is_some() && checker.answer.is_none());
        checker.tick(false);
        assert!(checker.due.is_none() && checker.newest().is_none());
    }

    /// Needs the internet: `cargo test asks_github -- --ignored`.
    #[test]
    #[ignore = "asks GitHub"]
    fn asks_github() {
        fetch().unwrap();
    }
}
