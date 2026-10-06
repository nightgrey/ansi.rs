//! Cleanup primitives for terminal state.
//!
//! Restoring a terminal is best-effort at the best of times, and it has to work
//! from three different exit paths: an explicit call, dropping a guard, and the
//! panic hook. This module supplies the pieces that make "exactly once, from
//! whichever path runs first" work:
//!
//! - [`Latch`] enforces one live instance per subsystem.
//! - [`TeardownAction`] holds the pending undo in a process-wide slot.
//! - [`Teardown`] owns that slot and registers the panic hook that runs it.

use std::io;
use std::panic;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;
use utils::slot;

/// A process-wide "one at a time" latch over a caller-owned flag.
///
/// Exactly one [`Latch`] is live per flag; it releases on drop. The flag is
/// passed in (as a `static AtomicBool`) so each subsystem gets its own latch
/// without this type needing to know about the others.
///
/// Deliberately not `Clone`: the guard's existence *is* the claim, so a clone
/// would be a second releaser for a single claim.
#[derive(Debug)]
pub struct Latch(&'static AtomicBool);

impl Latch {
    /// Claims `flag`, or returns [`io::ErrorKind::AlreadyExists`] if it is
    /// already held.
    pub fn try_new(flag: &'static AtomicBool) -> Result<Self, io::Error> {
        flag.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| Latch(flag))
            .map_err(|_| io::ErrorKind::AlreadyExists.into())
    }
}

impl Drop for Latch {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

slot!(
    /// A pending teardown action.
    ///
    /// Boxed so the registry knows nothing about what it
    /// undoes. `Send` because the panic hook may fire on any thread.
    pub TeardownAction, Box<dyn FnOnce() -> Result<(), io::Error> + Send>
);

impl TeardownAction {
    /// Stores `f` as the pending teardown, replacing any previous action.
    pub fn new(f: impl FnOnce() -> Result<(), io::Error> + Send + 'static) {
        Self::set(Box::new(f));
    }

    /// Takes the pending action (if any) and runs it, clearing the slot either
    /// way.
    ///
    /// Idempotent by construction: the first of {explicit run, guard drop,
    /// panic} to fire wins; the rest see an empty slot and no-op.
    pub fn try_run() -> Result<(), io::Error> {
        match Self::lock().take() {
            Some(undo) => undo(),
            None => Ok(()),
        }
    }
}

/// Owns a pending teardown action and guarantees it runs exactly once.
///
/// The action is registered in a process-wide slot and is run by whichever of
/// these happens first:
///
/// 1. an explicit [`try_run`](Self::try_run),
/// 2. dropping the guard,
/// 3. the panic hook installed on first construction.
///
/// Construction installs that panic hook once per process, chaining to the
/// previously installed hook.
#[derive(Debug)]
#[must_use = "dropping the guard runs teardown immediately"]
pub struct Teardown(());

impl Teardown {
    /// Registers `f` as the action to run on teardown.
    ///
    /// The first `Teardown` created in the process installs a panic hook that
    /// runs any pending action before any previously installed hook.
    pub fn new(f: impl FnOnce() -> Result<(), io::Error> + Send + 'static) -> Self {
        static GLOBAL_TEARDOWN: Once = Once::new();

        GLOBAL_TEARDOWN.call_once(|| {
            let previous = panic::take_hook();
            panic::set_hook(Box::new(move |info| {
                let _ = TeardownAction::try_run();
                previous(info);
            }));
        });

        TeardownAction::new(f);
        Teardown(())
    }

    /// Runs the teardown action now.
    ///
    /// Idempotent: a later drop, or the panic hook, becomes a no-op.
    pub fn try_run(&mut self) -> Result<(), io::Error> {
        TeardownAction::try_run()
    }
}

impl Default for Teardown {
    fn default() -> Self {
        Self::new(|| Ok(()))
    }
}
impl Drop for Teardown {
    fn drop(&mut self) {
        let _ = TeardownAction::try_run();
    }
}

/// Error returned when a teardown action fails.
#[derive(Debug, Error)]
pub enum TeardownError {
    /// The teardown action reported failure.
    #[error("teardown action failed")]
    ActionFailed,
    /// The teardown action failed with an I/O error.
    #[error("I/O error")]
    Io(#[from] io::Error),
}
