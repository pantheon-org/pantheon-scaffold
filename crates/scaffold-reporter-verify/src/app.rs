//! The token that authenticates as the reporter App: a short-lived RS256 JWT signed with the App's private key, exchanged for an installation
//! token by the Worker. The key is the one secret of the verifier and is never logged or returned.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rsa::RsaPrivateKey;
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::DecodePrivateKey;
use rsa::signature::{SignatureEncoding, Signer};
use sha2::Sha256;

/// How long the App token lives. GitHub allows ten minutes at most; the token is used once, at once.
pub const LIFETIME: u64 = 540;
/// How far back `iat` is set, to absorb a clock that runs ahead of GitHub's.
pub const BACKDATE: u64 = 60;

/// Reads a PEM private key in either form GitHub and `openssl` produce (`BEGIN RSA PRIVATE KEY` or `BEGIN PRIVATE KEY`).
///
/// # Errors
///
/// Returns a message, never the key, when the text is neither form.
pub fn parse_key(pem: &str) -> Result<RsaPrivateKey, String> {
    RsaPrivateKey::from_pkcs1_pem(pem)
        .or_else(|_| RsaPrivateKey::from_pkcs8_pem(pem))
        .map_err(|_| "the App private key is not a PEM RSA key".to_owned())
}

/// The App JWT for `app_id` at `now`.
///
/// # Errors
///
/// Returns a message when the key cannot be read.
pub fn app_jwt(pem: &str, app_id: &str, now: u64) -> Result<String, String> {
    let key = parse_key(pem)?;
    let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256","typ":"JWT"}"#);
    let claims = serde_json::json!({
        "iat": now.saturating_sub(BACKDATE),
        "exp": now + LIFETIME,
        "iss": app_id,
    });
    let payload = URL_SAFE_NO_PAD.encode(claims.to_string());
    let signed = format!("{header}.{payload}");
    let signature = SigningKey::<Sha256>::new(key).sign(signed.as_bytes());
    Ok(format!(
        "{signed}.{}",
        URL_SAFE_NO_PAD.encode(signature.to_bytes())
    ))
}
