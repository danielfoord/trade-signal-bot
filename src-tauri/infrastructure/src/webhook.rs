//! Slack reads "text", Discord reads "content".

use crate::http::{client, failed};
use serde_json::json;
use signaldesk_application::{PortError, ports::Webhook};

pub struct HttpWebhook;

impl Webhook for HttpWebhook {
    fn send(&self, url: &str, message: &str) -> Result<(), PortError> {
        // Discord takes 2000 characters at most.
        let short: String = message.chars().take(1900).collect();
        client(20)?
            .post(url)
            .json(&json!({"text": short, "content": short}))
            .send()
            .and_then(|r| r.error_for_status())
            .map(drop)
            .map_err(|e| failed("webhook", e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server;

    #[test]
    fn it_sends_both_fields_cut_to_length() {
        let (url, served) = server::once(200, "{}");
        HttpWebhook.send(&url, &"a".repeat(3000)).unwrap();
        let asked = served.join().unwrap();
        assert!(asked.contains(r#""text":"a"#) && asked.contains(r#""content":"a"#));
        assert!(!asked.contains(&"a".repeat(1901)));
    }

    #[test]
    fn a_failure_keeps_the_address_to_itself() {
        let (url, _served) = server::once(500, "{}");
        let error = HttpWebhook.send(&format!("{url}/T0K3N"), "m").unwrap_err();
        assert!(error.0.contains("500") && !error.0.contains("T0K3N"), "{error}");
    }
}
