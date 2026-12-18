//! API keys live in the OS keychain (AGENTS.md), or come from the
//! `ANTHROPIC_API_KEY` environment variable.

const SERVICE: &str = "ai-disco";
const ANTHROPIC_USER: &str = "anthropic-api-key";

fn entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, ANTHROPIC_USER).map_err(|e| e.to_string())
}

/// The Claude API key: environment first, then the keychain.
pub fn anthropic_api_key() -> Option<String> {
    if let Ok(k) = std::env::var("ANTHROPIC_API_KEY") {
        if !k.trim().is_empty() {
            return Some(k);
        }
    }
    entry().ok()?.get_password().ok()
}

/// Saves the key in the OS keychain; an empty key deletes it.
pub fn set_anthropic_api_key(key: &str) -> Result<(), String> {
    let e = entry()?;
    if key.trim().is_empty() {
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(err.to_string()),
        }
    } else {
        e.set_password(key.trim()).map_err(|e| e.to_string())
    }
}
