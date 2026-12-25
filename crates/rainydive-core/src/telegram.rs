//! Telegram Bot API bridge for remote-controlling RAINYDIVE from a phone.
//!
//! Security model:
//! - Bot token is stored exclusively via DPAPI-encrypted SecretStore ("telegram_bot_token"),
//!   never in plaintext settings JSON.
//! - If `allowed_chat_id` is None, the first `/start` or text message auto-pairs that
//!   owner's chat ID and persists it so strangers cannot control the user's PC.

use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelegramBotInfo {
    pub id: i64,
    pub username: String,
    pub first_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelegramUpdate {
    pub update_id: i64,
    pub chat_id: i64,
    pub from_username: Option<String>,
    pub text: Option<String>,
    pub is_voice: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TelegramStatus {
    pub enabled: bool,
    pub running: bool,
    pub connected: bool,
    pub has_token: bool,
    pub bot_username: Option<String>,
    pub paired_chat_id: Option<i64>,
    pub last_error: Option<String>,
    pub messages_handled: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthDecision {
    Authorized,
    Paired(i64),
    Rejected,
}

/// Decide whether an incoming Telegram chat_id is allowed to execute commands.
pub fn authorize_or_pair(allowed_chat_id: Option<i64>, incoming_chat_id: i64) -> AuthDecision {
    match allowed_chat_id {
        Some(allowed) if allowed == incoming_chat_id => AuthDecision::Authorized,
        Some(_) => AuthDecision::Rejected,
        None => AuthDecision::Paired(incoming_chat_id),
    }
}

fn api_url(token: &str, method: &str) -> String {
    format!("https://api.telegram.org/bot{}/{}", token.trim(), method)
}

fn http_agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .build()
        .into()
}

/// Verify a Telegram bot token via `getMe` and return bot metadata.
pub fn verify_bot_token(token: &str) -> Result<TelegramBotInfo, String> {
    let clean = token.trim();
    if clean.is_empty() || !clean.contains(':') {
        return Err("Telegram Bot токен буруу форматтай байна (жишээ: 123456:ABC...).".into());
    }
    let agent = http_agent(12);
    let mut resp = agent
        .get(&api_url(clean, "getMe"))
        .call()
        .map_err(|e| format!("Telegram getMe холболт амжилтгүй: {e}"))?;
    let val: serde_json::Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("Telegram хариу уншиж чадсангүй: {e}"))?;

    if !val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
        let desc = val
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("Тодорхойгүй алдаа");
        return Err(format!("Telegram токен хүчингүй: {desc}"));
    }

    let r = val.get("result").ok_or("Telegram result хоосон")?;
    Ok(TelegramBotInfo {
        id: r.get("id").and_then(|v| v.as_i64()).unwrap_or(0),
        username: r
            .get("username")
            .and_then(|v| v.as_str())
            .unwrap_or("rainydive_bot")
            .to_string(),
        first_name: r
            .get("first_name")
            .and_then(|v| v.as_str())
            .unwrap_or("Rainydive")
            .to_string(),
    })
}

/// Parse a Telegram `getUpdates` JSON response into typed updates.
pub fn parse_updates_json(val: &serde_json::Value) -> Result<Vec<TelegramUpdate>, String> {
    if !val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
        let desc = val
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("getUpdates failed");
        return Err(desc.to_string());
    }
    let mut out = Vec::new();
    if let Some(arr) = val.get("result").and_then(|v| v.as_array()) {
        for item in arr {
            let Some(update_id) = item.get("update_id").and_then(|v| v.as_i64()) else {
                continue;
            };
            let Some(msg) = item.get("message") else {
                continue;
            };
            let Some(chat_id) = msg.get("chat").and_then(|c| c.get("id")).and_then(|v| v.as_i64())
            else {
                continue;
            };
            let from_username = msg
                .get("from")
                .and_then(|f| f.get("username"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let text = msg
                .get("text")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let is_voice = msg.get("voice").is_some() || msg.get("audio").is_some();
            out.push(TelegramUpdate {
                update_id,
                chat_id,
                from_username,
                text,
                is_voice,
            });
        }
    }
    Ok(out)
}

/// Long-poll Telegram `getUpdates` for incoming commands.
pub fn get_updates(token: &str, offset: i64, timeout_secs: u64) -> Result<Vec<TelegramUpdate>, String> {
    let agent = http_agent(timeout_secs + 10);
    let url = format!(
        "{}?timeout={}&offset={}&allowed_updates=%5B%22message%22%5D",
        api_url(token, "getUpdates"),
        timeout_secs,
        offset
    );
    let mut resp = agent
        .get(&url)
        .call()
        .map_err(|e| format!("Telegram getUpdates алдаа: {e}"))?;
    let val: serde_json::Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("Telegram JSON алдаа: {e}"))?;
    parse_updates_json(&val)
}

/// Send a plain text reply back to a Telegram chat.
pub fn send_message(token: &str, chat_id: i64, text: &str) -> Result<(), String> {
    let agent = http_agent(12);
    let payload = serde_json::json!({
        "chat_id": chat_id,
        "text": text.chars().take(4000).collect::<String>(),
    });
    let mut resp = agent
        .post(&api_url(token, "sendMessage"))
        .send_json(payload)
        .map_err(|e| format!("Telegram sendMessage алдаа: {e}"))?;
    let val: serde_json::Value = resp
        .body_mut()
        .read_json()
        .map_err(|e| format!("Telegram sendMessage хариу алдаа: {e}"))?;
    if !val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
        let desc = val
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("sendMessage failed");
        return Err(desc.to_string());
    }
    Ok(())
}

/// Format the Mongolian help message for Telegram users.
pub fn telegram_help_text() -> &'static str {
    "RAINYDIVE Алсын удирдлага (v2.1.0)

Жишээ командууд:
• Тооны машин нээгээд 25+75 бод
• Тэмдэглэл нээгээд Сайн байна уу бич
• Дуу чангал / Дуу багасга
• Цонх зүүн наа / Цонх баруун наа
• /status — Аппын төлөв шалгах
• /help — Тусламж"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_pairs_owner_and_rejects_strangers() {
        assert_eq!(authorize_or_pair(None, 12345), AuthDecision::Paired(12345));
        assert_eq!(authorize_or_pair(Some(12345), 12345), AuthDecision::Authorized);
        assert_eq!(authorize_or_pair(Some(12345), 99999), AuthDecision::Rejected);
    }

    #[test]
    fn parses_telegram_updates_json() {
        let payload = serde_json::json!({
            "ok": true,
            "result": [
                {
                    "update_id": 1001,
                    "message": {
                        "chat": { "id": 555666 },
                        "from": { "username": "boroo" },
                        "text": "Тооны машин нээгээд 25+75 бод"
                    }
                },
                {
                    "update_id": 1002,
                    "message": {
                        "chat": { "id": 555666 },
                        "voice": { "file_id": "abc" }
                    }
                }
            ]
        });
        let updates = parse_updates_json(&payload).unwrap();
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[0].chat_id, 555666);
        assert_eq!(updates[0].text.as_deref(), Some("Тооны машин нээгээд 25+75 бод"));
        assert!(!updates[0].is_voice);
        assert!(updates[1].is_voice);
    }

    #[test]
    fn rejects_empty_or_malformed_tokens_without_network() {
        assert!(verify_bot_token("").is_err());
        assert!(verify_bot_token("not-a-token").is_err());
    }
}
