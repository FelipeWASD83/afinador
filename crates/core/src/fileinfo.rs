//! What a program file says about itself: publisher and product name (the version resource, the same place the
//! Task Manager reads "Publisher" from), its icon, and where a command line points.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn expand_env(s: &str) -> String {
    if !s.contains('%') {
        return s.to_string();
    }
    unsafe {
        let src = HSTRING::from(s);
        let n = ExpandEnvironmentStringsW(&src, None);
        if n == 0 {
            return s.to_string();
        }
        let mut buf = vec![0u16; n as usize];
        let got = ExpandEnvironmentStringsW(&src, Some(&mut buf));
        if got == 0 {
            return s.to_string();
        }
        String::from_utf16_lossy(&buf[..(got as usize).saturating_sub(1)])
    }
}

/// Programs that only run something else: the real identity is in their arguments.
const HOSTS: [&str; 9] =
    ["rundll32.exe", "cmd.exe", "wscript.exe", "cscript.exe", "powershell.exe", "pwsh.exe", "mshta.exe", "conhost.exe", "explorer.exe"];

/// Interpreters: the program is the script they run, not the interpreter.
pub const SCRIPT_HOSTS: [&str; 12] = [
    "python.exe", "pythonw.exe", "py.exe", "pyw.exe", "node.exe", "java.exe", "javaw.exe", "wscript.exe", "cscript.exe",
    "powershell.exe", "pwsh.exe", "mshta.exe",
];

pub fn is_script_host(path_or_name: &str) -> bool {
    let n = Path::new(path_or_name).file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    SCRIPT_HOSTS.contains(&n.as_str())
}

/// The script an interpreter command line runs: the first argument that is an existing file (after `-jar`,
/// `-File` and the like), skipping switches. `None` for `-m module`, `-c code` or nothing found.
pub fn script_of(cmd: &str) -> Option<String> {
    let (_, args) = split_command(cmd);
    let mut rest = args.trim().to_string();
    for _ in 0..12 {
        if rest.is_empty() {
            return None;
        }
        let (tok, tail) = split_command(&rest);
        let low = tok.to_ascii_lowercase();
        if low == "-m" || low == "-c" || low == "-command" || low == "-encodedcommand" {
            return None;
        }
        if !tok.starts_with('-') && !tok.starts_with('/') {
            let p = expand_env(&tok);
            if Path::new(&p).is_file() {
                return Some(p);
            }
            return None;
        }
        rest = tail.trim().to_string();
    }
    None
}

/// Splits a command line like the ones in Run keys into the program path and the rest. Unquoted paths with spaces
/// (`C:\Program Files\X\x.exe -a`) are resolved by trying each space as the end of the path.
pub fn split_command(cmd: &str) -> (String, String) {
    let c = expand_env(cmd.trim());
    if let Some(rest) = c.strip_prefix('"') {
        if let Some(end) = rest.find('"') {
            return (rest[..end].to_string(), rest[end + 1..].trim().to_string());
        }
        return (rest.to_string(), String::new());
    }
    let lower = c.to_ascii_lowercase();
    let mut idx = 0;
    while let Some(p) = lower[idx..].find(' ') {
        let cut = idx + p;
        let cand = &c[..cut];
        if Path::new(cand).is_file() || Path::new(&format!("{cand}.exe")).is_file() {
            return (cand.to_string(), c[cut + 1..].trim().to_string());
        }
        if lower[..cut].ends_with(".exe") {
            return (cand.to_string(), c[cut + 1..].trim().to_string());
        }
        idx = cut + 1;
    }
    (c.clone(), String::new())
}

/// The file that identifies a startup entry: the program, or for `rundll32 x.dll,Entry` and scripts, the dll or
/// script. Relative names are looked up in System32.
pub fn target_of(cmd: &str) -> String {
    let (exe, args) = split_command(cmd);
    let name = Path::new(&exe).file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let mut path = exe.clone();
    if SCRIPT_HOSTS.contains(&name.as_str()) {
        if let Some(sc) = script_of(cmd) {
            return sc;
        }
    }
    if HOSTS.contains(&name.as_str()) && !args.is_empty() {
        let a = args.trim_start_matches("/c ").trim_start_matches("/C ").trim();
        let (inner, _) = split_command(a);
        let inner = inner.split(',').next().unwrap_or("").trim().to_string();
        if !inner.is_empty() && !inner.starts_with('-') && !inner.starts_with('/') {
            path = inner;
        }
    }
    if !path.contains('\\') && !path.is_empty() {
        let sys = expand_env("%SystemRoot%\\System32\\");
        let cand = format!("{sys}{path}");
        if Path::new(&cand).exists() {
            return cand;
        }
    }
    path
}

#[derive(Clone, Debug, Default)]
pub struct VersionInfo {
    pub company: String,
    pub product: String,
    pub description: String,
}

static VCACHE: Mutex<Option<HashMap<String, VersionInfo>>> = Mutex::new(None);

pub fn version_info(path: &str) -> VersionInfo {
    let key = path.to_ascii_lowercase();
    if let Some(v) = VCACHE.lock().unwrap().as_ref().and_then(|m| m.get(&key)) {
        return v.clone();
    }
    let v = read_version(path).unwrap_or_default();
    VCACHE.lock().unwrap().get_or_insert_with(HashMap::new).insert(key, v.clone());
    v
}

fn read_version(path: &str) -> Option<VersionInfo> {
    unsafe {
        let p = HSTRING::from(path);
        let size = GetFileVersionInfoSizeW(&p, None);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        GetFileVersionInfoW(&p, None, size, buf.as_mut_ptr() as *mut _).ok()?;
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let mut langs: Vec<(u16, u16)> = vec![];
        if VerQueryValueW(buf.as_ptr() as *const _, &HSTRING::from("\\VarFileInfo\\Translation"), &mut ptr, &mut len).as_bool()
            && len >= 4
        {
            let n = len as usize / 4;
            let arr = std::slice::from_raw_parts(ptr as *const u16, n * 2);
            for i in 0..n {
                langs.push((arr[i * 2], arr[i * 2 + 1]));
            }
        }
        langs.push((0x0409, 0x04b0));
        langs.push((0x0409, 0x04e4));
        langs.push((0x0416, 0x04b0));
        let get = |field: &str| -> String {
            for (l, c) in &langs {
                let q = format!("\\StringFileInfo\\{l:04x}{c:04x}\\{field}");
                let mut p2: *mut core::ffi::c_void = std::ptr::null_mut();
                let mut l2 = 0u32;
                if VerQueryValueW(buf.as_ptr() as *const _, &HSTRING::from(q), &mut p2, &mut l2).as_bool() && l2 > 1 {
                    let s = std::slice::from_raw_parts(p2 as *const u16, l2 as usize);
                    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
                    let txt = String::from_utf16_lossy(&s[..end]).trim().to_string();
                    if !txt.is_empty() {
                        return txt;
                    }
                }
            }
            String::new()
        };
        Some(VersionInfo { company: get("CompanyName"), product: get("ProductName"), description: get("FileDescription") })
    }
}

/// The icon of a file as straight RGBA, `size` x `size`. None when the file has no icon.
pub fn icon_rgba(path: &str, size: i32) -> Option<Vec<u8>> {
    let mut name = [0u16; 260];
    let w: Vec<u16> = path.encode_utf16().collect();
    if w.len() >= 260 {
        return None;
    }
    name[..w.len()].copy_from_slice(&w);
    unsafe {
        let mut icons = [HICON::default(); 1];
        let mut id = 0u32;
        let n = PrivateExtractIconsW(&name, 0, size, size, Some(&mut icons), Some(&mut id), 0);
        if n == 0 || n == u32::MAX || icons[0].is_invalid() {
            return None;
        }
        let out = hicon_to_rgba(icons[0], size);
        let _ = DestroyIcon(icons[0]);
        out
    }
}

unsafe fn hicon_to_rgba(icon: HICON, size: i32) -> Option<Vec<u8>> {
    let mut info = ICONINFO::default();
    GetIconInfo(icon, &mut info).ok()?;
    let dc = CreateCompatibleDC(None);
    let mut bmi = BITMAPINFO::default();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = size;
    bmi.bmiHeader.biHeight = -size;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB.0;
    let mut px = vec![0u8; (size * size * 4) as usize];
    let got = GetDIBits(dc, info.hbmColor, 0, size as u32, Some(px.as_mut_ptr() as *mut _), &mut bmi, DIB_RGB_COLORS);
    let has_alpha = px.chunks_exact(4).any(|p| p[3] != 0);
    if !has_alpha && got > 0 {
        // old icons: transparency is in the mask bitmap
        let mut mask = vec![0u8; (size * size * 4) as usize];
        let mut bmi2 = bmi;
        GetDIBits(dc, info.hbmMask, 0, size as u32, Some(mask.as_mut_ptr() as *mut _), &mut bmi2, DIB_RGB_COLORS);
        for (p, m) in px.chunks_exact_mut(4).zip(mask.chunks_exact(4)) {
            p[3] = if m[0] == 0 { 255 } else { 0 };
        }
    }
    let _ = DeleteDC(dc);
    let _ = DeleteObject(info.hbmColor.into());
    let _ = DeleteObject(info.hbmMask.into());
    if got == 0 {
        return None;
    }
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2); // BGRA -> RGBA
    }
    Some(px)
}

/// `\Device\HarddiskVolume3\x` -> `C:\x`
pub fn nt_to_dos(nt: &str) -> String {
    static MAP: Mutex<Option<Vec<(String, String)>>> = Mutex::new(None);
    let mut g = MAP.lock().unwrap();
    let map = g.get_or_insert_with(|| {
        let mut v = vec![];
        for l in b'A'..=b'Z' {
            let drive = format!("{}:", l as char);
            let mut buf = [0u16; 512];
            let n = unsafe { QueryDosDeviceW(&HSTRING::from(drive.as_str()), Some(&mut buf)) };
            if n > 0 {
                let end = buf.iter().position(|&c| c == 0).unwrap_or(0);
                v.push((String::from_utf16_lossy(&buf[..end]), drive));
            }
        }
        v
    });
    for (dev, drive) in map.iter() {
        if nt.len() > dev.len() && nt[..dev.len()].eq_ignore_ascii_case(dev) && nt.as_bytes()[dev.len()] == b'\\' {
            return format!("{drive}{}", &nt[dev.len()..]);
        }
    }
    nt.to_string()
}

pub fn pcwstr(s: &HSTRING) -> PCWSTR {
    PCWSTR(s.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split() {
        assert_eq!(split_command("\"C:\\a b\\x.exe\" -s"), ("C:\\a b\\x.exe".into(), "-s".into()));
        let (p, a) = split_command("C:\\Windows\\System32\\notepad.exe /x");
        assert!(p.to_ascii_lowercase().ends_with("notepad.exe"));
        assert_eq!(a, "/x");
        assert!(target_of("rundll32.exe C:\\Foo\\bar.dll,Start").ends_with("bar.dll"));
    }

    #[test]
    fn notepad_info() {
        let v = version_info(&expand_env("%SystemRoot%\\System32\\notepad.exe"));
        assert!(!v.company.is_empty() || !std::path::Path::new(&expand_env("%SystemRoot%\\System32\\notepad.exe")).exists());
        let i = icon_rgba(&expand_env("%SystemRoot%\\explorer.exe"), 32);
        assert!(i.is_some());
    }
}
