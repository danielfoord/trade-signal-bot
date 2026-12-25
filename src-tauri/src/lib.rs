//! The window around the use cases: commands, the scheduled look and updates. No rules live here.

mod commands;
mod schedule;
mod updates;

use signaldesk_application::Desk;
use std::sync::{Arc, Mutex};
use tauri::Manager;

/// What the commands work with.
#[derive(Clone)]
pub struct App {
    pub desk: Arc<Desk>,
    /// One analysis at a time, or a signal could be journalled twice.
    pub analysing: Arc<Mutex<()>>,
}

pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::Offer::default())
        .setup(|app| {
            // The smoke test of a release points this somewhere empty.
            let folder = match std::env::var_os("SIGNAL_DESK_DATA") {
                Some(folder) => folder.into(),
                None => app.path().app_data_dir()?,
            };
            let state = App { desk: Arc::new(signaldesk_infrastructure::desk(&folder)), analysing: Arc::default() };
            schedule::start(app.handle().clone(), state.clone());
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings,
            commands::save_settings,
            commands::secrets_set,
            commands::set_secret,
            commands::fetch_and_analyse,
            commands::signed_in,
            commands::sign_in,
            commands::sign_out,
            commands::ask,
            commands::watchlist,
            commands::chart,
            commands::backtest,
            commands::presets,
            commands::strategy_code,
            commands::check_strategy,
            commands::draft_strategy,
            commands::export_mql5,
            commands::scorecard,
            commands::agenda,
            commands::sentiment,
            commands::last_sentiment,
            commands::next_run,
            updates::about_updates,
            updates::set_auto_update,
            updates::check_update,
            updates::install_update,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("Signal Desk couldn't start: {e}");
        std::process::exit(1);
    }
}
