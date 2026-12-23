# RBRi18n-rust

**English** | [中文](README_zh.md)

## About the project

RBRi18n-rust is a 32-bit internationalization plugin for **Richard Burns Rally (RBR)**, written in Rust as a reimplementation of the original C++ RBRi18n plugin. It loads translations inside the game process, replaces game menu/text strings, and draws the translated text with its own font renderer supporting Chinese, Japanese, Russian and other characters.

- Plugin: `Plugins\RBRi18n-rust.dll`
- Translation and log directory: `<game root>\RBRi18n-rust\`
- Log: `<game root>\RBRi18n-rust\RBRi18n-rust.log`
- Only 32-bit RBR is supported (`i686-pc-windows-msvc`).
- Runtime identifiers use `RBRi18n-rust`: the INI section is `[RBRi18n-rust]`; the old `[RBRi18n]`, `RBRi18n\` and `RBRi18n.dll` are no longer used.
- Current version: `1.0.0`.

## Original project repository

- Upstream C++ project: [geekerlw/RBRi18n](https://github.com/geekerlw/RBRi18n)
- RBRi18n-rust reimplements the behaviour of the original 1.3.2 release; the upstream repository is kept only as a historical reference and attribution and is no longer used for auto-update. Auto-update fetches translation files from this project's own repositories, as described under "Configuration" below.

## How it works

- The plugin exports `RBR_CreatePlugin(IRBRGame*)`, returning an `IPlugin`. On the first `GetName()` call it reads the configuration, loads translations, creates fonts and installs hooks.
- A pure-Rust inline-hook engine (`detour` + `iced-x86`) hooks `IRBRGame::WriteText`, `SetFont`, `SetMenuColor`, `SetColor`, the menu-text function `sub_4728F0` and `IDirect3DDevice9::EndScene`.
- When `WriteText` finds a translation it suppresses the original game text and queues the translated string. Menu text is wide-character formatted and looked up in the translation table. Before `EndScene`, glyphs are rasterised with GDI into D3D9 textures and drawn; the game's original D3D state is restored afterwards.
- Text coordinates are mapped from the 640×480 design basis, with DPI compensation, widescreen centring and right alignment on the main menu.
- Five seconds after startup, a background thread fetches translation files of the configured language from this project's GitHub repository `XCLHove/RBRi18n-rust` (`RBRi18n-rust/` directory on `main`); if that primary source fails, the whole batch is retried from the Gitee mirror `xclhove/RBRi18n-rust` (same directory and branch). One source attempt downloads and validates all matching files in memory first (16 MiB per response, 64 MiB staged per source), and only after every file succeeds does it write each file to a temp file in the same directory, atomically replace the destination and hot-reload it; a download or validation failure leaves local files untouched. A fully successful GitHub attempt never contacts Gitee. Auto-update can be disabled through a configuration key or an environment variable (see "Configuration" below).
- Translations are loaded from all files matching `*.<Language>.json` under `<game root>\RBRi18n-rust\`, merged in ascending file-name order. Both the categorised object format and the legacy flat format are supported; later files override earlier keys.

## Configuration

Configuration lives in the `[RBRi18n-rust]` section of `RichardBurnsRally.ini` in the game root. Every key is optional; defaults are shown below:

```ini
[RBRi18n-rust]
Language=zh
AutoUpdate=true
FontFamily=SimHei
FontSizeSmall=7
FontSizeBig=8
FontSizeDebug=6
FontSizeHeading=8
FontSizeMenu=8
ColorBackground=FF323232
ColorSelection=FFFF0000
ColorIcon=FFC8C8C8
ColorText=FFFFFFFF
ColorHeading=FFFFFFFF
;DisableCategories=tutorial,dailystages
```

- `Language`: loads translation files whose names end with `.<Language>.json`; default `zh`. With `en` and no matching translation file, the game's original English text is kept.
- `AutoUpdate`: whether to run the background translation update thread after startup; default `true`. Accepted values (ASCII case-insensitive, with surrounding spaces/tabs/newlines and one pair of surrounding double quotes allowed): `true`, `1`, `yes`, `on` enable it; `false`, `0`, `no`, `off` disable it. Empty values, misspellings and other invalid values keep the default `true`; the INI dialect has no inline comments, so `AutoUpdate=false ; comment` is treated as invalid and stays enabled. With `false`, local translations are still read and loaded normally; only the update thread is not started, and no network or mirror is contacted.
- `RBR_I18N_RUST_DISABLE_UPDATE`: environment variable; when its value (after trimming surrounding whitespace) is `1` or ASCII case-insensitive `true`, auto-update is disabled and any `AutoUpdate=true` is overridden. Any other value, or an unset variable, has no effect. If both switches disable updates, the `AutoUpdate` configuration reason is reported. Neither disable path affects local translation loading.
- Auto-update sources: the primary source is the GitHub repository [XCLHove/RBRi18n-rust](https://github.com/XCLHove/RBRi18n-rust), API `https://api.github.com/repos/XCLHove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`; on failure the whole batch falls back to the Gitee mirror [xclhove/RBRi18n-rust](https://gitee.com/xclhove/RBRi18n-rust), API `https://gitee.com/api/v5/repos/xclhove/RBRi18n-rust/contents/RBRi18n-rust?ref=main`. A source attempt fails and falls back on: listing fetch/parse failure, no matching files, any file download failure, an oversized response, JSON validation failure, more than 64 MiB staged in total, or a temp-file write/rename failure during commit (a fully successful GitHub attempt never contacts Gitee). An attempt downloads and validates every matching file in memory before the first destination is replaced; download/validation failures leave local files untouched. If the commit phase fails midway, earlier files already replaced stay in place, the source is marked failed and the next source retries the full batch; the temp file for the failing file is removed and the existing destination is kept.
- Auto-update logs: disabling records `[i18n] Auto-update disabled by configuration` (`AutoUpdate=false`) or `[i18n] Auto-update disabled by RBR_I18N_RUST_DISABLE_UPDATE` (environment variable); a fallback records `[i18n] Update from GitHub failed; trying Gitee mirror`, and after every source fails records `[i18n] Update failed from all sources`. In `[i18n] Remote update: N file(s) refreshed`, `N` is the number of distinct files actually replaced. The summary is written once on success; when every source fails it is written only if at least one source returned a non-empty matching listing (with `0 file(s)` when no file was replaced), otherwise only the per-source diagnostics are kept.
- `FontFamily`: Windows font family name (UTF-8), default `SimHei`.
- `FontSizeSmall` / `FontSizeBig` / `FontSizeDebug` / `FontSizeHeading` / `FontSizeMenu`: five base font sizes (480p basis, scaled by resolution and DPI, minimum 8).
- `ColorBackground` / `ColorSelection` / `ColorIcon` / `ColorText` / `ColorHeading`: menu colours as hexadecimal `AARRGGBB` or `RRGGBB`; do not quote them.
- `DisableCategories`: comma-separated category names, applied to the categorised format only. Available categories: `cars`, `dailystages`, `misc`, `options`, `rally`, `stages`, `tuning`, `tutorial`, `weather`.
- Translation files go in `<game root>\RBRi18n-rust\` and are UTF-8 encoded; the key is the original game string and the value is the translation. Example:

```json
{
  "Options": "选项",
  "Quick Rally": "快速拉力赛"
}
```

- Missing non-empty keys are recorded in a standalone work list, `<game root>\RBRi18n-rust\missing-translation.json`. It is not loaded as a translation file: it is a JSON object written in key order, with `""` for untranslated entries; any non-empty translation already entered in the list is preserved, and legacy `null` values are rewritten to `""` at startup. For example:

```json
{
  "Cancel": "",
  "Some untranslated label": ""
}
```

- To maintain translations, close the game first, replace each `""` with its translation, and **merge** those entries into a `*.<Language>.json` translation file for the active language. Prefer a dedicated custom file, `missing-translation.<Language>.json` (for example `missing-translation.zh.json`), because auto-update overwrites the official `Translation.*.json` files. Note that translation files treat `""` as a provided translation under the existing lookup semantics, so do not load a worklist that still contains untranslated `""` placeholders as a translation file: merge/save only translated non-empty entries, or use the whole list once everything is translated. If the custom file already exists, merge into it instead of overwriting it with a fresh list, or earlier translations will be lost. Keys already present in the active language's translation table are removed from the list at startup and after a translation hot reload (including keys whose value is `""`); untranslated entries persist across runs.

- The list is a single file shared by all `Language` values; process or back it up before switching languages. Fully formatted menu text may include dynamic values such as times or driver names; such one-off entries can be removed as needed, and deleting the whole list resets the pending entries. If the list cannot be read, is not valid JSON, or has an unsupported structure (entry values must be strings, or a category object; legacy `null` is only for migration), it is left untouched for that run and the failure is logged once.

- To disable auto-update, set `AutoUpdate=false` in `[RBRi18n-rust]` or set `RBR_I18N_RUST_DISABLE_UPDATE=1` (or `true`); either switch is sufficient, and the environment variable overrides `AutoUpdate=true`. Local translations are still loaded while updates are disabled.

## Build process

### Prerequisites

- Windows 10/11.
- Rust stable (1.88+) with the `i686-pc-windows-msvc` target.
- MSVC Build Tools (including the x86 linker and the Windows SDK). Build-time only: no VC++ runtime is needed at run time, no DirectX SDK is needed, and there is no C source to compile.

`.cargo/config.toml` selects `i686-pc-windows-msvc` by default and enables the static CRT (`+crt-static`).

The current version is `1.0.0`; the repository does not keep automated tests, and the build and packaging scripts run no test step.

### Build

From the project root:

```powershell
rustup target add i686-pc-windows-msvc
cargo build --release
```

Cargo produces `target\i686-pc-windows-msvc\release\RBRi18n_rust.dll` (the name follows the Cargo lib target).

The recommended build script builds the DLL and stages the distributable artifact:

```powershell
# Release (default)
pwsh -File scripts\build.ps1

# Debug (also staged to Release\RBRi18n-rust.dll)
pwsh -File scripts\build.ps1 -Configuration Debug
```

Output: `Release\RBRi18n-rust.dll` (32-bit PE).

### Packaging

```powershell
pwsh -File scripts\package.ps1 -Version 1.0.0
```

Output: `Release\RBRi18n-rust-v1.0.0.zip`, containing:

```
Plugins\RBRi18n-rust.dll
RBRi18n-rust\Translation.*.json
```

Add `-SkipBuild` if the DLL is already built. Pushing a `v*` tag runs `.github/workflows/build-release.yml`, which builds, packages and creates a GitHub Release.

Commit messages and release notes: write commit content in Chinese and follow the Conventional Commits type keywords in [CONTRIBUTING.md](CONTRIBUTING.md) (the `.gitmessage` template is available); the release workflow runs `scripts\release-notes.ps1` to build Chinese, grouped release notes from the commits since the previous `v*` tag.
