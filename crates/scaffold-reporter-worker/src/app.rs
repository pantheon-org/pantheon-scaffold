//! The calls to GitHub's API: the installation token of the reporter App, and the comment. Every request carries a `User-Agent`, which
//! GitHub requires.

use scaffold_reporter_verify::app::signing_input;
use serde::Deserialize;
use wasm_bindgen::JsValue;
use worker::{Env, Fetch, Headers, Method, Request, RequestInit};

use crate::sign::sign_jwt;

const API: &str = "https://api.github.com";

fn headers(authorization: Option<&str>) -> Result<Headers, String> {
    let headers = Headers::new();
    let set = |name: &str, value: &str| headers.set(name, value).map_err(|e| e.to_string());
    set("User-Agent", "pantheon-scaffold-adoption")?;
    set("Accept", "application/vnd.github+json")?;
    set("X-GitHub-Api-Version", "2022-11-28")?;
    if let Some(value) = authorization {
        set("Authorization", value)?;
    }
    Ok(headers)
}

async fn send(
    method: Method,
    url: &str,
    authorization: Option<&str>,
    body: Option<String>,
) -> Result<String, String> {
    let mut init = RequestInit::new();
    init.with_method(method.clone())
        .with_headers(headers(authorization)?);
    if let Some(text) = body {
        init.with_body(Some(JsValue::from_str(&text)));
    }
    let request = Request::new_with_init(url, &init).map_err(|e| e.to_string())?;
    let mut response = Fetch::Request(request)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = response.status_code();
    let text = response.text().await.map_err(|e| e.to_string())?;
    if (200..300).contains(&status) {
        Ok(text)
    } else {
        // The status only: GitHub's error text can name what was asked, and nothing of it is sent back to the consumer.
        Err(format!("GitHub answered {status} for {method:?} {url}"))
    }
}

/// A GET without credentials, for the public signing keys.
pub async fn get_text(url: &str) -> Result<String, String> {
    send(Method::Get, url, None, None).await
}

#[derive(Deserialize)]
struct Installation {
    id: u64,
}

#[derive(Deserialize)]
struct AccessToken {
    token: String,
}

/// Posts `comment` on the reports issue, under a token of the App for one repository and Issues write only.
pub async fn post_comment(env: &Env, comment: &str, now: u64) -> Result<(), String> {
    let secret = |name: &str| {
        env.secret(name)
            .map(|value| value.to_string())
            .map_err(|_| format!("the secret {name} is not set"))
    };
    let var = |name: &str| {
        env.var(name)
            .map(|value| value.to_string())
            .map_err(|_| format!("the variable {name} is not set"))
    };
    let (app_id, key) = (secret("APP_ID")?, secret("APP_KEY")?);
    let (repository, issue) = (var("TARGET_REPOSITORY")?, var("ISSUE_NUMBER")?);
    let app_jwt = sign_jwt(&signing_input(&app_id, now), &key).await?;
    let as_app = format!("Bearer {app_jwt}");
    let installation: Installation = serde_json::from_str(
        &send(
            Method::Get,
            &format!("{API}/repos/{repository}/installation"),
            Some(&as_app),
            None,
        )
        .await?,
    )
    .map_err(|_| "GitHub's installation answer was not understood".to_owned())?;
    let name = repository.rsplit('/').next().unwrap_or(&repository);
    let access: AccessToken = serde_json::from_str(
        &send(
            Method::Post,
            &format!("{API}/app/installations/{}/access_tokens", installation.id),
            Some(&as_app),
            Some(
                serde_json::json!({"repositories": [name], "permissions": {"issues": "write"}})
                    .to_string(),
            ),
        )
        .await?,
    )
    .map_err(|_| "GitHub's token answer was not understood".to_owned())?;
    send(
        Method::Post,
        &format!("{API}/repos/{repository}/issues/{issue}/comments"),
        Some(&format!("Bearer {}", access.token)),
        Some(serde_json::json!({ "body": comment }).to_string()),
    )
    .await
    .map(|_| ())
}
