//! RS256 signing with the platform's WebCrypto, so the App's private key never enters Rust code (`rsa`'s private-key operations are not
//! constant time, RUSTSEC-2023-0071). The key is a PKCS#8 PEM, which is what WebCrypto imports; GitHub's download is PKCS#1, so the guide
//! converts it once with `openssl pkcs8 -topk8 -nocrypt`.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use js_sys::{Array, Object, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Crypto, CryptoKey};

fn subtle() -> Result<web_sys::SubtleCrypto, String> {
    let crypto = Reflect::get(&js_sys::global(), &JsValue::from_str("crypto"))
        .map_err(|_| "no WebCrypto in this runtime".to_owned())?;
    Ok(crypto.unchecked_into::<Crypto>().subtle())
}

/// The DER bytes inside a PEM block. Whitespace and the BEGIN/END lines are dropped; nothing of the key is put in an error.
fn der(pem: &str) -> Result<Vec<u8>, String> {
    let body: String = pem
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect();
    STANDARD
        .decode(body)
        .map_err(|_| "the App key is not a PKCS#8 PEM".to_owned())
}

/// `signing_input` signed with the PKCS#8 PEM key, as `signing_input.signature`.
pub async fn sign_jwt(signing_input: &str, pem: &str) -> Result<String, String> {
    let subtle = subtle()?;
    let algorithm = Object::new();
    let set = |key: &str, value: &str| {
        Reflect::set(
            &algorithm,
            &JsValue::from_str(key),
            &JsValue::from_str(value),
        )
    };
    set("name", "RSASSA-PKCS1-v1_5").map_err(|_| "cannot build the algorithm".to_owned())?;
    set("hash", "SHA-256").map_err(|_| "cannot build the algorithm".to_owned())?;
    let usages = Array::of1(&JsValue::from_str("sign"));
    let key_bytes = Uint8Array::from(der(pem)?.as_slice());
    let imported = subtle
        .import_key_with_object("pkcs8", &key_bytes, &algorithm, false, &usages)
        .map_err(|_| "the App key could not be imported".to_owned())?;
    let key: CryptoKey = JsFuture::from(imported)
        .await
        .map_err(|_| "the App key is not a usable PKCS#8 RSA key".to_owned())?
        .unchecked_into();
    let data = signing_input.as_bytes().to_vec();
    let signed = subtle
        .sign_with_str_and_u8_array("RSASSA-PKCS1-v1_5", &key, &data)
        .map_err(|_| "signing failed".to_owned())?;
    let buffer = JsFuture::from(signed)
        .await
        .map_err(|_| "signing failed".to_owned())?;
    let signature = Uint8Array::new(&buffer).to_vec();
    Ok(format!(
        "{signing_input}.{}",
        URL_SAFE_NO_PAD.encode(signature)
    ))
}
