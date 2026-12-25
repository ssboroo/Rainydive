use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::secret::{protect_bytes, unprotect_bytes};

pub const DEFAULT_LICENSE_SERVER_URL: &str =
    "https://rainydive-license-api.ssboroostore.workers.dev";

/// Ed25519 public key (32 bytes, hex) matching the deployed Cloudflare Worker signer.
pub const EMBEDDED_PUBLIC_KEY_HEX: &str =
    "016800ad1238406672202b64ae5f06820dc9002ce4c262d77d8777ab4668d071";

/// Strictly 3 days (72 hours) free trial.
pub const TRIAL_DURATION_SECONDS: i64 = 72 * 3600;

/// 14 days offline grace for valid signed licenses.
pub const OFFLINE_GRACE_SECONDS: i64 = 14 * 24 * 3600;

/// Reject local grace if the system clock rolls back more than 1 hour.
pub const CLOCK_ROLLBACK_TOLERANCE_SECONDS: i64 = 3600;

pub const EXPIRED_BLOCK_MESSAGE_MN: &str =
    "3 хоногийн туршилтын хугацаа дууссан тул лицензийн түлхүүр оруулна уу.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenseAccessState {
    Trial,
    Active,
    Expired,
    Revoked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedLicensePayload {
    pub version: u32,
    pub status: LicenseAccessState,
    pub machine_hash: String,
    pub license_key: Option<String>,
    pub plan: String,
    pub customer_name: Option<String>,
    pub started_at: i64,
    pub expires_at: Option<i64>,
    pub offline_grace_until: i64,
    pub remaining_seconds: Option<i64>,
    pub server_time: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LicenseCache {
    pub license_key: Option<String>,
    pub signed_payload: Option<String>,
    pub signature_hex: Option<String>,
    pub local_trial_started_at: Option<i64>,
    pub last_seen_unix: i64,
    pub last_synced_unix: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicenseStatusDto {
    pub status: LicenseAccessState,
    pub allowed: bool,
    pub plan: String,
    pub masked_key: Option<String>,
    pub customer_name: Option<String>,
    pub expires_at: Option<i64>,
    pub remaining_seconds: Option<i64>,
    pub is_lifetime: bool,
    pub offline_mode: bool,
    pub clock_tampered: bool,
    pub machine_id_short: String,
    pub message_mn: String,
}

#[derive(Debug, Deserialize)]
struct SignedServerResponse {
    ok: bool,
    payload: Option<String>,
    signature: Option<String>,
    message: Option<String>,
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn mask_license_key(key: &str) -> String {
    let trimmed = key.trim().to_uppercase();
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() == 4 {
        format!("{}-****-****-{}", parts[0], parts[3])
    } else if trimmed.len() > 8 {
        format!("{}****{}", &trimmed[..4], &trimmed[trimmed.len() - 4..])
    } else {
        "****".to_string()
    }
}

pub fn normalize_license_key(raw: &str) -> Result<String, String> {
    let clean = raw.trim().to_uppercase();
    let parts: Vec<&str> = clean.split('-').collect();
    let valid = parts.len() == 4
        && parts[0] == "RAINY"
        && parts[1..].iter().all(|p| {
            p.len() == 4 && p.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        });
    if valid {
        Ok(clean)
    } else {
        Err("Лицензийн түлхүүрийн формат буруу байна (RAINY-XXXX-XXXX-XXXX).".into())
    }
}

/// Stable SHA-256 hardware fingerprint.
/// On Windows: reads HKLM\SOFTWARE\Microsoft\Cryptography\MachineGuid.
/// On non-Windows: reads /etc/machine-id or falls back to host/user env vars.
pub fn machine_fingerprint_hash() -> String {
    let raw_id = read_raw_machine_id().unwrap_or_else(|| {
        let host = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "unknown-host".into());
        let user = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "unknown-user".into());
        format!("fallback:{}:{}", host, user)
    });

    let mut hasher = Sha256::new();
    hasher.update(b"rainydive-v2-machine:");
    hasher.update(raw_id.trim().as_bytes());
    hex::encode(hasher.finalize())
}

fn read_raw_machine_id() -> Option<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Ok(output) = std::process::Command::new("reg")
            .args([
                "query",
                r"HKLMSOFTWAREMicrosoftCryptography",
                "/v",
                "MachineGuid",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                for line in text.lines() {
                    if line.contains("MachineGuid") {
                        if let Some(val) = line.split_whitespace().last() {
                            if !val.trim().is_empty() {
                                return Some(val.trim().to_lowercase());
                            }
                        }
                    }
                }
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        for path in ["/etc/machine-id", "/var/lib/dbus/machine-id"] {
            if let Ok(contents) = fs::read_to_string(path) {
                let trimmed = contents.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_lowercase());
                }
            }
        }
        None
    }
}

pub fn device_label() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Windows PC".into())
}

/// Verify an Ed25519 signature over the exact UTF-8 bytes of `payload_json`,
/// parse it, and confirm it is bound to `expected_machine_hash`.
pub fn verify_signed_payload(
    public_key_hex: &str,
    payload_json: &str,
    signature_hex: &str,
    expected_machine_hash: &str,
) -> Result<SignedLicensePayload, String> {
    let pub_bytes = hex::decode(public_key_hex.trim())
        .map_err(|_| "Нийтийн түлхүүрийн формат буруу байна.".to_string())?;
    let pub_arr: [u8; 32] = pub_bytes
        .try_into()
        .map_err(|_| "Нийтийн түлхүүр 32 байт байх ёстой.".to_string())?;
    let verifying_key = VerifyingKey::from_bytes(&pub_arr)
        .map_err(|_| "Ed25519 нийтийн түлхүүр буруу байна.".to_string())?;

    let sig_bytes = hex::decode(signature_hex.trim())
        .map_err(|_| "Гарын үсгийн формат буруу байна.".to_string())?;
    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| "Ed25519 гарын үсэг 64 байт байх ёстой.".to_string())?;
    let signature = Signature::from_bytes(&sig_arr);

    verifying_key
        .verify_strict(payload_json.as_bytes(), &signature)
        .map_err(|_| "Лицензийн криптограф гарын үсэг баталгаажсангүй.".to_string())?;

    let parsed: SignedLicensePayload = serde_json::from_str(payload_json)
        .map_err(|e| format!("Лицензийн өгөгдөл задлахад алдаа гарлаа: {}", e))?;

    if parsed.machine_hash.to_lowercase() != expected_machine_hash.to_lowercase() {
        return Err("Энэ лицензийн токен өөр төхөөрөмжид олгогдсон байна.".into());
    }

    Ok(parsed)
}

/// Evaluate a `LicenseCache` at a given `now` timestamp with anti-clock-rollback
/// and Ed25519 verification.
pub fn evaluate_cache(
    cache: &LicenseCache,
    now: i64,
    machine_hash: &str,
    public_key_hex: &str,
    offline_mode: bool,
) -> LicenseStatusDto {
    let short_id = machine_hash.chars().take(8).collect::<String>();
    let masked_saved = cache.license_key.as_deref().map(mask_license_key);

    // 1. Anti-clock-rollback guard
    if cache.last_seen_unix > 0 && now + CLOCK_ROLLBACK_TOLERANCE_SECONDS < cache.last_seen_unix {
        return LicenseStatusDto {
            status: LicenseAccessState::Expired,
            allowed: false,
            plan: "trial".into(),
            masked_key: masked_saved,
            customer_name: None,
            expires_at: None,
            remaining_seconds: Some(0),
            is_lifetime: false,
            offline_mode,
            clock_tampered: true,
            machine_id_short: short_id,
            message_mn: "Компьютерын цаг ухарсан байна. Цагаа зөв болгоод интернэтэд холбогдож лицензээ дахин шалгана уу.".into(),
        };
    }

    // 2. Evaluate cryptographically signed token if present
    if let (Some(payload_json), Some(sig_hex)) = (&cache.signed_payload, &cache.signature_hex) {
        if let Ok(token) = verify_signed_payload(public_key_hex, payload_json, sig_hex, machine_hash)
        {
            let masked = token
                .license_key
                .as_deref()
                .map(mask_license_key)
                .or(masked_saved);
            let is_lifetime =
                token.status == LicenseAccessState::Active && token.expires_at.is_none();

            match token.status {
                LicenseAccessState::Revoked => {
                    return LicenseStatusDto {
                        status: LicenseAccessState::Revoked,
                        allowed: false,
                        plan: token.plan,
                        masked_key: masked,
                        customer_name: token.customer_name,
                        expires_at: token.expires_at,
                        remaining_seconds: Some(0),
                        is_lifetime: false,
                        offline_mode,
                        clock_tampered: false,
                        machine_id_short: short_id,
                        message_mn: "Энэ лицензийн түлхүүр цуцлагдсан байна. RAINY STUDIO-той холбогдоно уу.".into(),
                    };
                }
                LicenseAccessState::Expired => {
                    let msg = if token.license_key.is_some() {
                        "Таны лицензийн хугацаа дууссан байна. Шинэ лицензийн түлхүүр оруулна уу."
                    } else {
                        EXPIRED_BLOCK_MESSAGE_MN
                    };
                    return LicenseStatusDto {
                        status: LicenseAccessState::Expired,
                        allowed: false,
                        plan: token.plan,
                        masked_key: masked,
                        customer_name: token.customer_name,
                        expires_at: token.expires_at,
                        remaining_seconds: Some(0),
                        is_lifetime: false,
                        offline_mode,
                        clock_tampered: false,
                        machine_id_short: short_id,
                        message_mn: msg.into(),
                    };
                }
                LicenseAccessState::Active => {
                    if let Some(exp) = token.expires_at {
                        if now >= exp {
                            return LicenseStatusDto {
                                status: LicenseAccessState::Expired,
                                allowed: false,
                                plan: token.plan,
                                masked_key: masked,
                                customer_name: token.customer_name,
                                expires_at: Some(exp),
                                remaining_seconds: Some(0),
                                is_lifetime: false,
                                offline_mode,
                                clock_tampered: false,
                                machine_id_short: short_id,
                                message_mn: "Таны лицензийн хугацаа дууссан байна. Шинэ лицензийн түлхүүр оруулна уу.".into(),
                            };
                        }
                    }
                    if now > token.offline_grace_until {
                        return LicenseStatusDto {
                            status: LicenseAccessState::Expired,
                            allowed: false,
                            plan: token.plan,
                            masked_key: masked,
                            customer_name: token.customer_name,
                            expires_at: token.expires_at,
                            remaining_seconds: Some(0),
                            is_lifetime: false,
                            offline_mode: true,
                            clock_tampered: false,
                            machine_id_short: short_id,
                            message_mn: "Офлайн ашиглах хугацаа дууссан тул интернэтэд холбогдож лицензээ шинэчилнэ үү.".into(),
                        };
                    }
                    let remaining = token.expires_at.map(|exp| (exp - now).max(0));
                    let msg = if is_lifetime {
                        "Хугацаагүй бүрэн лиценз идэвхтэй байна.".into()
                    } else {
                        "Бүрэн лиценз идэвхтэй байна.".into()
                    };
                    return LicenseStatusDto {
                        status: LicenseAccessState::Active,
                        allowed: true,
                        plan: token.plan,
                        masked_key: masked,
                        customer_name: token.customer_name,
                        expires_at: token.expires_at,
                        remaining_seconds: remaining,
                        is_lifetime,
                        offline_mode,
                        clock_tampered: false,
                        machine_id_short: short_id,
                        message_mn: msg,
                    };
                }
                LicenseAccessState::Trial => {
                    let exp = token
                        .expires_at
                        .unwrap_or(token.started_at + TRIAL_DURATION_SECONDS);
                    let remaining = (exp - now).max(0);
                    if remaining <= 0 {
                        return LicenseStatusDto {
                            status: LicenseAccessState::Expired,
                            allowed: false,
                            plan: "trial".into(),
                            masked_key: None,
                            customer_name: None,
                            expires_at: Some(exp),
                            remaining_seconds: Some(0),
                            is_lifetime: false,
                            offline_mode,
                            clock_tampered: false,
                            machine_id_short: short_id,
                            message_mn: EXPIRED_BLOCK_MESSAGE_MN.into(),
                        };
                    }
                    return LicenseStatusDto {
                        status: LicenseAccessState::Trial,
                        allowed: true,
                        plan: "trial".into(),
                        masked_key: None,
                        customer_name: None,
                        expires_at: Some(exp),
                        remaining_seconds: Some(remaining),
                        is_lifetime: false,
                        offline_mode,
                        clock_tampered: false,
                        machine_id_short: short_id,
                        message_mn: "3 хоногийн үнэгүй туршилт идэвхтэй байна.".into(),
                    };
                }
            }
        }
    }

    // 3. Offline first-launch local DPAPI-encrypted 3-day trial fallback
    let started = cache.local_trial_started_at.unwrap_or(now);
    let exp = started + TRIAL_DURATION_SECONDS;
    let remaining = (exp - now).max(0);
    if remaining <= 0 {
        LicenseStatusDto {
            status: LicenseAccessState::Expired,
            allowed: false,
            plan: "trial".into(),
            masked_key: masked_saved,
            customer_name: None,
            expires_at: Some(exp),
            remaining_seconds: Some(0),
            is_lifetime: false,
            offline_mode: true,
            clock_tampered: false,
            machine_id_short: short_id,
            message_mn: EXPIRED_BLOCK_MESSAGE_MN.into(),
        }
    } else {
        LicenseStatusDto {
            status: LicenseAccessState::Trial,
            allowed: true,
            plan: "trial".into(),
            masked_key: None,
            customer_name: None,
            expires_at: Some(exp),
            remaining_seconds: Some(remaining),
            is_lifetime: false,
            offline_mode: true,
            clock_tampered: false,
            machine_id_short: short_id,
            message_mn: "3 хоногийн үнэгүй туршилт (офлайн горим) идэвхтэй байна.".into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LicenseManager {
    cache_path: PathBuf,
    server_url: String,
    public_key_hex: String,
    machine_hash: String,
    app_version: String,
}

impl LicenseManager {
    pub fn new(cache_path: PathBuf, app_version: impl Into<String>) -> Self {
        let server_url = std::env::var("RAINYDIVE_LICENSE_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_LICENSE_SERVER_URL.to_string());
        Self::with_config(
            cache_path,
            server_url,
            EMBEDDED_PUBLIC_KEY_HEX.to_string(),
            machine_fingerprint_hash(),
            app_version.into(),
        )
    }

    pub fn with_config(
        cache_path: PathBuf,
        server_url: String,
        public_key_hex: String,
        machine_hash: String,
        app_version: String,
    ) -> Self {
        Self {
            cache_path,
            server_url: server_url.trim_end_matches('/').to_string(),
            public_key_hex,
            machine_hash,
            app_version,
        }
    }

    pub fn load_cache(&self) -> LicenseCache {
        let Ok(raw) = fs::read_to_string(&self.cache_path) else {
            return LicenseCache::default();
        };
        if raw.trim().is_empty() {
            return LicenseCache::default();
        }
        let Ok((bytes, _)) = unprotect_bytes(&raw) else {
            return LicenseCache::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    pub fn save_cache(&self, cache: &LicenseCache) -> Result<(), String> {
        if let Some(parent) = self.cache_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_vec(cache).map_err(|e| e.to_string())?;
        let envelope = protect_bytes(&json).map_err(|e| e.to_string())?;
        fs::write(&self.cache_path, envelope).map_err(|e| e.to_string())
    }

    /// Fast local evaluation used on every command execution gate.
    pub fn current_status(&self) -> LicenseStatusDto {
        let mut cache = self.load_cache();
        let now = now_unix();
        let mut dirty = false;
        if cache.local_trial_started_at.is_none() && cache.signed_payload.is_none() {
            cache.local_trial_started_at = Some(now);
            dirty = true;
        }
        // Only advance last_seen_unix monotonically (never lower it on clock rollback)
        if now > cache.last_seen_unix {
            cache.last_seen_unix = now;
            dirty = true;
        }
        if dirty {
            let _ = self.save_cache(&cache);
        }
        let offline = cache.last_synced_unix.is_none();
        evaluate_cache(&cache, now, &self.machine_hash, &self.public_key_hex, offline)
    }

    pub fn ensure_allowed(&self) -> Result<(), String> {
        let st = self.current_status();
        if st.allowed {
            Ok(())
        } else {
            Err(st.message_mn)
        }
    }

    /// Sync trial or active license with Cloudflare Worker.
    /// Falls back gracefully to local DPAPI-encrypted state when offline.
    pub fn sync_with_server(&self) -> LicenseStatusDto {
        let mut cache = self.load_cache();
        let now = now_unix();

        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(8)))
            .http_status_as_error(false)
            .build()
            .new_agent();

        let response = if let Some(ref key) = cache.license_key {
            let url = format!("{}/v1/license/verify", self.server_url);
            let body = serde_json::json!({
                "license_key": key,
                "machine_hash": self.machine_hash,
            });
            agent.post(&url).send_json(body)
        } else {
            let url = format!("{}/v1/trial/start", self.server_url);
            let body = serde_json::json!({
                "machine_hash": self.machine_hash,
                "app_version": self.app_version,
            });
            agent.post(&url).send_json(body)
        };

        if let Ok(mut resp) = response {
            if resp.status().as_u16() == 200 {
                if let Ok(parsed) = resp.body_mut().read_json::<SignedServerResponse>() {
                    if parsed.ok {
                        if let (Some(payload_str), Some(sig_hex)) =
                            (parsed.payload, parsed.signature)
                        {
                            if let Ok(token) = verify_signed_payload(
                                &self.public_key_hex,
                                &payload_str,
                                &sig_hex,
                                &self.machine_hash,
                            ) {
                                cache.signed_payload = Some(payload_str);
                                cache.signature_hex = Some(sig_hex);
                                cache.last_synced_unix = Some(token.server_time);
                                // Authoritative server time also recovers from clock rollback once corrected
                                cache.last_seen_unix = now.max(token.server_time);
                                if token.status == LicenseAccessState::Trial {
                                    cache.local_trial_started_at = Some(token.started_at);
                                }
                                let _ = self.save_cache(&cache);
                                return evaluate_cache(
                                    &cache,
                                    token.server_time,
                                    &self.machine_hash,
                                    &self.public_key_hex,
                                    false,
                                );
                            }
                        }
                    }
                }
            }
        }

        // Offline fallback
        if cache.local_trial_started_at.is_none() {
            cache.local_trial_started_at = Some(now);
        }
        if now > cache.last_seen_unix {
            cache.last_seen_unix = now;
        }
        let _ = self.save_cache(&cache);
        evaluate_cache(&cache, now, &self.machine_hash, &self.public_key_hex, true)
    }

    /// Activate a RAINY-XXXX-XXXX-XXXX license key online and persist the signed token.
    pub fn activate_key(&self, raw_key: &str) -> Result<LicenseStatusDto, String> {
        let key = normalize_license_key(raw_key)?;
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .http_status_as_error(false)
            .build()
            .new_agent();

        let url = format!("{}/v1/license/activate", self.server_url);
        let body = serde_json::json!({
            "license_key": key,
            "machine_hash": self.machine_hash,
            "device_label": device_label(),
        });

        let mut resp = agent
            .post(&url)
            .send_json(body)
            .map_err(|_| "Лицензийн сервертэй холбогдож чадсангүй. Интернэт холболтоо шалгана уу.".to_string())?;

        let status_code = resp.status().as_u16();
        let parsed: SignedServerResponse = resp
            .body_mut()
            .read_json()
            .map_err(|_| "Серверийн хариуг уншиж чадсангүй.".to_string())?;

        if status_code != 200 || !parsed.ok {
            return Err(parsed
                .message
                .unwrap_or_else(|| "Лиценз идэвхжүүлэхэд алдаа гарлаа.".into()));
        }

        let payload_str = parsed
            .payload
            .ok_or_else(|| "Серверийн токен дутуу байна.".to_string())?;
        let sig_hex = parsed
            .signature
            .ok_or_else(|| "Серверийн гарын үсэг дутуу байна.".to_string())?;

        let token = verify_signed_payload(
            &self.public_key_hex,
            &payload_str,
            &sig_hex,
            &self.machine_hash,
        )?;

        let mut cache = self.load_cache();
        let now = now_unix();
        cache.license_key = Some(key);
        cache.signed_payload = Some(payload_str);
        cache.signature_hex = Some(sig_hex);
        cache.last_synced_unix = Some(token.server_time);
        cache.last_seen_unix = now.max(token.server_time);
        self.save_cache(&cache)?;

        Ok(evaluate_cache(
            &cache,
            token.server_time,
            &self.machine_hash,
            &self.public_key_hex,
            false,
        ))
    }

    /// Remove saved license key from this machine (does NOT reset 3-day trial).
    pub fn deactivate_local(&self) -> Result<LicenseStatusDto, String> {
        let mut cache = self.load_cache();
        cache.license_key = None;
        cache.signed_payload = None;
        cache.signature_hex = None;
        cache.last_synced_unix = None;
        self.save_cache(&cache)?;
        Ok(self.sync_with_server())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn test_keypair() -> (SigningKey, String) {
        let seed: [u8; 32] = [0x42; 32];
        let signing = SigningKey::from_bytes(&seed);
        let pub_hex = hex::encode(signing.verifying_key().to_bytes());
        (signing, pub_hex)
    }

    fn sign_token(signing: &SigningKey, payload: &SignedLicensePayload) -> (String, String) {
        let json = serde_json::to_string(payload).unwrap();
        let sig = signing.sign(json.as_bytes());
        (json, hex::encode(sig.to_bytes()))
    }

    #[test]
    fn ed25519_valid_signature_verifies_and_allows_active_license() {
        let (signing, pub_hex) = test_keypair();
        let machine = "a".repeat(64);
        let now = 1_760_000_000;
        let token = SignedLicensePayload {
            version: 1,
            status: LicenseAccessState::Active,
            machine_hash: machine.clone(),
            license_key: Some("RAINY-ABCD-EFGH-2345".into()),
            plan: "pro".into(),
            customer_name: Some("Бороо".into()),
            started_at: now - 100,
            expires_at: None,
            offline_grace_until: now + OFFLINE_GRACE_SECONDS,
            remaining_seconds: None,
            server_time: now,
        };
        let (payload_json, sig_hex) = sign_token(&signing, &token);

        let verified = verify_signed_payload(&pub_hex, &payload_json, &sig_hex, &machine).unwrap();
        assert_eq!(verified.status, LicenseAccessState::Active);

        let cache = LicenseCache {
            license_key: token.license_key.clone(),
            signed_payload: Some(payload_json),
            signature_hex: Some(sig_hex),
            local_trial_started_at: None,
            last_seen_unix: now,
            last_synced_unix: Some(now),
        };
        let dto = evaluate_cache(&cache, now + 3600, &machine, &pub_hex, true);
        assert!(dto.allowed);
        assert_eq!(dto.status, LicenseAccessState::Active);
        assert!(dto.is_lifetime);
        assert_eq!(dto.masked_key.as_deref(), Some("RAINY-****-****-2345"));
    }

    #[test]
    fn tampered_payload_is_rejected() {
        let (signing, pub_hex) = test_keypair();
        let machine = "b".repeat(64);
        let now = 1_760_000_000;
        let token = SignedLicensePayload {
            version: 1,
            status: LicenseAccessState::Trial,
            machine_hash: machine.clone(),
            license_key: None,
            plan: "trial".into(),
            customer_name: None,
            started_at: now,
            expires_at: Some(now + TRIAL_DURATION_SECONDS),
            offline_grace_until: now + TRIAL_DURATION_SECONDS,
            remaining_seconds: Some(TRIAL_DURATION_SECONDS),
            server_time: now,
        };
        let (payload_json, sig_hex) = sign_token(&signing, &token);
        // Attacker tampers "trial" -> "active"
        let tampered = payload_json.replace("\"trial\"", "\"active\"");
        let err = verify_signed_payload(&pub_hex, &tampered, &sig_hex, &machine);
        assert!(err.is_err());
    }

    #[test]
    fn mismatched_machine_hash_is_rejected() {
        let (signing, pub_hex) = test_keypair();
        let machine_a = "a".repeat(64);
        let machine_b = "c".repeat(64);
        let now = 1_760_000_000;
        let token = SignedLicensePayload {
            version: 1,
            status: LicenseAccessState::Active,
            machine_hash: machine_a,
            license_key: Some("RAINY-1111-2222-3333".into()),
            plan: "pro".into(),
            customer_name: None,
            started_at: now,
            expires_at: None,
            offline_grace_until: now + OFFLINE_GRACE_SECONDS,
            remaining_seconds: None,
            server_time: now,
        };
        let (payload_json, sig_hex) = sign_token(&signing, &token);
        assert!(verify_signed_payload(&pub_hex, &payload_json, &sig_hex, &machine_b).is_err());
    }

    #[test]
    fn three_day_trial_expires_after_72_hours() {
        let (signing, pub_hex) = test_keypair();
        let machine = "d".repeat(64);
        let start = 1_760_000_000;
        let token = SignedLicensePayload {
            version: 1,
            status: LicenseAccessState::Trial,
            machine_hash: machine.clone(),
            license_key: None,
            plan: "trial".into(),
            customer_name: None,
            started_at: start,
            expires_at: Some(start + TRIAL_DURATION_SECONDS),
            offline_grace_until: start + TRIAL_DURATION_SECONDS,
            remaining_seconds: Some(TRIAL_DURATION_SECONDS),
            server_time: start,
        };
        let (payload_json, sig_hex) = sign_token(&signing, &token);
        let cache = LicenseCache {
            license_key: None,
            signed_payload: Some(payload_json),
            signature_hex: Some(sig_hex),
            local_trial_started_at: Some(start),
            last_seen_unix: start,
            last_synced_unix: Some(start),
        };

        // At 71h -> still allowed
        let active_trial = evaluate_cache(&cache, start + 71 * 3600, &machine, &pub_hex, false);
        assert!(active_trial.allowed);
        assert_eq!(active_trial.status, LicenseAccessState::Trial);
        assert_eq!(active_trial.remaining_seconds, Some(3600));

        // At 72h -> expired
        let expired_trial = evaluate_cache(&cache, start + 72 * 3600, &machine, &pub_hex, false);
        assert!(!expired_trial.allowed);
        assert_eq!(expired_trial.status, LicenseAccessState::Expired);
        assert_eq!(expired_trial.message_mn, EXPIRED_BLOCK_MESSAGE_MN);
    }

    #[test]
    fn clock_rollback_over_one_hour_blocks_access() {
        let (signing, pub_hex) = test_keypair();
        let machine = "e".repeat(64);
        let start = 1_760_000_000;
        let token = SignedLicensePayload {
            version: 1,
            status: LicenseAccessState::Trial,
            machine_hash: machine.clone(),
            license_key: None,
            plan: "trial".into(),
            customer_name: None,
            started_at: start,
            expires_at: Some(start + TRIAL_DURATION_SECONDS),
            offline_grace_until: start + TRIAL_DURATION_SECONDS,
            remaining_seconds: Some(TRIAL_DURATION_SECONDS),
            server_time: start,
        };
        let (payload_json, sig_hex) = sign_token(&signing, &token);
        let cache = LicenseCache {
            license_key: None,
            signed_payload: Some(payload_json),
            signature_hex: Some(sig_hex),
            local_trial_started_at: Some(start),
            last_seen_unix: start + 10_000,
            last_synced_unix: Some(start),
        };

        // Clock rolled back 2 hours -> blocked
        let rolled_back = evaluate_cache(&cache, start + 10_000 - 7200, &machine, &pub_hex, true);
        assert!(!rolled_back.allowed);
        assert!(rolled_back.clock_tampered);
        assert_eq!(rolled_back.status, LicenseAccessState::Expired);
    }

    #[test]
    fn offline_grace_expiry_blocks_active_license_until_resync() {
        let (signing, pub_hex) = test_keypair();
        let machine = "f".repeat(64);
        let now = 1_760_000_000;
        let token = SignedLicensePayload {
            version: 1,
            status: LicenseAccessState::Active,
            machine_hash: machine.clone(),
            license_key: Some("RAINY-AAAA-BBBB-CCCC".into()),
            plan: "pro".into(),
            customer_name: None,
            started_at: now,
            expires_at: None,
            offline_grace_until: now + OFFLINE_GRACE_SECONDS,
            remaining_seconds: None,
            server_time: now,
        };
        let (payload_json, sig_hex) = sign_token(&signing, &token);
        let cache = LicenseCache {
            license_key: token.license_key.clone(),
            signed_payload: Some(payload_json),
            signature_hex: Some(sig_hex),
            local_trial_started_at: None,
            last_seen_unix: now,
            last_synced_unix: Some(now),
        };

        // Day 13 -> allowed
        let day13 = evaluate_cache(&cache, now + 13 * 86400, &machine, &pub_hex, true);
        assert!(day13.allowed);

        // Day 15 -> offline grace expired
        let day15 = evaluate_cache(&cache, now + 15 * 86400, &machine, &pub_hex, true);
        assert!(!day15.allowed);
        assert_eq!(day15.status, LicenseAccessState::Expired);
    }

    #[test]
    fn normalize_license_key_validates_format() {
        assert_eq!(
            normalize_license_key("  rainy-ab12-cd34-ef56 ").unwrap(),
            "RAINY-AB12-CD34-EF56"
        );
        assert!(normalize_license_key("INVALID-KEY").is_err());
        assert!(normalize_license_key("RAINY-123-4567-8901").is_err());
    }
}
