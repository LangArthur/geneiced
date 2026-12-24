//! Geneiced: a simple, offline genealogy application.

// No console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod about;
mod app;
mod background;
mod band;
mod buttons;
mod change_root;
mod check;
mod click;
mod clipboard;
mod clock;
mod converter;
mod drop_down;
mod errors;
mod export_dialog;
mod fatal;
mod floating;
mod handoff;
mod icons;
mod import_dialog;
mod kinship_page;
mod measure;
mod menu;
mod modal;
mod new_tree;
mod notes_page;
mod opener;
mod person_search;
mod pictures;
mod save_as;
mod select;
mod selectable;
mod settings_dialog;
mod shortcuts;
mod statistics_page;
mod text_history;
mod theme;
mod timeline_page;
mod toast;
mod tree_page;
mod view;

use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;

use iced::Size;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

use crate::app::App;
use crate::fatal::Fatal;

/// Log files kept in the library's `logs` folder, one per day.
const MAX_LOG_FILES: usize = 7;

fn main() -> iced::Result {
    let logs = logs_dir();
    let _log_guard = init_logging(logs.clone());
    let fatal = Fatal::gather(logs);
    install_panic_hook();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting Geneiced");

    // A panic of the interface ends the application: it is told once the
    // window is gone. Panics of background threads are reported where
    // their results are awaited.
    let run = panic::catch_unwind(AssertUnwindSafe(|| {
        iced::application(App::boot, App::update, view::view)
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
            .run()
    }));
    let result = match run {
        Ok(result) => result,
        Err(payload) => {
            fatal.panicked();
            panic::resume_unwind(payload)
        }
    };

    if let Err(error) = &result {
        tracing::error!(%error, "the application stopped with an error");
        fatal.start_failed(error);
    }
    result
}

/// Records panics in the logs before the default handling.
fn install_panic_hook() {
    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        tracing::error!(%info, "panic");
        default_hook(info);
    }));
}

/// The folder of the log files, in the library.
fn logs_dir() -> Option<PathBuf> {
    app::library_root().ok().map(|root| root.join("logs"))
}

/// Logs to daily files in `logs`, and to the terminal in debug builds.
/// Returns the guard that flushes the file logs when dropped.
fn init_logging(logs: Option<PathBuf>) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let terminal = cfg!(debug_assertions)
        .then(|| tracing_subscriber::fmt::layer().with_writer(std::io::stderr));

    let file_appender = logs.and_then(|dir| {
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
