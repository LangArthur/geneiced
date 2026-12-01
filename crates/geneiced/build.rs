//! Embeds the application icon in the Windows executable, in several sizes,
//! so that Windows shows it for the file, its shortcuts and its taskbar
//! button. Other targets need nothing.

// Build scripts talk to Cargo on their standard output.
#![allow(clippy::print_stdout)]

use embed_resource::CompilationResult;

fn main() -> Result<(), CompilationResult> {
    println!("cargo:rerun-if-changed=assets/geneiced.rc");
    println!("cargo:rerun-if-changed=assets/geneiced.ico");
    match embed_resource::compile("assets/geneiced.rc", embed_resource::NONE) {
        // A toolchain without a resource compiler still builds the
        // application, without its icon.
        CompilationResult::NotAttempted(reason) => {
            println!(
                "cargo:warning=the application icon is not embedded in the executable: {reason}"
            );
            Ok(())
        }
        result => result.manifest_optional(),
    }
}
