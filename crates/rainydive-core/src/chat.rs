//! RAINY Dual-Brain Mongolian Conversational AI Engine.
//!
//! Supports:
//! 1. Cloud AI API (OpenAI-compatible /v1/chat/completions): OpenAI, Groq, Gemini, or Custom.
//!    API key is stored exclusively via DPAPI-encrypted SecretStore ("ai_chat_api_key").
//! 2. Offline Ollama (http://127.0.0.1:11434 /api/chat and /api/tags auto-detection).
//! 3. Routing modes: Auto (Cloud -> Ollama -> local Mongolian fallback), CloudOnly, OllamaOnly.

use std::time::Duration;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MAX_CHAT_TURNS: usize = 12;

pub const RAINY_SYSTEM_PROMPT_MN: &str = "Чи бол RAINY STUDIO-ийн бүтээсэн RAINY нэртэй монгол ухаалаг дуут туслах. Хэрэглэгчтэй дотно, ойлгомжтой, цэвэр монгол кириллээр ярилц. Хариултаа ярианы хэлэнд тохиромжтой 1-3 богино өгүүлбэрээр өг. Markdown тэмдэгт (*, #, `, жагсаалтын цэг) бүү ашигла.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AiBrainMode {
    #[default]
    Auto,
    CloudOnly,
    OllamaOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum CloudAiPreset {
    OpenAi,
    #[default]
    Groq,
    Gemini,
    Custom,
}

impl CloudAiPreset {
    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Groq => "https://api.groq.com/openai/v1",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
            Self::Custom => "https://api.openai.com/v1",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::OpenAi => "gpt-4o-mini",
            Self::Groq => "llama-3.3-70b-versatile",
            Self::Gemini => "gemini-2.5-flash",
            Self::Custom => "gpt-4o-mini",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::OpenAi => "OpenAI",
            Self::Groq => "Groq",
            Self::Gemini => "Google Gemini",
            Self::Custom => "Custom OpenAI API",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiBrainConfig {
    pub mode: AiBrainMode,
    pub cloud_preset: CloudAiPreset,
    pub cloud_base_url: String,
    pub cloud_model: String,
    pub ollama_url: String,
    pub ollama_model: String,
    pub auto_listen: bool,
}

impl Default for AiBrainConfig {
    fn default() -> Self {
        Self {
            mode: AiBrainMode::Auto,
            cloud_preset: CloudAiPreset::Groq,
            cloud_base_url: CloudAiPreset::Groq.default_base_url().to_string(),
            cloud_model: CloudAiPreset::Groq.default_model().to_string(),
            ollama_url: "http://127.0.0.1:11434".to_string(),
            ollama_model: "qwen2.5:7b".to_string(),
            auto_listen: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiBrainStatus {
    pub mode: AiBrainMode,
    pub cloud_preset: CloudAiPreset,
    pub cloud_base_url: String,
    pub cloud_model: String,
    pub has_cloud_key: bool,
    pub ollama_url: String,
    pub ollama_model: String,
    pub ollama_online: bool,
    pub ollama_models: Vec<String>,
    pub auto_listen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: String,
    pub text: String,
    pub provider: Option<String>,
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatReply {
    pub user_message: ChatMessage,
    pub assistant_message: ChatMessage,
    pub provider: String,
    pub used_fallback: bool,
    pub executed_action: bool,
}

/// Multi-turn conversation ring buffer keeping up to MAX_CHAT_TURNS user+assistant pairs.
#[derive(Debug, Clone, Default)]
pub struct ConversationHistory {
    messages: Vec<ChatMessage>,
}

impl ConversationHistory {
    pub fn new() -> Self {
        Self {
            messages: Vec::new(),
        }
    }

    pub fn messages(&self) -> &[ChatMessage] {
        &self.messages
    }

    pub fn clear(&mut self) {
        self.messages.clear();
    }

    pub fn push_user(&mut self, text: &str) -> ChatMessage {
        let msg = ChatMessage {
            id: Uuid::new_v4().to_string(),
            role: "user".to_string(),
            text: text.trim().to_string(),
            provider: None,
            timestamp: Utc::now().to_rfc3339(),
        };
        self.messages.push(msg.clone());
        self.trim();
        msg
    }

    pub fn push_assistant(&mut self, text: &str, provider: &str) -> ChatMessage {
        let msg = ChatMessage {
            id: Uuid::new_v4().to_string(),
            role: "assistant".to_string(),
            text: text.trim().to_string(),
            provider: Some(provider.to_string()),
            timestamp: Utc::now().to_rfc3339(),
        };
        self.messages.push(msg.clone());
        self.trim();
        msg
    }

    fn trim(&mut self) {
        let max_msgs = MAX_CHAT_TURNS * 2;
        if self.messages.len() > max_msgs {
            let drain = self.messages.len() - max_msgs;
            self.messages.drain(0..drain);
        }
    }
}

/// Strip markdown formatting so RAINY Хоолой reads responses smoothly and naturally.
pub fn sanitize_for_speech(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for line in raw.lines() {
        let trimmed = line
            .trim()
            .trim_start_matches('#')
            .trim_start_matches('-')
            .trim_start_matches('•')
            .trim_start_matches('*')
            .trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        for ch in trimmed.chars() {
            if !matches!(ch, '*' | '`' | '_' | '~') {
                out.push(ch);
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn http_agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .build()
        .into()
}

/// Parse Ollama `/api/tags` JSON into installed model names.
pub fn parse_ollama_tags(val: &serde_json::Value) -> Vec<String> {
    val.get("models")
        .and_then(|m| m.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("name").and_then(|n| n.as_str()).map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// Probe local Ollama server `/api/tags` and return installed model names.
pub fn list_ollama_models(ollama_url: &str) -> Result<Vec<String>, String> {
    let base = ollama_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("Ollama хаяг хоосон байна".into());
    }
    let agent = http_agent(3);
    let mut resp = agent
        .get(&format!("{base}/api/tags"))
        .call()
        .map_err(|e| format!("Ollama холбогдож чадсангүй: {e}"))?;
    let val: serde_json::Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("Ollama хариу буруу байна: {e}"))?;
    Ok(parse_ollama_tags(&val))
}

/// Parse OpenAI-compatible `/chat/completions` JSON response.
pub fn parse_openai_chat_reply(val: &serde_json::Value) -> Result<String, String> {
    let content = val
        .get("choices")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|t| t.as_str())
        .ok_or_else(|| "Cloud AI хариу хоосон байна".to_string())?;
    let clean = sanitize_for_speech(content);
    if clean.is_empty() {
        Err("Cloud AI хариу хоосон байна".into())
    } else {
        Ok(clean)
    }
}

/// Call an OpenAI-compatible Cloud AI `/chat/completions` endpoint.
pub fn call_cloud_chat(
    base_url: &str,
    model: &str,
    api_key: &str,
    history: &[ChatMessage],
    user_text: &str,
) -> Result<String, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("Cloud AI API түлхүүр тохируулагдаагүй байна".into());
    }
    let base = base_url.trim().trim_end_matches('/');
    let endpoint = if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    };

    let mut msgs = Vec::with_capacity(history.len() + 2);
    msgs.push(serde_json::json!({ "role": "system", "content": RAINY_SYSTEM_PROMPT_MN }));
    for m in history {
        msgs.push(serde_json::json!({ "role": m.role, "content": m.text }));
    }
    msgs.push(serde_json::json!({ "role": "user", "content": user_text.trim() }));

    let payload = serde_json::json!({
        "model": model.trim(),
        "messages": msgs,
        "temperature": 0.6,
        "max_tokens": 300,
    });

    let agent = http_agent(25);
    let mut resp = agent
        .post(&endpoint)
        .header("Authorization", &format!("Bearer {key}"))
        .header("Content-Type", "application/json")
        .send_json(payload)
        .map_err(|e| format!("Cloud AI холболт амжилтгүй: {e}"))?;

    let val: serde_json::Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("Cloud AI JSON алдаа: {e}"))?;
    parse_openai_chat_reply(&val)
}

/// Call local Offline Ollama `/api/chat` (`stream: false`).
pub fn call_ollama_chat(
    ollama_url: &str,
    model: &str,
    history: &[ChatMessage],
    user_text: &str,
) -> Result<String, String> {
    let base = ollama_url.trim().trim_end_matches('/');
    let mut msgs = Vec::with_capacity(history.len() + 2);
    msgs.push(serde_json::json!({ "role": "system", "content": RAINY_SYSTEM_PROMPT_MN }));
    for m in history {
        msgs.push(serde_json::json!({ "role": m.role, "content": m.text }));
    }
    msgs.push(serde_json::json!({ "role": "user", "content": user_text.trim() }));

    let payload = serde_json::json!({
        "model": model.trim(),
        "messages": msgs,
        "stream": false,
    });

    let agent = http_agent(45);
    let mut resp = agent
        .post(&format!("{base}/api/chat"))
        .header("Content-Type", "application/json")
        .send_json(payload)
        .map_err(|e| format!("Офлайн Ollama холболт амжилтгүй: {e}"))?;

    let val: serde_json::Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("Ollama JSON алдаа: {e}"))?;

    let content = val
        .get("message")
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .ok_or_else(|| "Ollama хариу хоосон байна".to_string())?;
    let clean = sanitize_for_speech(content);
    if clean.is_empty() {
        Err("Ollama хариу хоосон байна".into())
    } else {
        Ok(clean)
    }
}

/// Built-in graceful Mongolian offline reply when neither Cloud AI nor Ollama is configured.
pub fn local_mongolian_fallback(user_text: &str) -> String {
    let norm = user_text.trim().to_lowercase();
    if norm.contains("сайн байна уу") || norm.contains("сайн уу") || norm.contains("мэнд") {
        return "Сайн байна уу! Би RAINY байна. Танд өнөөдөр юугаар туслах вэ?".to_string();
    }
    if norm.contains("хэн бэ") || norm.contains("нэр чинь") || norm.contains("танилц") {
        return "Би RAINY STUDIO-ийн бүтээсэн RAINY монгол дуут туслах байна. Компьютерийн команд гүйцэтгэж, тантай монголоор ярилцаж чадна.".to_string();
    }
    if norm.contains("юу хийж чадах") || norm.contains("тусламж") {
        return "Би тооны машин бодож, тэмдэглэл бичиж, Google болон YouTube дээр хайж, дуу болон цонх удирдаж, мөн AI тархиар тантай чөлөөтэй ярилцаж чадна.".to_string();
    }
    if norm.contains("баярлалаа") || norm.contains("гялайлаа") {
        return "Зүгээр ээ, дахин тусламж хэрэгтэй бол хэлээрэй!".to_string();
    }
    "Чөлөөтэй ярилцахын тулд Тохиргооны RAINY AI Тархи хэсэгт Cloud AI API түлхүүр эсвэл офлайн Ollama загвараа холбоно уу.".to_string()
}

/// Route a conversational turn according to `AiBrainConfig.mode`.
pub fn generate_brain_reply(
    config: &AiBrainConfig,
    cloud_api_key: Option<&str>,
    history: &[ChatMessage],
    user_text: &str,
) -> (String, String, bool) {
    let has_key = cloud_api_key.map(|k| !k.trim().is_empty()).unwrap_or(false);
    match config.mode {
        AiBrainMode::CloudOnly => {
            if let Some(key) = cloud_api_key.filter(|k| !k.trim().is_empty()) {
                match call_cloud_chat(&config.cloud_base_url, &config.cloud_model, key, history, user_text) {
                    Ok(reply) => return (reply, format!("Cloud AI ({})", config.cloud_preset.label()), false),
                    Err(err) => return (format!("Cloud AI хариу өгч чадсангүй: {err}"), "Алдаа".into(), true),
                }
            }
            (
                "Cloud AI түлхүүр тохируулагдаагүй байна. Тохиргооны RAINY AI Тархи хэсэгт API түлхүүрээ оруулна уу.".into(),
                "Офлайн нөөц".into(),
                true,
            )
        }
        AiBrainMode::OllamaOnly => {
            match call_ollama_chat(&config.ollama_url, &config.ollama_model, history, user_text) {
                Ok(reply) => (reply, format!("Ollama ({})", config.ollama_model), false),
                Err(_) => (
                    "Офлайн Ollama сервер олдсонгүй. Ollama-г асаагаад Тохиргооноос загвараа сонгоно уу.".into(),
                    "Офлайн нөөц".into(),
                    true,
                ),
            }
        }
        AiBrainMode::Auto => {
            if has_key {
                if let Some(key) = cloud_api_key {
                    if let Ok(reply) = call_cloud_chat(
                        &config.cloud_base_url,
                        &config.cloud_model,
                        key,
                        history,
                        user_text,
                    ) {
                        return (reply, format!("Cloud AI ({})", config.cloud_preset.label()), false);
                    }
                }
            }
            if let Ok(reply) = call_ollama_chat(&config.ollama_url, &config.ollama_model, history, user_text) {
                return (reply, format!("Ollama ({})", config.ollama_model), false);
            }
            (local_mongolian_fallback(user_text), "RAINY Офлайн".into(), true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_caps_history_at_max_turns() {
        let mut h = ConversationHistory::new();
        for i in 0..20 {
            h.push_user(&format!("user {i}"));
            h.push_assistant(&format!("bot {i}"), "test");
        }
        assert_eq!(h.messages().len(), MAX_CHAT_TURNS * 2);
        assert_eq!(h.messages().first().unwrap().text, "user 8");
        h.clear();
        assert!(h.messages().is_empty());
    }

    #[test]
    fn sanitizes_markdown_for_natural_speech() {
        let raw = "## Сайн байна уу!
- **Өнөөдөр** сайхан өдөр байна.
* `RAINY` бэлэн.";
        assert_eq!(sanitize_for_speech(raw), "Сайн байна уу! Өнөөдөр сайхан өдөр байна. RAINY бэлэн.");
    }

    #[test]
    fn parses_ollama_tags_and_openai_chat_json() {
        let tags = serde_json::json!({
            "models": [{ "name": "qwen2.5:7b" }, { "name": "llama3.2:latest" }]
        });
        assert_eq!(parse_ollama_tags(&tags), vec!["qwen2.5:7b", "llama3.2:latest"]);

        let openai = serde_json::json!({
            "choices": [{ "message": { "content": "**Сайн байна уу!** Би RAINY байна." } }]
        });
        assert_eq!(parse_openai_chat_reply(&openai).unwrap(), "Сайн байна уу! Би RAINY байна.");
    }

    #[test]
    fn local_fallback_handles_mongolian_greetings() {
        let r = local_mongolian_fallback("Сайн байна уу");
        assert!(r.contains("RAINY"));
    }
}
