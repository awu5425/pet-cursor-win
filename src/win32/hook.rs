use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, SetWindowsHookExW, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT,
    MSLLHOOKSTRUCT, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONDOWN, WM_SYSKEYDOWN,
};

use crate::controller::{MouseButton, MouseEvent};

static EVENT_QUEUE: OnceLock<Mutex<VecDeque<MouseEvent>>> = OnceLock::new();

fn queue() -> &'static Mutex<VecDeque<MouseEvent>> {
    EVENT_QUEUE.get_or_init(|| Mutex::new(VecDeque::with_capacity(128)))
}

unsafe extern "system" fn low_level_mouse_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && lparam != 0 {
        let info = &*(lparam as *const MSLLHOOKSTRUCT);
        let msg = wparam as u32;
        let ev = match msg {
            WM_MOUSEMOVE => Some(MouseEvent::Move(info.pt.x, info.pt.y)),
            WM_LBUTTONDOWN => Some(MouseEvent::Down(MouseButton::Left)),
            WM_LBUTTONUP => Some(MouseEvent::Up(MouseButton::Left)),
            WM_RBUTTONDOWN => Some(MouseEvent::Down(MouseButton::Right)),
            WM_MBUTTONDOWN => Some(MouseEvent::Down(MouseButton::Middle)),
            WM_MOUSEWHEEL => {
                let delta = ((info.mouseData >> 16) as i16) as i32;
                Some(MouseEvent::Wheel(delta))
            }
            _ => None,
        };
        if let Some(ev) = ev {
            // Never block Windows input pipeline if the UI thread holds the lock.
            if let Ok(mut q) = queue().try_lock() {
                if q.len() >= 256 {
                    q.pop_front();
                }
                q.push_back(ev);
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

unsafe extern "system" fn low_level_keyboard_proc(
    code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if code >= 0 && lparam != 0 {
        let msg = wparam as u32;
        if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            let info = &*(lparam as *const KBDLLHOOKSTRUCT);
            let ev = match info.vkCode {
                v if v == VK_VOLUME_UP as u32 => Some(MouseEvent::Meow(1.0)),
                v if v == VK_VOLUME_DOWN as u32 || v == VK_VOLUME_MUTE as u32 => {
                    Some(MouseEvent::Meow(0.0))
                }
                _ => None,
            };
            if let Some(ev) = ev {
                if let Ok(mut q) = queue().try_lock() {
                    if q.len() >= 256 {
                        q.pop_front();
                    }
                    q.push_back(ev);
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

pub struct MouseHook {
    mouse_handle: HHOOK,
    kbd_handle: HHOOK,
}

impl MouseHook {
    pub fn install() -> Result<Self, &'static str> {
        let (mouse_handle, kbd_handle) = unsafe {
            let hmod = GetModuleHandleW(std::ptr::null());
            let mh = SetWindowsHookExW(WH_MOUSE_LL, Some(low_level_mouse_proc), hmod, 0);
            let kh = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), hmod, 0);
            (mh, kh)
        };
        if mouse_handle.is_null() {
            if !kbd_handle.is_null() {
                unsafe {
                    UnhookWindowsHookEx(kbd_handle);
                }
            }
            return Err("SetWindowsHookExW(WH_MOUSE_LL) failed");
        }
        Ok(Self {
            mouse_handle,
            kbd_handle,
        })
    }

    pub fn drain(&self, out: &mut Vec<MouseEvent>) {
        if let Ok(mut q) = queue().lock() {
            out.extend(q.drain(..));
        }
    }
}

impl Drop for MouseHook {
    fn drop(&mut self) {
        unsafe {
            if !self.mouse_handle.is_null() {
                UnhookWindowsHookEx(self.mouse_handle);
            }
            if !self.kbd_handle.is_null() {
                UnhookWindowsHookEx(self.kbd_handle);
            }
        }
    }
}
