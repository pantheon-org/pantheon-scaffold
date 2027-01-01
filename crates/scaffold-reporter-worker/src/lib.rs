//! The adoption verifier, as a Cloudflare Worker (ADR-0045, #553), for every project in `scaffold_reporter_verify::project` (ADR-0104).
//!
//! A consumer's job sends its report with the GitHub OIDC token of the run as the bearer. This Worker checks the token and the report with
//! `scaffold-reporter-verify`, then posts the report as a comment on the "Adoption reports" issue of the project the token names, under the
//! reporter App. The App's private key is a secret of this Worker and nowhere else: a consumer holds none.

mod app;
mod gate;
mod sign;

use gate::Gate;
use scaffold_reporter_verify::project::{PROJECTS, Reporters};
use scaffold_reporter_verify::{jwt, request};
use worker::{Context, Env, Request, Response, event};

const JWKS_URL: &str = "https://token.actions.githubusercontent.com/.well-known/jwks";

/// The status and the one-line reason for a refused request. The reason never echoes the token or the body.
struct Refusal(u16, String);

fn now() -> u64 {
    // A clock before 1970 would be a broken runtime; zero then makes every token look expired rather than panicking.
    (js_sys::Date::now() / 1000.0).max(0.0) as u64
}

fn bearer(request: &Request) -> Result<String, Refusal> {
    let header = request
        .headers()
        .get("Authorization")
        .ok()
        .flatten()
        .unwrap_or_default();
    header
        .strip_prefix("Bearer ")
        .map(str::to_owned)
        .filter(|token| !token.is_empty())
        .ok_or_else(|| {
            Refusal(
                401,
                "send the job's OIDC token as a Bearer token".to_owned(),
            )
        })
}

fn status_of(error: &request::RequestError) -> u16 {
    match error {
        request::RequestError::TooLarge => 413,
        request::RequestError::OwnerNotAllowed | request::RequestError::NotAgreed => 403,
        request::RequestError::NotAnObject
        | request::RequestError::RepositoryMismatch
        | request::RequestError::Fence => 400,
    }
}

async fn handle(mut incoming: Request, env: &Env) -> Result<(), Refusal> {
    if incoming.method() != worker::Method::Post {
        return Err(Refusal(405, "POST a report".to_owned()));
    }
    let token = bearer(&incoming)?;
    let body = incoming
        .text()
        .await
        .map_err(|_| Refusal(400, "the body is not text".to_owned()))?;
    if body.len() > request::MAX_BODY_BYTES {
        return Err(Refusal(413, "the report is too large".to_owned()));
    }
    let jwks = app::get_text(JWKS_URL)
        .await
        .map_err(|_| Refusal(502, "GitHub's signing keys could not be fetched".to_owned()))?;
    let now = now();
    let (claims, project) = jwt::verify(&token, &jwks, PROJECTS, now)
        .map_err(|error| Refusal(401, error.to_string()))?;
    let comment = request::comment(&body, &claims, project)
        .map_err(|error| Refusal(status_of(&error), error.to_string()))?;
    if project.reporters != Reporters::Anyone {
        return app::post_comment(env, project, &comment, now)
            .await
            .map_err(|error| Refusal(502, error));
    }
    let failed = |_| Refusal(503, "the daily limit could not be checked".to_owned());
    let gate = Gate::open(env, project.audience, &claims.repository_id, now).map_err(failed)?;
    if !gate.claim().await.map_err(failed)? {
        return Err(Refusal(
            429,
            "this repository already reported today".to_owned(),
        ));
    }
    if let Err(error) = app::post_comment(env, project, &comment, now).await {
        gate.release().await;
        return Err(Refusal(502, error));
    }
    Ok(())
}

#[event(fetch)]
async fn fetch(incoming: Request, env: Env, _context: Context) -> worker::Result<Response> {
    match handle(incoming, &env).await {
        Ok(()) => {
            Response::from_json(&serde_json::json!({"accepted": true})).map(|r| r.with_status(202))
        }
        Err(Refusal(status, reason)) => {
            Response::from_json(&serde_json::json!({"accepted": false, "reason": reason}))
                .map(|r| r.with_status(status))
        }
    }
}
