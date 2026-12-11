//! Where a shortcut (.lnk) points.

use windows::core::{Interface, HSTRING};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;

/// (target, arguments)
pub fn resolve(path: &str) -> Option<(String, String)> {
    crate::tasks::com_init();
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let pf: IPersistFile = link.cast().ok()?;
        pf.Load(&HSTRING::from(path), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        link.GetPath(&mut buf, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        let end = buf.iter().position(|&c| c == 0).unwrap_or(0);
        let target = crate::fileinfo::expand_env(&String::from_utf16_lossy(&buf[..end]));
        let mut abuf = [0u16; 2048];
        let _ = link.GetArguments(&mut abuf);
        let aend = abuf.iter().position(|&c| c == 0).unwrap_or(0);
        Some((target, String::from_utf16_lossy(&abuf[..aend])))
    }
}
