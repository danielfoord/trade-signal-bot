//! Claude reviews the rule-based signal. It does no arithmetic and places no trades.
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Agree,
    Disagree,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Review {
    pub verdict: Verdict,
    pub confidence: String,
    pub rationale: String,
    pub invalidation: String,
    pub risks: Vec<String>,
}

const SYSTEM: &str = "You review signals from a rule-based trading system. The message states the candle interval; judge price moves on that timeframe. \
Use only the data in the message; you have no news or live prices. Do not invent figures or events. \
Say whether you agree with the rule's target position, how confident you are, why, \
what price action would invalidate it, and the main risks. Be brief. Disagree when the evidence is weak.";

fn request_body(model: &str, snapshot: &Value) -> Value {
    json!({
        "model": model,
        "max_tokens": 8000,
        "system": SYSTEM,
        "messages": [{"role": "user", "content": snapshot.to_string()}],
        "output_config": {"format": {"type": "json_schema", "schema": {
            "type": "object",
            "properties": {
                "verdict": {"type": "string", "enum": ["agree", "disagree"]},
                "confidence": {"type": "string", "enum": ["low", "medium", "high"]},
                "rationale": {"type": "string"},
                "invalidation": {"type": "string"},
                "risks": {"type": "array", "items": {"type": "string"}}
            },
            "required": ["verdict", "confidence", "rationale", "invalidation", "risks"],
            "additionalProperties": false
        }}}
    })
}

pub fn parse_response(body: &Value) -> Result<Review> {
    match body["stop_reason"].as_str() {
        Some("end_turn") => {}
        other => bail!(
            "Claude gave no usable answer (stop_reason: {})",
            other.unwrap_or("missing")
        ),
    }
    let text = body["content"]
        .as_array()
        .and_then(|blocks| blocks.iter().find(|b| b["type"] == "text"))
        .and_then(|b| b["text"].as_str())
        .context("no text block in Claude response")?;
    Ok(serde_json::from_str(text)?)
}

pub fn review(model: &str, key: &str, snapshot: &Value) -> Result<Review> {
    let response = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()?
        .post("https://api.anthropic.com/v1/messages")
        .header("x-api-key", key)
        .header("anthropic-version", "2026-10-21")
        .json(&request_body(model, snapshot))
        .send()?;
    let status = response.status();
    let body: Value = response.json().context("Claude API did not return JSON")?;
    if !status.is_success() {
        bail!(
            "Claude API {status}: {}",
            body["error"]["message"].as_str().unwrap_or("unknown error")
        );
    }
    parse_response(&body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_review_and_rejects_truncation() {
        let text = r#"{"verdict":"disagree","confidence":"low","rationale":"r","invalidation":"i","risks":[]}"#;
        let ok = json!({"stop_reason": "end_turn", "content": [{"type": "thinking"}, {"type": "text", "text": text}]});
        assert_eq!(parse_response(&ok).unwrap().verdict, Verdict::Disagree);
        assert!(parse_response(&json!({"stop_reason": "max_tokens", "content": []})).is_err());
        assert!(parse_response(&json!({"stop_reason": "refusal", "content": []})).is_err());
    }
}
