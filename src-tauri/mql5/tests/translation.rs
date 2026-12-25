use signaldesk_mql5::{include_file, parity, translate};

#[test]
fn the_committed_mql5_is_what_the_rust_says() {
    let committed = include_str!("../../../mql5/Include/SignalDesk.mqh").replace("\r\n", "\n");
    assert_eq!(committed, include_file().unwrap(), "run `cargo run -p signaldesk-mql5 -- generate`");
}

#[test]
fn what_it_does_not_know_it_refuses_with_the_line() {
    for (source, line) in [
        ("struct S;", 1),
        ("fn f(x: f32) {}", 1),
        ("fn f() {\n let x = 1.0;\n}", 2),
        ("fn f(v: &[f64]) -> f64 {\n v.iter().sum()\n}", 2),
        ("fn f() {\n let a: i32 = 1;\n let a: i32 = 2;\n}", 3),
        ("fn f(input: f64) {}", 1),
        ("fn f() {\n for x in xs {}\n}", 2),
    ] {
        assert_eq!(translate(source).unwrap_err().line, line, "{source}");
    }
}

#[test]
fn a_check_names_the_bars_that_differ() {
    let flat: String = (0..60).map(|i| format!("t{i},100,0\n")).collect();
    let csv = format!("time,close,stance\n{flat}");
    assert_eq!(parity::check(&csv, true).unwrap(), (60, vec![]));
    let wrong = csv.replace("t59,100,0", "t59,100,1");
    assert_eq!(parity::check(&wrong, true).unwrap().1, ["t59"]);
    assert!(parity::check("time,close,stance\nt,abc,0", true).is_err());
}

/// MQL5 passes and declares dynamic arrays with `[]`, where C++ has vectors.
#[cfg(unix)]
fn as_cpp(code: &str) -> String {
    code.lines()
        .filter(|line| !line.starts_with("#property"))
        .map(|line| {
            let mut line = line.to_string();
            while let Some(end) = line.find("[]") {
                let start = line[..end].rfind([' ', '&']).unwrap() + 1;
                let name = line[start..end].to_string();
                let by_reference = line[..start].ends_with('&');
                let kind_start = line[..start].trim_end_matches(['&', ' ']).rfind([' ', '(']).map_or(0, |i| i + 1);
                let kind = line[kind_start..start].trim_end_matches(['&', ' ']).to_string();
                let declared = format!("std::vector<{kind}> {}{name}", if by_reference { "&" } else { "" });
                line.replace_range(kind_start..end + 2, &declared);
            }
            line + "\n"
        })
        .collect()
}

/// MQL5's compiler can't run here, so the generated code is compiled as C++, with stand-ins for the MQL5 built-ins it
/// calls. Gives what the program prints.
#[cfg(unix)]
fn run_as_cpp(name: &str, code: &str, main: &str) -> String {
    use std::{fs, process::Command};

    let program = format!("{}\n{}\n{main}", include_str!("mql5.hpp"), as_cpp(code));
    let dir = std::env::temp_dir().join(format!("signaldesk-mql5-{name}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("t.cpp"), program).unwrap();
    let built = Command::new("c++").current_dir(&dir).args(["-std=c++17", "-w", "-O1", "-o", "t", "t.cpp"]).status().unwrap();
    assert!(built.success(), "the translation does not compile: {}", dir.display());
    let ran = Command::new(dir.join("t")).output().unwrap();
    fs::remove_dir_all(&dir).unwrap();
    assert!(ran.status.success(), "{:?}", ran.status);
    String::from_utf8(ran.stdout).unwrap()
}

#[cfg(unix)]
fn list<T: std::fmt::Debug>(values: impl Iterator<Item = T>) -> String {
    values.map(|v| format!("{v:?}")).collect::<Vec<_>>().join(",")
}

#[cfg(unix)]
#[test]
fn the_translation_gives_the_same_answers_as_the_rust() {
    let closes: Vec<f64> = (0..600).map(|i| 100.0 + 15.0 * (f64::from(i) / 23.0).sin() + f64::from(i % 7)).collect();
    let main = format!(
        "int main() {{ std::vector<double> closes = {{{}}};\n\
         for (int can_short = 0; can_short < 2; can_short++) {{ std::vector<int> out(closes.size());\n\
         sd_ma_crossover(closes, 20, 50, 14, 70.0, 30.0, can_short, out);\n\
         for (size_t i = 0; i < closes.size(); i++) printf(\"t%zu,%.17g,%d\\n\", i, closes[i], out[i]);\n\
         printf(\"---\\n\"); }} }}\n",
        list(closes.iter())
    );
    let out = run_as_cpp("rule", &include_file().unwrap(), &main);
    for (can_short, part) in [false, true].into_iter().zip(out.split("---\n")) {
        assert!(part.contains(",1\n"), "a test that takes no position shows nothing");
        let result = parity::check(&format!("time,close,stance\n{part}"), can_short).unwrap();
        assert_eq!(result, (600, vec![]), "can_short {can_short}");
    }
}

/// Four months of made-up 15-minute candles around the clock, over half days, holidays and the end of summer time.
#[cfg(unix)]
fn candles() -> signaldesk_domain::market::Series {
    use signaldesk_domain::market::{Candle, Series};
    let start = chrono::NaiveDate::from_ymd_opt(2026, 9, 1).unwrap().and_hms_opt(0, 0, 0).unwrap();
    let price = |i: i32| {
        200.0
            + 40.0 * (f64::from(i) / 1800.0).sin()
            + 5.0 * (f64::from(i) / 60.0).sin()
            + 1.2 * (f64::from(i) / 9.0).sin()
            + 0.1 * (f64::from(i) * 1.7).sin()
    };
    let bar = |i: i32| {
        let (open, close) = (price(i), price(i + 1));
        Candle::new(start + chrono::TimeDelta::minutes(15 * i64::from(i)), open, open.max(close) + 0.2, open.min(close) - 0.2, close)
            .unwrap()
            .with_volume(f64::from(1000 + i * 37 % 900))
    };
    Series::new((0..11_700).map(bar).collect())
}

/// The whole exported indicator, fed as MetaTrader would, puts its arrows where the backtest changes position.
#[cfg(unix)]
#[test]
fn an_exported_strategy_decides_as_the_backtest_does() {
    use signaldesk_domain::{
        market::Timeframe,
        portable::session::new_york,
        rules::{
            Comparison::{Above, Below},
            Condition,
            Operand::*,
            Rules, presets,
        },
    };

    let series = candles();
    let bars = series.candles();
    // A broker whose clock is seven hours ahead of New York, as many are.
    let times = bars.iter().map(|c| i64::from(new_york((c.time.and_utc().timestamp() / 60) as i32) + 7 * 60) * 60);
    let feed = format!(
        "int main() {{ Can_short = CAN_SHORT; Max_bars = 100000;\n\
         std::vector<datetime> t = {{{}}}; std::vector<double> o = {{{}}}, h = {{{}}}, l = {{{}}}, c = {{{}}};\n\
         std::vector<long> v = {{{}}}, ticks(t.size(), 1); std::vector<int> s(t.size()); buys.resize(t.size()); sells.resize(t.size());\n\
         OnInit(); OnCalculate((int)t.size(), 0, t, o, h, l, c, ticks, v, s);\n\
         for (size_t i = 0; i < t.size(); i++) printf(\"%d\\n\", (buys[i] != EMPTY_VALUE) - (sells[i] != EMPTY_VALUE)); }}\n",
        list(times),
        list(bars.iter().map(|b| b.open)),
        list(bars.iter().map(|b| b.high)),
        list(bars.iter().map(|b| b.low)),
        list(bars.iter().map(|b| b.close)),
        list(bars.iter().map(|b| b.volume as i64)),
    );
    let when = |left, is, right| Condition { left, is, right };
    // What none of the ready-made ones uses.
    let blocks = Rules {
        name: "Order blocks".into(),
        open_long: vec![when(Low, Below, BuyBlockTop { period: 20 }), when(Close, Above, VwapFromLow { period: 50 })],
        close_long: vec![when(Close, Below, BuyBlockBottom { period: 20 })],
        open_short: vec![when(High, Above, SellBlockBottom { period: 20 }), when(Close, Below, VwapFromHigh { period: 50 })],
        close_short: vec![when(Close, Above, SellBlockTop { period: 20 })],
        ..Rules::default()
    };
    // One is still forming when the indicator looks.
    let closed = signaldesk_domain::market::Series::new(bars[..bars.len() - 1].to_vec());
    std::thread::scope(|scope| {
        for (n, rules) in presets().into_iter().chain([blocks]).enumerate() {
            let (feed, closed) = (&feed, &closed);
            scope.spawn(move || {
                let can_short = n % 2 == 0;
                let main = feed.replace("CAN_SHORT", if can_short { "true" } else { "false" });
                let out = run_as_cpp(&format!("export-{n}"), &signaldesk_infrastructure::indicator(&rules), &main);
                let arrows: Vec<i32> = out.lines().map(|line| line.parse().unwrap()).collect();
                let stances = rules.stances(closed, Timeframe::M15, can_short);
                let mut expected: Vec<i32> =
                    (1..stances.len()).map(|i| ((stances[i].sign() - stances[i - 1].sign()) as i32).signum()).collect();
                expected.insert(0, 0);
                expected.push(0);
                assert!(expected.iter().filter(|a| **a != 0).count() > 20, "{}: a test without trades shows nothing", rules.name);
                assert_eq!(arrows, expected, "{}", rules.name);
            });
        }
    });
}
