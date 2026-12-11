//! Items that a plain registry value cannot describe: they read the hardware, edit a string without losing what
//! else is in it, run an uninstaller or clean files.

use crate::model::{State, Txt};
use crate::reg::{self, Hive, Raw};
use crate::{paths, pkg, svc, tasks};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- installed packages (cached)

static PKG_CACHE: std::sync::Mutex<Option<(std::time::Instant, Vec<String>)>> = std::sync::Mutex::new(None);

/// Names of the Store packages installed for this user, cached for a few seconds (a full check asks for each app).
pub fn installed_names() -> Vec<String> {
    let mut g = PKG_CACHE.lock().unwrap();
    if let Some((t, v)) = g.as_ref() {
        if t.elapsed().as_secs() < 10 {
            return v.clone();
        }
    }
    let v: Vec<String> = pkg::installed("").into_iter().map(|p| p.name.to_ascii_lowercase()).collect();
    *g = Some((std::time::Instant::now(), v.clone()));
    v
}

pub fn forget_installed() {
    *PKG_CACHE.lock().unwrap() = None;
}

pub fn has_package(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    installed_names().iter().any(|x| *x == n)
}

// ---------------------------------------------------------------- hardware-accelerated GPU scheduling

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AdapterInfo {
    h_adapter: u32,
    luid_low: u32,
    luid_high: i32,
    num_sources: u32,
    precise: i32,
}

#[repr(C)]
struct EnumAdapters2 {
    num: u32,
    adapters: *mut AdapterInfo,
}

#[repr(C)]
struct QueryAdapterInfo {
    h_adapter: u32,
    kind: i32,
    data: *mut core::ffi::c_void,
    size: u32,
}

#[repr(C)]
struct CloseAdapter {
    h_adapter: u32,
}

#[link(name = "gdi32")]
extern "system" {
    fn D3DKMTEnumAdapters2(p: *mut EnumAdapters2) -> i32;
    fn D3DKMTQueryAdapterInfo(p: *const QueryAdapterInfo) -> i32;
    fn D3DKMTCloseAdapter(p: *const CloseAdapter) -> i32;
}

const KMTQAITYPE_WDDM_2_7_CAPS: i32 = 70;

#[derive(Clone, Debug, serde::Serialize)]
pub struct Gpu {
    pub name: String,
    pub luid: (u32, i32),
    pub dedicated_mb: u64,
    pub software: bool,
    /// (supported, enabled, enabled by default)
    pub hags: Option<(bool, bool, bool)>,
}

/// Every graphics adapter with its HAGS state, as the driver reports it (the registry value alone lies: on this PC
/// it is absent while HAGS is on).
pub fn gpus() -> Vec<Gpu> {
    use windows::Win32::Graphics::Dxgi::*;
    let mut out: Vec<Gpu> = vec![];
    unsafe {
        if let Ok(f) = CreateDXGIFactory1::<IDXGIFactory1>() {
            let mut i = 0;
            while let Ok(a) = f.EnumAdapters1(i) {
                i += 1;
                if let Ok(d) = a.GetDesc1() {
                    let name = String::from_utf16_lossy(&d.Description).trim_end_matches('\0').to_string();
                    let software = (d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0;
                    out.push(Gpu {
                        name,
                        luid: (d.AdapterLuid.LowPart, d.AdapterLuid.HighPart),
                        dedicated_mb: d.DedicatedVideoMemory as u64 / (1024 * 1024),
                        software,
                        hags: None,
                    });
                }
            }
        }
        let mut e = EnumAdapters2 { num: 0, adapters: std::ptr::null_mut() };
        if D3DKMTEnumAdapters2(&mut e) == 0 && e.num > 0 {
            let mut buf = vec![AdapterInfo::default(); e.num as usize];
            e.adapters = buf.as_mut_ptr();
            if D3DKMTEnumAdapters2(&mut e) == 0 {
                for a in buf.iter().take(e.num as usize) {
                    let mut caps: u32 = 0;
                    let q = QueryAdapterInfo {
                        h_adapter: a.h_adapter,
                        kind: KMTQAITYPE_WDDM_2_7_CAPS,
                        data: &mut caps as *mut u32 as *mut _,
                        size: 4,
                    };
                    let ok = D3DKMTQueryAdapterInfo(&q) == 0;
                    if let Some(g) = out.iter_mut().find(|g| g.luid == (a.luid_low, a.luid_high)) {
                        if ok {
                            g.hags = Some((caps & 1 != 0, caps & 2 != 0, caps & 4 != 0));
                        }
                    }
                    let _ = D3DKMTCloseAdapter(&CloseAdapter { h_adapter: a.h_adapter });
                }
            }
        }
    }
    // the same adapter shows once per output in some setups
    let mut seen = std::collections::HashSet::new();
    out.retain(|g| seen.insert(g.luid));
    out
}

/// The GPU games run on: the non-software adapter with the most dedicated memory.
pub fn main_gpu() -> Option<Gpu> {
    gpus().into_iter().filter(|g| !g.software).max_by_key(|g| g.dedicated_mb)
}

const GFX: &str = "SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers";

pub fn hags_check() -> State {
    let Some(g) = main_gpu() else {
        return State::NotApplicable(Txt::new("Nenhuma placa de vídeo encontrada.", "No graphics card found."));
    };
    match g.hags {
        None => State::NotApplicable(Txt::new(
            format!("O driver da {} não informa o agendamento (driver antigo?).", g.name),
            format!("The {} driver does not report scheduling (old driver?).", g.name),
        )),
        Some((false, _, _)) => State::NotApplicable(Txt::new(
            format!("A {} não suporta.", g.name),
            format!("The {} does not support it.", g.name),
        )),
        Some((true, true, _)) => State::Applied,
        Some((true, false, _)) => {
            if reg::read_dword(Hive::Lm, GFX, "HwSchMode") == Some(2) {
                // written but the PC has not restarted yet
                State::Partial
            } else {
                State::NotApplied
            }
        }
    }
}

pub fn hags_apply() -> Result<Value, String> {
    let before = reg::read(Hive::Lm, GFX, "HwSchMode");
    reg::write(Hive::Lm, GFX, "HwSchMode", &Raw::dword(2)).map_err(|e| e.to_string())?;
    Ok(json!({ "before": before }))
}

pub fn hags_undo(saved: Option<&Value>) -> Result<(), String> {
    let before: Option<Raw> = saved.and_then(|v| serde_json::from_value(v["before"].clone()).ok()).flatten();
    match saved {
        Some(_) => reg::restore(Hive::Lm, GFX, "HwSchMode", &before).map_err(|e| e.to_string()),
        // applied before the Afinador saw it: Windows default is "driver decides" (no value)
        None => reg::delete(Hive::Lm, GFX, "HwSchMode").map_err(|e| e.to_string()),
    }
}

// ---------------------------------------------------------------- optimizations for windowed games

const DXPREF: &str = "Software\\Microsoft\\DirectX\\UserGpuPreferences";
const DXGLOBAL: &str = "DirectXUserGlobalSettings";

/// `Key=Value;Key=Value;` into pairs, order kept.
pub fn parse_pairs(s: &str) -> Vec<(String, String)> {
    s.split(';')
        .filter(|p| !p.trim().is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (k.trim().to_string(), v.trim().to_string()),
            None => (p.trim().to_string(), String::new()),
        })
        .collect()
}

pub fn set_pair(s: &str, key: &str, value: &str) -> String {
    let mut v = parse_pairs(s);
    match v.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
        Some(p) => p.1 = value.to_string(),
        None => v.push((key.to_string(), value.to_string())),
    }
    v.iter().map(|(k, x)| format!("{k}={x};")).collect()
}

pub fn windowed_check() -> State {
    let s = reg::read_string(Hive::Cu, DXPREF, DXGLOBAL).unwrap_or_default();
    match parse_pairs(&s).iter().find(|(k, _)| k.eq_ignore_ascii_case("SwapEffectUpgradeEnable")) {
        Some((_, v)) if v == "1" => State::Applied,
        _ => State::NotApplied,
    }
}

pub fn windowed_apply() -> Result<Value, String> {
    let before = reg::read(Hive::Cu, DXPREF, DXGLOBAL);
    let cur = before.as_ref().and_then(|r| r.as_string()).unwrap_or_default();
    let new = set_pair(&cur, "SwapEffectUpgradeEnable", "1");
    reg::write(Hive::Cu, DXPREF, DXGLOBAL, &Raw::sz(&new)).map_err(|e| e.to_string())?;
    Ok(json!({ "before": before }))
}

pub fn windowed_undo(saved: Option<&Value>) -> Result<(), String> {
    match saved {
        Some(v) => {
            let before: Option<Raw> = serde_json::from_value(v["before"].clone()).ok().flatten();
            // put back only our pair, as it was: other settings changed since then stay
            let cur = reg::read_string(Hive::Cu, DXPREF, DXGLOBAL).unwrap_or_default();
            let old = before.as_ref().and_then(|r| r.as_string()).unwrap_or_default();
            let old_val = parse_pairs(&old).into_iter().find(|(k, _)| k.eq_ignore_ascii_case("SwapEffectUpgradeEnable"));
            let mut pairs = parse_pairs(&cur);
            match old_val {
                Some((_, val)) => {
                    let s = set_pair(&cur, "SwapEffectUpgradeEnable", &val);
                    pairs = parse_pairs(&s);
                }
                None => pairs.retain(|(k, _)| !k.eq_ignore_ascii_case("SwapEffectUpgradeEnable")),
            }
            if pairs.is_empty() && before.is_none() {
                reg::delete(Hive::Cu, DXPREF, DXGLOBAL).map_err(|e| e.to_string())
            } else {
                let s: String = pairs.iter().map(|(k, x)| format!("{k}={x};")).collect();
                reg::write(Hive::Cu, DXPREF, DXGLOBAL, &Raw::sz(&s)).map_err(|e| e.to_string())
            }
        }
        None => {
            let cur = reg::read_string(Hive::Cu, DXPREF, DXGLOBAL).unwrap_or_default();
            let s = set_pair(&cur, "SwapEffectUpgradeEnable", "0");
            reg::write(Hive::Cu, DXPREF, DXGLOBAL, &Raw::sz(&s)).map_err(|e| e.to_string())
        }
    }
}

// ---------------------------------------------------------------- power plan

pub const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
pub const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const ULTIMATE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

pub fn active_plan() -> Option<(String, String)> {
    use windows::Win32::System::Power::*;
    unsafe {
        let mut p: *mut windows::core::GUID = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut p).0 != 0 || p.is_null() {
            return None;
        }
        let g = *p;
        let _ = windows::Win32::Foundation::LocalFree(Some(windows::Win32::Foundation::HLOCAL(p as *mut _)));
        let mut size = 0u32;
        let _ = PowerReadFriendlyName(None, Some(&g), None, None, None, &mut size);
        let mut buf = vec![0u8; size as usize];
        let name = if size > 0 && PowerReadFriendlyName(None, Some(&g), None, None, Some(buf.as_mut_ptr()), &mut size).0 == 0 {
            let w: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
            String::from_utf16_lossy(&w)
        } else {
            String::new()
        };
        Some((format!("{g:?}").to_ascii_lowercase(), name))
    }
}

fn set_plan(guid: &str) -> Result<(), String> {
    use windows::Win32::System::Power::*;
    let g = windows::core::GUID::try_from(guid).map_err(|_| "bad guid".to_string())?;
    unsafe {
        let r = PowerSetActiveScheme(None, Some(&g));
        if r.0 != 0 {
            return Err(format!("PowerSetActiveScheme: {}", r.0));
        }
    }
    Ok(())
}

pub fn balanced_check() -> State {
    match active_plan() {
        Some((g, _)) if g == BALANCED => State::Applied,
        Some(_) => State::NotApplied,
        None => State::Error(Txt::new("Não consegui ler o plano ativo.", "Could not read the active plan.")),
    }
}

pub fn balanced_apply() -> Result<Value, String> {
    let before = active_plan().map(|p| p.0);
    set_plan(BALANCED)?;
    Ok(json!({ "before": before }))
}

pub fn balanced_undo(saved: Option<&Value>) -> Result<(), String> {
    let g = saved.and_then(|v| v["before"].as_str()).unwrap_or(HIGH_PERFORMANCE).to_string();
    set_plan(&g)
}

// ---------------------------------------------------------------- telemetry and advertising (check only)

const DC_POLICY: &str = "SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection";
const DC_USER: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\DataCollection";

pub fn telemetry_check() -> State {
    match reg::read_dword(Hive::Lm, DC_POLICY, "AllowTelemetry") {
        Some(0) | Some(1) => State::Applied,
        Some(_) => State::NotApplied,
        None => match reg::read_dword(Hive::Lm, DC_USER, "AllowTelemetry") {
            Some(0) | Some(1) => State::Partial,
            _ => State::NotApplied,
        },
    }
}

pub fn advertising_check() -> State {
    if reg::read_dword(Hive::Lm, "SOFTWARE\\Policies\\Microsoft\\Windows\\AdvertisingInfo", "DisabledByGroupPolicy") == Some(1) {
        return State::Applied;
    }
    match reg::read_dword(Hive::Cu, "Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo", "Enabled") {
        Some(0) => State::Applied,
        _ => State::NotApplied,
    }
}

// ---------------------------------------------------------------- does it apply here

pub fn widgets_present() -> Option<Txt> {
    if has_package("MicrosoftWindows.Client.WebExperience") {
        None
    } else {
        Some(Txt::new("Os Widgets não estão instalados neste Windows.", "Widgets are not installed on this Windows."))
    }
}

pub fn game_bar_present() -> Option<Txt> {
    if reg::read_dword(Hive::Lm, "SOFTWARE\\Policies\\Microsoft\\Windows\\GameDVR", "AllowGameDVR") == Some(0) {
        return Some(Txt::new("A captura já está bloqueada por política.", "Capture is already blocked by policy."));
    }
    if has_package("Microsoft.XboxGamingOverlay") {
        None
    } else {
        Some(Txt::new("A Game Bar não está instalada.", "Game Bar is not installed."))
    }
}

/// Recall exists only on Copilot+ PCs, as the optional feature `Recall`.
pub fn recall_present() -> Option<Txt> {
    let no = || Some(Txt::new("Este PC não tem o Recall (só existe em PC Copilot+).", "This PC has no Recall (Copilot+ PCs only)."));
    let Ok(con) = wmi::WMIConnection::with_namespace_path("ROOT\\CIMV2") else { return no() };
    let r: Result<Vec<std::collections::HashMap<String, wmi::Variant>>, _> =
        con.raw_query("SELECT Name, InstallState FROM Win32_OptionalFeature WHERE Name='Recall'");
    match r {
        Ok(v) if !v.is_empty() => None,
        _ => no(),
    }
}

// ---------------------------------------------------------------- OneDrive

const UNINSTALL: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\OneDriveSetup.exe";
const UNINSTALL_CU: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\OneDriveSetup.exe";

fn onedrive_uninstaller() -> Option<(Hive, String)> {
    reg::read_string(Hive::Lm, UNINSTALL, "UninstallString")
        .map(|s| (Hive::Lm, s))
        .or_else(|| reg::read_string(Hive::Cu, UNINSTALL_CU, "UninstallString").map(|s| (Hive::Cu, s)))
}

/// OneDrive folders of every account (and the `OneDrive` variable).
fn onedrive_roots() -> Vec<String> {
    let mut v = vec![];
    for acc in reg::subkeys(Hive::Cu, "Software\\Microsoft\\OneDrive\\Accounts") {
        if let Some(f) = reg::read_string(Hive::Cu, &format!("Software\\Microsoft\\OneDrive\\Accounts\\{acc}"), "UserFolder") {
            if !f.is_empty() {
                v.push(f.to_ascii_lowercase());
            }
        }
    }
    for var in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
        if let Ok(p) = std::env::var(var) {
            v.push(p.to_ascii_lowercase());
        }
    }
    v.sort();
    v.dedup();
    v
}

/// Folders (Desktop, Documents...) that now live inside OneDrive.
pub fn onedrive_moved_folders() -> Vec<String> {
    let roots = onedrive_roots();
    if roots.is_empty() {
        return vec![];
    }
    let usf = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders";
    let names = [
        ("Desktop", "Área de Trabalho / Desktop"),
        ("Personal", "Documentos / Documents"),
        ("My Pictures", "Imagens / Pictures"),
        ("My Music", "Músicas / Music"),
        ("My Video", "Vídeos / Videos"),
        ("{374DE290-123F-4565-9164-39C4925E467B}", "Downloads"),
    ];
    let mut out = vec![];
    for (v, label) in names {
        if let Some(p) = reg::read_string(Hive::Cu, usf, v) {
            let p = crate::fileinfo::expand_env(&p).to_ascii_lowercase();
            if roots.iter().any(|r| p.starts_with(r.as_str())) {
                out.push(label.to_string());
            }
        }
    }
    out
}

/// Files that exist only in the cloud (placeholders). Reads attributes only: nothing is downloaded.
pub fn onedrive_cloud_only() -> (u64, u64) {
    const RECALL_ON_DATA: u32 = 0x0040_0000;
    const RECALL_ON_OPEN: u32 = 0x0004_0000;
    const OFFLINE: u32 = 0x0000_1000;
    let mut n = 0u64;
    let mut bytes = 0u64;
    for r in onedrive_roots() {
        walk(Path::new(&r), &mut |_, md| {
            let a = md.file_attributes();
            if a & (RECALL_ON_DATA | RECALL_ON_OPEN | OFFLINE) != 0 {
                n += 1;
                bytes += md.len();
            }
        });
    }
    (n, bytes)
}

pub fn onedrive_check() -> State {
    if onedrive_uninstaller().is_none() {
        return State::Applied;
    }
    let moved = onedrive_moved_folders();
    if !moved.is_empty() {
        return State::NotApplicable(Txt::new(
            format!("Fica: estas pastas estão dentro do OneDrive: {}. Remover tiraria o acesso a elas.", moved.join(", ")),
            format!("Kept: these folders live inside OneDrive: {}. Removing it would cut access to them.", moved.join(", ")),
        ));
    }
    let (n, b) = onedrive_cloud_only();
    if n > 0 {
        return State::NotApplicable(Txt::new(
            format!("Fica: {n} arquivo(s) ({}) só existem na nuvem do OneDrive.", human_pt(b)),
            format!("Kept: {n} file(s) ({}) exist only in the OneDrive cloud.", human(b)),
        ));
    }
    State::NotApplied
}

pub fn onedrive_apply() -> Result<Value, String> {
    if !matches!(onedrive_check(), State::NotApplied) {
        return Err("OneDrive is protected on this PC (see the item)".into());
    }
    let (_, cmd) = onedrive_uninstaller().ok_or("OneDrive is not installed")?;
    let (exe, args) = crate::fileinfo::split_command(&cmd);
    let version = reg::read_string(Hive::Lm, UNINSTALL, "DisplayVersion").unwrap_or_default();
    let status = std::process::Command::new(&exe)
        .raw_arg_compat(&args)
        .status()
        .map_err(|e| format!("{exe}: {e}"))?;
    if !status.success() {
        return Err(format!("OneDriveSetup ended with {status}"));
    }
    Ok(json!({ "version": version }))
}

pub fn onedrive_undo(_: Option<&Value>) -> Result<(), String> {
    crate::shell::open("https://www.microsoft.com/microsoft-365/onedrive/download")
}

trait RawArg {
    fn raw_arg_compat(&mut self, a: &str) -> &mut Self;
}

impl RawArg for std::process::Command {
    fn raw_arg_compat(&mut self, a: &str) -> &mut Self {
        use std::os::windows::process::CommandExt;
        if a.trim().is_empty() {
            self
        } else {
            self.raw_arg(a)
        }
    }
}

// ---------------------------------------------------------------- cleanup

/// `human` with a decimal comma, for the Portuguese texts.
pub fn human_pt(b: u64) -> String {
    human(b).replace('.', ",")
}

pub fn human(b: u64) -> String {
    let b = b as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} GB", b / (1024.0 * 1024.0 * 1024.0))
    } else if b >= 1024.0 * 1024.0 {
        format!("{:.0} MB", b / (1024.0 * 1024.0))
    } else {
        format!("{:.0} KB", b / 1024.0)
    }
}

/// Walks a folder without following junctions or links.
fn walk(dir: &Path, f: &mut dyn FnMut(&Path, &std::fs::Metadata)) {
    const REPARSE: u32 = 0x400;
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(md) = std::fs::symlink_metadata(&p) else { continue };
        if md.file_attributes() & REPARSE != 0 {
            continue;
        }
        if md.is_dir() {
            walk(&p, f);
        } else {
            f(&p, &md);
        }
    }
}

const WEEK: u64 = 7 * 24 * 3600;

fn old_enough(md: &std::fs::Metadata) -> bool {
    let now = std::time::SystemTime::now();
    let age = |t: std::io::Result<std::time::SystemTime>| t.ok().and_then(|t| now.duration_since(t).ok()).map(|d| d.as_secs()).unwrap_or(0);
    age(md.modified()) > WEEK && age(md.created()) > WEEK
}

pub fn user_temp() -> PathBuf {
    std::env::temp_dir()
}

pub fn windows_temp() -> PathBuf {
    PathBuf::from(crate::fileinfo::expand_env("%SystemRoot%\\Temp"))
}

/// Size of the temporary files older than a week (what the cleanup would delete).
pub fn temp_eligible(dir: &Path) -> (u64, u64) {
    let mut n = 0;
    let mut b = 0;
    walk(dir, &mut |_, md| {
        if old_enough(md) {
            n += 1;
            b += md.len();
        }
    });
    (n, b)
}

fn clean_temp(dir: &Path) -> Result<Value, String> {
    let mut freed = 0u64;
    let mut files = 0u64;
    let mut skipped = 0u64;
    let mut paths: Vec<(PathBuf, u64)> = vec![];
    walk(dir, &mut |p, md| {
        if old_enough(md) {
            paths.push((p.to_path_buf(), md.len()));
        }
    });
    for (p, len) in paths {
        match std::fs::remove_file(&p) {
            Ok(()) => {
                freed += len;
                files += 1;
            }
            // in use or protected: left alone
            Err(_) => skipped += 1,
        }
    }
    remove_empty_dirs(dir, true);
    note_cleanup(dir.to_string_lossy().as_ref(), freed);
    Ok(json!({ "freed": freed, "files": files, "skipped": skipped }))
}

fn remove_empty_dirs(dir: &Path, top: bool) {
    const REPARSE: u32 = 0x400;
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if let Ok(md) = std::fs::symlink_metadata(&p) {
                if md.is_dir() && md.file_attributes() & REPARSE == 0 {
                    remove_empty_dirs(&p, false);
                }
            }
        }
    }
    if !top {
        if let Ok(md) = std::fs::metadata(dir) {
            if old_enough(&md) {
                let _ = std::fs::remove_dir(dir);
            }
        }
    }
}

const LITTLE: u64 = 50 * 1024 * 1024;

pub fn user_temp_check() -> State {
    let (_, b) = temp_eligible(&user_temp());
    if b < LITTLE {
        State::Applied
    } else {
        State::NotApplied
    }
}

pub fn user_temp_detail() -> Option<Txt> {
    let (n, b) = temp_eligible(&user_temp());
    Some(Txt::new(
        format!("{} em {n} arquivo(s) com mais de 7 dias.", human_pt(b)),
        format!("{} in {n} file(s) older than 7 days.", human(b)),
    ))
}

pub fn user_temp_apply() -> Result<Value, String> {
    clean_temp(&user_temp())
}

pub fn windows_temp_check() -> State {
    // without admin the folder cannot be listed: the size is unknown, so offer it
    if std::fs::read_dir(windows_temp()).is_err() {
        return State::NotApplied;
    }
    let (_, b) = temp_eligible(&windows_temp());
    if b < LITTLE {
        State::Applied
    } else {
        State::NotApplied
    }
}

pub fn windows_temp_detail() -> Option<Txt> {
    if std::fs::read_dir(windows_temp()).is_err() {
        return Some(Txt::new("O tamanho só aparece como administrador.", "The size shows only as administrator."));
    }
    let (n, b) = temp_eligible(&windows_temp());
    Some(Txt::new(
        format!("{} em {n} arquivo(s) com mais de 7 dias.", human_pt(b)),
        format!("{} in {n} file(s) older than 7 days.", human(b)),
    ))
}

pub fn windows_temp_apply() -> Result<Value, String> {
    clean_temp(&windows_temp())
}

/// Last time each cleanup ran (cleanups cannot be "checked" from the outside, so a recent run counts as done).
fn cleanup_log() -> BTreeMap<String, (u64, u64)> {
    std::fs::read(paths::file("cleanup.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn note_cleanup(key: &str, freed: u64) {
    let mut m = cleanup_log();
    m.insert(key.to_string(), (crate::backup::now(), freed));
    if let Ok(b) = serde_json::to_vec_pretty(&m) {
        let _ = paths::write_atomic(&paths::file("cleanup.json"), &b);
    }
}

fn ran_recently(key: &str) -> Option<(u64, u64)> {
    cleanup_log().get(key).copied().filter(|(t, _)| crate::backup::now().saturating_sub(*t) < WEEK)
}

fn ran_detail(key: &str) -> Option<Txt> {
    let (t, freed) = cleanup_log().get(key).copied()?;
    let days = crate::backup::now().saturating_sub(t) / 86400;
    Some(Txt::new(
        format!("Última vez: há {days} dia(s), liberou {}.", human_pt(freed)),
        format!("Last run: {days} day(s) ago, freed {}.", human(freed)),
    ))
}

fn free_space() -> u64 {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let root = crate::fileinfo::expand_env("%SystemDrive%\\");
    let h = windows::core::HSTRING::from(root);
    let mut free = 0u64;
    unsafe {
        let _ = GetDiskFreeSpaceExW(&h, Some(&mut free), None, None);
    }
    free
}

const VOLUME_CACHES: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VolumeCaches";
const SAGE: &str = "StateFlags0173";

/// Runs Disk Cleanup with only the given handlers ticked, under our own slot (0173), then removes the ticks.
fn cleanmgr(handlers: &[&str]) -> Result<u64, String> {
    for k in reg::subkeys(Hive::Lm, VOLUME_CACHES) {
        let _ = reg::delete(Hive::Lm, &format!("{VOLUME_CACHES}\\{k}"), SAGE);
    }
    for h in handlers {
        reg::write(Hive::Lm, &format!("{VOLUME_CACHES}\\{h}"), SAGE, &Raw::dword(2)).map_err(|e| e.to_string())?;
    }
    let before = free_space();
    let exe = crate::fileinfo::expand_env("%SystemRoot%\\System32\\cleanmgr.exe");
    let r = std::process::Command::new(exe).arg("/sagerun:173").status();
    for h in handlers {
        let _ = reg::delete(Hive::Lm, &format!("{VOLUME_CACHES}\\{h}"), SAGE);
    }
    r.map_err(|e| e.to_string())?;
    Ok(free_space().saturating_sub(before))
}

pub fn delivery_check() -> State {
    if !reg::key_exists(Hive::Lm, &format!("{VOLUME_CACHES}\\Delivery Optimization Files")) {
        return State::NotApplicable(Txt::new("Este Windows não tem esse cache.", "This Windows has no such cache."));
    }
    if ran_recently("delivery_optimization").is_some() {
        State::Applied
    } else {
        State::NotApplied
    }
}

pub fn delivery_detail() -> Option<Txt> {
    ran_detail("delivery_optimization")
}

pub fn delivery_apply() -> Result<Value, String> {
    let freed = cleanmgr(&["Delivery Optimization Files"])?;
    note_cleanup("delivery_optimization", freed);
    Ok(json!({ "freed": freed }))
}

const COMPONENT_TASK: &str = "\\Microsoft\\Windows\\Servicing\\StartComponentCleanup";

pub fn component_check() -> State {
    if !tasks::exists(COMPONENT_TASK) {
        return State::NotApplicable(Txt::new("A tarefa de limpeza do Windows não existe aqui.", "Windows' cleanup task does not exist here."));
    }
    if ran_recently("component_store").is_some() {
        State::Applied
    } else {
        State::NotApplied
    }
}

pub fn component_detail() -> Option<Txt> {
    ran_detail("component_store")
}

pub fn component_apply() -> Result<Value, String> {
    let before = free_space();
    // the task itself stops after one hour
    let code = tasks::run_and_wait(COMPONENT_TASK, std::time::Duration::from_secs(3700))?;
    let freed = free_space().saturating_sub(before);
    note_cleanup("component_store", freed);
    Ok(json!({ "freed": freed, "result": code }))
}

pub fn recycle_info() -> (u64, u64) {
    use windows::Win32::UI::Shell::*;
    let mut q = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe {
        if SHQueryRecycleBinW(windows::core::PCWSTR::null(), &mut q).is_ok() {
            return (q.i64NumItems as u64, q.i64Size as u64);
        }
    }
    (0, 0)
}

pub fn recycle_check() -> State {
    if recycle_info().0 == 0 {
        State::Applied
    } else {
        State::NotApplied
    }
}

pub fn recycle_detail() -> Option<Txt> {
    let (n, b) = recycle_info();
    Some(Txt::new(format!("{n} item(ns), {}.", human_pt(b)), format!("{n} item(s), {}.", human(b))))
}

pub fn recycle_apply() -> Result<Value, String> {
    use windows::Win32::UI::Shell::*;
    let (n, b) = recycle_info();
    unsafe {
        SHEmptyRecycleBinW(None, windows::core::PCWSTR::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND)
            .or_else(|e| if e.code().0 as u32 == 0x8000_FFFF { Ok(()) } else { Err(e) })
            .map_err(|e| e.message())?;
    }
    Ok(json!({ "freed": b, "items": n }))
}

fn wu_download() -> PathBuf {
    PathBuf::from(crate::fileinfo::expand_env("%SystemRoot%\\SoftwareDistribution\\Download"))
}

fn update_pending() -> bool {
    reg::key_exists(Hive::Lm, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\WindowsUpdate\\Auto Update\\RebootRequired")
        || reg::key_exists(Hive::Lm, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Component Based Servicing\\RebootPending")
}

fn dir_size(dir: &Path) -> (u64, u64) {
    let mut n = 0;
    let mut b = 0;
    walk(dir, &mut |_, md| {
        n += 1;
        b += md.len();
    });
    (n, b)
}

pub fn wu_check() -> State {
    if update_pending() {
        return State::NotApplicable(Txt::new(
            "Tem atualização esperando reinício: limpar agora pode estragar a instalação. Reinicie antes.",
            "An update is waiting for a restart: cleaning now could break it. Restart first.",
        ));
    }
    if std::fs::read_dir(wu_download()).is_err() {
        return State::NotApplied;
    }
    if dir_size(&wu_download()).1 < LITTLE {
        State::Applied
    } else {
        State::NotApplied
    }
}

pub fn wu_detail() -> Option<Txt> {
    if std::fs::read_dir(wu_download()).is_err() {
        return Some(Txt::new("O tamanho só aparece como administrador.", "The size shows only as administrator."));
    }
    let (n, b) = dir_size(&wu_download());
    Some(Txt::new(format!("{} em {n} arquivo(s).", human_pt(b)), format!("{} in {n} file(s).", human(b))))
}

pub fn wu_apply() -> Result<Value, String> {
    if update_pending() {
        return Err("an update is waiting for a restart".into());
    }
    let was_wu = svc::is_running("wuauserv");
    let was_bits = svc::is_running("BITS");
    svc::stop("wuauserv", 20_000)?;
    let _ = svc::stop("BITS", 20_000);
    let dir = wu_download();
    let (_, before) = dir_size(&dir);
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        }
    }
    let (_, after) = dir_size(&dir);
    if was_bits {
        let _ = svc::start("BITS");
    }
    if was_wu {
        let _ = svc::start("wuauserv");
    }
    note_cleanup("windows_update_download", before.saturating_sub(after));
    Ok(json!({ "freed": before.saturating_sub(after) }))
}

/// Shader caches the Afinador never touches, with their size (shown so nobody thinks they were forgotten).
pub fn shader_caches() -> Vec<(String, u64)> {
    let mut v = vec![];
    for p in [
        "%LOCALAPPDATA%\\D3DSCache",
        "%LOCALAPPDATA%\\NVIDIA\\DXCache",
        "%LOCALAPPDATA%\\NVIDIA\\GLCache",
        "%PROGRAMDATA%\\NVIDIA Corporation\\NV_Cache",
        "%LOCALAPPDATA%\\AMD\\DxCache",
        "%LOCALAPPDATA%\\AMD\\VkCache",
        "%LOCALAPPDATA%\\AMD\\GLCache",
        "%LOCALAPPDATA%\\Intel\\ShaderCache",
    ] {
        let d = crate::fileinfo::expand_env(p);
        if Path::new(&d).exists() {
            v.push((d.clone(), dir_size(Path::new(&d)).1));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_keep_other_settings() {
        let s = set_pair("AutoHDREnable=1;", "SwapEffectUpgradeEnable", "1");
        assert_eq!(s, "AutoHDREnable=1;SwapEffectUpgradeEnable=1;");
        let s = set_pair("AutoHDREnable=1;SwapEffectUpgradeEnable=0;", "SwapEffectUpgradeEnable", "1");
        assert_eq!(s, "AutoHDREnable=1;SwapEffectUpgradeEnable=1;");
        assert_eq!(parse_pairs("").len(), 0);
    }

    #[test]
    fn reads_gpus() {
        let g = gpus();
        assert!(!g.is_empty());
        eprintln!("{g:?}");
    }

    #[test]
    fn reads_power_plan() {
        let p = active_plan();
        assert!(p.is_some());
        eprintln!("{p:?}");
    }
}
