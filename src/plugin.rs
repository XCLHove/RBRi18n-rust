//! The `IPlugin` implementation exposed to Richard Burns Rally and the
//! `RBR_CreatePlugin` factory.
//!
//! MSVC x86 object layout used here:
//! * `Plugin` starts with a pointer to its vtable.
//! * `IPlugin`'s virtual destructor occupies vtable slot 0 (MSVC emits one
//!   scalar-deleting-destructor slot, unlike the Itanium ABI).
//! * slots 1..=8 are GetName, DrawFrontEndPage, DrawResultsUI,
//!   HandleFrontEndEvents, TickFrontEndPage, StageStarted, HandleResults and
//!   CheckPoint, in that order (see `RBR/IPlugin.h`).
//!
//! All methods are `thiscall` on x86; the Rust compiler emits the same
//! this-in-ECX / callee-pops-arguments convention as MSVC.

use std::ffi::{c_char, c_void};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

use crate::config::Settings;
use crate::hooks;
use crate::log;
use crate::rbr;
use crate::state;
use crate::translations;
use crate::updater;
use crate::watcher;

static PLUGIN_NAME: &[u8] = b"RBRi18n-rust\0";

/// Singleton plugin pointer, mirroring `g_pRBRPlugin`.
static INSTANCE: AtomicPtr<Plugin> = AtomicPtr::new(std::ptr::null_mut());

#[repr(C)]
pub struct PluginVtable {
    /// MSVC scalar deleting destructor: `void __thiscall(void* this, unsigned int flags)`.
    /// `flags & 1` means "free the object after destroying it" (the normal
    /// `delete plugin` path).  A plain virtual destructor call passes 0.
    destructor: unsafe extern "thiscall" fn(*mut Plugin, u32),
    get_name: unsafe extern "thiscall" fn(*mut Plugin) -> *const c_char,
    draw_front_end_page: unsafe extern "thiscall" fn(*mut Plugin),
    draw_results_ui: unsafe extern "thiscall" fn(*mut Plugin),
    handle_front_end_events: unsafe extern "thiscall" fn(*mut Plugin, c_char, u8, u8, u8, u8, u8),
    tick_front_end_page: unsafe extern "thiscall" fn(*mut Plugin, f32),
    stage_started: unsafe extern "thiscall" fn(*mut Plugin, i32, *const c_char, u8),
    handle_results: unsafe extern "thiscall" fn(*mut Plugin, f32, f32, f32, *const c_char),
    check_point: unsafe extern "thiscall" fn(*mut Plugin, f32, i32, *const c_char),
}

#[repr(C)]
pub struct Plugin {
    vtable: *const PluginVtable,
    game: *mut c_void,
    initialized: AtomicBool,
}

static VTABLE: PluginVtable = PluginVtable {
    destructor: plugin_destroy,
    get_name: plugin_get_name,
    draw_front_end_page: plugin_draw_front_end_page,
    draw_results_ui: plugin_draw_results_ui,
    handle_front_end_events: plugin_handle_front_end_events,
    tick_front_end_page: plugin_tick_front_end_page,
    stage_started: plugin_stage_started,
    handle_results: plugin_handle_results,
    check_point: plugin_check_point,
};

/// Initialize logging and return the process-wide plugin singleton.
///
/// Mirrors the original `RBR_CreatePlugin`: the first call creates
/// `<game root>/RBRi18n-rust/RBRi18n-rust.log`, the second returns the same object.
pub fn create(game: *mut c_void) -> *mut Plugin {
    let existing = INSTANCE.load(Ordering::Acquire);
    if !existing.is_null() {
        return existing;
    }

    let root = rbr::root_path();
    let plugin_dir = root.join("RBRi18n-rust");
    let _ = std::fs::create_dir_all(&plugin_dir);
    log::init(&plugin_dir.join("RBRi18n-rust.log"));

    let created = Box::into_raw(Box::new(Plugin {
        vtable: &VTABLE,
        game,
        initialized: AtomicBool::new(false),
    }));

    match INSTANCE.compare_exchange(
        std::ptr::null_mut(),
        created,
        Ordering::AcqRel,
        Ordering::Acquire,
    ) {
        Ok(_) => created,
        Err(existing) => {
            // Lost a creation race; drop our unused object and return the
            // existing singleton (same as the C++ null check).
            unsafe {
                drop(Box::from_raw(created));
            }
            existing
        }
    }
}

/// First-call initialization, mirroring the C++ implementation's `GetName`.
fn initialize(game: *mut c_void) {
    rbr::set_game(game);
    rbr::initialize_obj_references();

    let root = rbr::root_path();
    let i18n_dir = root.join("RBRi18n-rust");
    let _ = std::fs::create_dir_all(&i18n_dir);

    // Read [RBRi18n-rust] from <root>/RichardBurnsRally.ini.  Missing/broken config
    // falls back to the same defaults as the C++ code.
    let settings = Settings::load(&root.join("RichardBurnsRally.ini"));
    state::set_settings(settings.clone());

    // Load cached translations synchronously, then refresh from the project's
    // GitHub repository on a background thread (Gitee mirror as fallback,
    // 5 s delay as in the original).  `AutoUpdate=false` in the INI disables
    // only the network refresh; the locally cached translations are still
    // loaded above.
    translations::init(settings.disabled_categories.clone());
    let loaded = translations::load_dir(&i18n_dir, &settings.language);
    // Collect keys that are still missing into a per-language work list
    // (`missing-translation.<Language>.json`).  This runs after the initial
    // load so keys already translated in the active language are never
    // reported (and stale report entries are pruned).  Missing entries are
    // written only to this file, not to the log.
    translations::enable_missing_report(&i18n_dir, &settings.language);
    log::write(format_args!(
        "[i18n] Loaded {loaded} local translation file(s) for language '{}'",
        settings.language
    ));
    updater::spawn_update(
        settings.language.clone(),
        i18n_dir.clone(),
        settings.auto_update,
    );
    // Watch only Translation.<Language>.json and rebuild the translation table
    // from disk whenever it changes.  This is independent of AutoUpdate.
    watcher::spawn(i18n_dir.clone(), settings.language.clone());

    // Create fonts and install all hooks.
    hooks::install();
}

/// `IPlugin::GetName`.  The first call performs the lazy initialization; later
/// calls just return the stable plugin name.
unsafe extern "thiscall" fn plugin_get_name(this: *mut Plugin) -> *const c_char {
    if let Some(plugin) = this.as_ref() {
        if !plugin.initialized.swap(true, Ordering::AcqRel) {
            let result = catch_unwind(AssertUnwindSafe(|| initialize(plugin.game)));
            if result.is_err() {
                log::write(format_args!(
                    "[i18n] Plugin initialization panicked; hooks may be unavailable"
                ));
            }
        }
    }
    PLUGIN_NAME.as_ptr() as *const c_char
}

/// Scalar deleting destructor (vtable slot 0).  Restores hooks and releases
/// D3D resources before freeing the plugin object, mirroring
/// the C++ destructor + the compiler-generated deleting destructor.
///
/// MSVC's scalar deleting destructor takes an explicit `flags` argument:
/// bit 0 set means "call operator delete after destroying"; zero means destroy
/// in place.  RBR's `delete` path passes 1.  We follow both cases so the stack
/// stays balanced and a destructor-only call does not free the object.
unsafe extern "thiscall" fn plugin_destroy(this: *mut Plugin, flags: u32) {
    if this.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        watcher::stop();
        hooks::uninstall();
    }));
    // Clear the singleton before freeing so a later RBR_CreatePlugin does not
    // observe a dangling pointer.
    let _ = INSTANCE.compare_exchange(
        this,
        std::ptr::null_mut(),
        Ordering::AcqRel,
        Ordering::Acquire,
    );
    if flags & 1 != 0 {
        drop(Box::from_raw(this));
    }
}

// --- IPlugin no-op methods -------------------------------------------------

unsafe extern "thiscall" fn plugin_draw_front_end_page(_this: *mut Plugin) {}
unsafe extern "thiscall" fn plugin_draw_results_ui(_this: *mut Plugin) {}
unsafe extern "thiscall" fn plugin_handle_front_end_events(
    _this: *mut Plugin,
    _keyboard: c_char,
    _up: u8,
    _down: u8,
    _left: u8,
    _right: u8,
    _select: u8,
) {
}
unsafe extern "thiscall" fn plugin_tick_front_end_page(_this: *mut Plugin, _time_delta: f32) {}
unsafe extern "thiscall" fn plugin_stage_started(
    _this: *mut Plugin,
    _map: i32,
    _player_name: *const c_char,
    _false_start: u8,
) {
}
unsafe extern "thiscall" fn plugin_handle_results(
    _this: *mut Plugin,
    _checkpoint1: f32,
    _checkpoint2: f32,
    _finish_time: f32,
    _player_name: *const c_char,
) {
}
unsafe extern "thiscall" fn plugin_check_point(
    _this: *mut Plugin,
    _time: f32,
    _checkpoint_id: i32,
    _player_name: *const c_char,
) {
}
