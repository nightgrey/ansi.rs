use std::io;
use std::panic;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;
use utils::slot;

/// A process-wide "one at a time" latch over a caller-owned flag. Exactly one
/// [`Latch`] is live per flag; it releases on drop. The flag is passed in (a
/// `static AtomicBool`) so each subsystem gets its own latch without this type
/// knowing about any of them.
///
/// Deliberately not `Clone`: the guard's existence *is* the claim, so a clone
/// would be a second releaser for a single claim.
#[derive(Debug)]
pub struct Latch(&'static AtomicBool);

impl Latch {
    /// Claims the latch, or `Err` if it's already held.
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
    pub fn new(f: impl FnOnce() -> Result<(), io::Error> + Send + 'static) {
        Self::set(Box::new(f));
    }
    /// Takes the pending action (if any) and runs it, clearing the slot either way.
    /// Idempotent by construction: the first of {explicit run, guard drop, panic}
    /// to fire wins; the rest see an empty slot and no-op.
    pub fn try_run() -> Result<(), io::Error> {
        match Self::lock().take() {
            Some(undo) => undo(),
            None => Ok(()),
        }
    }
}

/// Teardown
///
/// Owns a pending teardown action. Whichever happens first ...
///
/// 1.  [`Self::try_run`]
/// 2. [`Drop::drop`]
/// 3. [`panic::set_hook`](std::panic::set_hook)
///
/// The teardown runs exactly once.
#[derive(Debug)]
#[must_use = "dropping the guard runs teardown immediately"]
pub struct Teardown(());

impl Teardown {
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

    /// Runs the teardown action now (idempotent).
    ///
    /// A later drop becomes a no-op.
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

#[derive(Debug, Error)]
pub enum TeardownError {
    #[error("teardown action failed")]
    ActionFailed,
    #[error("I/O error")]
    Io(#[from] io::Error),
}
