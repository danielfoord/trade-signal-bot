//! Each output lines up with its input and uses only that bar and the ones before.

use crate::market::Candle;

pub fn sma(values: &[f64], n: usize) -> Vec<Option<f64>> {
    (0..values.len()).map(|i| (n > 0 && i + 1 >= n).then(|| values[i + 1 - n..=i].iter().sum::<f64>() / n as f64)).collect()
}

/// Wilder's smoothing, seeded with a simple average.
fn wilder(values: &[f64], n: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if n == 0 || values.len() < n {
        return out;
    }
    let mut average = values[..n].iter().sum::<f64>() / n as f64;
    out[n - 1] = Some(average);
    for i in n..values.len() {
        average = (average * (n - 1) as f64 + values[i]) / n as f64;
        out[i] = Some(average);
    }
    out
}

pub fn rsi(closes: &[f64], n: usize) -> Vec<Option<f64>> {
    let gains: Vec<f64> = closes.windows(2).map(|w| (w[1] - w[0]).max(0.0)).collect();
    let losses: Vec<f64> = closes.windows(2).map(|w| (w[0] - w[1]).max(0.0)).collect();
    let mut out = vec![None; closes.len().min(1)];
    out.extend(wilder(&gains, n).into_iter().zip(wilder(&losses, n)).map(|(g, l)| {
        let (g, l) = (g?, l?);
        Some(if g + l == 0.0 { 50.0 } else { 100.0 * g / (g + l) })
    }));
    out
}

/// Average true range.
pub fn atr(candles: &[Candle], n: usize) -> Vec<Option<f64>> {
    let ranges: Vec<f64> = candles
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let previous = if i == 0 { c.close } else { candles[i - 1].close };
            (c.high - c.low).max((c.high - previous).abs()).max((c.low - previous).abs())
        })
        .collect();
    wilder(&ranges, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::fixtures::series;

    #[test]
    fn averages() {
        assert_eq!(sma(&[1.0, 2.0, 3.0, 4.0], 2), [None, Some(1.5), Some(2.5), Some(3.5)]);
        assert_eq!(sma(&[1.0], 0), [None]);
    }

    #[test]
    fn rsi_is_100_when_it_only_rises_and_50_when_flat() {
        assert_eq!(rsi(&[1.0, 2.0, 3.0, 4.0], 2), [None, None, Some(100.0), Some(100.0)]);
        assert_eq!(rsi(&[2.0, 2.0, 2.0], 2)[2], Some(50.0));
        assert!(rsi(&[], 2).is_empty());
    }

    #[test]
    fn atr_counts_the_gap_from_the_last_close() {
        let s = series(&[10.0, 20.0]);
        assert_eq!(atr(s.candles(), 1), [Some(1.0), Some(11.0)]);
    }
}
