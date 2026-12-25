use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use thiserror::Error;

const ENVELOPE_PREFIX: &str = "RDV2_DPAPI:";
const FILE_PREFIX: &str = "RDV2_ENC:";

#[derive(Debug, Error)]
pub enum SecretError {
    #[error("Нууцлалын сангийн IO алдаа: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON боловсруулах алдаа: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Шифр тайлахад алдаа гарлаа: {0}")]
    Decode(String),
    #[error("Windows DPAPI алдаа: {0}")]
    Dpapi(String),
}

/// Protect sensitive bytes using Windows DPAPI (CurrentUser scope) on Windows,
/// or a tagged user-local envelope on non-Windows platforms.
pub fn protect_bytes(plain: &[u8]) -> Result<String, SecretError> {
    #[cfg(windows)]
    {
        let protected = dpapi_protect(plain)?;
        Ok(format!("{}{}", ENVELOPE_PREFIX, B64.encode(protected)))
    }
    #[cfg(not(windows))]
    {
        Ok(format!("{}{}", FILE_PREFIX, B64.encode(plain)))
    }
}

/// Unprotect bytes stored via protect_bytes, supporting backward-compatible plaintext migration.
pub fn unprotect_bytes(stored: &str) -> Result<(Vec<u8>, bool), SecretError> {
    let trimmed = stored.trim();
    if let Some(payload) = trimmed.strip_prefix(ENVELOPE_PREFIX) {
        let raw = B64
            .decode(payload)
            .map_err(|e| SecretError::Decode(e.to_string()))?;
        #[cfg(windows)]
        {
            return Ok((dpapi_unprotect(&raw)?, false));
        }
        #[cfg(not(windows))]
        {
            let _ = raw;
            return Err(SecretError::Dpapi(
                "DPAPI өгөгдлийг зөвхөн Windows дээр тайлна".into(),
            ));
        }
    }

    if let Some(payload) = trimmed.strip_prefix(FILE_PREFIX) {
        let raw = B64
            .decode(payload)
            .map_err(|e| SecretError::Decode(e.to_string()))?;
        return Ok((raw, false));
    }

    Ok((trimmed.as_bytes().to_vec(), true))
}

#[cfg(windows)]
fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>, SecretError> {
    use std::ptr;
    use windows_sys::Win32::Foundation::{LocalFree, HLOCAL};
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut data_in = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_ptr() as *mut u8,
    };
    let mut data_out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &mut data_in,
            ptr::null(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        )
    };
    if ok == 0 || data_out.pbData.is_null() {
        return Err(SecretError::Dpapi("CryptProtectData failed".into()));
    }

    let bytes = unsafe {
        let slice = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize);
        let owned = slice.to_vec();
        LocalFree(data_out.pbData as HLOCAL);
        owned
    };
    Ok(bytes)
}

#[cfg(windows)]
fn dpapi_unprotect(cipher: &[u8]) -> Result<Vec<u8>, SecretError> {
    use std::ptr;
    use windows_sys::Win32::Foundation::{LocalFree, HLOCAL};
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    let mut data_in = CRYPT_INTEGER_BLOB {
        cbData: cipher.len() as u32,
        pbData: cipher.as_ptr() as *mut u8,
    };
    let mut data_out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: ptr::null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &mut data_in,
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        )
    };
    if ok == 0 || data_out.pbData.is_null() {
        return Err(SecretError::Dpapi("CryptUnprotectData failed".into()));
    }

    let bytes = unsafe {
        let slice = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize);
        let owned = slice.to_vec();
        LocalFree(data_out.pbData as HLOCAL);
        owned
    };
    Ok(bytes)
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct VaultFile {
    keys: BTreeMap<String, String>,
}

/// Encrypted local vault for API keys (Gemini, OpenAI, Claude) and voice profile data.
#[derive(Debug, Clone)]
pub struct SecretStore {
    path: PathBuf,
}

impl SecretStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn load_map(&self) -> Result<VaultFile, SecretError> {
        if !self.path.exists() {
            return Ok(VaultFile::default());
        }
        let raw = fs::read_to_string(&self.path)?;
        let (bytes, migrated) = unprotect_bytes(&raw)?;
        let vault: VaultFile = serde_json::from_slice(&bytes)?;
        if migrated {
            let _ = self.save_map(&vault);
        }
        Ok(vault)
    }

    fn save_map(&self, vault: &VaultFile) -> Result<(), SecretError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_vec(vault)?;
        let protected = protect_bytes(&json)?;
        fs::write(&self.path, protected)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn set_secret(&self, provider: &str, value: &str) -> Result<(), SecretError> {
        let mut vault = self.load_map()?;
        if value.trim().is_empty() {
            vault.keys.remove(provider);
        } else {
            vault.keys.insert(provider.to_string(), value.trim().to_string());
        }
        self.save_map(&vault)
    }

    pub fn get_secret(&self, provider: &str) -> Result<Option<String>, SecretError> {
        let vault = self.load_map()?;
        Ok(vault.keys.get(provider).cloned())
    }

    pub fn configured_providers(&self) -> Result<Vec<String>, SecretError> {
        let vault = self.load_map()?;
        Ok(vault.keys.keys().cloned().collect())
    }

    pub fn clear_all(&self) -> Result<(), SecretError> {
        if self.path.exists() {
            fs::remove_file(&self.path)?;
        }
        Ok(())
    }

    pub fn protection_label() -> &'static str {
        #[cfg(windows)]
        {
            "Windows DPAPI (CryptProtectData)"
        }
        #[cfg(not(windows))]
        {
            "Хэрэглэгчийн хамгаалалттай сан (0600)"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn round_trips_secrets_and_migrates_plaintext() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("vault.dat");
        let store = SecretStore::new(&path);

        store.set_secret("gemini", "sk-test-12345").unwrap();
        assert_eq!(
            store.get_secret("gemini").unwrap().as_deref(),
            Some("sk-test-12345")
        );

        let raw_on_disk = fs::read_to_string(&path).unwrap();
        assert!(!raw_on_disk.contains("sk-test-12345"));

        let legacy_path = dir.path().join("legacy_speaker.json");
        fs::write(&legacy_path, r#"{"keys":{"voice":"profile-v1"}}"#).unwrap();
        let legacy_store = SecretStore::new(&legacy_path);
        assert_eq!(
            legacy_store.get_secret("voice").unwrap().as_deref(),
            Some("profile-v1")
        );
        let migrated_disk = fs::read_to_string(&legacy_path).unwrap();
        assert!(!migrated_disk.contains("profile-v1"));
    }
}
