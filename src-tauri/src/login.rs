//! Signing in to WHOOP with OAuth. The user signs in on WHOOP's own page in their
//! browser, which hands a code back to a local address. WHOOP needs the app's
//! client secret too, so the user enters it once. The keys and the refresh token
//! are kept in Windows Credential Manager, never in this repository.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use keyring::Entry;
use tauri::{AppHandle, Url};
use tauri_plugin_opener::OpenerExt;

/// Must match a redirect URL registered on developer-dashboard.whoop.com exactly.
/// `REDIRECT_URI` in src/SetupScreens.tsx is the same.
pub const REDIRECT_URI: &str = "http://localhost:3000/api/auth/callback";
const CALLBACK_PATH: &str = "/api/auth/callback";
const PORT: u16 = 3000;

const DASHBOARD_URL: &str = "https://developer-dashboard.whoop.com";
const AUTH_URL: &str = "https://api.prod.whoop.com/oauth/oauth2/auth";
/// `offline` is what makes WHOOP hand out a refresh token.
const SCOPES: &str = "offline read:recovery read:cycles read:sleep";
const SIGN_IN_WITHIN: Duration = Duration::from_secs(180);

const CLIENT_ID: &str = "client-id";
const CLIENT_SECRET: &str = "client-secret";
const REFRESH_TOKEN: &str = "refresh-token";

type Result<T> = std::result::Result<T, String>;

pub struct Keys {
    pub id: String,
    pub secret: String,
}

fn entry(name: &str) -> Result<Entry> {
    Entry::new("com.whoopwidget.desktop", name).map_err(vault_error)
}

fn vault_error(error: keyring::Error) -> String {
    format!("Windows Credential Manager: {error}")
}

fn read(name: &str) -> Result<Option<String>> {
    match entry(name)?.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(vault_error(error)),
    }
}

fn write(name: &str, value: &str) -> Result<()> {
    entry(name)?.set_password(value).map_err(vault_error)
}

pub fn keys() -> Result<Option<Keys>> {
    Ok(match (read(CLIENT_ID)?, read(CLIENT_SECRET)?) {
        (Some(id), Some(secret)) => Some(Keys { id, secret }),
        _ => None,
    })
}

pub fn remember_keys(keys: &Keys) -> Result<()> {
    write(CLIENT_ID, &keys.id)?;
    write(CLIENT_SECRET, &keys.secret)
}

pub fn refresh_token() -> Result<Option<String>> {
    read(REFRESH_TOKEN)
}

pub fn remember(refresh_token: &str) -> Result<()> {
    write(REFRESH_TOKEN, refresh_token)
}

pub fn forget() -> Result<()> {
    match entry(REFRESH_TOKEN)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(vault_error(error)),
    }
}

/// Opens WHOOP's sign-in page and waits for the code it sends back.
pub async fn ask_in_browser(app: &AppHandle, client_id: &str) -> Result<String> {
    // Listen before opening the browser, so the reply can't arrive too early.
    let mut listeners = vec![TcpListener::bind(("127.0.0.1", PORT)).map_err(|_| {
        format!("Port {PORT} is in use. Close what's using it, such as a dev server.")
    })?];
    // Browsers may try `localhost` over IPv6 first. Not every PC has it.
    listeners.extend(TcpListener::bind(("::1", PORT)));

    let state = random_text()?;
    let url = sign_in_page(client_id, &state)?;
    check(&url).await?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|error| error.to_string())?;

    tauri::async_runtime::spawn_blocking(move || wait_for_code(&listeners, &state, SIGN_IN_WITHIN))
        .await
        .map_err(|error| error.to_string())?
}

pub fn open_dashboard(app: &AppHandle) -> Result<()> {
    app.opener()
        .open_url(DASHBOARD_URL, None::<&str>)
        .map_err(|error| error.to_string())
}

fn sign_in_page(client_id: &str, state: &str) -> Result<Url> {
    Url::parse_with_params(
        AUTH_URL,
        [
            ("client_id", client_id),
            ("response_type", "code"),
            ("redirect_uri", REDIRECT_URI),
            ("scope", SCOPES),
            ("state", state),
        ],
    )
    .map_err(|error| error.to_string())
}

/// Whether WHOOP would let this app show its sign-in page.
pub async fn check_app(client_id: &str) -> Result<()> {
    check(&sign_in_page(client_id, &random_text()?)?).await
}

/// Tries the sign-in page first. WHOOP shows a bad Client ID or redirect URL on
/// a page of its own and never sends a reply, which would leave us waiting.
async fn check(url: &Url) -> Result<()> {
    let response = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|error| error.to_string())?
        .get(url.as_str())
        .send()
        .await
        .map_err(|_| "Can't reach WHOOP.")?;
    let next = response
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|location| url.join(location.to_str().ok()?).ok());
    match next.as_ref().and_then(problem) {
        Some(problem) => Err(problem),
        None => Ok(()),
    }
}

fn param(url: &Url, name: &str) -> Option<String> {
    url.query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

/// What went wrong, if WHOOP put an error in this address.
fn problem(url: &Url) -> Option<String> {
    let error = param(url, "error")?;
    let detail = param(url, "error_hint").or_else(|| param(url, "error_description"));
    let detail = detail.unwrap_or_default();
    Some(match &*error {
        "access_denied" => "WHOOP sign-in was cancelled.".into(),
        "invalid_client" => "WHOOP doesn't recognise this Client ID.".into(),
        "invalid_scope" => {
            "Turn on read:recovery, read:cycles and read:sleep in your WHOOP app.".into()
        }
        _ if detail.contains("redirect") => {
            format!("Add this redirect URL to your WHOOP app: {REDIRECT_URI}")
        }
        _ => format!("WHOOP refused the sign-in ({error}). {detail}"),
    })
}

fn random_text() -> Result<String> {
    let mut bytes = [0; 24];
    getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn wait_for_code(listeners: &[TcpListener], state: &str, within: Duration) -> Result<String> {
    for listener in listeners {
        listener
            .set_nonblocking(true)
            .map_err(|error| error.to_string())?;
    }
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        let Some((mut stream, _)) = listeners.iter().find_map(|l| l.accept().ok()) else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        // Ignore anything that isn't the reply to this sign-in.
        let reply = read_target(&mut stream).and_then(|target| parse_reply(&target, state));
        respond(&mut stream, reply.as_ref());
        if let Some(result) = reply {
            return result;
        }
    }
    Err("WHOOP sign-in timed out. Try again.".into())
}

/// The path and query from the first line of an HTTP request.
fn read_target(stream: &mut TcpStream) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut request = Vec::new();
    let mut chunk = [0; 2048];
    while !request.contains(&b'\n') && request.len() < 16_384 {
        match stream.read(&mut chunk).ok()? {
            0 => break,
            read => request.extend_from_slice(&chunk[..read]),
        }
    }
    let text = String::from_utf8_lossy(&request);
    let target = text.strip_prefix("GET ")?.split(' ').next()?;
    Some(target.to_owned())
}

/// `None` if this isn't a reply to our request, going by its `state`.
fn parse_reply(target: &str, state: &str) -> Option<Result<String>> {
    let url = Url::parse(&format!("http://localhost{target}")).ok()?;
    if url.path() != CALLBACK_PATH || param(&url, "state")? != state {
        return None;
    }
    Some(param(&url, "code").ok_or_else(|| {
        problem(&url).unwrap_or_else(|| "WHOOP didn't send a sign-in code. Try again.".into())
    }))
}

fn respond(stream: &mut TcpStream, reply: Option<&Result<String>>) {
    let (status, message) = match reply {
        Some(Ok(_)) => ("200 OK", "Signed in. You can close this tab."),
        Some(Err(_)) => ("200 OK", "Sign-in didn't work. The widget says why."),
        None => ("404 Not Found", "Not found."),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{message}",
        message.len()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_replies_with_the_wrong_state() {
        assert!(parse_reply("/api/auth/callback?code=c&state=other", "mine").is_none());
        assert!(parse_reply("/api/auth/callback?code=c", "mine").is_none());
        assert!(parse_reply("/favicon.ico", "mine").is_none());
        let denied = parse_reply("/api/auth/callback?error=access_denied&state=mine", "mine");
        assert!(denied.unwrap().is_err());
    }

    #[test]
    fn explains_whoops_error_pages() {
        let explain = |query: &str| {
            problem(&Url::parse(&format!("https://whoop.test/error?{query}")).unwrap())
        };
        assert!(explain("login_challenge=x").is_none());
        let client = explain("error=invalid_client&error_hint=Does+not+exist.").unwrap();
        assert!(client.contains("Client ID"));
        let redirect = "error=invalid_request&error_hint=The+%27redirect_uri%27+does+not+match.";
        assert!(explain(redirect).unwrap().contains(REDIRECT_URI));
    }

    /// Asks WHOOP itself: `cargo test -- --ignored`
    #[test]
    #[ignore = "needs the internet"]
    fn spots_an_unknown_client_id() {
        let id = "00000000-0000-0000-0000-000000000000";
        let error = tauri::async_runtime::block_on(check_app(id)).unwrap_err();
        assert!(error.contains("Client ID"), "{error}");
    }

    #[test]
    fn takes_the_code_from_a_real_request() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let browser = std::thread::spawn(move || {
            let visit = |target: &str| {
                let mut stream = TcpStream::connect(address).unwrap();
                write!(stream, "GET {target} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
                let mut reply = String::new();
                stream.read_to_string(&mut reply).unwrap();
                reply
            };
            (
                visit("/favicon.ico"),
                visit("/api/auth/callback?code=a%2Fb&state=mine"),
            )
        });
        let code = wait_for_code(&[listener], "mine", Duration::from_secs(5));
        assert_eq!(code.unwrap(), "a/b");
        let (stray, signed_in) = browser.join().unwrap();
        assert!(stray.starts_with("HTTP/1.1 404"));
        assert!(signed_in.contains("Signed in"));
    }
}
