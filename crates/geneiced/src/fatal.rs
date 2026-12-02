//! Tells the user, in a message box, that Geneiced could not start or
//! stopped on an unexpected error. Release builds have no console window,
//! so these would otherwise go unseen; the details go to the log.

use std::path::PathBuf;

use geneiced_core::{Language, Settings};
use geneiced_i18n::{Localizer, MessageId, msg};
use geneiced_storage::Library;

use crate::app;

/// What the message boxes need, gathered before the application starts, so
/// that a panic can be told without touching the application's state.
#[derive(Debug, Clone)]
pub struct Fatal {
    language: Language,
    /// The folder of the logs, when the library has one.
    logs: Option<PathBuf>,
}

impl Fatal {
    /// The language of the saved settings, else the operating system's.
    pub fn gather(logs: Option<PathBuf>) -> Self {
        let system = app::system_language();
        let language = app::library_root()
            .and_then(Library::open)
            .and_then(|library| library.load_settings(Settings::new(system)))
            .map_or(system, |settings| settings.language);
        Self { language, logs }
    }

    /// Tells that the application could not start.
    pub fn start_failed(&self, error: &iced::Error) {
        show(&self.start_failed_text(error));
    }

    /// Tells that the application stopped on an unexpected error.
    pub fn panicked(&self) {
        show(&self.text(msg::FATAL_PANIC));
    }

    fn start_failed_text(&self, error: &iced::Error) -> String {
        let id = match error {
            iced::Error::GraphicsCreationFailed(_) => msg::FATAL_GRAPHICS_FAILED,
            iced::Error::ExecutorCreationFailed(_) | iced::Error::WindowCreationFailed(_) => {
                msg::FATAL_START_FAILED
            }
        };
        self.text(id)
    }

    /// The text of `id`, followed by where the log is.
    fn text(&self, id: MessageId) -> String {
        let l = Localizer::new(self.language);
        let mut text = l.text(id);
        if let Some(logs) = &self.logs {
            text.push_str("\n\n");
            text.push_str(&l.format(
                msg::FATAL_LOG,
                &[("path", logs.display().to_string().into())],
            ));
        }
        text
    }
}

/// Shows `text` in an error message box and waits until it is closed.
/// Debug builds have their console instead.
fn show(text: &str) {
    if cfg!(debug_assertions) {
        return;
    }
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Geneiced")
        .set_description(text)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_says_what_happened_and_where_the_log_is() {
        let fatal = Fatal {
            language: Language::English,
            logs: Some(PathBuf::from("C:/Users/Ilda/AppData/Roaming/Geneiced/logs")),
        };
        let graphics =
            iced::Error::GraphicsCreationFailed(iced::advanced::graphics::Error::List(Vec::new()));
        assert_eq!(
            fatal.start_failed_text(&graphics),
            "Geneiced could not use the graphics card. It needs a graphics card supporting \
             DirectX 12 or Vulkan; updating its driver may help.\n\n\
             The log, in C:/Users/Ilda/AppData/Roaming/Geneiced/logs, may tell more."
        );

        let without_logs = Fatal {
            language: Language::French,
            logs: None,
        };
        assert_eq!(
            without_logs.text(msg::FATAL_PANIC),
            "Geneiced s’est arrêté à cause d’une erreur inattendue."
        );
    }
}
