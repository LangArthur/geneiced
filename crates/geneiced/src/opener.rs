//! Opens a file with the application the system associates with it.

use std::io;
use std::path::Path;
use std::process::Command;

/// Asks the system to open `path` with its default application, without
/// waiting for it.
pub fn open(path: &Path) -> io::Result<()> {
    let mut command = if cfg!(windows) {
        Command::new("explorer")
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    let mut child = command.arg(path).spawn()?;
    // Wait on a thread of its own, so that the finished process is reaped.
    std::thread::Builder::new()
        .name("geneiced-opener".into())
        .spawn(move || {
            let _ = child.wait();
        })?;
    Ok(())
}
