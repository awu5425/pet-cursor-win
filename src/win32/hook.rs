use std::collections::VecDeque;
use std::ptr::null_mut;
use std::sync::{mpsc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};

use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, PeekMessageW, PostThreadMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, HHOOK, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_MOUSE_LL, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONDOWN,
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
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

/// Runs `WH_MOUSE_LL` on a dedicated lightweight message-pump thread so UI rendering
/// or shell queries can never stall Windows pointer delivery.
pub struct MouseHook {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
}

impl MouseHook {
    pub fn install() -> Result<Self, &'static str> {
        if let Ok(mut q) = queue().lock() {
            q.clear();
        }
        let (tx, rx) = mpsc::sync_channel::<Result<u32, &'static str>>(1);
        let handle = thread::Builder::new()
            .name("pet-mouse-hook".to_string())
            .spawn(move || unsafe {
                // Force creation of this thread's message queue before publishing thread_id.
                let mut msg: MSG = std::mem::zeroed();
                PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE);

                let tid = GetCurrentThreadId();
                let hmod = GetModuleHandleW(null_mut());
                let mh: HHOOK = SetWindowsHookExW(WH_MOUSE_LL, Some(low_level_mouse_proc), hmod, 0);
                if mh.is_null() {
                    let _ = tx.send(Err("SetWindowsHookExW(WH_MOUSE_LL) failed"));
                    return;
                }
                let _ = tx.send(Ok(tid));

                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {}
                UnhookWindowsHookEx(mh);
            })
            .map_err(|_| "failed to spawn pet-mouse-hook thread")?;

        match rx.recv() {
            Ok(Ok(thread_id)) => Ok(Self {
                thread_id,
                thread: Some(handle),
            }),
            Ok(Err(err)) => {
                let _ = handle.join();
                Err(err)
            }
            Err(_) => {
                let _ = handle.join();
                Err("mouse hook thread exited unexpectedly")
            }
        }
    }

    pub fn drain(&self, out: &mut Vec<MouseEvent>) {
        if let Ok(mut q) = queue().try_lock() {
            out.extend(q.drain(..));
        }
    }
}

impl Drop for MouseHook {
    fn drop(&mut self) {
        if self.thread_id != 0 {
            unsafe {
                PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
            }
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn dedicated_mouse_hook_thread_installs_and_drops_cleanly() {
        let hook = MouseHook::install().expect("install WH_MOUSE_LL on dedicated thread");
        let mut buf = Vec::new();
        hook.drain(&mut buf);
        let t0 = Instant::now();
        drop(hook);
        assert!(
            t0.elapsed().as_millis() < 500,
            "MouseHook::drop took too long: {:?}",
            t0.elapsed()
        );
    }
}
