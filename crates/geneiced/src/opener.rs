//! Opens files and web pages with the applications the system associates
//! with them.

use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::Command;

/// Asks the system to open `path` with its default application, without
/// waiting for it.
pub fn open(path: &Path) -> io::Result<()> {
    spawn(path.as_os_str())
}

/// Opens the web page at `url` in the default browser, without waiting for
/// it. Only `https` addresses are opened.
pub fn open_url(url: &str) -> io::Result<()> {
    if !is_web_page(url) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "only https addresses are opened",
        ));
    }
    spawn(OsStr::new(url))
}

fn is_web_page(url: &str) -> bool {
    url.strip_prefix("https://")
        .is_some_and(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))
}

fn spawn(target: &OsStr) -> io::Result<()> {
    let mut command = if cfg!(windows) {
        Command::new("explorer")
    } else if cfg!(target_os = "macos") {
        Command::new("open")
    } else {
        Command::new("xdg-open")
    };
    let mut child = command.arg(target).spawn()?;
    // Wait on a thread of its own, so that the finished process is reaped.
    std::thread::Builder::new()
        .name("geneiced-opener".into())
        .spawn(move || {
            let _ = child.wait();
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_pages_are_opened() {
        assert!(is_web_page("https://github.com/LangArthur/geneiced"));
        for refused in [
            "http://example.org",
            "https://",
            "file:///C:/Windows/notepad.exe",
            "C:\\Windows\\notepad.exe",
            "https://example.org/a page",
            "",
        ] {
            assert!(!is_web_page(refused), "{refused:?}");
            assert_eq!(
                open_url(refused).map_err(|error| error.kind()),
                Err(io::ErrorKind::InvalidInput)
            );
        }
    }
}
