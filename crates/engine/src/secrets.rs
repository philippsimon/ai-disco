//! API keys live in the OS keychain (AGENTS.md), or come from environment
//! variables (`ANTHROPIC_API_KEY`, `GEMINI_API_KEY`).

use crate::llm::Provider;

const SERVICE: &str = "ai-disco";

fn account(p: Provider) -> Option<&'static str> {
    match p {
        Provider::Claude => Some("anthropic-api-key"),
        Provider::Gemini => Some("gemini-api-key"),
        Provider::Ollama => None,
    }
}

fn env_vars(p: Provider) -> &'static [&'static str] {
    match p {
        Provider::Claude => &["ANTHROPIC_API_KEY"],
        Provider::Gemini => &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
        Provider::Ollama => &[],
    }
}

fn entry(p: Provider) -> Result<keyring::Entry, String> {
    let user = account(p).ok_or_else(|| format!("{} needs no API key", p.label()))?;
    keyring::Entry::new(SERVICE, user).map_err(|e| e.to_string())
}

/// The provider's API key: environment first, then the keychain.
pub fn api_key(p: Provider) -> Option<String> {
    for var in env_vars(p) {
        if let Ok(k) = std::env::var(var) {
            if !k.trim().is_empty() {
                return Some(k);
            }
        }
    }
    entry(p).ok()?.get_password().ok()
}

/// Saves the key in the OS keychain; an empty key deletes it.
pub fn set_api_key(p: Provider, key: &str) -> Result<(), String> {
    let e = entry(p)?;
    if key.trim().is_empty() {
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(err.to_string()),
        }
    } else {
        e.set_password(key.trim()).map_err(|e| e.to_string())
    }
}

/// The Claude API key (see [`api_key`]).
pub fn anthropic_api_key() -> Option<String> {
    api_key(Provider::Claude)
}

/// Saves the Claude API key (see [`set_api_key`]).
pub fn set_anthropic_api_key(key: &str) -> Result<(), String> {
    set_api_key(Provider::Claude, key)
}

fn hue_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, "hue-bridge").map_err(|e| e.to_string())
}

/// The keys of the paired Hue Bridge, if any.
pub fn hue_keys() -> Option<crate::lights::hue::HueKeys> {
    let json = hue_entry().ok()?.get_password().ok()?;
    serde_json::from_str(&json).ok()
}

/// Saves the Hue Bridge keys in the OS keychain.
pub fn set_hue_keys(keys: &crate::lights::hue::HueKeys) -> Result<(), String> {
    let json = serde_json::to_string(keys).map_err(|e| e.to_string())?;
    hue_entry()?.set_password(&json).map_err(|e| e.to_string())
}

fn youtube_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, "youtube-api-key").map_err(|e| e.to_string())
}

/// YouTube Data API key for guest song search: `YOUTUBE_API_KEY`, then the
/// keychain.
pub fn youtube_api_key() -> Option<String> {
    if let Ok(k) = std::env::var("YOUTUBE_API_KEY") {
        if !k.trim().is_empty() {
            return Some(k);
        }
    }
    youtube_entry().ok()?.get_password().ok()
}

/// Saves the YouTube Data API key; an empty key deletes it.
pub fn set_youtube_api_key(key: &str) -> Result<(), String> {
    let e = youtube_entry()?;
    if key.trim().is_empty() {
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(err.to_string()),
        }
    } else {
        e.set_password(key.trim()).map_err(|e| e.to_string())
    }
}
