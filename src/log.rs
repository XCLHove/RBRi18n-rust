//! Thread-safe file logging for RBRi18n-rust.
//!
//! Mirrors `Utils/LogUtil.cpp` / `LogUtil.h`:
//!
//! * `init` corresponds to `LogUtil::SetLogFile`: the previous log file (if
//!   any) is closed and the new file is created/truncated.  A failed open
//!   leaves logging disabled (the original's `wofstream` simply stays closed).
//! * `write` corresponds to `LogUtil::ToFile`: every record is one line
//!   `[YYYY-MM-DD HH:MM:SS.mmm] message\n` using **local time** with
//!   milliseconds, and is flushed immediately.  `info` is the `ToFile(const
//!   std::string&)` convenience wrapper.
//! * Before `init` (or after a failed `init`) every call is a no-op, matching
//!   `if (!output.is_open()) return;`.
//!
//! Deliberate differences from the C++ implementation (all improvements):
//!
//! * The C++ writes through `std::wofstream` in text mode: the output is
//!   CRLF-translated and, on a non-Chinese Windows locale, non-ASCII text can
//!   be dropped by the stream's codecvt.  We write raw **UTF-8** bytes and
//!   terminate each record with a single `\n` (LF), as specified for the Rust
//!   port.
//! * `FormatLog` formats into a fixed 256-byte buffer (silently truncating long
//!   messages, and overflowing for >255 bytes on some toolchains).  Rust's
//!   formatting has no length limit, so long messages are written in full.
//! * All I/O errors are ignored rather than throwing; logging can never panic
//!   or take the game down.  A poisoned mutex is recovered via `into_inner`.
//! * The file is only locked while writing one record (formatting happens
//!   before taking the lock and the error handling is done under the same
//!   short critical section).  The C++ held a mutex for the whole write and
//!   `Hook_WriteText` even touched its missing-translation set without a lock.
//!
//! The caller supplies the log path.  Like the original (whose log file is
//! opened by the plugin entry point), this module does not choose a default
//! location.

use std::fmt::Arguments;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::GetLocalTime;

/// The currently open log file, if any.  `None` means logging is disabled
/// (never initialized, failed open, or closed).
static LOG_FILE: OnceLock<Mutex<Option<File>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<File>> {
    // On panic the mutex may be poisoned; `into_inner` recovers the guard so a
    // single failed log operation can never disable logging forever.
    LOG_FILE.get_or_init(|| Mutex::new(None))
}

/// Create/truncate `path` and make it the active log file.
///
/// Calling this again closes the previous file and reopens/truncates the new
/// one (the same path may be passed to restart the log).  If the file cannot be
/// opened, the old file is closed and logging becomes a no-op; this function
/// never panics.
pub fn init(path: &Path) {
    // Open first, then swap under the lock.  Opening with `truncate(true)` is
    // the same as the original's default `std::wofstream` open mode.  The old
    // handle is closed when the `Option<File>` is overwritten.
    let opened = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .ok();
    let mut guard = slot().lock().unwrap_or_else(|e| e.into_inner());
    *guard = opened;
}

/// Write one timestamped, newline-terminated record and flush it.
///
/// Thread-safe: the whole record is written and flushed under one mutex, so
/// records from concurrent threads never interleave.  A no-op when no log file
/// is open.  Never panics; write/flush failures are ignored (like a `wofstream`
/// that has gone bad).
pub fn write(args: Arguments<'_>) {
    // Format before locking so that a `Display` implementation which itself
    // calls `log::write` cannot deadlock on a non-reentrant mutex.  `fmt::write`
    // returns `Err` if the `Display` impl fails; treat that as "nothing to log".
    let mut message = String::new();
    if std::fmt::write(&mut message, args).is_err() {
        return;
    }

    let mut guard = slot().lock().unwrap_or_else(|e| e.into_inner());
    let Some(file) = guard.as_mut() else {
        return;
    };

    let line = format!("[{}] {}\n", timestamp(), message);
    // `File::write_all` + `flush`: the original also flushes every record
    // (`std::endl`), so the log is complete even if the game crashes later.
    let _ = file.write_all(line.as_bytes());
    let _ = file.flush();
}

/// Convenience wrapper for a complete message: `log::info("text")`.
///
/// Part of the module's public contract (the counterpart of `LogUtil::ToFile`);
/// the current runtime uses `write` directly, so rustc sees this as unused in
/// this private module.
#[allow(dead_code)]
pub fn info(message: &str) {
    write(format_args!("{}", message));
}

/// Current local time formatted as `YYYY-MM-DD HH:MM:SS.mmm`.
///
/// `GetLocalTime` is the same source the original used (`localtime_s` on the
/// current system clock); calling it directly avoids pulling in a date/time
/// crate and correctly applies the user's time zone and DST.
fn timestamp() -> String {
    // SAFETY: `GetLocalTime` has no preconditions; the windows crate wraps the
    // out-parameter and returns the SYSTEMTIME by value.
    let st: SYSTEMTIME = unsafe { GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond, st.wMilliseconds
    )
}
