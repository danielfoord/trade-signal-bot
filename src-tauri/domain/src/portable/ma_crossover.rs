use super::indicators::{rsi, sma};

/// The position to hold at each close: 1 long, 0 flat, -1 short.
pub fn ma_crossover(
    closes: &[f64],
    fast: usize,
    slow: usize,
    rsi_period: usize,
    rsi_max_long: f64,
    rsi_min_short: f64,
    can_short: bool,
    out: &mut [i32],
) {
    let len: usize = closes.len();
    let mut fast_average: Vec<f64> = vec![0.0; len];
    let mut slow_average: Vec<f64> = vec![0.0; len];
    let mut strength: Vec<f64> = vec![0.0; len];
    sma(closes, fast, &mut fast_average);
    sma(closes, slow, &mut slow_average);
    rsi(closes, rsi_period, &mut strength);

    let mut current: i32 = 0;
    for i in 0..len {
        if i + 1 >= fast && i + 1 >= slow && i >= rsi_period {
            let mut trend: i32 = 0;
            if fast_average[i] > slow_average[i] {
                trend = 1;
            } else if fast_average[i] < slow_average[i] && can_short {
                trend = -1;
            }
            let stretched: bool = (trend == 1 && strength[i] > rsi_max_long) || (trend == -1 && strength[i] < rsi_min_short);
            if trend != current {
                current = if stretched { 0 } else { trend };
            }
        }
        out[i] = current;
    }
}
