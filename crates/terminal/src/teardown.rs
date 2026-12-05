use parking_lot::Mutex;
use std::io;
use std::panic;
use std::sync::{Once, OnceLock};

fn get_action() -> &'static Mutex<Option<Box<dyn FnOnce() -> Result<(), io::Error> + Send>>> {
    static ACTION: OnceLock<Mutex<Option<Box<dyn FnOnce() -> Result<(), io::Error> + Send>>>> =
        OnceLock::new();
    ACTION.get_or_init(|| Mutex::new(None))
}

pub fn set_action(f: impl FnOnce() -> Result<(), io::Error> + Send + 'static) {
    static HOOK: Once = Once::new();

    HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let _ = run();
            previous(info);
        }));
    });

    get_action().lock().replace(Box::new(f));
}

pub fn take_action() -> Option<Box<dyn FnOnce() -> Result<(), io::Error> + Send>> {
    get_action().lock().take()
}

/// Runs the teardown action.
///
/// Idempotent: A later run becomes a no-op.
pub fn run() -> Result<(), io::Error> {
    match take_action() {
        Some(undo) => undo(),
        None => Ok(()),
    }
}
