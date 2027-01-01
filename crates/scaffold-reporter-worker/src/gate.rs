//! The daily gate: one comment per repository per day, for the projects that accept reports from anyone (ADR-0104). Each comment starts a
//! workflow run in the project's repository, so a repeat has to stop here and not in the receiver. A Durable Object handles the requests of
//! one repository one at a time, so two reports that arrive together cannot both pass.

use worker::{DurableObject, Env, Request, Response, Result, State, durable_object};

const DAY: &str = "day";

/// The day, in days since the epoch, on which one repository last reported to one project.
#[durable_object]
pub struct DailyGate {
    state: State,
}

impl std::fmt::Debug for DailyGate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DailyGate").finish_non_exhaustive()
    }
}

impl DurableObject for DailyGate {
    fn new(state: State, _env: Env) -> Self {
        Self { state }
    }

    /// `/claim/<day>` answers 200 and takes the day, or 409 when it is taken; `/release/<day>` gives it back.
    async fn fetch(&self, request: Request) -> Result<Response> {
        let path = request.path();
        let storage = self.state.storage();
        match path.trim_start_matches('/').split_once('/') {
            Some(("claim", day)) => {
                if storage.get::<String>(DAY).await?.as_deref() == Some(day) {
                    return Response::error("taken", 409);
                }
                storage.put(DAY, day).await?;
                Response::ok("claimed")
            }
            Some(("release", _)) => {
                storage.delete(DAY).await?;
                Response::ok("released")
            }
            _ => Response::error("unknown", 404),
        }
    }
}

/// One repository's gate on one day.
pub struct Gate {
    stub: worker::Stub,
    day: u64,
}

impl Gate {
    /// The gate of the repository with `repository_id` for the project of `audience`, on the UTC day that holds `now`.
    pub fn open(env: &Env, audience: &str, repository_id: &str, now: u64) -> Result<Self> {
        let stub = env
            .durable_object("DAILY_GATE")?
            .get_by_name(&format!("{audience}:{repository_id}"))?;
        Ok(Self {
            stub,
            day: now / 86_400,
        })
    }

    async fn ask(&self, verb: &str) -> Result<u16> {
        // The host is not looked up: a stub's request goes to its object.
        let url = format!("https://gate/{verb}/{}", self.day);
        Ok(self.stub.fetch_with_str(&url).await?.status_code())
    }

    /// Takes the day; `false` when the repository already reported on it.
    pub async fn claim(&self) -> Result<bool> {
        match self.ask("claim").await? {
            200 => Ok(true),
            409 => Ok(false),
            status => Err(worker::Error::RustError(format!(
                "the gate answered {status}"
            ))),
        }
    }

    /// Gives the day back after a report that could not be posted, so the repository can try again.
    pub async fn release(&self) {
        // A failure here costs the repository one day's report, and the sender already gets the error that matters.
        let _ = self.ask("release").await;
    }
}
