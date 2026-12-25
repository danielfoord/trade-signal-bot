//! Secrets live in the system's keychain. An environment variable, if set, wins: for the command line and CI.

use signaldesk_application::{
    PortError,
    ports::{Secret, Secrets},
};

const SERVICE: &str = "signal-desk";

/// The part that talks to the system, so that the rest can be tried without one.
pub trait Vault: Send + Sync {
    fn read(&self, name: &str) -> Result<Option<String>, String>;
    fn write(&self, name: &str, value: Option<&str>) -> Result<(), String>;
}

pub struct SystemVault;

impl Vault for SystemVault {
    fn read(&self, name: &str) -> Result<Option<String>, String> {
        match keyring::Entry::new(SERVICE, name).and_then(|e| e.get_password()) {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn write(&self, name: &str, value: Option<&str>) -> Result<(), String> {
        let entry = keyring::Entry::new(SERVICE, name).map_err(|e| e.to_string())?;
        match value {
            Some(v) => entry.set_password(v),
            None => match entry.delete_credential() {
                Err(keyring::Error::NoEntry) => Ok(()),
                other => other,
            },
        }
        .map_err(|e| e.to_string())
    }
}

pub struct Keychain {
    vault: Box<dyn Vault>,
    environment: fn(&str) -> Option<String>,
}

impl Keychain {
    pub fn system() -> Self {
        Self { vault: Box::new(SystemVault), environment: |name| std::env::var(name).ok() }
    }

    pub fn new(vault: Box<dyn Vault>, environment: fn(&str) -> Option<String>) -> Self {
        Self { vault, environment }
    }
}

fn names(secret: Secret) -> (&'static str, &'static str) {
    match secret {
        Secret::AnthropicKey => ("anthropic-key", "ANTHROPIC_API_KEY"),
        Secret::TwelveDataKey => ("twelve-data-key", "TWELVEDATA_API_KEY"),
        Secret::WebhookUrl => ("webhook-url", "WEBHOOK_URL"),
    }
}

impl Secrets for Keychain {
    fn get(&self, secret: Secret) -> Result<Option<String>, PortError> {
        let (name, variable) = names(secret);
        if let Some(value) = (self.environment)(variable).filter(|v| !v.is_empty()) {
            return Ok(Some(value));
        }
        self.vault.read(name).map_err(|e| PortError(format!("keychain: {e}")))
    }

    fn set(&self, secret: Secret, value: Option<&str>) -> Result<(), PortError> {
        self.vault.write(names(secret).0, value).map_err(|e| PortError(format!("keychain: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, sync::Mutex};

    #[derive(Default)]
    struct Memory(Mutex<HashMap<String, String>>);

    impl Vault for Memory {
        fn read(&self, name: &str) -> Result<Option<String>, String> {
            Ok(self.0.lock().unwrap().get(name).cloned())
        }
        fn write(&self, name: &str, value: Option<&str>) -> Result<(), String> {
            let mut map = self.0.lock().unwrap();
            match value {
                Some(v) => map.insert(name.into(), v.into()),
                None => map.remove(name),
            };
            Ok(())
        }
    }

    struct Locked;

    impl Vault for Locked {
        fn read(&self, _: &str) -> Result<Option<String>, String> {
            Err("locked".into())
        }
        fn write(&self, _: &str, _: Option<&str>) -> Result<(), String> {
            Err("locked".into())
        }
    }

    #[test]
    fn each_secret_is_kept_apart_and_the_environment_wins() {
        let keychain = Keychain::new(Box::new(Memory::default()), |name| (name == "WEBHOOK_URL").then(|| "env".into()));
        assert_eq!(keychain.get(Secret::AnthropicKey).unwrap(), None);
        keychain.set(Secret::AnthropicKey, Some("a")).unwrap();
        keychain.set(Secret::WebhookUrl, Some("kept")).unwrap();
        assert_eq!(keychain.get(Secret::AnthropicKey).unwrap().as_deref(), Some("a"));
        assert_eq!(keychain.get(Secret::TwelveDataKey).unwrap(), None);
        assert_eq!(keychain.get(Secret::WebhookUrl).unwrap().as_deref(), Some("env"));
        keychain.set(Secret::AnthropicKey, None).unwrap();
        assert_eq!(keychain.get(Secret::AnthropicKey).unwrap(), None);
    }

    #[test]
    fn a_locked_keychain_says_so() {
        let keychain = Keychain::new(Box::new(Locked), |_| None);
        assert_eq!(keychain.get(Secret::AnthropicKey).unwrap_err().0, "keychain: locked");
        assert!(keychain.set(Secret::AnthropicKey, Some("a")).is_err());
    }
}
