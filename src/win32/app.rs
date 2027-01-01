use std::cell::RefCell;
use std::collections::VecDeque;
use std::ptr::{null, null_mut};
use std::time::Instant;

use tiny_skia::{Color, Pixmap};
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetMonitorInfoW,
    MonitorFromPoint, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, ReleaseCapture, SetCapture, UnregisterHotKey, MOD_ALT,
    MOD_CONTROL, VK_LBUTTON, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DispatchMessageW, GetCursorPos, GetMessageW, KillTimer,
    PostMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow, SetTimer, SetWindowPos,
    ShowWindow, SystemParametersInfoW, TrackPopupMenu, TranslateMessage, UpdateLayeredWindow,
    HWND_TOPMOST, ICONINFO, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG, SPI_GETWORKAREA,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSENDCHANGING, SWP_NOSIZE, SW_HIDE,
    SW_SHOWNA, TPM_BOTTOMALIGN, TPM_LEFTBUTTON, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    ULW_ALPHA, WM_APP, WM_CAPTURECHANGED, WM_CLOSE,
    WM_COMMAND, WM_DESTROY, WM_ENDSESSION, WM_HOTKEY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NULL, WM_QUERYENDSESSION, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::audio::AudioEngine;
use crate::controller::{IconRect, MouseButton, MouseEvent, PetController, ScreenBounds};
use crate::pet::{PetId, RenderStyle};
use crate::pose::{sample_clip_for, ClipId, DEG};
use crate::renderer::RigRenderer;
use crate::spec::PetSpec;
use crate::snake::SnakeToy;
use crate::win32::cursor::{restore_system_cursors, CursorManager};
use crate::win32::desktop;
use crate::win32::hook::MouseHook;
use crate::win32::i18n::{self, Lang};
use crate::yarn::YarnBall;

const OVERLAY_SIZE: i32 = 320;
const ORIGIN_X: f32 = 160.0;
const ORIGIN_Y: f32 = 224.0;
const YARN_SIZE: i32 = 260;
const YARN_ORIGIN: f32 = 130.0;
const SNAKE_SIZE: i32 = 420;
const SNAKE_ORIGIN: f32 = 210.0;
const SE: f32 = 0.374_606_6; // sin(22°)
const CE: f32 = 0.927_183_87; // cos(22°)

const TIMER_ID: usize = 1;
const TIMER_MS: u32 = 16;
const TRAY_UID: u32 = 1;
const WM_TRAY: u32 = WM_APP + 10;

const HOTKEY_RESTORE: i32 = 1; // Ctrl+Alt+R
const HOTKEY_TOGGLE: i32 = 2;  // Ctrl+Alt+C
const HOTKEY_BALL_MODE: i32 = 3; // Ctrl+Alt+B

const CMD_TOGGLE_ENABLED: usize = 1001;
const CMD_MODE_DOT: usize = 1002;
const CMD_MODE_SYSTEM: usize = 1003;
const CMD_SIZE_SM: usize = 1006;
const CMD_SIZE_MD: usize = 1007;
const CMD_SIZE_LG: usize = 1008;
const CMD_DEBUG_BONES: usize = 1009;
const CMD_EXIT: usize = 1010;
const CMD_MEOW: usize = 1011;
const CMD_SOUND_TOGGLE: usize = 1012;
const CMD_YARN_TOGGLE: usize = 1013;
const CMD_SNAKE_TOGGLE: usize = 1026;
const CMD_TOYS_HIDE_ALL: usize = 1027;
const CMD_PET_SCHNAUZER: usize = 1014;
const CMD_PLAY_BALL_MODE: usize = 1015;
const CMD_ICON_INTERACT: usize = 1016;
const CMD_CHECK_UPDATE: usize = 1017;
const CMD_LANG_ZH: usize = 1020;
const CMD_LANG_EN: usize = 1021;
const CMD_LANG_JA: usize = 1022;
const CMD_LANG_KO: usize = 1023;
const CMD_STYLE_SOFT: usize = 1024;
const CMD_STYLE_LINE: usize = 1025;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copy_wide_fixed<const N: usize>(dst: &mut [u16; N], text: &str) {
    dst.fill(0);
    for (i, u) in text.encode_utf16().take(N - 1).enumerate() {
        dst[i] = u;
    }
}

fn query_work_area() -> (f32, f32, f32, f32) {
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut _ as *mut _, 0) != 0 {
            let w = (r.right - r.left).max(320) as f32;
            let h = (r.bottom - r.top).max(240) as f32;
            return (r.left as f32, r.top as f32, w, h);
        }
    }
    (0.0, 0.0, 1920.0, 1040.0)
}

fn query_monitor_bounds_for_point(x: i32, y: i32) -> ScreenBounds {
    unsafe {
        let hmon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        if !hmon.is_null() {
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut mi) != 0 {
                let rc = mi.rcMonitor;
                let cx = x.clamp(rc.left, (rc.right - 1).max(rc.left));
                let cy = y.clamp(rc.top, (rc.bottom - 1).max(rc.top));
                let clamp_left =
                    MonitorFromPoint(POINT { x: rc.left - 2, y: cy }, MONITOR_DEFAULTTONULL)
                        .is_null();
                let clamp_right =
                    MonitorFromPoint(POINT { x: rc.right + 1, y: cy }, MONITOR_DEFAULTTONULL)
                        .is_null();
                let clamp_top =
                    MonitorFromPoint(POINT { x: cx, y: rc.top - 2 }, MONITOR_DEFAULTTONULL)
                        .is_null();
                let clamp_bottom =
                    MonitorFromPoint(POINT { x: cx, y: rc.bottom + 1 }, MONITOR_DEFAULTTONULL)
                        .is_null();
                return ScreenBounds {
                    left: rc.left as f32,
                    top: rc.top as f32,
                    right: rc.right as f32,
                    bottom: rc.bottom as f32,
                    clamp_left,
                    clamp_top,
                    clamp_right,
                    clamp_bottom,
                };
            }
        }
    }
    let (wl, wt, ww, wh) = query_work_area();
    ScreenBounds {
        left: wl,
        top: wt,
        right: wl + ww,
        bottom: wt + wh,
        clamp_left: true,
        clamp_top: true,
        clamp_right: true,
        clamp_bottom: true,
    }
}

struct LayeredSurface {
    hdc: HDC,
    bitmap: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u8,
    size: i32,
}

impl LayeredSurface {
    fn new(size: i32) -> Result<Self, &'static str> {
        unsafe {
            let hdc = CreateCompatibleDC(null_mut());
            if hdc.is_null() {
                return Err("CreateCompatibleDC failed");
            }
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: size,
                    biHeight: -size, // top-down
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
            let mut raw: *mut std::ffi::c_void = null_mut();
            let bitmap =
                CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut raw, null_mut(), 0);
            if bitmap.is_null() || raw.is_null() {
                DeleteDC(hdc);
                return Err("CreateDIBSection failed");
            }
            let old_obj = SelectObject(hdc, bitmap);
            Ok(Self {
                hdc,
                bitmap,
                old_obj,
                bits: raw as *mut u8,
                size,
            })
        }
    }

    /// Swizzle tiny-skia premultiplied RGBA -> Win32 premultiplied BGRA and push via UpdateLayeredWindow.
    fn present(&mut self, hwnd: HWND, pixmap: &Pixmap, x: i32, y: i32) {
        let len = (self.size * self.size * 4) as usize;
        let src = pixmap.data();
        unsafe {
            let dst = std::slice::from_raw_parts_mut(self.bits, len);
            for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                d[0] = s[2]; // B
                d[1] = s[1]; // G
                d[2] = s[0]; // R
                d[3] = s[3]; // A
            }
            let pt_dst = POINT { x, y };
            let sz = SIZE {
                cx: self.size,
                cy: self.size,
            };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &pt_dst,
                &sz,
                self.hdc,
                &pt_src,
                COLORREF::default(),
                &blend,
                ULW_ALPHA,
            );
        }
    }
}

impl Drop for LayeredSurface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.hdc, self.old_obj);
            DeleteObject(self.bitmap);
            DeleteDC(self.hdc);
        }
    }
}

#[derive(Clone, Copy)]
struct YarnPress {
    x0: f32,
    y0: f32,
    px: f32,
    py: f32,
    started_at: Instant,
    dragging: bool,
    drag_t: f32,
}

struct AppState {
    tray_hwnd: HWND,
    hwnd: HWND,
    yarn_hwnd: HWND,
    snake_hwnd: HWND,
    surface: LayeredSurface,
    yarn_surface: LayeredSurface,
    snake_surface: LayeredSurface,
    pixmap: Pixmap,
    yarn_pixmap: Pixmap,
    snake_pixmap: Pixmap,
    renderer: RigRenderer,
    controller: PetController,
    yarn: YarnBall,
    snake: SnakeToy,
    yarn_press: Option<YarnPress>,
    snake_grabbed: bool,
    snake_drag_hist: VecDeque<(f32, f32, Instant)>,
    drag_hist: VecDeque<(f32, f32, Instant)>,
    yarn_under_paw: bool,
    yarn_in_front: bool,
    snake_in_front: bool,
    menu_open: bool,
    audio: AudioEngine,
    hook: MouseHook,
    cursor_mgr: CursorManager,
    tray_icon: windows_sys::Win32::UI::WindowsAndMessaging::HICON,
    enabled: bool,
    grey_dot_mode: bool,
    sound_enabled: bool,
    yarn_enabled: bool,
    snake_enabled: bool,
    ball_play_mode: bool,
    icon_interact_enabled: bool,
    lang: Lang,
    icon_scan_timer: f32,
    icon_scanner: desktop::DesktopIconScanner,
    prev_vol_keys: [bool; 3],
    pet: PetId,
    spec: PetSpec,
    style: RenderStyle,
    scale: f32,
    debug_bones: bool,
    last_tick: Instant,
    topmost_counter: u32,
    event_buf: Vec<MouseEvent>,
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

#[derive(Clone)]
struct MenuState {
    tray_hwnd: HWND,
    enabled: bool,
    grey_dot_mode: bool,
    sound_enabled: bool,
    yarn_enabled: bool,
    snake_enabled: bool,
    ball_play_mode: bool,
    icon_interact_enabled: bool,
    lang: Lang,
    pet: PetId,
    pet_name: Option<String>,
    style: RenderStyle,
    scale: f32,
    debug_bones: bool,
}

fn show_tray_menu(ms: MenuState) -> usize {
    let s = i18n::strings(ms.lang);
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        let toggle_text = if ms.enabled {
            s.toggle_disable
        } else {
            s.toggle_enable
        };
        AppendMenuW(menu, MF_STRING, CMD_TOGGLE_ENABLED, wide(toggle_text).as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());

        AppendMenuW(
            menu,
            MF_STRING | if ms.grey_dot_mode { MF_CHECKED } else { 0 },
            CMD_MODE_DOT,
            wide(s.mode_dot).as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING | if !ms.grey_dot_mode { MF_CHECKED } else { 0 },
            CMD_MODE_SYSTEM,
            wide(s.mode_system).as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());

        AppendMenuW(
            menu,
            MF_STRING | if ms.sound_enabled { MF_CHECKED } else { 0 },
            CMD_SOUND_TOGGLE,
            wide(s.sound_on).as_ptr(),
        );
        let toys_menu = CreatePopupMenu();
        if !toys_menu.is_null() {
            AppendMenuW(
                toys_menu,
                MF_STRING | if ms.yarn_enabled { MF_CHECKED } else { 0 },
                CMD_YARN_TOGGLE,
                wide(if ms.pet.is_dog() { s.toy_ball_dog } else { s.toy_ball_cat }).as_ptr(),
            );
            if ms.pet.is_dog() {
                AppendMenuW(
                    toys_menu,
                    MF_STRING | if ms.snake_enabled { MF_CHECKED } else { 0 },
                    CMD_SNAKE_TOGGLE,
                    wide(s.toy_snake_dog).as_ptr(),
                );
            }
            AppendMenuW(toys_menu, MF_SEPARATOR, 0, null());
            AppendMenuW(
                toys_menu,
                MF_STRING,
                CMD_TOYS_HIDE_ALL,
                wide(s.toys_hide_all).as_ptr(),
            );
            AppendMenuW(menu, MF_POPUP, toys_menu as usize, wide(s.menu_toys).as_ptr());
        }
        if ms.pet.is_dog() {
            AppendMenuW(
                menu,
                MF_STRING | if ms.ball_play_mode { MF_CHECKED } else { 0 },
                CMD_PLAY_BALL_MODE,
                wide(s.play_ball_mode).as_ptr(),
            );
        }
        AppendMenuW(
            menu,
            MF_STRING | if ms.icon_interact_enabled { MF_CHECKED } else { 0 },
            CMD_ICON_INTERACT,
            wide(s.icon_interact).as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());

        let pet_label = ms
            .pet_name
            .as_deref()
            .unwrap_or(s.pet_schnauzer);
        AppendMenuW(
            menu,
            MF_STRING | MF_CHECKED,
            CMD_PET_SCHNAUZER,
            wide(&format!("{}{}", s.pet_prefix, pet_label)).as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());

        AppendMenuW(
            menu,
            MF_STRING | if ms.style == RenderStyle::Soft3d { MF_CHECKED } else { 0 },
            CMD_STYLE_SOFT,
            wide(s.style_soft).as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING | if ms.style == RenderStyle::LineArt { MF_CHECKED } else { 0 },
            CMD_STYLE_LINE,
            wide(s.style_line).as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());

        AppendMenuW(
            menu,
            MF_STRING | if (ms.scale - 0.85).abs() < 0.05 { MF_CHECKED } else { 0 },
            CMD_SIZE_SM,
            wide(s.size_small).as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING | if (ms.scale - 1.16).abs() < 0.05 { MF_CHECKED } else { 0 },
            CMD_SIZE_MD,
            wide(s.size_medium).as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING | if (ms.scale - 1.45).abs() < 0.05 { MF_CHECKED } else { 0 },
            CMD_SIZE_LG,
            wide(s.size_large).as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING | if ms.debug_bones { MF_CHECKED } else { 0 },
            CMD_DEBUG_BONES,
            wide(s.debug_bones).as_ptr(),
        );
        AppendMenuW(
            menu,
            MF_STRING,
            CMD_MEOW,
            wide(if ms.pet.is_dog() { s.woof } else { s.meow }).as_ptr(),
        );
        let lang_menu = CreatePopupMenu();
        if !lang_menu.is_null() {
            AppendMenuW(
                lang_menu,
                MF_STRING | if ms.lang == Lang::Zh { MF_CHECKED } else { 0 },
                CMD_LANG_ZH,
                wide("简体中文").as_ptr(),
            );
            AppendMenuW(
                lang_menu,
                MF_STRING | if ms.lang == Lang::En { MF_CHECKED } else { 0 },
                CMD_LANG_EN,
                wide("English").as_ptr(),
            );
            AppendMenuW(
                lang_menu,
                MF_STRING | if ms.lang == Lang::Ja { MF_CHECKED } else { 0 },
                CMD_LANG_JA,
                wide("日本語").as_ptr(),
            );
            AppendMenuW(
                lang_menu,
                MF_STRING | if ms.lang == Lang::Ko { MF_CHECKED } else { 0 },
                CMD_LANG_KO,
                wide("한국어").as_ptr(),
            );
            AppendMenuW(menu, MF_POPUP, lang_menu as usize, wide(s.menu_language).as_ptr());
        }
        AppendMenuW(
            menu,
            MF_STRING,
            CMD_CHECK_UPDATE,
            wide(&format!("{}{})", s.check_update_prefix, env!("CARGO_PKG_VERSION"))).as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, CMD_EXIT, wide(s.exit_restore).as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(ms.tray_hwnd);
        let cmd = TrackPopupMenu(
            menu,
            TPM_LEFTBUTTON | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
            pt.x,
            pt.y,
            0,
            ms.tray_hwnd,
            null(),
        ) as usize;
        PostMessageW(ms.tray_hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        cmd
    }
}

impl AppState {
    fn menu_state(&self) -> MenuState {
        MenuState {
            tray_hwnd: self.tray_hwnd,
            enabled: self.enabled,
            grey_dot_mode: self.grey_dot_mode,
            sound_enabled: self.sound_enabled,
            yarn_enabled: self.yarn_enabled,
            snake_enabled: self.snake_enabled,
            ball_play_mode: self.ball_play_mode,
            icon_interact_enabled: self.icon_interact_enabled,
            lang: self.lang,
            pet: self.pet,
            pet_name: if self.spec.legacy_schnauzer {
                None
            } else {
                Some(self.spec.name.clone())
            },
            style: self.style,
            scale: self.scale,
            debug_bones: self.debug_bones,
        }
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        unsafe {
            if enabled {
                if self.grey_dot_mode {
                    self.cursor_mgr.apply_grey_dot();
                } else {
                    self.cursor_mgr.restore_original();
                }
                ShowWindow(self.hwnd, SW_SHOWNA);
                if self.yarn_enabled {
                    ShowWindow(self.yarn_hwnd, SW_SHOWNA);
                }
                if self.snake_enabled && self.pet.is_dog() {
                    ShowWindow(self.snake_hwnd, SW_SHOWNA);
                }
            } else {
                self.cancel_yarn_drag(false);
                self.cancel_snake_drag();
                self.audio.update_loops(self.pet, ClipId::Idle, false, false);
                self.cursor_mgr.restore_original();
                ShowWindow(self.hwnd, SW_HIDE);
                ShowWindow(self.yarn_hwnd, SW_HIDE);
                ShowWindow(self.snake_hwnd, SW_HIDE);
            }
        }
        self.update_tray_tooltip();
    }

    fn set_grey_dot_mode(&mut self, use_dot: bool) {
        self.grey_dot_mode = use_dot;
        i18n::save_grey_dot_mode(use_dot);
        if self.enabled {
            if use_dot {
                self.cursor_mgr.apply_grey_dot();
            } else {
                self.cursor_mgr.restore_original();
            }
        }
        self.update_tray_tooltip();
    }

    fn set_scale(&mut self, new_scale: f32) {
        self.scale = new_scale;
        i18n::save_scale(new_scale);
        self.controller.set_scale(new_scale);
        let (wl, wt, ww, wh) = query_work_area();
        self.controller.set_work_area(wl, wt, ww, wh);
        self.yarn.set_bounds(wl, wt, ww, wh, new_scale, false);
        self.snake.set_bounds(wl, wt, ww, wh, new_scale, false);
    }

    fn cancel_snake_drag(&mut self) {
        self.snake_grabbed = false;
        self.snake_drag_hist.clear();
    }

    fn compute_snake_throw_vel(&self) -> (f32, f32) {
        let Some(&(lx, ly, lt)) = self.snake_drag_hist.back() else {
            return (0.0, 0.0);
        };
        let mut oldest = (lx, ly, lt);
        for &(sx, sy, st) in self.snake_drag_hist.iter().rev() {
            oldest = (sx, sy, st);
            if lt.duration_since(st).as_secs_f32() >= 0.085 {
                break;
            }
        }
        let dt = lt.duration_since(oldest.2).as_secs_f32();
        if dt < 0.008 {
            return (0.0, 0.0);
        }
        let svx = (lx - oldest.0) / dt;
        let svy = (ly - oldest.1) / dt;
        if svx.hypot(svy) < 50.0 {
            (0.0, 0.0)
        } else {
            (svx, svy)
        }
    }

    fn finish_snake_release(&mut self) {
        if !self.snake_grabbed {
            return;
        }
        let (svx, svy) = self.compute_snake_throw_vel();
        let sp = svx.hypot(svy);
        self.snake_grabbed = false;
        self.snake_drag_hist.clear();
        if !self.controller.is_tug_latched()
            && self.snake_enabled
            && self.pet.is_dog()
            && sp >= 220.0
        {
            let vx = (svx * 0.62).clamp(-1350.0, 1350.0);
            let vz = ((svy / SE) * 0.52).clamp(-1350.0 / SE, 1350.0 / SE);
            let t_f = ((sp - 220.0) / 1100.0).clamp(0.0, 1.0);
            let vy = (240.0 + 260.0 * t_f + (-svy).max(0.0) * 0.10).clamp(240.0, 580.0);
            self.snake.fling(vx, vz, vy, 1.0 / 60.0);
            let (hx, hdy, hy) = self.snake.head_world();
            self.controller.on_snake_thrown(hx, hdy, hy);
            if sp >= 380.0 {
                self.audio.play_tug_whip();
            }
        }
    }

    fn hide_all_toys(&mut self) {
        self.yarn_enabled = false;
        self.snake_enabled = false;
        self.ball_play_mode = false;
        self.cancel_yarn_drag(false);
        self.cancel_snake_drag();
        self.controller.set_ball_play_mode(false);
        self.controller.set_snake_enabled(false);
        unsafe {
            ShowWindow(self.yarn_hwnd, SW_HIDE);
            ShowWindow(self.snake_hwnd, SW_HIDE);
        }
        self.update_tray_tooltip();
    }

    fn set_ball_play_mode(&mut self, on: bool) {
        if on && !self.pet.is_dog() {
            return;
        }
        self.ball_play_mode = on;
        self.controller.set_ball_play_mode(on);
        if on && !self.yarn_enabled {
            self.yarn_enabled = true;
            let (wl, wt, ww, wh) = query_work_area();
            self.yarn.set_bounds(wl, wt, ww, wh, self.scale, false);
            if self.enabled {
                unsafe {
                    ShowWindow(self.yarn_hwnd, SW_SHOWNA);
                }
            }
        }
        self.update_tray_tooltip();
    }

    fn set_pet(&mut self, pet: PetId) {
        if !self.spec.legacy_schnauzer && pet == PetId::Schnauzer {
            return;
        }
        self.pet = pet;
        if !pet.is_dog() {
            self.ball_play_mode = false;
            self.snake_enabled = false;
            self.cancel_snake_drag();
            unsafe {
                ShowWindow(self.snake_hwnd, SW_HIDE);
            }
        }
        self.controller.set_pet(pet);
        self.controller.set_snake_enabled(self.snake_enabled && pet.is_dog());
        self.yarn.set_kind(self.spec.resolved_toy());
        let new_icon = create_tray_icon(&self.spec, self.style);
        if !new_icon.is_null() {
            unsafe {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.tray_hwnd;
                nid.uID = TRAY_UID;
                nid.uFlags = NIF_ICON;
                nid.hIcon = new_icon;
                Shell_NotifyIconW(NIM_MODIFY, &nid);
                if !self.tray_icon.is_null() {
                    DestroyIcon(self.tray_icon);
                }
            }
            self.tray_icon = new_icon;
        }
    }

    fn set_style(&mut self, style: RenderStyle) {
        self.style = style;
        self.renderer.set_style(style);
        i18n::save_style(style);
        let new_icon = create_tray_icon(&self.spec, style);
        if !new_icon.is_null() {
            unsafe {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.tray_hwnd;
                nid.uID = TRAY_UID;
                nid.uFlags = NIF_ICON;
                nid.hIcon = new_icon;
                Shell_NotifyIconW(NIM_MODIFY, &nid);
                if !self.tray_icon.is_null() {
                    DestroyIcon(self.tray_icon);
                }
            }
            self.tray_icon = new_icon;
        }
        self.tick();
    }

    fn handle_command(&mut self, cmd: usize) {
        unsafe {
            match cmd {
                CMD_TOGGLE_ENABLED => self.set_enabled(!self.enabled),
                CMD_MODE_DOT => self.set_grey_dot_mode(true),
                CMD_MODE_SYSTEM => self.set_grey_dot_mode(false),
                CMD_SOUND_TOGGLE => {
                    self.sound_enabled = !self.sound_enabled;
                    i18n::save_sound(self.sound_enabled);
                    self.audio.set_enabled(self.sound_enabled);
                }
                CMD_YARN_TOGGLE => {
                    self.yarn_enabled = !self.yarn_enabled;
                    if self.yarn_enabled {
                        let (wl, wt, ww, wh) = query_work_area();
                        self.yarn.set_bounds(wl, wt, ww, wh, self.scale, true);
                        if self.enabled {
                            ShowWindow(self.yarn_hwnd, SW_SHOWNA);
                        }
                    } else {
                        self.cancel_yarn_drag(false);
                        ShowWindow(self.yarn_hwnd, SW_HIDE);
                    }
                }
                CMD_SNAKE_TOGGLE => {
                    if self.pet.is_dog() {
                        self.snake_enabled = !self.snake_enabled;
                        self.controller.set_snake_enabled(self.snake_enabled);
                        if self.snake_enabled {
                            let (wl, wt, ww, wh) = query_work_area();
                            self.snake.set_bounds(wl, wt, ww, wh, self.scale, true);
                            if self.enabled {
                                ShowWindow(self.snake_hwnd, SW_SHOWNA);
                            }
                        } else {
                            self.cancel_snake_drag();
                            ShowWindow(self.snake_hwnd, SW_HIDE);
                        }
                    }
                }
                CMD_TOYS_HIDE_ALL => {
                    self.hide_all_toys();
                    self.tick();
                }
                CMD_PLAY_BALL_MODE => {
                    self.set_ball_play_mode(!self.ball_play_mode);
                    self.tick();
                }
                CMD_ICON_INTERACT => {
                    self.icon_interact_enabled = !self.icon_interact_enabled;
                    self.controller.set_icon_interact_enabled(self.icon_interact_enabled);
                    if self.icon_interact_enabled {
                        self.icon_scan_timer = 1.5;
                    }
                }
                CMD_PET_SCHNAUZER => {
                    self.set_pet(PetId::Schnauzer);
                    self.tick();
                }
                CMD_STYLE_SOFT => self.set_style(RenderStyle::Soft3d),
                CMD_STYLE_LINE => self.set_style(RenderStyle::LineArt),
                CMD_SIZE_SM => self.set_scale(0.85),
                CMD_SIZE_MD => self.set_scale(1.16),
                CMD_SIZE_LG => self.set_scale(1.45),
                CMD_DEBUG_BONES => self.debug_bones = !self.debug_bones,
                CMD_MEOW => self.controller.trigger_meow(1.0),
                CMD_LANG_ZH => {
                    self.lang = Lang::Zh;
                    i18n::save_lang(self.lang);
                    self.update_tray_tooltip();
                }
                CMD_LANG_EN => {
                    self.lang = Lang::En;
                    i18n::save_lang(self.lang);
                    self.update_tray_tooltip();
                }
                CMD_LANG_JA => {
                    self.lang = Lang::Ja;
                    i18n::save_lang(self.lang);
                    self.update_tray_tooltip();
                }
                CMD_LANG_KO => {
                    self.lang = Lang::Ko;
                    i18n::save_lang(self.lang);
                    self.update_tray_tooltip();
                }
                CMD_CHECK_UPDATE => super::update::check_for_updates_async(self.lang),
                CMD_EXIT => {
                    self.audio.set_enabled(false);
                    self.cursor_mgr.restore_original();
                    PostQuitMessage(0);
                }
                _ => {}
            }
        }
    }

    fn ball_grab_hit_test(&self, sx: f32, sy: f32) -> bool {
        if self.pet.is_dog() {
            let (cx, cy) = self.yarn.center_screen();
            let extra = if self.ball_play_mode { 18.0 } else { 10.0 };
            (sx - cx).hypot(sy - cy) <= self.yarn.r + extra
        } else {
            self.yarn.opaque_hit_test(sx, sy)
        }
    }

    fn finish_dog_ball_throw(&mut self) {
        let Some(p) = self.yarn_press.take() else {
            self.controller.set_mouse_holding_ball(false);
            self.drag_hist.clear();
            return;
        };
        self.controller.set_mouse_holding_ball(false);
        let dist = (p.px - p.x0).hypot(p.py - p.y0);
        if p.dragging || dist > 8.0 {
            let (mut svx, mut svy) = self.compute_drag_throw_vel();
            let mut s_scr = svx.hypot(svy);
            if s_scr < 60.0 {
                let ysp = self.yarn.vx.hypot(self.yarn.vz * SE);
                if ysp >= 60.0 {
                    svx = self.yarn.vx;
                    svy = self.yarn.vz * SE;
                    s_scr = ysp;
                } else if dist > 16.0 {
                    let dx = p.px - p.x0;
                    let dy = p.py - p.y0;
                    let dl = dx.hypot(dy).max(1.0);
                    svx = dx / dl * 180.0;
                    svy = dy / dl * 180.0;
                    s_scr = 180.0;
                }
            }
            let vx = svx * 0.50;
            let vz = (svy / SE) * 0.42;
            let t_soft = ((s_scr - 60.0) / 490.0).clamp(0.0, 1.0);
            let t_hard = ((s_scr - 550.0) / 1450.0).clamp(0.0, 1.0);
            let base_vy = if s_scr < 550.0 {
                250.0 + 130.0 * t_soft * t_soft * (3.0 - 2.0 * t_soft)
            } else {
                380.0 + 220.0 * t_hard * t_hard * (3.0 - 2.0 * t_hard)
            };
            let up_boost = (-svy).max(0.0) * 0.08;
            let vy = (base_vy + up_boost).clamp(240.0, 640.0);
            self.yarn.throw_with_vel(vx, vz, vy);
            let (lx, ldy, ta) = self.yarn.predict_landing();
            self.controller.update_ball_state(
                self.yarn.x,
                self.yarn.depth_y(),
                self.yarn.y,
                self.yarn.vx,
                self.yarn.vz,
            );
            self.controller.update_ball_landing(lx, ldy, ta, self.yarn.vy);
            self.controller.on_ball_thrown(
                self.yarn.x,
                self.yarn.depth_y(),
                self.yarn.vx,
                self.yarn.vz,
            );
        } else if !self.ball_play_mode {
            // Stationary short click on ball outside Play Ball Mode: swat/kick it!
            self.controller.handle_event(MouseEvent::Down(MouseButton::Left));
        }
        self.drag_hist.clear();
    }

    fn cancel_yarn_drag(&mut self, throw_ball: bool) {
        if self.pet.is_dog() {
            if throw_ball {
                self.finish_dog_ball_throw();
            } else {
                self.drag_hist.clear();
                self.yarn_press = None;
                self.controller.set_mouse_holding_ball(false);
                self.yarn.vx = 0.0;
                self.yarn.vz = 0.0;
            }
            return;
        }
        self.drag_hist.clear();
        if let Some(p) = self.yarn_press.take() {
            if p.dragging {
                self.controller.drop_grab();
                if throw_ball {
                    let sp = self.yarn.vx.hypot(self.yarn.vz);
                    let k = if sp < 60.0 { 0.0 } else { (1100.0 / sp).min(1.0) };
                    self.yarn.vx *= k;
                    self.yarn.vz *= k;
                } else {
                    self.yarn.vx = 0.0;
                    self.yarn.vz = 0.0;
                }
            }
        }
    }

    fn compute_drag_throw_vel(&self) -> (f32, f32) {
        let Some(&(lx, ly, lt)) = self.drag_hist.back() else {
            return (0.0, 0.0);
        };
        let mut oldest = (lx, ly, lt);
        for &(sx, sy, st) in self.drag_hist.iter().rev() {
            oldest = (sx, sy, st);
            if lt.duration_since(st).as_secs_f32() >= 0.085 {
                break;
            }
        }
        let dt = lt.duration_since(oldest.2).as_secs_f32();
        if dt < 0.008 {
            return (0.0, 0.0);
        }
        let svx = (lx - oldest.0) / dt;
        let svy = (ly - oldest.1) / dt;
        if svx.hypot(svy) < 50.0 {
            (0.0, 0.0)
        } else {
            (svx, svy)
        }
    }

    fn start_yarn_drag_if_ready(&mut self) {
        if self.pet.is_dog() && self.controller.is_ball_in_mouth() {
            self.yarn_press = None;
            self.drag_hist.clear();
            return;
        }
        let Some(ref mut p) = self.yarn_press else { return };
        if p.dragging {
            return;
        }
        if self.pet.is_dog() {
            let moved = (p.px - p.x0).hypot(p.py - p.y0) > 5.0;
            let held = p.started_at.elapsed().as_millis() >= 140;
            if moved || held {
                p.dragging = true;
                p.drag_t = 0.0;
                self.controller.set_mouse_holding_ball(true);
            }
            return;
        }
        let moved = (p.px - p.x0).hypot(p.py - p.y0) > 10.0;
        let held = p.started_at.elapsed().as_millis() >= 260;
        if moved || held {
            let h = self.yarn.r * 1.45 / self.scale.max(0.2);
            let dy = self.yarn.r * SE;
            if self.controller.grab(h, dy) {
                p.dragging = true;
                p.drag_t = 0.0;
            }
        }
    }

    fn update_tray_tooltip(&self) {
        let s = i18n::strings(self.lang);
        let tip = if self.enabled {
            if self.ball_play_mode && self.pet.is_dog() {
                s.tip_ball_mode
            } else if self.grey_dot_mode {
                s.tip_running_dot
            } else {
                s.tip_running_system
            }
        } else {
            s.tip_paused
        };
        unsafe {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = self.tray_hwnd;
            nid.uID = TRAY_UID;
            nid.uFlags = NIF_TIP;
            copy_wide_fixed(&mut nid.szTip, tip);
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn apply_z_order(&self, yarn_front: bool, snake_front: bool) {
        unsafe {
            let flags =
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING;
            let mut order: [(f32, HWND); 3] = [
                (self.controller.screen_pos().1, self.hwnd),
                (
                    if yarn_front {
                        self.yarn.depth_y() + 1000.0
                    } else {
                        self.yarn.depth_y() - 1000.0
                    },
                    self.yarn_hwnd,
                ),
                (
                    if snake_front {
                        self.snake.depth_y() + 1000.0
                    } else {
                        self.snake.depth_y() - 1000.0
                    },
                    self.snake_hwnd,
                ),
            ];
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, h) in order {
                SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, flags);
            }
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().clamp(0.001, 0.05);
        self.last_tick = now;

        if !self.enabled {
            self.hook.drain(&mut self.event_buf);
            self.event_buf.clear();
            return;
        }

        let mut pt = POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut pt);
        }

        // Edge-detect volume keys without installing a global WH_KEYBOARD_LL hook.
        let vol_keys = unsafe {
            [
                (GetAsyncKeyState(VK_VOLUME_UP as i32) as u16 & 0x8000) != 0,
                (GetAsyncKeyState(VK_VOLUME_DOWN as i32) as u16 & 0x8000) != 0,
                (GetAsyncKeyState(VK_VOLUME_MUTE as i32) as u16 & 0x8000) != 0,
            ]
        };
        if vol_keys[0] && !self.prev_vol_keys[0] {
            self.controller.handle_event(MouseEvent::Meow(1.0));
        } else if (vol_keys[1] && !self.prev_vol_keys[1])
            || (vol_keys[2] && !self.prev_vol_keys[2])
        {
            self.controller.handle_event(MouseEvent::Meow(0.0));
        }
        self.prev_vol_keys = vol_keys;

        self.event_buf.clear();
        self.hook.drain(&mut self.event_buf);
        let skip_left = (self.yarn_enabled
            && (self.yarn_press.is_some() || self.ball_grab_hit_test(pt.x as f32, pt.y as f32)))
            || (self.snake_enabled
                && self.pet.is_dog()
                && (self.snake_grabbed || self.snake.hit_test(pt.x as f32, pt.y as f32)))
            || (self.pet.is_dog() && self.ball_play_mode);
        let n_moves = self.event_buf.iter().filter(|e| matches!(e, MouseEvent::Move(_, _))).count();
        let dt_ms = (dt.clamp(0.001, 0.05) * 1000.0) as f64;
        let base_ms = self.controller.now_ms();
        let mut move_i = 0usize;
        let mut events = std::mem::take(&mut self.event_buf);
        for ev in events.drain(..) {
            match ev {
                MouseEvent::Down(MouseButton::Left)
                    if self.enabled
                        && self.snake_enabled
                        && self.pet.is_dog()
                        && !self.controller.is_tug_latched()
                        && self.snake.hit_test(pt.x as f32, pt.y as f32) =>
                {
                    let now = Instant::now();
                    self.cancel_yarn_drag(false);
                    self.snake_grabbed = true;
                    self.snake_drag_hist.clear();
                    self.snake_drag_hist.push_back((pt.x as f32, pt.y as f32, now));
                    let pet_y = self.controller.screen_pos().1;
                    self.snake.begin_grab(pet_y);
                    continue;
                }
                MouseEvent::Up(MouseButton::Left) if self.snake_grabbed => {
                    self.finish_snake_release();
                    continue;
                }
                MouseEvent::Down(MouseButton::Left)
                    if self.enabled
                        && self.yarn_enabled
                        && self.pet.is_dog()
                        && !self.controller.is_ball_in_mouth()
                        && self.ball_grab_hit_test(pt.x as f32, pt.y as f32) =>
                {
                    let now = Instant::now();
                    self.cancel_snake_drag();
                    self.drag_hist.clear();
                    self.drag_hist.push_back((pt.x as f32, pt.y as f32, now));
                    self.yarn_press = Some(YarnPress {
                        x0: pt.x as f32,
                        y0: pt.y as f32,
                        px: pt.x as f32,
                        py: pt.y as f32,
                        started_at: now,
                        dragging: self.ball_play_mode,
                        drag_t: 0.0,
                    });
                    if self.ball_play_mode {
                        self.controller.set_mouse_holding_ball(true);
                    }
                    continue;
                }
                MouseEvent::Up(MouseButton::Left) if self.pet.is_dog() && self.yarn_press.is_some() => {
                    self.finish_dog_ball_throw();
                    continue;
                }
                _ => {}
            }
            if skip_left && matches!(ev, MouseEvent::Down(MouseButton::Left)) {
                continue;
            }
            if let MouseEvent::Move(x, y) = ev {
                move_i += 1;
                let t = base_ms + dt_ms * (move_i as f64 / (n_moves + 1) as f64);
                if self.snake_grabbed {
                    self.snake_drag_hist.push_back((x as f32, y as f32, Instant::now()));
                    while self.snake_drag_hist.len() > 20 {
                        self.snake_drag_hist.pop_front();
                    }
                }
                if self.pet.is_dog() {
                    if let Some(ref mut p) = self.yarn_press {
                        p.px = x as f32;
                        p.py = y as f32;
                        self.drag_hist.push_back((x as f32, y as f32, Instant::now()));
                        while self.drag_hist.len() > 24 {
                            self.drag_hist.pop_front();
                        }
                    }
                }
                self.controller.pointer_move(x as f32, y as f32, t);
            } else {
                self.controller.handle_event(ev);
            }
        }
        self.event_buf = events;

        if self.snake_grabbed {
            self.snake_drag_hist.push_back((pt.x as f32, pt.y as f32, Instant::now()));
            while self.snake_drag_hist.len() > 20 {
                self.snake_drag_hist.pop_front();
            }
            let lbtn_down = unsafe { GetAsyncKeyState(VK_LBUTTON as i32) < 0 };
            if !lbtn_down {
                self.finish_snake_release();
            }
        }

        if self.pet.is_dog() && self.yarn_press.is_some() {
            if let Some(ref mut p) = self.yarn_press {
                p.px = pt.x as f32;
                p.py = pt.y as f32;
                self.drag_hist.push_back((pt.x as f32, pt.y as f32, Instant::now()));
                while self.drag_hist.len() > 20 {
                    self.drag_hist.pop_front();
                }
            }
            // Safety fallback if mouse button was released outside the hook queue
            let lbtn_down = unsafe { GetAsyncKeyState(VK_LBUTTON as i32) < 0 };
            if !lbtn_down {
                self.finish_dog_ball_throw();
            }
        }

        if n_moves == 0 {
            self.controller.sync_cursor_pos(pt.x as f32, pt.y as f32);
        }
        if self.yarn_enabled {
            self.start_yarn_drag_if_ready();
            self.controller.update_ball_state(
                self.yarn.x,
                self.yarn.depth_y(),
                self.yarn.y,
                self.yarn.vx,
                self.yarn.vz,
            );
            let (lx, ldy, ta) = self.yarn.predict_landing();
            self.controller.update_ball_landing(lx, ldy, ta, self.yarn.vy);
        }

        if self.enabled && self.icon_interact_enabled && !self.ball_play_mode {
            if let Some((wa, raw_icons)) = self.icon_scanner.take_latest() {
                self.controller.set_work_area(wa.0, wa.1, wa.2, wa.3);
                let icons: Vec<IconRect> = raw_icons
                    .into_iter()
                    .map(|ic| IconRect {
                        left: ic.left,
                        top: ic.top,
                        right: ic.right,
                        bottom: ic.bottom,
                    })
                    .collect();
                self.controller.set_desktop_icons(icons);
            }
            self.icon_scan_timer += dt;
            if self.icon_scan_timer >= 1.5 {
                self.icon_scan_timer = 0.0;
                let wa = query_work_area();
                self.icon_scanner.request_scan(wa);
            }
        }

        let (pet_x, pet_y) = self.controller.screen_pos();
        self.controller.set_screen_bounds(query_monitor_bounds_for_point(
            pet_x.round() as i32,
            pet_y.round() as i32,
        ));
        let busy = self.cursor_mgr.is_system_busy();
        let frame = self.controller.step(dt, busy);

        // Drive WinMM audio engine from exact controller events.
        if frame.clip != frame.prev_clip {
            self.audio.on_state_change(frame.prev_clip, frame.clip);
        }
        if let Some((side, hx, hy)) = frame.hit {
            self.audio.play_paw(side == MouseButton::Middle);
            if self.yarn_enabled {
                let mut kicked = self.yarn.on_paw_hit(side, hx, hy, frame.yaw, frame.scale);
                if !kicked {
                    let paw_x = frame.x + frame.yaw.sin() * 41.8 * frame.scale;
                    let paw_y = frame.y + frame.yaw.cos() * 41.8 * frame.scale * SE;
                    kicked = self.yarn.on_paw_hit(side, paw_x, paw_y, frame.yaw, frame.scale);
                }
                if kicked && self.pet.is_dog() {
                    self.controller.on_ball_thrown(
                        self.yarn.x,
                        self.yarn.depth_y(),
                        self.yarn.vx,
                        self.yarn.vz,
                    );
                }
            }
        }
        if frame.catch_fired {
            self.audio.play_catch();
        }
        if frame.pant_breath_fired {
            self.audio.play_pant_breath();
        }
        if frame.scratch_tap_fired {
            self.audio.play_scratch_tap();
        }
        if frame.tug_bite_fired {
            self.audio.play_tug_snap();
        }
        if frame.tug_growl_fired {
            self.audio.play_tug_growl();
        }
        if frame.tug_whip_fired {
            self.audio.play_tug_whip();
        }
        if frame.tug_drop_fired {
            self.audio.play_drop();
        }
        if let Some(loud) = frame.meow_fired {
            self.audio.play_meow(self.pet, loud);
        }
        self.audio.update_loops(self.pet, frame.clip, true, frame.belly_rub_active);

        // Update & render yarn/holey ball (pixel-locked inside pet overlay when the Schnauzer holds it in her mouth).
        let mut dragging_yarn = false;
        let mut mouth_held = false;
        if self.yarn_enabled {
            if let Some((mx, m_depth_y, my)) = frame.mouth_ball {
                self.yarn.set_held_in_mouth(mx, m_depth_y, my);
                mouth_held = true;
            } else if let Some((dx, d_depth_y, dvx, dvz)) = frame.ball_drop {
                self.yarn.set_held_in_mouth(dx, d_depth_y, 14.0 * self.scale);
                self.yarn.throw_with_vel(dvx, dvz, 120.0);
                self.audio.play_drop();
                self.yarn.step(dt, false);
            } else if self.pet.is_dog() {
                if let Some(ref mut p) = self.yarn_press {
                    if p.dragging {
                        dragging_yarn = true;
                        p.drag_t += dt;
                        let lift_y = 26.0 * self.scale;
                        self.yarn.carry_air(p.px, (p.py + lift_y * CE) / SE, lift_y, dt);
                    }
                }
                self.yarn_under_paw = false;
                self.yarn.step(dt, dragging_yarn);
            } else {
                if let Some(ref mut p) = self.yarn_press {
                    if p.dragging {
                        dragging_yarn = true;
                        p.drag_t += dt;
                        let g_blend = frame.grip.map(|g| g.2).unwrap_or(0.0);
                        let ma = frame.hotspot.0;
                        let x_scr = frame.hotspot.1 + self.yarn.r * SE;
                        let b = (1.0 - (-dt / 0.035).exp()).max((p.drag_t / 0.3).min(1.0));
                        let yaw_r = frame.pose.root.yaw;
                        let (gx, gy) = match frame.grip {
                            Some((x, y, _, _)) => (
                                x + yaw_r.sin() * self.yarn.r * 0.85,
                                y + yaw_r.cos() * self.yarn.r * 0.85 * CE,
                            ),
                            None => (0.0, 0.0),
                        };
                        let mx = ma + (gx - ma) * g_blend;
                        let py = x_scr + (gy - x_scr) * g_blend;
                        self.yarn.carry(
                            self.yarn.x + (mx - self.yarn.x) * b,
                            self.yarn.z + (py / SE - self.yarn.z) * b,
                            dt,
                        );
                    }
                }
                let has_grip = frame.grip.is_some();
                self.yarn_under_paw = (dragging_yarn && has_grip)
                    || (self.yarn_under_paw && has_grip)
                    || (self.yarn_under_paw && (self.yarn.x - frame.x).hypot(self.yarn.z - frame.y / SE) < 30.0 * frame.scale + self.yarn.r);

                self.yarn.step(dt, dragging_yarn);
            }

            self.yarn_pixmap.fill(Color::TRANSPARENT);
            if !mouth_held {
                self.yarn.render_into(&mut self.yarn_pixmap, YARN_ORIGIN, YARN_ORIGIN);
            }
            let yx = (self.yarn.x - YARN_ORIGIN).round() as i32;
            let yy = (self.yarn.depth_y() - YARN_ORIGIN).round() as i32;
            self.yarn_surface.present(self.yarn_hwnd, &self.yarn_pixmap, yx, yy);
        }

        // Render pet overlay anchored at ground origin (ORIGIN_X, ORIGIN_Y).
        self.renderer.render_frame_spec(
            &mut self.pixmap,
            &frame.pose,
            &self.spec,
            ORIGIN_X,
            ORIGIN_Y,
            frame.scale,
            self.debug_bones,
            if mouth_held { Some(&mut self.yarn) } else { None },
        );
        let win_x = (frame.x - ORIGIN_X).round() as i32;
        let win_y = (frame.y - ORIGIN_Y).round() as i32;
        self.surface.present(self.hwnd, &self.pixmap, win_x, win_y);

        // Update & render hollow yellow/purple tug snake toy.
        if self.snake_enabled && self.pet.is_dog() {
            let ref_y = frame.y;
            let mouse_hold = if self.snake_grabbed {
                Some((pt.x as f32, pt.y as f32, ref_y))
            } else {
                None
            };
            let s_info = self.snake.step(dt, mouse_hold, frame.tug_mouth_world);
            let yank_sp = if let (Some(&(lx, ly, lt)), Some(&(ox, oy, ot))) =
                (self.snake_drag_hist.back(), self.snake_drag_hist.front())
            {
                let dts = lt.duration_since(ot).as_secs_f32();
                if dts >= 0.015 {
                    (lx - ox).hypot(ly - oy) / dts
                } else {
                    0.0
                }
            } else {
                0.0
            };
            self.controller.update_snake_state(
                self.snake_grabbed,
                s_info.head_x,
                s_info.head_depth_y,
                s_info.head_y,
                s_info.pull_dx,
                s_info.pull_dz,
                s_info.stretch_px,
                yank_sp,
            );
            let (scx, scy) = self.snake.window_center_screen();
            let ox = scx - SNAKE_ORIGIN;
            let oy = scy - SNAKE_ORIGIN;
            self.snake_pixmap.fill(Color::TRANSPARENT);
            self.snake.render_into(
                &mut self.snake_pixmap,
                ox,
                oy,
                self.style,
                frame.tug_latched,
            );
            self.snake_surface
                .present(self.snake_hwnd, &self.snake_pixmap, ox.round() as i32, oy.round() as i32);
        } else {
            self.controller.update_snake_state(false, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        }

        // Depth-sort pet, yarn, and snake windows (pause while tray popup menu is open).
        let yarn_front = self.yarn_enabled && !mouth_held && !self.yarn_under_paw && self.yarn.depth_y() > frame.y;
        let snake_front = self.snake_enabled
            && self.pet.is_dog()
            && if frame.tug_latched {
                if self.snake_in_front {
                    frame.yaw.cos() >= -0.25
                } else {
                    frame.yaw.cos() >= -0.05
                }
            } else {
                self.snake.depth_y() > frame.y
            };
        self.topmost_counter = self.topmost_counter.wrapping_add(1);
        if !self.menu_open
            && (yarn_front != self.yarn_in_front
                || snake_front != self.snake_in_front
                || self.topmost_counter % 300 == 0)
        {
            self.yarn_in_front = yarn_front;
            self.snake_in_front = snake_front;
            self.apply_z_order(yarn_front, snake_front);
        }
    }
}

fn create_tray_icon(spec: &PetSpec, style: RenderStyle) -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    let size = 32u32;
    let mut pm = match Pixmap::new(size, size) {
        Some(p) => p,
        None => return null_mut(),
    };
    let pet = spec.runtime_pet_id();
    let mut renderer = RigRenderer::new();
    renderer.set_style(style);
    let mut pose = sample_clip_for(pet, ClipId::Idle, 0.0, -25.0 * DEG);
    pose.root.yaw = -25.0 * DEG;
    pose.shadow_alpha = 0.0;
    renderer.render_at_spec(&mut pm, &pose, spec, 16.0, 27.0, 0.34, false, None);

    unsafe {
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(size as i32),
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
        let hbm_color =
            CreateDIBSection(null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if hbm_color.is_null() || bits.is_null() {
            return null_mut();
        }
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, (size * size * 4) as usize);
        for (d, s) in dst.chunks_exact_mut(4).zip(pm.data().chunks_exact(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        let mask_bytes = [0u8; 32 * 4];
        let hbm_mask = CreateBitmap(size as i32, size as i32, 1, 1, mask_bytes.as_ptr() as *const _);
        let ii = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let icon = CreateIconIndirect(&ii);
        DeleteObject(hbm_color);
        DeleteObject(hbm_mask);
        icon
    }
}

unsafe extern "system" fn yarn_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            let mut is_dog = false;
            STATE.with(|cell| {
                if let Some(st) = cell.borrow().as_ref() {
                    is_dog = st.pet.is_dog();
                }
            });
            if is_dog {
                // Global WH_MOUSE_LL hook drives dog ball grab/drag/throw reliably without SetCapture.
                return 0;
            }
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetCapture(hwnd);
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if st.enabled && st.yarn_enabled {
                        let now = Instant::now();
                        st.drag_hist.clear();
                        st.drag_hist.push_back((pt.x as f32, pt.y as f32, now));
                        st.yarn_press = Some(YarnPress {
                            x0: pt.x as f32,
                            y0: pt.y as f32,
                            px: pt.x as f32,
                            py: pt.y as f32,
                            started_at: now,
                            dragging: false,
                            drag_t: 0.0,
                        });
                    }
                }
            });
            0
        }
        WM_MOUSEMOVE => {
            let mut is_dog = false;
            STATE.with(|cell| {
                if let Some(st) = cell.borrow().as_ref() {
                    is_dog = st.pet.is_dog();
                }
            });
            if is_dog {
                return 0;
            }
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(ref mut p) = st.yarn_press {
                        p.px = pt.x as f32;
                        p.py = pt.y as f32;
                        st.drag_hist.push_back((pt.x as f32, pt.y as f32, Instant::now()));
                        while st.drag_hist.len() > 16 {
                            st.drag_hist.pop_front();
                        }
                    }
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let mut is_dog = false;
            STATE.with(|cell| {
                if let Some(st) = cell.borrow().as_ref() {
                    is_dog = st.pet.is_dog();
                }
            });
            if is_dog {
                return 0;
            }
            ReleaseCapture();
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    if let Some(p) = st.yarn_press.take() {
                        if p.dragging {
                            st.controller.drop_grab();
                            let sp = st.yarn.vx.hypot(st.yarn.vz);
                            let k = if sp < 60.0 { 0.0 } else { (1100.0 / sp).min(1.0) };
                            st.yarn.vx *= k;
                            st.yarn.vz *= k;
                        } else {
                            // Short click on ball: swat and kick it!
                            st.controller.handle_event(MouseEvent::Down(MouseButton::Left));
                        }
                        st.drag_hist.clear();
                    }
                }
            });
            0
        }
        WM_CAPTURECHANGED => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.cancel_yarn_drag(false);
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn snake_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam == TIMER_ID => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.tick();
                }
            });
            0
        }
        WM_HOTKEY => {
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    match wparam as i32 {
                        HOTKEY_RESTORE => st.set_enabled(false),
                        HOTKEY_TOGGLE => st.set_enabled(!st.enabled),
                        HOTKEY_BALL_MODE => {
                            if st.pet.is_dog() {
                                st.set_ball_play_mode(!st.ball_play_mode);
                                st.tick();
                            }
                        }
                        _ => {}
                    }
                }
            });
            0
        }
        WM_TRAY => {
            match lparam as u32 {
                WM_LBUTTONUP => {
                    STATE.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            st.set_enabled(!st.enabled);
                        }
                    });
                }
                WM_RBUTTONUP => {
                    let ms = STATE.with(|cell| {
                        cell.borrow_mut().as_mut().map(|st| {
                            st.menu_open = true;
                            st.menu_state()
                        })
                    });
                    if let Some(ms) = ms {
                        let cmd = show_tray_menu(ms);
                        STATE.with(|cell| {
                            if let Some(st) = cell.borrow_mut().as_mut() {
                                st.menu_open = false;
                                if cmd != 0 {
                                    st.handle_command(cmd);
                                }
                            }
                        });
                    }
                }
                _ => {}
            }
            0
        }
        WM_COMMAND => {
            let cmd = wparam & 0xFFFF;
            STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    st.handle_command(cmd);
                }
            });
            0
        }
        WM_QUERYENDSESSION => 1,
        WM_ENDSESSION | WM_CLOSE => {
            restore_system_cursors();
            PostQuitMessage(0);
            0
        }
        WM_DESTROY => {
            KillTimer(hwnd, TIMER_ID);
            UnregisterHotKey(hwnd, HOTKEY_RESTORE);
            UnregisterHotKey(hwnd, HOTKEY_TOGGLE);
            UnregisterHotKey(hwnd, HOTKEY_BALL_MODE);
            STATE.with(|cell| {
                if let Some(mut st) = cell.borrow_mut().take() {
                    st.audio.set_enabled(false);
                    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                    nid.hWnd = hwnd;
                    nid.uID = TRAY_UID;
                    Shell_NotifyIconW(NIM_DELETE, &nid);
                    if !st.tray_icon.is_null() {
                        DestroyIcon(st.tray_icon);
                    }
                    st.cursor_mgr.restore_original();
                }
            });
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run(initial_spec: PetSpec, cli_lang: Option<Lang>, cli_style: Option<RenderStyle>) -> Result<(), &'static str> {
    let initial_pet = initial_spec.runtime_pet_id();
    let init_lang = i18n::load_or_detect_lang(cli_lang);
    let init_style = i18n::load_style(cli_style);
    let tray_cls = wide("CatCursorTrayClass");
    let cat_cls = wide("CatCursorOverlayClass");
    let yarn_cls = wide("CatCursorYarnClass");
    let snake_cls = wide("CatCursorSnakeClass");
    let hinst = unsafe { GetModuleHandleW(null()) };

    unsafe {
        let twc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: tray_cls.as_ptr(),
        };
        RegisterClassW(&twc);

        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(overlay_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cat_cls.as_ptr(),
        };
        RegisterClassW(&wc);

        let ywc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(yarn_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: yarn_cls.as_ptr(),
        };
        RegisterClassW(&ywc);

        let swc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(snake_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: snake_cls.as_ptr(),
        };
        RegisterClassW(&swc);
    }

    // Hidden 0x0 owner window WITHOUT WS_EX_NOACTIVATE/WS_EX_TRANSPARENT so TrackPopupMenu works reliably.
    let tray_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            tray_cls.as_ptr(),
            wide("Pet Cursor Tray").as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        )
    };
    if tray_hwnd.is_null() {
        return Err("CreateWindowExW(tray) failed");
    }

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            cat_cls.as_ptr(),
            wide("Pet Cursor").as_ptr(),
            WS_POPUP,
            0,
            0,
            OVERLAY_SIZE,
            OVERLAY_SIZE,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        )
    };
    if hwnd.is_null() {
        return Err("CreateWindowExW(cat) failed");
    }

    // No WS_EX_TRANSPARENT on yarn window: alpha==0 passes straight through, opaque yarn ball accepts drags!
    let yarn_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            yarn_cls.as_ptr(),
            wide("Pet Cursor Toy").as_ptr(),
            WS_POPUP,
            0,
            0,
            YARN_SIZE,
            YARN_SIZE,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        )
    };
    if yarn_hwnd.is_null() {
        return Err("CreateWindowExW(yarn) failed");
    }

    let snake_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            snake_cls.as_ptr(),
            wide("Pet Cursor Snake").as_ptr(),
            WS_POPUP,
            0,
            0,
            SNAKE_SIZE,
            SNAKE_SIZE,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        )
    };
    if snake_hwnd.is_null() {
        return Err("CreateWindowExW(snake) failed");
    }

    let surface = LayeredSurface::new(OVERLAY_SIZE)?;
    let yarn_surface = LayeredSurface::new(YARN_SIZE)?;
    let snake_surface = LayeredSurface::new(SNAKE_SIZE)?;
    let pixmap = Pixmap::new(OVERLAY_SIZE as u32, OVERLAY_SIZE as u32)
        .ok_or("failed to allocate overlay pixmap")?;
    let yarn_pixmap = Pixmap::new(YARN_SIZE as u32, YARN_SIZE as u32)
        .ok_or("failed to allocate yarn pixmap")?;
    let snake_pixmap = Pixmap::new(SNAKE_SIZE as u32, SNAKE_SIZE as u32)
        .ok_or("failed to allocate snake pixmap")?;
    let hook = MouseHook::install()?;
    let init_grey_dot = i18n::load_grey_dot_mode();
    let mut cursor_mgr = CursorManager::new();
    if init_grey_dot {
        cursor_mgr.apply_grey_dot();
    }

    let (wl, wt, ww, wh) = query_work_area();
    let mut pt = POINT { x: 400, y: 400 };
    unsafe {
        GetCursorPos(&mut pt);
    }
    let tray_icon = create_tray_icon(&initial_spec, init_style);

    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = tray_hwnd;
        nid.uID = TRAY_UID;
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = tray_icon;
        copy_wide_fixed(
            &mut nid.szTip,
            if init_grey_dot {
                i18n::strings(init_lang).tip_running_dot
            } else {
                i18n::strings(init_lang).tip_running_system
            },
        );
        Shell_NotifyIconW(NIM_ADD, &nid);

        RegisterHotKey(tray_hwnd, HOTKEY_RESTORE, MOD_CONTROL | MOD_ALT, b'R' as u32);
        RegisterHotKey(tray_hwnd, HOTKEY_TOGGLE, MOD_CONTROL | MOD_ALT, b'C' as u32);
        RegisterHotKey(tray_hwnd, HOTKEY_BALL_MODE, MOD_CONTROL | MOD_ALT, b'B' as u32);
        SetTimer(tray_hwnd, TIMER_ID, TIMER_MS, None);
        ShowWindow(hwnd, SW_SHOWNA);
        ShowWindow(yarn_hwnd, SW_SHOWNA);
        if initial_pet.is_dog() {
            ShowWindow(snake_hwnd, SW_SHOWNA);
        }
    }

    let init_scale = i18n::load_scale();
    let init_sound = i18n::load_sound();
    let mut init_ctrl = PetController::new(pt.x as f32, pt.y as f32, init_scale);
    init_ctrl.set_work_area(wl, wt, ww, wh);
    init_ctrl.set_screen_bounds(query_monitor_bounds_for_point(pt.x, pt.y));
    init_ctrl.set_pet(initial_pet);
    init_ctrl.set_snake_enabled(initial_pet.is_dog());
    let mut init_yarn = YarnBall::new(wl, wt, ww, wh, init_scale);
    init_yarn.set_kind(initial_spec.resolved_toy());
    let init_snake = SnakeToy::new(wl, wt, ww, wh, init_scale);
    let init_audio = AudioEngine::new();
    init_audio.set_enabled(init_sound);

    let mut init_renderer = RigRenderer::new();
    init_renderer.set_style(init_style);
    let icon_scanner = desktop::DesktopIconScanner::new();
    let prev_vol_keys = unsafe {
        [
            (GetAsyncKeyState(VK_VOLUME_UP as i32) as u16 & 0x8000) != 0,
            (GetAsyncKeyState(VK_VOLUME_DOWN as i32) as u16 & 0x8000) != 0,
            (GetAsyncKeyState(VK_VOLUME_MUTE as i32) as u16 & 0x8000) != 0,
        ]
    };

    STATE.with(|cell| {
        *cell.borrow_mut() = Some(AppState {
            tray_hwnd,
            hwnd,
            yarn_hwnd,
            snake_hwnd,
            surface,
            yarn_surface,
            snake_surface,
            pixmap,
            yarn_pixmap,
            snake_pixmap,
            renderer: init_renderer,
            controller: init_ctrl,
            yarn: init_yarn,
            snake: init_snake,
            yarn_press: None,
            snake_grabbed: false,
            snake_drag_hist: VecDeque::with_capacity(20),
            drag_hist: VecDeque::with_capacity(16),
            yarn_under_paw: false,
            yarn_in_front: false,
            snake_in_front: false,
            menu_open: false,
            audio: init_audio,
            hook,
            cursor_mgr,
            tray_icon,
            enabled: true,
            grey_dot_mode: init_grey_dot,
            sound_enabled: init_sound,
            yarn_enabled: true,
            snake_enabled: initial_pet.is_dog(),
            ball_play_mode: false,
            icon_interact_enabled: true,
            lang: init_lang,
            icon_scan_timer: 1.5,
            icon_scanner,
            prev_vol_keys,
            pet: initial_pet,
            spec: initial_spec,
            style: init_style,
            scale: init_scale,
            debug_bones: false,
            last_tick: Instant::now(),
            topmost_counter: 0,
            event_buf: Vec::with_capacity(64),
        });
    });

    STATE.with(|cell| {
        if let Some(st) = cell.borrow_mut().as_mut() {
            st.tick();
        }
    });

    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    restore_system_cursors();
    Ok(())
}
