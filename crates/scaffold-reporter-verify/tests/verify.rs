//! The verifier's rules, each with the input that breaks it. The tokens are signed here with a key made for the test, and the key set
//! GitHub would serve is built from its public half.

use std::sync::OnceLock;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rsa::pkcs1v15::SigningKey;
use rsa::sha2::Sha256;
use rsa::signature::{SignatureEncoding, Signer};
use rsa::traits::PublicKeyParts;
use rsa::{PrivateKey, PublicKey};
use scaffold_reporter_verify::app::{LIFETIME, signing_input};
use scaffold_reporter_verify::jwt::{Claims, ISSUER, SKEW, VerifyError, verify};
use scaffold_reporter_verify::project::{PROJECTS, Project, Reporters};
use scaffold_reporter_verify::request::{MAX_BODY_BYTES, RequestError, comment};
use serde_json::{Value, json};

const NOW: u64 = 1_800_000_000;
const AUDIENCE: &str = "pantheon-scaffold-adoption";
const AUDITOR_AUDIENCE: &str = "pantheon-skill-auditor-adoption";

fn key() -> &'static PrivateKey {
    static KEY: OnceLock<PrivateKey> = OnceLock::new();
    KEY.get_or_init(|| PrivateKey::new(&mut rand::rng(), 1024).unwrap())
}

fn other_key() -> &'static PrivateKey {
    static KEY: OnceLock<PrivateKey> = OnceLock::new();
    KEY.get_or_init(|| PrivateKey::new(&mut rand::rng(), 1024).unwrap())
}

fn b64(bytes: impl AsRef<[u8]>) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Big-endian bytes with the leading zeros stripped, as a JWK carries them.
fn minimal(bytes: &[u8]) -> Vec<u8> {
    let first = bytes.iter().position(|b| *b != 0).unwrap_or(bytes.len());
    bytes[first..].to_vec()
}

/// A key set holding one RSA key with the given base64url modulus and exponent under `k1`.
fn key_set(n: &str, e: &str) -> String {
    json!({"keys": [{"kty": "RSA", "kid": "k1", "n": n, "e": e}]}).to_string()
}

/// An odd modulus of exactly `bits` bits: every bit set. It is no real key, so a signature never checks against it, but it
/// passes or fails the size limits on its size alone.
fn modulus_of(bits: usize) -> String {
    let mut bytes = vec![0xff_u8; bits.div_ceil(8)];
    let spare = bytes.len() * 8 - bits;
    bytes[0] >>= spare;
    b64(bytes)
}

fn jwks(kid: &str) -> String {
    let public = PublicKey::from(key());
    json!({"keys": [
        {"kty": "RSA", "kid": "other", "n": "AQAB", "e": "AQAB"},
        {"kty": "EC", "kid": kid},
        {"kty": "RSA", "kid": kid, "n": b64(minimal(&public.n().to_be_bytes())), "e": b64(minimal(&public.e().to_be_bytes()))},
    ]})
    .to_string()
}

fn claims() -> Value {
    json!({
        "iss": ISSUER,
        "aud": AUDIENCE,
        "exp": NOW + 300,
        "nbf": NOW - 5,
        "iat": NOW - 5,
        "repository": "pantheon-org/consumer",
        "repository_owner": "pantheon-org",
        "repository_id": "4242",
        "repository_visibility": "public",
    })
}

fn sign_with(signer: &PrivateKey, header: &Value, payload: &Value) -> String {
    let signed = format!("{}.{}", b64(header.to_string()), b64(payload.to_string()));
    let signature = SigningKey::<Sha256>::new(signer.clone()).sign(signed.as_bytes());
    format!("{signed}.{}", b64(signature.to_bytes()))
}

fn token(payload: &Value) -> String {
    sign_with(key(), &json!({"alg": "RS256", "kid": "k1"}), payload)
}

fn with(field: &str, value: Value) -> Value {
    let mut payload = claims();
    payload[field] = value;
    payload
}

fn without(field: &str) -> Value {
    let mut payload = claims();
    payload.as_object_mut().unwrap().remove(field);
    payload
}

fn check(payload: &Value) -> Result<Claims, VerifyError> {
    verify(&token(payload), &jwks("k1"), PROJECTS, NOW).map(|(claims, _)| claims)
}

fn project_of(payload: &Value) -> Result<&'static Project, VerifyError> {
    verify(&token(payload), &jwks("k1"), PROJECTS, NOW).map(|(_, project)| project)
}

#[test]
fn a_valid_token_proves_the_repository_and_its_owner() {
    let proven = check(&claims()).unwrap();
    assert_eq!(proven.repository, "pantheon-org/consumer");
    assert_eq!(proven.repository_owner, "pantheon-org");
}

#[test]
fn an_audience_list_is_accepted_when_it_holds_the_audience() {
    assert!(check(&with("aud", json!(["x", AUDIENCE]))).is_ok());
    assert_eq!(
        check(&with("aud", json!(["x", "y"]))),
        Err(VerifyError::Claim("the audience is not this verifier's"))
    );
}

#[test]
fn the_audience_selects_the_project_and_its_issue() {
    let scaffold = project_of(&claims()).unwrap();
    assert_eq!(scaffold.repository, "pantheon-org/pantheon-scaffold");
    assert_eq!(scaffold.issue, 556);
    assert_eq!(
        scaffold.reporters,
        Reporters::Owners(&["pantheon-org", "thoroc"])
    );
    let auditor = project_of(&with("aud", json!(AUDITOR_AUDIENCE))).unwrap();
    assert_eq!(auditor.repository, "pantheon-org/pantheon-skill-auditor");
    assert_eq!(auditor.issue, 147);
    assert_eq!(auditor.reporters, Reporters::Anyone);
}

#[test]
fn no_two_projects_share_an_audience() {
    let mut audiences: Vec<&str> = PROJECTS.iter().map(|p| p.audience).collect();
    audiences.sort_unstable();
    audiences.dedup();
    assert_eq!(audiences.len(), PROJECTS.len());
}

#[test]
fn a_token_that_names_two_projects_is_refused() {
    assert_eq!(
        project_of(&with("aud", json!([AUDIENCE, AUDITOR_AUDIENCE]))),
        Err(VerifyError::Claim("the audience is not this verifier's"))
    );
}

#[test]
fn only_a_token_that_says_public_proves_a_public_repository() {
    assert!(check(&claims()).unwrap().public);
    for visibility in ["private", "internal", "PUBLIC", ""] {
        let proven = check(&with("repository_visibility", json!(visibility))).unwrap();
        assert!(!proven.public, "{visibility:?}");
    }
    assert!(!check(&without("repository_visibility")).unwrap().public);
}

#[test]
fn the_repository_id_is_the_tokens_or_else_the_name() {
    assert_eq!(check(&claims()).unwrap().repository_id, "4242");
    let proven = check(&without("repository_id")).unwrap();
    assert_eq!(proven.repository_id, "pantheon-org/consumer");
}

#[test]
fn another_audience_a_missing_audience_or_a_wrong_issuer_is_refused() {
    let audience = Err(VerifyError::Claim("the audience is not this verifier's"));
    assert_eq!(check(&with("aud", json!("someone-else"))), audience);
    assert_eq!(check(&without("aud")), audience);
    let issuer = Err(VerifyError::Claim("the issuer is not GitHub Actions"));
    assert_eq!(check(&with("iss", json!("https://evil.example"))), issuer);
    assert_eq!(check(&without("iss")), issuer);
}

#[test]
fn expiry_and_start_are_checked_at_their_edges() {
    let expired = Err(VerifyError::Claim("the token has expired"));
    assert_eq!(check(&with("exp", json!(NOW))), expired);
    assert_eq!(check(&without("exp")), expired);
    assert!(check(&with("exp", json!(NOW + 1))).is_ok());
    let early = Err(VerifyError::Claim("the token is not valid yet"));
    assert!(check(&with("nbf", json!(NOW + SKEW))).is_ok());
    assert_eq!(check(&with("nbf", json!(NOW + SKEW + 1))), early);
    let future = Err(VerifyError::Claim("the token was issued in the future"));
    assert!(check(&with("iat", json!(NOW + SKEW))).is_ok());
    assert_eq!(check(&with("iat", json!(NOW + SKEW + 1))), future);
}

#[test]
fn a_token_that_names_no_repository_or_a_repository_outside_its_owner_is_refused() {
    let none = Err(VerifyError::Claim("it names no repository"));
    assert_eq!(check(&without("repository")), none);
    assert_eq!(check(&without("repository_owner")), none);
    assert_eq!(
        check(&with("repository", json!("someone-else/consumer"))),
        Err(VerifyError::Claim("the repository is not under its owner"))
    );
    assert_eq!(
        check(&with("repository", json!("no-slash"))),
        Err(VerifyError::Claim("the repository is not under its owner"))
    );
}

#[test]
fn a_token_signed_by_another_key_or_changed_after_signing_is_refused() {
    let forged = sign_with(
        other_key(),
        &json!({"alg": "RS256", "kid": "k1"}),
        &claims(),
    );
    assert_eq!(
        verify(&forged, &jwks("k1"), PROJECTS, NOW),
        Err(VerifyError::Signature)
    );

    let genuine = token(&claims());
    let mut parts: Vec<&str> = genuine.split('.').collect();
    let tampered_payload = b64(with("repository", json!("pantheon-org/victim")).to_string());
    parts[1] = &tampered_payload;
    assert_eq!(
        verify(&parts.join("."), &jwks("k1"), PROJECTS, NOW),
        Err(VerifyError::Signature)
    );
}

#[test]
fn only_rs256_is_honoured() {
    for alg in ["none", "HS256", "RS512", "rs256"] {
        let header = json!({"alg": alg, "kid": "k1"});
        let signed = sign_with(key(), &header, &claims());
        assert_eq!(
            verify(&signed, &jwks("k1"), PROJECTS, NOW),
            Err(VerifyError::Algorithm),
            "{alg}"
        );
    }
}

#[test]
fn an_unknown_missing_or_unusable_key_is_refused() {
    let unknown = sign_with(key(), &json!({"alg": "RS256", "kid": "nope"}), &claims());
    assert_eq!(
        verify(&unknown, &jwks("k1"), PROJECTS, NOW),
        Err(VerifyError::UnknownKey)
    );
    let no_kid = sign_with(key(), &json!({"alg": "RS256"}), &claims());
    assert_eq!(
        verify(&no_kid, &jwks("k1"), PROJECTS, NOW),
        Err(VerifyError::UnknownKey)
    );
    assert_eq!(
        verify(&token(&claims()), "not json", PROJECTS, NOW),
        Err(VerifyError::UnknownKey)
    );
    let no_modulus = json!({"keys": [{"kty": "RSA", "kid": "k1", "e": "AQAB"}]}).to_string();
    assert_eq!(
        verify(&token(&claims()), &no_modulus, PROJECTS, NOW),
        Err(VerifyError::UnknownKey)
    );
    let bad_modulus =
        json!({"keys": [{"kty": "RSA", "kid": "k1", "n": "!!", "e": "AQAB"}]}).to_string();
    assert_eq!(
        verify(&token(&claims()), &bad_modulus, PROJECTS, NOW),
        Err(VerifyError::UnknownKey)
    );
}

#[test]
fn an_empty_modulus_or_exponent_is_refused_without_a_panic() {
    let public = PublicKey::from(key());
    let n = b64(minimal(&public.n().to_be_bytes()));
    for set in [key_set("", "AQAB"), key_set(&n, "")] {
        assert_eq!(
            verify(&token(&claims()), &set, PROJECTS, NOW),
            Err(VerifyError::UnknownKey)
        );
    }
}

#[test]
fn a_key_outside_1024_to_4096_bits_is_refused_before_its_signature() {
    for bits in [512, 1023, 4097, 8192] {
        assert_eq!(
            verify(
                &token(&claims()),
                &key_set(&modulus_of(bits), "AQAB"),
                PROJECTS,
                NOW
            ),
            Err(VerifyError::UnknownKey),
            "a {bits}-bit modulus"
        );
    }
    for bits in [1024, 4096] {
        assert_eq!(
            verify(
                &token(&claims()),
                &key_set(&modulus_of(bits), "AQAB"),
                PROJECTS,
                NOW
            ),
            Err(VerifyError::Signature),
            "a {bits}-bit modulus is a usable key, so only its signature fails"
        );
    }
}

#[test]
fn a_modulus_with_a_leading_zero_byte_still_verifies() {
    let public = PublicKey::from(key());
    let mut n = vec![0];
    n.extend(minimal(&public.n().to_be_bytes()));
    let set = key_set(&b64(n), &b64(minimal(&public.e().to_be_bytes())));
    assert_eq!(
        verify(&token(&claims()), &set, PROJECTS, NOW).map(|(claims, _)| claims),
        Ok(proven())
    );
}

#[test]
fn a_malformed_token_is_refused_without_a_panic() {
    let good = token(&claims());
    for bad in ["", "a", "a.b", "a.b.c.d", "!.!.!"] {
        assert!(
            matches!(
                verify(bad, &jwks("k1"), PROJECTS, NOW),
                Err(VerifyError::Malformed(_))
            ),
            "{bad}"
        );
    }
    let (head, rest) = good.split_once('.').unwrap();
    let not_json_header = format!("{}.{rest}", b64("not json"));
    assert_eq!(
        verify(&not_json_header, &jwks("k1"), PROJECTS, NOW),
        Err(VerifyError::Malformed("the header is not JSON"))
    );
    let bad_signature = format!("{head}.{}.!!", rest.split('.').next().unwrap());
    assert_eq!(
        verify(&bad_signature, &jwks("k1"), PROJECTS, NOW),
        Err(VerifyError::Malformed("the signature"))
    );
    let short_signature = format!(
        "{head}.{}.{}",
        rest.split('.').next().unwrap(),
        b64("short")
    );
    assert_eq!(
        verify(&short_signature, &jwks("k1"), PROJECTS, NOW),
        Err(VerifyError::Signature)
    );
}

#[test]
fn a_signed_payload_that_is_not_json_is_malformed() {
    let header = json!({"alg": "RS256", "kid": "k1"});
    let signed = format!("{}.{}", b64(header.to_string()), b64("not json"));
    let signature = SigningKey::<Sha256>::new(key().clone()).sign(signed.as_bytes());
    let token = format!("{signed}.{}", b64(signature.to_bytes()));
    assert_eq!(
        verify(&token, &jwks("k1"), PROJECTS, NOW),
        Err(VerifyError::Malformed("the payload is not JSON"))
    );
}

#[test]
fn every_refusal_says_which_rule_without_echoing_the_token() {
    let secret_looking = "eyJhbGciOiJSUzI1NiJ9.secret.secret";
    let message = verify(secret_looking, &jwks("k1"), PROJECTS, NOW)
        .unwrap_err()
        .to_string();
    assert!(!message.contains("secret"), "{message}");
    for error in [
        VerifyError::Malformed("x"),
        VerifyError::Algorithm,
        VerifyError::UnknownKey,
        VerifyError::Signature,
        VerifyError::Claim("x"),
    ] {
        assert!(!error.to_string().is_empty());
    }
}

#[test]
fn the_app_token_input_names_the_app_and_lives_nine_minutes() {
    let input = signing_input("6275480", NOW);
    let parts: Vec<&str> = input.split('.').collect();
    assert_eq!(parts.len(), 2);
    let header: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
    assert_eq!(header, json!({"alg": "RS256", "typ": "JWT"}));
    let payload: Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
    assert_eq!(payload["iss"], "6275480");
    assert_eq!(payload["iat"], NOW - 60);
    assert_eq!(payload["exp"], NOW + LIFETIME);
    assert_eq!(signing_input("1", 10)[..].split('.').count(), 2);
}

fn proven() -> Claims {
    Claims {
        repository: "pantheon-org/consumer".to_owned(),
        repository_owner: "pantheon-org".to_owned(),
        repository_id: "4242".to_owned(),
        public: true,
    }
}

fn project(audience: &str) -> &'static Project {
    PROJECTS.iter().find(|p| p.audience == audience).unwrap()
}

fn scaffold() -> &'static Project {
    project(AUDIENCE)
}

fn auditor() -> &'static Project {
    project(AUDITOR_AUDIENCE)
}

#[test]
fn a_report_for_the_proven_repository_becomes_one_fenced_comment() {
    let body = r#"{"repository":"pantheon-org/consumer","schema_version":1}"#;
    let text = comment(body, &proven(), scaffold()).unwrap();
    assert!(text.starts_with("Adoption report\n\n```json\n{"), "{text}");
    assert!(text.ends_with("}\n```\n"), "{text}");
    assert_eq!(text.matches("```").count(), 2);
    let inside = text
        .split("```json\n")
        .nth(1)
        .unwrap()
        .split("\n```")
        .next()
        .unwrap();
    let parsed: Value = serde_json::from_str(inside).unwrap();
    assert_eq!(parsed["repository"], "pantheon-org/consumer");
}

#[test]
fn a_report_for_another_repository_is_refused() {
    let body = r#"{"repository":"pantheon-org/victim"}"#;
    assert_eq!(
        comment(body, &proven(), scaffold()),
        Err(RequestError::RepositoryMismatch)
    );
    assert_eq!(
        comment("{}", &proven(), scaffold()),
        Err(RequestError::RepositoryMismatch)
    );
    assert_eq!(
        comment(r#"{"repository":7}"#, &proven(), scaffold()),
        Err(RequestError::RepositoryMismatch)
    );
}

#[test]
fn an_owner_the_verifier_does_not_serve_is_refused() {
    let stranger = Claims {
        repository: "stranger/consumer".to_owned(),
        repository_owner: "stranger".to_owned(),
        ..proven()
    };
    assert_eq!(
        comment(
            r#"{"repository":"stranger/consumer"}"#,
            &stranger,
            scaffold()
        ),
        Err(RequestError::OwnerNotAllowed)
    );
    assert_eq!(
        comment(
            r#"{"repository":"pantheon-org/consumer"}"#,
            &proven(),
            &Project {
                reporters: Reporters::Owners(&[]),
                ..*scaffold()
            }
        ),
        Err(RequestError::OwnerNotAllowed)
    );
}

#[test]
fn a_body_over_the_cap_or_that_is_not_an_object_is_refused() {
    let head = r#"{"repository":"pantheon-org/consumer","pad":""#;
    let tail = r#""}"#;
    let exactly = format!(
        "{head}{}{tail}",
        "x".repeat(MAX_BODY_BYTES - head.len() - tail.len())
    );
    assert_eq!(exactly.len(), MAX_BODY_BYTES);
    assert!(comment(&exactly, &proven(), scaffold()).is_ok());
    let over = format!(
        "{head}{}{tail}",
        "x".repeat(MAX_BODY_BYTES - head.len() - tail.len() + 1)
    );
    assert_eq!(
        comment(&over, &proven(), scaffold()),
        Err(RequestError::TooLarge)
    );
    for bad in ["[]", "\"text\"", "7", "null", "{", ""] {
        assert_eq!(
            comment(bad, &proven(), scaffold()),
            Err(RequestError::NotAnObject),
            "{bad}"
        );
    }
}

#[test]
fn a_body_that_would_break_out_of_the_code_fence_is_refused() {
    let body = json!({"repository": "pantheon-org/consumer", "note": "```\n@someone"}).to_string();
    assert_eq!(
        comment(&body, &proven(), scaffold()),
        Err(RequestError::Fence)
    );
}

#[test]
fn every_request_refusal_has_a_message() {
    for error in [
        RequestError::TooLarge,
        RequestError::NotAnObject,
        RequestError::RepositoryMismatch,
        RequestError::OwnerNotAllowed,
        RequestError::NotAgreed,
        RequestError::Fence,
    ] {
        assert!(!error.to_string().is_empty());
    }
}

#[test]
fn any_owner_may_report_to_a_project_open_to_anyone() {
    let stranger = Claims {
        repository: "stranger/consumer".to_owned(),
        repository_owner: "stranger".to_owned(),
        ..proven()
    };
    let text = comment(
        r#"{"repository":"stranger/consumer"}"#,
        &stranger,
        auditor(),
    )
    .unwrap();
    assert!(text.contains("stranger/consumer"), "{text}");
}

#[test]
fn a_repository_that_is_not_public_has_to_agree_to_be_named() {
    let hidden = Claims {
        public: false,
        ..proven()
    };
    let report = |agrees: Value| {
        json!({"repository": "pantheon-org/consumer", "name_private_repository": agrees})
            .to_string()
    };
    for body in [
        r#"{"repository":"pantheon-org/consumer"}"#.to_owned(),
        report(json!(false)),
        report(json!("true")),
    ] {
        let refused = comment(&body, &hidden, auditor());
        assert_eq!(refused, Err(RequestError::NotAgreed), "{body}");
        let message = refused.unwrap_err().to_string();
        assert!(!message.contains("consumer"), "{message}");
    }
    assert!(comment(&report(json!(true)), &hidden, auditor()).is_ok());
}

#[test]
fn a_private_repository_of_a_listed_owner_reports_to_the_scaffold_as_before() {
    let hidden = Claims {
        public: false,
        ..proven()
    };
    let body = r#"{"repository":"pantheon-org/consumer"}"#;
    assert!(comment(body, &hidden, scaffold()).is_ok());
}
