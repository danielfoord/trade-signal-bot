//! Secrets live in the system's keychain. An environment variable, if set, wins: for the command line and CI.

use signaldesk_application::{
    PortError,
    ports::{Secret, Secrets},
};
use std::{collections::HashMap, sync::Mutex};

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
    /// What was read since the start: macOS may ask the user at every read.
    known: Mutex<HashMap<&'static str, Option<String>>>,
    environment: fn(&str) -> Option<String>,
}

impl Keychain {
    pub fn system() -> Self {
        Self::new(Box::new(SystemVault), |name| std::env::var(name).ok())
    }

    pub fn new(vault: Box<dyn Vault>, environment: fn(&str) -> Option<String>) -> Self {
        Self { vault, known: Mutex::default(), environment }
    }
}

fn names(secret: Secret) -> (&'static str, &'static str) {
    match secret {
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
        // Held while the system asks, so that two reads at once don't ask twice.
        let mut known = self.known.lock().map_err(|e| PortError(e.to_string()))?;
        if let Some(value) = known.get(name) {
            return Ok(value.clone());
        }
        let value = self.vault.read(name).map_err(|e| PortError(format!("keychain: {e}")))?;
        known.insert(name, value.clone());
        Ok(value)
    }

    fn set(&self, secret: Secret, value: Option<&str>) -> Result<(), PortError> {
        let (name, _) = names(secret);
        let mut known = self.known.lock().map_err(|e| PortError(e.to_string()))?;
        self.vault.write(name, value).map_err(|e| PortError(format!("keychain: {e}")))?;
        known.insert(name, value.map(Into::into));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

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
        assert_eq!(keychain.get(Secret::TwelveDataKey).unwrap(), None);
        keychain.set(Secret::TwelveDataKey, Some("a")).unwrap();
        keychain.set(Secret::WebhookUrl, Some("kept")).unwrap();
        assert_eq!(keychain.get(Secret::TwelveDataKey).unwrap().as_deref(), Some("a"));
        assert_eq!(keychain.get(Secret::WebhookUrl).unwrap().as_deref(), Some("env"));
        keychain.set(Secret::TwelveDataKey, None).unwrap();
        assert_eq!(keychain.get(Secret::TwelveDataKey).unwrap(), None);
    }

    struct Counted(Arc<AtomicUsize>);

    impl Vault for Counted {
        fn read(&self, _: &str) -> Result<Option<String>, String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(20));
            Ok(Some("a".into()))
        }
        fn write(&self, _: &str, _: Option<&str>) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn the_system_is_asked_once_for_each_secret() {
        let asked = Arc::new(AtomicUsize::new(0));
        let keychain = Keychain::new(Box::new(Counted(asked.clone())), |_| None);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| assert_eq!(keychain.get(Secret::TwelveDataKey).unwrap().as_deref(), Some("a")));
            }
        });
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        keychain.set(Secret::TwelveDataKey, Some("b")).unwrap();
        assert_eq!(keychain.get(Secret::TwelveDataKey).unwrap().as_deref(), Some("b"));
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        keychain.get(Secret::WebhookUrl).unwrap();
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_locked_keychain_says_so() {
        let keychain = Keychain::new(Box::new(Locked), |_| None);
        assert_eq!(keychain.get(Secret::TwelveDataKey).unwrap_err().0, "keychain: locked");
        assert!(keychain.set(Secret::TwelveDataKey, Some("a")).is_err());
    }
}
