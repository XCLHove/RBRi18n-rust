//! Pure-Rust inline hook engine.
//!
//! The original C++ plugin used the C library MinHook, vendored under
//! `third_party/minhook`.  RBRi18n-rust replaces it with the pure-Rust
//! [`detour`] crate (which uses the pure-Rust iced-x86 decoder/encoder) so that
//! the whole plugin, including its hooking machinery, is Rust.
//!
//! `detour` provides:
//! * x86 instruction decoding and relocation into a trampoline (calls/jumps
//!   that leave the copied prologue are rewritten consistently);
//! * a 5-byte `jmp rel32` patch at the target (plus a short-jump relay when the
//!   target is very close to the detour);
//! * atomic multi-hook enable/disable [`Transaction`]s which suspend the other
//!   process threads and relocate suspended program counters out of the patched
//!   bytes before writing them.
//!
//! This module wraps the small subset we need and adds a best-effort fallback:
//! if suspending threads fails (for example due to an unusual protected thread
//! in the game process), the transaction is retried without suspending.  The
//! plugin installs hooks from `GetName` on the game's main thread and the
//! targets are UI functions, so that fallback is expected to be safe in
//! practice; the normal path still uses thread suspension.

use std::ffi::c_void;

use detour::{RawDetour, Threads, Transaction};

/// One disabled-or-enabled inline detour of a target function.
///
/// Owning this value keeps the generated trampoline and linked patch state
/// alive.  Dropping it disables the detour; [`disable_all`] should be used
/// first when other threads may be executing the target, so that disabling is
/// done with thread suspension and program-counter relocation.
pub struct InlineHook {
    raw: RawDetour,
}

impl InlineHook {
    /// Prepare a detour from `target` to `detour`.  The hook is created
    /// **disabled**; call [`enable_all`] to install the patches.
    ///
    /// # Safety
    ///
    /// `target` and `detour` must point to executable code with compatible
    /// calling conventions/signatures, and the target's prologue must be
    /// relocatable by the x86 decoder (normal MSVC/C/Rust function prologues
    /// are).
    pub unsafe fn new(
        name: &str,
        target: *mut c_void,
        detour: *mut c_void,
    ) -> Result<Self, String> {
        if target.is_null() {
            return Err(format!("hook '{name}' target address is null"));
        }
        if detour.is_null() {
            return Err(format!("hook '{name}' detour address is null"));
        }
        let raw = RawDetour::new(target as *const (), detour as *const ())
            .map_err(|err| format!("hook '{name}' could not be prepared: {err}"))?;
        Ok(Self { raw })
    }

    /// Address of the trampoline that executes the original prologue and then
    /// jumps back into the target.  Call it through a function pointer with
    /// the target's signature.
    pub fn trampoline(&self) -> usize {
        self.raw.trampoline() as usize
    }
}

/// Enable all hooks as one transaction.  Normally all other threads are
/// suspended during the patch; if suspension fails the transaction is retried
/// without suspension and a diagnostic line is logged.
pub fn enable_all(hooks: &[InlineHook]) -> Result<(), String> {
    if hooks.is_empty() {
        return Ok(());
    }

    let mut transaction = Transaction::new();
    for hook in hooks {
        transaction.enable(&hook.raw);
    }
    match unsafe { transaction.commit(Threads::All) } {
        Ok(()) => Ok(()),
        Err(first_error) => {
            crate::log::write(format_args!(
                "[i18n] Enabling hooks with thread suspension failed ({first_error}); retrying without suspension"
            ));
            let mut transaction = Transaction::new();
            for hook in hooks {
                transaction.enable(&hook.raw);
            }
            unsafe { transaction.commit(Threads::None) }
                .map_err(|err| format!("enabling hooks failed: {err}"))
        }
    }
}

/// Disable all hooks as one transaction, restoring the original target code.
/// Uses thread suspension and program-counter relocation when available.
pub fn disable_all(hooks: &[InlineHook]) -> Result<(), String> {
    if hooks.is_empty() {
        return Ok(());
    }

    let mut transaction = Transaction::new();
    for hook in hooks {
        transaction.disable(&hook.raw);
    }
    match unsafe { transaction.commit(Threads::All) } {
        Ok(()) => Ok(()),
        Err(first_error) => {
            crate::log::write(format_args!(
                "[i18n] Disabling hooks with thread suspension failed ({first_error}); retrying without suspension"
            ));
            let mut transaction = Transaction::new();
            for hook in hooks {
                transaction.disable(&hook.raw);
            }
            unsafe { transaction.commit(Threads::None) }
                .map_err(|err| format!("disabling hooks failed: {err}"))
        }
    }
}
