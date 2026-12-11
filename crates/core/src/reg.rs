//! Registry access with exact snapshots, so every change can be put back byte for byte.
//!
//! The elevated worker may run as a different account (an admin typing their password over a standard
//! user's session). It is told the interactive user's SID, and from then on `Hive::Cu` means
//! `HKEY_USERS\<sid>` (and `HKEY_USERS\<sid>_Classes` for `Software\Classes`), never the worker's own HKCU.

use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::io;
use std::sync::OnceLock;
use winreg::enums::*;
use winreg::{RegKey, RegValue};

static USER_SID: OnceLock<String> = OnceLock::new();

/// Called once by the elevated worker, before any registry access.
pub fn redirect_current_user(sid: &str) {
    let _ = USER_SID.set(sid.to_string());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub enum Hive {
    /// HKEY_LOCAL_MACHINE
    Lm,
    /// HKEY_CURRENT_USER (of the interactive user, see module docs)
    Cu,
}

impl Hive {
    pub fn label(self) -> &'static str {
        match self {
            Hive::Lm => "HKLM",
            Hive::Cu => "HKCU",
        }
    }
}

fn root(hive: Hive, path: &str) -> (RegKey, String) {
    match hive {
        Hive::Lm => (RegKey::predef(HKEY_LOCAL_MACHINE), path.to_string()),
        Hive::Cu => match USER_SID.get() {
            None => (RegKey::predef(HKEY_CURRENT_USER), path.to_string()),
            Some(sid) => {
                let lower = path.to_ascii_lowercase();
                let p = if lower.starts_with("software\\classes\\") {
                    format!("{sid}_Classes\\{}", &path["software\\classes\\".len()..])
                } else if lower == "software\\classes" {
                    format!("{sid}_Classes")
                } else {
                    format!("{sid}\\{path}")
                };
                (RegKey::predef(HKEY_USERS), p)
            }
        },
    }
}

/// Opens a key for reading. `wow32` reads the 32-bit view (for `Wow6432Node`-style keys of 32-bit programs).
pub fn open(hive: Hive, path: &str) -> io::Result<RegKey> {
    let (r, p) = root(hive, path);
    r.open_subkey_with_flags(p, KEY_READ | KEY_WOW64_64KEY)
}

pub fn open_write(hive: Hive, path: &str) -> io::Result<RegKey> {
    let (r, p) = root(hive, path);
    r.open_subkey_with_flags(p, KEY_READ | KEY_WRITE | KEY_WOW64_64KEY)
}

pub fn create(hive: Hive, path: &str) -> io::Result<RegKey> {
    let (r, p) = root(hive, path);
    r.create_subkey_with_flags(p, KEY_READ | KEY_WRITE | KEY_WOW64_64KEY).map(|(k, _)| k)
}

pub fn key_exists(hive: Hive, path: &str) -> bool {
    open(hive, path).is_ok()
}

/// A value exactly as it was: type and raw bytes, or absent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raw {
    pub vtype: u32,
    pub bytes: Vec<u8>,
}

impl Raw {
    pub fn dword(v: u32) -> Raw {
        Raw { vtype: REG_DWORD as u32, bytes: v.to_le_bytes().to_vec() }
    }
    pub fn sz(s: &str) -> Raw {
        let mut bytes: Vec<u8> = s.encode_utf16().chain(std::iter::once(0)).flat_map(|u| u.to_le_bytes()).collect();
        if bytes.is_empty() {
            bytes = vec![0, 0];
        }
        Raw { vtype: REG_SZ as u32, bytes }
    }
    pub fn as_dword(&self) -> Option<u32> {
        if (self.vtype == REG_DWORD as u32 || self.vtype == REG_BINARY as u32) && self.bytes.len() >= 4 {
            Some(u32::from_le_bytes([self.bytes[0], self.bytes[1], self.bytes[2], self.bytes[3]]))
        } else if self.vtype == REG_QWORD as u32 && self.bytes.len() >= 8 {
            Some(u64::from_le_bytes(self.bytes[..8].try_into().unwrap()) as u32)
        } else {
            None
        }
    }
    pub fn as_string(&self) -> Option<String> {
        if self.vtype == REG_SZ as u32 || self.vtype == REG_EXPAND_SZ as u32 {
            let u: Vec<u16> = self.bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let end = u.iter().position(|&c| c == 0).unwrap_or(u.len());
            Some(String::from_utf16_lossy(&u[..end]))
        } else {
            None
        }
    }
    pub fn is_expand(&self) -> bool {
        self.vtype == REG_EXPAND_SZ as u32
    }
}

fn to_regtype(v: u32) -> RegType {
    match v {
        0 => REG_NONE,
        1 => REG_SZ,
        2 => REG_EXPAND_SZ,
        3 => REG_BINARY,
        4 => REG_DWORD,
        5 => REG_DWORD_BIG_ENDIAN,
        6 => REG_LINK,
        7 => REG_MULTI_SZ,
        8 => REG_RESOURCE_LIST,
        9 => REG_FULL_RESOURCE_DESCRIPTOR,
        10 => REG_RESOURCE_REQUIREMENTS_LIST,
        11 => REG_QWORD,
        _ => REG_BINARY,
    }
}

pub fn read(hive: Hive, path: &str, name: &str) -> Option<Raw> {
    let k = open(hive, path).ok()?;
    let v = k.get_raw_value(name).ok()?;
    Some(Raw { vtype: v.vtype as u32, bytes: v.bytes.into_owned() })
}

pub fn read_dword(hive: Hive, path: &str, name: &str) -> Option<u32> {
    read(hive, path, name).and_then(|r| r.as_dword())
}

pub fn read_string(hive: Hive, path: &str, name: &str) -> Option<String> {
    read(hive, path, name).and_then(|r| r.as_string())
}

/// Places the Afinador never writes to, whatever asks it to: the browser policies and the network/DNS settings
/// that protection, parental-control and "managed by your organization" tools own and rely on. Checked on every
/// write and delete.
const PROTECTED: [&str; 6] = [
    "software\\policies\\bravesoftware",
    "software\\policies\\microsoft\\edge",
    "software\\policies\\google\\chrome",
    "software\\policies\\chromium",
    "system\\currentcontrolset\\services\\tcpip",
    "system\\currentcontrolset\\services\\dnscache",
];

pub fn is_protected(path: &str) -> bool {
    let l = path.to_ascii_lowercase();
    let l = l.trim_start_matches('\\');
    PROTECTED.iter().any(|p| l.starts_with(p))
}

fn guard(path: &str) -> io::Result<()> {
    if is_protected(path) {
        Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("the Afinador never changes {path}")))
    } else {
        Ok(())
    }
}

pub fn write(hive: Hive, path: &str, name: &str, raw: &Raw) -> io::Result<()> {
    guard(path)?;
    let k = create(hive, path)?;
    k.set_raw_value(name, &RegValue { bytes: Cow::Owned(raw.bytes.clone()), vtype: to_regtype(raw.vtype) })
}

pub fn delete(hive: Hive, path: &str, name: &str) -> io::Result<()> {
    guard(path)?;
    match open_write(hive, path) {
        Ok(k) => match k.delete_value(name) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Puts a value back to what a snapshot said: written when it existed, deleted when it did not.
pub fn restore(hive: Hive, path: &str, name: &str, before: &Option<Raw>) -> io::Result<()> {
    match before {
        Some(raw) => write(hive, path, name, raw),
        None => delete(hive, path, name),
    }
}

pub fn value_names(hive: Hive, path: &str) -> Vec<String> {
    match open(hive, path) {
        Ok(k) => k.enum_values().filter_map(|r| r.ok()).map(|(n, _)| n).collect(),
        Err(_) => vec![],
    }
}

pub fn values(hive: Hive, path: &str) -> Vec<(String, Raw)> {
    match open(hive, path) {
        Ok(k) => k
            .enum_values()
            .filter_map(|r| r.ok())
            .map(|(n, v)| (n, Raw { vtype: v.vtype as u32, bytes: v.bytes.into_owned() }))
            .collect(),
        Err(_) => vec![],
    }
}

pub fn subkeys(hive: Hive, path: &str) -> Vec<String> {
    match open(hive, path) {
        Ok(k) => k.enum_keys().filter_map(|r| r.ok()).collect(),
        Err(_) => vec![],
    }
}

/// Values of a key in the 32-bit registry view (HKLM\Software\Wow6432Node seen through redirection).
pub fn values_32(path: &str) -> Vec<(String, Raw)> {
    match RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(path, KEY_READ | KEY_WOW64_32KEY) {
        Ok(k) => k
            .enum_values()
            .filter_map(|r| r.ok())
            .map(|(n, v)| (n, Raw { vtype: v.vtype as u32, bytes: v.bytes.into_owned() }))
            .collect(),
        Err(_) => vec![],
    }
}

pub fn delete_key_tree(hive: Hive, parent: &str, name: &str) -> io::Result<()> {
    guard(&format!("{parent}\\{name}"))?;
    match open_write(hive, parent) {
        Ok(k) => match k.delete_subkey_all(name) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_roundtrip() {
        assert_eq!(Raw::dword(7).as_dword(), Some(7));
        assert_eq!(Raw::sz("abc").as_string().as_deref(), Some("abc"));
    }

    #[test]
    fn write_restore_in_scratch_key() {
        let path = "Software\\AfinadorTest\\reg";
        let _ = delete_key_tree(Hive::Cu, "Software", "AfinadorTest");
        assert!(read(Hive::Cu, path, "x").is_none());
        write(Hive::Cu, path, "x", &Raw::dword(1)).unwrap();
        assert_eq!(read_dword(Hive::Cu, path, "x"), Some(1));
        restore(Hive::Cu, path, "x", &None).unwrap();
        assert!(read(Hive::Cu, path, "x").is_none());
        delete_key_tree(Hive::Cu, "Software", "AfinadorTest").unwrap();
    }

    #[test]
    fn protected_paths_refuse() {
        assert!(write(Hive::Cu, "Software\\Policies\\Microsoft\\Edge", "X", &Raw::dword(0)).is_err());
        assert!(delete(Hive::Lm, "SOFTWARE\\Policies\\BraveSoftware\\Brave", "X").is_err());
        assert!(is_protected("SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters"));
        assert!(!is_protected("Software\\Policies\\Microsoft\\Windows\\CloudContent"));
    }
}
