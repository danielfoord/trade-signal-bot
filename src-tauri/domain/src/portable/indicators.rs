//! Each output is as long as its input. Bars before an indicator is ready hold zero.

/// Ready from bar `n - 1`.
pub fn sma(values: &[f64], n: usize, out: &mut [f64]) {
    for i in 0..values.len() {
        out[i] = 0.0;
        if n > 0 && i + 1 >= n {
            let mut sum: f64 = 0.0;
            for j in (i + 1 - n)..=i {
                sum += values[j];
            }
            out[i] = sum / n as f64;
        }
    }
}

/// Wilder's smoothing, seeded with a simple average. Ready from bar `n`.
pub fn rsi(closes: &[f64], n: usize, out: &mut [f64]) {
    for i in 0..closes.len() {
        out[i] = 0.0;
    }
    if n == 0 || closes.len() <= n {
        return;
    }
    let mut gain: f64 = 0.0;
    let mut loss: f64 = 0.0;
    for i in 1..closes.len() {
        let up: f64 = (closes[i] - closes[i - 1]).max(0.0);
        let down: f64 = (closes[i - 1] - closes[i]).max(0.0);
        if i <= n {
            gain += up;
            loss += down;
            if i == n {
                gain /= n as f64;
                loss /= n as f64;
            }
        } else {
            gain = (gain * (n - 1) as f64 + up) / n as f64;
            loss = (loss * (n - 1) as f64 + down) / n as f64;
        }
        if i >= n {
            out[i] = if gain + loss == 0.0 { 50.0 } else { 100.0 * gain / (gain + loss) };
        }
    }
}
