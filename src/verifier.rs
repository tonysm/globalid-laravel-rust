//! Signs and verifies Signed Global IDs, in the PHP package's format.
//!
//! A token is `base64(json) + "--" + hex(hmac)`. The HMAC key is a PBKDF2-derived key, written in
//! hex, followed by the salt, the way the PHP package's `Verifier` and `SignedGlobalId::deriveKey`
//! do it, so a Rust app and a PHP app that share an `APP_KEY` verify each other's tokens.

use std::fmt::Write;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, KeyInit, Mac};
use laravel::config::Config;
use serde::Deserialize;
use sha2::Sha256;

use crate::error::Error;
use crate::global_id::LENIENT;

/// The salt of both the key derivation and the HMAC key.
const SALT: &str = "signed_global_ids";

/// The PBKDF2 iterations.
const ITERATIONS: u32 = 100;

/// What a token carries.
#[derive(Debug, Deserialize)]
pub(crate) struct Payload {
    pub(crate) sgid: String,
    pub(crate) purpose: String,
    pub(crate) expires_at: Option<String>,
}

/// The application's keys: `APP_KEY` signs and verifies, and `APP_PREVIOUS_KEYS` only verify.
pub(crate) struct Verifier<'a> {
    key: Option<&'a str>,
    previous_keys: &'a [String],
}

impl<'a> Verifier<'a> {
    pub(crate) fn new(config: &'a Config) -> Self {
        Self {
            key: config.app.key.as_deref().filter(|key| !key.is_empty()),
            previous_keys: &config.app.previous_keys,
        }
    }

    /// Signs the payload.
    ///
    /// # Panics
    ///
    /// Panics when `APP_KEY` isn't set.
    pub(crate) fn generate(&self, sgid: &str, purpose: &str, expires_at: Option<&str>) -> String {
        let Some(key) = self.key else {
            panic!("Signed Global IDs are signed with APP_KEY, which isn't set.");
        };

        let mut json = String::from("{\"sgid\":");
        php_json_string(&mut json, sgid);
        json.push_str(",\"purpose\":");
        php_json_string(&mut json, purpose);
        json.push_str(",\"expires_at\":");
        match expires_at {
            Some(expires_at) => php_json_string(&mut json, expires_at),
            None => json.push_str("null"),
        }
        json.push('}');

        let encoded = STANDARD.encode(json);
        let signature = hex(&mac(&encoded, &derive_key(key)).finalize().into_bytes());

        format!("{encoded}--{signature}")
    }

    /// Checks the token's signature with `APP_KEY`, then each of `APP_PREVIOUS_KEYS`, and reads
    /// its payload.
    pub(crate) fn verify(&self, token: &str) -> Result<Payload, Error> {
        let mut parts = token.split("--");
        let (Some(encoded), Some(signature), None) = (parts.next(), parts.next(), parts.next()) else {
            return Err(Error::InvalidSignature);
        };

        let signature = unhex(signature).ok_or(Error::InvalidSignature)?;

        let signed = self
            .key
            .into_iter()
            .chain(
                self.previous_keys
                    .iter()
                    .map(String::as_str)
                    .filter(|key| !key.is_empty()),
            )
            .any(|key| mac(encoded, &derive_key(key)).verify_slice(&signature).is_ok());

        if !signed {
            return Err(Error::InvalidSignature);
        }

        LENIENT
            .decode(encoded)
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok())
            .ok_or(Error::InvalidSignature)
    }
}

/// Derives the signing key from an app key, like PHP's
/// `hash_pbkdf2('sha256', $key, 'signed_global_ids', 100, 64)`: 32 bytes, as 64 hex characters.
fn derive_key(app_key: &str) -> String {
    let password = match app_key.strip_prefix("base64:") {
        Some(encoded) => STANDARD.decode(encoded).unwrap_or_default(),
        None => app_key.as_bytes().to_vec(),
    };

    let mut derived = [0; 32];
    pbkdf2::pbkdf2_hmac::<Sha256>(&password, SALT.as_bytes(), ITERATIONS, &mut derived);

    hex(&derived)
}

/// The HMAC of `encoded`, keyed with the derived key followed by the salt, as text.
fn mac(encoded: &str, derived_key: &str) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(format!("{derived_key}{SALT}").as_bytes())
        .expect("HMAC takes keys of any length");
    mac.update(encoded.as_bytes());
    mac
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

fn unhex(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }

    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(hex.get(index..index + 2)?, 16).ok())
        .collect()
}

/// Writes a JSON string the way PHP's `json_encode` does with its default flags: `/` is escaped,
/// and so is every character outside ASCII, as `\uXXXX` in lowercase hex.
fn php_json_string(json: &mut String, value: &str) {
    json.push('"');

    for character in value.chars() {
        match character {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            '/' => json.push_str("\\/"),
            '\u{08}' => json.push_str("\\b"),
            '\u{0C}' => json.push_str("\\f"),
            '\n' => json.push_str("\\n"),
            '\r' => json.push_str("\\r"),
            '\t' => json.push_str("\\t"),
            ' '..='~' => json.push(character),
            _ => {
                let mut units = [0; 2];
                for unit in character.encode_utf16(&mut units) {
                    let _ = write!(json, "\\u{unit:04x}");
                }
            }
        }
    }

    json.push('"');
}

#[cfg(test)]
mod tests {
    use super::{derive_key, php_json_string};

    fn json(value: &str) -> String {
        let mut json = String::new();
        php_json_string(&mut json, value);
        json
    }

    #[test]
    fn writes_json_like_php() {
        assert_eq!(json("gid://app/post/1"), r#""gid:\/\/app\/post\/1""#);
        assert_eq!(json("café 😀"), r#""caf\u00e9 \ud83d\ude00""#);
        assert_eq!(json("a\"b\\c\n\u{1}"), r#""a\"b\\c\n\u0001""#);
    }

    #[test]
    fn derives_keys_like_php() {
        // php -r "echo hash_pbkdf2('sha256', 'secret', 'signed_global_ids', 100, 64);"
        assert_eq!(
            derive_key("secret"),
            "5e0e7074140a21c6042088aad865cbd3fac22f76deac9720213965e5447c44fd"
        );
    }
}
