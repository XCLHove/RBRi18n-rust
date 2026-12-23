//! Configuration for RBRi18n-rust, read from the `[RBRi18n-rust]` section of
//! `RichardBurnsRally.ini`.
//!
//! Parity notes (source: `RBR/HackMenuText.cpp::LoadTranslations` and
//! `Utils/SimpleIni.h`):
//!
//! * The C++ code uses `CSimpleIniA` with `SetUnicode()` (UTF-8 storage) and the
//!   default settings: `SI_NoCase` section/key comparison, `bMultiKey = false`,
//!   `bMultiLine = false`.  We reproduce that parser here instead of pulling in
//!   an INI crate so the edge cases below stay under our control.
//! * Section and key names are compared ASCII case-insensitively.  On Windows
//!   `SI_NoCase<char>` is `_mbsicmp`; the plugin never calls `setlocale`, so in
//!   the "C" locale that is exactly ASCII case folding.  Only ASCII names
//!   (`RBRi18n-rust`, `Language`, ...) are ever looked up, so this is equivalent for
//!   every value the plugin actually reads.  (Non-ASCII section/key names are
//!   compared byte-for-byte by us; the original's behaviour there would depend
//!   on the process ANSI code page, but it never queries such names.)
//! * Duplicate keys: with `bMultiKey == false`, `AddEntry` overwrites
//!   `iKey->second = a_pValue`, i.e. the **last** value wins.  Duplicate
//!   `[section]` headers simply keep adding to the existing section map, so
//!   later entries are merged, and a later value for the same key wins.
//! * Comments: only lines whose first non-whitespace character is `;` or `#`
//!   are comments (the original skips contiguous comment lines via
//!   `LoadMultiLineText`).  There are **no inline comments**: `Key=value ; x`
//!   yields the value `value ; x`.  A `[section]` header may be followed by
//!   arbitrary text up to the end of the line.
//! * Whitespace is exactly `' '`, `'\t'`, `'\r'`, `'\n'` (`IsSpace`); leading
//!   whitespace of each line, whitespace around `=` (on the key side) and
//!   leading/trailing whitespace of values is stripped.  Other Unicode
//!   whitespace is kept.
//! * A UTF-8 BOM (EF BB BF) at the start of the file is consumed.  An embedded
//!   NUL byte terminates parsing (the original C string parser stops there).
//! * The original stores UTF-8 bytes in `std::string`/`char*` and then widens
//!   `FontFamily` byte-by-byte (`std::wstring(s.begin(), s.end())`), which
//!   corrupts non-ASCII font names.  Rust decodes the file as UTF-8, so
//!   `FontFamily=微软雅黑` yields the correct `String` "微软雅黑" (intentional
//!   improvement; invalid UTF-8 bytes become U+FFFD).  `Language` and
//!   `DisableCategories` are already compared as UTF-8 bytes by the original.
//! * Unknown keys and unknown sections are ignored.
//!
//! Font sizes and colours deliberately reproduce the original's loose C
//! conversions (`SimpleIni::GetLongValue` + `strtol`, and `ParseHexColor` +
//! `strtoul`), including their surprising "bad input" results.

use std::collections::BTreeSet;
use std::path::Path;

/// Default language (`Language=`): Chinese, as hardcoded in `LoadTranslations`.
pub const DEFAULT_LANGUAGE: &str = "zh";
/// Default for `AutoUpdate=`: automatic translation updates are enabled.
pub const DEFAULT_AUTO_UPDATE: bool = true;
/// Default font family.  The C++ code hardcodes `L"SimHei"`; `README.md` still
/// says "Arial Unicode MS", which is stale documentation.  Code wins.
pub const DEFAULT_FONT_FAMILY: &str = "SimHei";

/// The INI section read by RBRi18n-rust.
const SECTION: &str = "RBRi18n-rust";

/// `GetLongValue(..., default)` succeeds at most for 63-byte values: the
/// original copies into `char szValue[64]` (NUL included) and falls back to the
/// default if the value does not fit.
const LONG_VALUE_BUFFER_BYTES: usize = 64;

/// Base font heights (in 480p reference pixels) for the four `IRBRGame::EFonts`
/// values plus the dedicated menu-text font.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontSizes {
    pub small: i32,
    pub big: i32,
    pub debug: i32,
    pub heading: i32,
    pub menu: i32,
}

impl Default for FontSizes {
    fn default() -> Self {
        Self {
            small: 7,
            big: 8,
            debug: 6,
            heading: 8,
            menu: 8,
        }
    }
}

/// Approximate ARGB colours used when the game selects a menu colour.  The
/// representation is the same `D3DCOLOR_ARGB` `u32` the C++ code keeps in
/// `DWORD`: `0xAARRGGBB`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuColors {
    pub background: u32,
    pub selection: u32,
    pub icon: u32,
    pub text: u32,
    pub heading: u32,
}

impl Default for MenuColors {
    fn default() -> Self {
        Self {
            background: 0xFF32_3232,
            selection: 0xFFFF_0000,
            icon: 0xFFC8_C8C8,
            text: 0xFFFF_FFFF,
            heading: 0xFFFF_FFFF,
        }
    }
}

/// Parsed `[RBRi18n-rust]` configuration.  `Default` is exactly the set of values the
/// C++ globals start with, and is also what `load` returns when the INI file is
/// missing or unreadable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub language: String,
    /// Whether the background translation updater may start (`AutoUpdate=`).
    pub auto_update: bool,
    pub font_family: String,
    pub font_sizes: FontSizes,
    pub menu_colors: MenuColors,
    pub disabled_categories: BTreeSet<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: DEFAULT_LANGUAGE.to_string(),
            auto_update: DEFAULT_AUTO_UPDATE,
            font_family: DEFAULT_FONT_FAMILY.to_string(),
            font_sizes: FontSizes::default(),
            menu_colors: MenuColors::default(),
            disabled_categories: BTreeSet::new(),
        }
    }
}

impl Settings {
    /// Read `ini_path` and extract `[RBRi18n-rust]`.
    ///
    /// A missing or unreadable file (or a directory) yields defaults, mirroring
    /// `if (fs::exists(iniPath)) { ... if (ini.LoadFile(...) == SI_OK) { ... } }`.
    /// Like the original, a fresh `Settings` is produced on every call, so
    /// calling `load` again after the file changed never inherits old values.
    pub fn load(ini_path: &Path) -> Settings {
        match std::fs::read(ini_path) {
            Ok(bytes) => {
                // SimpleIni with SetUnicode keeps UTF-8 bytes untouched.  For
                // Rust strings we decode as UTF-8; invalid sequences become
                // U+FFFD so the parser can never see a broken `str`.
                let text = String::from_utf8_lossy(&bytes);
                Settings::from_ini_str(&text)
            }
            Err(_) => Settings::default(),
        }
    }

    /// Pure parser used by [`Settings::load`].
    ///
    /// The text is interpreted like `CSimpleIniA::LoadData` after
    /// `SetUnicode()`: leading UTF-8 BOM consumed, parsing stops at the first
    /// NUL, `[RBRi18n-rust]` matched case-insensitively, unknown keys ignored.
    pub fn from_ini_str(text: &str) -> Settings {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let text = match text.find('\0') {
            Some(pos) => &text[..pos],
            None => text,
        };
        let ini = Ini::parse(text);

        let mut settings = Settings::default();

        // Language: the original C++ calls
        // val = GetValue("RBRi18n", "Language", "zh"); RBRi18n-rust reads the
        // renamed section [RBRi18n-rust] via SECTION.
        //           if (val && val[0]) lang = NormalizeIniToken(val);
        // `GetValue` returns the stored value even when it is empty; an empty
        // stored value simply leaves the default "zh" in place.  A value of
        // `""` (two quote characters) is non-empty before normalisation, so it
        // becomes the empty language (and loads `..json` files) - replicated.
        if let Some(raw) = ini.get(SECTION, "Language") {
            if !raw.is_empty() {
                settings.language = normalize_ini_token(raw);
            }
        }

        // AutoUpdate: a new boolean switch (the C++ original always started the
        // updater).  Omitted, empty, or unrecognised values keep the default
        // (enabled), like the other keys.  `RBR_I18N_RUST_DISABLE_UPDATE` is an
        // additional override checked by the updater itself.
        if let Some(raw) = ini.get(SECTION, "AutoUpdate") {
            settings.auto_update = parse_bool(raw, settings.auto_update);
        }

        // FontFamily: if (ff && ff[0]) { s = NormalizeIniToken(ff); ... }
        // `""` therefore yields an empty font family, exactly like the C++.
        if let Some(raw) = ini.get(SECTION, "FontFamily") {
            if !raw.is_empty() {
                settings.font_family = normalize_ini_token(raw);
            }
        }

        // Font sizes: static_cast<int>(ini.GetLongValue(section, key, default)).
        let sizes = &mut settings.font_sizes;
        sizes.small = ini.get_long(SECTION, "FontSizeSmall", sizes.small);
        sizes.big = ini.get_long(SECTION, "FontSizeBig", sizes.big);
        sizes.debug = ini.get_long(SECTION, "FontSizeDebug", sizes.debug);
        sizes.heading = ini.get_long(SECTION, "FontSizeHeading", sizes.heading);
        sizes.menu = ini.get_long(SECTION, "FontSizeMenu", sizes.menu);

        // Menu colours: ParseHexColor(ini.GetValue(section, key, nullptr), default).
        // No NormalizeIniToken here: the raw value (with quotes, if any) is
        // handed to strtoul.
        let colors = &mut settings.menu_colors;
        colors.background = parse_hex_color(ini.get(SECTION, "ColorBackground"), colors.background);
        colors.selection = parse_hex_color(ini.get(SECTION, "ColorSelection"), colors.selection);
        colors.icon = parse_hex_color(ini.get(SECTION, "ColorIcon"), colors.icon);
        colors.text = parse_hex_color(ini.get(SECTION, "ColorText"), colors.text);
        colors.heading = parse_hex_color(ini.get(SECTION, "ColorHeading"), colors.heading);

        // DisableCategories: comma-separated, each token normalised, empties
        // skipped.  Normalisation happens *after* splitting on ',', so quoting
        // the whole list (`"a,b"`) does not work; quoting each token
        // (`"a","b"`) does.  The tokens only affect categorised JSON objects
        // (see `translations`), never legacy flat files.
        if let Some(raw) = ini.get(SECTION, "DisableCategories") {
            if !raw.is_empty() {
                for part in raw.split(',') {
                    let category = normalize_ini_token(part);
                    if !category.is_empty() {
                        settings.disabled_categories.insert(category);
                    }
                }
            }
        }

        settings
    }
}

/// Parse a boolean INI value for new options such as `AutoUpdate`.
///
/// Accepted (ASCII case-insensitive, surrounding `' '`/`'\t'`/`'\r'`/`'\n'`
/// ignored; one pair of surrounding double quotes is allowed):
///
/// * true: `true`, `yes`, `on`, `1`
/// * false: `false`, `no`, `off`, `0`
///
/// Anything else (including an empty value) returns `default`, so a typo never
/// silently changes the built-in default.  There are no inline comments in the
/// INI dialect; a trailing `; comment` makes the value unrecognised.
fn parse_bool(input: &str, default: bool) -> bool {
    let normalized = normalize_ini_token(input);
    let value = normalized.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
    if value.eq_ignore_ascii_case("true")
        || value.eq_ignore_ascii_case("yes")
        || value.eq_ignore_ascii_case("on")
        || value == "1"
    {
        true
    } else if value.eq_ignore_ascii_case("false")
        || value.eq_ignore_ascii_case("no")
        || value.eq_ignore_ascii_case("off")
        || value == "0"
    {
        false
    } else {
        default
    }
}

/// Normalise an INI token like `NormalizeIniToken` in `HackMenuText.cpp`:
/// trim leading/trailing `' '`, `'\t'`, `'\r'`, `'\n'`, then strip one pair of
/// surrounding double quotes if the (trimmed) token starts and ends with `"`.
///
/// Notes:
/// * Only those four ASCII whitespace characters are trimmed (not `\x0b`,
///   `\x0c` or Unicode whitespace) - identical to the C++.
/// * `"` alone (length 1) is returned unchanged; `""` becomes the empty string.
/// * Unbalanced quotes are kept as-is; no escapes are interpreted; inner
///   quotes and whitespace inside the quotes are preserved.
pub fn normalize_ini_token(input: &str) -> String {
    let trimmed = input.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

/// Parse a menu colour the way `ParseHexColor` does.
///
/// The C++ is:
/// ```cpp
/// if (!str || !str[0]) return defaultVal;
/// unsigned long val = strtoul(str, nullptr, 16);
/// if (strlen(str) <= 6) val |= 0xFF000000;  // no alpha = fully opaque
/// return static_cast<DWORD>(val);
/// ```
///
/// Consequences that are replicated here on purpose:
/// * `None`, `Some("")` -> `default`.
/// * Input is **not** trimmed or quote-stripped by this function.
/// * `strtoul(str, nullptr, 16)` ignores trailing junk, accepts leading C
///   whitespace, an optional sign, an optional `0x`/`0X` prefix, and saturates
///   to `0xFFFF_FFFF` on 32-bit overflow (Windows `unsigned long` is 32 bits).
/// * The alpha byte is OR-ed in only when the **whole input is at most 6
///   bytes** long - not when the parsed number has at most 6 digits.  Hence
///   `"0x123456"` (8 bytes) has alpha 0, `"1234567"` has alpha 0, while
///   `"FF323232zzz"` keeps its explicit alpha.
/// * Invalid input does **not** fall back to `default`: `"GGGGGG"` (6 bytes)
///   becomes opaque black `0xFF000000`, `"notacolor"` (9 bytes) becomes
///   fully transparent black `0x00000000`.  This is the original behaviour; the
///   README therefore recommends the documented AARRGGBB/RRGGBB forms.
pub fn parse_hex_color(input: Option<&str>, default: u32) -> u32 {
    let s = match input {
        Some(s) if !s.is_empty() => s,
        _ => return default,
    };
    let mut value = strtoul_hex_u32(s.as_bytes());
    if s.len() <= 6 {
        value |= 0xFF00_0000;
    }
    value
}

// ---------------------------------------------------------------------------
// Minimal SimpleIni-compatible parser (only what the plugin needs)
// ---------------------------------------------------------------------------

/// Parsed INI entries: ASCII-lowercased section -> ASCII-lowercased key ->
/// value, with SimpleIni's default last-value-wins semantics.
#[derive(Debug, Default)]
struct Ini {
    sections: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
}

impl Ini {
    fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections
            .get(&ascii_lowercase(section))
            .and_then(|entries| entries.get(&ascii_lowercase(key)))
            .map(String::as_str)
    }

    /// `GetLongValue(section, key, default)`.
    fn get_long(&self, section: &str, key: &str, default: i32) -> i32 {
        match self.get(section, key) {
            Some(raw) => get_long_value(raw, default),
            None => default,
        }
    }

    /// Port of `CSimpleIniTempl::FindEntry` / `LoadData` for the default
    /// options (`bAllowMultiKey = false`, `bAllowMultiLine = false`,
    /// `bStoreIsUtf8 = true`).  Works on bytes: every delimiter SimpleIni
    /// looks for is ASCII, and UTF-8 continuation bytes never collide with
    /// ASCII delimiters, so slicing by byte offsets cannot split a character.
    fn parse(text: &str) -> Ini {
        let bytes = text.as_bytes();
        let len = bytes.len();
        let mut ini = Ini::default();
        // `None` means "no queryable section": either no `[section]` header has
        // been seen yet, or the last `[...` line was malformed.  SimpleIni
        // leaves `a_pSection` pointing into a malformed header line in that
        // case, so following entries end up in a garbage section name (the
        // previous valid section is NOT restored).  Such entries can never be
        // looked up, so they are parsed (to advance) and dropped here.
        let mut section: Option<String> = None;
        let mut i = 0usize;

        while i < len {
            // Skip spaces, tabs and empty lines (`IsSpace`).
            while i < len && is_ini_space(bytes[i]) {
                i += 1;
            }
            if i >= len {
                break;
            }

            let first = bytes[i];

            // Comment lines: `;` or `#` as the first non-whitespace character.
            // `LoadMultiLineText` keeps consuming only directly adjacent
            // comment lines; every other line starting (after optional blanks)
            // with a comment character is skipped by the next iteration, so
            // skipping to end-of-line here is equivalent for entry extraction.
            if first == b';' || first == b'#' {
                while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
                continue;
            }

            // Section header: `[` + optional blanks + name up to `]`.
            if first == b'[' {
                i += 1;
                while i < len && is_ini_space(bytes[i]) {
                    i += 1;
                }
                let start = i;
                while i < len && bytes[i] != b']' && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
                if i >= len || bytes[i] != b']' {
                    // Invalid line (no closing bracket): SimpleIni sets
                    // `a_pSection` to the text after `[` in this line and
                    // `continue`s, so subsequent keys are attributed to that
                    // garbage name until the next valid header - the previous
                    // section is lost.  Model it as "no active section".
                    // Continue at the current position; the next loop
                    // iteration skips whitespace/newlines (or breaks at EOF).
                    section = None;
                    continue;
                }
                let mut end = i;
                while end > start && is_ini_space(bytes[end - 1]) {
                    end -= 1;
                }
                section = Some(String::from_utf8_lossy(&bytes[start..end]).into_owned());
                // Anything after `]` up to the end of the line is ignored.
                i += 1;
                while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
                continue;
            }

            // Key: everything up to the first `=` on this line.
            let key_start = i;
            while i < len && bytes[i] != b'=' && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += 1;
            }
            if i >= len || bytes[i] != b'=' {
                // No `=` on the line: invalid entry, skipped.
                continue;
            }
            if key_start == i {
                // Empty key (`=value`): skipped.
                while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
                continue;
            }
            let mut key_end = i;
            while key_end > key_start && is_ini_space(bytes[key_end - 1]) {
                key_end -= 1;
            }

            // Value: after `=`, skip leading blanks, read to end of line,
            // strip trailing blanks.  `=` and `;`/`#` are ordinary characters
            // inside a value.  The leading-blank skip must stop at a newline:
            // SimpleIni's condition is `!IsNewLineChar(...) && IsSpace(...)`,
            // so `Key=` followed by another line yields an empty value, not the
            // next line.
            i += 1;
            while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' && is_ini_space(bytes[i]) {
                i += 1;
            }
            let value_start = i;
            while i < len && bytes[i] != b'\n' && bytes[i] != b'\r' {
                i += 1;
            }
            let mut value_end = i;
            while value_end > value_start && is_ini_space(bytes[value_end - 1]) {
                value_end -= 1;
            }

            let key = String::from_utf8_lossy(&bytes[key_start..key_end]).into_owned();
            let value = String::from_utf8_lossy(&bytes[value_start..value_end]).into_owned();
            // Entries before any header, or after a malformed header, live in a
            // section the plugin never queries (see `section` above).
            if let Some(section) = &section {
                // Non-multi-key mode: a later entry for the same
                // (case-insensitive) key overwrites the earlier value
                // (SimpleIni `AddEntry`).
                ini.sections
                    .entry(ascii_lowercase(section))
                    .or_default()
                    .insert(ascii_lowercase(&key), value);
            }
        }

        ini
    }
}

/// SimpleIni's `IsSpace`: only these four characters count as whitespace.
fn is_ini_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}

/// ASCII-only lowercasing, matching `SI_NoCase<char>` in the "C" locale for the
/// ASCII names this plugin looks up.
fn ascii_lowercase(s: &str) -> String {
    s.to_ascii_lowercase()
}

/// C `isspace` for the "C" locale (used by `strtol`/`strtoul`).
fn is_c_whitespace(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

fn hex_digit(b: u8) -> Option<u32> {
    match b {
        b'0'..=b'9' => Some((b - b'0') as u32),
        b'a'..=b'f' => Some((b - b'a' + 10) as u32),
        b'A'..=b'F' => Some((b - b'A' + 10) as u32),
        _ => None,
    }
}

fn digit_value(b: u8, radix: u32) -> Option<u32> {
    let value = match b {
        b'0'..=b'9' => (b - b'0') as u32,
        b'a'..=b'z' => (b - b'a' + 10) as u32,
        b'A'..=b'Z' => (b - b'A' + 10) as u32,
        _ => return None,
    };
    if value < radix {
        Some(value)
    } else {
        None
    }
}

/// `strtoul(s, nullptr, 16)` as implemented by the 32-bit MSVC CRT:
/// optional leading C whitespace, optional sign, optional `0x` prefix, hex
/// digits, saturation to `ULONG_MAX` on overflow, negation modulo 2^32 for a
/// leading `-`, and 0 when no digits are present.  Trailing characters are
/// ignored (the C++ passes `nullptr` as `endptr`).
fn strtoul_hex_u32(bytes: &[u8]) -> u32 {
    let mut i = 0usize;
    while i < bytes.len() && is_c_whitespace(bytes[i]) {
        i += 1;
    }
    let mut negative = false;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        negative = bytes[i] == b'-';
        i += 1;
    }
    if i + 1 < bytes.len() && bytes[i] == b'0' && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X') {
        // The prefix is consumed even if no hex digit follows ("0x" -> 0).
        i += 2;
    }
    let mut acc: u64 = 0;
    while i < bytes.len() {
        match hex_digit(bytes[i]) {
            Some(d) => {
                // Saturating arithmetic cannot wrap; the saturation value is
                // far above u32::MAX, which is reported as an overflow.
                acc = acc.saturating_mul(16).saturating_add(d as u64);
                if acc > u32::MAX as u64 {
                    return u32::MAX;
                }
                i += 1;
            }
            None => break,
        }
    }
    let value = acc as u32;
    if negative {
        value.wrapping_neg()
    } else {
        value
    }
}

/// `strtol(s, &end, radix)` followed by the C++ `if (*end) return default`
/// check, for 32-bit `long` (Windows): leading C whitespace, optional sign,
/// optional `0x` prefix for radix 16, optional digits, overflow clamped to
/// `LONG_MAX`/`LONG_MIN`.  Returns `None` when no digits were consumed or when
/// any trailing character remains (which makes `GetLongValue` return the
/// default).
fn strtol_i32(bytes: &[u8], radix: u32) -> Option<i32> {
    let mut i = 0usize;
    while i < bytes.len() && is_c_whitespace(bytes[i]) {
        i += 1;
    }
    let mut negative = false;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        negative = bytes[i] == b'-';
        i += 1;
    }
    if radix == 16
        && i + 1 < bytes.len()
        && bytes[i] == b'0'
        && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X')
    {
        // C only treats "0x" as a prefix when a hex digit follows; otherwise
        // the '0' is the (only) digit and the 'x' is trailing junk.
        if i + 2 < bytes.len() && hex_digit(bytes[i + 2]).is_some() {
            i += 2;
        }
    }
    let digits_start = i;
    let limit: u64 = if negative {
        0x8000_0000
    } else {
        i32::MAX as u64
    };
    let mut acc: u64 = 0;
    let mut overflow = false;
    while i < bytes.len() {
        match digit_value(bytes[i], radix) {
            Some(d) => {
                if !overflow {
                    acc = acc * radix as u64 + d as u64;
                    if acc > limit {
                        overflow = true;
                    }
                }
                i += 1;
            }
            None => break,
        }
    }
    if i == digits_start {
        // No conversion performed: strtol leaves endptr == nptr and the
        // caller sees non-empty trailing input -> default.
        return None;
    }
    if i != bytes.len() {
        // Trailing junk: `*pszSuffix` is non-zero -> default.
        return None;
    }
    if overflow {
        return Some(if negative { i32::MIN } else { i32::MAX });
    }
    Some(if negative {
        -(acc as i64) as i32
    } else {
        acc as i32
    })
}

/// Port of `SimpleIni::GetLongValue` for a raw value string.
///
/// Returns `default` when the value is empty, does not fit the original's
/// 64-byte conversion buffer, or fails the full-consumption `strtol` check.
fn get_long_value(raw: &str, default: i32) -> i32 {
    if raw.is_empty() || raw.len() >= LONG_VALUE_BUFFER_BYTES {
        return default;
    }
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && bytes[0] == b'0' && (bytes[1] == b'x' || bytes[1] == b'X') {
        // `if (!szValue[2]) return a_nDefault;`
        if bytes.len() == 2 {
            return default;
        }
        match strtol_i32(&bytes[2..], 16) {
            Some(value) => value,
            None => default,
        }
    } else {
        match strtol_i32(bytes, 10) {
            Some(value) => value,
            None => default,
        }
    }
}
