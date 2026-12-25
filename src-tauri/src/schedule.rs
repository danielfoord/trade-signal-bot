//! While the app is open, looks again after each candle closes, and after news that held a position back.

use crate::{App, commands};
use chrono::{NaiveDateTime, TimeDelta, Utc};
use signaldesk_application::describe;
use signaldesk_domain::{market::Timeframe, schedule::next_run, signal::Action};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

const TICK: Duration = Duration::from_secs(20);

fn now() -> NaiveDateTime {
    Utc::now().naive_utc()
}

pub fn start(handle: AppHandle, app: App) {
    std::thread::spawn(move || {
        let mut due: Option<(Timeframe, NaiveDateTime)> = None;
        loop {
            std::thread::sleep(TICK);
            let Ok(settings) = app.desk.settings() else { continue };
            if !settings.auto_run {
                due = None;
                continue;
            }
            let timeframe = settings.timeframe;
            let at = match due {
                Some((planned, at)) if planned == timeframe => at,
                _ => next_run(timeframe, now()),
            };
            if now() < at {
                due = Some((timeframe, at));
                continue;
            }
            let mut again = next_run(timeframe, now());
            if let Ok((report, _)) = commands::run(&app) {
                again = report.look_again(again, now() + TimeDelta::hours(1));
                if settings.notify {
                    for outcome in report.outcomes.iter().filter(|o| !o.known && o.signal.action != Action::Hold) {
                        let _ = handle.notification().builder().title("Signal Desk").body(describe(&outcome.signal)).show();
                    }
                }
                let _ = handle.emit("run-finished", ());
            }
            due = Some((timeframe, again));
        }
    });
}
