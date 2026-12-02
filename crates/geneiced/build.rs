//! Embeds the Windows resources of the executable: the application icon, in
//! several sizes, so that Windows shows it for the file, its shortcuts and
//! its taskbar button, and the version information shown in the file's
//! properties, the Task Manager and the installed applications. Other
//! targets need nothing.

// Build scripts talk to Cargo on their standard output.
#![allow(clippy::print_stdout)]

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use embed_resource::CompilationResult;

/// The licence at the root of the workspace, whose copyright line goes into
/// the version information.
const LICENSE: &str = "../../LICENSE";
const ICON: &str = "assets/geneiced.ico";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed={LICENSE}");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let license = fs::read_to_string(manifest_dir.join(LICENSE))?;
    let copyright = copyright_line(&license).ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "no copyright line in LICENSE")
    })?;
    let version = Version {
        text: env::var("CARGO_PKG_VERSION")?,
        major: env::var("CARGO_PKG_VERSION_MAJOR")?.parse()?,
        minor: env::var("CARGO_PKG_VERSION_MINOR")?.parse()?,
        patch: env::var("CARGO_PKG_VERSION_PATCH")?.parse()?,
    };
    let script = resource_script(&manifest_dir.join(ICON), &version, copyright);
    let script_path = PathBuf::from(env::var("OUT_DIR")?).join("geneiced.rc");
    fs::write(&script_path, script)?;

    match embed_resource::compile(&script_path, embed_resource::NONE) {
        // A toolchain without a resource compiler still builds the
        // application, without its icon and version information.
        CompilationResult::NotAttempted(reason) => {
            println!(
                "cargo:warning=the Windows resources are not embedded in the executable: {reason}"
            );
            Ok(())
        }
        result => Ok(result.manifest_optional()?),
    }
}

struct Version {
    /// The whole version, such as `0.1.0` or `1.2.0-beta.1`.
    text: String,
    major: u16,
    minor: u16,
    patch: u16,
}

/// The `Copyright (c) <year> <holder>` line of the licence.
fn copyright_line(license: &str) -> Option<&str> {
    license
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("Copyright"))
}

/// The resource script: the icon of lowest identifier is the one Windows
/// shows for the executable, and the version information is in US English
/// with Unicode strings (`040904b0`).
fn resource_script(icon: &Path, version: &Version, copyright: &str) -> String {
    let Version {
        text,
        major,
        minor,
        patch,
    } = version;
    // Forward slashes need no escaping in resource scripts.
    let icon = icon.display().to_string().replace('\\', "/");
    let mut script = String::new();
    let _ = writeln!(script, "1 ICON {}", quoted(&icon));
    let _ = writeln!(script, "1 VERSIONINFO");
    let _ = writeln!(script, "FILEVERSION {major},{minor},{patch},0");
    let _ = writeln!(script, "PRODUCTVERSION {major},{minor},{patch},0");
    // VOS_NT_WINDOWS32, VFT_APP.
    script.push_str("FILEOS 0x40004\nFILETYPE 0x1\nBEGIN\n");
    script.push_str("  BLOCK \"StringFileInfo\"\n  BEGIN\n    BLOCK \"040904b0\"\n    BEGIN\n");
    for (name, value) in [
        ("FileDescription", "Geneiced"),
        ("FileVersion", text.as_str()),
        ("InternalName", "geneiced"),
        ("LegalCopyright", copyright),
        ("OriginalFilename", "geneiced.exe"),
        ("ProductName", "Geneiced"),
        ("ProductVersion", text.as_str()),
    ] {
        let _ = writeln!(script, "      VALUE {}, {}", quoted(name), quoted(value));
    }
    script.push_str("    END\n  END\n");
    script.push_str(
        "  BLOCK \"VarFileInfo\"\n  BEGIN\n    VALUE \"Translation\", 0x409, 1200\n  END\n",
    );
    script.push_str("END\n");
    script
}

/// A string of a resource script: quotes are doubled.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}
