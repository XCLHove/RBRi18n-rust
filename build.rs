//! Build script: enforce the 32-bit target for RBRi18n-rust.
//!
//! Hooking is implemented in pure Rust (`src/inline_hook.rs` on top of the
//! `detour` crate / iced-x86); there is no native third-party code to compile
//! here.  UCRT's wide-printf symbols used by the menu-text shim resolve from
//! the statically linked CRT enabled in `.cargo/config.toml`.

use std::env;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if target_arch != "x86" {
        panic!(
            "RBRi18n-rust targets the 32-bit RBR executable only; build with \
             --target i686-pc-windows-msvc (the repository .cargo/config.toml sets this by default)"
        );
    }
}
