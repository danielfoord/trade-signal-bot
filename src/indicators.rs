//! Each output is aligned with its input and uses only past and current bars.
use crate::data::Candle;

pub fn sma(values: &[f64], n: usize) -> Vec<Option<f64>> {
    (0..values.len())
        .map(|i| (i + 1 >= n).then(|| values[i + 1 - n..=i].iter().sum::<f64>() / n as f64))
        .collect()
}

/// Wilder smoothing, seeded with a simple average.
fn wilder(values: &[f64], n: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if values.len() < n {
        return out;
    }
    let mut avg = values[..n].iter().sum::<f64>() / n as f64;
    out[n - 1] = Some(avg);
    for i in n..values.len() {
        avg = (avg * (n - 1) as f64 + values[i]) / n as f64;
        out[i] = Some(avg);
    }
    out
}

pub fn rsi(closes: &[f64], n: usize) -> Vec<Option<f64>> {
    let gains: Vec<f64> = closes.windows(2).map(|w| (w[1] - w[0]).max(0.0)).collect();
    let losses: Vec<f64> = closes.windows(2).map(|w| (w[0] - w[1]).max(0.0)).collect();
    let mut out = vec![None; closes.len().min(1)];
    out.extend(
        wilder(&gains, n)
            .into_iter()
            .zip(wilder(&losses, n))
            .map(|(g, l)| {
                let (g, l) = (g?, l?);
                Some(if g + l == 0.0 {
                    50.0
                } else {
                    100.0 * g / (g + l)
                })
            }),
    );
    out
}

pub fn atr(candles: &[Candle], n: usize) -> Vec<Option<f64>> {
    let ranges: Vec<f64> = candles
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let prev = if i == 0 {
                c.close
            } else {
                candles[i - 1].close
            };
            (c.high - c.low)
                .max((c.high - prev).abs())
                .max((c.low - prev).abs())
        })
        .collect();
    wilder(&ranges, n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sma_and_rsi() {
        assert_eq!(
            sma(&[1.0, 2.0, 3.0, 4.0], 2),
            vec![None, Some(1.5), Some(2.5), Some(3.5)]
        );
        let up = rsi(&[1.0, 2.0, 3.0, 4.0], 2);
        assert_eq!(up.len(), 4);
        assert_eq!(up[1], None);
        assert_eq!(up[3], Some(100.0));
        assert!(rsi(&[], 2).is_empty());
    }
}
