//! Small things that go through the Windows shell: opening links and folders, admin check, starting itself as
//! admin.

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, WAIT_OBJECT_0};
use windows::Win32::Security::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub fn open(target: &str) -> Result<(), String> {
    unsafe {
        let r = ShellExecuteW(Some(HWND::default()), &HSTRING::from("open"), &HSTRING::from(target), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
        if r.0 as isize > 32 {
            Ok(())
        } else {
            Err(format!("ShellExecute {}", r.0 as isize))
        }
    }
}

pub fn is_admin() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut el = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(token, TokenElevation, Some(&mut el as *mut _ as *mut _), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut len).is_ok();
        let _ = CloseHandle(token);
        ok && el.TokenIsElevated != 0
    }
}

/// SID of the user running this process, as text (S-1-5-21-...).
pub fn current_sid() -> String {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return String::new();
        }
        let mut len = 0u32;
        let _ = GetTokenInformation(token, TokenUser, None, 0, &mut len);
        let mut buf = vec![0u8; len as usize];
        let mut out = String::new();
        if GetTokenInformation(token, TokenUser, Some(buf.as_mut_ptr() as *mut _), len, &mut len).is_ok() {
            let tu = &*(buf.as_ptr() as *const TOKEN_USER);
            let mut s = windows::core::PWSTR::null();
            if windows::Win32::Security::Authorization::ConvertSidToStringSidW(tu.User.Sid, &mut s).is_ok() {
                out = s.to_string().unwrap_or_default();
                let _ = windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(s.0 as _)));
            }
        }
        let _ = CloseHandle(token);
        out
    }
}

/// Starts `exe args` elevated (the UAC prompt) and waits for it. Returns its exit code, or Err when the person
/// said no to the prompt.
pub fn run_elevated_and_wait(exe: &str, args: &str) -> Result<u32, String> {
    unsafe {
        let verb = HSTRING::from("runas");
        let file = HSTRING::from(exe);
        let params = HSTRING::from(args);
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NO_CONSOLE,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(params.as_ptr()),
            nShow: 0,
            ..Default::default()
        };
        ShellExecuteExW(&mut info).map_err(|e| {
            // 1223: the person cancelled the UAC prompt
            if e.code().0 as u32 == 0x8007_04C7 {
                "cancelled".to_string()
            } else {
                e.message()
            }
        })?;
        if info.hProcess.is_invalid() {
            return Err("no process".into());
        }
        let w = WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 0u32;
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        if w != WAIT_OBJECT_0 {
            return Err("wait failed".into());
        }
        Ok(code)
    }
}

/// Shows a file selected in Explorer.
pub fn reveal(path: &str) -> Result<(), String> {
    let exe = crate::fileinfo::expand_env("%SystemRoot%\\explorer.exe");
    std::process::Command::new(exe).arg(format!("/select,{path}")).spawn().map(|_| ()).map_err(|e| e.to_string())
}
