//! # RBRi18n-rust
//!
//! A 32-bit Windows DLL plugin for **Richard Burns Rally** that hooks the
//! game's text rendering, loads per-language translation JSON files and draws
//! translated strings (including CJK glyphs) with a D3D9 texture font.
//!
//! The C++ original lives next to this project in `../RBRi18n`; see
//! `docs/ANALYSIS.md` and `docs/PARITY.md` for the full behaviour mapping and
//! the intentional differences.
//!
//! Entry points:
//! * [`DllMain`] performs best-effort hook/resource cleanup with the DLL
//!   lifetime.  Hooking is pure Rust (`detour`/iced-x86), so no native hook
//!   library needs initialization.
//! * [`RBR_CreatePlugin`] is the plugin factory looked up by RBR's plugin
//!   loader; it returns the singleton `IPlugin` object.

#![cfg(windows)]
#![allow(non_snake_case, non_camel_case_types, clippy::all)]

mod config;
mod font;
mod hooks;
mod inline_hook;
mod log;
mod plugin;
mod rbr;
mod state;
mod translations;
mod updater;

use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};

const DLL_PROCESS_DETACH: u32 = 0;

/// DLL lifecycle hook, matching `dllmain.cpp`.
///
/// * `DLL_PROCESS_ATTACH`: nothing to do; the pure-Rust hook engine needs no
///   global initialization.  Real initialization is deferred to `GetName`.
/// * `DLL_PROCESS_DETACH`: restore hooks/release fonts if the host did not
///   already destroy the plugin.  After the normal plugin destructor this is
///   a cheap no-op.
///
/// The Rust standard library links its own DLL entry thunk which calls this
/// `DllMain` symbol on the MSVC target; the function is `extern "system"`
/// (stdcall on x86) as required by Windows.
#[no_mangle]
pub extern "system" fn DllMain(_hmodule: *mut c_void, reason: u32, _reserved: *mut c_void) -> i32 {
    match reason {
        DLL_PROCESS_DETACH => hooks::on_process_detach(),
        _ => {}
    }
    1 // TRUE
}

/// Plugin factory exported to Richard Burns Rally.
///
/// The game looks up `RBR_CreatePlugin(IRBRGame*)` and calls `GetName` on the
/// returned `IPlugin*`; the first `GetName` performs all lazy initialization.
/// Panics are caught at this FFI boundary and reported as a null factory
/// result rather than unwinding into the game.
#[no_mangle]
pub extern "C" fn RBR_CreatePlugin(game: *mut c_void) -> *mut c_void {
    match catch_unwind(AssertUnwindSafe(|| plugin::create(game))) {
        Ok(plugin) => plugin as *mut c_void,
        Err(_) => {
            log::write(format_args!(
                "[i18n] RBR_CreatePlugin panicked; returning null plugin"
            ));
            std::ptr::null_mut()
        }
    }
}
