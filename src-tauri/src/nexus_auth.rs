// Nexus Mods sign-in through OAuth 2.0 with PKCE, as Nexus requires for public applications.
// See https://modding.wiki/en/api/oauth2-guide.
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::Emitter;

const AUTHORIZE_URL: &str = "https://users.nexusmods.com/oauth/authorize";
const TOKEN_URL: &str = "https://users.nexusmods.com/oauth/token";
const REVOKE_URL: &str = "https://users.nexusmods.com/oauth/revoke";
// The registration Nexus Mods issued. The Manager is a public client: it proves each sign-in with
// PKCE and carries no client secret, which anyone could read out of the executable.
const CLIENT_ID: &str = "modstoke";
const REDIRECT_URI: &str = "modstoke://oauth/nexus/callback";
const SCOPE: &str = "openid public";
const CREDENTIAL_SERVICE: &str = "Modstoke Manager";
const REFRESH_TOKEN_ACCOUNT: &str = "nexusmods-refresh-token";
// Earlier builds stored a personal API key here. It is removed, never read.
const LEGACY_SERVICE: &str = "OpenACAI Mod Manager";
const LEGACY_KEY_ACCOUNT: &str = "nexusmods-api-key";
// How long a sign-in started in the browser may take to come back.
const SIGN_IN_WINDOW: Duration = Duration::from_secs(10 * 60);
// Tokens are refreshed this much early, so no request leaves with one about to expire.
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);

struct PendingSignIn {
    attempt: u64,
    state: String,
    verifier: String,
    started: Instant,
    sign_outs: u64,
}

// The refresh token is kept here as well as in Credential Manager, so a rotated token still works
// for this session if saving it fails.
struct Session {
    access_token: String,
    refresh_token: String,
    refresh_after: Instant,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
}

#[derive(Deserialize)]
struct OAuthError {
    error: Option<String>,
    error_description: Option<String>,
}

enum TokenFailure {
    // Nexus refused the code, the refresh token or the client, with its reason.
    Refused(String),
    Failed(String),
}

#[derive(Serialize)]
pub struct SignInStarted {
    attempt: u64,
    url: String,
    opened: bool,
}

// Events carry the attempt they belong to, so the page can tell an earlier attempt's result apart
// from the one it is waiting for.
#[derive(Clone, Serialize)]
struct SignInFinished {
    attempt: u64,
    error: Option<String>,
}

#[derive(Clone, Serialize)]
struct SignInReceived {
    attempt: u64,
}

static PENDING: Mutex<Option<PendingSignIn>> = Mutex::new(None);
// Counts sign-outs, so a sign-in that finishes after one is thrown away.
static SIGN_OUTS: AtomicU64 = AtomicU64::new(0);
static ATTEMPTS: AtomicU64 = AtomicU64::new(0);
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

// One lock covers the session and the saved refresh token, for sign-in, refresh and sign-out alike.
fn session() -> &'static tauri::async_runtime::Mutex<Option<Session>> {
    static SESSION: OnceLock<tauri::async_runtime::Mutex<Option<Session>>> = OnceLock::new();
    SESSION.get_or_init(|| tauri::async_runtime::Mutex::new(None))
}

// Lets the Nexus page hear when Nexus ends the sign-in, for example after the player revokes access.
pub fn remember_app(app: &tauri::AppHandle) {
    let _ = APP.set(app.clone());
}

// Opens the Nexus Mods sign-in page in the player's browser. After approval Nexus shows a page whose
// Continue link is the modstoke:// callback, which a second launch of the Manager passes to
// receive_arguments. Its copy button offers the same code for nexus_finish_sign_in.
#[tauri::command]
pub fn nexus_begin_sign_in() -> Result<SignInStarted, String> {
    // RFC 7636 asks for a 43 to 128 character verifier; 32 random bytes encode to 43.
    let verifier = random_text(32)?;
    let state = random_text(16)?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let url = reqwest::Url::parse_with_params(
        AUTHORIZE_URL,
        [
            ("client_id", CLIENT_ID),
            ("response_type", "code"),
            ("scope", SCOPE),
            ("redirect_uri", REDIRECT_URI),
            ("state", state.as_str()),
            ("code_challenge_method", "S256"),
            ("code_challenge", challenge.as_str()),
        ],
    )
    .map_err(|error| error.to_string())?;
    let attempt = ATTEMPTS.fetch_add(1, Ordering::SeqCst) + 1;
    *PENDING.lock().map_err(|_| busy())? = Some(PendingSignIn {
        attempt,
        state,
        verifier,
        started: Instant::now(),
        sign_outs: SIGN_OUTS.load(Ordering::SeqCst),
    });
    let opened = crate::system::shell_execute("open", std::ffi::OsStr::new(url.as_str())).is_ok();
    Ok(SignInStarted {
        attempt,
        url: url.into(),
        opened,
    })
}

// Picks the sign-in callback out of a second launch's arguments and finishes the sign-in in the
// background. The page hears the outcome through the nexus-sign-in event.
pub fn receive_arguments(app: &tauri::AppHandle, arguments: &[String]) {
    if arguments.len() != 2 {
        return;
    }
    let Some(query) = callback_query(&arguments[1]) else {
        return;
    };
    match take_pending(&query) {
        Some(pending) => finish_in_background(app.clone(), pending, query),
        // Usually the Continue link of an earlier attempt. The page only notes it, since any web page
        // can open a modstoke:// link.
        None if waiting() => {
            let _ = app.emit("nexus-sign-in-stale", ());
        }
        None => {}
    }
}

// Finishes the sign-in from what the player copied off the Nexus Mods success page, for browsers that
// never hand the Continue link to the Manager.
#[tauri::command]
pub fn nexus_finish_sign_in(app: tauri::AppHandle, pasted: String) -> Result<(), String> {
    let query = pasted_query(pasted.trim()).ok_or(
        "That isn't the code from the Nexus Mods page. Select Having issues? there, use its copy button, then paste here.",
    )?;
    let Some(pending) = take_pending(&query) else {
        return Err(if waiting() {
            "That code is from an earlier sign-in. Use the Nexus Mods page that opened last, or start the sign-in again."
        } else {
            "No sign-in is waiting for that code. If you just selected Continue, the Manager is already finishing it."
        }
        .into());
    };
    finish_in_background(app, pending, query);
    Ok(())
}

// The page hears first that the attempt is being finished, then how it ended.
fn finish_in_background(
    app: tauri::AppHandle,
    pending: PendingSignIn,
    query: HashMap<String, String>,
) {
    let attempt = pending.attempt;
    let _ = app.emit("nexus-sign-in-received", SignInReceived { attempt });
    tauri::async_runtime::spawn(async move {
        let error = complete_sign_in(pending, &query).await.err();
        let _ = app.emit("nexus-sign-in", SignInFinished { attempt, error });
    });
}

fn callback_query(link: &str) -> Option<HashMap<String, String>> {
    if !link.starts_with(REDIRECT_URI) {
        return None;
    }
    let callback = reqwest::Url::parse(link).ok()?;
    if callback.host_str() != Some("oauth") || callback.path() != "/nexus/callback" {
        return None;
    }
    Some(callback.query_pairs().into_owned().collect())
}

// The copy button under Having issues? holds base64 JSON with the code and state. The Continue link
// works too, for players who copy that instead.
fn pasted_query(pasted: &str) -> Option<HashMap<String, String>> {
    #[derive(Deserialize)]
    struct Copied {
        authorization_code: String,
        state: String,
    }
    if let Some(query) = callback_query(pasted) {
        return Some(query);
    }
    let json = [STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD]
        .iter()
        .find_map(|engine| engine.decode(pasted).ok())?;
    let copied: Copied = serde_json::from_slice(&json).ok()?;
    Some(HashMap::from([
        ("code".to_string(), copied.authorization_code),
        ("state".to_string(), copied.state),
    ]))
}

fn waiting() -> bool {
    PENDING.lock().is_ok_and(|pending| pending.is_some())
}

// Only a callback carrying the waiting attempt's state counts. Anything else, such as a stale
// browser tab or a link from a web page, is ignored and the real attempt keeps waiting.
fn take_pending(query: &HashMap<String, String>) -> Option<PendingSignIn> {
    let mut pending = PENDING.lock().ok()?;
    if query.get("state") != Some(&pending.as_ref()?.state) {
        return None;
    }
    pending.take()
}

async fn complete_sign_in(
    pending: PendingSignIn,
    query: &HashMap<String, String>,
) -> Result<(), String> {
    if pending.started.elapsed() > SIGN_IN_WINDOW {
        return Err("The sign-in took too long. Start it again from the Manager.".into());
    }
    if let Some(error) = query.get("error") {
        return Err(if error == "access_denied" {
            "Sign-in was cancelled on Nexus Mods.".into()
        } else {
            format!("Nexus Mods refused the sign-in ({error}).")
        });
    }
    let code = query
        .get("code")
        .filter(|code| !code.is_empty())
        .ok_or("Nexus Mods did not return a sign-in code.")?;
    let tokens = request_tokens(&[
        ("grant_type", "authorization_code"),
        ("client_id", CLIENT_ID),
        ("redirect_uri", REDIRECT_URI),
        ("code", code),
        ("code_verifier", &pending.verifier),
    ])
    .await
    .map_err(|failure| match failure {
        TokenFailure::Refused(reason) => format!("Nexus Mods did not accept the sign-in: {reason}"),
        TokenFailure::Failed(error) => error,
    })?;
    let refresh_token = tokens
        .refresh_token
        .clone()
        .ok_or("Nexus Mods did not return a refresh token.")?;

    let mut session = session().lock().await;
    if SIGN_OUTS.load(Ordering::SeqCst) != pending.sign_outs {
        tauri::async_runtime::spawn(revoke(refresh_token));
        return Err("You signed out before the sign-in finished.".into());
    }
    let replaced = match session.as_ref() {
        Some(current) => Some(current.refresh_token.clone()),
        None => read_refresh_token().ok().flatten(),
    };
    refresh_token_entry()?
        .set_password(&refresh_token)
        .map_err(credential_error)?;
    *session = Some(Session::new(&tokens, refresh_token.clone()));
    drop(session);
    // Signing in again, possibly as someone else, retires the token it replaces.
    if let Some(replaced) = replaced.filter(|replaced| *replaced != refresh_token) {
        tauri::async_runtime::spawn(revoke(replaced));
    }
    Ok(())
}

// The current access token, refreshed first when it is close to expiry. None means signed out.
pub(crate) async fn access_token() -> Result<Option<String>, String> {
    let mut session = session().lock().await;
    if let Some(current) = session
        .as_ref()
        .filter(|current| Instant::now() < current.refresh_after)
    {
        return Ok(Some(current.access_token.clone()));
    }
    let refresh_token = match session.as_ref() {
        Some(current) => current.refresh_token.clone(),
        None => match read_refresh_token()? {
            Some(token) => token,
            None => return Ok(None),
        },
    };
    match request_tokens(&[
        ("grant_type", "refresh_token"),
        ("client_id", CLIENT_ID),
        ("refresh_token", &refresh_token),
    ])
    .await
    {
        Ok(tokens) => {
            let next = tokens
                .refresh_token
                .clone()
                .unwrap_or_else(|| refresh_token.clone());
            if next != refresh_token {
                // If this fails, the rotated token still works from memory until the Manager closes.
                let _ = refresh_token_entry()
                    .and_then(|entry| entry.set_password(&next).map_err(credential_error));
            }
            let current = Session::new(&tokens, next);
            let value = current.access_token.clone();
            *session = Some(current);
            Ok(Some(value))
        }
        // Nexus refuses the refresh token once the player revokes the Manager's access.
        Err(TokenFailure::Refused(_)) => {
            *session = None;
            delete_refresh_token()?;
            drop(session);
            if let Some(app) = APP.get() {
                let _ = app.emit("nexus-signed-out", ());
            }
            Ok(None)
        }
        Err(TokenFailure::Failed(error)) => Err(error),
    }
}

// After Nexus rejects an access token, the next request refreshes it instead of reusing it.
pub(crate) async fn forget_access_token() {
    if let Some(current) = session().lock().await.as_mut() {
        current.refresh_after = Instant::now();
    }
}

#[tauri::command]
pub async fn nexus_sign_out() -> Result<(), String> {
    SIGN_OUTS.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut pending) = PENDING.lock() {
        *pending = None;
    }
    let mut session = session().lock().await;
    let stored = read_refresh_token()?;
    let refresh_token = session
        .take()
        .map(|current| current.refresh_token)
        .or(stored);
    delete_refresh_token()?;
    drop(session);
    // Revoking is a courtesy to Nexus; the token is already gone from this machine.
    if let Some(token) = refresh_token {
        tauri::async_runtime::spawn(revoke(token));
    }
    Ok(())
}

// Personal API keys are no longer accepted, so one left by an earlier build is deleted.
pub(crate) fn forget_legacy_api_key() {
    if let Ok(entry) = keyring::Entry::new(LEGACY_SERVICE, LEGACY_KEY_ACCOUNT) {
        let _ = entry.delete_password();
    }
}

impl Session {
    fn new(tokens: &TokenResponse, refresh_token: String) -> Self {
        let lifetime = Duration::from_secs(tokens.expires_in.unwrap_or(3600));
        Self {
            access_token: tokens.access_token.clone(),
            refresh_token,
            refresh_after: Instant::now() + lifetime.saturating_sub(EXPIRY_MARGIN),
        }
    }
}

async fn request_tokens(form: &[(&str, &str)]) -> Result<TokenResponse, TokenFailure> {
    let client = client().map_err(TokenFailure::Failed)?;
    let response = client
        .post(TOKEN_URL)
        .form(form)
        .send()
        .await
        .map_err(|error| TokenFailure::Failed(format!("Could not reach Nexus Mods: {error}")))?;
    let status = response.status();
    if status.is_client_error() {
        let refusal = response.json::<OAuthError>().await.ok();
        let code = refusal
            .as_ref()
            .and_then(|refusal| refusal.error.clone())
            .unwrap_or_default();
        let reason = refusal
            .and_then(|refusal| refusal.error_description.or(refusal.error))
            .unwrap_or_else(|| status.to_string());
        // Only an OAuth refusal ends a sign-in. Throttling, timeouts and proxy pages are worth retrying.
        return Err(
            if matches!(
                code.as_str(),
                "invalid_grant" | "invalid_client" | "unauthorized_client"
            ) {
                TokenFailure::Refused(reason)
            } else {
                TokenFailure::Failed(format!("Nexus Mods sign-in failed: {reason}"))
            },
        );
    }
    if !status.is_success() {
        return Err(TokenFailure::Failed(format!(
            "Nexus Mods sign-in failed: {status}"
        )));
    }
    response.json::<TokenResponse>().await.map_err(|_| {
        TokenFailure::Failed("Nexus Mods returned an unreadable sign-in response.".into())
    })
}

async fn revoke(token: String) {
    if let Ok(client) = client() {
        let _ = client
            .post(REVOKE_URL)
            .form(&[
                ("token", token.as_str()),
                ("client_id", CLIENT_ID),
                ("token_type_hint", "refresh_token"),
            ])
            .send()
            .await;
    }
}

fn client() -> Result<reqwest::Client, String> {
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(
        "Application-Name",
        reqwest::header::HeaderValue::from_static(crate::nexus::NEXUS_APPLICATION_NAME),
    );
    headers.insert(
        "Application-Version",
        reqwest::header::HeaderValue::from_static(crate::nexus::NEXUS_APPLICATION_VERSION),
    );
    reqwest::Client::builder()
        .user_agent(crate::nexus::NEXUS_USER_AGENT)
        .default_headers(headers)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Could not initialize the Nexus Mods connection.".to_string())
}

fn random_text(bytes: usize) -> Result<String, String> {
    let mut buffer = vec![0u8; bytes];
    getrandom::getrandom(&mut buffer)
        .map_err(|_| "Could not start the sign-in securely.".to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(buffer))
}

fn refresh_token_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(CREDENTIAL_SERVICE, REFRESH_TOKEN_ACCOUNT).map_err(credential_error)
}

fn read_refresh_token() -> Result<Option<String>, String> {
    match refresh_token_entry()?.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(credential_error(error)),
    }
}

fn delete_refresh_token() -> Result<(), String> {
    match refresh_token_entry()?.delete_password() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(credential_error(error)),
    }
}

fn credential_error(error: keyring::Error) -> String {
    format!("Could not use the Windows credential store for the Nexus Mods sign-in: {error}")
}

fn busy() -> String {
    "The Nexus Mods sign-in is busy. Try again.".into()
}
