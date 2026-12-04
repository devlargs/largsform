//! Tauri shell: thin adapters over `largsform-core` (Constitution III).

pub mod commands;
pub mod state;

use std::sync::Arc;
use std::time::Duration;

use largsform_core::output::StagingJournal;
use largsform_core::registry::Registry;
use tauri::{Manager, RunEvent};

pub use commands::CommandError;
use state::AppState;

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            configure_pdfium(app.handle());
            // Crash-cleanup journal (Constitution I v1.0.1): remove leftover staging files from
            // a previous run before accepting any job.
            let journal = app
                .path()
                .app_data_dir()
                .ok()
                .and_then(|dir| StagingJournal::open(dir.join("staging-journal.txt")).ok());
            if let Some(j) = &journal {
                let _ = j.cleanup_all();
            }
            app.manage(Arc::new(AppState::new(Arc::new(Registry::new()), journal)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::add_files,
            commands::remove_files,
            commands::get_targets,
            commands::start_job,
            commands::cancel_job,
            commands::cancel_item,
            commands::open_output,
            commands::reveal_output,
        ])
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(e) => {
            eprintln!("error while starting Largsform: {e}");
            std::process::exit(1);
        }
    };

    app.run(|handle, event| {
        if let RunEvent::ExitRequested { .. } = event {
            if let Some(state) = handle.try_state::<Arc<AppState>>() {
                state.cancel_all();
                commands::wait_for_jobs(&state, Duration::from_secs(2));
                if let Some(j) = &state.journal {
                    let _ = j.cleanup_all();
                }
            }
        }
    });
}

/// Points the core's PDF decoder at the bundled PDFium library (research R6).
fn configure_pdfium(handle: &tauri::AppHandle) {
    if std::env::var_os("LARGSFORM_PDFIUM_DIR").is_some() {
        return;
    }
    let candidates = [
        handle.path().resource_dir().ok().map(|d| d.join("pdfium")),
        // Development builds: the fetched library in the source tree.
        Some(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("resources/pdfium")
                .join(pdfium_platform_dir()),
        ),
    ];
    for dir in candidates.into_iter().flatten() {
        if dir.is_dir() {
            // Safe: called once during setup, before any worker thread reads the environment.
            #[allow(unsafe_code)]
            unsafe {
                std::env::set_var("LARGSFORM_PDFIUM_DIR", &dir);
            }
            return;
        }
    }
}

fn pdfium_platform_dir() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows-x64"
    } else {
        "linux-x64"
    }
}
