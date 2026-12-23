//! Pure-Rust inline hook integration and all game hooks.
//!
//! Hooked functions:
//! * `IRBRGame::WriteText`  (vtable slot 2)  - replace translatable strings with deferred drawing
//! * `IRBRGame::SetFont`    (vtable slot 10) - track current EFonts value
//! * `IRBRGame::SetMenuColor` (vtable slot 11) - track configured menu color
//! * `IRBRGame::SetColor`   (vtable slot 12) - track arbitrary ARGB color
//! * `sub_4728F0` (`base+0x728F0`, cdecl variadic) - format, translate and defer menu text
//! * `IDirect3DDevice9::EndScene` (vtable slot 42) - flush deferred text before presenting
//!
//! The original plugin used the C library MinHook.  RBRi18n-rust uses the
//! pure-Rust `detour` crate via [`crate::inline_hook`] instead; this module
//! keeps the same lifecycle but records every installed detour so failures and
//! plugin teardown can roll back cleanly.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use windows::Win32::Graphics::Gdi::{GetDC, GetDeviceCaps, ReleaseDC, LOGPIXELSY};

use crate::config::Settings;
use crate::font::Font;
use crate::inline_hook::{self, InlineHook};
use crate::log;
use crate::rbr;
use crate::state::{self, FontSet, PendingMenuText, PendingText};
use crate::translations::{self, TextSource};

// UCRT's implementation of `_vsnwprintf_s`; the original C++ hook calls the
// inline wrapper around this function.  `msvcrt` is linked by rustc by
// default on the MSVC target, so no explicit link attribute is required.
extern "C" {
    fn __local_stdio_printf_options() -> *const u64;
    fn __stdio_common_vsnwprintf_s(
        options: u64,
        buffer: *mut u16,
        buffer_count: usize,
        max_count: usize,
        format: *const u16,
        locale: *mut c_void,
        arglist: *mut u8,
    ) -> c_int;
}

static INSTALLED: AtomicBool = AtomicBool::new(false);

// Original trampolines returned by the detour engine.  They are written before
// the hooks are enabled and read by the detours with Acquire ordering.
static ORIG_WRITE_TEXT: AtomicUsize = AtomicUsize::new(0);
static ORIG_SET_FONT: AtomicUsize = AtomicUsize::new(0);
static ORIG_SET_MENU_COLOR: AtomicUsize = AtomicUsize::new(0);
static ORIG_SET_COLOR: AtomicUsize = AtomicUsize::new(0);
static ORIG_END_SCENE: AtomicUsize = AtomicUsize::new(0);

/// Owned pure-Rust detours, created disabled and enabled/disabled as one
/// transaction.  Kept until after `disable_all` has restored the target code.
static DETOURS: Mutex<Vec<InlineHook>> = Mutex::new(Vec::new());

fn function_pointer<T>(address: usize) -> Option<T>
where
    T: Copy,
{
    if address == 0 {
        return None;
    }
    // All targets are 32-bit function pointers on this target; usize and a
    // function pointer have the same size.
    assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<usize>());
    Some(unsafe { std::mem::transmute_copy::<usize, T>(&address) })
}

fn detour_address(detour: *const ()) -> *mut c_void {
    detour as *mut c_void
}

// ---------------------------------------------------------------------------
// Call-original helpers (thiscall on x86)
// ---------------------------------------------------------------------------

type WriteTextFn = unsafe extern "thiscall" fn(*mut c_void, f32, f32, *const c_char);
type SetFontFn = unsafe extern "thiscall" fn(*mut c_void, i32);
type SetMenuColorFn = unsafe extern "thiscall" fn(*mut c_void, i32);
type SetColorFn = unsafe extern "thiscall" fn(*mut c_void, f32, f32, f32, f32);
type EndSceneFn = unsafe extern "system" fn(*mut c_void) -> i32;

unsafe fn call_original_write_text(this: *mut c_void, x: f32, y: f32, text: *const c_char) {
    if let Some(func) = function_pointer::<WriteTextFn>(ORIG_WRITE_TEXT.load(Ordering::Acquire)) {
        func(this, x, y, text);
    }
}

unsafe fn call_original_set_font(this: *mut c_void, e_font: i32) {
    if let Some(func) = function_pointer::<SetFontFn>(ORIG_SET_FONT.load(Ordering::Acquire)) {
        func(this, e_font);
    }
}

unsafe fn call_original_set_menu_color(this: *mut c_void, e_color: i32) {
    if let Some(func) =
        function_pointer::<SetMenuColorFn>(ORIG_SET_MENU_COLOR.load(Ordering::Acquire))
    {
        func(this, e_color);
    }
}

unsafe fn call_original_set_color(this: *mut c_void, r: f32, g: f32, b: f32, a: f32) {
    if let Some(func) = function_pointer::<SetColorFn>(ORIG_SET_COLOR.load(Ordering::Acquire)) {
        func(this, r, g, b, a);
    }
}

// ---------------------------------------------------------------------------
// IRBRGame vtable hooks
// ---------------------------------------------------------------------------

/// `IRBRGame::WriteText` detour.
///
/// If the exact UTF-8 key has a non-empty translation, the original draw call
/// is suppressed and a deferred `PendingText` is queued for `EndScene`; the
/// translation is rendered later with our CJK-capable D3D9 font.  Otherwise
/// the original game function is called unchanged.
unsafe extern "thiscall" fn hook_write_text(
    this: *mut c_void,
    x: f32,
    y: f32,
    text: *const c_char,
) {
    let handled = catch_unwind(AssertUnwindSafe(|| -> bool {
        if text.is_null() || ORIG_WRITE_TEXT.load(Ordering::Acquire) == 0 {
            return false;
        }
        let bytes = CStr::from_ptr(text).to_bytes();
        // Translation keys come from UTF-8 JSON.  Invalid game bytes cannot
        // match a key; fall through to the original renderer unchanged.
        let Ok(key) = std::str::from_utf8(bytes) else {
            return false;
        };

        if let Some(translated) = translations::translate_for(TextSource::WriteText, key) {
            // An existing key with an empty value is not a missing
            // translation: the C++ code's `if (!translated.empty())` is false
            // and it falls through to the original renderer.  Do not log a
            // miss here (translate_for already handled the missing case).
            if translated.is_empty() {
                return false;
            }
            // MultiByteToWideChar(CP_UTF8, ..., -1, ...) stops at an embedded
            // NUL; the C++ wstring effectively draws up to the first NUL.
            let wide: Vec<u16> = translated
                .encode_utf16()
                .take_while(|&unit| unit != 0)
                .collect();
            state::push_pending_text(PendingText {
                x,
                y,
                text: wide,
                font: state::current_font(),
                color: state::current_color(),
            });
            // Suppress the original English draw even if the translation is
            // effectively empty, matching `if (!translated.empty()) return;`.
            return true;
        }
        false
    }));

    let handled = match handled {
        Ok(value) => value,
        Err(_) => {
            log::write(format_args!(
                "[i18n] WriteText hook panicked; forwarding to original"
            ));
            false
        }
    };

    if !handled {
        call_original_write_text(this, x, y, text);
    }
}

/// `IRBRGame::SetColor` detour: remember the color conversion for our font and
/// forward the call so the game keeps its own state in sync.
unsafe extern "thiscall" fn hook_set_color(this: *mut c_void, r: f32, g: f32, b: f32, a: f32) {
    let _ = catch_unwind(AssertUnwindSafe(|| state::set_color_rgba(r, g, b, a)));
    call_original_set_color(this, r, g, b, a);
}

/// `IRBRGame::SetMenuColor` detour: forward first, then map the menu color enum
/// to the configured ARGB palette for our own font.
unsafe extern "thiscall" fn hook_set_menu_color(this: *mut c_void, e_color: i32) {
    call_original_set_menu_color(this, e_color);
    let _ = catch_unwind(AssertUnwindSafe(|| state::apply_menu_color(e_color)));
}

/// `IRBRGame::SetFont` detour: track the current font for deferred text, then
/// forward to the game.
unsafe extern "thiscall" fn hook_set_font(this: *mut c_void, e_font: i32) {
    let _ = catch_unwind(AssertUnwindSafe(|| state::set_current_font(e_font)));
    call_original_set_font(this, e_font);
}

// ---------------------------------------------------------------------------
// sub_4728F0 menu text hook (cdecl variadic)
// ---------------------------------------------------------------------------

/// Format limit copied from the C++ hook: `wchar_t wbuf[512]`.
const MENU_FORMAT_BUFFER: usize = 512;
/// UTF-8 key limit copied from the C++ hook: `char utf8buf[1024]` including NUL.
const MENU_KEY_BUFFER: usize = 1024;

/// Convert a wide string to UTF-8 using the same replacement semantics as
/// `WideCharToMultiByte(CP_UTF8, 0, ...)` (unpaired surrogates become U+FFFD).
fn wide_to_utf8(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// Core of the `sub_4728F0` replacement, separated from the assembly shim.
/// `va_list` is a raw pointer to the first variadic stack argument on x86 MSVC.
unsafe fn menu_text_core(_a1: *mut c_int, a2: i32, a3: i32, format: *const u16, arglist: *mut u8) {
    if format.is_null() || *format == 0 || arglist.is_null() {
        return;
    }

    let mut wide_buffer = [0u16; MENU_FORMAT_BUFFER];
    let options = *__local_stdio_printf_options();
    let written = __stdio_common_vsnwprintf_s(
        options,
        wide_buffer.as_mut_ptr(),
        MENU_FORMAT_BUFFER,
        usize::MAX, // _TRUNCATE
        format,
        std::ptr::null_mut(),
        arglist,
    );
    // The C++ code rejects truncation (`n < 0`) and anything not fitting in
    // 512 wchar_t units; nothing is drawn in those cases.
    if written < 0 || written as usize >= MENU_FORMAT_BUFFER {
        return;
    }
    let formatted_len = written as usize;
    // Effectively rendered formatted text: C APIs stop at the first NUL.
    let formatted_all = &wide_buffer[..formatted_len];
    let formatted = match formatted_all.iter().position(|&unit| unit == 0) {
        Some(nul) => &formatted_all[..nul],
        None => formatted_all,
    };

    // Convert the formatted key to UTF-8.  The C++ hook uses a 1024-byte
    // buffer including the NUL terminator and draws nothing if conversion
    // would not fit.
    let key = wide_to_utf8(formatted);
    let key_bytes = key.len() + 1;
    if key_bytes > MENU_KEY_BUFFER {
        return;
    }

    let translated = translations::translate_for(TextSource::MenuText, &key);
    let text_to_draw: Vec<u16> = match translated {
        Some(value) => value.encode_utf16().take_while(|&unit| unit != 0).collect(),
        None => formatted.to_vec(),
    };

    if !text_to_draw.is_empty() {
        state::push_pending_menu_text(PendingMenuText {
            x: a2 as f32,
            y: a3 as f32,
            text: text_to_draw,
            color: state::current_color(),
        });
    }
}

/// The C ABI entry point the detour engine jumps to for `sub_4728F0`.
///
/// The original function is a variadic `__cdecl` function.  Stable Rust cannot
/// declare a C-variadic function, so this naked shim captures the `va_list`
/// (the address of the first stack argument) and calls a normal Rust helper
/// with all five fixed arguments.  It never calls the original function: the
/// game's formatted text is always rendered by our overlay font.
///
/// Stack at entry: `[esp]=return`, `[esp+4]=a1`, `[esp+8]=a2`, `[esp+12]=a3`,
/// `[esp+16]=format`, `[esp+20...]=variadic args`.
#[unsafe(naked)]
unsafe extern "C" fn hook_menu_text_draw() {
    core::arch::naked_asm!(
        // Save the caller's EBX, then remember the stack position in EBX.
        // EBX points at the saved old EBX; the original return address is at
        // [ebx+4] and the fixed arguments start at [ebx+8].  Copy the
        // arguments before touching any of those slots.
        "push ebx",
        "mov ebx, esp",
        // Build a 16-byte aligned call frame below all live arguments.
        "and esp, -16",
        "sub esp, 32",
        "mov eax, [ebx + 8]",
        "mov [esp], eax",
        "mov eax, [ebx + 12]",
        "mov [esp + 4], eax",
        "mov eax, [ebx + 16]",
        "mov [esp + 8], eax",
        "mov eax, [ebx + 20]",
        "mov [esp + 12], eax",
        "lea eax, [ebx + 24]",
        "mov [esp + 16], eax",
        "call {helper}",
        "mov esp, ebx",
        "pop ebx",
        // The original always returns 0 from the hook.
        "xor eax, eax",
        "ret",
        helper = sym menu_text_hook_entry,
    );
}

/// Non-variadic Rust entry called by the naked shim.  It catches panics so a
/// bug in translation/formatting cannot unwind into the game's x86 stack.
extern "C" fn menu_text_hook_entry(
    a1: *mut c_int,
    a2: i32,
    a3: i32,
    format: *const u16,
    arglist: *mut u8,
) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| unsafe {
        menu_text_core(a1, a2, a3, format, arglist);
    }));
    if result.is_err() {
        log::write(format_args!(
            "[i18n] MenuText hook panicked; skipping this draw"
        ));
    }
    0
}

// ---------------------------------------------------------------------------
// EndScene hook
// ---------------------------------------------------------------------------

/// `IDirect3DDevice9::EndScene` detour (stdcall / WINAPI).
///
/// Flush all deferred text before the game presents the frame, then forward
/// to the original EndScene.  The original result is returned unchanged.
unsafe extern "system" fn hook_end_scene(device: *mut c_void) -> i32 {
    let draw = catch_unwind(AssertUnwindSafe(|| state::draw_pending()));
    if draw.is_err() {
        log::write(format_args!(
            "[i18n] EndScene flush panicked; clearing pending text"
        ));
        state::clear_pending();
    }

    if let Some(func) = function_pointer::<EndSceneFn>(ORIG_END_SCENE.load(Ordering::Acquire)) {
        func(device)
    } else {
        0
    }
}

// ---------------------------------------------------------------------------
// Font creation
// ---------------------------------------------------------------------------

/// Truncate an `f32` scalar to `i32` before converting to a font height, then
/// apply the same minimum as the C++ code (`max(8, ...)`).
pub fn scaled_font_height(base_size: i32, scale: f32) -> u32 {
    let scaled = (base_size as f32 * scale + 0.5f32) as i32;
    scaled.max(8) as u32
}

/// Compute the C++ `GetFontScale` value: client height relative to 480,
/// compensated for Windows DPI scaling.  A failed `GetDC` skips the DPI
/// compensation (equivalent to 96 DPI).
pub fn compute_font_scale() -> f32 {
    let client = rbr::client_rect();
    let mut scale = client.bottom as f32 / 480.0f32;
    unsafe {
        let hdc = GetDC(None);
        if !hdc.is_invalid() {
            let dpi = GetDeviceCaps(Some(hdc), LOGPIXELSY);
            ReleaseDC(None, hdc);
            if dpi > 0 {
                scale /= dpi as f32 / 96.0f32;
            }
        }
    }
    scale
}

/// Create the four per-EFonts fonts and the dedicated menu font, exactly like
/// the C++ `HookIRBRGameWriteText` font block.  Init/restore failures are
/// logged but do not panic; the hook installation still proceeds.
unsafe fn create_fonts(device: *mut c_void, settings: &Settings) -> FontSet {
    let scale = compute_font_scale();
    let sizes = [
        settings.font_sizes.small,
        settings.font_sizes.big,
        settings.font_sizes.debug,
        settings.font_sizes.heading,
    ];

    let mut fonts: [Option<Font>; state::FONT_COUNT] = [None, None, None, None];
    for (index, base_size) in sizes.iter().enumerate() {
        let height = scaled_font_height(*base_size, scale);
        let mut font = Font::new(&settings.font_family, height, 0);
        let initialized = font.init_device_objects(device);
        let restored = font.restore_device_objects();
        if !initialized || !restored {
            log::write(format_args!(
                "[i18n] Font {} init status: init={}, restore={} (height={})",
                index, initialized, restored, height
            ));
        }
        fonts[index] = Some(font);
    }

    let menu_height = scaled_font_height(settings.font_sizes.menu, scale);
    let mut menu_font = Font::new(&settings.font_family, menu_height, 0);
    let initialized = menu_font.init_device_objects(device);
    let restored = menu_font.restore_device_objects();
    if !initialized || !restored {
        log::write(format_args!(
            "[i18n] Menu font init status: init={}, restore={} (height={})",
            initialized, restored, menu_height
        ));
    }

    FontSet::new(fonts, Some(menu_font))
}

/// Explicitly release a font set in the same order as the C++ `Unhook` path:
/// invalidate device objects, delete device objects, then drop the wrapper.
fn release_fonts(mut fonts: FontSet) {
    for font in fonts.fonts.iter_mut().flatten() {
        unsafe {
            let _ = font.invalidate_device_objects();
            font.delete_device_objects();
        }
    }
    if let Some(menu_font) = fonts.menu_font.as_mut() {
        unsafe {
            let _ = menu_font.invalidate_device_objects();
            menu_font.delete_device_objects();
        }
    }
    // Drop now releases the shared-font references and any last COM objects.
    drop(fonts);
}

// ---------------------------------------------------------------------------
// Hook installation / removal
// ---------------------------------------------------------------------------

fn lock_detours() -> std::sync::MutexGuard<'static, Vec<InlineHook>> {
    DETOURS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Forget every cached trampoline address.  Done before installation and
/// after disabling so a stale callback can never call a freed trampoline.
fn reset_original_slots() {
    ORIG_WRITE_TEXT.store(0, Ordering::Release);
    ORIG_SET_FONT.store(0, Ordering::Release);
    ORIG_SET_MENU_COLOR.store(0, Ordering::Release);
    ORIG_SET_COLOR.store(0, Ordering::Release);
    ORIG_END_SCENE.store(0, Ordering::Release);
}

/// Prepare one disabled detour and publish its trampoline (when the hook is
/// allowed to call the original function).
fn add_detour(
    hooks: &mut Vec<InlineHook>,
    name: &'static str,
    target: *mut c_void,
    detour: *mut c_void,
    original_slot: Option<&AtomicUsize>,
) -> Result<(), String> {
    let hook = unsafe { InlineHook::new(name, target, detour) }?;
    if let Some(slot) = original_slot {
        let trampoline = hook.trampoline();
        if trampoline == 0 {
            return Err(format!("hook '{name}' produced a null trampoline"));
        }
        // Publish before the transaction enables this detour: a callback may
        // read the slot immediately after the patch becomes visible.
        slot.store(trampoline, Ordering::Release);
    }
    hooks.push(hook);
    Ok(())
}

/// Disable/remove all detours and release fonts/queues.  Idempotent; also used
/// as the rollback path when installation fails partway through.
fn teardown_installed() {
    // 1. Restore the original code first, suspending other threads and
    //    relocating their program counters when possible.
    let hooks = {
        let mut guard = lock_detours();
        std::mem::take(&mut *guard)
    };
    if !hooks.is_empty() {
        if let Err(error) = inline_hook::disable_all(&hooks) {
            log::write(format_args!(
                "[i18n] Failed to restore hooks cleanly: {error}"
            ));
        }
    }
    reset_original_slots();
    // Dropping the detours releases their trampolines/patch metadata.  The
    // targets are back to their original bytes at this point.
    drop(hooks);

    // 2. Release D3D fonts/state blocks/vertex buffers.
    if let Some(fonts) = state::take_fonts() {
        release_fonts(fonts);
    }

    // 3. Drop any text queued but not yet flushed.
    state::clear_pending();
}

/// Install all game hooks and create the D3D9 fonts.  Called once from
/// `GetName`.  On any failure all hooks and fonts installed so far are rolled
/// back and the error is logged; the plugin still acts as a pass-through.
pub fn install() {
    if INSTALLED.swap(true, Ordering::AcqRel) {
        return;
    }

    let result = catch_unwind(AssertUnwindSafe(install_inner));
    match result {
        Ok(Ok(())) => {
            log::write(format_args!("[i18n] Hooks installed"));
        }
        Ok(Err(error)) => {
            log::write(format_args!("[i18n] Hook installation failed: {error}"));
            teardown_installed();
            INSTALLED.store(false, Ordering::Release);
        }
        Err(_) => {
            log::write(format_args!(
                "[i18n] Hook installation panicked; rolling back"
            ));
            teardown_installed();
            INSTALLED.store(false, Ordering::Release);
        }
    }
}

fn install_inner() -> Result<(), String> {
    reset_original_slots();

    let game = rbr::game();
    if game.is_null() {
        return Err("IRBRGame instance is null".to_string());
    }
    let vtable = rbr::read_ptr(game as usize)
        .filter(|&ptr| ptr != 0)
        .ok_or_else(|| "IRBRGame vtable pointer is unreadable".to_string())?;

    let slot = |index: usize| -> Result<*mut c_void, String> {
        let address = vtable
            .checked_add(index * std::mem::size_of::<usize>())
            .and_then(rbr::read_ptr)
            .filter(|&ptr| ptr != 0)
            .ok_or_else(|| format!("IRBRGame vtable slot {index} is unreadable"))?;
        Ok(address as *mut c_void)
    };

    let target_write_text = slot(2)?;
    let target_set_font = slot(10)?;
    let target_set_menu_color = slot(11)?;
    let target_set_color = slot(12)?;

    let device = rbr::device();
    let settings = state::settings();

    // Fonts are created before the hooks, as in the C++ implementation.  With
    // no D3D device there is nothing to render and no EndScene to hook; the
    // text tracking hooks still operate so a later device-less run behaves
    // like the original (queued text is discarded at teardown).
    if !device.is_null() {
        let fonts = unsafe { create_fonts(device, settings) };
        state::install_fonts(fonts);
    } else {
        state::install_fonts(FontSet::empty());
    }

    // Prepare every detour while disabled.  Any error drops the local hooks
    // (still disabled) without ever modifying target code.
    let mut hooks: Vec<InlineHook> = Vec::new();

    // --- IRBRGame vtable hooks -------------------------------------------
    add_detour(
        &mut hooks,
        "WriteText",
        target_write_text,
        detour_address(hook_write_text as *const ()),
        Some(&ORIG_WRITE_TEXT),
    )?;
    add_detour(
        &mut hooks,
        "SetFont",
        target_set_font,
        detour_address(hook_set_font as *const ()),
        Some(&ORIG_SET_FONT),
    )?;
    add_detour(
        &mut hooks,
        "SetMenuColor",
        target_set_menu_color,
        detour_address(hook_set_menu_color as *const ()),
        Some(&ORIG_SET_MENU_COLOR),
    )?;
    add_detour(
        &mut hooks,
        "SetColor",
        target_set_color,
        detour_address(hook_set_color as *const ()),
        Some(&ORIG_SET_COLOR),
    )?;

    // --- sub_4728F0 menu text hook ---------------------------------------
    // The target is an absolute address inside RBR's image.  If the host does
    // not map RBR at the expected layout (e.g. a non-RBR host process), skip
    // this hook; in a real game it is always available.  The original is never
    // called (it is variadic and we always draw the text ourselves), so no
    // trampoline slot is published for this hook.
    match rbr::menu_text_draw_target() {
        Some(target) => {
            add_detour(
                &mut hooks,
                "MenuTextDraw",
                target,
                detour_address(hook_menu_text_draw as *const ()),
                None,
            )?;
        }
        None => {
            log::write(format_args!(
                "[i18n] sub_4728F0 target is unavailable; menu text hook skipped"
            ));
        }
    }

    // --- IDirect3DDevice9::EndScene hook (vtable slot 42) -----------------
    if !device.is_null() {
        let device_vtable = rbr::read_ptr(device as usize)
            .filter(|&ptr| ptr != 0)
            .ok_or_else(|| "IDirect3DDevice9 vtable pointer is unreadable".to_string())?;
        let end_scene = rbr::read_ptr(device_vtable + 42 * std::mem::size_of::<usize>())
            .filter(|&ptr| ptr != 0)
            .ok_or_else(|| "IDirect3DDevice9::EndScene address is unreadable".to_string())?;
        add_detour(
            &mut hooks,
            "EndScene",
            end_scene as *mut c_void,
            detour_address(hook_end_scene as *const ()),
            Some(&ORIG_END_SCENE),
        )?;
    }

    // Publish the hooks, then enable them as one all-or-nothing transaction
    // (suspending other threads and relocating their program counters on the
    // normal path).  If enabling fails the transaction has been reverted; drop
    // the disabled hooks and report the error for the caller's rollback.
    {
        let mut guard = lock_detours();
        *guard = hooks;
        if let Err(error) = inline_hook::enable_all(&guard) {
            guard.clear();
            return Err(error);
        }
    }

    Ok(())
}

/// Remove all hooks and release fonts/queues.  Called from the plugin
/// destructor and from `DllMain(DLL_PROCESS_DETACH)` as a safety net.
pub fn uninstall() {
    INSTALLED.store(false, Ordering::Release);
    teardown_installed();
}

/// DllMain process-detach safety net: restore hooks and release resources
/// before the DLL unloads.  The pure-Rust detour engine has no global
/// initialization to tear down.  Wrapped so a teardown panic cannot escape
/// through the loader.
pub fn on_process_detach() {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        uninstall();
    }));
}
