//! Richard Burns Rally (RBR) runtime layout and safe memory access.
//!
//! The original C++ plugin resolves a handful of game globals from hard-coded
//! absolute virtual addresses in the 32-bit RBR executable (image base
//! `0x00400000`).  This module keeps the same layout and offsets, but performs
//! every dereference through `ReadProcessMemory` so that a stale/not-yet-ready
//! pointer or a host without those pages cannot crash the plugin.

use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::sync::Mutex;

use windows::core::Interface;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D9::{IDirect3DDevice9, D3DDEVICE_CREATION_PARAMETERS};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::WindowsAndMessaging::GetClientRect;

/// Default load address of the RBR executable (32-bit, non-ASLR).
const RBR_DEFAULT_IMAGE_BASE: usize = 0x0040_0000;

/// Absolute virtual addresses used by the C++ implementation (RBRAPI.h).
const GAME_CONFIG_VA: usize = 0x007E_AC48;
const MENU_SYSTEM_VA: usize = 0x0165_FA48;
const DEVICE_CHAIN_VA: usize = 0x007E_A990;
const MENU_TEXT_DRAW_VA: usize = 0x0047_28F0;

/// Relative offsets from the RBR main module base.
const GAME_CONFIG_OFFSET: usize = GAME_CONFIG_VA - RBR_DEFAULT_IMAGE_BASE;
const MENU_SYSTEM_OFFSET: usize = MENU_SYSTEM_VA - RBR_DEFAULT_IMAGE_BASE;
const DEVICE_CHAIN_OFFSET: usize = DEVICE_CHAIN_VA - RBR_DEFAULT_IMAGE_BASE;
const MENU_TEXT_DRAW_OFFSET: usize = MENU_TEXT_DRAW_VA - RBR_DEFAULT_IMAGE_BASE;

/// `RBRGameConfig::resolutionX` offset (`RBRAPI.h`).
const GAME_CONFIG_RESOLUTION_X_OFFSET: usize = 0x54;
/// `RBRMenuSystem::currentMenuObj` / `menuObj[RBRMENUIDX_MAIN]` (`RBRAPI.h`).
const MENU_SYSTEM_CURRENT_OFFSET: usize = 0x08;
const MENU_SYSTEM_FIRST_MENU_OFFSET: usize = 0x78;
/// Offsets in the pointer chain leading to the game's `IDirect3DDevice9`.
const DEVICE_CHAIN_OFFSET_A: usize = 0x28;
const DEVICE_CHAIN_OFFSET_B: usize = 0xF4;

/// Native RBR design resolution (the coordinate system used by `WriteText`).
pub const RBR_DESIGN_WIDTH: f32 = 640.0;
pub const RBR_DESIGN_HEIGHT: f32 = 480.0;

/// A copy of Win32's `RECT` so state can be snapshotted without borrowing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClientRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl From<RECT> for ClientRect {
    fn from(rect: RECT) -> Self {
        Self {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        }
    }
}

/// Resolved pointers and window geometry.  Raw pointers are only ever used on
/// the game thread (plugin setup / rendering); the mutex merely lets startup
/// and teardown publish the snapshot safely.
#[derive(Clone, Copy, Debug)]
pub struct RbrState {
    pub base: usize,
    pub game: *mut c_void,
    pub game_config: *mut c_void,
    pub menu_system: *mut c_void,
    pub device: *mut c_void,
    pub client: ClientRect,
}

impl Default for RbrState {
    fn default() -> Self {
        Self {
            base: 0,
            game: std::ptr::null_mut(),
            game_config: std::ptr::null_mut(),
            menu_system: std::ptr::null_mut(),
            device: std::ptr::null_mut(),
            client: ClientRect::default(),
        }
    }
}

// The state is a snapshot of game-owned objects that are only dereferenced on
// the game/render thread.  The mutex provides publication ordering.
unsafe impl Send for RbrState {}

static STATE: Mutex<RbrState> = Mutex::new(RbrState {
    base: 0,
    game: std::ptr::null_mut(),
    game_config: std::ptr::null_mut(),
    menu_system: std::ptr::null_mut(),
    device: std::ptr::null_mut(),
    client: ClientRect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    },
});

fn lock_state() -> std::sync::MutexGuard<'static, RbrState> {
    STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Read `size` bytes from another address in this process.  Returns false for
/// null/unmapped pages, which lets callers degrade gracefully outside RBR.
pub fn read_memory(address: usize, buffer: &mut [u8]) -> bool {
    if address == 0 || buffer.is_empty() {
        return false;
    }
    let mut bytes_read = 0usize;
    unsafe {
        let ok = ReadProcessMemory(
            GetCurrentProcess(),
            address as *const c_void,
            buffer.as_mut_ptr() as *mut c_void,
            buffer.len(),
            Some(&mut bytes_read),
        )
        .is_ok();
        ok && bytes_read == buffer.len()
    }
}

/// Read a 32-bit pointer-sized value from `address`.
pub fn read_ptr(address: usize) -> Option<usize> {
    let mut raw = [0u8; std::mem::size_of::<usize>()];
    if read_memory(address, &mut raw) {
        Some(usize::from_ne_bytes(raw))
    } else {
        None
    }
}

/// Read an `i32` from `address` (only used for `RBRGameConfig::resolutionX`).
pub fn read_i32(address: usize) -> Option<i32> {
    let mut raw = [0u8; 4];
    if read_memory(address, &mut raw) {
        Some(i32::from_ne_bytes(raw))
    } else {
        None
    }
}

/// Read a single byte, used to check that a hook target is mapped.
pub fn read_u8(address: usize) -> Option<u8> {
    let mut raw = [0u8; 1];
    if read_memory(address, &mut raw) {
        Some(raw[0])
    } else {
        None
    }
}

/// The base address of the host executable (RBR's main module).
pub fn module_base() -> usize {
    unsafe {
        GetModuleHandleW(None)
            .map(|module| module.0 as usize)
            .unwrap_or(0)
    }
}

/// The RBR game root directory: the directory containing the host executable.
///
/// The C++ code calls `GetModuleFileNameA(NULL)` and takes the parent path; the
/// Rust std implementation of `current_exe` uses the equivalent wide API.
pub fn root_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Store the `IRBRGame*` supplied by `RBR_CreatePlugin`.
pub fn set_game(game: *mut c_void) {
    lock_state().game = game;
}

pub fn game() -> *mut c_void {
    lock_state().game
}

/// Resolve the game object references, mirroring `RBRAPI_InitializeObjReferences`.
///
/// The C++ implementation assumes all addresses are readable and dereferences
/// them unconditionally.  We probe each pointer safely and leave missing
/// references null; the plugin then skips the dependent hooks instead of
/// crashing.  Returns `false` only when the host module base cannot be found.
pub fn initialize_obj_references() -> bool {
    let base = module_base();
    if base == 0 {
        return false;
    }

    // RBRGameConfig* at 0x007EAC48.  The original also assigns the same
    // pointer to g_pRBRGameMode (which is only used by the legacy
    // DrawTextProgress helper, not by the i18n plugin), so no separate
    // game-mode pointer is resolved here.
    let game_config = read_ptr(base + GAME_CONFIG_OFFSET).unwrap_or(0) as *mut c_void;

    // RBRMenuSystem* at 0x0165FA48.
    let menu_system = read_ptr(base + MENU_SYSTEM_OFFSET).unwrap_or(0) as *mut c_void;

    // IDirect3DDevice9*: *(*(*(base + 0x3EA990) + 0x28) + 0xF4).
    let device = read_ptr(base + DEVICE_CHAIN_OFFSET)
        .and_then(|p| {
            if p == 0 {
                None
            } else {
                read_ptr(p + DEVICE_CHAIN_OFFSET_A)
            }
        })
        .and_then(|q| {
            if q == 0 {
                None
            } else {
                read_ptr(q + DEVICE_CHAIN_OFFSET_B)
            }
        })
        .unwrap_or(0) as *mut c_void;

    let mut client = ClientRect::default();
    if !device.is_null() {
        unsafe {
            // Borrowed device: from_raw does not AddRef, so make sure the
            // temporary interface never runs Release on a pointer we do not own.
            let d3d = ManuallyDrop::new(IDirect3DDevice9::from_raw(device));
            let mut params = D3DDEVICE_CREATION_PARAMETERS::default();
            if d3d.GetCreationParameters(&mut params).is_ok() {
                let mut rect = RECT::default();
                if GetClientRect(params.hFocusWindow, &mut rect).is_ok() {
                    client = ClientRect::from(rect);
                }
            }
        }
    }

    let mut state = lock_state();
    state.base = base;
    state.game_config = game_config;
    state.menu_system = menu_system;
    state.device = device;
    state.client = client;
    true
}

pub fn client_rect() -> ClientRect {
    lock_state().client
}

pub fn device() -> *mut c_void {
    lock_state().device
}

/// The `sub_4728F0` menu text draw target address, or `None` when the host
/// does not map RBR's image at the expected layout.
pub fn menu_text_draw_target() -> Option<*mut c_void> {
    let base = lock_state().base;
    if base == 0 {
        return None;
    }
    let address = base + MENU_TEXT_DRAW_OFFSET;
    // Probe the first byte so MinHook is not asked to patch unmapped memory.
    read_u8(address)?;
    Some(address as *mut c_void)
}

/// Mirror `RBRAPI_MapRBRPointToScreenPoint`, returning truncated integer
/// screen coordinates as consumed by the font drawing code.
///
/// The source computes the offset in `f32` after integer subtraction:
/// `offsetX = (client.right - resolutionX) / 2.0f`,
/// `cx = offsetX + x * (resolutionX / 640.0f)`,
/// `cy = y * (client.bottom / 480.0f)`.
pub fn map_rbr_point_to_screen(x: f32, y: f32) -> (i32, i32) {
    let state = *lock_state();
    let res_x = if state.game_config.is_null() {
        RBR_DESIGN_WIDTH as i32
    } else {
        read_i32(state.game_config as usize + GAME_CONFIG_RESOLUTION_X_OFFSET)
            .unwrap_or(RBR_DESIGN_WIDTH as i32)
    };
    let (cx, cy) = map_point_pure(x, y, res_x, state.client);
    (cx as i32, cy as i32)
}

/// Pure coordinate mapping used by `map_rbr_point_to_screen`.
pub fn map_point_pure(x: f32, y: f32, resolution_x: i32, client: ClientRect) -> (f32, f32) {
    let offset_x = (client.right - resolution_x) as f32 / 2.0f32;
    let cx = offset_x + x * (resolution_x as f32 / RBR_DESIGN_WIDTH);
    let cy = y * (client.bottom as f32 / RBR_DESIGN_HEIGHT);
    (cx, cy)
}

/// Integer widescreen centering offset used by the menu text overlay:
/// `(g_rectRBRWndClient.right - g_pRBRGameConfig->resolutionX) / 2`.
pub fn menu_offset_x() -> i32 {
    let state = *lock_state();
    if state.game_config.is_null() {
        return 0;
    }
    let res_x = read_i32(state.game_config as usize + GAME_CONFIG_RESOLUTION_X_OFFSET)
        .unwrap_or(RBR_DESIGN_WIDTH as i32);
    (state.client.right - res_x) / 2
}

/// True when the current menu is RBR's main menu (`currentMenuObj ==
/// menuObj[RBRMENUIDX_MAIN]` and both are non-null).  Used to right-align menu
/// text on the main menu.
pub fn menu_is_main() -> bool {
    let state = *lock_state();
    let menu_system = state.menu_system as usize;
    if menu_system == 0 {
        return false;
    }
    let current = read_ptr(menu_system + MENU_SYSTEM_CURRENT_OFFSET).unwrap_or(0);
    let main = read_ptr(menu_system + MENU_SYSTEM_FIRST_MENU_OFFSET).unwrap_or(0);
    current != 0 && current == main
}
