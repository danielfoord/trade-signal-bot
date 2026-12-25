//! Strategies as code. The user reads and writes it; the application has it run by a port and gets a [`Run`] back.
//! Strategies made of conditions, the VWAP pullback and the built-in rule can all be written out as the same code.

use crate::{
    rules::{Bias, Comparison, Condition, Operand, Pullback, Rules, Sides},
    strategy::{Line, Stance, Strategy},
};
use serde::Serialize;
use std::fmt::{self, Write};

/// In characters.
pub const LONGEST_CODE: usize = 50_000;

/// What came of running a strategy's code over some candles.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    /// The position to hold, decided at each candle's close.
    pub stances: Vec<Stance>,
    /// What it looked at or plotted, on the scale of the price.
    pub lines: Vec<Line>,
    /// The candles needed before all it looked at was there.
    pub warm_up: usize,
    /// Of the first RSI it looked at.
    pub rsi_period: Option<usize>,
}

impl Run {
    /// For code that failed: it holds nothing.
    pub fn idle(candles: usize) -> Self {
        Self { stances: vec![Stance::Flat; candles], warm_up: 1, ..Self::default() }
    }
}

/// What is wrong with a strategy's code, and where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fault {
    /// From 1, or 0 if it has no place.
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 {
            write!(f, "line {} of the code: ", self.line)?;
        }
        f.write_str(&self.message)
    }
}

/// Whether the code itself, not a comment, uses one of these words.
pub(crate) fn mentions(code: &str, words: &[&str]) -> bool {
    code.lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .flat_map(|line| line.split(|c: char| !c.is_alphanumeric() && c != '_'))
        .any(|word| words.contains(&word))
}

/// The comment that code starts with, a sentence for each line.
pub(crate) fn about(code: &str) -> Vec<String> {
    let said: Vec<String> = code
        .lines()
        .map(str::trim)
        .take_while(|line| line.starts_with("//"))
        .map(|line| line.trim_start_matches('/').trim().trim_end_matches('.').to_owned())
        .filter(|line| !line.is_empty())
        .take(12)
        .collect();
    if said.is_empty() { vec!["Decided by its own code".into()] } else { said }
}

fn operand(operand: Operand, bars_ago: usize) -> String {
    let price = |name: &str| if bars_ago == 0 { name.to_owned() } else { format!("{name}({bars_ago})") };
    let call = |name: &str, given: String| match (given.is_empty(), bars_ago) {
        (_, 0) => format!("{name}({given})"),
        (true, _) => format!("{name}({bars_ago})"),
        (false, _) => format!("{name}({given}, {bars_ago})"),
    };
    let of = |name: &str, period: usize| call(name, period.to_string());
    match operand {
        Operand::Number { value } => value.to_string(),
        Operand::Open => price("open"),
        Operand::High => price("high"),
        Operand::Low => price("low"),
        Operand::Close => price("close"),
        Operand::Sma { period } => of("sma", period),
        Operand::Ema { period } => of("ema", period),
        Operand::Rsi { period } => of("rsi", period),
        Operand::HighestHigh { period } => of("highest_high", period),
        Operand::LowestLow { period } => of("lowest_low", period),
        Operand::OpeningHigh { period } => of("opening_high", period),
        Operand::OpeningLow { period } => of("opening_low", period),
        Operand::PreviousHigh => call("previous_high", String::new()),
        Operand::PreviousLow => call("previous_low", String::new()),
        Operand::BollingerUpper { period, value } => call("bollinger_upper", format!("{period}, {value}")),
        Operand::BollingerLower { period, value } => call("bollinger_lower", format!("{period}, {value}")),
        Operand::VwapFromLow { period } => of("vwap_from_low", period),
        Operand::VwapFromHigh { period } => of("vwap_from_high", period),
        Operand::BuyBlockTop { period } => of("buy_block_top", period),
        Operand::BuyBlockBottom { period } => of("buy_block_bottom", period),
        Operand::SellBlockTop { period } => of("sell_block_top", period),
        Operand::SellBlockBottom { period } => of("sell_block_bottom", period),
    }
}

fn condition(c: &Condition) -> String {
    let (left, right) = (operand(c.left, 0), operand(c.right, 0));
    let before = |is: &str| format!("{} {is} {}", operand(c.left, 1), operand(c.right, 1));
    match c.is {
        Comparison::Above => format!("{left} > {right}"),
        Comparison::Below => format!("{left} < {right}"),
        Comparison::CrossesAbove => format!("({left} > {right} && {})", before("<=")),
        Comparison::CrossesBelow => format!("({left} < {right} && {})", before(">=")),
    }
}

/// The strategy as code that decides the same.
pub fn written(rules: &Rules) -> String {
    if let Some(code) = &rules.code {
        return code.clone();
    }
    let mut code = String::new();
    let mut line = |text: &str| writeln!(code, "{text}").expect("a string takes any text");
    line(&format!("// {}", rules.name.trim()));
    for sentence in rules.sentences() {
        line(&format!("// {sentence}."));
    }
    line("");
    if let Some(Pullback { sides, bias, target_r }) = rules.pullback {
        let sides = match sides {
            Sides::Both => "both",
            Sides::Long => "long",
            Sides::Short => "short",
        };
        let bias = match bias {
            Bias::Off => "off",
            Bias::Block => "block",
            Bias::Require => "require",
        };
        let body = include_str!("glow_vwap.rhai").replace("{SIDES}", sides).replace("{BIAS}", bias);
        return code + &body.replace("{TARGET}", &target_r.to_string());
    }

    let (longs, shorts) = (!rules.open_long.is_empty(), !rules.open_short.is_empty());
    let limits = rules.stop_pct > 0.0 || rules.target_pct > 0.0;
    line("// What to remember from one candle to the next, as `this`.");
    line("fn start() {");
    match (limits, rules.day_trade) {
        (true, true) => line("    #{ stopped: FLAT, traded: false }"),
        (true, false) => line("    #{ stopped: FLAT }"),
        (false, true) => line("    #{ traded: false }"),
        (false, false) => line("    #{}"),
    }
    line("}");
    line("");
    line("// Runs at every candle's close and gives the position to hold: LONG, FLAT or SHORT.");
    line("fn candle() {");
    let mut part = |name: &str, conditions: &[Condition], join: &str| {
        if !conditions.is_empty() {
            let all: Vec<String> = conditions.iter().map(condition).collect();
            line(&format!("    let {name} = {};", all.join(join)));
        }
    };
    part("open_long", &rules.open_long, "\n        && ");
    part("open_short", &rules.open_short, "\n        && ");
    if longs {
        part("close_long", &rules.close_long, "\n        || ");
    }
    if shorts {
        part("close_short", &rules.close_short, "\n        || ");
    }
    line("    let hold = position;");
    line("");
    if rules.day_trade {
        line("    // One trade a session.");
        line("    if new_session { this.traded = false; }");
        line("    let may_open = !session_over && !this.traded;");
        line("");
    }
    if limits {
        line("    // After a stop or a target, the same side waits for a fresh signal.");
        if longs {
            line("    if this.stopped == LONG && !open_long { this.stopped = FLAT; }");
        }
        if shorts {
            line("    if this.stopped == SHORT && !open_short { this.stopped = FLAT; }");
        }
        line("");
        line("    if hold != FLAT {");
        line("        let gain_pct = (close / entry_close - 1.0) * 100.0 * hold;");
        let mut out = Vec::new();
        if rules.stop_pct > 0.0 {
            out.push(format!("gain_pct <= -{}", rules.stop_pct));
        }
        if rules.target_pct > 0.0 {
            out.push(format!("gain_pct >= {}", rules.target_pct));
        }
        line(&format!("        if {} {{", out.join(" || ")));
        line("            this.stopped = hold;");
        line("            hold = FLAT;");
        line("        }");
        line("    }");
    }
    let day = if rules.day_trade { "session_over || " } else { "" };
    if longs && (rules.day_trade || !rules.close_long.is_empty()) {
        let closes = if rules.close_long.is_empty() { "session_over".to_owned() } else { format!("{day}close_long") };
        line(&format!("    if hold == LONG && ({closes}) {{ hold = FLAT; }}"));
    }
    if shorts && (rules.day_trade || !rules.close_short.is_empty()) {
        let closes = if rules.close_short.is_empty() { "session_over".to_owned() } else { format!("{day}close_short") };
        line(&format!("    if hold == SHORT && ({closes}) {{ hold = FLAT; }}"));
    }
    line("");
    let side = |name: &str, open: &str, close: Option<&str>, long: bool| {
        let mut all = vec![open.to_owned()];
        all.extend(close.map(|c| format!("!{c}")));
        if !long {
            all.push("can_short".into());
        }
        if rules.day_trade {
            all.push("may_open".into());
        }
        if limits {
            all.push(format!("this.stopped != {}", if long { "LONG" } else { "SHORT" }));
        }
        format!("    let {name} = {};", all.join(" && "))
    };
    if longs {
        line(&side("buys", "open_long", (!rules.close_long.is_empty()).then_some("close_long"), true));
    }
    if shorts {
        line(&side("sells", "open_short", (!rules.close_short.is_empty()).then_some("close_short"), false));
    }
    if longs && shorts {
        line("    // Both at once say nothing.");
    }
    for (this, that, side) in [("buys", "sells", "LONG"), ("sells", "buys", "SHORT")] {
        if (side == "LONG" && !longs) || (side == "SHORT" && !shorts) {
            continue;
        }
        let when = if longs && shorts { format!("{this} && !{that}") } else { this.to_owned() };
        if rules.day_trade {
            line(&format!("    if {when} && hold != {side} {{"));
            line(&format!("        hold = {side};"));
            line("        this.traded = true;");
            line("    }");
        } else {
            line(&format!("    if {when} {{ hold = {side}; }}"));
        }
    }
    line("    hold");
    line("}");
    code
}

/// The built-in rule as code that decides the same.
pub fn built_in(s: &Strategy) -> String {
    format!(
        "// The built-in trend rule: long while the fast average is above the slow one, otherwise short.
// No new long above RSI({rsi}) {top}, and no new short below {bottom}.

fn start() {{
    #{{}}
}}

// Runs at every candle's close and gives the position to hold: LONG, FLAT or SHORT.
fn candle() {{
    let fast = sma({fast});
    let slow = sma({slow});
    let strength = rsi({rsi});
    if is_missing(fast) || is_missing(slow) || is_missing(strength) {{ return FLAT; }}

    let trend = if fast > slow {{ LONG }} else if fast < slow && can_short {{ SHORT }} else {{ FLAT }};
    if trend == position {{ return position; }}
    if trend == LONG && strength > {top} {{ return FLAT; }}
    if trend == SHORT && strength < {bottom} {{ return FLAT; }}
    trend
}}
",
        fast = s.fast,
        slow = s.slow,
        rsi = s.rsi_period,
        top = s.rsi_max_long,
        bottom = s.rsi_min_short,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::presets;

    #[test]
    fn a_strategy_is_described_by_the_comment_its_code_starts_with() {
        assert_eq!(about("// Buys dips.\n//\n// Sells rips.\nfn candle() {}\n// not this"), ["Buys dips", "Sells rips"]);
        assert_eq!(about("fn candle() { FLAT }"), ["Decided by its own code"]);
        assert!(mentions("if x { SHORT }", &["SHORT"]) && !mentions("FLAT // not SHORT\nSHORTER", &["SHORT"]));
    }

    #[test]
    fn code_says_what_the_conditions_say_and_no_more() {
        let of = |name: &str| written(presets().iter().find(|p| p.name == name).unwrap());
        let golden = of("Golden cross");
        assert!(golden.contains("(sma(50) > sma(200) && sma(50, 1) <= sma(200, 1))"), "{golden}");
        assert!(!golden.contains("SHORT;") && !golden.contains("stopped") && !golden.contains("may_open"), "{golden}");
        let dip = of("RSI dip in an uptrend");
        assert!(dip.contains("rsi(14) < 35") && dip.contains("gain_pct <= -5"), "{dip}");
        assert!(of("GlowVwap pullback").contains("const TARGET = 2;"));
        let own = Rules { code: Some("fn candle() { FLAT }".into()), ..Rules::default() };
        assert_eq!(written(&own), "fn candle() { FLAT }");
    }
}
