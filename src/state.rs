//! Shared plugin runtime state: current font/color, pending translated text,
//! installed D3D9 fonts, and the EndScene flush routine.
//!
//! The C++ implementation keeps these in file-scope globals.  They are only
//! touched from the game's render thread (hooks and `EndScene`), with the
//! translation store and log being the cross-thread pieces.  We use atomics
//! for the tiny scalar state and mutexes for the queues/font set so setup and
//! teardown can safely inspect them.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::config::{MenuColors, Settings};
use crate::font::Font;
use crate::rbr;

/// One translated `IRBRGame::WriteText` call, deferred until `EndScene` so it
/// can be drawn over the game's UI with our own font.
#[derive(Debug)]
pub struct PendingText {
    pub x: f32,
    pub y: f32,
    pub text: Vec<u16>,
    pub font: usize,
    pub color: u32,
}

/// One substituted `sub_4728F0` menu text call, also drawn at `EndScene`.
#[derive(Debug)]
pub struct PendingMenuText {
    pub x: f32,
    pub y: f32,
    pub text: Vec<u16>,
    pub color: u32,
}

/// The four fonts corresponding to `IRBRGame::EFonts` plus the dedicated menu
/// font used for `sub_4728F0` output.
pub struct FontSet {
    pub fonts: [Option<Font>; FONT_COUNT],
    pub menu_font: Option<Font>,
}

impl FontSet {
    pub fn new(fonts: [Option<Font>; FONT_COUNT], menu_font: Option<Font>) -> Self {
        Self { fonts, menu_font }
    }

    pub fn empty() -> Self {
        Self {
            fonts: [None, None, None, None],
            menu_font: None,
        }
    }
}

// Font objects wrap D3D9 COM resources and are only used from the game render
// thread; the mutex below only serializes setup/teardown with that thread.
unsafe impl Send for FontSet {}

pub const FONT_COUNT: usize = 4;

/// Default white (`D3DCOLOR_ARGB(255,255,255,255)`).
pub const DEFAULT_COLOR: u32 = 0xFFFF_FFFF;

static SETTINGS: OnceLock<Settings> = OnceLock::new();
static CURRENT_FONT: AtomicUsize = AtomicUsize::new(0);
static CURRENT_COLOR: AtomicU32 = AtomicU32::new(DEFAULT_COLOR);
static FONTS: Mutex<Option<FontSet>> = Mutex::new(None);
static PENDING_TEXTS: Mutex<Vec<PendingText>> = Mutex::new(Vec::new());
static PENDING_MENU_TEXTS: Mutex<Vec<PendingMenuText>> = Mutex::new(Vec::new());

/// Publish the parsed INI settings for the lifetime of the process.  Only the
/// first call wins, matching `LoadTranslations` running once in `GetName`.
pub fn set_settings(settings: Settings) {
    let _ = SETTINGS.set(settings);
}

/// Settings snapshot.  Before initialization the built-in defaults are used,
/// which are identical to the C++ defaults.
pub fn settings() -> &'static Settings {
    SETTINGS.get_or_init(Settings::default)
}

// ---------------------------------------------------------------------------
// Color/font tracking
// ---------------------------------------------------------------------------

/// Convert normalized `SetColor(r, g, b, a)` components to `D3DCOLOR_ARGB`.
///
/// The C++ code uses `(int)(component * 255)` (truncation toward zero) and
/// builds `ARGB`.  We clamp to 0..=255 so out-of-range input cannot wrap into
/// unrelated color channels; valid 0..=1 values are bit-for-bit identical.
pub fn rgba_to_argb(r: f32, g: f32, b: f32, a: f32) -> u32 {
    fn channel(value: f32) -> u32 {
        let scaled = value * 255.0;
        let truncated = scaled.trunc().clamp(0.0, 255.0);
        truncated as u32
    }
    (channel(a) << 24) | (channel(r) << 16) | (channel(g) << 8) | channel(b)
}

/// Map an `IRBRGame::EMenuColors` enum value to the configured ARGB color.
/// Unknown values return `None` so the caller leaves the current color alone,
/// exactly like the `default:` branch in `Hook_SetMenuColor`.
pub fn menu_color_for(e_color: i32, colors: &MenuColors) -> Option<u32> {
    match e_color {
        0 => Some(colors.background), // MENU_BKGROUND
        1 => Some(colors.selection),  // MENU_SELECTION
        2 => Some(colors.icon),       // MENU_ICON
        3 => Some(colors.text),       // MENU_TEXT
        4 => Some(colors.heading),    // MENU_HEADING
        _ => None,
    }
}

pub fn current_font() -> usize {
    CURRENT_FONT.load(Ordering::Relaxed)
}

/// Track `SetFont(eFont)`; only FONT_SMALL..=FONT_HEADING are accepted.
pub fn set_current_font(e_font: i32) {
    if (0..FONT_COUNT as i32).contains(&e_font) {
        CURRENT_FONT.store(e_font as usize, Ordering::Relaxed);
    }
}

pub fn current_color() -> u32 {
    CURRENT_COLOR.load(Ordering::Relaxed)
}

pub fn set_current_color(color: u32) {
    CURRENT_COLOR.store(color, Ordering::Relaxed);
}

/// Track `SetColor(r, g, b, a)`.
pub fn set_color_rgba(r: f32, g: f32, b: f32, a: f32) {
    set_current_color(rgba_to_argb(r, g, b, a));
}

/// Track `SetMenuColor(eColor)` using the configured menu palette.
pub fn apply_menu_color(e_color: i32) {
    if let Some(color) = menu_color_for(e_color, &settings().menu_colors) {
        set_current_color(color);
    }
}

// ---------------------------------------------------------------------------
// Font set
// ---------------------------------------------------------------------------

/// Publish the fonts created during hook installation.
pub fn install_fonts(fonts: FontSet) {
    *FONTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(fonts);
}

/// Remove the font set, returning it so the caller can release D3D objects
/// after hooks have been disabled.
pub fn take_fonts() -> Option<FontSet> {
    FONTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take()
}

// ---------------------------------------------------------------------------
// Pending text queues
// ---------------------------------------------------------------------------

pub fn push_pending_text(text: PendingText) {
    PENDING_TEXTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(text);
}

pub fn push_pending_menu_text(text: PendingMenuText) {
    PENDING_MENU_TEXTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(text);
}

/// Drop all queued text without drawing (used when no D3D device exists and
/// during teardown).
pub fn clear_pending() {
    PENDING_TEXTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clear();
    PENDING_MENU_TEXTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clear();
}

// ---------------------------------------------------------------------------
// EndScene flush
// ---------------------------------------------------------------------------

/// Draw and clear all pending translated text.  Called from the `EndScene`
/// hook before forwarding to the original game method.
///
/// This follows `DrawPendingChineseMenuText` in `HackMenuText.cpp`:
/// 1. if no D3D device is available, discard both queues;
/// 2. draw `WriteText` items through the per-EFonts fonts using the RBR
///    coordinate mapping;
/// 3. draw menu items through the dedicated menu font, right-aligning them
///    only while the main menu is active;
/// 4. clear both queues regardless of whether individual draws succeeded.
pub fn draw_pending() {
    let device = rbr::device();
    if device.is_null() {
        clear_pending();
        return;
    }

    // Move the queues out under the locks; hooks may keep appending while we
    // draw and those new items belong to the next frame.
    let pending = {
        let mut queue = PENDING_TEXTS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut *queue)
    };
    let pending_menu = {
        let mut queue = PENDING_MENU_TEXTS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut *queue)
    };

    let mut fonts_guard = FONTS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(font_set) = fonts_guard.as_mut() else {
        // Queues were already emptied above; without fonts there is nothing
        // we can draw.
        return;
    };

    for item in pending {
        if item.font >= FONT_COUNT {
            continue;
        }
        let Some(font) = font_set.fonts[item.font].as_mut() else {
            continue;
        };
        let (draw_x, draw_y) = rbr::map_rbr_point_to_screen(item.x, item.y);
        // A failed glyph / draw is not fatal; keep draining the queue.
        let _ = unsafe { font.draw_text(draw_x, draw_y, item.color, &item.text) };
    }

    if let Some(menu_font) = font_set.menu_font.as_mut() {
        let on_main_menu = rbr::menu_is_main();
        let offset_x = rbr::menu_offset_x();

        for item in pending_menu {
            let mut draw_x = offset_x.wrapping_add(item.x as i32);
            let draw_y = item.y as i32;

            if on_main_menu {
                // sub_4728F0's coordinates are already scaled; only the
                // widescreen offset and right alignment are added here.
                if let Some((extent_cx, _)) = unsafe { menu_font.get_text_extent(&item.text) } {
                    if extent_cx > 0 {
                        draw_x = draw_x.wrapping_sub(extent_cx);
                    }
                }
            }

            let _ = unsafe { menu_font.draw_text(draw_x, draw_y, item.color, &item.text) };
        }
    }
}
