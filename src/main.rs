mod action;
mod app;
mod dates;
mod model;
mod settings;
mod storage;
mod ui;

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use eframe::egui;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;

use crate::storage::AppDirs;

fn setup_logging(logs_dir: &Path) -> Option<WorkerGuard> {
    if let Err(error) = fs::create_dir_all(logs_dir) {
        eprintln!("could not create log folder: {error}");
        return None;
    }
    let appender = match tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("planner.log")
        .max_log_files(7)
        .build(logs_dir)
    {
        Ok(appender) => appender,
        Err(error) => {
            eprintln!("could not initialize log file: {error}");
            return None;
        }
    };
    let (non_blocking, guard) = tracing_appender::non_blocking(appender);
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(non_blocking)
        .with_ansi(false)
        .try_init();
    Some(guard)
}

fn run() -> Result<(), String> {
    let dirs = AppDirs::discover()?;
    fs::create_dir_all(&dirs.local)
        .map_err(|error| format!("could not create app folder: {error}"))?;
    let _lock = storage::acquire_lock(&dirs.local)?;
    let _log_guard = setup_logging(&dirs.logs_dir());

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(storage::APP_NAME)
        .with_app_id("the-planner-of-doom-and-despair")
        .with_inner_size([1200.0, 800.0])
        .with_min_inner_size([900.0, 560.0])
        .with_resizable(true);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let persistence_path = dirs.local.join("eframe_state.json");
    let options = eframe::NativeOptions {
        viewport,
        persist_window: true,
        persistence_path: Some(persistence_path),
        ..Default::default()
    };
    eframe::run_native(
        storage::APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(app::PlannerApp::new(cc, dirs)))),
    )
    .map_err(|error| error.to_string())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
