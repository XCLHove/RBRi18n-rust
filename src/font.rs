//! Shared D3D9 glyph cache and 2D text renderer.
//!
//! Rust port of `RBRi18n/DirectX/D3D9Font/SharedFont.{h,cpp}` and the 2D-only
//! subset of `D3DFont.{h,cpp}`. Each font is rasterised glyph-by-glyph with GDI
//! into a 256x256 top-down 32bpp DIB, converted to the low nibble of the blue
//! channel and uploaded into a `D3DFMT_A4R4G4B4` texture (`((alpha << 12) |
//! 0x0fff)` for set pixels, `0` otherwise). Text is drawn as one quad per
//! non-space glyph with `D3DPT_TRIANGLEFAN`; the glyph texture is bound per
//! quad, exactly like the original code so that output matches pixel-for-pixel.
//!
//! Behavioural fixes over the C++ implementation (all documented at the
//! relevant items below):
//!
//! * `SharedFont` releases its `HFONT` when dropped (the original condition was
//!   inverted and the font leaked), restores the previous font/bitmap before
//!   deleting GDI objects, and releases every COM reference it owns.
//! * Glyphs whose measured size is zero (or negative) are cached as empty glyphs
//!   instead of failing `CreateTexture(0, 0)`; they advance the pen by `cx` but
//!   emit no quad and never fail a draw.
//! * The vertex batching no longer overruns the 300-vertex buffer. The original
//!   flushed when the *triangle* counter reached `300 - 6` (147 glyphs = 588
//!   vertices), whereas the buffer only holds 75 glyphs. We flush whenever the
//!   next quad would not fit; visual output is unchanged.
//! * Error paths unlock the vertex buffer and restore the saved state block
//!   before returning `false` (the original returned mid-loop with the buffer
//!   locked and the text render states still applied).
//! * Text colour tags are parsed before any device access and handled by pure
//!   helpers.
//!
//! Threading: the D3D9 device and all cached textures are owned by the game's
//! render thread. This module only holds raw device pointers as borrows and
//! never calls `Release` on the device; `Font` is `Send` so it can live in a
//! `static Mutex`, but it must only be used from the thread that owns the
//! device.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{size_of, ManuallyDrop};
use std::ptr;
use std::sync::{Arc, Mutex, OnceLock, Weak};

use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::{COLORREF, SIZE};
use windows::Win32::Graphics::Direct3D9::{
    IDirect3DBaseTexture9, IDirect3DDevice9, IDirect3DPixelShader9, IDirect3DStateBlock9,
    IDirect3DTexture9, IDirect3DVertexBuffer9, D3DBLEND_INVSRCALPHA, D3DBLEND_SRCALPHA,
    D3DCLEAR_TARGET, D3DCMP_GREATEREQUAL, D3DCULL_CCW, D3DFILL_SOLID, D3DFMT_A4R4G4B4,
    D3DFVF_DIFFUSE, D3DFVF_TEX1, D3DFVF_XYZRHW, D3DLOCKED_RECT, D3DLOCK_DISCARD, D3DPOOL_DEFAULT,
    D3DPOOL_MANAGED, D3DPT_TRIANGLEFAN, D3DRECT, D3DRS_ALPHABLENDENABLE, D3DRS_ALPHAFUNC,
    D3DRS_ALPHAREF, D3DRS_ALPHATESTENABLE, D3DRS_CLIPPING, D3DRS_CLIPPLANEENABLE,
    D3DRS_COLORWRITEENABLE, D3DRS_CULLMODE, D3DRS_DESTBLEND, D3DRS_FILLMODE, D3DRS_FOGENABLE,
    D3DRS_INDEXEDVERTEXBLENDENABLE, D3DRS_SRCBLEND, D3DRS_STENCILENABLE, D3DRS_VERTEXBLEND,
    D3DRS_ZENABLE, D3DSAMP_MAGFILTER, D3DSAMP_MINFILTER, D3DSAMP_MIPFILTER, D3DTA_DIFFUSE,
    D3DTA_TEXTURE, D3DTEXF_LINEAR, D3DTEXF_NONE, D3DTEXF_POINT, D3DTOP_DISABLE, D3DTOP_MODULATE,
    D3DTSS_ALPHAARG1, D3DTSS_ALPHAARG2, D3DTSS_ALPHAOP, D3DTSS_COLORARG1, D3DTSS_COLORARG2,
    D3DTSS_COLOROP, D3DTSS_TEXCOORDINDEX, D3DTSS_TEXTURETRANSFORMFLAGS, D3DTTFF_DISABLE,
    D3DUSAGE_DYNAMIC, D3DUSAGE_WRITEONLY, D3DVBF_DISABLE,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, ExtTextOutW,
    GetDeviceCaps, GetTextExtentPoint32W, SelectObject, SetBkColor, SetMapMode, SetTextAlign,
    SetTextColor, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DIB_RGB_COLORS, ETO_OPAQUE, FW_BOLD, FW_NORMAL, HBITMAP, HDC, HFONT, HGDIOBJ,
    LOGPIXELSY, MM_TEXT, OUT_DEFAULT_PRECIS, TA_TOP, VARIABLE_PITCH,
};

// ---------------------------------------------------------------------------
// Public flag constants (from DirectX/d3dx9_compatibility.h)
// ---------------------------------------------------------------------------

/// Font-creation flag: bold face (`FW_BOLD` instead of `FW_NORMAL`).
pub const D3DFONT_BOLD: u32 = 0x0001;
/// Font-creation flag: italic face.
pub const D3DFONT_ITALIC: u32 = 0x0002;
/// Font-creation flag: enable the depth test in the recorded text states.
pub const D3DFONT_ZENABLE: u32 = 0x0004;
/// Render flag: horizontal centring. Not implemented by the original 2D path.
#[allow(dead_code)] // declared for parity with d3dx9_compatibility.h
pub const D3DFONT_CENTERED_X: u32 = 0x0001;
/// Render flag: vertical centring. Not implemented by the original 2D path.
#[allow(dead_code)] // declared for parity with d3dx9_compatibility.h
pub const D3DFONT_CENTERED_Y: u32 = 0x0002;
/// Render flag: two-sided text. Not implemented by the original 2D path.
#[allow(dead_code)] // declared for parity with d3dx9_compatibility.h
pub const D3DFONT_TWOSIDED: u32 = 0x0004;
/// Render flag: linear texture filtering (default is point sampling).
pub const D3DFONT_FILTERED: u32 = 0x0008;
/// Render flag: bordered text. Not implemented by the original 2D path.
#[allow(dead_code)] // declared for parity with d3dx9_compatibility.h
pub const D3DFONT_BORDER: u32 = 0x0010;
/// Render flag: apply colours parsed from `{RRGGBB}` / `{AARRGGBB}` tags.
pub const D3DFONT_COLORTABLE: u32 = 0x0020;
/// Render flag: clear the text rectangle to opaque black before drawing.
pub const D3DFONT_CLEARTARGET: u32 = 0x0080;

/// `IRBRGame::EFonts` ordering from `RBR/IRBRGame.h`; used by the caller to
/// index the per-menu font array. Kept here so both sides agree on the order.
#[allow(dead_code)] // reference copy; state.rs owns the active FONT_* constants
pub const FONT_SMALL: usize = 0;
#[allow(dead_code)]
pub const FONT_BIG: usize = 1;
#[allow(dead_code)]
pub const FONT_DEBUG: usize = 2;
#[allow(dead_code)]
pub const FONT_HEADING: usize = 3;
/// Number of entries in `IRBRGame::EFonts` (`FONT_HEADING + 1`).
#[allow(dead_code)]
pub const FONT_COUNT: usize = 4;

// ---------------------------------------------------------------------------
// Internal constants
// ---------------------------------------------------------------------------

/// Vertex buffer capacity in vertices (original `MAX_NUM_VERTICES = 50 * 6`).
/// One glyph is four vertices, so a batch holds at most 75 quads.
const MAX_NUM_VERTICES: usize = 300;
/// Vertices emitted per non-space glyph (two triangles as a triangle fan).
const VERTICES_PER_GLYPH: usize = 4;

/// `D3DFVF_XYZRHW | D3DFVF_DIFFUSE | D3DFVF_TEX1` == 0x144.
const D3DFVF_FONT2DVERTEX: u32 = D3DFVF_XYZRHW | D3DFVF_DIFFUSE | D3DFVF_TEX1;

// `D3DCOLORWRITEENABLE_*` are plain macros in d3d9types.h and are not exposed
// by the windows crate, so spell them out here.
const D3DCOLORWRITEENABLE_RED: u32 = 0x1;
const D3DCOLORWRITEENABLE_GREEN: u32 = 0x2;
const D3DCOLORWRITEENABLE_BLUE: u32 = 0x4;
const D3DCOLORWRITEENABLE_ALPHA: u32 = 0x8;

// UTF-16 code units with special meaning in the text protocol.
const CHAR_SPACE: u16 = 0x0020;
const CHAR_NEWLINE: u16 = 0x000a;
const CHAR_LBRACE: u16 = 0x007b;
const CHAR_RBRACE: u16 = 0x007d;

/// A 2D text vertex. `#[repr(C)]` layout (28 bytes): position `(x, y, z, rhw)`,
/// diffuse colour, texture coordinates `(u, v)`. Matches `FONT2DVERTEX`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Font2DVertex {
    p: [f32; 4],
    color: u32,
    tu: f32,
    tv: f32,
}

// Compile-time layout checks: the FVF and stream stride must describe this
// exact struct or D3D9 would misread the vertex buffer.
const _: () = assert!(size_of::<Font2DVertex>() == 28);
const _: () = assert!(D3DFVF_FONT2DVERTEX == 0x144);

// ---------------------------------------------------------------------------
// Pure text parsing / layout helpers
// ---------------------------------------------------------------------------

/// One element of the text protocol after colour tags have been recognised.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TextToken {
    /// A literal UTF-16 code unit that is not part of a valid colour tag.
    Glyph(u16),
    /// `\n`: reset the pen to the start of the line and advance one row.
    Newline,
    /// A valid `{...}` colour tag. `Some(value)` carries the parsed hex value
    /// (1..=8 hex digits); `None` is the empty tag `{}` which the original
    /// leaves the custom colour unchanged for.
    ColorTag(Option<u32>),
}

/// Stop at the first NUL, mirroring `lstrlenW` in the C++ code. `text` is a
/// UTF-16 slice that may be longer than the string it contains.
fn truncate_at_nul(text: &[u16]) -> &[u16] {
    match text.iter().position(|&c| c == 0) {
        Some(pos) => &text[..pos],
        None => text,
    }
}

/// Recognise a colour tag starting at `open` (which must be `'{'`).
///
/// Mirrors the original scan exactly:
/// * hex digits are ASCII `0-9`, `a-f` and `A-F` (converted with `towupper`);
/// * a `}` closes the tag, at most 8 hex digits are allowed;
/// * any other character (or a ninth hex digit, or end of text without `}`)
///   makes the tag invalid, in which case `'{'` is drawn as a literal glyph;
/// * `{}` is a *valid* tag with no digits: it is skipped by the renderer but
///   leaves the current custom colour untouched (the original's `swscanf`
///   fails on the empty string and does not write `customColor`).
///
/// Returns `(index_of_closing_brace, parsed_value)`.
fn parse_color_tag(text: &[u16], open: usize) -> Option<(usize, Option<u32>)> {
    if text.get(open) != Some(&CHAR_LBRACE) {
        return None;
    }
    let mut value: u32 = 0;
    let mut digits: usize = 0;
    let mut j = open + 1;
    while j < text.len() {
        let raw = text[j];
        if raw == CHAR_RBRACE {
            let parsed = if digits == 0 { None } else { Some(value) };
            return Some((j, parsed));
        }
        // `towupper` only matters for the ASCII hex letters a-f here; anything
        // outside the ASCII hex range is rejected below, exactly as original.
        let upper = if (0x61..=0x7a).contains(&raw) {
            raw - 0x20
        } else {
            raw
        };
        let nibble: u32 = if (0x30..=0x39).contains(&upper) {
            (upper - 0x30) as u32
        } else if (0x41..=0x46).contains(&upper) {
            (upper - 0x41 + 10) as u32
        } else {
            return None;
        };
        digits += 1;
        if digits > 8 {
            return None;
        }
        value = (value << 4) | nibble;
        j += 1;
    }
    // Ran off the end without a closing brace: not a tag.
    None
}

/// Decode the token starting at `i` and return it with the next index.
fn token_at(text: &[u16], i: usize) -> (TextToken, usize) {
    let c = text[i];
    if c == CHAR_LBRACE {
        if let Some((close, value)) = parse_color_tag(text, i) {
            return (TextToken::ColorTag(value), close + 1);
        }
    }
    if c == CHAR_NEWLINE {
        return (TextToken::Newline, i + 1);
    }
    (TextToken::Glyph(c), i + 1)
}

/// Apply a colour tag to the "custom" colour exactly like the original:
/// the parsed value supplies the RGB bits and the low 24 bits, the high byte
/// is OR-ed with the original `dwColor` alpha. An empty tag leaves the value
/// unchanged. Only used when `D3DFONT_COLORTABLE` is set.
fn resolve_color_tag(current: u32, tag: Option<u32>, base_color: u32) -> u32 {
    match tag {
        Some(value) => value | ((base_color >> 24) << 24),
        None => current,
    }
}

/// Pure layout result shared by `GetTextExtent` and the optional `CLEARTARGET`
/// rectangle calculation.
#[derive(Debug, Clone, Copy, PartialEq)]
struct LayoutMetrics {
    /// Width of the longest row, in pixels (float, exactly as the C++ code
    /// accumulates `rowWidth`).
    width: f32,
    /// `rowHeight * (number_of_newlines + 1)`, in pixels.
    height: f32,
    /// Whether at least one non-space glyph produced a non-empty quad.
    has_quad: bool,
}

/// Pure text layout used by `Font::get_text_extent` and by the `CLEARTARGET`
/// pre-pass. The caller supplies the per-glyph sizes through `glyph_size`, so
/// this function has no device/GDI dependency and can be exercised with a
/// fixed width table.
///
/// Semantics mirror `CD3DFont::GetTextExtent`:
/// * valid colour tags are skipped entirely (no metrics contribution);
/// * `\n` resets the row width and adds one row height;
/// * every other code unit, including spaces, adds its `cx` to the row width;
/// * `width` is the maximum row width, and `height` starts at one row height;
/// * a glyph size lookup failure aborts the whole measurement (`None`).
fn layout_metrics_with<F>(text: &[u16], row_height: f32, mut glyph_size: F) -> Option<LayoutMetrics>
where
    F: FnMut(u16) -> Option<(i32, i32)>,
{
    let mut row_width = 0.0f32;
    let mut width = 0.0f32;
    let mut height = row_height;
    let mut has_quad = false;

    let mut i = 0usize;
    while i < text.len() {
        let (token, next) = token_at(text, i);
        i = next;
        match token {
            TextToken::ColorTag(_) => {}
            TextToken::Newline => {
                row_width = 0.0;
                height += row_height;
            }
            TextToken::Glyph(c) => {
                let (cx, cy) = glyph_size(c)?;
                row_width += cx as f32;
                if row_width > width {
                    width = row_width;
                }
                if c != CHAR_SPACE && cx > 0 && cy > 0 {
                    has_quad = true;
                }
            }
        }
    }

    Some(LayoutMetrics {
        width,
        height,
        has_quad,
    })
}

/// Exact replacement for kernel32!`MulDiv` (which lives behind an unused
/// windows feature): signed 64-bit intermediate, result rounded to nearest with
/// halves rounded away from zero. Returns -1 for a zero denominator, like the
/// Win32 function.
fn mul_div(n_number: i32, n_numerator: i32, n_denominator: i32) -> i32 {
    if n_denominator == 0 {
        return -1;
    }
    let numerator = n_number as i64 * n_numerator as i64;
    let denominator = n_denominator as i64;
    let negative = (numerator < 0) != (denominator < 0);
    let magnitude = (numerator.abs() + denominator.abs() / 2) / denominator.abs();
    let result = if negative { -magnitude } else { magnitude };
    result.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// `nHeight = -MulDiv(height, LOGPIXELSY, 72)` from `SharedFont::Initialize`.
fn scaled_font_height(height: u32, dpi_y: i32) -> i32 {
    -mul_div(height as i32, dpi_y, 72)
}

/// Create the GDI font described by `(font_name, height, flags)`.
///
/// The DC is only used to query `LOGPIXELSY` and is deleted immediately; the
/// returned `HFONT` is owned by the caller (stored in `SharedFont` and deleted
/// on drop). Returns `None` when GDI cannot create the font.
unsafe fn create_gdi_font(font_name: &str, height: u32, flags: u32) -> Option<HFONT> {
    let hdc = CreateCompatibleDC(None);
    let dpi_y = if hdc.0.is_null() {
        96
    } else {
        let value = GetDeviceCaps(Some(hdc), LOGPIXELSY);
        let _ = DeleteDC(hdc);
        if value > 0 {
            value
        } else {
            96
        }
    };

    let n_height = scaled_font_height(height, dpi_y);
    let weight = if flags & D3DFONT_BOLD != 0 {
        FW_BOLD.0 as i32
    } else {
        FW_NORMAL.0 as i32
    };
    let italic: u32 = if flags & D3DFONT_ITALIC != 0 { 1 } else { 0 };

    // NUL-terminated UTF-16 face name. `CreateFontW` copies the string, so the
    // buffer only needs to live for the call.
    let mut wide: Vec<u16> = font_name.encode_utf16().collect();
    wide.push(0);

    let hfont = CreateFontW(
        n_height,
        0,
        0,
        0,
        weight,
        italic,
        0, // bUnderline = FALSE
        0, // bStrikeOut = FALSE
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        ANTIALIASED_QUALITY,
        VARIABLE_PITCH.0 as u32,
        PCWSTR::from_raw(wide.as_ptr()),
    );
    if hfont.0.is_null() {
        None
    } else {
        Some(hfont)
    }
}

// ---------------------------------------------------------------------------
// Shared glyph cache (port of SharedFont)
// ---------------------------------------------------------------------------

/// One rasterised glyph: its measured pixel size and the D3D9 texture holding
/// the 4-bit alpha mask. `texture` is `None` for zero-area glyphs, which are
/// cached as empty metrics instead of failing the whole draw.
struct Glyph {
    size: (i32, i32),
    texture: Option<IDirect3DTexture9>,
}

#[derive(Default)]
struct GlyphCache {
    glyphs: HashMap<u16, Glyph>,
}

/// RAII cleanup for the GDI objects used while rasterising one glyph. Reselects
/// the previous bitmap/font before deleting the owned ones so `DeleteObject`
/// actually succeeds (the original deleted the bitmap while it was still
/// selected into the DC and never deselected its font).
struct GdiSelectionGuard {
    hdc: HDC,
    old_font: Option<HGDIOBJ>,
    old_bitmap: Option<HGDIOBJ>,
    bitmap: Option<HBITMAP>,
}

impl Drop for GdiSelectionGuard {
    fn drop(&mut self) {
        unsafe {
            if let Some(bitmap) = self.bitmap.take() {
                if let Some(old_bitmap) = self.old_bitmap.take() {
                    let _ = SelectObject(self.hdc, old_bitmap);
                }
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
            }
            if let Some(old_font) = self.old_font.take() {
                let _ = SelectObject(self.hdc, old_font);
            }
            let _ = DeleteDC(self.hdc);
        }
    }
}

/// Rasterise one UTF-16 code unit into a fresh `D3DFMT_A4R4G4B4` managed
/// texture. Mirrors `SharedFont::GetCharacterTexture`:
///
/// 1. compatible DC, select the shared `HFONT`, white text on black background;
/// 2. `GetTextExtentPoint32W` for the character cell;
/// 3. top-down 32bpp DIB of exactly `cx x cy`, `ExtTextOutW(ETO_OPAQUE)`;
/// 4. `CreateTexture(cx, cy, 1, 0, A4R4G4B4, MANAGED)`, `LockRect`, convert
///    each pixel's low byte to the 4-bit alpha word, `UnlockRect`.
///
/// Zero-area metrics are returned as an empty `Glyph` (no texture) so callers
/// can keep advancing the pen without treating the glyph as an error. Any real
/// failure cleans up all GDI/COM objects and returns `Err(())`.
unsafe fn create_glyph(device: &IDirect3DDevice9, font: HFONT, ch: u16) -> Result<Glyph, ()> {
    let hdc = CreateCompatibleDC(None);
    if hdc.0.is_null() {
        return Err(());
    }
    // From here on every exit path restores/deletes the GDI objects.
    let mut gdi = GdiSelectionGuard {
        hdc,
        old_font: None,
        old_bitmap: None,
        bitmap: None,
    };

    let _ = SetMapMode(hdc, MM_TEXT);

    let old_font = SelectObject(hdc, HGDIOBJ(font.0));
    if old_font.is_invalid() {
        return Err(());
    }
    gdi.old_font = Some(old_font);

    let _ = SetTextColor(hdc, COLORREF(0x00ff_ffff));
    let _ = SetBkColor(hdc, COLORREF(0x0000_0000));
    let _ = SetTextAlign(hdc, TA_TOP);

    let ch_buf = [ch];
    let mut size = SIZE { cx: 0, cy: 0 };
    if !GetTextExtentPoint32W(hdc, &ch_buf, &mut size).as_bool() {
        return Err(());
    }
    // Graceful handling of zero/negative metrics (e.g. zero-width combining
    // marks or control characters). The original passed them straight to
    // CreateTexture(0, 0), which fails, and then dereferenced the null texture.
    let cx = size.cx.max(0);
    let cy = size.cy.max(0);
    if cx == 0 || cy == 0 {
        return Ok(Glyph {
            size: (cx, cy),
            texture: None,
        });
    }

    // Top-down 32bpp DIB. `biHeight` is negative for a top-down bitmap and the
    // bitmap's rows are contiguous (32bpp rows are inherently 4-byte aligned).
    let mut bmi = BITMAPINFO::default();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = cx;
    bmi.bmiHeader.biHeight = -cy;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB.0;

    let mut bits: *mut c_void = ptr::null_mut();
    let hbm = match CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
        Ok(hbm) if !hbm.0.is_null() && !bits.is_null() => hbm,
        Ok(hbm) => {
            if !hbm.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(hbm.0));
            }
            return Err(());
        }
        Err(_) => return Err(()),
    };

    let old_bitmap = SelectObject(hdc, HGDIOBJ(hbm.0));
    if old_bitmap.is_invalid() {
        let _ = DeleteObject(HGDIOBJ(hbm.0));
        return Err(());
    }
    gdi.old_bitmap = Some(old_bitmap);
    gdi.bitmap = Some(hbm);

    if !ExtTextOutW(
        hdc,
        0,
        0,
        ETO_OPAQUE,
        None,
        PCWSTR::from_raw(ch_buf.as_ptr()),
        1,
        None,
    )
    .as_bool()
    {
        return Err(());
    }

    // Create the D3D texture before releasing the GDI bitmap; the DIB and the
    // texture are both `cx x cy`, and every pixel is converted below.
    let mut texture: Option<IDirect3DTexture9> = None;
    if device
        .CreateTexture(
            cx as u32,
            cy as u32,
            1,
            0,
            D3DFMT_A4R4G4B4,
            D3DPOOL_MANAGED,
            &mut texture,
            ptr::null_mut(),
        )
        .is_err()
    {
        return Err(());
    }
    let Some(texture) = texture else {
        return Err(());
    };

    let mut locked = D3DLOCKED_RECT::default();
    if texture.LockRect(0, &mut locked, ptr::null(), 0).is_err() {
        return Err(());
    }
    if locked.pBits.is_null() {
        let _ = texture.UnlockRect(0);
        return Err(());
    }

    // Source: top-down 32bpp DIB, `cx` pixels per row, low byte = blue channel
    // (the original uses that byte; white-on-black text makes all channels
    // equal). Destination: 16-bit A4R4G4B4, `Pitch` bytes between rows.
    let src = bits as *const u32;
    let dst_base = locked.pBits as *mut u8;
    let pitch = locked.Pitch as isize;
    for y in 0..cy {
        let dst_row = dst_base.offset(y as isize * pitch) as *mut u16;
        for x in 0..cx {
            let pixel = *src.add((y * cx + x) as usize);
            // 4-bit measure of pixel intensity (0..=15).
            let alpha = ((pixel & 0xff) >> 4) as u16;
            let word: u16 = if alpha > 0 {
                (alpha << 12) | 0x0fff
            } else {
                0x0000
            };
            *dst_row.add(x as usize) = word;
        }
    }

    if texture.UnlockRect(0).is_err() {
        return Err(());
    }

    // `gdi` drops here: reselect old bitmap, delete DIB, reselect old font,
    // delete DC. The texture is returned to the cache (owned).
    Ok(Glyph {
        size: (cx, cy),
        texture: Some(texture),
    })
}

/// A shared Windows font plus its per-character texture cache.
///
/// Instances are owned by `Arc` and handed out from the process-wide registry
/// keyed by `(font_name, height, flags)`. The cache is only touched from the
/// game's render thread; see the module docs.
struct SharedFont {
    font_name: String,
    height: u32,
    flags: u32,
    /// Owned GDI font handle; `None` if `CreateFontW` failed.
    font: Option<HFONT>,
    /// Glyph cache behind `RefCell` because `Font` hands out `Arc<SharedFont>`
    /// and `get_text_extent`/`draw_text` share the same cached textures.
    glyphs: RefCell<GlyphCache>,
}

// SAFETY: `SharedFont` is confined to the game render thread by construction.
// The registry only stores `Weak` handles (it never dereferences glyphs from
// another thread), and `Font` is `Send` so it can sit in a `static Mutex`.
// Textures/GDI handles must not be used concurrently from multiple threads.
unsafe impl Send for SharedFont {}
unsafe impl Sync for SharedFont {}

impl SharedFont {
    fn new(font_name: &str, height: u32, flags: u32) -> Self {
        let font = unsafe { create_gdi_font(font_name, height, flags) };
        Self {
            font_name: font_name.to_owned(),
            height,
            flags,
            font,
            glyphs: RefCell::new(GlyphCache::default()),
        }
    }

    fn matches(&self, font_name: &str, height: u32, flags: u32) -> bool {
        self.font_name == font_name && self.height == height && self.flags == flags
    }

    /// Ensure `ch` has a cached glyph and return a reference to it while the
    /// cache borrow is held by the caller.
    fn ensure_glyph<'a>(
        &self,
        cache: &'a mut GlyphCache,
        device: &IDirect3DDevice9,
        ch: u16,
    ) -> Result<&'a Glyph, ()> {
        if !cache.glyphs.contains_key(&ch) {
            let font = self.font.ok_or(())?;
            let glyph = unsafe { create_glyph(device, font, ch) }?;
            cache.glyphs.insert(ch, glyph);
        }
        cache.glyphs.get(&ch).ok_or(())
    }

    /// Create (on demand) and return the metrics of `ch`.
    fn glyph_size(&self, device: &IDirect3DDevice9, ch: u16) -> Result<(i32, i32), ()> {
        let mut cache = self.glyphs.try_borrow_mut().map_err(|_| ())?;
        let glyph = Self::ensure_glyph(self, &mut cache, device, ch)?;
        Ok(glyph.size)
    }

    /// Create (on demand) and return the metrics and an owning clone (AddRef)
    /// of the glyph texture. `None` only for a zero-area glyph.
    fn glyph_and_texture(
        &self,
        device: &IDirect3DDevice9,
        ch: u16,
    ) -> Result<((i32, i32), Option<IDirect3DTexture9>), ()> {
        let mut cache = self.glyphs.try_borrow_mut().map_err(|_| ())?;
        let glyph = Self::ensure_glyph(self, &mut cache, device, ch)?;
        Ok((glyph.size, glyph.texture.clone()))
    }
}

impl Drop for SharedFont {
    fn drop(&mut self) {
        // Release the textures first, then the GDI font. (Fix: the C++ Cleanup
        // checked `if (m_font == NULL) DeleteObject(m_font)` so the HFONT was
        // never deleted.)
        self.glyphs.get_mut().glyphs.clear();
        if let Some(font) = self.font.take() {
            if !font.0.is_null() {
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(font.0));
                }
            }
        }
    }
}

/// Process-wide registry of live shared fonts. Entries are `Weak` so a font is
/// destroyed as soon as the last `Font` referencing it is deleted; dead weak
/// entries are pruned whenever the registry is touched. `(font_name, height,
/// flags)` identifies a font, matching `SharedFont::Compare`.
static SHARED_FONTS: OnceLock<Mutex<Vec<Weak<SharedFont>>>> = OnceLock::new();

fn shared_fonts() -> &'static Mutex<Vec<Weak<SharedFont>>> {
    SHARED_FONTS.get_or_init(|| Mutex::new(Vec::new()))
}

/// Look up or create the shared font for `(font_name, height, flags)`.
fn get_shared_font(font_name: &str, height: u32, flags: u32) -> Arc<SharedFont> {
    let mut registry = match shared_fonts().lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    // Drop weak handles whose font has already been destroyed.
    registry.retain(|weak| weak.strong_count() > 0);
    for weak in registry.iter() {
        if let Some(existing) = weak.upgrade() {
            if existing.matches(font_name, height, flags) {
                return existing;
            }
        }
    }
    let font = Arc::new(SharedFont::new(font_name, height, flags));
    registry.push(Arc::downgrade(&font));
    font
}

// ---------------------------------------------------------------------------
// Device-state helpers
// ---------------------------------------------------------------------------

/// Applies the saved state block when dropped, on every exit path after a
/// successful `Capture`. This replaces the C++ code's bare `Apply()` at the end
/// of `DrawText`, which was skipped when the loop returned `E_FAIL`.
struct SavedStateGuard<'a>(&'a IDirect3DStateBlock9);

impl Drop for SavedStateGuard<'_> {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.Apply();
        }
    }
}

/// Unlocks the vertex buffer when dropped if it is still locked, covering all
/// early error returns between `Lock` and the normal `Unlock`.
struct VbLockGuard<'a> {
    vb: &'a IDirect3DVertexBuffer9,
    locked: bool,
}

impl Drop for VbLockGuard<'_> {
    fn drop(&mut self) {
        if self.locked {
            unsafe {
                let _ = self.vb.Unlock();
            }
            self.locked = false;
        }
    }
}

/// Record the text render states into the state block currently being captured.
/// The order and values follow `CD3DFont::RestoreDeviceObjects` lines 192-237.
/// Individual `Set*` failures are ignored, exactly like the original (the state
/// block is still ended and used); only `BeginStateBlock`/`EndStateBlock`
/// failures are reported by the caller.
unsafe fn record_text_states(device: &IDirect3DDevice9, flags: u32) {
    let _ = device.SetRenderState(
        D3DRS_ZENABLE,
        if flags & D3DFONT_ZENABLE != 0 { 1 } else { 0 },
    );
    let _ = device.SetRenderState(D3DRS_ALPHABLENDENABLE, 1);
    let _ = device.SetRenderState(D3DRS_SRCBLEND, D3DBLEND_SRCALPHA.0 as u32);
    let _ = device.SetRenderState(D3DRS_DESTBLEND, D3DBLEND_INVSRCALPHA.0 as u32);
    let _ = device.SetRenderState(D3DRS_ALPHATESTENABLE, 1);
    let _ = device.SetRenderState(D3DRS_ALPHAREF, 0x08);
    let _ = device.SetRenderState(D3DRS_ALPHAFUNC, D3DCMP_GREATEREQUAL.0 as u32);
    let _ = device.SetRenderState(D3DRS_FILLMODE, D3DFILL_SOLID.0 as u32);
    let _ = device.SetRenderState(D3DRS_CULLMODE, D3DCULL_CCW.0 as u32);
    let _ = device.SetRenderState(D3DRS_STENCILENABLE, 0);
    let _ = device.SetRenderState(D3DRS_CLIPPING, 1);
    let _ = device.SetRenderState(D3DRS_CLIPPLANEENABLE, 0);
    let _ = device.SetRenderState(D3DRS_VERTEXBLEND, D3DVBF_DISABLE.0 as u32);
    let _ = device.SetRenderState(D3DRS_INDEXEDVERTEXBLENDENABLE, 0);
    let _ = device.SetRenderState(D3DRS_FOGENABLE, 0);
    let _ = device.SetRenderState(
        D3DRS_COLORWRITEENABLE,
        D3DCOLORWRITEENABLE_RED
            | D3DCOLORWRITEENABLE_GREEN
            | D3DCOLORWRITEENABLE_BLUE
            | D3DCOLORWRITEENABLE_ALPHA,
    );

    // Stage 0: texture * diffuse, alpha texture * diffuse.
    let _ = device.SetTextureStageState(0, D3DTSS_COLOROP, D3DTOP_MODULATE.0 as u32);
    let _ = device.SetTextureStageState(0, D3DTSS_COLORARG1, D3DTA_TEXTURE);
    let _ = device.SetTextureStageState(0, D3DTSS_COLORARG2, D3DTA_DIFFUSE);
    let _ = device.SetTextureStageState(0, D3DTSS_ALPHAOP, D3DTOP_MODULATE.0 as u32);
    let _ = device.SetTextureStageState(0, D3DTSS_ALPHAARG1, D3DTA_TEXTURE);
    let _ = device.SetTextureStageState(0, D3DTSS_ALPHAARG2, D3DTA_DIFFUSE);
    let _ = device.SetTextureStageState(0, D3DTSS_TEXCOORDINDEX, 0);
    let _ = device.SetTextureStageState(0, D3DTSS_TEXTURETRANSFORMFLAGS, D3DTTFF_DISABLE.0 as u32);
    // Stage 1: disabled.
    let _ = device.SetTextureStageState(1, D3DTSS_COLOROP, D3DTOP_DISABLE.0 as u32);
    let _ = device.SetTextureStageState(1, D3DTSS_ALPHAOP, D3DTOP_DISABLE.0 as u32);

    // Sampler 0: point sampling, no mipmaps.
    let _ = device.SetSamplerState(0, D3DSAMP_MINFILTER, D3DTEXF_POINT.0 as u32);
    let _ = device.SetSamplerState(0, D3DSAMP_MAGFILTER, D3DTEXF_POINT.0 as u32);
    let _ = device.SetSamplerState(0, D3DSAMP_MIPFILTER, D3DTEXF_NONE.0 as u32);
}

/// Lock the vertex buffer for writing and return its vertex pointer. On
/// failure the buffer is left unlocked.
unsafe fn lock_vertex_buffer(
    vb: &IDirect3DVertexBuffer9,
    vertices: &mut *mut Font2DVertex,
) -> Result<(), ()> {
    let mut raw: *mut c_void = ptr::null_mut();
    if vb.Lock(0, 0, &mut raw, D3DLOCK_DISCARD as u32).is_err() {
        return Err(());
    }
    if raw.is_null() {
        // A successful Lock must return a pointer; unlock before giving up.
        let _ = vb.Unlock();
        return Err(());
    }
    *vertices = raw as *mut Font2DVertex;
    Ok(())
}

/// Draw one batch: for every glyph texture, bind it, draw its two-triangle fan
/// at `i * 4`, then unbind. This is the same call sequence as the original
/// per-texture loop (which flushes the vertex buffer part-way through long
/// strings, so the fan's first vertex is indexed by glyph, not by a fixed 0).
///
/// `clear_pending` is the optional `D3DFONT_CLEARTARGET` rectangle. It is
/// consumed before the very first batch is drawn so earlier batches are not
/// erased by a late clear.
///
/// Returns `false` if any device call fails; the caller restores state and
/// returns `false` to its caller.
unsafe fn draw_texture_batch(
    device: &IDirect3DDevice9,
    textures: &[IDirect3DTexture9],
    clear_pending: &mut Option<D3DRECT>,
) -> bool {
    if let Some(rect) = clear_pending.take() {
        // Original: Clear(1, &rec, D3DCLEAR_TARGET, D3DCOLOR_ARGB(255,0,0,0), 0, 0).
        // The result was ignored in the original and is ignored here as well.
        let _ = device.Clear(1, &rect, D3DCLEAR_TARGET as u32, 0xff00_0000, 0.0, 0);
    }

    let mut ok = true;
    for (i, texture) in textures.iter().enumerate() {
        if device.SetTexture(0, texture).is_err() {
            ok = false;
            break;
        }
        if device
            .DrawPrimitive(D3DPT_TRIANGLEFAN, (i * VERTICES_PER_GLYPH) as u32, 2)
            .is_err()
        {
            ok = false;
        }
        if device
            .SetTexture(0, None::<&IDirect3DBaseTexture9>)
            .is_err()
        {
            ok = false;
        }
        if !ok {
            break;
        }
    }
    if !ok {
        // Leave texture stage 0 unbound after an early failure. On success the
        // loop already unbound it after the last quad, exactly like the original.
        let _ = device.SetTexture(0, None::<&IDirect3DBaseTexture9>);
    }
    ok
}

// ---------------------------------------------------------------------------
// Font (port of the 2D part of CD3DFont)
// ---------------------------------------------------------------------------

/// Texture-based 2D text renderer, equivalent to `CD3DFont`.
///
/// The font shares its glyph textures with every other `Font` created with the
/// same `(font_name, height, flags)` through the process-wide cache. `Font`
/// never owns the D3D9 device; the raw device pointer passed to
/// `init_device_objects` is only borrowed for the duration of each call (wrapped
/// in `ManuallyDrop<IDirect3DDevice9>` so no `Release` is ever issued).
pub struct Font {
    /// Borrowed `IDirect3DDevice9*` (never Released by this type).
    device: *mut c_void,
    /// Owned vertex buffer (300 vertices).
    vertex_buffer: Option<IDirect3DVertexBuffer9>,
    /// State block that `draw_text` captures the caller's state into and
    /// re-applies afterwards.
    state_block_saved: Option<IDirect3DStateBlock9>,
    /// State block holding the text render states.
    state_block_draw_text: Option<IDirect3DStateBlock9>,
    /// Shared glyph cache; released by `delete_device_objects`/`Drop`.
    shared_font: Option<Arc<SharedFont>>,
    /// Font creation + render flags (`D3DFONT_*`). The original `DrawText`
    /// default `dwFlags` is 0; this port has no per-call flags argument, so the
    /// render-time flags (`FILTERED`, `COLORTABLE`, `CLEARTARGET`) are read from
    /// the same word passed to `new`. With the project's `flags = 0` they are
    /// all off, matching the C++ call sites.
    flags: u32,
    /// Cached `get_text_height` value, -1 until first computed (original
    /// `m_iTextHeight`).
    #[allow(dead_code)] // read through the parity-only get_text_height API
    text_height: i32,
}

// SAFETY: the raw device pointer and COM objects are only ever used from the
// game's render thread. `Send` lets the caller keep `Font` in a `static Mutex`
// (as the C++ globals were); it must not be used concurrently from two threads.
// The shared glyph cache carries the same render-thread affinity.
unsafe impl Send for Font {}

impl Font {
    /// Create a font with the requested logical height (points at 72 DPI; the
    /// GDI pixel height is `-MulDiv(height, LOGPIXELSY, 72)`) and flags.
    ///
    /// The shared `SharedFont`/`HFONT` is created (or reused) immediately; no
    /// D3D9 device is touched until `init_device_objects`.
    pub fn new(font_name: &str, height: u32, flags: u32) -> Self {
        Self {
            device: ptr::null_mut(),
            vertex_buffer: None,
            state_block_saved: None,
            state_block_draw_text: None,
            shared_font: Some(get_shared_font(font_name, height, flags)),
            flags,
            text_height: -1,
        }
    }

    /// Returns whether the shared cache entry of this font matches
    /// `(font_name, height, flags)` (original `IsFontIdentical`).
    #[allow(dead_code)] // parity API; not needed by the current hooks
    pub fn is_font_identical(&self, font_name: &str, height: u32, flags: u32) -> bool {
        match self.shared_font.as_ref() {
            Some(font) => font.matches(font_name, height, flags),
            None => false,
        }
    }

    /// Borrowed device pointer (original `getDevice`); null before init or after
    /// `delete_device_objects`.
    #[allow(dead_code)] // parity API; not needed by the current hooks
    pub fn device(&self) -> *mut c_void {
        self.device
    }

    /// Port of `CD3DFont::InitDeviceObjects`: remember the borrowed device and
    /// warm up the space glyph. Returns `true` only if the shared font exists and
    /// the space glyph could be created (matching the original's
    /// `GetCharacterTexture(device, L' ') != nullptr` check, with zero-area
    /// glyphs treated as a graceful success).
    pub unsafe fn init_device_objects(&mut self, device: *mut c_void) -> bool {
        self.device = device;
        if device.is_null() {
            return false;
        }
        let Some(font) = self.shared_font.as_ref() else {
            return false;
        };
        let device_ref = ManuallyDrop::new(IDirect3DDevice9::from_raw(device));
        let device_ref: &IDirect3DDevice9 = &device_ref;
        // `glyph_size` creates the glyph on demand. `create_glyph` only reports
        // success for a positive-area glyph when its texture was created too, so
        // `Ok` is equivalent to the original's `GetCharacterTexture(L' ') !=
        // nullptr` check (with zero-area glyphs being the graceful exception).
        font.glyph_size(device_ref, CHAR_SPACE).is_ok()
    }

    /// Port of `CD3DFont::RestoreDeviceObjects`: create the 300-vertex dynamic
    /// vertex buffer and record the two state blocks (first "saved", then
    /// "draw text"; the original records the identical state list into both).
    ///
    /// Calling this again while buffers/blocks exist first releases them
    /// (the original leaked the old objects on a second call). On failure all
    /// partially created objects are released and `false` is returned.
    pub unsafe fn restore_device_objects(&mut self) -> bool {
        if self.device.is_null() {
            return false;
        }
        if self.vertex_buffer.is_some()
            || self.state_block_saved.is_some()
            || self.state_block_draw_text.is_some()
        {
            self.invalidate_device_objects();
        }

        let device_ref = ManuallyDrop::new(IDirect3DDevice9::from_raw(self.device));
        let device: &IDirect3DDevice9 = &device_ref;

        let buffer_bytes = (MAX_NUM_VERTICES * size_of::<Font2DVertex>()) as u32;
        let usage = (D3DUSAGE_WRITEONLY | D3DUSAGE_DYNAMIC) as u32;
        let mut vertex_buffer: Option<IDirect3DVertexBuffer9> = None;
        if device
            .CreateVertexBuffer(
                buffer_bytes,
                usage,
                0,
                D3DPOOL_DEFAULT,
                &mut vertex_buffer,
                ptr::null_mut(),
            )
            .is_err()
        {
            return false;
        }
        let Some(vertex_buffer) = vertex_buffer else {
            return false;
        };

        let mut state_block_saved: Option<IDirect3DStateBlock9> = None;
        let mut state_block_draw_text: Option<IDirect3DStateBlock9> = None;

        // which == 0 records the "saved" block, which == 1 the draw block; both
        // get the same states, exactly as the original loop.
        for which in 0..2usize {
            if device.BeginStateBlock().is_err() {
                // `vertex_buffer` (and any block already created) drops here.
                return false;
            }
            record_text_states(device, self.flags);
            match device.EndStateBlock() {
                Ok(block) => {
                    if which == 0 {
                        state_block_saved = Some(block);
                    } else {
                        state_block_draw_text = Some(block);
                    }
                }
                Err(_) => return false,
            }
        }

        self.vertex_buffer = Some(vertex_buffer);
        self.state_block_saved = state_block_saved;
        self.state_block_draw_text = state_block_draw_text;
        true
    }

    /// Port of `CD3DFont::InvalidateDeviceObjects`: release the vertex buffer
    /// and both state blocks. Idempotent and safe to call at any time (also
    /// with a null device); the shared glyph cache is intentionally kept, as in
    /// the original (managed-pool textures survive a device reset).
    pub unsafe fn invalidate_device_objects(&mut self) {
        self.vertex_buffer = None;
        self.state_block_saved = None;
        self.state_block_draw_text = None;
    }

    /// Port of `CD3DFont::DeleteDeviceObjects`: drop this font's reference to
    /// the shared glyph cache and forget the device. Call `invalidate_device_objects`
    /// first to release device objects; `Drop` always calls both.
    pub unsafe fn delete_device_objects(&mut self) {
        self.shared_font = None;
        self.device = ptr::null_mut();
    }

    /// Port of `CD3DFont::GetTextExtent` (minus the `SIZE*` out-parameter):
    /// returns `(longest_row_width, total_height)` in pixels, or `None` when the
    /// device/font is missing or a glyph cannot be produced (original E_FAIL).
    ///
    /// Colour tags are skipped, `\n` adds a row, and each glyph (including
    /// spaces) contributes its measured `cx`. Heights use the space glyph's
    /// `cy` as row height, exactly like the original.
    pub unsafe fn get_text_extent(&mut self, text: &[u16]) -> Option<(i32, i32)> {
        if self.device.is_null() {
            return None;
        }
        let font = self.shared_font.as_ref()?;
        let device_ref = ManuallyDrop::new(IDirect3DDevice9::from_raw(self.device));
        let device: &IDirect3DDevice9 = &device_ref;

        let text = truncate_at_nul(text);
        // Original fetches the space glyph first; its height is the row height.
        let (_, space_cy) = font.glyph_size(device, CHAR_SPACE).ok()?;
        let row_height = space_cy as f32;
        let metrics = layout_metrics_with(text, row_height, |c| font.glyph_size(device, c).ok())?;
        Some((metrics.width as i32, metrics.height as i32))
    }

    /// Port of `CD3DFont::GetTextHeight`: measures `"X"`, subtracts 4, caches
    /// the result; falls back to 16 when no measurement is possible. The cache
    /// is not cleared by `delete_device_objects`, matching the original.
    #[allow(dead_code)] // parity API; the current integration does not call it
    pub unsafe fn get_text_height(&mut self) -> i32 {
        if self.text_height < 0 {
            self.text_height = match self.get_text_extent(&[b'X' as u16]) {
                Some((_, cy)) => cy - 4,
                None => 16,
            };
        }
        self.text_height
    }

    /// Port of the 2D `CD3DFont::DrawText`.
    ///
    /// `text` is a UTF-16 slice; the string ends at the first NUL. `color` is
    /// `D3DCOLOR` (`0xAARRGGBB`). The call captures the caller's device state,
    /// applies the text states, draws each non-space glyph as its own textured
    /// quad, then restores the saved state.
    ///
    /// Returns `true` on success. On any failure the vertex buffer is unlocked,
    /// the saved state block is re-applied and `false` is returned. If
    /// `D3DFONT_COLORTABLE` is set in the font flags, `{RRGGBB}` / `{AARRGGBB}`
    /// tags change the glyph colour (alpha OR-ed with `color`'s alpha); with the
    /// project's `flags = 0` the tags are still parsed and skipped but do not
    /// alter the colour. `D3DFONT_FILTERED` selects linear filtering and
    /// `D3DFONT_CLEARTARGET` clears the text rectangle before the first batch.
    pub unsafe fn draw_text(&mut self, x: i32, y: i32, color: u32, text: &[u16]) -> bool {
        if self.device.is_null() {
            return false;
        }
        let Some(font) = self.shared_font.as_ref() else {
            return false;
        };
        let (Some(vertex_buffer), Some(saved), Some(draw_state)) = (
            self.vertex_buffer.as_ref(),
            self.state_block_saved.as_ref(),
            self.state_block_draw_text.as_ref(),
        ) else {
            return false;
        };

        let device_ref = ManuallyDrop::new(IDirect3DDevice9::from_raw(self.device));
        let device: &IDirect3DDevice9 = &device_ref;
        let text = truncate_at_nul(text);
        let flags = self.flags;

        // Row height comes from the space glyph. Fetch it before capturing any
        // state so an unavailable glyph leaves the device untouched.
        let row_height = match font.glyph_size(device, CHAR_SPACE) {
            Ok((_, cy)) => cy as f32,
            Err(()) => return false,
        };

        // Optional background clear. It must happen before the first batch is
        // drawn, so compute the final text rectangle up front using the same
        // pure layout as GetTextExtent. Original rectangle:
        //   { x, y, (int)endX, (int)(final_sy + space.cy) }
        // where endX = x + longest row width and final_sy + row_height = y + height.
        let mut clear_pending: Option<D3DRECT> = None;
        if flags & D3DFONT_CLEARTARGET != 0 {
            let metrics =
                match layout_metrics_with(text, row_height, |c| font.glyph_size(device, c).ok()) {
                    Some(metrics) => metrics,
                    None => return false,
                };
            if metrics.has_quad {
                clear_pending = Some(D3DRECT {
                    x1: x,
                    y1: y,
                    x2: (x as f32 + metrics.width) as i32,
                    y2: (y as f32 + metrics.height) as i32,
                });
            }
        }

        // Capture the caller's state, then switch to the text states. From here
        // on `_state_guard` restores the saved state on every exit path.
        if saved.Capture().is_err() {
            return false;
        }
        let _state_guard = SavedStateGuard(saved);

        if draw_state.Apply().is_err() {
            return false;
        }
        if device.SetFVF(D3DFVF_FONT2DVERTEX).is_err() {
            return false;
        }
        if device
            .SetPixelShader(None::<&IDirect3DPixelShader9>)
            .is_err()
        {
            return false;
        }
        if device
            .SetStreamSource(0, vertex_buffer, 0, size_of::<Font2DVertex>() as u32)
            .is_err()
        {
            return false;
        }
        if flags & D3DFONT_FILTERED != 0 {
            if device
                .SetSamplerState(0, D3DSAMP_MINFILTER, D3DTEXF_LINEAR.0 as u32)
                .is_err()
            {
                return false;
            }
            if device
                .SetSamplerState(0, D3DSAMP_MAGFILTER, D3DTEXF_LINEAR.0 as u32)
                .is_err()
            {
                return false;
            }
        }

        // Lock the vertex buffer for the first batch.
        let mut vertices: *mut Font2DVertex = ptr::null_mut();
        if lock_vertex_buffer(vertex_buffer, &mut vertices).is_err() {
            return false;
        }
        let mut vb_lock = VbLockGuard {
            vb: vertex_buffer,
            locked: true,
        };

        // At most 75 glyphs (300 vertices) per batch. `textures[i]` is the
        // texture for the quad at vertices `4*i .. 4*i+4`.
        let mut textures: Vec<IDirect3DTexture9> =
            Vec::with_capacity(MAX_NUM_VERTICES / VERTICES_PER_GLYPH);
        let mut vertex_count: usize = 0;

        // Pen position / colour state mirrors the original loop exactly.
        let start_x = x as f32;
        let mut sx = start_x;
        let mut sy = y as f32;
        let mut end_x = sx;
        let mut custom_color = color;
        let mut draw_color = color;

        let mut index = 0usize;
        while index < text.len() {
            let (token, next) = token_at(text, index);
            index = next;

            match token {
                TextToken::ColorTag(value) => {
                    // Tags are parsed and skipped regardless of COLORTABLE; the
                    // parsed RGB is only applied to glyphs when the flag is set.
                    custom_color = resolve_color_tag(custom_color, value, color);
                }
                TextToken::Newline => {
                    sx = start_x;
                    sy += row_height;
                }
                TextToken::Glyph(c) => {
                    let w;

                    if c == CHAR_SPACE {
                        // Spaces emit no quad but still advance the pen.
                        let (cx, _cy) = match font.glyph_size(device, c) {
                            Ok(size) => size,
                            Err(()) => return false,
                        };
                        w = cx as f32;
                    } else {
                        let (size, texture) = match font.glyph_and_texture(device, c) {
                            Ok(value) => value,
                            Err(()) => return false,
                        };
                        let cx = size.0.max(0);
                        let cy = size.1.max(0);
                        w = cx as f32;

                        if cx > 0 && cy > 0 {
                            let Some(texture) = texture else {
                                // Positive metrics must come with a texture.
                                return false;
                            };
                            if flags & D3DFONT_COLORTABLE != 0 {
                                draw_color = custom_color;
                            }

                            // Safe batching fix: the original checked
                            // `trianglesCount >= MAX_NUM_VERTICES - 6` after
                            // writing the quad, which let up to 147 glyphs
                            // (588 vertices) overflow a 300-vertex buffer.
                            // Flush before writing a quad that would not fit.
                            if vertex_count + VERTICES_PER_GLYPH > MAX_NUM_VERTICES {
                                if vb_lock.locked {
                                    let _ = vertex_buffer.Unlock();
                                    vb_lock.locked = false;
                                }
                                vertices = ptr::null_mut();
                                let drawn =
                                    draw_texture_batch(device, &textures, &mut clear_pending);
                                textures.clear();
                                vertex_count = 0;
                                if !drawn {
                                    return false;
                                }
                                if lock_vertex_buffer(vertex_buffer, &mut vertices).is_err() {
                                    return false;
                                }
                                vb_lock.locked = true;
                            }

                            let quad = vertices.add(vertex_count);
                            let left = sx - 0.5f32;
                            let top = sy - 0.5f32;
                            let right = sx - 0.5f32 + w;
                            let bottom = sy - 0.5f32 + cy as f32;
                            *quad.add(0) = Font2DVertex {
                                p: [left, top, 0.9f32, 1.0f32],
                                color: draw_color,
                                tu: 0.0,
                                tv: 0.0,
                            };
                            *quad.add(1) = Font2DVertex {
                                p: [right, top, 0.9f32, 1.0f32],
                                color: draw_color,
                                tu: 1.0,
                                tv: 0.0,
                            };
                            *quad.add(2) = Font2DVertex {
                                p: [right, bottom, 0.9f32, 1.0f32],
                                color: draw_color,
                                tu: 1.0,
                                tv: 1.0,
                            };
                            *quad.add(3) = Font2DVertex {
                                p: [left, bottom, 0.9f32, 1.0f32],
                                color: draw_color,
                                tu: 0.0,
                                tv: 1.0,
                            };
                            vertex_count += VERTICES_PER_GLYPH;
                            // Owning clone (AddRef); released when the batch's
                            // texture vector is cleared.
                            textures.push(texture);
                        }
                        // Zero-area glyphs (cx == 0 or cy == 0) are cached as
                        // empty: no quad, no texture, but the pen still moves.
                    }

                    sx += w;
                    // Track the widest extent like the original (used as the
                    // endX for optional clearing; the clear rectangle itself is
                    // computed up front from the same layout).
                    if sx > end_x {
                        end_x = sx;
                    }
                }
            }
        }

        // Unlock and draw the final batch.
        if vb_lock.locked {
            let _ = vertex_buffer.Unlock();
            vb_lock.locked = false;
        }
        let mut ok = true;
        if vertex_count > 0 && !textures.is_empty() {
            ok = draw_texture_batch(device, &textures, &mut clear_pending);
        }
        textures.clear();

        // `end_x` is tracked exactly as the original; `clear_pending`'s right
        // edge is derived from the same layout up front.
        let _ = end_x;

        // Explicit restore of the saved state (the guard would also do it), so
        // the state is restored before returning even on the success path.
        drop(_state_guard);
        // `vb_lock` is already unlocked; dropping it is a no-op.
        drop(vb_lock);

        ok
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        // Same order as the C++ destructor; both calls are idempotent.
        unsafe {
            self.invalidate_device_objects();
            self.delete_device_objects();
        }
    }
}
