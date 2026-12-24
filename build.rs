//! Build script: enforce the 32-bit Windows target and embed the PE version
//! resource for RBRi18n-rust.
//!
//! The RBR launcher shows a plugin's file/product version next to its name.
//! `rustc` does not put Cargo's package version into a Windows PE resource on
//! its own, so this script compiles a `VERSIONINFO` resource through
//! `winresource` (MSVC `rc.exe`) and lets Cargo link it into the DLL.  The
//! version is derived from Cargo's package version to keep one source of truth.
//!
//! Hooking is implemented in pure Rust (`src/inline_hook.rs` on top of the
//! `detour` crate / iced-x86); there is no native third-party code to compile
//! here.  UCRT's wide-printf symbols used by the menu-text shim resolve from
//! the statically linked CRT enabled in `.cargo/config.toml`.

use std::env;

const PLUGIN_NAME: &str = "RBRi18n-rust";

/// Return the package version as the four numeric components required by
/// `FILEVERSION` / `PRODUCTVERSION`, e.g. `1.2.0` -> `1.2.0.0`.
///
/// Release versions are plain `MAJOR.MINOR.PATCH`; rejecting other forms here
/// avoids silently embedding a zeroed or mismatched version resource.
fn four_part_version(package_version: &str) -> Result<String, String> {
    let parts: Vec<&str> = package_version.split('.').collect();
    if parts.len() != 3 {
        return Err(format!(
            "package version '{package_version}' is not MAJOR.MINOR.PATCH"
        ));
    }

    let mut numbers = [0u16; 3];
    for (slot, part) in numbers.iter_mut().zip(parts) {
        *slot = part
            .parse::<u16>()
            .map_err(|_| format!("package version '{package_version}' is not numeric"))?;
    }
    if numbers[0] == 0 {
        return Err(format!(
            "package version '{package_version}' has a zero major component"
        ));
    }

    Ok(format!("{}.{}.{}.0", numbers[0], numbers[1], numbers[2]))
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-env-changed=CARGO_PKG_VERSION");

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_arch != "x86" || target_os != "windows" || target_env != "msvc" {
        panic!(
            "RBRi18n-rust targets the 32-bit Windows RBR executable only; build with \
             --target i686-pc-windows-msvc (the repository .cargo/config.toml sets this by default)"
        );
    }

    let package_version =
        env::var("CARGO_PKG_VERSION").expect("Cargo must set CARGO_PKG_VERSION for build.rs");
    let file_version = match four_part_version(&package_version) {
        Ok(version) => version,
        Err(message) => panic!("invalid RBRi18n-rust package version: {message}"),
    };

    let mut resource = winresource::WindowsResource::new();
    resource
        .set_language(0x0409) // en-US, matching the original C++ RBRi18n.rc
        .set_version_info(winresource::VersionInfo::FILETYPE, 0x2) // VFT_DLL
        .set("FileVersion", &file_version)
        .set("ProductVersion", &file_version)
        .set("ProductName", PLUGIN_NAME)
        .set(
            "FileDescription",
            "RBRi18n-rust - Internationalization plugin for Richard Burns Rally",
        )
        .set("OriginalFilename", "RBRi18n-rust.dll")
        .set("InternalName", PLUGIN_NAME)
        .set("LegalCopyright", "MIT License");

    if let Err(error) = resource.compile() {
        panic!(
            "failed to compile the PE VERSIONINFO resource for {PLUGIN_NAME}: {error}. \
             The MSVC build needs rc.exe from the Windows SDK."
        );
    }
}
