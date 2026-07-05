use std::fs::File;
use std::io;
use rustix::termios::isatty;

pub fn tty() -> io::Result<File> {
    let stdout = rustix::stdio::stdout();
    let file = if isatty(stdout) {
        File::from(stdout.try_clone_to_owned()?)
    } else {
        File::options().read(true).write(true).open("/dev/tty")?
    };
    Ok(file)
}