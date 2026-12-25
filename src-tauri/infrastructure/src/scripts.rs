//! Runs strategies written in code, with Rhai. The code gets no files, no network, no clock and no other modules, and can't
//! see past the candle it is asked about. What it may use is listed in `docs/strategy-code.md`.

use rhai::{
    AST, Array, CallFnOptions, Dynamic, Engine, EvalAltResult, ImmutableString, Map, NativeCallContext, ParseErrorType, Position, Scope,
};
use signaldesk_application::ports::Scripts;
use signaldesk_domain::{
    code::{Fault, Run},
    market::{Series, Timeframe},
    rules::Operand,
    session::{self, Clock, Session},
    strategy::{Line, Stance},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

/// Steps for one candle. The longest ready-made strategy takes a few hundred.
const MOST_STEPS: u64 = 200_000;
/// For all candles together.
const LONGEST: Duration = Duration::from_secs(10);
const MOST_PLOTS: usize = 8;

/// Of an indicator, for all candles.
type Values = Rc<Vec<Option<f64>>>;
/// Makes an indicator from its period, and its width.
type OfPeriod = fn(usize) -> Operand;
type OfBand = fn(usize, f64) -> Operand;

type Fallible<T> = Result<T, Box<EvalAltResult>>;

/// What the code can see. Everything it asks for goes through here, so that nothing after `at` can be reached.
struct View {
    series: Series,
    clock: Clock,
    session: Session,
    minutes: i64,
    can_short: bool,
    /// The candle being decided.
    at: Cell<usize>,
    position: Cell<i64>,
    /// The candle whose close opened the position.
    opened: Cell<usize>,
    /// Indicators asked for so far, for all candles.
    known: RefCell<Vec<(Operand, Values)>>,
    plots: RefCell<Vec<Line>>,
    furthest: Cell<usize>,
}

fn trouble<T>(message: String, at: Position) -> Fallible<T> {
    Err(EvalAltResult::ErrorRuntime(message.into(), at).into())
}

impl View {
    /// A value that isn't there is not a number: no comparison with it holds.
    fn value(&self, operand: Operand, ago: i64, call: &NativeCallContext) -> Fallible<f64> {
        let Ok(ago) = usize::try_from(ago) else {
            return trouble("candles are counted back from this one, so the number can't be negative".into(), call.call_position());
        };
        let found = self.known.borrow().iter().find(|(o, _)| *o == operand).map(|(_, values)| values.clone());
        let values = found.unwrap_or_else(|| {
            let values = Rc::new(operand.values(&self.series, self.session));
            self.known.borrow_mut().push((operand, values.clone()));
            values
        });
        self.furthest.set(self.furthest.get().max(operand.warm_up().saturating_add(ago)));
        Ok(self.at.get().checked_sub(ago).and_then(|i| values[i]).unwrap_or(f64::NAN))
    }

    fn variable(&self, name: &str) -> Option<Dynamic> {
        let i = self.at.get();
        let candle = &self.series.candles()[i];
        let clock = &self.clock;
        Some(match name {
            "open" => candle.open.into(),
            "high" => candle.high.into(),
            "low" => candle.low.into(),
            "close" => candle.close.into(),
            "volume" => candle.volume.into(),
            "bar_index" => (i as i64).into(),
            "bar_minutes" => self.minutes.into(),
            "can_short" => self.can_short.into(),
            "position" => self.position.get().into(),
            "bars_held" => (if self.position.get() == 0 { 0 } else { i - self.opened.get() } as i64).into(),
            "entry" if self.position.get() != 0 => self.series.candles()[self.opened.get() + 1].open.into(),
            "entry_close" if self.position.get() != 0 => self.series.candles()[self.opened.get()].close.into(),
            "entry" | "entry_close" => f64::NAN.into(),
            "new_day" => (i == 0 || clock.days[i] != clock.days[i - 1]).into(),
            "new_session" => {
                (clock.session[i] >= 0 && (i == 0 || clock.session[i - 1] < 0 || clock.session[i] <= clock.session[i - 1])).into()
            }
            "session_minutes" => i64::from(clock.session[i]).into(),
            "session_over" => clock.over[i].into(),
            "LONG" => 1_i64.into(),
            "FLAT" => 0_i64.into(),
            "SHORT" => (-1_i64).into(),
            _ => return None,
        })
    }
}

fn taken(name: &str) -> String {
    format!("{name} already means something here: give the variable another name")
}

/// Names that mean something already, and can't be given to a variable.
const TAKEN: [&str; 22] = [
    "open",
    "high",
    "low",
    "close",
    "volume",
    "bar_index",
    "bar_minutes",
    "can_short",
    "position",
    "bars_held",
    "entry",
    "entry_close",
    "new_day",
    "new_session",
    "session_minutes",
    "session_over",
    "LONG",
    "FLAT",
    "SHORT",
    "start",
    "candle",
    "plot",
];

/// The same value, free to be changed. The engine marks what comes from `View::variable` as constant, and the mark would go
/// along into lists and maps.
fn fresh(value: Dynamic) -> Dynamic {
    if let Ok(number) = value.as_float() {
        return number.into();
    }
    if let Ok(number) = value.as_int() {
        return number.into();
    }
    if let Ok(truth) = value.as_bool() {
        return truth.into();
    }
    if value.is_string() {
        return value.into_immutable_string().map_or(Dynamic::UNIT, Dynamic::from);
    }
    if value.is_array() {
        return value.into_array().unwrap_or_default().into_iter().map(fresh).collect::<Array>().into();
    }
    match value.try_cast_result::<Map>() {
        Ok(map) => map.into_iter().map(|(key, value)| (key, fresh(value))).collect::<Map>().into(),
        Err(other) => other,
    }
}

/// A language without anything but itself.
#[allow(deprecated)] // on_def_var isn't, but may change.
fn language() -> Engine {
    let mut engine = Engine::new();
    engine
        .set_max_operations(MOST_STEPS)
        .set_max_call_levels(32)
        .set_max_expr_depths(64, 64)
        .set_max_string_size(10_000)
        .set_max_array_size(10_000)
        .set_max_map_size(1_000)
        .set_max_variables(200)
        .set_max_functions(100)
        .disable_symbol("eval")
        .on_print(|_| {})
        .on_debug(|_, _, _| {})
        .on_def_var(|_, info, _| match TAKEN.contains(&info.name()) {
            true => trouble(taken(info.name()), Position::NONE),
            false => Ok(true),
        });
    // It would hold up the app.
    engine.register_fn("sleep", |_: i64| -> Fallible<()> { trouble("a strategy can't sleep".into(), Position::NONE) });
    engine.register_fn("sleep", |_: f64| -> Fallible<()> { trouble("a strategy can't sleep".into(), Position::NONE) });
    engine.register_fn("push", |list: &mut Array, value: Dynamic| list.push(fresh(value)));
    engine.register_fn("insert", |list: &mut Array, at: i64, value: Dynamic| {
        list.insert(usize::try_from(at).unwrap_or(0).min(list.len()), fresh(value));
    });
    engine.register_fn("is_missing", |value: f64| value.is_nan());
    engine.register_fn("is_missing", |_: i64| false);
    engine
}

fn period(n: i64, call: &NativeCallContext) -> Fallible<usize> {
    match usize::try_from(n) {
        Ok(n @ 1..=1000) => Ok(n),
        _ => trouble("periods run from 1 to 1000 bars".into(), call.call_position()),
    }
}

fn width(w: f64, call: &NativeCallContext) -> Fallible<f64> {
    if (0.1..=10.0).contains(&w) {
        Ok(w)
    } else {
        trouble("a Bollinger Band is 0.1 to 10 standard deviations wide".into(), call.call_position())
    }
}

/// Gives the code the candles and the indicators.
fn furnish(engine: &mut Engine, view: &Rc<View>) {
    // close(1) is the close before this one.
    for (name, operand) in [
        ("open", Operand::Open),
        ("high", Operand::High),
        ("low", Operand::Low),
        ("close", Operand::Close),
        ("previous_high", Operand::PreviousHigh),
        ("previous_low", Operand::PreviousLow),
    ] {
        let v = view.clone();
        engine.register_fn(name, move |call: NativeCallContext, ago: i64| v.value(operand, ago, &call));
    }
    for (name, operand) in [("previous_high", Operand::PreviousHigh), ("previous_low", Operand::PreviousLow)] {
        let v = view.clone();
        engine.register_fn(name, move |call: NativeCallContext| v.value(operand, 0, &call));
    }
    let v = view.clone();
    engine.register_fn("volume", move |call: NativeCallContext, ago: i64| {
        v.value(Operand::Close, ago, &call)?;
        Ok::<_, Box<EvalAltResult>>(v.at.get().checked_sub(ago as usize).map_or(f64::NAN, |i| v.series.candles()[i].volume))
    });

    // sma(20), and sma(20, 1) for the candle before.
    let of_period: [(&str, OfPeriod); 13] = [
        ("sma", |period| Operand::Sma { period }),
        ("ema", |period| Operand::Ema { period }),
        ("rsi", |period| Operand::Rsi { period }),
        ("highest_high", |period| Operand::HighestHigh { period }),
        ("lowest_low", |period| Operand::LowestLow { period }),
        ("opening_high", |period| Operand::OpeningHigh { period }),
        ("opening_low", |period| Operand::OpeningLow { period }),
        ("vwap_from_low", |period| Operand::VwapFromLow { period }),
        ("vwap_from_high", |period| Operand::VwapFromHigh { period }),
        ("buy_block_top", |period| Operand::BuyBlockTop { period }),
        ("buy_block_bottom", |period| Operand::BuyBlockBottom { period }),
        ("sell_block_top", |period| Operand::SellBlockTop { period }),
        ("sell_block_bottom", |period| Operand::SellBlockBottom { period }),
    ];
    for (name, operand) in of_period {
        let opening = name.starts_with("opening");
        let look = move |v: &View, call: &NativeCallContext, n: i64, ago: i64| {
            let n = period(n, call)?;
            if opening && n as i64 % v.minutes != 0 {
                let why = format!("{name}({n}) needs candles that fit into {n} minutes, and these are of {}", v.minutes);
                return trouble(why, call.call_position());
            }
            v.value(operand(n), ago, call)
        };
        let v = view.clone();
        engine.register_fn(name, move |call: NativeCallContext, n: i64| look(&v, &call, n, 0));
        let v = view.clone();
        engine.register_fn(name, move |call: NativeCallContext, n: i64, ago: i64| look(&v, &call, n, ago));
    }
    let bands: [(&str, OfBand); 2] = [
        ("bollinger_upper", |period, value| Operand::BollingerUpper { period, value }),
        ("bollinger_lower", |period, value| Operand::BollingerLower { period, value }),
    ];
    for (name, operand) in bands {
        let look = move |v: &View, call: &NativeCallContext, n: i64, w: f64, ago: i64| {
            v.value(operand(period(n, call)?, width(w, call)?), ago, call)
        };
        // The width may be written with a point or without.
        let v = view.clone();
        engine.register_fn(name, move |call: NativeCallContext, n: i64, w: f64| look(&v, &call, n, w, 0));
        let v = view.clone();
        engine.register_fn(name, move |call: NativeCallContext, n: i64, w: i64| look(&v, &call, n, w as f64, 0));
        let v = view.clone();
        engine.register_fn(name, move |call: NativeCallContext, n: i64, w: f64, ago: i64| look(&v, &call, n, w, ago));
        let v = view.clone();
        engine.register_fn(name, move |call: NativeCallContext, n: i64, w: i64, ago: i64| look(&v, &call, n, w as f64, ago));
    }

    let v = view.clone();
    engine.register_fn("plot", move |call: NativeCallContext, name: ImmutableString, value: f64| {
        let mut plots = v.plots.borrow_mut();
        let i = v.at.get();
        let at = plots.iter().position(|line| line.name == name.as_str());
        if at.is_none() && plots.len() == MOST_PLOTS {
            return trouble(format!("a strategy plots at most {MOST_PLOTS} lines"), call.call_position());
        }
        let at = at.unwrap_or_else(|| {
            plots.push(Line { name: name.chars().take(40).collect(), values: vec![None; v.series.len()] });
            plots.len() - 1
        });
        plots[at].values[i] = value.is_finite().then_some(value);
        Ok(())
    });
}

fn place(at: Position) -> (usize, usize) {
    (at.line().unwrap_or(0), at.position().unwrap_or(0))
}

fn fault(error: &EvalAltResult) -> Fault {
    // The place inside a function, not that of the call to it.
    let mut inner = error;
    let mut at = error.position();
    while let EvalAltResult::ErrorInFunctionCall(_, _, cause, _) = inner {
        inner = cause;
        if !inner.position().is_none() {
            at = inner.position();
        }
    }
    let message = match inner {
        EvalAltResult::ErrorTooManyOperations(_) => "this takes too many steps for one candle: is there a loop that doesn't end?".into(),
        EvalAltResult::ErrorTerminated(..) => "the code takes too long".into(),
        EvalAltResult::ErrorRuntime(why, _) => why.to_string(),
        EvalAltResult::ErrorVariableNotFound(name, _) => format!("there is nothing called {name}"),
        EvalAltResult::ErrorFunctionNotFound(what, _) => {
            format!(
                "there is no {}",
                what.replace("f64", "number").replace("i64", "whole number").replace("&str | ImmutableString | String", "text")
            )
        }
        EvalAltResult::ErrorAssignmentToConstant(name, _) if !name.is_empty() => format!("{name} can't be changed"),
        EvalAltResult::ErrorUnboundThis(_) => "`this` is only there in start's result and in candle(): hand it on as a value".into(),
        other => {
            let mut plain = other.to_string();
            // The place is shown beside it.
            if let Some(end) = plain.rfind(" (line ") {
                plain.truncate(end);
            }
            plain
        }
    };
    let (line, column) = place(at);
    Fault { line, column, message }
}

fn compiled(engine: &Engine, code: &str) -> Result<AST, Fault> {
    let ast = engine.compile(code).map_err(|e| {
        let (line, column) = place(e.position());
        let message = match e.err_type() {
            ParseErrorType::ForbiddenVariable(name) => taken(name),
            other => other.to_string(),
        };
        Fault { line, column, message }
    })?;
    if !ast.iter_functions().any(|f| f.name == "candle" && f.params.is_empty()) {
        let message = "it needs a function that decides: fn candle() { FLAT }".into();
        return Err(Fault { line: 0, column: 0, message });
    }
    Ok(ast)
}

pub struct Rhai;

impl Scripts for Rhai {
    fn check(&self, code: &str) -> Result<(), Fault> {
        compiled(&language(), code).map(drop)
    }

    fn run(&self, code: &str, series: &Series, timeframe: Timeframe, session: Session, can_short: bool) -> Result<Run, Fault> {
        let mut engine = language();
        let started = Instant::now();
        engine.on_progress(move |steps| (steps % 1024 == 0 && started.elapsed() > LONGEST).then_some(Dynamic::UNIT));
        let ast = compiled(&engine, code)?;
        let mut run = Run { warm_up: 1, ..Run::default() };
        if series.is_empty() {
            return Ok(run);
        }
        let view = Rc::new(View {
            series: series.clone(),
            clock: session::of(series, timeframe, session),
            session,
            minutes: timeframe.duration().num_minutes(),
            can_short,
            at: Cell::new(0),
            position: Cell::new(0),
            opened: Cell::new(0),
            known: RefCell::default(),
            plots: RefCell::default(),
            furthest: Cell::new(0),
        });
        furnish(&mut engine, &view);

        // What stands outside the functions is worked out once. They all see it, and none can change it.
        let mut settings = Scope::new();
        engine.run_ast_with_scope(&mut settings, &ast).map_err(|e| fault(&e))?;
        let settings: Vec<(String, Dynamic)> = settings.iter().map(|(name, _, value)| (name.to_owned(), value)).collect();
        let v = view.clone();
        #[allow(deprecated)]
        engine.on_var(move |name, _, context| {
            if context.scope().contains(name) {
                return Ok(None);
            }
            Ok(v.variable(name).or_else(|| settings.iter().find(|(n, _)| n == name).map(|(_, value)| value.clone())))
        });

        let options = || CallFnOptions::new().eval_ast(false);
        let mut scope = Scope::new();
        let mut memory = if ast.iter_functions().any(|f| f.name == "start" && f.params.is_empty()) {
            engine.call_fn_with_options::<Dynamic>(options(), &mut scope, &ast, "start", ()).map(fresh).map_err(|e| fault(&e))?
        } else {
            Dynamic::from_map(Default::default())
        };
        for i in 0..series.len() {
            view.at.set(i);
            if started.elapsed() > LONGEST {
                return Err(Fault { line: 0, column: 0, message: "the code takes too long".into() });
            }
            let said = engine
                .call_fn_with_options::<Dynamic>(options().bind_this_ptr(&mut memory), &mut scope, &ast, "candle", ())
                .map_err(|e| fault(&e))?;
            let held = match said.as_int() {
                Ok(side @ -1..=1) => {
                    if side < 0 && !can_short {
                        0
                    } else {
                        side
                    }
                }
                _ => {
                    return Err(Fault { line: line_of(code), column: 1, message: "candle() has to end with LONG, FLAT or SHORT".into() });
                }
            };
            if held != view.position.get() {
                view.opened.set(i);
            }
            view.position.set(held);
            run.stances.push(match held {
                1 => Stance::Long,
                0 => Stance::Flat,
                _ => Stance::Short,
            });
        }

        let known = view.known.borrow();
        run.warm_up = view.furthest.get().max(1);
        run.rsi_period = known.iter().find_map(|(o, _)| if let Operand::Rsi { period } = o { Some(*period) } else { None });
        let drawn = known.iter().filter(|(o, _)| o.on_the_price());
        run.lines = drawn.map(|(o, values)| Line { name: o.to_string(), values: values.to_vec() }).collect();
        run.lines.append(&mut view.plots.borrow_mut());
        Ok(run)
    }
}

/// Where candle() starts.
fn line_of(code: &str) -> usize {
    code.lines().position(|line| line.trim_start().starts_with("fn candle")).map_or(0, |i| i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Sample;
    use chrono::NaiveDate;
    use signaldesk_application::ports::SampleData;
    use signaldesk_domain::{
        code::{built_in, written},
        market::Symbol,
        rules::{Bias, Comparison, Condition, Pullback, Rules, Sides, presets},
        strategy::Strategy,
    };

    fn candles(symbol: &str, timeframe: Timeframe, count: usize) -> Series {
        let now = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap().and_hms_opt(18, 0, 0).unwrap();
        Sample.series(&Symbol::new(symbol).unwrap(), timeframe, count, now)
    }

    fn run(code: &str) -> Result<Run, Fault> {
        Rhai.run(code, &candles("AAPL", Timeframe::M15, 300), Timeframe::M15, Session::NewYork, true)
    }

    fn wrong(code: &str) -> (usize, String) {
        let fault = run(code).unwrap_err();
        (fault.line, fault.message)
    }

    /// The code shown for a strategy has to be what it does. Gives the positions it opened.
    fn same(rules: &Rules, symbol: &str, timeframe: Timeframe) -> usize {
        let (series, code) = (candles(symbol, timeframe, 800), written(rules));
        let mut opened = 0;
        for can_short in [true, false] {
            let native = rules.stances(&series, timeframe, can_short);
            let run = Rhai.run(&code, &series, timeframe, rules.session, can_short).unwrap_or_else(|e| panic!("{e}\n{code}"));
            let differs = native.iter().zip(&run.stances).position(|(a, b)| a != b);
            assert_eq!(differs, None, "{} on {symbol} {timeframe:?}, shorts {can_short}\n{code}", rules.name);
            opened += native.windows(2).filter(|w| w[0] != w[1] && w[1] != Stance::Flat).count();
        }
        opened
    }

    #[test]
    fn the_code_of_every_ready_made_strategy_decides_as_the_strategy_does() {
        for rules in presets() {
            let opened: usize = ["AAPL", "EUR/USD", "XAU/USD"].map(|s| same(&rules, s, Timeframe::M15)).iter().sum();
            assert!(opened > 5, "{} opened {opened}", rules.name);
        }
    }

    #[test]
    fn so_does_the_code_of_every_setting() {
        for sides in [Sides::Both, Sides::Long, Sides::Short] {
            for bias in [Bias::Off, Bias::Block, Bias::Require] {
                let pullback = Some(Pullback { sides, bias, target_r: 1.5 });
                same(&Rules { name: "P".into(), pullback, ..Rules::default() }, "MSFT", Timeframe::M5);
            }
        }
    }

    #[test]
    fn so_does_the_code_of_every_kind_of_condition() {
        every_kind(false);
    }

    #[test]
    fn so_does_the_code_of_every_kind_of_condition_within_the_day() {
        every_kind(true);
    }

    fn every_kind(day_trade: bool) {
        use Operand::*;
        let kinds = [
            Open,
            High,
            Low,
            Sma { period: 9 },
            Ema { period: 9 },
            HighestHigh { period: 5 },
            LowestLow { period: 5 },
            OpeningHigh { period: 30 },
            OpeningLow { period: 30 },
            PreviousHigh,
            PreviousLow,
            BollingerUpper { period: 20, value: 2.0 },
            BollingerLower { period: 20, value: 1.5 },
            VwapFromLow { period: 30 },
            VwapFromHigh { period: 30 },
            BuyBlockTop { period: 5 },
            BuyBlockBottom { period: 5 },
            SellBlockTop { period: 5 },
            SellBlockBottom { period: 5 },
        ];
        use Comparison::*;
        let when = |left, is, right| vec![Condition { left, is, right }];
        for (i, &kind) in kinds.iter().enumerate() {
            // With and without stop, target and closing conditions.
            let (stop_pct, target_pct) = [(0.0, 0.0), (2.5, 0.0), (0.0, 1.0), (1.0, 2.0)][i % 4];
            let mut rules = Rules {
                name: format!("{kind}"),
                stop_pct,
                target_pct,
                day_trade,
                open_long: when(Close, CrossesAbove, kind),
                open_short: when(Close, Below, kind),
                close_long: when(Close, CrossesBelow, kind),
                close_short: when(Rsi { period: 7 }, Above, Number { value: 60.5 }),
                ..Rules::default()
            };
            same(&rules, "AAPL", Timeframe::M15);
            rules.stop_pct = 1.0;
            (rules.close_long, rules.close_short) = (vec![], vec![]);
            same(&rules, "AAPL", Timeframe::M15);
            rules.open_short = vec![];
            same(&rules, "AAPL", Timeframe::M15);
        }
    }

    #[test]
    fn the_built_in_rule_has_code_too() {
        for strategy in [Strategy::default(), Strategy { fast: 5, slow: 12, rsi_period: 7, rsi_max_long: 60.0, rsi_min_short: 40.0 }] {
            let series = candles("AAPL", Timeframe::D1, 800);
            for can_short in [true, false] {
                let run = Rhai.run(&built_in(&strategy), &series, Timeframe::D1, Session::NewYork, can_short).unwrap();
                assert_eq!(run.stances, strategy.stances(&series, can_short));
                assert_eq!(run.rsi_period, Some(strategy.rsi_period));
                assert_eq!(run.lines.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().len(), 2);
            }
        }
    }

    #[test]
    fn code_remembers_and_knows_its_position_and_never_sees_what_comes_later() {
        let code = "const HOLD = 3;
            fn start() { #{ seen: 0, entries: [] } }
            fn candle() {
                this.seen += 1;
                if this.seen != bar_index + 1 { throw \"forgot\"; }
                plot(\"Middle\", (high + low) / 2);
                if position == LONG {
                    if entry_close != close(bars_held) || entry != open(bars_held - 1) { throw \"wrong entry\"; }
                    return if bars_held >= HOLD { FLAT } else { LONG };
                }
                if close > sma(20) && close(1) <= sma(20, 1) { LONG } else { FLAT }
            }";
        let whole = candles("AAPL", Timeframe::M15, 300);
        let run = |series: &Series| Rhai.run(code, series, Timeframe::M15, Session::NewYork, true).unwrap();
        let all = run(&whole);
        assert!(all.stances.contains(&Stance::Long));
        assert_eq!((all.warm_up, all.lines.len()), (22, 2));
        for cut in [30, 150, 299] {
            let part = run(&Series::new(whole.candles()[..cut].to_vec()));
            assert_eq!(part.stances, all.stances[..cut], "{cut}");
        }
    }

    #[test]
    fn what_is_remembered_can_be_changed_wherever_it_came_from() {
        let code = "const N = 2;
            fn twice(x) { x * 2 }
            fn start() { #{ side: FLAT, left: N, deep: #{ n: N }, seen: [N] } }
            fn candle() {
                this.side = LONG;
                this.left -= 1;
                this.deep.n += 1;
                this.seen.push(close);
                this.seen[0] += 1;
                this.seen[this.seen.len() - 1] = twice(close);
                this.best = close;
                this.best += 1.0;
                let close_now = close;
                close_now += 1.0;
                this.side
            }";
        assert!(run(code).unwrap().stances.iter().all(|s| *s == Stance::Long));
    }

    #[test]
    fn a_fault_says_what_and_where() {
        assert_eq!(wrong("fn candle() {\n  let x = ;\n  FLAT\n}").0, 2);
        assert_eq!(wrong("fn candle() {\n  FLAT\n}\n}").0, 4);
        assert_eq!(wrong("fn candle() {\n  if close > smaa {\n LONG } else { FLAT }\n}"), (2, "there is nothing called smaa".into()));
        let (line, message) = wrong("fn candle() {\n  let a = 1;\n  if close > average(20) { LONG } else { FLAT }\n}");
        assert!(line == 3 && message.contains("average (whole number)"), "{line} {message}");
        // In a function of the user's own it is that line, not the one that calls it.
        assert_eq!(wrong("fn mine() {\n  sma(0)\n}\nfn candle() {\n  mine();\n  FLAT\n}"), (2, "periods run from 1 to 1000 bars".into()));
        assert!(wrong("fn candle() {\n  close(-1);\n  FLAT\n}").1.contains("can't be negative"));
        assert!(wrong("fn candle() {\n  let close = 1;\n  FLAT\n}").1.contains("already means something"));
        assert!(wrong("fn candle() { opening_high(20); FLAT }").1.contains("20 minutes"));
        assert_eq!(wrong("const X = 1;\nfn candle() {\n  X = 0;\n  X\n}"), (3, "X can't be changed".into()));
    }

    #[test]
    fn code_gets_out_of_nothing() {
        for (code, why) in [
            ("fn candle() { loop { } }", "too many steps"),
            ("fn candle() { let a = []; loop { a.push(1); } }", "too large"),
            ("fn mine() { mine() } fn candle() { mine() }", ""),
            ("import \"/etc/passwd\" as p; fn candle() { FLAT }", ""),
            ("fn candle() { eval(\"FLAT\") }", ""),
            ("fn candle() { sleep(100); FLAT }", "can't sleep"),
            ("fn candle() { open_file(\"/etc/passwd\"); FLAT }", "no open_file"),
            ("fn candle() { 1.5 }", "LONG, FLAT or SHORT"),
            ("fn candle() { 2 }", "LONG, FLAT or SHORT"),
            ("fn other() { FLAT }", "a function that decides"),
        ] {
            let message = wrong(code).1;
            println!("{code} => {message}");
            assert!(message.contains(why), "{code}: {message}");
        }
    }
}
