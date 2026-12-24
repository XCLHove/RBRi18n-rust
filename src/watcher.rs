//! Local translation watcher: hot-reloads
//! `<i18n_dir>/Translation.<Language>.json` when it changes on disk.
//!
//! The watcher is a named background thread (`RBRi18n-rust-Watch`) that uses
//! `ReadDirectoryChangesW` on the `RBRi18n-rust` directory.  Only notifications
//! for the configured language's `Translation.<Language>.json` are acted on;
//! other files (`User.<Language>.json`, other languages, the generated
//! `missing-translation.<Language>.json` work list, temporary files) are
//! ignored.  The file does not need to exist when the watcher starts: creating
//! it later is a change too, and removing it drops the translations it
//! contributed.
//!
//! Notifications for the watched name cover in-place writes, creation,
//! deletion and renames (including the temp-file rename an editor or the
//! remote updater uses for an atomic save).  After a notification the thread
//! waits [`DEBOUNCE`] so a burst of writes from one save is applied once, then
//! calls [`crate::translations::reload_file`], which stages a fresh table from
//! only `Translation.<Language>.json` and swaps it in when the file parses.
//! No other translation file is consulted: a key removed from the watched file
//! has no translation and the game displays its original text, even when
//! `User.<Language>.json` still defines that key.  Deleting the watched file
//! clears the table the same way.  A malformed or partially written file keeps
//! the last good translations; the next notification retries.  A metadata stamp
//! of the last successfully applied file state suppresses reloads for
//! notifications that were queued during the debounce and refer to the same
//! save.
//!
//! Entries still missing from the rebuilt table are pruned from the enabled
//! missing-translation report exactly like any other load.
//!
//! The directory handle is opened with `FILE_FLAG_OVERLAPPED`; the thread waits
//! on the I/O completion event and a stop event together, so teardown can
//! cancel the pending notification and join the thread ([`stop`]).  Watcher
//! failures are logged and never panic into the game.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime};

use windows::core::{HRESULT, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_IO_PENDING, ERROR_NOTIFY_ENUM_DIR, HANDLE, WAIT_FAILED, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadDirectoryChangesW, FILE_FLAGS_AND_ATTRIBUTES, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE, FILE_NOTIFY_CHANGE_CREATION,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
    FILE_SHARE_DELETE, FILE_SHARE_MODE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Threading::{
    CreateEventW, SetEvent, WaitForMultipleObjects, WaitForSingleObject, INFINITE,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

/// Name of the background watcher thread.
pub const WATCHER_THREAD_NAME: &str = "RBRi18n-rust-Watch";

/// Quiet period after a notification before the file is reloaded.  A single
/// editor save emits several notifications (truncate, writes, close); waiting
/// lets them settle so the reload normally sees the finished file.
const DEBOUNCE: Duration = Duration::from_millis(200);

/// `ReadDirectoryChangesW` output buffer: 64 KiB, `u64`-aligned as the API
/// requires.  Only records that fit are reported; an overflow is treated like
/// a change to the watched file because the target notification may have been
/// discarded.
const NOTIFY_BUFFER_QWORDS: usize = 8 * 1024;

/// Size of one `FILE_NOTIFY_INFORMATION` header (NextEntryOffset, Action,
/// FileNameLength) before the UTF-16 file name.
const NOTIFY_HEADER_BYTES: usize = 12;

/// File name watched for `language`, or `None` when `language` cannot safely
/// be part of a plain file name.  The same characters as the missing-report
/// name check are rejected so the watcher can never address a path outside the
/// translation directory.
fn translation_file_name(language: &str) -> Option<String> {
    let unsafe_language = language.is_empty()
        || language == "."
        || language == ".."
        || language.chars().any(|c| {
            c.is_control() || matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
        });
    if unsafe_language {
        return None;
    }
    Some(format!("Translation.{language}.json"))
}

/// Whether `name` (a file name from a directory notification) is the watched
/// `Translation.<Language>.json`.
///
/// The loader matches the `.<Language>.json` suffix exactly (case-sensitive),
/// so the language part is compared exactly too; only the `Translation`
/// prefix follows Windows' ASCII case-insensitive file-name matching.  Names
/// such as `User.zh.json`, `Translation.zh.json.tmp` or
/// `missing-translation.zh.json` do not match.
fn is_watched_translation_name(name: &str, language: &str) -> bool {
    let suffix = format!(".{language}.json");
    match name.strip_suffix(&suffix) {
        Some(stem) => stem.eq_ignore_ascii_case("Translation"),
        None => false,
    }
}

/// Whether any `FILE_NOTIFY_INFORMATION` record in `bytes` names the watched
/// file.  `Action` is irrelevant: added, modified, removed and both rename
/// actions all lead to a reload, which then reflects whatever is on disk.
fn buffer_mentions_target(bytes: &[u8], language: &str) -> bool {
    let mut offset = 0usize;
    loop {
        let Some(header_end) = offset.checked_add(NOTIFY_HEADER_BYTES) else {
            return false;
        };
        if header_end > bytes.len() {
            return false;
        }
        let next_offset = u32::from_le_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ]) as usize;
        let name_len = u32::from_le_bytes([
            bytes[offset + 8],
            bytes[offset + 9],
            bytes[offset + 10],
            bytes[offset + 11],
        ]) as usize;
        let Some(name_end) = header_end.checked_add(name_len) else {
            return false;
        };
        if name_end > bytes.len() {
            return false;
        }
        let units: Vec<u16> = bytes[header_end..name_end]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        let name = String::from_utf16_lossy(&units);
        if is_watched_translation_name(&name, language) {
            return true;
        }
        if next_offset == 0 {
            return false;
        }
        // Records are DWORD-aligned and start with a 12-byte header; reject a
        // malformed offset instead of looping forever on hostile input.
        if next_offset < NOTIFY_HEADER_BYTES || next_offset % 4 != 0 {
            return false;
        }
        let Some(next) = offset.checked_add(next_offset) else {
            return false;
        };
        if next >= bytes.len() || next <= offset {
            return false;
        }
        offset = next;
    }
}

/// Owned Win32 handle closed on drop.
struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: the handle is uniquely owned and closed exactly once.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

// HANDLE is a raw pointer wrapper without Send/Sync impls.  These handles are
// kernel event objects that may be used from any thread; the Arc around the
// stop event only closes it after both the owner and the watcher thread are
// done with it.
unsafe impl Send for OwnedHandle {}
unsafe impl Sync for OwnedHandle {}

struct ActiveWatcher {
    stop: Arc<OwnedHandle>,
    thread: Option<JoinHandle<()>>,
}

static ACTIVE: Mutex<Option<ActiveWatcher>> = Mutex::new(None);

fn lock_active() -> MutexGuard<'static, Option<ActiveWatcher>> {
    ACTIVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn create_event(manual_reset: bool) -> Result<OwnedHandle, String> {
    // SAFETY: no security attributes or name are supplied; both are optional.
    unsafe { CreateEventW(None, manual_reset, false, PCWSTR::null()) }
        .map(OwnedHandle)
        .map_err(|err| err.to_string())
}

fn open_directory(dir: &Path) -> Result<OwnedHandle, String> {
    let wide: Vec<u16> = dir
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let share = FILE_SHARE_MODE(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0);
    let flags = FILE_FLAGS_AND_ATTRIBUTES(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OVERLAPPED.0);
    // SAFETY: `wide` is NUL-terminated and lives across the call; the directory
    // handle is opened for asynchronous change notifications.
    unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_LIST_DIRECTORY.0,
            share,
            None,
            OPEN_EXISTING,
            flags,
            None,
        )
    }
    .map(OwnedHandle)
    .map_err(|err| err.to_string())
}

fn stop_signaled(stop: &OwnedHandle) -> bool {
    // SAFETY: `stop` is a live event handle.
    unsafe { WaitForSingleObject(stop.0, 0) == WAIT_OBJECT_0 }
}

/// Wait up to `duration` for the stop event; true when it was signaled.
fn wait_for_stop(stop: &OwnedHandle, duration: Duration) -> bool {
    let millis = duration.as_millis().min(u32::MAX as u128) as u32;
    // SAFETY: `stop` is a live event handle.
    unsafe { WaitForSingleObject(stop.0, millis) == WAIT_OBJECT_0 }
}

fn cancel_pending(handle: HANDLE, overlapped: &OVERLAPPED) {
    // SAFETY: `overlapped` is the still-outstanding operation on `handle`; the
    // final wait ensures the kernel no longer writes to the buffer before the
    // caller drops it.
    unsafe {
        let _ = CancelIoEx(handle, Some(overlapped));
        let mut transferred = 0u32;
        let _ = GetOverlappedResult(handle, overlapped, &mut transferred, true);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileStamp {
    missing: bool,
    len: u64,
    modified: Option<SystemTime>,
    created: Option<SystemTime>,
}

impl FileStamp {
    fn missing() -> Self {
        Self {
            missing: true,
            len: 0,
            modified: None,
            created: None,
        }
    }
}

/// Metadata stamp used only to suppress duplicate notifications for a state
/// that was already applied.  `None` means the metadata could not be read for
/// a reason other than absence; such a state is never considered equal.
fn file_stamp(path: &Path) -> Option<FileStamp> {
    match std::fs::metadata(path) {
        Ok(metadata) => Some(FileStamp {
            missing: false,
            len: metadata.len(),
            modified: metadata.modified().ok(),
            created: metadata.created().ok(),
        }),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Some(FileStamp::missing()),
        Err(_) => None,
    }
}

/// Rebuild and apply the translation table for one settled change, logging the
/// outcome.  `last_stamp` remembers the last state actually applied.
fn apply_reload(target: &Path, last_stamp: &mut Option<FileStamp>) {
    let before = file_stamp(target);
    if let (Some(stamp), Some(last)) = (before.as_ref(), last_stamp.as_ref()) {
        if stamp == last {
            return;
        }
    }

    match crate::translations::reload_file(target) {
        Ok(entries) => {
            let after = file_stamp(target);
            if let Some(after_stamp) = after {
                // Only remember the state when the file did not change while
                // it was being read; otherwise the queued notification for
                // that newer change must still trigger a reload.
                if before.as_ref() == Some(&after_stamp) {
                    *last_stamp = Some(after_stamp);
                }
            }
            if before.as_ref().is_some_and(|stamp| stamp.missing) {
                crate::log::write(format_args!(
                    "[i18n] Translation file {} is missing; cleared translations ({} entries)",
                    target.display(),
                    entries
                ));
            } else {
                crate::log::write(format_args!(
                    "[i18n] Hot-reloaded translation file {} ({} entries)",
                    target.display(),
                    entries
                ));
            }
        }
        // Already in the log-ready `[i18n] Failed to read/parse ...` format.
        // The last good table stays active and no stamp is recorded, so a
        // later notification for the finished save tries again.
        Err(message) => crate::log::write(format_args!("{}", message)),
    }
}

fn watch_loop(
    language: &str,
    target: &Path,
    directory: OwnedHandle,
    io_event: OwnedHandle,
    stop: &OwnedHandle,
    ready: Option<std::sync::mpsc::SyncSender<()>>,
) -> Result<(), String> {
    let mut ready = ready;
    let filter = FILE_NOTIFY_CHANGE(
        FILE_NOTIFY_CHANGE_FILE_NAME.0
            | FILE_NOTIFY_CHANGE_LAST_WRITE.0
            | FILE_NOTIFY_CHANGE_SIZE.0
            | FILE_NOTIFY_CHANGE_CREATION.0,
    );
    let buffer_bytes = NOTIFY_BUFFER_QWORDS * std::mem::size_of::<u64>();
    let mut buffer = vec![0u64; NOTIFY_BUFFER_QWORDS];
    let mut last_stamp: Option<FileStamp> = None;

    loop {
        if stop_signaled(stop) {
            return Ok(());
        }

        let mut overlapped = OVERLAPPED::default();
        overlapped.hEvent = io_event.0;
        // SAFETY: the handle is an open directory opened for overlapped I/O;
        // `buffer` is aligned and large enough; `overlapped` stays alive until
        // the operation completes below.
        let started = unsafe {
            ReadDirectoryChangesW(
                directory.0,
                buffer.as_mut_ptr() as *mut c_void,
                buffer_bytes as u32,
                false,
                filter,
                None,
                Some(&mut overlapped),
                None,
            )
        };
        if let Err(err) = started {
            // ERROR_IO_PENDING is the normal result for an asynchronous wait.
            if err.code() != HRESULT::from_win32(ERROR_IO_PENDING.0) {
                return Err(format!("ReadDirectoryChangesW failed: {err}"));
            }
        }

        // The first request is now pending, so any later change is buffered by
        // the system even while this thread is not scheduled.  Tell `spawn` it
        // can return; later iterations reuse the already-ready notification.
        if let Some(ready) = ready.take() {
            let _ = ready.send(());
        }

        let handles = [io_event.0, stop.0];
        // SAFETY: both entries are live event handles; `stop` is waited on
        // after the completion event, so stop is index 1.
        let wait = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        if wait == WAIT_FAILED {
            return Err(format!(
                "WaitForMultipleObjects failed: {}",
                windows::core::Error::from_thread()
            ));
        }
        if wait.0 == WAIT_OBJECT_0.0 + 1 {
            cancel_pending(directory.0, &overlapped);
            return Ok(());
        }
        if wait != WAIT_OBJECT_0 {
            return Err(format!(
                "WaitForMultipleObjects returned unexpected value {}",
                wait.0
            ));
        }

        let mut transferred = 0u32;
        let mut lost_notifications = false;
        // SAFETY: the completion event was signaled; the operation is done or
        // a completion status such as overflow is reported here.
        if let Err(err) =
            unsafe { GetOverlappedResult(directory.0, &overlapped, &mut transferred, false) }
        {
            if err.code() == HRESULT::from_win32(ERROR_NOTIFY_ENUM_DIR.0) {
                lost_notifications = true;
            } else {
                return Err(format!("ReadDirectoryChangesW failed: {err}"));
            }
        }

        let returned = (transferred as usize).min(buffer_bytes);
        // SAFETY: the kernel initialized `returned` bytes of `buffer`; the
        // slice is only read before the next request reuses the buffer.
        let bytes = unsafe { std::slice::from_raw_parts(buffer.as_ptr() as *const u8, returned) };
        // Zero bytes without the overflow status should not happen on a
        // completed request; treat it as lost notifications as well.
        let relevant = lost_notifications
            || returned == 0
            || buffer_mentions_target(&bytes[..returned], language);
        if !relevant {
            continue;
        }

        if wait_for_stop(stop, DEBOUNCE) {
            return Ok(());
        }
        apply_reload(target, &mut last_stamp);
    }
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

/// Start watching `<i18n_dir>/Translation.<Language>.json`.
///
/// Any watcher already started by this process is stopped first.  An unsafe
/// `Language` value (one that cannot form a plain file name) disables watching
/// with a log record.  The thread is detached from the caller but tracked so
/// [`stop`] can join it.  A failure to create the thread is logged and never
/// propagated to the game.
pub fn spawn(i18n_dir: PathBuf, language: String) {
    let Some(file_name) = translation_file_name(&language) else {
        crate::log::write(format_args!(
            "[i18n] Translation file watcher disabled: Language cannot form a safe file name"
        ));
        return;
    };
    stop();

    // Open the directory before returning so changes made immediately after
    // this call are already buffered for the watcher thread.
    let directory = match open_directory(&i18n_dir) {
        Ok(handle) => handle,
        Err(err) => {
            crate::log::write(format_args!(
                "[i18n] Failed to watch {}: {}",
                i18n_dir.join(&file_name).display(),
                err
            ));
            return;
        }
    };
    let io_event = match create_event(false) {
        Ok(event) => event,
        Err(err) => {
            crate::log::write(format_args!(
                "[i18n] Failed to spawn translation file watcher: {}",
                err
            ));
            return;
        }
    };
    let stop_event = match create_event(true) {
        Ok(event) => Arc::new(event),
        Err(err) => {
            crate::log::write(format_args!(
                "[i18n] Failed to spawn translation file watcher: {}",
                err
            ));
            return;
        }
    };
    let target = i18n_dir.join(file_name);
    let thread_stop = Arc::clone(&stop_event);
    let thread_target = target.clone();
    let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<()>(0);
    let spawned = thread::Builder::new()
        .name(WATCHER_THREAD_NAME.to_string())
        .spawn(move || {
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                watch_loop(
                    &language,
                    &thread_target,
                    directory,
                    io_event,
                    &thread_stop,
                    Some(ready_tx),
                )
            }));
            match outcome {
                Ok(Ok(())) => {}
                Ok(Err(message)) => crate::log::write(format_args!(
                    "[i18n] Translation file watcher stopped: {}",
                    message
                )),
                Err(payload) => crate::log::write(format_args!(
                    "[i18n] Translation file watcher panicked: {}",
                    panic_message(payload.as_ref())
                )),
            }
        });

    match spawned {
        Ok(thread) => {
            *lock_active() = Some(ActiveWatcher {
                stop: stop_event,
                thread: Some(thread),
            });
            // Wait until the first notification request is pending (normally
            // immediate) so changes made right after `spawn` cannot slip past
            // the watcher.  On a thread failure the sender is dropped and this
            // returns at once; the failure itself is logged by the thread.
            let _ = ready_rx.recv_timeout(Duration::from_secs(1));
            crate::log::write(format_args!(
                "[i18n] Watching translation file {} for changes",
                target.display()
            ));
        }
        Err(err) => crate::log::write(format_args!(
            "[i18n] Failed to spawn translation file watcher: {}",
            err
        )),
    }
}

/// Stop and join the active watcher, if any.  Idempotent and safe to call from
/// plugin teardown; cancels the pending directory notification so the thread
/// exits promptly.
pub fn stop() {
    let active = { lock_active().take() };
    let Some(mut active) = active else {
        return;
    };
    // SAFETY: the event handle is kept alive by the Arc held here and by the
    // watcher thread until it exits.
    unsafe {
        let _ = SetEvent(active.stop.0);
    }
    if let Some(thread) = active.thread.take() {
        if thread.thread().id() != thread::current().id() {
            let _ = thread.join();
        }
    }
}
