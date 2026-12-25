//! While the app is open, looks again after each candle closes, and after news that held a position back.

use crate::{
    App,
    commands::{self, Problem},
};
use chrono::{NaiveDateTime, TimeDelta, Utc};
use signaldesk_application::{RotationUpdate, describe, describe_rotation};
use signaldesk_domain::{market::Timeframe, schedule::next_run, signal::Action};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

const TICK: Duration = Duration::from_secs(20);
/// Between tries to get the rotation's candles.
const AGAIN: TimeDelta = TimeDelta::minutes(5);

fn now() -> NaiveDateTime {
    Utc::now().naive_utc()
}

pub fn start(handle: AppHandle, app: App) {
    std::thread::spawn(move || {
        let mut due: Option<(Timeframe, NaiveDateTime)> = None;
        let mut tried: Option<NaiveDateTime> = None;
        loop {
            std::thread::sleep(TICK);
            let Ok(settings) = app.desk.settings() else { continue };
            // The rotation has its own switch and its own candles. A data plan may let only some of them through at a time.
            if tried.is_none_or(|at| now() - at >= AGAIN) && app.desk.rotation_is_due().unwrap_or(false) {
                tried = Some(now());
                if let Ok(RotationUpdate { recorded: Some(month), .. }) = commands::rotate(&app) {
                    if settings.notify {
                        let _ = handle.notification().builder().title("SignalDesk").body(describe_rotation(&month)).show();
                    }
                    let _ = handle.emit("rotation-recorded", ());
                }
            }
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
            let mut problems: Vec<Problem> = Vec::new();
            match commands::run(&app, timeframe) {
                Ok((mut report, mut all)) => {
                    again = report.look_again(again, now() + TimeDelta::hours(1));
                    if settings.notify {
                        for outcome in report.outcomes.iter().filter(|o| !o.known && o.signal.action != Action::Hold) {
                            let shown = handle.notification().builder().title("SignalDesk").body(describe(&outcome.signal)).show();
                            if let Err(e) = shown {
                                problems.push(Problem { about: "notification".into(), message: e.to_string() });
                            }
                        }
                    }
                    all.append(&mut report.problems);
                    problems.extend(commands::problems(all));
                }
                Err(e) => problems.push(Problem { about: "scheduled run".into(), message: e.to_string() }),
            }
            // Nobody asked for this run, so the page is the only one to say that something went wrong.
            let _ = handle.emit("run-finished", problems);
            due = Some((timeframe, again));
        }
    });
}
