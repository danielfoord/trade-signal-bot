//! What Claude may draw on a chart. Everything it asks for is checked against the candles first, so that a made-up
//! date or a price far off the chart never gets drawn.

use crate::{DomainError, market::Series};
use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

pub const MOST: usize = 12;
const LONGEST_LABEL: usize = 60;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Shape {
    /// A horizontal line.
    Level { price: f64 },
    /// A band between two prices.
    Zone { low: f64, high: f64 },
    /// A line through two points.
    Trendline { from: NaiveDateTime, from_price: f64, to: NaiveDateTime, to_price: f64 },
    /// A mark on one candle.
    Marker { at: NaiveDateTime, price: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    pub label: String,
    #[serde(flatten)]
    pub shape: Shape,
}

impl Drawing {
    /// Prices must be near what the chart shows and times must be candles that exist.
    pub fn checked(label: &str, shape: Shape, series: &Series) -> Result<Self, DomainError> {
        let label: String = label.trim().chars().filter(|c| !c.is_control()).take(LONGEST_LABEL).collect();
        let fail = |why: &str| Err(DomainError::InvalidDrawing(format!("{label}: {why}")));
        let low = series.candles().iter().map(|c| c.low).fold(f64::INFINITY, f64::min);
        let high = series.candles().iter().map(|c| c.high).fold(f64::NEG_INFINITY, f64::max);
        if series.is_empty() {
            return fail("there is no chart");
        }
        let margin = (high - low) * 0.25;
        let near = |p: f64| p.is_finite() && p >= low - margin && p <= high + margin;
        let known = |t: NaiveDateTime| series.index_of(t).is_some();
        match shape {
            Shape::Level { price } if !near(price) => fail("the price is off the chart"),
            Shape::Zone { low, high } if !(near(low) && near(high)) => fail("the price is off the chart"),
            Shape::Zone { low, high } if low >= high => fail("the zone is upside down"),
            Shape::Trendline { from_price, to_price, .. } if !(near(from_price) && near(to_price)) => fail("the price is off the chart"),
            Shape::Trendline { from, to, .. } if !(known(from) && known(to)) => fail("there is no candle at that time"),
            Shape::Trendline { from, to, .. } if from >= to => fail("the line runs backwards"),
            Shape::Marker { price, .. } if !near(price) => fail("the price is off the chart"),
            Shape::Marker { at, .. } if !known(at) => fail("there is no candle at that time"),
            _ => Ok(Self { label, shape }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::fixtures::{day, series};

    #[test]
    fn only_what_fits_the_chart_is_drawn() {
        let s = series(&[100.0, 110.0, 105.0]);
        let good = [
            Shape::Level { price: 100.0 },
            Shape::Zone { low: 101.0, high: 103.0 },
            Shape::Trendline { from: day(0), from_price: 100.0, to: day(2), to_price: 105.0 },
            Shape::Marker { at: day(1), price: 110.0 },
        ];
        for shape in good {
            assert!(Drawing::checked("ok", shape, &s).is_ok());
        }
        let bad = [
            Shape::Level { price: 500.0 },
            Shape::Level { price: f64::NAN },
            Shape::Zone { low: 103.0, high: 101.0 },
            Shape::Zone { low: 1.0, high: 101.0 },
            Shape::Trendline { from: day(2), from_price: 100.0, to: day(0), to_price: 105.0 },
            Shape::Trendline { from: day(0), from_price: 100.0, to: day(9), to_price: 105.0 },
            Shape::Trendline { from: day(0), from_price: 1.0, to: day(1), to_price: 105.0 },
            Shape::Marker { at: day(9), price: 100.0 },
            Shape::Marker { at: day(1), price: 900.0 },
        ];
        for shape in bad {
            assert!(Drawing::checked("no", shape.clone(), &s).is_err(), "{shape:?}");
        }
        assert!(Drawing::checked("x", Shape::Level { price: 1.0 }, &Series::default()).is_err());
    }

    #[test]
    fn a_label_is_cleaned_and_cut() {
        let drawing = Drawing::checked(&format!(" a\n{} ", "b".repeat(90)), Shape::Level { price: 100.0 }, &series(&[100.0])).unwrap();
        assert_eq!(drawing.label.len(), 60);
        assert!(drawing.label.starts_with("ab"));
    }
}
