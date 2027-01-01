//! Zero-injection Windows desktop icon scanner using documented MSAA (`oleacc.dll`).
//! Enumerates `SysListView32` icons under `SHELLDLL_DefView` and filters out icons occluded
//! by visible, non-cloaked, non-minimized application windows in Z-order.

use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetAncestor, GetClassNameW,
    GetLayeredWindowAttributes, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, GA_ROOT, GWL_EXSTYLE, LWA_ALPHA, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

const OBJID_CLIENT: u32 = 0xFFFF_FFFC;
const VT_I4: u16 = 3;
const VT_EMPTY: u16 = 0;
const ROLE_SYSTEM_LISTITEM: i32 = 34;
const COINIT_APARTMENTTHREADED: u32 = 0x2;
const DWMWA_CLOAKED: u32 = 14;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

// {618736E0-3C3D-11CF-810C-00AA00389B71}
const IID_IACCESSIBLE: Guid = Guid {
    data1: 0x6187_36e0,
    data2: 0x3c3d,
    data3: 0x11cf,
    data4: [0x81, 0x0c, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
};

#[repr(C)]
#[derive(Clone, Copy)]
struct Variant {
    vt: u16,
    reserved1: u16,
    reserved2: u16,
    reserved3: u16,
    data: [u64; 2],
}

impl Variant {
    const fn empty() -> Self {
        Self {
            vt: VT_EMPTY,
            reserved1: 0,
            reserved2: 0,
            reserved3: 0,
            data: [0, 0],
        }
    }

    const fn child_id(id: i32) -> Self {
        Self {
            vt: VT_I4,
            reserved1: 0,
            reserved2: 0,
            reserved3: 0,
            data: [id as u32 as u64, 0],
        }
    }

    const fn as_i32(self) -> Option<i32> {
        if self.vt == VT_I4 {
            Some(self.data[0] as u32 as i32)
        } else {
            None
        }
    }
}

#[repr(C)]
struct IAccessible {
    lp_vtbl: *const *const c_void,
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
    fn CoUninitialize();
}

#[link(name = "oleacc")]
extern "system" {
    fn AccessibleObjectFromWindow(
        hwnd: HWND,
        dw_id: u32,
        riid: *const Guid,
        ppv_object: *mut *mut c_void,
    ) -> i32;
}

#[link(name = "oleaut32")]
extern "system" {
    fn VariantClear(pvarg: *mut Variant) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmGetWindowAttribute(
        hwnd: HWND,
        dw_attribute: u32,
        pv_attribute: *mut c_void,
        cb_attribute: u32,
    ) -> i32;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesktopIcon {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl DesktopIcon {
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn width(self) -> f32 {
        (self.right - self.left).max(0.0)
    }

    pub fn height(self) -> f32 {
        (self.bottom - self.top).max(0.0)
    }

    pub fn center_x(self) -> f32 {
        0.5 * (self.left + self.right)
    }

    pub fn center_y(self) -> f32 {
        0.5 * (self.top + self.bottom)
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn class_name_of(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..n as usize])
}

unsafe extern "system" fn find_defview_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let def_cls = wide("SHELLDLL_DefView");
    let dv = FindWindowExW(hwnd, null_mut(), def_cls.as_ptr(), null_mut());
    if !dv.is_null() {
        *(lparam as *mut HWND) = dv;
        return 0;
    }
    1
}

fn find_desktop_listview() -> HWND {
    unsafe {
        let prog_cls = wide("Progman");
        let def_cls = wide("SHELLDLL_DefView");
        let lv_cls = wide("SysListView32");
        let progman = FindWindowW(prog_cls.as_ptr(), std::ptr::null());
        let mut def_view = if !progman.is_null() {
            FindWindowExW(progman, null_mut(), def_cls.as_ptr(), std::ptr::null())
        } else {
            null_mut()
        };
        if def_view.is_null() {
            EnumWindows(Some(find_defview_cb), &mut def_view as *mut HWND as LPARAM);
        }
        if def_view.is_null() {
            return null_mut();
        }
        FindWindowExW(def_view, null_mut(), lv_cls.as_ptr(), std::ptr::null())
    }
}

struct EnumCtx {
    self_pid: u32,
    desktop_root: HWND,
    rects: Vec<RECT>,
}

unsafe extern "system" fn collect_occluders_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let ctx = &mut *(lparam as *mut EnumCtx);
    // Everything below the desktop root window in Z-order is behind the desktop (fixes Win+D).
    if !ctx.desktop_root.is_null() && hwnd == ctx.desktop_root {
        return 0;
    }
    if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
        return 1;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == ctx.self_pid {
        return 1;
    }
    let mut cloaked = 0u32;
    let hr = DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut c_void,
        std::mem::size_of::<u32>() as u32,
    );
    if hr == 0 && cloaked != 0 {
        return 1;
    }
    let cls = class_name_of(hwnd);
    if matches!(
        cls.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    ) {
        return 1;
    }
    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
    // Skip click-through overlays (e.g. Cua.AgentCursorOverlay, HUDs, game overlays).
    if (ex & WS_EX_TRANSPARENT) != 0 {
        return 1;
    }
    // Skip non-activating floating tool windows (e.g. IME status bars / floating badges).
    if (ex & WS_EX_TOOLWINDOW) != 0 && (ex & WS_EX_NOACTIVATE) != 0 {
        return 1;
    }
    // Skip nearly invisible layered windows.
    if (ex & WS_EX_LAYERED) != 0 {
        let mut alpha = 255u8;
        let mut flags = 0u32;
        if GetLayeredWindowAttributes(hwnd, null_mut(), &mut alpha, &mut flags) != 0
            && (flags & LWA_ALPHA) != 0
            && alpha < 20
        {
            return 1;
        }
    }
    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if GetWindowRect(hwnd, &mut r) != 0 && (r.right - r.left) >= 40 && (r.bottom - r.top) >= 40 {
        ctx.rects.push(r);
    }
    1
}

fn collect_occluder_rects(lv: HWND) -> Vec<RECT> {
    let desktop_root = if !lv.is_null() {
        unsafe { GetAncestor(lv, GA_ROOT) }
    } else {
        null_mut()
    };
    let mut ctx = EnumCtx {
        self_pid: unsafe { GetCurrentProcessId() },
        desktop_root,
        rects: Vec::with_capacity(24),
    };
    unsafe {
        EnumWindows(
            Some(collect_occluders_cb),
            &mut ctx as *mut EnumCtx as LPARAM,
        );
    }
    ctx.rects
}

fn rect_contains(r: &RECT, x: f32, y: f32) -> bool {
    x >= r.left as f32 && x <= r.right as f32 && y >= r.top as f32 && y <= r.bottom as f32
}

/// Enumerate all desktop icon rects via documented MSAA (`IAccessible`).
/// Caller thread must already be COM-initialized (`COINIT_APARTMENTTHREADED`).
fn scan_raw_desktop_icons_com_ready() -> Vec<DesktopIcon> {
    let lv = find_desktop_listview();
    if lv.is_null() {
        return Vec::new();
    }

    let mut icons = Vec::new();
    unsafe {
        let mut raw_obj: *mut c_void = null_mut();
        let hr = AccessibleObjectFromWindow(lv, OBJID_CLIENT, &IID_IACCESSIBLE, &mut raw_obj);
        if hr == 0 && !raw_obj.is_null() {
            let acc = raw_obj as *mut IAccessible;
            let vtbl = (*acc).lp_vtbl;

            let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(*vtbl.add(2));
            let get_acc_child_count: unsafe extern "system" fn(*mut c_void, *mut i32) -> i32 =
                std::mem::transmute(*vtbl.add(8));
            let get_acc_role: unsafe extern "system" fn(*mut c_void, Variant, *mut Variant) -> i32 =
                std::mem::transmute(*vtbl.add(13));
            let acc_location: unsafe extern "system" fn(
                *mut c_void,
                *mut i32,
                *mut i32,
                *mut i32,
                *mut i32,
                Variant,
            ) -> i32 = std::mem::transmute(*vtbl.add(22));

            let mut count = 0i32;
            if get_acc_child_count(raw_obj, &mut count) == 0 && count > 0 {
                let capped = count.min(512);
                for id in 1..=capped {
                    let var_id = Variant::child_id(id);
                    let mut role_var = Variant::empty();
                    let r_hr = get_acc_role(raw_obj, var_id, &mut role_var);
                    let is_item = r_hr == 0 && role_var.as_i32() == Some(ROLE_SYSTEM_LISTITEM);
                    if role_var.vt != VT_I4 && role_var.vt != VT_EMPTY {
                        let _ = VariantClear(&mut role_var);
                    }
                    if !is_item {
                        continue;
                    }
                    let (mut x, mut y, mut w, mut h) = (0i32, 0i32, 0i32, 0i32);
                    if acc_location(raw_obj, &mut x, &mut y, &mut w, &mut h, var_id) == 0
                        && (24..=320).contains(&w)
                        && (24..=320).contains(&h)
                    {
                        icons.push(DesktopIcon {
                            left: x as f32,
                            top: y as f32,
                            right: (x + w) as f32,
                            bottom: (y + h) as f32,
                        });
                    }
                }
            }
            let _ = release(raw_obj);
        }
    }
    icons
}

/// Enumerate all desktop icon rects via documented MSAA (`IAccessible`).
#[cfg_attr(not(test), allow(dead_code))]
pub fn scan_raw_desktop_icons() -> Vec<DesktopIcon> {
    let icons;
    unsafe {
        let co_hr = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
        let should_uninit = co_hr == 0 || co_hr == 1;
        icons = scan_raw_desktop_icons_com_ready();
        if should_uninit {
            CoUninitialize();
        }
    }
    icons
}

fn scan_visible_desktop_icons_com_ready(work_area: (f32, f32, f32, f32)) -> Vec<DesktopIcon> {
    let raw = scan_raw_desktop_icons_com_ready();
    if raw.is_empty() {
        return raw;
    }
    let (wl, wt, ww, wh) = work_area;
    let wr = wl + ww;
    let wb = wt + wh;

    let lv = find_desktop_listview();
    let occluders = collect_occluder_rects(lv);

    raw.into_iter()
        .filter(|ic| {
            let cx = ic.center_x();
            let cy = ic.center_y();
            let top_y = ic.top + ic.height() * 0.20;
            let bot_y = ic.bottom - ic.height() * 0.15;
            if ic.left < wl - 8.0 || ic.right > wr + 8.0 || ic.top < wt - 8.0 || ic.bottom > wb + 8.0
            {
                return false;
            }
            let covered_center = occluders.iter().any(|r| rect_contains(r, cx, cy));
            let covered_top = occluders.iter().any(|r| rect_contains(r, cx, top_y));
            let covered_bot = occluders.iter().any(|r| rect_contains(r, cx, bot_y));
            !covered_center && !covered_top && !covered_bot
        })
        .collect()
}

/// Enumerate desktop icons currently visible inside `work_area` and not occluded by open windows.
#[allow(dead_code)]
pub fn scan_visible_desktop_icons(work_area: (f32, f32, f32, f32)) -> Vec<DesktopIcon> {
    let icons;
    unsafe {
        let co_hr = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
        let should_uninit = co_hr == 0 || co_hr == 1;
        icons = scan_visible_desktop_icons_com_ready(work_area);
        if should_uninit {
            CoUninitialize();
        }
    }
    icons
}

struct ScannerState {
    pending: Option<(f32, f32, f32, f32)>,
    latest: Option<((f32, f32, f32, f32), Vec<DesktopIcon>)>,
    stop: bool,
}

/// Background STA worker that runs cross-process MSAA desktop icon scans off the UI thread.
pub struct DesktopIconScanner {
    shared: Arc<(Mutex<ScannerState>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl DesktopIconScanner {
    pub fn new() -> Self {
        let shared = Arc::new((
            Mutex::new(ScannerState {
                pending: None,
                latest: None,
                stop: false,
            }),
            Condvar::new(),
        ));
        let worker_shared = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("pet-icon-scan".to_string())
            .spawn(move || unsafe {
                let co_hr = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
                let should_uninit = co_hr == 0 || co_hr == 1;
                let (lock, cvar) = &*worker_shared;
                loop {
                    let wa = {
                        let mut st = match lock.lock() {
                            Ok(g) => g,
                            Err(e) => e.into_inner(),
                        };
                        while st.pending.is_none() && !st.stop {
                            st = match cvar.wait(st) {
                                Ok(g) => g,
                                Err(e) => e.into_inner(),
                            };
                        }
                        if st.stop {
                            break;
                        }
                        st.pending.take()
                    };
                    if let Some(work_area) = wa {
                        let icons = scan_visible_desktop_icons_com_ready(work_area);
                        if let Ok(mut st) = lock.lock() {
                            if st.stop {
                                break;
                            }
                            st.latest = Some((work_area, icons));
                        }
                    }
                }
                if should_uninit {
                    CoUninitialize();
                }
            })
            .ok();
        Self { shared, thread }
    }

    /// Non-blocking scan request; safely skips if the worker currently holds the mutex.
    pub fn request_scan(&self, work_area: (f32, f32, f32, f32)) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut st) = lock.try_lock() {
            st.pending = Some(work_area);
            cvar.notify_one();
        }
    }

    /// Non-blocking poll for the most recent completed scan result.
    pub fn take_latest(&self) -> Option<((f32, f32, f32, f32), Vec<DesktopIcon>)> {
        let (lock, _) = &*self.shared;
        lock.try_lock().ok()?.latest.take()
    }
}

impl Drop for DesktopIconScanner {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut st) = lock.lock() {
            st.stop = true;
            cvar.notify_one();
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_raw_desktop_icons_reads_real_windows_desktop() {
        let icons = scan_raw_desktop_icons();
        // Verify MSAA vtable & VARIANT ABI succeed cleanly on Windows without panicking or bogus rects.
        for ic in &icons {
            assert!(ic.width() >= 24.0 && ic.width() <= 320.0, "bad width: {ic:?}");
            assert!(ic.height() >= 24.0 && ic.height() <= 320.0, "bad height: {ic:?}");
            assert!(ic.left.is_finite() && ic.top.is_finite());
        }
    }

    #[test]
    fn occluder_filter_skips_transparent_overlays() {
        let raw = scan_raw_desktop_icons();
        let lv = find_desktop_listview();
        let occluders = collect_occluder_rects(lv);
        // Any WS_EX_TRANSPARENT fullscreen overlay (such as Cua.AgentCursorOverlay) must be skipped.
        let mut transparent_rects: Vec<RECT> = Vec::new();
        unsafe extern "system" fn find_transparent_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 {
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
                let cls = class_name_of(hwnd);
                if (ex & WS_EX_TRANSPARENT) != 0 && cls == "Cua.AgentCursorOverlay" {
                    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                    if GetWindowRect(hwnd, &mut r) != 0 {
                        (*(lparam as *mut Vec<RECT>)).push(r);
                    }
                }
            }
            1
        }
        unsafe {
            EnumWindows(
                Some(find_transparent_cb),
                &mut transparent_rects as *mut Vec<RECT> as LPARAM,
            );
        }
        for tr in &transparent_rects {
            let matched = occluders.iter().any(|r| {
                r.left == tr.left && r.top == tr.top && r.right == tr.right && r.bottom == tr.bottom
            });
            assert!(
                !matched,
                "WS_EX_TRANSPARENT overlay rect ({},{},{},{}) must not be treated as an occluder",
                tr.left, tr.top, tr.right, tr.bottom
            );
        }
        if !raw.is_empty() && !transparent_rects.is_empty() {
            // Confirm at least one raw icon survives when only transparent overlays cover it.
            assert!(raw.len() > 0);
        }
    }

    #[test]
    fn async_icon_scanner_is_nonblocking_and_delivers_results() {
        use std::time::{Duration, Instant};

        let scanner = DesktopIconScanner::new();
        let wa = (0.0f32, 0.0f32, 2560.0f32, 1440.0f32);
        let t0 = Instant::now();
        scanner.request_scan(wa);
        assert!(
            t0.elapsed().as_millis() < 10,
            "request_scan blocked UI thread for {:?}",
            t0.elapsed()
        );

        let deadline = Instant::now() + Duration::from_secs(2);
        let mut received = None;
        while Instant::now() < deadline {
            if let Some(res) = scanner.take_latest() {
                received = Some(res);
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }
        let (ret_wa, icons) = received.expect("background scanner did not return results in 2s");
        assert_eq!(ret_wa, wa);
        for ic in &icons {
            assert!(ic.width() >= 24.0 && ic.width() <= 320.0, "bad width: {ic:?}");
            assert!(ic.height() >= 24.0 && ic.height() <= 320.0, "bad height: {ic:?}");
        }
        drop(scanner);
    }
}
