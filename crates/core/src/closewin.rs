//! Asking a program's windows to close (the polite way, before ending the process).

use std::collections::HashSet;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn ask_close(pids: &[u32]) {
    let set: HashSet<u32> = pids.iter().copied().collect();
    let mut hwnds: Vec<HWND> = vec![];
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let v = &mut *(l.0 as *mut Vec<HWND>);
        v.push(h);
        true.into()
    }
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut hwnds as *mut _ as isize));
        for h in hwnds {
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if set.contains(&pid) {
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
}
