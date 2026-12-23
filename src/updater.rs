//! Background auto-update of translation files from GitHub.
//!
//! Port of `FetchTranslationsThread` in `RBR/HackMenuText.cpp`, with the
//! following deliberate improvements (the on-disk result and log records match
//! the original for every success/failure path it had):
//!
//! * **WinHTTP + User-Agent.**  The C++ used `URLDownloadToFileA`, which sends
//!   no `User-Agent`; `api.github.com` rejects such requests with HTTP 403.
//!   We use WinHTTP, always send `User-Agent: RBRi18n-rust/1.0.0` and an
//!   `Accept` header (plus `X-GitHub-Api-Version` for the API call), and set
//!   explicit resolve/connect/send/receive timeouts so a stalled network cannot
//!   leave a thread hanging forever.
//! * **Redirects.**  `WINHTTP_OPTION_REDIRECT_POLICY` is set explicitly to
//!   "follow everything except HTTPS -> HTTP downgrades".  WinHTTP follows
//!   HTTP(S) -> HTTP(S) redirects automatically for GET (e.g. if
//!   `raw.githubusercontent.com` ever redirects).
//! * **No half-written / corrupt files.**  A translation file is downloaded
//!   fully into memory, validated as JSON, written to a unique temporary file
//!   in `i18n_dir` and atomically renamed over the destination.  On any
//!   failure the temporary file is removed and the existing local file is left
//!   untouched.  The C++ downloaded straight over the destination through
//!   `URLDownloadToFileA`.
//! * **Validation before replacement.**  If a server answers 200 with
//!   something that is not JSON (captive portal, proxy error page, ...), the
//!   original would overwrite a working translation file and only log a parse
//!   error afterwards.  Here the payload is parsed before the rename: invalid
//!   JSON is logged as `[i18n] Failed to parse {local path}: {err}`, the old
//!   file is kept and the file is not counted as refreshed.  (Any valid JSON is
//!   accepted at this stage; the loader itself ignores non-object documents.)
//! * **Size cap.**  Responses larger than 16 MiB are rejected to bound memory
//!   use.  Shipped translation files are a few hundred KiB.
//! * **Blocking reads instead of a temp API file.**  The API response is read
//!   into memory; `_api_response.tmp` is never created.
//!
//! Log strings are byte-for-byte those of the C++ (including the
//! `[i18n] Remote update: N file(s) refreshed` summary, where `N` equals the
//! number of files successfully downloaded, validated and atomically replaced):
//!
//! * `[i18n] Failed to fetch file list from {apiUrl}`
//! * `[i18n] No translation files found on remote`
//! * `[i18n] Failed to download {url}`
//! * `[i18n] Failed to parse {localPath}: {err}` (new: only for a 200 response
//!   that is not valid JSON; the original logged the same wording from the
//!   loader after clobbering the file)
//! * `[i18n] Remote update: {updated} file(s) refreshed`
//!
//! Additional log records not present in the C++ (only for situations the C++
//! did not handle explicitly): `[i18n] Failed to create directory {dir}`,
//! `[i18n] Failed to spawn update thread: {err}` and
//! `[i18n] Update thread panicked: {msg}`.
//!
//! Development / debugging switches:
//!
//! * `RBR_I18N_RUST_DISABLE_UPDATE` - if its value is `1` or `true` (ASCII
//!   case-insensitive, surrounding whitespace ignored) [`spawn_update`] returns
//!   immediately without spawning a thread.  This is a debug/automation
//!   switch; it is documented in the README.
//! * [`UpdateContext`] exposes `delay`, `api_base` and `raw_base` so callers
//!   can point the updater at a local mirror or a custom API.  `raw_base`, when
//!   `Some(base)`, replaces the downloaded URL with `{base}/{filename}` (used
//!   only by local mirrors; `None` in production).  `api_base` defaults
//!   to `https://api.github.com`; the API URL is
//!   `{api_base}/repos/{repo}/contents/RBRi18n?ref=main`.
//!
//! Threading: [`spawn_update`] creates a named (`RBRi18n-rust-Update`), detached
//! background thread (no join, no cancellation - like the original
//! `CreateThread` + `CloseHandle`).  The thread sleeps `delay` (5 s in
//! production) before touching the network, and panics are caught and logged so
//! they cannot take the game down.

use std::ffi::c_void;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

/// GitHub repository (owner/name) the translations are fetched from.
pub const REPO: &str = "geekerlw/RBRi18n";

/// Delay between startup and the first (and only) update attempt.
pub const STARTUP_DELAY: Duration = Duration::from_secs(5);

/// Default GitHub API base URL.
pub const DEFAULT_API_BASE: &str = "https://api.github.com";

/// User-Agent sent with every request.  Required by the GitHub API (the
/// original's `URLDownloadToFileA` did not send one, so the API refused it).
pub const USER_AGENT: &str = "RBRi18n-rust/1.0.0";

/// Name of the background update thread.
pub const UPDATE_THREAD_NAME: &str = "RBRi18n-rust-Update";

/// Environment variable that disables the background update (debug/automation).
pub const DISABLE_UPDATE_ENV: &str = "RBR_I18N_RUST_DISABLE_UPDATE";

/// Maximum accepted response size (API listing or one translation file).
const MAX_RESPONSE_BYTES: usize = 16 * 1024 * 1024;

/// WinHTTP timeouts in milliseconds: resolve, connect, send, receive.
const RESOLVE_TIMEOUT_MS: i32 = 10_000;
const CONNECT_TIMEOUT_MS: i32 = 10_000;
const SEND_TIMEOUT_MS: i32 = 10_000;
const RECEIVE_TIMEOUT_MS: i32 = 20_000;

/// Parameters for one update run.
///
/// `production()` fills in the real repository, API base, no raw override and
/// the 5-second startup delay.  The remaining public fields let callers
/// shorten the delay, point `api_base` at a local mirror/API and/or redirect
/// downloads through `raw_base`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateContext {
    /// GitHub `owner/repo`.
    pub repo: String,
    /// Language suffix; files ending in `.{language}.json` are refreshed.
    pub language: String,
    /// Local `RBRi18n-rust` directory (created if missing).
    pub i18n_dir: PathBuf,
    /// Delay applied at the start of [`run_update`] (5 s in production).
    pub delay: Duration,
    /// API root, default `https://api.github.com`.  Trailing `/` is ignored.
    pub api_base: String,
    /// Local-mirror override: when `Some(base)`, files are downloaded from
    /// `{base}/{filename}` instead of the API's `download_url`.  Production
    /// uses `None`.
    pub raw_base: Option<String>,
}

impl UpdateContext {
    /// Production context: `REPO`, `STARTUP_DELAY`, default API base, no
    /// `raw_base` override.
    pub fn production(language: &str, i18n_dir: PathBuf) -> Self {
        Self {
            repo: REPO.to_string(),
            language: language.to_string(),
            i18n_dir,
            delay: STARTUP_DELAY,
            api_base: DEFAULT_API_BASE.to_string(),
            raw_base: None,
        }
    }

    /// GitHub contents API URL for the `RBRi18n` directory on `main`.
    fn api_url(&self) -> String {
        format!(
            "{}/repos/{}/contents/RBRi18n?ref=main",
            self.api_base.trim_end_matches('/'),
            self.repo
        )
    }

    /// URL to download `filename` from.  Without `raw_base` this is the
    /// `download_url` reported by the API (what the C++ used).
    fn download_url(&self, filename: &str, listed_url: &str) -> String {
        match &self.raw_base {
            Some(base) => format!("{}/{}", base.trim_end_matches('/'), filename),
            None => listed_url.to_string(),
        }
    }
}

/// Spawn the background update thread.
///
/// Returns immediately.  If `RBR_I18N_RUST_DISABLE_UPDATE` is `1`/`true` it returns
/// without creating a thread.  Otherwise a named `RBRi18n-rust-Update` thread is
/// started that runs `run_update(&UpdateContext::production(...))`: it sleeps
/// the 5-second startup delay, fetches the remote file list, downloads the
/// matching files and reloads them into the global translation store.  The
/// thread is detached (not joined, no cancellation), matching
/// `CreateThread` + `CloseHandle` in the original.  Panics inside the thread
/// are caught and logged as `[i18n] Update thread panicked: ...`; a failure to
/// spawn is logged as `[i18n] Failed to spawn update thread: ...`.  Neither can
/// propagate to the game.
pub fn spawn_update(language: String, i18n_dir: PathBuf) {
    if updates_disabled() {
        return;
    }
    let ctx = UpdateContext::production(&language, i18n_dir);
    let spawned = std::thread::Builder::new()
        .name(UPDATE_THREAD_NAME.to_string())
        .spawn(move || {
            // `catch_unwind` keeps a bug in the updater from unwinding into the
            // game's thread machinery; the default panic hook may still print
            // to stderr (invisible for a GUI game), then we record it.
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_update(&ctx);
            }));
            if let Err(payload) = outcome {
                crate::log::write(format_args!(
                    "[i18n] Update thread panicked: {}",
                    panic_message(payload.as_ref())
                ));
            }
        });
    if let Err(err) = spawned {
        crate::log::write(format_args!(
            "[i18n] Failed to spawn update thread: {}",
            err
        ));
    }
}

/// Is the background update disabled through `RBR_I18N_RUST_DISABLE_UPDATE`?
///
/// True when the variable is set to `1` or `true` (ASCII case-insensitive;
/// surrounding whitespace is ignored).  Any other value, or an unset variable,
/// leaves updates enabled.  Read once per [`spawn_update`] call.
pub fn updates_disabled() -> bool {
    match std::env::var_os(DISABLE_UPDATE_ENV) {
        Some(value) => disable_update_flag(value.to_str()),
        None => false,
    }
}

/// Pure predicate behind [`updates_disabled`] (does not touch the process
/// environment itself).
fn disable_update_flag(value: Option<&str>) -> bool {
    match value {
        Some(raw) => {
            let value = raw.trim();
            value == "1" || value.eq_ignore_ascii_case("true")
        }
        None => false,
    }
}

/// Blocking single update run.  Intended for the background thread and for
/// manual/offline invocation; the game should call [`spawn_update`].
///
/// Sleeps `ctx.delay` first (the 5-second startup delay in production; pass
/// `Duration::ZERO` to run immediately).  Then:
///
/// 1. `GET {api_base}/repos/{repo}/contents/RBRi18n?ref=main`.
/// 2. Parse the JSON array with [`parse_remote_entries`] for the suffix
///    `.{language}.json`.
/// 3. Download every entry to `{i18n_dir}/{filename}`, validate, atomically
///    replace and reload it through [`crate::translations::load_file`].
/// 4. Log the summary.
///
/// All failure paths are logged in the original wording and never panic.
/// Does **not** consult `RBR_I18N_RUST_DISABLE_UPDATE` - that switch belongs to
/// [`spawn_update`]; `run_update` always performs the work it is given.
pub fn run_update(ctx: &UpdateContext) {
    // Delay is part of the run so `UpdateContext::delay` is the single knob
    // for both production (5 s) and immediate manual runs.
    if !ctx.delay.is_zero() {
        std::thread::sleep(ctx.delay);
    }

    let suffix = format!(".{}.json", ctx.language);
    let api_url = ctx.api_url();

    // The rest of the body lives in `run_update_inner` so that the public entry
    // point stays a simple, panic-free wrapper; `run_update_inner` avoids
    // indexing/unwraps.  (Kept separate only for readability.)
    run_update_inner(ctx, &suffix, &api_url);
}

fn run_update_inner(ctx: &UpdateContext, suffix: &str, api_url: &str) {
    // The original relied on `LoadTranslations` having created the directory
    // before the thread started; create it here (before any network use) so
    // `run_update` is self-contained.  A failure here is a new log record.
    if std::fs::create_dir_all(&ctx.i18n_dir).is_err() {
        crate::log::write(format_args!(
            "[i18n] Failed to create directory {}",
            ctx.i18n_dir.display()
        ));
        return;
    }

    // 1. Fetch the file list.  Non-200 (including 403 rate limit / missing UA),
    //    redirect loops, timeouts and network errors all land here and log the
    //    original's message.
    let api_body = match http_get(api_url, USER_AGENT, "application/vnd.github+json") {
        Ok(body) => body,
        Err(_) => {
            crate::log::write(format_args!(
                "[i18n] Failed to fetch file list from {}",
                api_url
            ));
            return;
        }
    };

    // 2. Parse the listing.  Invalid JSON / a non-array / an empty list all
    //    result in "no translation files" (the C++ swallowed parse errors and
    //    then treated the listing as empty).
    let api_text = String::from_utf8_lossy(&api_body);
    let entries = parse_remote_entries(&api_text, suffix);
    if entries.is_empty() {
        crate::log::write(format_args!("[i18n] No translation files found on remote"));
        return;
    }

    // 3. Download each file.  `updated` counts files that were downloaded,
    //    validated and atomically replaced - the same "successfully refreshed"
    //    meaning as the original's `SUCCEEDED(URLDownloadToFileA)` counter
    //    (except that a 200 with a non-JSON body is no longer counted and no
    //    longer overwrites the working file).
    let mut updated: usize = 0;
    for (filename, listed_url) in entries {
        let url = ctx.download_url(&filename, &listed_url);
        let local_path = ctx.i18n_dir.join(&filename);
        match download_and_replace(&url, &local_path) {
            Ok(()) => {
                // Re-read the freshly replaced file into the global store,
                // exactly as the C++ called LoadTranslationFile(localPath).
                // `load_file` logs its own parse errors; the payload was
                // already validated above so this should succeed.
                let _ = crate::translations::load_file(&local_path);
                updated += 1;
            }
            Err(FileUpdateError::Download) => {
                // Download error, HTTP != 200, or a local write/rename error.
                // The original logged the same line for any download failure.
                crate::log::write(format_args!("[i18n] Failed to download {}", url));
            }
            Err(FileUpdateError::Parse(message)) => {
                // 200 response whose body is not valid JSON: keep the old file,
                // log the original loader's parse-error wording (with the local
                // destination path that would have been written).
                crate::log::write(format_args!("{}", message));
            }
        }
    }

    // 4. Summary - identical format to the C++ (including `0 file(s)`).
    crate::log::write(format_args!(
        "[i18n] Remote update: {} file(s) refreshed",
        updated
    ));
}

/// Why one file could not be refreshed.
enum FileUpdateError {
    /// Network/HTTP error, response too large, or local I/O error while
    /// writing/renaming.  Logged as `[i18n] Failed to download {url}`.
    Download,
    /// A 200 response whose body is not valid JSON.  Carries the full
    /// `[i18n] Failed to parse {local path}: {err}` log line.
    Parse(String),
}

/// Download `url`, validate it as JSON, write it to a temp file in the
/// destination directory and atomically rename it over `local_path`.
///
/// The destination is never opened for writing directly: on any failure the
/// previous file (if any) is untouched and the temp file is removed.
fn download_and_replace(url: &str, local_path: &Path) -> Result<(), FileUpdateError> {
    let bytes = http_get(url, USER_AGENT, "*/*").map_err(|_| FileUpdateError::Download)?;

    // Validate before touching the destination: a 200 response can still be an
    // error page.  All valid JSON (including non-objects) is accepted here;
    // `translations::load_file` decides what to do with it.
    if let Err(err) = serde_json::from_slice::<serde_json::Value>(&bytes) {
        return Err(FileUpdateError::Parse(format!(
            "[i18n] Failed to parse {}: {}",
            local_path.display(),
            err
        )));
    }

    let dir = match local_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    // Unique temp name in the same directory, hence on the same volume as the
    // destination, which makes the rename atomic.  It deliberately does not
    // include the (possibly very long) destination name.
    static TMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let tmp_path = dir.join(format!(
        ".rbri18n_rust_download_{}_{}.tmp",
        std::process::id(),
        TMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));

    let write_result = (|| -> std::io::Result<()> {
        let mut file = std::fs::File::create(&tmp_path)?;
        file.write_all(&bytes)?;
        file.flush()?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(FileUpdateError::Download);
    }

    // std::fs::rename replaces an existing destination on Windows
    // (MoveFileExW with MOVEFILE_REPLACE_EXISTING) and on Unix.
    if std::fs::rename(&tmp_path, local_path).is_err() {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(FileUpdateError::Download);
    }
    Ok(())
}

/// Extract `(filename, download_url)` pairs from a GitHub contents API
/// response (a JSON array of objects).
///
/// Pure function, no I/O.  For every array element that is an object:
///
/// * `name` must be a string longer than `suffix` and ending with `suffix`
///   (same rule as the C++: `name.size() > suffix.size()` and suffix match);
/// * `download_url` must be a non-empty string;
/// * `filename` is taken from the part of `download_url` after its **last**
///   `/` (not from `name`; the C++ did the same), and must be a safe plain
///   file name: non-empty, not `.`/`..`, no `/` or `\` or `:` or NUL or any
///   other control character.  This extra hardening prevents a malicious or
///   malformed listing from writing outside `i18n_dir`; normal GitHub
///   `download_url`s are unaffected.  `?query`/`#fragment` are not stripped, so
///   a URL with one would yield a filename containing those characters (GitHub
///   `download_url`s have none); such names are not rejected here but will
///   fail to write on Windows and be logged as download failures.
///
/// Non-object items, wrong-typed fields, and documents that are not a JSON
/// array are skipped / yield an empty vector (the C++ swallowed JSON errors and
/// then reported "No translation files found on remote").  Order is preserved.
pub fn parse_remote_entries(json: &str, suffix: &str) -> Vec<(String, String)> {
    let mut result = Vec::new();
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(json)
    else {
        return result;
    };
    for item in items {
        let Some(object) = item.as_object() else {
            continue;
        };
        let Some(name) = object.get("name").and_then(|value| value.as_str()) else {
            continue;
        };
        if name.len() <= suffix.len() || !name.ends_with(suffix) {
            continue;
        }
        let Some(download_url) = object.get("download_url").and_then(|value| value.as_str()) else {
            continue;
        };
        if download_url.is_empty() {
            continue;
        }
        // `rsplit('/').next()` yields the whole string when there is no '/',
        // which matches `url.substr(url.rfind('/') + 1)` (npos + 1 == 0).
        let Some(filename) = download_url.rsplit('/').next() else {
            continue;
        };
        if !is_safe_filename(filename) {
            continue;
        }
        result.push((filename.to_string(), download_url.to_string()));
    }
    result
}

/// Plain-file-name check for a name taken from a download URL.
fn is_safe_filename(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    // Reject path separators (both kinds), drive/ADS colons, NUL and any other
    // control character (which would also allow log injection).
    !name
        .chars()
        .any(|c| c == '/' || c == '\\' || c == ':' || c == '\0' || c.is_control())
}

/// Convert a panic payload to a short message for the log.
fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&'static str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "unknown panic payload".to_string()
    }
}

// ---------------------------------------------------------------------------
// Minimal HTTP GET client on WinHTTP
// ---------------------------------------------------------------------------

/// Owned WinHTTP handle closed on drop (on every return path).
struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the handle came from a WinHTTP open/connect/request call
            // and has not been closed yet (we own it uniquely).
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// NUL-terminated UTF-16 for WinHTTP APIs.
fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Parsed absolute `http://` or `https://` URL.
#[derive(Debug, PartialEq, Eq)]
struct ParsedUrl {
    https: bool,
    host: String,
    port: u16,
    /// Path plus optional query, always starting with `/`, without fragment.
    path: String,
}

fn strip_prefix_ignore_ascii_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    if text.len() >= prefix.len()
        && text.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
    {
        Some(&text[prefix.len()..])
    } else {
        None
    }
}

/// Parse an absolute HTTP(S) URL for WinHTTP.
///
/// Supports `http`/`https` (case-insensitive scheme), `host`, `host:port`,
/// bracketed IPv6 literals, userinfo (ignored; the GitHub URLs have none),
/// path/query and strips any `#fragment`.  Rejects other schemes, empty hosts,
/// invalid ports, and any URL containing whitespace or control characters
/// (prevents request-line/header injection through API- or mirror-supplied URLs).
fn parse_url(url: &str) -> Option<ParsedUrl> {
    // No whitespace or control characters anywhere in the URL.
    if url.bytes().any(|b| b <= 0x20 || b == 0x7F) {
        return None;
    }
    let (https, rest) = if let Some(rest) = strip_prefix_ignore_ascii_case(url, "https://") {
        (true, rest)
    } else if let Some(rest) = strip_prefix_ignore_ascii_case(url, "http://") {
        (false, rest)
    } else {
        return None;
    };
    let authority_end = rest
        .find(|c| c == '/' || c == '?' || c == '#')
        .unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let remainder = &rest[authority_end..];
    // Strip optional userinfo ("user:pass@host").
    let host_port = authority.rsplit('@').next().unwrap_or(authority);

    let (host, port_text) = if let Some(after_bracket) = host_port.strip_prefix('[') {
        // IPv6 literal "[::1]" with optional ":port".
        let close = after_bracket.find(']')?;
        let host = &after_bracket[..close];
        let rest = &after_bracket[close + 1..];
        let port = match rest.strip_prefix(':') {
            Some(port) => port,
            None if rest.is_empty() => "",
            None => return None,
        };
        (host, port)
    } else if let Some(colon) = host_port.rfind(':') {
        (&host_port[..colon], &host_port[colon + 1..])
    } else {
        (host_port, "")
    };
    if host.is_empty() {
        return None;
    }
    let port: u16 = if port_text.is_empty() {
        if https {
            443
        } else {
            80
        }
    } else {
        let parsed: u16 = port_text.parse().ok()?;
        if parsed == 0 {
            return None;
        }
        parsed
    };

    let mut path = remainder.to_string();
    // Fragments are never sent to the server.
    if let Some(hash) = path.find('#') {
        path.truncate(hash);
    }
    if path.is_empty() {
        path.push('/');
    } else if !path.starts_with('/') {
        path.insert(0, '/');
    }
    Some(ParsedUrl {
        https,
        host: host.to_string(),
        port,
        path,
    })
}

/// Perform one blocking HTTP(S) GET with the given `Accept` value.
///
/// Returns the response body only for HTTP 200; any other status, a redirect
/// failure, timeout or WinHTTP error is an `Err(String)` (the caller logs the
/// generic original message; the detail string exists for debugging logs).
/// Redirects are followed by WinHTTP (HTTP(S) -> HTTP(S); HTTPS -> HTTP
/// downgrades are refused by the explicitly configured policy).
fn http_get(url: &str, user_agent: &str, accept: &str) -> Result<Vec<u8>, String> {
    let parsed = parse_url(url).ok_or_else(|| format!("invalid URL: {url}"))?;

    let agent = to_wide(user_agent);
    // Prefer automatic proxy configuration (Win8.1+; respects system/PAC
    // settings) and fall back to the default proxy settings on older systems.
    // SAFETY: `agent` is NUL-terminated and outlives the call.
    let mut raw_session = unsafe {
        WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    };
    if raw_session.is_null() {
        raw_session = unsafe {
            WinHttpOpen(
                PCWSTR(agent.as_ptr()),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            )
        };
    }
    if raw_session.is_null() {
        return Err("WinHttpOpen failed".to_string());
    }
    let session = Handle(raw_session);
    // SAFETY: valid session handle.  Timeouts protect the detached update
    // thread from hanging indefinitely on a dead connection; failures are
    // non-fatal (defaults remain).
    unsafe {
        let _ = WinHttpSetTimeouts(
            session.0,
            RESOLVE_TIMEOUT_MS,
            CONNECT_TIMEOUT_MS,
            SEND_TIMEOUT_MS,
            RECEIVE_TIMEOUT_MS,
        );
    }

    let host = to_wide(&parsed.host);
    // SAFETY: `host` is NUL-terminated, the session handle is valid.
    let raw_connect = unsafe { WinHttpConnect(session.0, PCWSTR(host.as_ptr()), parsed.port, 0) };
    if raw_connect.is_null() {
        return Err("WinHttpConnect failed".to_string());
    }
    let connect = Handle(raw_connect);

    let verb = to_wide("GET");
    let path = to_wide(&parsed.path);
    let mut flags = WINHTTP_OPEN_REQUEST_FLAGS(0);
    if parsed.https {
        flags = WINHTTP_FLAG_SECURE;
    }
    // SAFETY: valid connect handle; all strings are NUL-terminated and live
    // for the duration of the call; no accept-types list is supplied.
    let raw_request = unsafe {
        WinHttpOpenRequest(
            connect.0,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        )
    };
    if raw_request.is_null() {
        return Err("WinHttpOpenRequest failed".to_string());
    }
    let request = Handle(raw_request);

    // Explicit redirect policy: follow HTTP(S) -> HTTP(S) redirects (e.g. from
    // raw.githubusercontent.com), but never downgrade HTTPS to HTTP.  WinHTTP's
    // default is the same safe policy; setting it explicitly documents intent
    // and guards against configuration changes.
    let redirect_policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
    // SAFETY: valid request handle; the option expects a DWORD buffer, which
    // lives for the duration of the call.
    unsafe {
        let _ = WinHttpSetOption(
            Some(request.0 as *const c_void),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&redirect_policy.to_ne_bytes()),
        );
    }

    // The session User-Agent is sent automatically; add the per-request
    // Accept/API-version headers.  The slice length is passed explicitly, no
    // NUL terminator is required.
    let headers_text = format!("Accept: {accept}\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
    let headers: Vec<u16> = headers_text.encode_utf16().collect();
    // SAFETY: valid request handle; header buffer lives across the call.
    unsafe { WinHttpSendRequest(request.0, Some(&headers[..]), None, 0, 0, 0) }
        .map_err(|err| format!("WinHttpSendRequest failed: {err}"))?;
    // SAFETY: valid request handle, reserved parameter must be null.
    unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) }
        .map_err(|err| format!("WinHttpReceiveResponse failed: {err}"))?;

    // Check the HTTP status; only 200 is accepted.  3xx that WinHTTP could not
    // follow, 403 rate limits, 404, 5xx etc. all fail here.
    let mut status: u32 = 0;
    let mut status_len: u32 = std::mem::size_of::<u32>() as u32;
    // SAFETY: status is a u32 and status_len is its size in bytes; the API
    // writes the numeric status code because WINHTTP_QUERY_FLAG_NUMBER is set.
    let status_query = unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut status_len,
            std::ptr::null_mut(),
        )
    };
    status_query.map_err(|err| format!("WinHttpQueryHeaders(status) failed: {err}"))?;
    if status != 200 {
        return Err(format!("HTTP status {status}"));
    }

    // Read the body in chunks until WinHTTP reports no more data, enforcing the
    // size cap before each read.
    let mut body: Vec<u8> = Vec::new();
    let mut buffer = [0u8; 16 * 1024];
    loop {
        let mut available: u32 = 0;
        // SAFETY: valid request handle and out-pointer.
        unsafe { WinHttpQueryDataAvailable(request.0, &mut available) }
            .map_err(|err| format!("WinHttpQueryDataAvailable failed: {err}"))?;
        if available == 0 {
            break;
        }
        let remaining = MAX_RESPONSE_BYTES.saturating_sub(body.len());
        if remaining == 0 {
            return Err("response exceeds size limit".to_string());
        }
        let want = (available as usize).min(buffer.len()).min(remaining);
        let mut read: u32 = 0;
        // SAFETY: `buffer` has `want` writable bytes; `read` receives the count.
        unsafe {
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr() as *mut c_void,
                want as u32,
                &mut read,
            )
        }
        .map_err(|err| format!("WinHttpReadData failed: {err}"))?;
        if read == 0 {
            break;
        }
        let read = (read as usize).min(want);
        body.extend_from_slice(&buffer[..read]);
        if body.len() >= MAX_RESPONSE_BYTES {
            // Re-check on the next iteration: remaining == 0 -> size error if
            // the server still has data, otherwise the loop ends normally.
            let mut more: u32 = 0;
            // SAFETY: valid request handle and out-pointer.
            if unsafe { WinHttpQueryDataAvailable(request.0, &mut more) }.is_ok() && more == 0 {
                break;
            }
            return Err("response exceeds size limit".to_string());
        }
    }
    Ok(body)
}
