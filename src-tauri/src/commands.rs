//! One command for each use case. They only turn words from the page into domain types and back.

use crate::App;
use chrono::{NaiveDateTime, Utc};
use signaldesk_application::{
    Agenda, AppError, BacktestView, ChartView, ChatAnswer, ChatTurn, Desk, RotationUpdate, RotationView, RunReport, ScorecardView, Tested,
    WatchRow,
    ports::{Draft, Secret, SignInStep},
};
use signaldesk_domain::{
    code::Fault,
    market::{Symbol, Timeframe},
    rules::Rules,
    schedule,
    sentiment::Sentiment,
    settings::Settings,
};
use std::path::PathBuf;
use tauri::{State, ipc::Channel};

/// An error as the page shows it.
pub type Failure = String;

/// Files and the network are slow, so the work leaves the window's thread.
async fn work<T: Send + 'static>(
    state: &State<'_, App>,
    job: impl FnOnce(&Desk) -> Result<T, AppError> + Send + 'static,
) -> Result<T, Failure> {
    let desk = state.desk.clone();
    tauri::async_runtime::spawn_blocking(move || job(&desk).map_err(|e| e.to_string())).await.map_err(|e| e.to_string())?
}

fn symbol(text: &str) -> Result<Symbol, Failure> {
    Symbol::new(text).map_err(|e| e.to_string())
}

#[derive(Clone, serde::Serialize)]
pub struct Problem {
    pub about: String,
    pub message: String,
}

#[derive(serde::Serialize)]
pub struct Run {
    report: serde_json::Value,
    problems: Vec<Problem>,
}

pub(crate) fn problems(list: Vec<(String, AppError)>) -> impl Iterator<Item = Problem> {
    list.into_iter().map(|(about, e)| Problem { about, message: e.to_string() })
}

/// Downloads candles and looks for signals. Also used by the schedule.
pub(crate) fn run(app: &App, timeframe: Timeframe) -> Result<(RunReport, Vec<(String, AppError)>), AppError> {
    // A panic elsewhere doesn't make the journal unsafe to use.
    let _one = app.analysing.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // Without a data key the stored candles are still worth looking at.
    let fetched = app.desk.refresh(timeframe).unwrap_or_else(|e| vec![("candles".into(), e)]);
    let review = app.desk.signed_in()?;
    Ok((app.desk.analyse(timeframe, review)?, fetched))
}

#[tauri::command]
pub async fn fetch_and_analyse(state: State<'_, App>, timeframe: Timeframe) -> Result<Run, Failure> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (mut report, mut all) = run(&app, timeframe).map_err(|e| e.to_string())?;
        all.append(&mut report.problems);
        let outcomes = serde_json::to_value(&report.outcomes).map_err(|e| e.to_string())?;
        Ok(Run { report: outcomes, problems: problems(all).collect() })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn settings(state: State<'_, App>) -> Result<Settings, Failure> {
    let settings = work(&state, |d| d.settings()).await?;
    // The smoke test of a release waits for this: the page has loaded and can reach the program.
    eprintln!("[signal-desk] sent the settings");
    Ok(settings)
}

#[tauri::command]
pub async fn save_settings(state: State<'_, App>, settings: Settings) -> Result<(), Failure> {
    work(&state, move |d| d.save_settings(&settings)).await
}

#[tauri::command]
pub async fn secrets_set(state: State<'_, App>) -> Result<Vec<(Secret, bool)>, Failure> {
    work(&state, |d| d.secrets_set()).await
}

#[tauri::command]
pub async fn set_secret(state: State<'_, App>, secret: Secret, value: String) -> Result<(), Failure> {
    work(&state, move |d| d.set_secret(secret, &value)).await
}

#[tauri::command]
pub async fn signed_in(state: State<'_, App>) -> Result<bool, Failure> {
    work(&state, |d| d.signed_in()).await
}

#[tauri::command]
pub async fn sign_in(state: State<'_, App>, on_step: Channel<SignInStep>) -> Result<(), Failure> {
    work(&state, move |d| d.sign_in(&mut |step| drop(on_step.send(step)))).await
}

#[tauri::command]
pub async fn sign_out(state: State<'_, App>) -> Result<(), Failure> {
    work(&state, |d| d.sign_out()).await
}

#[tauri::command]
pub async fn ask(
    state: State<'_, App>,
    symbol: String,
    timeframe: Timeframe,
    history: Vec<ChatTurn>,
    question: String,
    on_reply: Channel<String>,
) -> Result<ChatAnswer, Failure> {
    let symbol = self::symbol(&symbol)?;
    work(&state, move |d| {
        // If the page is gone, so is the reader.
        d.ask(&symbol, timeframe, &history, &question, &mut |reply| drop(on_reply.send(reply.to_owned())))
    })
    .await
}

#[tauri::command]
pub async fn watchlist(state: State<'_, App>) -> Result<Vec<WatchRow>, Failure> {
    work(&state, |d| d.watchlist()).await
}

#[tauri::command]
pub async fn chart(state: State<'_, App>, symbol: String, timeframe: Timeframe) -> Result<ChartView, Failure> {
    let symbol = self::symbol(&symbol)?;
    work(&state, move |d| d.chart(&symbol, timeframe)).await
}

/// Without `rules` it tests the built-in rule.
#[tauri::command]
pub async fn backtest(
    state: State<'_, App>,
    symbol: String,
    timeframe: Timeframe,
    last: Option<usize>,
    rules: Option<Rules>,
) -> Result<BacktestView, Failure> {
    let symbol = self::symbol(&symbol)?;
    work(&state, move |d| d.backtest(&symbol, timeframe, last, rules.as_ref().map_or(Tested::BuiltIn, Tested::Own))).await
}

/// Ready-made strategies to start from.
#[tauri::command]
pub fn presets() -> Vec<Rules> {
    signaldesk_domain::rules::presets()
}

/// The same strategy as code. Without `rules` it is the built-in rule, with the numbers from Settings.
#[tauri::command]
pub async fn strategy_code(state: State<'_, App>, rules: Option<Rules>) -> Result<Rules, Failure> {
    work(&state, move |d| d.strategy_code(rules.as_ref())).await
}

/// What is wrong with a strategy's code, if anything.
#[tauri::command]
pub async fn check_strategy(state: State<'_, App>, rules: Rules) -> Result<Option<Fault>, Failure> {
    work(&state, move |d| Ok(d.check_strategy(&rules))).await
}

#[tauri::command]
pub async fn draft_strategy(state: State<'_, App>, wish: String, current: Option<Rules>) -> Result<Draft, Failure> {
    work(&state, move |d| d.draft_strategy(&wish, current.as_ref())).await
}

/// Gives the file it wrote.
#[tauri::command]
pub async fn export_mql5(state: State<'_, App>, rules: Rules) -> Result<PathBuf, Failure> {
    work(&state, move |d| d.export_mql5(&rules)).await
}

#[tauri::command]
pub async fn rotation(state: State<'_, App>) -> Result<RotationView, Failure> {
    work(&state, |d| d.rotation()).await
}

#[derive(serde::Serialize)]
pub struct Updated {
    /// Funds whose candles are still behind.
    left: Vec<Symbol>,
    downloaded: usize,
    problems: Vec<Problem>,
}

/// Downloads what the rotation lacks. Also used by the schedule.
pub(crate) fn rotate(app: &App) -> Result<RotationUpdate, AppError> {
    let _one = app.analysing.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    app.desk.update_rotation()
}

#[tauri::command]
pub async fn update_rotation(state: State<'_, App>) -> Result<Updated, Failure> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let update = rotate(&app).map_err(|e| e.to_string())?;
        Ok(Updated { left: update.left, downloaded: update.downloaded, problems: problems(update.problems).collect() })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn scorecard(state: State<'_, App>, horizon: usize) -> Result<ScorecardView, Failure> {
    work(&state, move |d| d.scorecard(horizon)).await
}

#[tauri::command]
pub async fn agenda(state: State<'_, App>, symbol: String) -> Result<Agenda, Failure> {
    let symbol = self::symbol(&symbol)?;
    work(&state, move |d| d.agenda(&symbol)).await
}

#[tauri::command]
pub async fn sentiment(state: State<'_, App>, symbol: String, again: bool) -> Result<Sentiment, Failure> {
    let symbol = self::symbol(&symbol)?;
    work(&state, move |d| d.sentiment(&symbol, again)).await
}

#[tauri::command]
pub async fn last_sentiment(state: State<'_, App>, symbol: String) -> Result<Option<Sentiment>, Failure> {
    let symbol = self::symbol(&symbol)?;
    work(&state, move |d| d.last_sentiment(&symbol)).await
}

/// When the next scheduled look is due, if scheduled looks are on.
#[tauri::command]
pub async fn next_run(state: State<'_, App>) -> Result<Option<NaiveDateTime>, Failure> {
    work(&state, |d| {
        let settings = d.settings()?;
        Ok(settings.auto_run.then(|| schedule::next_run(settings.timeframe, Utc::now().naive_utc())))
    })
    .await
}
