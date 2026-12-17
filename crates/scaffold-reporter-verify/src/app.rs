//! The token that authenticates as the reporter App: a short-lived RS256 JWT, exchanged for an installation token by the Worker.
//!
//! This crate only builds the part to sign. The Worker signs it with the platform's WebCrypto, so the App's private key never enters
//! Rust code: the `rsa` crate's private-key operations are not constant time (RUSTSEC-2023-0071), and this crate uses it for public keys only.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// How long the App token lives. GitHub allows ten minutes at most; the token is used once, at once.
pub const LIFETIME: u64 = 540;
/// How far back `iat` is set, to absorb a clock that runs ahead of GitHub's.
pub const BACKDATE: u64 = 60;

/// The `header.payload` text of the App JWT for `app_id` at `now`, which the caller signs with RS256 and appends as `.signature`.
#[must_use]
pub fn signing_input(app_id: &str, now: u64) -> String {
    let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256","typ":"JWT"}"#);
    let claims = serde_json::json!({
        "iat": now.saturating_sub(BACKDATE),
        "exp": now + LIFETIME,
        "iss": app_id,
    });
    format!("{header}.{}", URL_SAFE_NO_PAD.encode(claims.to_string()))
}
