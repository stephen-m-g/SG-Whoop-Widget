//! WHOOP's v2 API: the last week of recovery, sleep and strain.

use std::time::{Duration, Instant};

use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tauri::{AppHandle, Emitter, State, async_runtime::Mutex};

use crate::login::{self, Keys};

const API: &str = "https://api.prod.whoop.com/developer/v2";
const TOKEN_URL: &str = "https://api.prod.whoop.com/oauth/oauth2/token";

/// Errors are messages for the UI to show.
type Result<T> = std::result::Result<T, String>;

pub struct Whoop {
    http: Client,
    /// Held while refreshing. Each refresh token works once, so two requests
    /// must never spend the same one.
    access: Mutex<Option<Access>>,
}

struct Access {
    token: String,
    expires: Instant,
}

/// What the user has to do before there's data to show.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Setup {
    Keys,
    Login,
    Ready,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct Page<T> {
    records: Vec<T>,
}

/// A WHOOP day, which runs from falling asleep to falling asleep again.
/// In each record `score` is missing until WHOOP has worked it out.
#[derive(Deserialize)]
struct Cycle {
    id: i64,
    start: String,
    score: Option<CycleScore>,
}

#[derive(Deserialize)]
struct CycleScore {
    strain: f64,
    kilojoule: f64,
}

#[derive(Deserialize)]
struct Recovery {
    cycle_id: i64,
    score: Option<RecoveryScore>,
}

#[derive(Deserialize)]
struct RecoveryScore {
    recovery_score: f64,
    resting_heart_rate: f64,
    hrv_rmssd_milli: f64,
}

#[derive(Deserialize)]
struct Sleep {
    cycle_id: Option<i64>,
    end: String,
    nap: bool,
    score: Option<SleepScore>,
}

#[derive(Deserialize)]
struct SleepScore {
    stage_summary: Stages,
}

#[derive(Deserialize)]
struct Stages {
    total_light_sleep_time_milli: i64,
    total_slow_wave_sleep_time_milli: i64,
    total_rem_sleep_time_milli: i64,
}

/// In the kind of calorie that food is labelled with.
const KILOJOULES_PER_CALORIE: f64 = 4.184;

/// A day as the UI wants it.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    /// When the day's sleep began, which is often the evening before.
    start: String,
    woke: Option<String>,
    recovery: Option<f64>,
    hrv_ms: Option<f64>,
    resting_bpm: Option<f64>,
    asleep_ms: Option<i64>,
    strain: Option<f64>,
    calories: Option<f64>,
}

impl Whoop {
    pub fn new() -> Self {
        Self {
            http: Client::builder()
                .timeout(Duration::from_secs(15))
                .build()
                .expect("HTTP client"),
            access: Mutex::new(None),
        }
    }

    /// Trades a login code or refresh token for an access token. `Ok(None)` means
    /// WHOOP turned that code or refresh token down.
    async fn request_token(&self, keys: &Keys, grant: &[(&str, &str)]) -> Result<Option<Access>> {
        let mut form = vec![("client_id", &*keys.id), ("client_secret", &*keys.secret)];
        form.extend(grant);
        let response = self
            .http
            .post(TOKEN_URL)
            .form(&form)
            .send()
            .await
            .map_err(offline)?;
        match response.status() {
            status if status.is_success() => {}
            StatusCode::BAD_REQUEST => return Ok(None),
            StatusCode::UNAUTHORIZED => {
                return Err("WHOOP doesn't accept this client secret. Copy it again.".into());
            }
            status => return Err(format!("WHOOP login failed ({status}). Try again shortly.")),
        }
        let tokens: TokenResponse = response.json().await.map_err(unexpected)?;
        // The old one is already dead, so save its replacement before anything else.
        if let Some(refresh_token) = tokens.refresh_token {
            login::remember(&refresh_token)?;
        }
        Ok(Some(Access {
            token: tokens.access_token,
            // Renew a minute early, so a token can't expire mid-request.
            expires: Instant::now() + Duration::from_secs(tokens.expires_in.saturating_sub(60)),
        }))
    }

    /// Makes sure WHOOP accepts both keys, by trading in a made-up login code.
    /// WHOOP looks at the keys first, so good ones only get the code turned down.
    async fn check_keys(&self, keys: &Keys) -> Result<()> {
        login::check_app(&keys.id).await?;
        self.request_token(
            keys,
            &[
                ("grant_type", "authorization_code"),
                ("code", "checking-the-keys"),
                ("redirect_uri", login::REDIRECT_URI),
            ],
        )
        .await?;
        Ok(())
    }

    /// `rejected` is a token that WHOOP just refused, so it isn't used again.
    async fn token(&self, app: &AppHandle, rejected: Option<&str>) -> Result<String> {
        let mut access = self.access.lock().await;
        if let Some(current) = access
            .as_ref()
            .filter(|a| a.expires > Instant::now() && Some(&*a.token) != rejected)
        {
            return Ok(current.token.clone());
        }
        *access = None;
        let (Some(keys), Some(refresh_token)) = (login::keys()?, login::refresh_token()?) else {
            return Err("Connect WHOOP first.".into());
        };
        let renewed = self
            .request_token(
                &keys,
                &[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", &refresh_token),
                    ("scope", "offline"),
                ],
            )
            .await?;
        let Some(renewed) = renewed else {
            login::forget()?;
            announce(app);
            return Err("Your WHOOP login has expired. Connect again.".into());
        };
        Ok(access.insert(renewed).token.clone())
    }

    async fn records<T: DeserializeOwned>(
        &self,
        app: &AppHandle,
        path: &str,
        limit: u8,
    ) -> Result<Vec<T>> {
        let get = |token: String| {
            self.http
                .get(format!("{API}{path}"))
                .query(&[("limit", limit)])
                .bearer_auth(token)
                .send()
        };
        let token = self.token(app, None).await?;
        let mut response = get(token.clone()).await.map_err(offline)?;
        if response.status() == StatusCode::UNAUTHORIZED {
            let token = self.token(app, Some(&token)).await?;
            response = get(token).await.map_err(offline)?;
        }
        match response.status() {
            status if status.is_success() => {}
            StatusCode::TOO_MANY_REQUESTS => return Err("WHOOP is busy. Trying again soon.".into()),
            status => return Err(format!("WHOOP had a problem ({status}).")),
        }
        let page: Page<T> = response.json().await.map_err(unexpected)?;
        Ok(page.records)
    }
}

fn offline(_: reqwest::Error) -> String {
    "Can't reach WHOOP.".into()
}

fn unexpected(_: reqwest::Error) -> String {
    "WHOOP sent something unexpected.".into()
}

fn current_setup() -> Result<Setup> {
    Ok(if login::keys()?.is_none() {
        Setup::Keys
    } else if login::refresh_token()?.is_none() {
        Setup::Login
    } else {
        Setup::Ready
    })
}

/// Tells the UI that the setup may have changed.
fn announce(app: &AppHandle) {
    if let Ok(setup) = current_setup() {
        let _ = app.emit("setup", setup);
    }
}

/// Lines each cycle up with its recovery and night's sleep, oldest first.
fn combine(cycles: Vec<Cycle>, recoveries: &[Recovery], sleeps: &[Sleep]) -> Vec<Day> {
    let day = |cycle: Cycle| {
        let recovery = recoveries
            .iter()
            .find(|r| r.cycle_id == cycle.id)
            .and_then(|r| r.score.as_ref());
        let sleep = sleeps
            .iter()
            .find(|s| !s.nap && s.cycle_id == Some(cycle.id));
        Day {
            start: cycle.start,
            woke: sleep.map(|s| s.end.clone()),
            recovery: recovery.map(|r| r.recovery_score),
            hrv_ms: recovery.map(|r| r.hrv_rmssd_milli),
            resting_bpm: recovery.map(|r| r.resting_heart_rate),
            asleep_ms: sleep.and_then(|s| s.score.as_ref()).map(|s| {
                let stages = &s.stage_summary;
                stages.total_light_sleep_time_milli
                    + stages.total_slow_wave_sleep_time_milli
                    + stages.total_rem_sleep_time_milli
            }),
            strain: cycle.score.as_ref().map(|s| s.strain),
            calories: cycle.score.map(|s| s.kilojoule / KILOJOULES_PER_CALORIE),
        }
    };
    cycles.into_iter().rev().map(day).collect()
}

#[tauri::command]
pub fn setup() -> Result<Setup> {
    current_setup()
}

#[tauri::command]
pub async fn save_keys(
    app: AppHandle,
    whoop: State<'_, Whoop>,
    id: String,
    secret: String,
) -> Result<()> {
    let keys = Keys {
        id: id.trim().into(),
        secret: secret.trim().into(),
    };
    if keys.id.is_empty() || keys.secret.is_empty() {
        return Err("Enter both the Client ID and the secret.".into());
    }
    whoop.check_keys(&keys).await?;
    login::remember_keys(&keys)?;
    announce(&app);
    Ok(())
}

#[tauri::command]
pub fn open_dashboard(app: AppHandle) -> Result<()> {
    login::open_dashboard(&app)
}

#[tauri::command]
pub async fn connect(app: AppHandle, whoop: State<'_, Whoop>) -> Result<()> {
    let keys = login::keys()?.ok_or("Add your WHOOP keys first.")?;
    let code = login::ask_in_browser(&app, &keys.id).await?;
    let access = whoop
        .request_token(
            &keys,
            &[
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("redirect_uri", login::REDIRECT_URI),
            ],
        )
        .await?
        .ok_or("WHOOP turned down the sign-in. Try again.")?;
    *whoop.access.lock().await = Some(access);
    announce(&app);
    Ok(())
}

pub async fn disconnect(app: &AppHandle, whoop: &Whoop) -> Result<()> {
    let mut access = whoop.access.lock().await;
    login::forget()?;
    *access = None;
    announce(app);
    Ok(())
}

#[tauri::command]
pub async fn week(app: AppHandle, whoop: State<'_, Whoop>) -> Result<Vec<Day>> {
    let (cycles, recoveries, sleeps) = tokio::try_join!(
        whoop.records(&app, "/cycle", 7),
        whoop.records(&app, "/recovery", 10),
        // More than a week's worth, as naps are listed too.
        whoop.records(&app, "/activity/sleep", 25),
    )?;
    Ok(combine(cycles, &recoveries, &sleeps))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trimmed from the sample responses in WHOOP's API docs.
    #[test]
    fn lines_up_a_day_and_leaves_gaps_for_missing_scores() {
        let cycles: Page<Cycle> = serde_json::from_str(
            r#"{"records": [
                {"id": 2, "start": "2026-12-29T04:00:00.000Z", "score_state": "PENDING_SCORE"},
                {"id": 1, "start": "2026-12-28T04:00:00.000Z", "end": "2026-12-29T04:00:00.000Z",
                 "score_state": "SCORED", "score": {"strain": 5.25, "kilojoule": 8368.0,
                 "average_heart_rate": 68, "max_heart_rate": 141}}
            ], "next_token": "x"}"#,
        )
        .unwrap();
        let recoveries: Page<Recovery> = serde_json::from_str(
            r#"{"records": [{"cycle_id": 1, "sleep_id": "a", "score_state": "SCORED",
                "score": {"user_calibrating": false, "recovery_score": 44, "resting_heart_rate": 64,
                "hrv_rmssd_milli": 31.8, "spo2_percentage": 95.7, "skin_temp_celsius": 33.7}}]}"#,
        )
        .unwrap();
        let sleeps: Page<Sleep> = serde_json::from_str(
            r#"{"records": [
                {"cycle_id": 1, "end": "2026-12-28T20:00:00.000Z", "nap": true},
                {"cycle_id": 1, "end": "2026-12-28T12:00:00.000Z", "nap": false, "score":
                 {"stage_summary": {"total_in_bed_time_milli": 9, "total_light_sleep_time_milli": 3,
                  "total_slow_wave_sleep_time_milli": 2, "total_rem_sleep_time_milli": 1}}}
            ]}"#,
        )
        .unwrap();

        let days = combine(cycles.records, &recoveries.records, &sleeps.records);
        assert_eq!(
            days,
            [
                Day {
                    start: "2026-12-28T04:00:00.000Z".into(),
                    woke: Some("2026-12-28T12:00:00.000Z".into()),
                    recovery: Some(44.0),
                    hrv_ms: Some(31.8),
                    resting_bpm: Some(64.0),
                    asleep_ms: Some(6),
                    strain: Some(5.25),
                    calories: Some(2000.0),
                },
                Day {
                    start: "2026-12-29T04:00:00.000Z".into(),
                    woke: None,
                    recovery: None,
                    hrv_ms: None,
                    resting_bpm: None,
                    asleep_ms: None,
                    strain: None,
                    calories: None,
                },
            ]
        );
    }
}
