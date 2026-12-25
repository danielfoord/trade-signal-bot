use signaldesk_application::PortError;
use std::time::Duration;

pub fn client(seconds: u64) -> Result<reqwest::blocking::Client, PortError> {
    reqwest::blocking::Client::builder().timeout(Duration::from_secs(seconds)).build().map_err(|e| PortError(e.to_string()))
}

/// What went wrong, without the address: it can hold a secret.
pub fn failed(who: &str, e: reqwest::Error) -> PortError {
    PortError(format!("{who}: {}", e.without_url()))
}
