//! Questions about a chart. Claude answers and may draw; what doesn't fit the chart is left out and said so.

use crate::{AppError, Desk, analyse::snapshot};
use serde::{Deserialize, Serialize};
use signaldesk_domain::{
    drawing::{self, Drawing},
    market::{Symbol, Timeframe},
};

const LONGEST_QUESTION: usize = 2000;
const TURNS_KEPT: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatTurn {
    pub question: String,
    pub reply: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatAnswer {
    pub reply: String,
    pub drawings: Vec<Drawing>,
    /// Why a drawing was left out.
    pub left_out: Vec<String>,
}

impl Desk {
    /// `on_reply` gets the reply so far each time there is more of it. The drawings only come with the whole answer.
    pub fn ask(
        &self,
        symbol: &Symbol,
        timeframe: Timeframe,
        history: &[ChatTurn],
        question: &str,
        on_reply: &mut dyn FnMut(&str),
    ) -> Result<ChatAnswer, AppError> {
        let settings = self.settings()?;
        let instrument = settings.instrument(symbol)?;
        let series = self.series(&settings, instrument, timeframe)?;
        let plan = settings.plan(instrument);
        let run = self.run_code(plan, instrument, &series, timeframe)?;
        let mut chart =
            snapshot(plan.after(run.as_ref()), instrument, &series, timeframe).ok_or_else(|| AppError::NoData(symbol.to_string()))?;
        chart.news = self.last_sentiment(symbol)?;
        chart.blackout = self.blackout(&settings, instrument, self.current_calendar(&settings).0.as_ref()).map(|b| b.reason);
        let question: String = question.trim().chars().take(LONGEST_QUESTION).collect();
        let key = self.credential()?;
        let history = &history[history.len().saturating_sub(TURNS_KEPT)..];
        let answer = self.claude.ask(&key, &settings.model, &chart, history, &question, on_reply)?;
        let mut drawings = Vec::new();
        let mut left_out = Vec::new();
        for request in answer.drawings {
            match Drawing::checked(&request.label, request.shape, &series) {
                Ok(d) if drawings.len() < drawing::MOST => drawings.push(d),
                Ok(d) => left_out.push(format!("{}: too many drawings at once", d.label)),
                Err(e) => left_out.push(e.to_string()),
            }
        }
        Ok(ChatAnswer { reply: answer.reply, drawings, left_out })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fakes::{World, desk},
        ports::DrawingRequest,
    };
    use signaldesk_domain::drawing::Shape;

    fn symbol() -> Symbol {
        Symbol::new("AAPL").unwrap()
    }

    #[test]
    fn what_does_not_fit_the_chart_is_left_out() {
        let (desk, world) = desk(World::buying());
        desk.sign_in(&mut |_| {}).unwrap();
        let level = |price| DrawingRequest { label: "L".into(), shape: Shape::Level { price } };
        let mut asked = vec![level(1e9)];
        asked.extend((0..13).map(|_| level(150.0)));
        world.will_draw(asked);
        let mut heard = Vec::new();
        let answer = desk.ask(&symbol(), Timeframe::D1, &[], "  levels?  ", &mut |r| heard.push(r.to_owned())).unwrap();
        assert_eq!(heard, ["He", "Here."]);
        assert_eq!((answer.drawings.len(), answer.left_out.len()), (12, 2));
        assert_eq!(world.questions(), ["levels?"]);
    }

    #[test]
    fn only_the_last_turns_go_along() {
        let (desk, world) = desk(World::buying());
        desk.sign_in(&mut |_| {}).unwrap();
        let turns: Vec<_> = (0..15).map(|i| ChatTurn { question: i.to_string(), reply: "r".into() }).collect();
        desk.ask(&symbol(), Timeframe::D1, &turns, "q", &mut |_| {}).unwrap();
        assert_eq!(world.history_length(), 10);
    }

    #[test]
    fn a_question_needs_a_key_and_a_listed_symbol() {
        let (desk, _) = desk(World::buying());
        assert_eq!(desk.ask(&symbol(), Timeframe::D1, &[], "q", &mut |_| {}), Err(AppError::SignedOut));
        assert!(desk.ask(&Symbol::new("ZZZ").unwrap(), Timeframe::D1, &[], "q", &mut |_| {}).is_err());
    }
}
