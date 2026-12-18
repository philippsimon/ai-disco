//! Language-model backends for the AI features (ADR-0005).
//!
//! Every AI feature sends the same shape of request: a system prompt, a
//! music catalogue and a user prompt, and wants a JSON answer that matches a
//! Rust type. This module hides which provider answers it:
//!
//! - Claude through the Anthropic API (API key, prompt caching),
//! - Gemini through Google's OpenAI-compatible endpoint (API key; the free
//!   tier is enough for a party),
//! - a local model through Ollama's HTTP API (no key, works offline).

use std::time::Duration;

use anthropic::types::beta::messages::BetaEffortLevel;
use anthropic::types::beta::messages::{
    BetaCacheControlEphemeral, BetaFallbacksParam, BetaMessageParam, BetaOutputConfig,
    BetaTextBlockParam, MessageCreateParams,
};
use anthropic::types::messages::Model;
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::ai::AiError;

/// The AI provider the DJ picked in the AI panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Provider {
    #[default]
    Claude,
    Gemini,
    Ollama,
}

impl Provider {
    pub fn label(self) -> &'static str {
        match self {
            Provider::Claude => "Claude",
            Provider::Gemini => "Gemini",
            Provider::Ollama => "Ollama",
        }
    }

    /// Whether the provider needs an API key.
    pub fn needs_key(self) -> bool {
        !matches!(self, Provider::Ollama)
    }
}

/// Default models; the DJ can change the Gemini and Ollama ones.
pub const CLAUDE_MODEL: Model = Model::ClaudeOpus5_5;
pub const DEFAULT_GEMINI_MODEL: &str = "gemini-3.8-flash";
pub const DEFAULT_OLLAMA_URL: &str = "http://localhost:11434";
pub const DEFAULT_OLLAMA_MODEL: &str = "qwen3.5:9b";
const GEMINI_BASE: &str = "https://generativelanguage.googleapis.com/v1beta/openai";

/// How hard the model should think.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    Low,
    Medium,
}

/// One structured-output request.
pub struct Prompt<'a> {
    pub system: &'a str,
    /// Large, stable part (the catalogue); cached where the provider can.
    pub catalogue: &'a str,
    pub user: &'a str,
    pub effort: Effort,
    pub max_tokens: u32,
}

/// A configured backend, ready to answer.
#[derive(Debug, Clone, PartialEq)]
pub enum Llm {
    Claude { key: String },
    Gemini { key: String, model: String },
    Ollama { url: String, model: String },
}

impl Llm {
    pub fn provider(&self) -> Provider {
        match self {
            Llm::Claude { .. } => Provider::Claude,
            Llm::Gemini { .. } => Provider::Gemini,
            Llm::Ollama { .. } => Provider::Ollama,
        }
    }

    /// Short "provider · model" text shown with a result.
    pub fn describe(&self) -> String {
        match self {
            Llm::Claude { .. } => format!("Claude · {}", model_name(&CLAUDE_MODEL)),
            Llm::Gemini { model, .. } => format!("Gemini · {model}"),
            Llm::Ollama { model, .. } => format!("Ollama · {model}"),
        }
    }

    /// Sends the prompt and parses the answer as `T`.
    pub async fn parse<T>(&self, p: &Prompt<'_>) -> Result<T, AiError>
    where
        T: DeserializeOwned + JsonSchema,
    {
        match self {
            Llm::Claude { key } => claude(key, p).await,
            Llm::Gemini { key, model } => {
                let text = gemini(key, model, p, &schema_for::<T>()).await?;
                from_json(&text)
            }
            Llm::Ollama { url, model } => {
                let text = ollama(url, model, p, &schema_for::<T>()).await?;
                from_json(&text)
            }
        }
    }
}

fn model_name(m: &Model) -> String {
    serde_json::to_value(m)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "Claude".into())
}

async fn claude<T>(key: &str, p: &Prompt<'_>) -> Result<T, AiError>
where
    T: DeserializeOwned + JsonSchema,
{
    let client = anthropic::Client::new(key).map_err(|e| AiError::Api(e.to_string()))?;
    let system = [
        BetaTextBlockParam::new(p.system),
        BetaTextBlockParam::new(p.catalogue).cache_control(BetaCacheControlEphemeral::new()),
    ];
    let effort = match p.effort {
        Effort::Low => BetaEffortLevel::Low,
        Effort::Medium => BetaEffortLevel::Medium,
    };
    let params = MessageCreateParams::new(
        CLAUDE_MODEL,
        [BetaMessageParam::user(p.user)],
        p.max_tokens.into(),
    )
    .system(system)
    .add_beta("server-side-fallback-2026-07-01")
    .fallbacks(BetaFallbacksParam::Default)
    .output_config(BetaOutputConfig::new().effort(effort));
    let reply = client
        .beta()
        .messages()
        .parse::<T>(params)
        .await
        .map_err(|e| AiError::Api(e.to_string()))?;
    reply
        .parsed_output
        .map_err(|e| AiError::Output(e.to_string()))
}

/// JSON schema of `T`, reduced to what every provider accepts.
pub fn schema_for<T: JsonSchema>() -> Value {
    let mut v = serde_json::to_value(schemars::schema_for!(T)).unwrap_or(Value::Null);
    let defs = match &mut v {
        Value::Object(map) => map
            .remove("$defs")
            .or_else(|| map.remove("definitions"))
            .unwrap_or(Value::Null),
        _ => Value::Null,
    };
    clean_schema(&mut v, &defs, 0);
    v
}

/// Cleans one schema node for Gemini's and Ollama's schema subsets:
/// drops `$schema`, schema `title`s and integer `format`s like `uint32`, and
/// inlines `$ref`s to `$defs` (our answer types are not recursive).
/// Keys of `properties` are field names, never keywords: a field called
/// `title` stays.
fn clean_schema(v: &mut Value, defs: &Value, depth: usize) {
    let Value::Object(map) = v else {
        return;
    };
    if let Some(name) = map
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|r| r.rsplit('/').next())
    {
        if let (Some(def), true) = (defs.get(name), depth < 16) {
            let mut def = def.clone();
            clean_schema(&mut def, defs, depth + 1);
            *v = def;
            return;
        }
    }
    map.remove("$schema");
    if map.get("title").is_some_and(Value::is_string) {
        map.remove("title");
    }
    if map
        .get("format")
        .and_then(Value::as_str)
        .is_some_and(|f| f.starts_with("int") || f.starts_with("uint"))
    {
        map.remove("format");
    }
    for (key, child) in map.iter_mut() {
        match key.as_str() {
            "properties" | "patternProperties" => {
                if let Value::Object(props) = child {
                    props
                        .values_mut()
                        .for_each(|p| clean_schema(p, defs, depth + 1));
                }
            }
            "items" | "additionalProperties" | "not" => clean_schema(child, defs, depth + 1),
            "anyOf" | "oneOf" | "allOf" | "prefixItems" => {
                if let Value::Array(list) = child {
                    list.iter_mut()
                        .for_each(|p| clean_schema(p, defs, depth + 1));
                }
            }
            _ => {}
        }
    }
}

/// Checks a schema against the rules Gemini enforces: every `required`
/// name is a property, and no `$ref`, `$defs` or `$schema` is left.
#[cfg(test)]
fn gemini_schema_problems(v: &Value, path: &str, out: &mut Vec<String>) {
    let Value::Object(map) = v else {
        return;
    };
    for k in ["$ref", "$defs", "definitions", "$schema"] {
        if map.contains_key(k) {
            out.push(format!("{path}: {k}"));
        }
    }
    let props = map.get("properties").and_then(Value::as_object);
    if let Some(req) = map.get("required").and_then(Value::as_array) {
        for r in req.iter().filter_map(Value::as_str) {
            if !props.is_some_and(|p| p.contains_key(r)) {
                out.push(format!("{path}: requires unspecified property '{r}'"));
            }
        }
    }
    if let Some(p) = props {
        for (k, child) in p {
            gemini_schema_problems(child, &format!("{path}.{k}"), out);
        }
    }
    if let Some(items) = map.get("items") {
        gemini_schema_problems(items, &format!("{path}[]"), out);
    }
}

/// Parses a model's text answer; tolerates code fences around the JSON.
pub fn from_json<T: DeserializeOwned>(text: &str) -> Result<T, AiError> {
    let t = text.trim();
    let t = t
        .strip_prefix("```json")
        .or_else(|| t.strip_prefix("```"))
        .map(|s| s.trim_end().trim_end_matches("```"))
        .unwrap_or(t);
    serde_json::from_str(t.trim()).map_err(|e| AiError::Output(e.to_string()))
}

fn http() -> Result<reqwest::Client, AiError> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        // Local models on a CPU can take minutes for a long playlist.
        .timeout(Duration::from_secs(15 * 60))
        .build()
        .map_err(|e| AiError::Api(e.to_string()))
}

/// Body for Gemini's OpenAI-compatible chat completions endpoint.
pub fn gemini_body(model: &str, p: &Prompt<'_>, schema: &Value) -> Value {
    json!({
        "model": model,
        "messages": [
            { "role": "system", "content": format!("{}\n\n{}", p.system, p.catalogue) },
            { "role": "user", "content": p.user },
        ],
        "reasoning_effort": match p.effort { Effort::Low => "low", Effort::Medium => "medium" },
        "max_completion_tokens": p.max_tokens,
        "response_format": {
            "type": "json_schema",
            "json_schema": { "name": "answer", "schema": schema },
        },
    })
}

async fn gemini(key: &str, model: &str, p: &Prompt<'_>, schema: &Value) -> Result<String, AiError> {
    let res = http()?
        .post(format!("{GEMINI_BASE}/chat/completions"))
        .bearer_auth(key)
        .json(&gemini_body(model, p, schema))
        .send()
        .await
        .map_err(|e| AiError::Api(format!("Gemini: {e}")))?;
    let status = res.status();
    let body: Value = res
        .json()
        .await
        .map_err(|e| AiError::Api(format!("Gemini: {e}")))?;
    if !status.is_success() {
        return Err(AiError::Api(format!(
            "Gemini {status}: {}",
            error_text(&body)
        )));
    }
    body.pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| AiError::Output("Gemini sent no text".into()))
}

fn error_text(body: &Value) -> String {
    // Gemini's OpenAI layer answers with a list or an object.
    let e = body.get(0).unwrap_or(body);
    e.pointer("/error/message")
        .or_else(|| e.get("error"))
        .map(|m| {
            m.as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| m.to_string())
        })
        .unwrap_or_else(|| body.to_string())
}

/// Context window for Ollama: big enough for the prompt and the answer.
/// Ollama's default is small and would silently cut the catalogue.
pub fn ollama_context(p: &Prompt<'_>) -> u32 {
    let chars = p.system.len() + p.catalogue.len() + p.user.len();
    let tokens = (chars / 3) as u32 + p.max_tokens;
    tokens.clamp(8_192, 65_536).next_multiple_of(1024)
}

/// Body for Ollama's native chat API.
pub fn ollama_body(model: &str, p: &Prompt<'_>, schema: &Value, think: bool) -> Value {
    json!({
        "model": model,
        "messages": [
            { "role": "system", "content": format!("{}\n\n{}", p.system, p.catalogue) },
            { "role": "user", "content": p.user },
        ],
        "format": schema,
        "stream": false,
        // Thinking makes small local models much slower and rarely helps
        // picking songs from a list.
        "think": think,
        "options": { "num_ctx": ollama_context(p), "temperature": 0.4 },
    })
}

async fn ollama(url: &str, model: &str, p: &Prompt<'_>, schema: &Value) -> Result<String, AiError> {
    let client = http()?;
    let endpoint = format!("{}/api/chat", url.trim_end_matches('/'));
    let mut think = false;
    loop {
        let res = client
            .post(&endpoint)
            .json(&ollama_body(model, p, schema, think))
            .send()
            .await
            .map_err(|e| {
                AiError::Api(format!(
                    "Ollama is not reachable at {url}. Is it installed and running? ({e})"
                ))
            })?;
        let status = res.status();
        let body: Value = res
            .json()
            .await
            .map_err(|e| AiError::Api(format!("Ollama: {e}")))?;
        if status.is_success() {
            return body
                .pointer("/message/content")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| AiError::Output("Ollama sent no text".into()));
        }
        let msg = error_text(&body);
        // Some models cannot switch thinking off; ask again with it on.
        if !think && msg.contains("think") {
            think = true;
            continue;
        }
        if status == reqwest::StatusCode::NOT_FOUND {
            return Err(AiError::Api(format!(
                "Ollama has no model \"{model}\". Install it with: ollama pull {model}"
            )));
        }
        return Err(AiError::Api(format!("Ollama {status}: {msg}")));
    }
}

/// Models installed in Ollama, for the model picker.
pub async fn ollama_models(url: &str) -> Result<Vec<String>, AiError> {
    #[derive(Deserialize)]
    struct Tags {
        models: Vec<Tag>,
    }
    #[derive(Deserialize)]
    struct Tag {
        name: String,
    }
    let tags: Tags = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| AiError::Api(e.to_string()))?
        .get(format!("{}/api/tags", url.trim_end_matches('/')))
        .send()
        .await
        .map_err(|e| AiError::Api(format!("Ollama is not reachable at {url} ({e})")))?
        .json()
        .await
        .map_err(|e| AiError::Api(format!("Ollama: {e}")))?;
    let mut names: Vec<String> = tags.models.into_iter().map(|t| t.name).collect();
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize, JsonSchema)]
    #[allow(dead_code)]
    struct Answer {
        /// A number.
        number: u32,
        names: Vec<String>,
    }

    fn prompt() -> Prompt<'static> {
        Prompt {
            system: "sys",
            catalogue: "cat",
            user: "user",
            effort: Effort::Low,
            max_tokens: 1000,
        }
    }

    #[test]
    fn schema_drops_unsupported_keywords() {
        let s = schema_for::<Answer>();
        let text = s.to_string();
        assert!(!text.contains("$schema"), "{text}");
        assert!(!text.contains("uint32"), "{text}");
        assert!(!text.contains("\"title\""), "{text}");
        assert_eq!(s["properties"]["number"]["type"], "integer");
        assert_eq!(s["properties"]["number"]["description"], "A number.");
    }

    /// Regression: the playlist has a field called `title`, which the
    /// cleaner removed while `required` still listed it (Gemini 400).
    #[test]
    fn answer_schemas_follow_gemini_rules() {
        for (name, schema) in [
            (
                "PlannedPlaylist",
                schema_for::<crate::ai::PlannedPlaylist>(),
            ),
            ("WishJudgement", schema_for::<crate::ai::WishJudgement>()),
            ("Answer", schema_for::<Answer>()),
        ] {
            let mut problems = Vec::new();
            gemini_schema_problems(&schema, name, &mut problems);
            assert!(problems.is_empty(), "{problems:?}\n{schema:#}");
        }
        let s = schema_for::<crate::ai::PlannedPlaylist>();
        assert_eq!(s["properties"]["title"]["type"], "string");
        assert_eq!(s["properties"]["tracks"]["items"]["type"], "object");
        assert_eq!(
            s["properties"]["tracks"]["items"]["properties"]["number"]["type"],
            "integer"
        );
    }

    #[test]
    fn answers_parse_with_and_without_fences() {
        let a: Answer = from_json("```json\n{\"number\": 3, \"names\": []}\n```").unwrap();
        assert_eq!(a.number, 3);
        let a: Answer = from_json(" {\"number\": 4, \"names\": [\"x\"]} ").unwrap();
        assert_eq!(a.names, ["x"]);
        assert!(matches!(
            from_json::<Answer>("nope"),
            Err(AiError::Output(_))
        ));
    }

    #[test]
    fn gemini_request_uses_json_schema() {
        let b = gemini_body("gemini-x", &prompt(), &json!({"type": "object"}));
        assert_eq!(b["model"], "gemini-x");
        assert_eq!(b["messages"][0]["content"], "sys\n\ncat");
        assert_eq!(b["messages"][1]["content"], "user");
        assert_eq!(b["response_format"]["type"], "json_schema");
        assert_eq!(
            b["response_format"]["json_schema"]["schema"]["type"],
            "object"
        );
        assert_eq!(b["reasoning_effort"], "low");
    }

    #[test]
    fn ollama_request_sets_format_and_context() {
        let b = ollama_body("qwen", &prompt(), &json!({"type": "object"}), false);
        assert_eq!(b["format"]["type"], "object");
        assert_eq!(b["stream"], false);
        assert_eq!(b["think"], false);
        assert_eq!(b["options"]["num_ctx"], 8192);
        let long = "x".repeat(300_000);
        let p = Prompt {
            catalogue: &long,
            ..prompt()
        };
        assert_eq!(ollama_context(&p), 65_536);
    }

    #[test]
    fn errors_are_read_from_list_or_object() {
        assert_eq!(
            error_text(&json!([{"error": {"message": "quota"}}])),
            "quota"
        );
        assert_eq!(error_text(&json!({"error": "no model"})), "no model");
    }

    /// Talks to a fake Ollama server: model list and a structured answer.
    #[tokio::test]
    async fn ollama_round_trip_against_fake_server() {
        use axum::routing::{get, post};
        use axum::Json;
        let app = axum::Router::new()
            .route(
                "/api/tags",
                get(|| async { Json(json!({"models": [{"name": "b:1"}, {"name": "a:2"}]})) }),
            )
            .route(
                "/api/chat",
                post(|Json(body): Json<Value>| async move {
                    assert_eq!(body["model"], "a:2");
                    assert!(body["format"].is_object());
                    Json(json!({"message": {"content": "{\"number\": 7, \"names\": []}"}}))
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        assert_eq!(ollama_models(&url).await.unwrap(), ["a:2", "b:1"]);
        let llm = Llm::Ollama {
            url: url.clone(),
            model: "a:2".into(),
        };
        let a: Answer = llm.parse(&prompt()).await.unwrap();
        assert_eq!(a.number, 7);
    }

    #[tokio::test]
    async fn missing_ollama_gives_a_helpful_error() {
        let llm = Llm::Ollama {
            url: "http://127.0.0.1:9".into(),
            model: "m".into(),
        };
        let e = llm.parse::<Answer>(&prompt()).await.unwrap_err();
        assert!(e.to_string().contains("not reachable"), "{e}");
    }
}
