//! Geneiced: a simple, offline genealogy application.

// No console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod background;
mod change_root;
mod check;
mod click;
mod clock;
mod errors;
mod export_page;
mod handoff;
mod icons;
mod import_page;
mod kinship_page;
mod new_tree;
mod opener;
mod person_search;
mod pictures;
mod select;
mod selectable;
mod shortcuts;
mod statistics_page;
mod theme;
mod timeline_page;
mod toast;
mod tree_page;
mod view;

use iced::Size;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use crate::app::App;

/// Log files kept in the library's `logs` folder, one per day.
const MAX_LOG_FILES: usize = 7;

fn main() -> iced::Result {
    let _log_guard = init_logging();
    install_panic_hook();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting Geneiced");

    let result = iced::application(App::boot, App::update, view::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .window_size(Size::new(1280.0, 800.0))
        .window(iced::window::Settings {
            size: Size::new(1280.0, 800.0),
            min_size: Some(Size::new(800.0, 560.0)),
            icon: icons::application(),
            exit_on_close_request: false,
            ..iced::window::Settings::default()
        })
        .antialiasing(true)
        .run();

    if let Err(error) = &result {
        tracing::error!(%error, "the application stopped with an error");
    }
    result
}

/// Records panics in the logs before the default handling.
fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(%info, "panic");
        default_hook(info);
    }));
}

/// Logs to daily files in the library folder, and to the terminal in debug
/// builds. Returns the guard that flushes the file logs when dropped.
fn init_logging() -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let terminal = cfg!(debug_assertions)
        .then(|| tracing_subscriber::fmt::layer().with_writer(std::io::stderr));

    let file_appender = app::library_root()
        .ok()
        .map(|root| root.join("logs"))
        .and_then(|dir| {
            tracing_appender::rolling::Builder::new()
                .rotation(tracing_appender::rolling::Rotation::DAILY)
                .filename_prefix("geneiced")
                .filename_suffix("log")
                .max_log_files(MAX_LOG_FILES)
                .build(dir)
                .ok()
        });
    let (file, guard) = match file_appender {
        Some(appender) => {
            let (writer, guard) = tracing_appender::non_blocking(appender);
            let layer = tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(writer);
            (Some(layer), Some(guard))
        }
        None => (None, None),
    };

    let initialised = tracing_subscriber::registry()
        .with(filter)
        .with(terminal)
        .with(file)
        .try_init();
    if initialised.is_err() {
        // A global subscriber is already set; keep using it.
        return None;
    }
    guard
}
