//! Verifies a GitHub Actions OIDC token: an RS256 JWT signed by a key of `https://token.actions.githubusercontent.com/.well-known/jwks`.
//! Nothing is trusted before the signature checks: the algorithm is fixed to RS256 (a token that names `none` or an HMAC is refused, not
//! honoured), the key is found by `kid` in the keys the caller fetched, and only then are the claims read.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rsa::pkcs1v15::{Signature, VerifyingKey};
use rsa::sha2::Sha256;
use rsa::signature::Verifier;
use rsa::{BoxedUint, PublicKey};
use serde::Deserialize;

use crate::project::Project;

/// The issuer of every token a GitHub Actions run can ask for.
pub const ISSUER: &str = "https://token.actions.githubusercontent.com";
/// How far the clocks of GitHub and the verifier may differ, in seconds, for `nbf` and `iat`.
pub const SKEW: u64 = 60;
/// The modulus sizes a key may have, in bits. GitHub signs with 2048-bit keys; rsa's own default would also take keys up to
/// 8192 bits, which this verifier has never accepted.
pub const KEY_BITS: std::ops::RangeInclusive<usize> = 1024..=4096;

/// What a verified token proves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claims {
    /// `owner/name` of the repository the run belongs to.
    pub repository: String,
    /// The owner part, as GitHub states it.
    pub repository_owner: String,
    /// GitHub's id of the repository, which a rename does not change; its name when the token has no id.
    pub repository_id: String,
    /// Whether GitHub says the repository is public. A token that does not say counts as not public.
    pub public: bool,
}

/// Why a token was refused. The text says which rule it broke and never echoes the token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyError {
    /// Not three base64url parts holding JSON.
    Malformed(&'static str),
    /// The header names an algorithm other than RS256.
    Algorithm,
    /// No key of the set has the token's `kid`, or it is not an RSA key.
    UnknownKey,
    /// The signature does not match.
    Signature,
    /// A claim is missing or wrong.
    Claim(&'static str),
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(what) => write!(f, "the token is malformed: {what}"),
            Self::Algorithm => f.write_str("the token is not signed with RS256"),
            Self::UnknownKey => f.write_str("no key of GitHub's set signed the token"),
            Self::Signature => f.write_str("the token's signature does not verify"),
            Self::Claim(what) => write!(f, "the token's claims are refused: {what}"),
        }
    }
}

impl std::error::Error for VerifyError {}

#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: Option<String>,
}

#[derive(Deserialize)]
struct Jwks {
    keys: Vec<Jwk>,
}

#[derive(Deserialize)]
struct Jwk {
    kty: String,
    kid: Option<String>,
    n: Option<String>,
    e: Option<String>,
}

#[derive(Deserialize)]
struct Payload {
    iss: Option<String>,
    aud: Option<Audience>,
    exp: Option<u64>,
    nbf: Option<u64>,
    iat: Option<u64>,
    repository: Option<String>,
    repository_owner: Option<String>,
    repository_id: Option<String>,
    repository_visibility: Option<String>,
}

/// `aud` is a string or a list of strings.
#[derive(Deserialize)]
#[serde(untagged)]
enum Audience {
    One(String),
    Many(Vec<String>),
}

impl Audience {
    fn names(&self, audience: &str) -> bool {
        match self {
            Self::One(one) => one == audience,
            Self::Many(many) => many.iter().any(|a| a == audience),
        }
    }
}

fn decode(part: &str, what: &'static str) -> Result<Vec<u8>, VerifyError> {
    URL_SAFE_NO_PAD
        .decode(part)
        .map_err(|_| VerifyError::Malformed(what))
}

/// Reads one key part, big-endian and base64url, as JWKs carry it. An empty part reads as zero, which the key check refuses.
fn key_part(part: &str, what: &'static str) -> Result<BoxedUint, VerifyError> {
    let bytes = decode(part, what).map_err(|_| VerifyError::UnknownKey)?;
    Ok(BoxedUint::from_be_slice_vartime(&bytes))
}

fn key_for(jwks: &str, kid: &str) -> Result<PublicKey, VerifyError> {
    let set: Jwks = serde_json::from_str(jwks).map_err(|_| VerifyError::UnknownKey)?;
    let jwk = set
        .keys
        .into_iter()
        .find(|k| k.kty == "RSA" && k.kid.as_deref() == Some(kid))
        .ok_or(VerifyError::UnknownKey)?;
    let (Some(n), Some(e)) = (jwk.n, jwk.e) else {
        return Err(VerifyError::UnknownKey);
    };
    let n = key_part(&n, "the key modulus")?;
    let e = key_part(&e, "the key exponent")?;
    PublicKey::new_with_size_limits(n, e, KEY_BITS).map_err(|_| VerifyError::UnknownKey)
}

/// The one project `audience` names. None when it names two: such a token could otherwise be used on either.
fn project_for<'a>(audience: Option<&Audience>, projects: &'a [Project]) -> Option<&'a Project> {
    let audience = audience?;
    let mut named = projects.iter().filter(|p| audience.names(p.audience));
    named.next().filter(|_| named.next().is_none())
}

/// Verifies `token` against `jwks` (the body of GitHub's key endpoint) at `now` (seconds since the epoch), and
/// returns what it proves with the one of `projects` its audience names.
///
/// # Errors
///
/// Returns the first rule the token breaks: its form, its algorithm, its key, its signature, then its claims (issuer, audience, expiry, not
/// before, issued at, repository and owner).
pub fn verify<'a>(
    token: &str,
    jwks: &str,
    projects: &'a [Project],
    now: u64,
) -> Result<(Claims, &'a Project), VerifyError> {
    let mut parts = token.split('.');
    let (Some(header), Some(payload), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(VerifyError::Malformed("it is not three parts"));
    };
    let head: Header = serde_json::from_slice(&decode(header, "the header")?)
        .map_err(|_| VerifyError::Malformed("the header is not JSON"))?;
    if head.alg != "RS256" {
        return Err(VerifyError::Algorithm);
    }
    let key = key_for(jwks, head.kid.as_deref().ok_or(VerifyError::UnknownKey)?)?;
    let signature = Signature::try_from(decode(signature, "the signature")?.as_slice())
        .map_err(|_| VerifyError::Signature)?;
    let signed = format!("{header}.{payload}");
    VerifyingKey::<Sha256>::new(key)
        .verify(signed.as_bytes(), &signature)
        .map_err(|_| VerifyError::Signature)?;

    let claims: Payload = serde_json::from_slice(&decode(payload, "the payload")?)
        .map_err(|_| VerifyError::Malformed("the payload is not JSON"))?;
    if claims.iss.as_deref() != Some(ISSUER) {
        return Err(VerifyError::Claim("the issuer is not GitHub Actions"));
    }
    let project = project_for(claims.aud.as_ref(), projects)
        .ok_or(VerifyError::Claim("the audience is not this verifier's"))?;
    match claims.exp {
        Some(exp) if exp > now => {}
        _ => return Err(VerifyError::Claim("the token has expired")),
    }
    if claims.nbf.is_some_and(|nbf| nbf > now + SKEW) {
        return Err(VerifyError::Claim("the token is not valid yet"));
    }
    if claims.iat.is_some_and(|iat| iat > now + SKEW) {
        return Err(VerifyError::Claim("the token was issued in the future"));
    }
    let (Some(repository), Some(owner)) = (claims.repository, claims.repository_owner) else {
        return Err(VerifyError::Claim("it names no repository"));
    };
    if repository.split_once('/').map(|(o, _)| o) != Some(owner.as_str()) {
        return Err(VerifyError::Claim("the repository is not under its owner"));
    }
    let claims = Claims {
        repository_id: claims.repository_id.unwrap_or_else(|| repository.clone()),
        public: claims.repository_visibility.as_deref() == Some("public"),
        repository,
        repository_owner: owner,
    };
    Ok((claims, project))
}
