//! Translation store: loads `*.{lang}.json` files and looks up UI strings.
//!
//! This is a port of the translation half of `RBR/HackMenuText.cpp`:
//! `LoadTranslationFile`, `LoadTranslationDir`, the lookup code in
//! `Hook_WriteText` / `Hook_MenuTextDraw`, and the shared missing-translation
//! bookkeeping (`g_translations`, `g_disabledCategories`, `g_loggedMisses`).
//!
//! # File format (mirrors `LoadTranslationFile`)
//!
//! Only the **top-level JSON object** is inspected; a valid non-object document
//! (array, string, ...) contributes nothing and is not an error.
//!
//! Deliberate deviation from the literal C++ here: nlohmann's `items()` also
//! iterates a top-level *array*, using `"0"`, `"1"`, ... as keys, so the
//! original would load an array of strings as legacy entries under numeric
//! keys (and an array of objects as categories `"0"`, `"1"`, ... - verified
//! against the bundled nlohmann 3.10.5).  The Rust port's contract is
//! "top-level JSON object only", so arrays are ignored.  Every shipped
//! translation file is a top-level object; a differential probe showed all
//! object documents behave identically.
//!
//! * `"category": { "key": "value", ... }` - categorised format.  If `category`
//!   is listed in `DisableCategories`, the whole category is skipped.  Only
//!   string values with a non-empty key are stored; numbers, booleans, null,
//!   arrays and nested objects are ignored.
//! * `"key": "value"` - legacy flat format.  Stored directly when the key (the
//!   member name) is non-empty.  `DisableCategories` does **not** apply to this
//!   format.
//! * Any other top-level value type is ignored.
//!
//! A later file/entry overrides an earlier value for the same key.  JSON
//! objects are visited in sorted key order: `serde_json`'s default map is a
//! `BTreeMap`, just like nlohmann's default `std::map` in the C++ code.  For
//! duplicate keys *inside one JSON object* both parsers keep the last value
//! (nlohmann 3.10.5 assigns through `operator[]`, serde_json's map insert
//! overwrites).  Section order therefore is: files in ascending file-name
//! order, categories/keys in sorted order, later wins.
//!
//! `load_dir` sorts the matching file names before loading.  The C++ used
//! `std::filesystem::directory_iterator` in unspecified directory order, so
//! this is a determinism improvement (the set of loaded files is identical:
//! regular files whose name is longer than and ends with `.{lang}.json`).
//! nlohmann also skips a leading UTF-8 BOM; we strip one before parsing.
//!
//! # Lookup semantics (and the three states)
//!
//! [`translate_for`](TranslationStore::translate_for) returns:
//!
//! * `Some(non_empty)` - translation found, use it;
//! * `Some(String::new())` - the key **exists** but maps to `""`.  This is
//!   deliberately *not* treated as missing and never logged: the C++ `WriteText`
//!   path checks `if (!translated.empty())` and falls back to the original text,
//!   while the `MenuText` path converts `""` into a wide string containing only
//!   the terminating NUL (`size() == 1`, non-empty), so the original line is
//!   swallowed and blank text is drawn.  The hooks reproduce both behaviours
//!   from `Some("")`; returning `None` here would lose that distinction;
//! * `None` - the key is absent.  If the key is non-empty and has not been
//!   logged before, it is added to `logged_misses` and
//!   `[WriteText] Missing translation: {key}` or
//!   `[MenuText] Missing translation: {key}` is written.  An empty key never
//!   logs.
//!
//! `logged_misses` is shared by both `TextSource` values, exactly like the
//! single `g_loggedMisses` set in C++: a key missed first via `WriteText` is
//! not logged again when `MenuText` misses it (and vice versa).  The set lives
//! in the store; [`init`] resets it together with the translations.
//!
//! # Missing-translation report
//!
//! In addition to the once-only log record, missed keys are collected in the
//! standalone `missing-translation.json` report (see
//! [`MISSING_TRANSLATION_FILE`] and [`enable_missing_report`]).  The report is
//! a top-level JSON object mapping each missing key to `""` (or to the
//! non-empty translation it was last edited to) and is written with sorted
//! keys:
//!
//! ```json
//! {
//!   "Cancel": "",
//!   "Some untranslated label": ""
//! }
//! ```
//!
//! The report is a maintenance work list, not a translation source: only
//! files matching `*.<Language>.json` are loaded.  A maintainer replaces each
//! `""` with a translation and adds the entry to a loaded translation file.
//! Entries whose key is present in the translation table are pruned when the
//! report is enabled and whenever [`load_file`] hot-reloads a translation
//! file.  The report therefore accumulates keys across runs until they are
//! translated, while already translated keys disappear automatically.
//!
//! Note that normal translation files treat `""` as an existing translation
//! (the original three-state lookup semantics).  Do not load a worklist that
//! still has untranslated `""` placeholders as a translation file: only merge
//! non-empty translated entries, or translate the whole list first.
//!
//! The report is only read for those pending entries; a key is never taken
//! from it as a translation.  `""` marks an untranslated entry and any
//! non-empty string a maintainer entered is preserved across rewrites.
//! Legacy reports using `null` are still accepted and migrated to `""` when
//! the report is next written.  An unreadable report, invalid JSON, or a
//! document whose structure is not a flat/categorised object of string entries
//! (legacy `null` allowed) is left untouched for the whole run (after one log
//! record), so hand edits cannot be lost by being silently overwritten.
//!
//! Thread safety: the global store is a `Mutex<TranslationStore>`; poisoned
//! locks are recovered with `into_inner`, so a panic elsewhere can never make
//! lookups fail.  The global [`load_file`] releases the store lock before
//! writing a parse-error record to the log.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};

use serde_json::Value;

/// Name of the generated missing-translation report inside the runtime
/// directory (`<game root>/RBRi18n-rust/`).  It deliberately does not match
/// the `*.<Language>.json` translation-file pattern.
pub const MISSING_TRANSLATION_FILE: &str = "missing-translation.json";

/// Which hooked rendering path is asking for a translation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextSource {
    /// `IRBRGame::WriteText` hook.
    WriteText,
    /// `sub_4728F0` menu-text draw hook.
    MenuText,
}

impl TextSource {
    /// Label used in `Missing translation` log records: `WriteText` / `MenuText`.
    pub fn log_label(self) -> &'static str {
        match self {
            TextSource::WriteText => "WriteText",
            TextSource::MenuText => "MenuText",
        }
    }
}

/// Pending missing-translation report behind `missing-translation.json`.
///
/// `entries` maps each missing key to the value currently stored in the
/// report: `""` is the generated placeholder for an untranslated key, and a
/// non-empty string is a translation entered by a maintainer.  Values are
/// preserved when the report is rewritten.
#[derive(Debug, Default)]
struct MissingReport {
    path: Option<PathBuf>,
    entries: BTreeMap<String, String>,
    /// `false` after a read/parse error: keep the existing file untouched for
    /// this run and only keep logging misses.
    writable: bool,
}

impl MissingReport {
    /// Point at `path` (or `None` to disable reporting), load pending entries
    /// from an existing report, and prune entries now present in
    /// `translations`.
    fn configure(&mut self, path: Option<&Path>, translations: &HashMap<String, String>) {
        self.path = path.map(Path::to_path_buf);
        self.entries.clear();
        self.writable = path.is_some();
        let Some(path) = path else {
            return;
        };

        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
            Err(err) => {
                self.writable = false;
                crate::log::write(format_args!(
                    "[i18n] Failed to read missing translation file {}: {}",
                    path.display(),
                    err
                ));
                return;
            }
        };
        let text = match std::str::from_utf8(&bytes) {
            Ok(text) => text,
            Err(err) => {
                self.writable = false;
                crate::log::write(format_args!(
                    "[i18n] Failed to parse missing translation file {}: {}",
                    path.display(),
                    err
                ));
                return;
            }
        };
        // Like the translation loader, accept a leading UTF-8 BOM.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let root: Value = match serde_json::from_str(text) {
            Ok(root) => root,
            Err(err) => {
                self.writable = false;
                crate::log::write(format_args!(
                    "[i18n] Failed to parse missing translation file {}: {}",
                    path.display(),
                    err
                ));
                return;
            }
        };
        let (entries, migrated_nulls) = match parse_report_entries(&root) {
            Ok(parsed) => parsed,
            Err(reason) => {
                self.writable = false;
                crate::log::write(format_args!(
                    "[i18n] Failed to parse missing translation file {}: {}",
                    path.display(),
                    reason
                ));
                return;
            }
        };
        self.entries = entries;
        let pruned = self.prune_entries(translations);
        if pruned || migrated_nulls {
            // Persist an old-style null report in the new empty-string form,
            // and drop keys that are already translated.
            self.persist_and_log();
        }
    }

    /// Add a newly missed key with the generated `""` placeholder and
    /// persist the report.  Existing entries (including edited strings) are
    /// left untouched.
    fn record(&mut self, key: &str) {
        if key.is_empty() || self.path.is_none() || !self.writable {
            return;
        }
        if self.entries.contains_key(key) {
            return;
        }
        self.entries.insert(key.to_owned(), String::new());
        self.persist_and_log();
    }

    /// Remove entries whose key is now present in the translation table.
    /// Returns whether anything was removed.
    fn prune_entries(&mut self, translations: &HashMap<String, String>) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|key, _| !translations.contains_key(key));
        self.entries.len() != before
    }

    /// Drop entries whose key is now present in the translation table and
    /// persist when anything changed.
    fn prune_resolved(&mut self, translations: &HashMap<String, String>) {
        if self.path.is_none() || !self.writable {
            return;
        }
        if self.prune_entries(translations) {
            self.persist_and_log();
        }
    }

    fn persist_and_log(&mut self) {
        if let Err(message) = self.persist() {
            crate::log::write(format_args!("{}", message));
        }
    }

    /// Write the report atomically (temp file in the same directory, then
    /// rename) as pretty-printed UTF-8 JSON with a trailing newline.
    fn persist(&self) -> Result<(), String> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if !self.writable {
            return Ok(());
        }
        let mut bytes = serde_json::to_vec_pretty(&self.entries).map_err(|err| {
            format!(
                "[i18n] Failed to write missing translation file {}: {}",
                path.display(),
                err
            )
        })?;
        bytes.push(b'\n');

        // One writer per process is guaranteed by the store mutex, so a
        // PID-qualified staging name only has to avoid collisions with other
        // processes (and with a leftover temp file from an earlier crash).
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(MISSING_TRANSLATION_FILE);
        let tmp_path = path.with_file_name(format!("{}.{}.tmp", file_name, std::process::id()));
        if let Err(err) = std::fs::write(&tmp_path, &bytes) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(format!(
                "[i18n] Failed to write missing translation file {}: {}",
                path.display(),
                err
            ));
        }
        if let Err(err) = std::fs::rename(&tmp_path, path) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(format!(
                "[i18n] Failed to write missing translation file {}: {}",
                path.display(),
                err
            ));
        }
        Ok(())
    }
}

/// Flatten an existing report into `key -> value`.
///
/// Generated reports are flat (`"key": ""`); edited files may also use the
/// categorized translation shape (`"category": { "key": "" }`).  Both are
/// accepted.  Every retained entry must be a string, or legacy `null` (read as
/// the `""` placeholder and migrated on the next write); anything else is
/// rejected so that a later rewrite cannot silently drop hand-written data.
/// Empty member names are rejected for the same reason.
///
/// Returns the entries and whether any legacy `null` placeholder was seen.
fn parse_report_entries(root: &Value) -> Result<(BTreeMap<String, String>, bool), String> {
    let mut entries = BTreeMap::new();
    let mut migrated_nulls = false;
    let Value::Object(top) = root else {
        return Err("expected a top-level JSON object".to_string());
    };
    for (key, value) in top {
        if key.is_empty() {
            return Err("empty keys are not allowed".to_string());
        }
        match value {
            Value::Object(children) => {
                for (child_key, child_value) in children {
                    if child_key.is_empty() {
                        return Err("empty keys are not allowed".to_string());
                    }
                    match child_value {
                        Value::String(text) => {
                            entries.insert(child_key.clone(), text.clone());
                        }
                        Value::Null => {
                            migrated_nulls = true;
                            entries.insert(child_key.clone(), String::new());
                        }
                        other => {
                            return Err(format!(
                                "unsupported value for key {:?} (expected a string): {}",
                                child_key,
                                json_type_name(other)
                            ));
                        }
                    }
                }
            }
            Value::String(text) => {
                entries.insert(key.clone(), text.clone());
            }
            Value::Null => {
                migrated_nulls = true;
                entries.insert(key.clone(), String::new());
            }
            other => {
                return Err(format!(
                    "unsupported value for key {:?} (expected a string or category object): {}",
                    key,
                    json_type_name(other)
                ));
            }
        }
    }
    Ok((entries, migrated_nulls))
}

/// Human-readable JSON type for missing-translation report diagnostics.
fn json_type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// A standalone translation map with its own disabled-category set and
/// once-only missing-key log.  The running plugin uses the process-global
/// instance behind [`init`] / [`translate_for`] / [`load_file`] /
/// [`load_dir`].
#[derive(Debug, Default)]
pub struct TranslationStore {
    map: HashMap<String, String>,
    disabled: BTreeSet<String>,
    logged_misses: HashSet<String>,
    missing: MissingReport,
}

impl TranslationStore {
    /// Empty store; `disabled` are categorised-format category names to skip.
    pub fn new(disabled: BTreeSet<String>) -> Self {
        Self {
            map: HashMap::new(),
            disabled,
            logged_misses: HashSet::new(),
            missing: MissingReport::default(),
        }
    }

    /// Configure the missing-translation report at `path`, loading pending
    /// entries and pruning keys already present in the table.  `None`
    /// disables reporting.
    fn configure_missing_report(&mut self, path: Option<&Path>) {
        self.missing.configure(path, &self.map);
    }

    /// Drop pending report entries that became resolvable through a hot
    /// reload.  Called by the global loader after a successful merge.
    fn prune_missing_report(&mut self) {
        self.missing.prune_resolved(&self.map);
    }

    /// Read, parse and merge a JSON translation file.
    ///
    /// On failure nothing is modified.  The returned `Err(String)` is the
    /// complete, log-ready message (see [`load_json_str`](Self::load_json_str));
    /// callers can write it verbatim.  A missing/unreadable file yields
    /// `[i18n] Failed to read {path}: {os error}`; invalid UTF-8 or invalid
    /// JSON yields `[i18n] Failed to parse {path}: {error}`.
    pub fn load_file(&mut self, path: &Path) -> Result<usize, String> {
        let bytes = std::fs::read(path)
            .map_err(|err| format!("[i18n] Failed to read {}: {}", path.display(), err))?;
        // nlohmann accepts any byte sequence in strings; Rust strings are UTF-8.
        // Invalid UTF-8 cannot be represented, so treat the file as unparseable
        // (rather than silently mangling translation values).
        let text = std::str::from_utf8(&bytes)
            .map_err(|err| format!("[i18n] Failed to parse {}: {}", path.display(), err))?;
        self.load_json_str(text, &path.display().to_string())
    }

    /// Parse `text` as a translation document and merge it into the store.
    ///
    /// `origin` names the source in diagnostics (for files it is the display
    /// path; for in-memory data any label).  On a JSON syntax error the store
    /// is left untouched and the error is
    /// `[i18n] Failed to parse {origin}: {serde_json error}`, i.e. the exact
    /// text the original logs from its `catch` block, ready to hand to
    /// [`crate::log::write`].
    ///
    /// Returns the number of entries accepted (inserted or overwritten),
    /// including entries assigned the empty string and including overrides of
    /// keys that already existed.  Disabled categories and ignored non-string
    /// values are not counted.
    pub fn load_json_str(&mut self, text: &str, origin: &str) -> Result<usize, String> {
        // nlohmann's parser skips a leading UTF-8 BOM; serde_json does not.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);

        let root: Value = serde_json::from_str(text)
            .map_err(|err| format!("[i18n] Failed to parse {origin}: {err}"))?;

        // "Only the top-level JSON object is read": arrays, strings, numbers,
        // booleans and null are valid JSON documents that contribute nothing.
        let Value::Object(categories) = root else {
            return Ok(0);
        };

        let mut accepted = 0usize;
        // `serde_json::Map` is a BTreeMap (default features), so iteration is in
        // sorted key order - the same order as nlohmann's `std::map::items()`.
        for (category, content) in &categories {
            match content {
                Value::Object(entries) => {
                    // Categorised format.  `DisableCategories` only applies
                    // here, and skips the category as a whole.
                    if self.disabled.contains(category.as_str()) {
                        continue;
                    }
                    for (key, value) in entries {
                        if let Value::String(translated) = value {
                            if !key.is_empty() {
                                self.map.insert(key.clone(), translated.clone());
                                accepted += 1;
                            }
                        }
                    }
                }
                Value::String(translated) => {
                    // Legacy flat format.  The member name is the lookup key;
                    // empty keys are rejected, disabled categories are ignored.
                    if !category.is_empty() {
                        self.map.insert(category.clone(), translated.clone());
                        accepted += 1;
                    }
                }
                _ => {}
            }
        }
        Ok(accepted)
    }

    /// Look up `key` for `source`; see the module docs for the three states
    /// (`Some(non-empty)`, `Some("")`, `None` + once-only miss log).
    ///
    /// This method writes the miss log itself (through [`crate::log::write`]),
    /// exactly like the lookup blocks in the C++ hooks did through `FormatLog`.
    pub fn translate_for(&mut self, source: TextSource, key: &str) -> Option<String> {
        if let Some(translated) = self.map.get(key) {
            // Found - including the empty-string translation.  Never log a
            // miss for a key that exists.
            return Some(translated.clone());
        }
        if !key.is_empty() && self.logged_misses.insert(key.to_owned()) {
            crate::log::write(format_args!(
                "[{}] Missing translation: {}",
                source.log_label(),
                key
            ));
            self.missing.record(key);
        }
        None
    }
}

// ---------------------------------------------------------------------------
// Process-global store
// ---------------------------------------------------------------------------

static STORE: OnceLock<Mutex<TranslationStore>> = OnceLock::new();

fn global() -> &'static Mutex<TranslationStore> {
    // Uses an empty disabled set if `init` was never called, so the public
    // functions are usable on their own.
    STORE.get_or_init(|| Mutex::new(TranslationStore::new(BTreeSet::new())))
}

fn lock_global() -> MutexGuard<'static, TranslationStore> {
    global()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// (Re)initialize the global store with a fresh map, a fresh `logged_misses`
/// set, no missing report and the given disabled categories.
///
/// The runtime calls this before loading local files.  Calling it again (e.g.
/// after the INI changed) discards all previously loaded
/// translations, miss-log history and missing-report configuration, mirroring
/// a fresh `LoadTranslations` run starting from empty globals.  Call
/// [`enable_missing_report`] after loading the initial translation files.
pub fn init(disabled: BTreeSet<String>) {
    let mut store = lock_global();
    *store = TranslationStore::new(disabled);
}

/// Enable the standalone missing-translation report at `path`.
///
/// The runtime calls this once, after [`init`] and the initial [`load_dir`],
/// with `<game root>/RBRi18n-rust/missing-translation.json` (see
/// [`MISSING_TRANSLATION_FILE`]).  An existing report is read so pending keys
/// and any values already entered by a maintainer survive across runs; keys
/// that are now available in the translation table are pruned immediately.
/// Passing a path after reporting was already enabled replaces the report.
///
/// If an existing report cannot be read or parsed, the failure is logged once
/// and the file is left untouched for this run (misses are still logged and
/// returned as before).  All report I/O errors are logged and never panic or
/// affect rendering.
pub fn enable_missing_report(path: &Path) {
    let mut store = lock_global();
    store.configure_missing_report(Some(path));
}

/// Load every regular file in `dir` whose name is longer than and ends with
/// `.{lang}.json`, in ascending file-name order, merging into the global store.
///
/// Files are not cleared first: entries loaded from a previous call remain
/// unless overwritten (the C++ never cleared `g_translations` either, apart
/// from process start).  Use [`init`] to reset the store.
///
/// Returns the total number of accepted entries (see
/// [`TranslationStore::load_json_str`]); parse failures are logged in the
/// `[i18n] Failed to parse {path}: {err}` format and skipped.  A missing or
/// unreadable directory returns 0.
pub fn load_dir(dir: &Path, lang: &str) -> usize {
    let suffix = format!(".{lang}.json");
    let reader = match std::fs::read_dir(dir) {
        Ok(reader) => reader,
        Err(_) => return 0,
    };

    let mut candidates: Vec<(std::ffi::OsString, PathBuf)> = Vec::new();
    for entry in reader.flatten() {
        let path = entry.path();
        // `is_file()` follows symlinks, like std::filesystem::directory_entry::
        // is_regular_file() used by the C++.
        if !path.is_file() {
            continue;
        }
        let file_name = entry.file_name();
        // Lossy conversion: on Windows names are UTF-16; unpaired surrogates
        // become U+FFFD.  A valid suffix is still recognised when it follows an
        // undecodable prefix.  All shipped translation names are ASCII.
        let name = file_name.to_string_lossy();
        if name.len() > suffix.len() && name.ends_with(&suffix) {
            candidates.push((file_name, path));
        }
    }
    // Deterministic load order (the C++ relied on directory_iterator order).
    candidates.sort_by(|a, b| a.0.cmp(&b.0));

    let mut total = 0usize;
    for (_, path) in candidates {
        if let Ok(count) = load_file_global(&path) {
            total += count;
        }
    }
    total
}

/// Load one file into the global store and return whether it was applied.
///
/// On any read/parse failure a log record is written (the `Err(String)` from
/// the store is the complete `[i18n] ...` line) and `false` is returned.
/// Read failures log `[i18n] Failed to read {path}: {os error}`; the C++ was
/// silent about them (it silently ignored missing/unopenable files).  After a
/// successful merge, pending entries in the enabled missing-translation report
/// whose keys are now available are pruned and the report is rewritten.
pub fn load_file(path: &Path) -> bool {
    load_file_global(path).is_ok()
}

/// Shared implementation of [`load_file`] and [`load_dir`].  The store lock is
/// released before a read/parse error is logged (missing-report write errors
/// found while pruning are logged by the report itself).
fn load_file_global(path: &Path) -> Result<usize, String> {
    let result = {
        let mut store = lock_global();
        let result = store.load_file(path);
        if result.is_ok() {
            // A hot reload may have supplied translations for keys that are
            // still listed in missing-translation.json.
            store.prune_missing_report();
        }
        result
    };
    if let Err(message) = &result {
        // Message is already in the exact `[i18n] Failed to parse/read ...`
        // format and contains no trailing newline; `write` adds the timestamp
        // prefix and line ending.
        crate::log::write(format_args!("{}", message));
    }
    result
}

/// Look up `key` in the global store for `source`.
///
/// Identical semantics to [`TranslationStore::translate_for`]: `Some(non-empty)`
/// = found, `Some("")` = present but empty (no miss log), `None` = missing
/// (once-only `[WriteText]` / `[MenuText] Missing translation: {key}` log when
/// the key is non-empty; also added to the missing-translation report when it
/// is enabled).
pub fn translate_for(source: TextSource, key: &str) -> Option<String> {
    let mut store = lock_global();
    store.translate_for(source, key)
}
