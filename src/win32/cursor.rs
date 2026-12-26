use std::ptr::null_mut;

use windows_sys::Win32::Foundation::HINSTANCE;
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CopyIcon, CreateIconIndirect, DestroyIcon, GetCursorInfo, LoadCursorW, SetSystemCursor,
    SystemParametersInfoW, CURSORINFO, CURSOR_SHOWING, HCURSOR, ICONINFO, IDC_APPSTARTING,
    IDC_WAIT, OCR_APPSTARTING, OCR_HAND, OCR_NORMAL, OCR_WAIT, SPI_SETCURSORS,
};

/// Safe, idempotent emergency restore for all system cursors.
pub fn restore_system_cursors() {
    unsafe {
        SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0);
    }
}

/// Manages the soft grey-dot hardware cursor and original-cursor restore guarantee.
pub struct CursorManager {
    dot_cursor: HCURSOR,
    h_wait: HCURSOR,
    h_appstarting: HCURSOR,
    applied: bool,
}

impl CursorManager {
    pub fn new() -> Self {
        unsafe {
            // Capture original busy cursor handles BEFORE any SetSystemCursor replacement.
            let h_wait = LoadCursorW(0 as HINSTANCE, IDC_WAIT);
            let h_appstarting = LoadCursorW(0 as HINSTANCE, IDC_APPSTARTING);
            let dot_cursor = create_grey_dot_cursor();
            Self {
                dot_cursor,
                h_wait,
                h_appstarting,
                applied: false,
            }
        }
    }

    pub fn apply_grey_dot(&mut self) {
        if self.dot_cursor.is_null() {
            return;
        }
        unsafe {
            // Keep OCR_IBEAM and resize cursors untouched so text editing stays sharp.
            for id in [OCR_NORMAL, OCR_HAND, OCR_WAIT, OCR_APPSTARTING] {
                // SetSystemCursor takes ownership of the passed handle, so pass CopyIcon.
                let dup = CopyIcon(self.dot_cursor);
                if !dup.is_null() {
                    SetSystemCursor(dup, id);
                }
            }
        }
        self.applied = true;
    }

    pub fn restore_original(&mut self) {
        restore_system_cursors();
        self.applied = false;
    }

    pub fn is_system_busy(&self) -> bool {
        unsafe {
            let mut ci = CURSORINFO {
                cbSize: std::mem::size_of::<CURSORINFO>() as u32,
                flags: 0,
                hCursor: null_mut(),
                ptScreenPos: std::mem::zeroed(),
            };
            if GetCursorInfo(&mut ci) != 0 && (ci.flags & CURSOR_SHOWING) != 0 {
                return ci.hCursor == self.h_wait || ci.hCursor == self.h_appstarting;
            }
        }
        false
    }
}

impl Drop for CursorManager {
    fn drop(&mut self) {
        if self.applied {
            restore_system_cursors();
        }
        if !self.dot_cursor.is_null() {
            unsafe {
                DestroyIcon(self.dot_cursor);
            }
        }
    }
}

/// Build a 32x32 soft concentric grey dot cursor with subtle light halo for dark-mode visibility.
unsafe fn create_grey_dot_cursor() -> HCURSOR {
    let size = 32i32;
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed()],
    };

    let mut bits: *mut std::ffi::c_void = null_mut();
    let hbm_color: HBITMAP =
        CreateDIBSection(null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if hbm_color.is_null() || bits.is_null() {
        return null_mut();
    }

    let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, (size * size * 4) as usize);
    let center = 15.5f32;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let d = (dx * dx + dy * dy).sqrt();

            // Composite soft concentric grey rings over a faint white halo so it reads on any background.
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            let mut a = 0.0f32;

            let blend = |r: &mut f32, g: &mut f32, b: &mut f32, a: &mut f32, sr: f32, sg: f32, sb: f32, sa: f32| {
                let out_a = sa + *a * (1.0 - sa);
                *r = sr * sa + *r * (1.0 - sa);
                *g = sg * sa + *g * (1.0 - sa);
                *b = sb * sa + *b * (1.0 - sa);
                *a = out_a;
            };

            let aa = |dist: f32, radius: f32| -> f32 { (radius + 0.5 - dist).clamp(0.0, 1.0) };

            let halo_a = aa(d, 8.2) * 0.28;
            if halo_a > 0.0 {
                blend(&mut r, &mut g, &mut b, &mut a, 255.0, 255.0, 255.0, halo_a);
            }
            for (rad, alpha) in [(7.5f32, 0.10f32), (6.0, 0.18), (4.5, 0.34)] {
                let la = aa(d, rad) * alpha;
                if la > 0.0 {
                    blend(&mut r, &mut g, &mut b, &mut a, 75.0, 75.0, 73.0, la);
                }
            }

            // CreateIconIndirect expects straight (non-premultiplied) RGB with alpha.
            let (sr, sg, sb) = if a > 0.001 {
                (r / a, g / a, b / a)
            } else {
                (0.0, 0.0, 0.0)
            };

            let idx = ((y * size + x) * 4) as usize;
            pixels[idx] = sb.clamp(0.0, 255.0) as u8;
            pixels[idx + 1] = sg.clamp(0.0, 255.0) as u8;
            pixels[idx + 2] = sr.clamp(0.0, 255.0) as u8;
            pixels[idx + 3] = (a * 255.0).clamp(0.0, 255.0) as u8;
        }
    }

    // 1bpp AND mask filled with zeros so alpha channel defines transparency.
    let mask_bytes = [0u8; 32 * 4];
    let hbm_mask: HBITMAP = CreateBitmap(size, size, 1, 1, mask_bytes.as_ptr() as *const _);

    let ii = ICONINFO {
        fIcon: 0,
        xHotspot: 16,
        yHotspot: 16,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let cursor = CreateIconIndirect(&ii);
    DeleteObject(hbm_color);
    DeleteObject(hbm_mask);
    cursor
}
