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

/// MQL5's compiler can't run here, so the generated code is compiled as C++, with stand-ins for the few MQL5
/// built-ins it calls, and its answers are compared with the Rust ones.
#[cfg(unix)]
#[test]
fn the_translation_gives_the_same_answers_as_the_rust() {
    use std::{fs, process::Command};

    let mut code = include_file().unwrap().replace("#property strict", "");
    // MQL5 passes and declares dynamic arrays with `[]`, where C++ has vectors.
    code = code
        .lines()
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
        .collect();

    let closes: Vec<f64> = (0..600).map(|i| 100.0 + 15.0 * (f64::from(i) / 23.0).sin() + f64::from(i % 7)).collect();
    let list = closes.iter().map(|c| format!("{c:?}")).collect::<Vec<_>>().join(",");
    let program = format!(
        "#include <algorithm>\n#include <cmath>\n#include <cstdio>\n#include <vector>\n\
         template<class T> int ArraySize(const std::vector<T>& v) {{ return (int)v.size(); }}\n\
         template<class T> void ArrayResize(std::vector<T>& v, int n) {{ v.resize(n); }}\n\
         template<class T, class U> void ArrayInitialize(std::vector<T>& v, U x) {{ std::fill(v.begin(), v.end(), (T)x); }}\n\
         #define MathMax std::max\n#define MathMin std::min\n#define MathAbs std::fabs\n\
         {code}\n\
         int main() {{ std::vector<double> closes = {{{list}}};\n\
         for (int can_short = 0; can_short < 2; can_short++) {{ std::vector<int> out(closes.size());\n\
         sd_ma_crossover(closes, 20, 50, 14, 70.0, 30.0, can_short, out);\n\
         for (size_t i = 0; i < closes.size(); i++) printf(\"t%zu,%.17g,%d\\n\", i, closes[i], out[i]);\n\
         printf(\"---\\n\"); }} }}\n"
    );
    let dir = std::env::temp_dir().join(format!("signaldesk-mql5-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("t.cpp"), program).unwrap();
    let built = Command::new("c++").current_dir(&dir).args(["-std=c++17", "-o", "t", "t.cpp"]).status().unwrap();
    assert!(built.success(), "the translation does not compile");
    let ran = Command::new(dir.join("t")).output().unwrap();
    fs::remove_dir_all(&dir).unwrap();

    let out = String::from_utf8(ran.stdout).unwrap();
    for (can_short, part) in [false, true].into_iter().zip(out.split("---\n")) {
        assert!(part.contains(",1\n"), "a test that takes no position shows nothing");
        let result = parity::check(&format!("time,close,stance\n{part}"), can_short).unwrap();
        assert_eq!(result, (600, vec![]), "can_short {can_short}");
    }
}
