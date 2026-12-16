//! API key storage. The GNOME keyring implementation lives in the desktop
//! binary. Tests use [`MemoryStore`].

use std::collections::HashMap;

pub const SERVICE: &str = "ai.freefall.app";
pub const GEMINI_ACCOUNT: &str = "GEMINI_API_KEY";

pub trait SecretStore {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, String>;
    fn set(&mut self, service: &str, account: &str, secret: &str) -> Result<(), String>;
}

/// In-memory stand-in. Not used for the real key.
#[derive(Debug, Default)]
pub struct MemoryStore {
    items: HashMap<(String, String), String>,
}

impl SecretStore for MemoryStore {
    fn get(&self, service: &str, account: &str) -> Result<Option<String>, String> {
        Ok(self.items.get(&(service.to_string(), account.to_string())).cloned())
    }

    fn set(&mut self, service: &str, account: &str, secret: &str) -> Result<(), String> {
        let secret = secret.trim();
        if secret.is_empty() {
            return Err("The key is empty.".into());
        }
        self.items
            .insert((service.to_string(), account.to_string()), secret.to_string());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_round_trip_refuses_a_blank_key() {
        let mut store = MemoryStore::default();
        assert!(store.set(SERVICE, GEMINI_ACCOUNT, "  ").is_err());
        store.set(SERVICE, GEMINI_ACCOUNT, " abc ").unwrap();
        assert_eq!(store.get(SERVICE, GEMINI_ACCOUNT).unwrap().as_deref(), Some("abc"));
    }
}
