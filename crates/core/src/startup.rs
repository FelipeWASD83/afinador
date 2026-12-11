//! Everything that opens by itself or keeps running, grouped by program, with the memory and CPU it uses now.
//!
//! Sources: Run and RunOnce (user and machine, 64 and 32 bits, plus the policy Run keys), the two Startup
//! folders, scheduled tasks with a logon or boot trigger, automatic third-party services, Store apps with a
//! StartupTask, browsers that stay open in the background, and whatever else is running outside Windows
//! (tray apps included). Turning something off uses the same switches the Task Manager and Settings use, so the
//! Task Manager shows it as disabled and everything can be switched back.

use crate::fileinfo::{self, expand_env};
use crate::model::Txt;
use crate::procs::{self, Proc};
use crate::reg::{self, Hive, Raw};
use crate::{pkg, svc, tasks};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_ONCE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce";
const RUN_POLICY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer\\Run";
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved";
pub const APPMODEL: &str =
    "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\SystemAppData";
const BG_ACCESS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\BackgroundAccessApplications";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub enum Browser {
    Edge,
    Chrome,
    Brave,
}

impl Browser {
    pub fn policy_key(&self) -> &'static str {
        match self {
            Browser::Edge => "Software\\Policies\\Microsoft\\Edge",
            Browser::Chrome => "Software\\Policies\\Google\\Chrome",
            Browser::Brave => "Software\\Policies\\BraveSoftware\\Brave",
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Browser::Edge => "Microsoft Edge",
            Browser::Chrome => "Google Chrome",
            Browser::Brave => "Brave",
        }
    }
    fn exe_paths(&self) -> Vec<String> {
        let pf = expand_env("%ProgramFiles%");
        let pf86 = expand_env("%ProgramFiles(x86)%");
        let local = expand_env("%LOCALAPPDATA%");
        match self {
            Browser::Edge => vec![format!("{pf86}\\Microsoft\\Edge\\Application\\msedge.exe"), format!("{pf}\\Microsoft\\Edge\\Application\\msedge.exe")],
            Browser::Chrome => vec![
                format!("{pf}\\Google\\Chrome\\Application\\chrome.exe"),
                format!("{pf86}\\Google\\Chrome\\Application\\chrome.exe"),
                format!("{local}\\Google\\Chrome\\Application\\chrome.exe"),
            ],
            Browser::Brave => vec![
                format!("{pf}\\BraveSoftware\\Brave-Browser\\Application\\brave.exe"),
                format!("{local}\\BraveSoftware\\Brave-Browser\\Application\\brave.exe"),
            ],
        }
    }
    pub fn installed_exe(&self) -> Option<String> {
        self.exe_paths().into_iter().find(|p| std::path::Path::new(p).exists())
    }
    /// The browser's own page with the background switches. The Afinador never writes browser policies (they
    /// belong to protection tools on this PC and show "managed by your organization"), so this is the way.
    pub fn settings_url(&self) -> &'static str {
        match self {
            Browser::Edge => "edge://settings/system",
            Browser::Chrome => "chrome://settings/system",
            Browser::Brave => "brave://settings/system",
        }
    }
    pub fn open_settings(&self) -> Result<(), String> {
        let exe = self.installed_exe().ok_or("browser not found")?;
        std::process::Command::new(exe).arg(self.settings_url()).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}

/// Where a startup entry comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Hash)]
pub enum Source {
    Run { hive: Hive, wow32: bool, name: String },
    RunOnce { hive: Hive, wow32: bool, name: String },
    RunPolicy { hive: Hive, name: String },
    StartupFolder { common: bool, file: String },
    Task { path: String },
    Service { name: String },
    StoreTask { family: String, task: String },
    /// "Continue running in the background" / Startup Boost of a browser
    BrowserBackground { browser: Browser, setting: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub source: Source,
    /// the command line as Windows has it
    pub command: String,
    /// the program file it runs (or the package folder of a Store app)
    pub target: String,
    pub enabled: bool,
    /// a delayed copy made by the Afinador exists (`\Afinador` task)
    pub delayed_task: Option<String>,
    /// can be switched off here (RunOnce cannot: it runs once and deletes itself)
    pub switchable: bool,
    pub needs_admin: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Class {
    Normal,
    /// part of Windows: shown only as a total, nothing to switch off
    Windows,
    Antivirus,
    /// a helper of a hardware driver (lives in DriverStore): switching it off can break the device's panel
    Driver,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Program {
    /// stable key (install folder or package family), used for the icon cache and saved changes
    pub key: String,
    pub name: String,
    pub publisher: String,
    /// file to take the icon from
    pub icon_path: String,
    pub class: Class,
    pub entries: Vec<Entry>,
    pub pids: Vec<u32>,
    pub processes: Vec<(String, u64)>,
    /// private working set of the whole process tree
    pub ram: u64,
    pub cpu: f32,
    pub running: bool,
    /// a process of it started before or within 3 minutes of sign-in
    pub with_windows: bool,
    /// shows an icon in the notification area (it is in the tray settings list and running)
    pub tray: bool,
    /// a Store app: background permission can be switched off
    pub family: Option<String>,
    pub background_denied: bool,
}

impl Program {
    pub fn autostarts(&self) -> bool {
        self.entries.iter().any(|e| e.enabled)
    }
}

pub struct Inventory {
    pub programs: Vec<Program>,
    /// the Windows total and its biggest processes
    pub windows_ram: u64,
    pub windows_top: Vec<(String, u64)>,
    pub ram_in_use: u64,
    pub ram_total: u64,
    pub logon_filetime: i64,
}

// ---------- reading the sources ----------

/// Enabled flag of a Run value / Startup file as the Task Manager keeps it: no value = enabled; first byte odd
/// (03, 07) = disabled.
fn approved(hive: Hive, sub: &str, name: &str) -> bool {
    match reg::read(hive, &format!("{APPROVED}\\{sub}"), name) {
        Some(r) => r.bytes.first().map(|b| b & 1 == 0).unwrap_or(true),
        None => true,
    }
}

fn approved_sub(hive: Hive, wow32: bool) -> &'static str {
    if hive == Hive::Lm && wow32 {
        "Run32"
    } else {
        "Run"
    }
}

fn run_entries(out: &mut Vec<Entry>) {
    for hive in [Hive::Cu, Hive::Lm] {
        for (n, v) in reg::values(hive, RUN) {
            let cmd = v.as_string().unwrap_or_default();
            out.push(Entry {
                enabled: approved(hive, "Run", &n),
                target: fileinfo::target_of(&cmd),
                source: Source::Run { hive, wow32: false, name: n },
                command: cmd,
                delayed_task: None,
                switchable: true,
                needs_admin: hive == Hive::Lm,
            });
        }
        for (n, v) in reg::values(hive, RUN_ONCE) {
            let cmd = v.as_string().unwrap_or_default();
            out.push(Entry {
                enabled: true,
                target: fileinfo::target_of(&cmd),
                source: Source::RunOnce { hive, wow32: false, name: n },
                command: cmd,
                delayed_task: None,
                switchable: false,
                needs_admin: hive == Hive::Lm,
            });
        }
        for (n, v) in reg::values(hive, RUN_POLICY) {
            let cmd = v.as_string().unwrap_or_default();
            out.push(Entry {
                enabled: true,
                target: fileinfo::target_of(&cmd),
                source: Source::RunPolicy { hive, name: n },
                command: cmd,
                delayed_task: None,
                switchable: false,
                needs_admin: true,
            });
        }
    }
    // 32-bit programs registered under HKLM\Software\Wow6432Node
    for (n, v) in reg::values_32(RUN) {
        let cmd = v.as_string().unwrap_or_default();
        out.push(Entry {
            enabled: approved(Hive::Lm, "Run32", &n),
            target: fileinfo::target_of(&cmd),
            source: Source::Run { hive: Hive::Lm, wow32: true, name: n },
            command: cmd,
            delayed_task: None,
            switchable: true,
            needs_admin: true,
        });
    }
    for (n, v) in reg::values_32(RUN_ONCE) {
        let cmd = v.as_string().unwrap_or_default();
        out.push(Entry {
            enabled: true,
            target: fileinfo::target_of(&cmd),
            source: Source::RunOnce { hive: Hive::Lm, wow32: true, name: n },
            command: cmd,
            delayed_task: None,
            switchable: false,
            needs_admin: true,
        });
    }
}

pub fn startup_folder(common: bool) -> String {
    if common {
        expand_env("%ProgramData%\\Microsoft\\Windows\\Start Menu\\Programs\\StartUp")
    } else {
        expand_env("%APPDATA%\\Microsoft\\Windows\\Start Menu\\Programs\\Startup")
    }
}

fn folder_entries(out: &mut Vec<Entry>) {
    for common in [false, true] {
        let dir = startup_folder(common);
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for f in rd.flatten() {
            let file = f.file_name().to_string_lossy().to_string();
            if file.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let path = f.path().to_string_lossy().to_string();
            let (target, args) = if file.to_ascii_lowercase().ends_with(".lnk") {
                crate::lnk::resolve(&path).unwrap_or((path.clone(), String::new()))
            } else {
                (path.clone(), String::new())
            };
            let hive = if common { Hive::Lm } else { Hive::Cu };
            out.push(Entry {
                enabled: approved(hive, "StartupFolder", &file),
                command: if args.is_empty() { target.clone() } else { format!("\"{target}\" {args}") },
                target: fileinfo::target_of(&target),
                source: Source::StartupFolder { common, file },
                delayed_task: None,
                switchable: true,
                needs_admin: common,
            });
        }
    }
}

fn is_windows_path(p: &str) -> bool {
    let w = expand_env("%SystemRoot%").to_ascii_lowercase();
    let l = p.to_ascii_lowercase();
    l.starts_with(&w) && !l.contains("\\driverstore\\")
}

fn task_entries(out: &mut Vec<Entry>, all: &[tasks::Task]) {
    for t in all {
        if !(t.logon || t.boot) {
            continue;
        }
        if tasks::is_ours(&t.path) || t.path.starts_with("\\Microsoft\\Windows\\") {
            continue;
        }
        let target = fileinfo::target_of(&format!("\"{}\" {}", t.command, t.arguments));
        // Windows' own tasks outside \Microsoft\Windows (rare) still run Windows programs
        if t.path.starts_with("\\Microsoft\\") && is_windows_path(&target) {
            continue;
        }
        out.push(Entry {
            enabled: t.enabled,
            command: format!("{} {}", t.command, t.arguments).trim().to_string(),
            target,
            source: Source::Task { path: t.path.clone() },
            delayed_task: None,
            switchable: true,
            needs_admin: true,
        });
    }
}

fn service_entries(out: &mut Vec<Entry>, services: &[svc::Info]) {
    for s in services {
        if s.start != svc::AUTO {
            continue;
        }
        let (exe, _) = fileinfo::split_command(&s.image);
        if exe.is_empty() || is_windows_path(&exe) {
            continue;
        }
        out.push(Entry {
            enabled: true,
            command: s.image.clone(),
            target: exe,
            source: Source::Service { name: s.name.clone() },
            delayed_task: None,
            switchable: true,
            needs_admin: true,
        });
    }
}

/// State values of a packaged StartupTask: 0 disabled, 1 disabled by the user, 2 enabled, 3 disabled by
/// policy, 4 enabled by policy.
fn store_task_entries(out: &mut Vec<Entry>, packages: &[pkg::Pkg]) {
    for fam in reg::subkeys(Hive::Cu, APPMODEL) {
        for task in reg::subkeys(Hive::Cu, &format!("{APPMODEL}\\{fam}")) {
            let path = format!("{APPMODEL}\\{fam}\\{task}");
            let Some(state) = reg::read_dword(Hive::Cu, &path, "State") else { continue };
            let p = packages.iter().find(|p| p.family.eq_ignore_ascii_case(&fam));
            let Some(p) = p else { continue };
            out.push(Entry {
                enabled: state == 2 || state == 4,
                command: format!("{} ({task})", p.display),
                target: p.location.clone(),
                source: Source::StoreTask { family: fam.clone(), task },
                delayed_task: None,
                switchable: state != 3 && state != 4,
                needs_admin: false,
            });
        }
    }
}

/// Edge: Startup Boost and "continue running background extensions and apps when Edge is closed";
/// Chrome and Brave: "continue running background apps". All read from the policy first, else the default (on).
fn browser_entries(out: &mut Vec<Entry>) {
    for b in [Browser::Edge, Browser::Chrome, Browser::Brave] {
        let Some(exe) = b.installed_exe() else { continue };
        let mut settings = vec!["BackgroundModeEnabled"];
        if b == Browser::Edge {
            settings.insert(0, "StartupBoostEnabled");
        }
        for s in settings {
            let pol = reg::read_dword(Hive::Cu, b.policy_key(), s).or_else(|| reg::read_dword(Hive::Lm, b.policy_key(), s));
            let on = pol.map(|v| v != 0).unwrap_or_else(|| browser_pref_on(&b, s));
            out.push(Entry {
                enabled: on,
                command: s.to_string(),
                target: exe.clone(),
                source: Source::BrowserBackground { browser: b.clone(), setting: s.to_string() },
                delayed_task: None,
                // read-only here: the switch is in the browser's own settings (see `Browser::open_settings`)
                switchable: false,
                needs_admin: false,
            });
        }
    }
}

/// The browser's own setting when no policy decides (Local State JSON of the profile folder).
fn browser_pref_on(b: &Browser, setting: &str) -> bool {
    let local = expand_env("%LOCALAPPDATA%");
    let file = match b {
        Browser::Edge => format!("{local}\\Microsoft\\Edge\\User Data\\Local State"),
        Browser::Chrome => format!("{local}\\Google\\Chrome\\User Data\\Local State"),
        Browser::Brave => format!("{local}\\BraveSoftware\\Brave-Browser\\User Data\\Local State"),
    };
    let Ok(txt) = std::fs::read_to_string(&file) else { return true };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&txt) else { return true };
    match setting {
        "BackgroundModeEnabled" => v.pointer("/background_mode/enabled").and_then(|x| x.as_bool()).unwrap_or(true),
        "StartupBoostEnabled" => v.pointer("/startup_boost/enabled").and_then(|x| x.as_bool()).unwrap_or(true),
        _ => true,
    }
}

/// Programs with a notification-area icon, from the tray settings list Windows 11 keeps.
fn tray_exes() -> HashSet<String> {
    let mut s = HashSet::new();
    for k in reg::subkeys(Hive::Cu, "Control Panel\\NotifyIconSettings") {
        if let Some(p) = reg::read_string(Hive::Cu, &format!("Control Panel\\NotifyIconSettings\\{k}"), "ExecutablePath") {
            s.insert(known_folder_path(&p).to_ascii_lowercase());
        }
    }
    s
}

/// The tray list writes paths as `{GUID}\x.exe` with known-folder GUIDs.
fn known_folder_path(p: &str) -> String {
    let map = [
        ("{6D809377-6AF0-444B-8957-A3773F02200E}", "%ProgramFiles%"),
        ("{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}", "%ProgramFiles(x86)%"),
        ("{F38BF404-1D43-42F2-9305-67DE0B28FC23}", "%SystemRoot%"),
        ("{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}", "%SystemRoot%\\System32"),
        ("{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}", "%SystemRoot%\\SysWOW64"),
        ("{F1B32785-6FBA-4FCF-9D55-7B8E7F157091}", "%LOCALAPPDATA%"),
        ("{3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}", "%APPDATA%"),
        ("{62AB5D82-FDC1-4DC3-A9DD-070D1D495D97}", "%ProgramData%"),
        ("{5CD7AEE2-2219-4A67-B85D-6C9CE15660CB}", "%LOCALAPPDATA%\\Programs"),
    ];
    for (g, v) in map {
        if p.len() >= g.len() && p[..g.len()].eq_ignore_ascii_case(g) {
            return expand_env(&format!("{v}{}", &p[g.len()..]));
        }
    }
    p.to_string()
}

// ---------- grouping ----------

fn roots() -> Vec<String> {
    let mut v: Vec<String> = [
        "%ProgramFiles%",
        "%ProgramFiles(x86)%",
        "%ProgramFiles%\\Common Files",
        "%ProgramFiles(x86)%\\Common Files",
        "%ProgramData%",
        "%LOCALAPPDATA%\\Programs",
        "%LOCALAPPDATA%",
        "%APPDATA%",
        "%ProgramFiles%\\WindowsApps",
    ]
    .iter()
    .map(|s| expand_env(s).to_ascii_lowercase())
    .collect();
    // longest first, so `Program Files\Common Files` wins over `Program Files`
    v.sort_by_key(|s| std::cmp::Reverse(s.len()));
    v
}

/// The folder that stands for "one program": the first folder under Program Files / AppData / ProgramData, or
/// the second one when the first is a vendor folder holding several products (no program file of its own).
pub fn program_key(path: &str, roots: &[String]) -> String {
    let l = path.to_ascii_lowercase();
    if l.is_empty() {
        return String::new();
    }
    // a Node package run by a script host: the package folder is the program
    if let Some(i) = l.rfind("\\node_modules\\") {
        let a = i + "\\node_modules\\".len();
        let mut parts = l[a..].split('\\');
        let first = parts.next().unwrap_or("");
        let end = if first.starts_with('@') { a + first.len() + 1 + parts.next().unwrap_or("").len() } else { a + first.len() };
        return l[..end.min(l.len())].to_string();
    }
    // a game or tool installed by Steam is its own program, not part of Steam
    if let Some(i) = l.find("\\steamapps\\common\\") {
        let a = i + "\\steamapps\\common\\".len();
        let end = l[a..].find('\\').map(|e| a + e).unwrap_or(l.len());
        return l[..end].to_string();
    }
    for r in roots {
        if l.starts_with(r) && l.as_bytes().get(r.len()) == Some(&b'\\') {
            let rest = &path[r.len() + 1..];
            let parts: Vec<&str> = rest.split('\\').collect();
            if parts.len() < 2 {
                break;
            }
            if r.ends_with("windowsapps") {
                // Name_1.2.3.0_x64__publisherid -> Name
                return format!("pkg:{}", parts[0].split('_').next().unwrap_or(parts[0]).to_ascii_lowercase());
            }
            let first = format!("{}\\{}", &path[..r.len()], parts[0]);
            let vendor = parts.len() > 2 && !has_program_file(&first);
            return if vendor { format!("{first}\\{}", parts[1]).to_ascii_lowercase() } else { first.to_ascii_lowercase() };
        }
    }
    // anywhere else: the folder of the file
    std::path::Path::new(&l).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or(l)
}

fn has_program_file(dir: &str) -> bool {
    std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten().any(|f| {
                let n = f.file_name().to_string_lossy().to_ascii_lowercase();
                n.ends_with(".exe") && f.path().is_file()
            })
        })
        .unwrap_or(false)
}

fn av_roots() -> Vec<String> {
    let mut v = vec![];
    for p in crate::diag::antivirus_products() {
        for exe in [&p.product_exe, &p.reporting_exe] {
            let e = expand_env(exe);
            if let Some(d) = std::path::Path::new(&e).parent() {
                v.push(d.to_string_lossy().to_ascii_lowercase());
            }
        }
    }
    v
}

const DEFENDER: [&str; 5] = ["msmpeng.exe", "nissrv.exe", "mpdefendercoreservice.exe", "securityhealthservice.exe", "smartscreen.exe"];

fn classify(path: &str, name: &str, av: &[String]) -> Class {
    let l = path.to_ascii_lowercase();
    let n = name.to_ascii_lowercase();
    if DEFENDER.contains(&n.as_str()) || l.contains("\\windows defender") || l.contains("\\microsoft\\windows defender") {
        return Class::Antivirus;
    }
    if av.iter().any(|a| !a.is_empty() && l.starts_with(a.as_str())) {
        return Class::Antivirus;
    }
    if l.contains("\\driverstore\\") {
        return Class::Driver;
    }
    if l.is_empty() || !l.contains('\\') || is_windows_path(&l) || l.contains("\\windowsapps\\microsoftwindows.") || l.contains("\\systemapps\\") {
        return Class::Windows;
    }
    Class::Normal
}

fn av_name_from_root(path: &str) -> Option<String> {
    for p in crate::diag::antivirus_products() {
        let e = expand_env(&p.product_exe).to_ascii_lowercase();
        let dir = std::path::Path::new(&e).parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default();
        if !dir.is_empty() && path.to_ascii_lowercase().starts_with(&dir) {
            return Some(p.name);
        }
    }
    None
}

/// Builds the whole list. `cpu_ms` is how long CPU is sampled (1000 gives Task Manager-like numbers).
pub fn inventory(cpu_ms: u64) -> Inventory {
    tasks::com_init();
    let roots = roots();
    let mut entries = vec![];
    run_entries(&mut entries);
    folder_entries(&mut entries);
    let all_tasks = tasks::list();
    task_entries(&mut entries, &all_tasks);
    let services = svc::list();
    service_entries(&mut entries, &services);
    let packages = pkg::installed("");
    store_task_entries(&mut entries, &packages);
    browser_entries(&mut entries);

    // our own delay tasks: attach them to the entry they replaced
    let ours: Vec<tasks::Task> = all_tasks.iter().filter(|t| tasks::is_ours(&t.path)).cloned().collect();

    let cpu = procs::cpu_percent(cpu_ms);
    let list = procs::snapshot_with_paths();
    let logon = procs::logon_time(&list);
    let children = procs::children_map(&list);
    let by_pid: HashMap<u32, &Proc> = list.iter().map(|p| (p.pid, p)).collect();
    let av = av_roots();
    let trays = tray_exes();
    let session = procs::current_session();

    // program key of every process; a child of a program's process that has no folder of its own (or lives in
    // the same program folder) belongs to it
    let mut key_of: HashMap<u32, String> = HashMap::new();
    let mut scripted: HashSet<u32> = HashSet::new();
    for p in &list {
        let mut k = program_key(&p.path, &roots);
        if fileinfo::is_script_host(&p.path) {
            if let Some(sc) = procs::command_line(p.pid).and_then(|c| fileinfo::script_of(&c)) {
                k = program_key(&sc, &roots);
                scripted.insert(p.pid);
            }
        }
        key_of.insert(p.pid, k);
    }
    // processes whose class is not Windows, grouped by key; children of them follow their parent when the child
    // is a helper (same key, or a Windows host like conhost under a program)
    let mut groups: HashMap<String, Vec<u32>> = HashMap::new();
    let mut windows_ram = 0u64;
    let mut windows_procs: Vec<(String, u64)> = vec![];
    for p in &list {
        if p.pid == 0 {
            continue;
        }
        let class = classify(&p.path, &p.name, &av);
        if class == Class::Windows {
            // conhost/WerFault etc. started by a program count for the program
            if let Some(parent) = by_pid.get(&p.ppid) {
                if classify(&parent.path, &parent.name, &av) == Class::Normal && children.get(&p.ppid).map(|c| c.contains(&p.pid)).unwrap_or(false) {
                    groups.entry(key_of[&p.ppid].clone()).or_default().push(p.pid);
                    continue;
                }
            }
            windows_ram += p.private_ws;
            windows_procs.push((p.name.clone(), p.private_ws));
            continue;
        }
        groups.entry(key_of[&p.pid].clone()).or_default().push(p.pid);
    }

    // entries grouped by the same key
    let mut entry_groups: HashMap<String, Vec<Entry>> = HashMap::new();
    for mut e in entries {
        if let Some(t) = ours.iter().find(|t| t.path.ends_with(&format!("\\{}", delay_task_name(&e.source)))) {
            e.delayed_task = Some(t.path.clone());
        }
        let key = if let Source::StoreTask { family, .. } = &e.source {
            let name = family.split('_').next().unwrap_or(family).to_ascii_lowercase();
            format!("pkg:{name}")
        } else {
            program_key(&e.target, &roots)
        };
        if key.is_empty() {
            continue;
        }
        // entries that run Windows programs (rare: a Run value pointing at System32) are kept under their own key
        entry_groups.entry(key).or_default().push(e);
    }

    let mut keys: HashSet<String> = groups.keys().cloned().collect();
    keys.extend(entry_groups.keys().cloned());
    let mut programs = vec![];
    for key in keys {
        let pids = groups.get(&key).cloned().unwrap_or_default();
        let entries = entry_groups.remove(&key).unwrap_or_default();
        let procs_here: Vec<&Proc> = pids.iter().filter_map(|p| by_pid.get(p).copied()).collect();
        // skip pure Windows things that only got here through an entry
        let sample_path = procs_here
            .iter()
            .find(|p| !p.path.is_empty() && classify(&p.path, &p.name, &av) != Class::Windows)
            .map(|p| p.path.clone())
            .or_else(|| entries.first().map(|e| e.target.clone()))
            .unwrap_or_default();
        let first_name = procs_here.first().map(|p| p.name.clone()).unwrap_or_default();
        let mut class = classify(&sample_path, &first_name, &av);
        if class == Class::Windows && entries.is_empty() {
            continue;
        }
        if class == Class::Windows {
            // a startup entry that runs a Windows program: show it as a normal one (it was added by something)
            class = Class::Normal;
        }
        // the main process: the one that is not a child of another process of the same program
        let pidset: HashSet<u32> = pids.iter().copied().collect();
        let main = procs_here.iter().find(|p| !pidset.contains(&p.ppid)).copied().or_else(|| procs_here.first().copied());
        let icon_path = main.map(|p| p.path.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| {
            entries.iter().map(|e| e.target.clone()).find(|t| t.to_ascii_lowercase().ends_with(".exe")).unwrap_or_default()
        });
        let family = if key.starts_with("pkg:") {
            packages.iter().find(|p| format!("pkg:{}", p.name.to_ascii_lowercase()) == key).map(|p| p.family.clone())
        } else {
            None
        };
        let is_script = pids.iter().any(|p| scripted.contains(p)) || (fileinfo::is_script_host(&icon_path) && !key.is_empty() && !key.starts_with(&program_key(&icon_path, &roots)));
        let vi = if is_script { fileinfo::VersionInfo::default() } else { fileinfo::version_info(&icon_path) };
        let mut name = if !vi.product.is_empty() && vi.product.len() < 48 { vi.product.clone() } else { vi.description.clone() };
        if let Some(f) = &family {
            if let Some(p) = packages.iter().find(|p| &p.family == f) {
                if !p.display.is_empty() && !p.display.starts_with("ms-resource:") {
                    name = p.display.clone();
                }
            }
        }
        if class == Class::Antivirus {
            if let Some(n) = av_name_from_root(&sample_path) {
                name = n;
            } else if DEFENDER.contains(&first_name.to_ascii_lowercase().as_str()) || sample_path.to_ascii_lowercase().contains("defender") {
                name = "Microsoft Defender".into();
            }
        }
        if name.is_empty() {
            name = entries
                .iter()
                .find_map(|e| match &e.source {
                    Source::Run { name, .. } | Source::RunOnce { name, .. } => Some(name.clone()),
                    Source::Service { name } => services.iter().find(|s| &s.name == name).map(|s| s.display.clone()),
                    Source::StartupFolder { file, .. } => Some(file.trim_end_matches(".lnk").to_string()),
                    Source::Task { path } => Some(path.rsplit('\\').next().unwrap_or(path).to_string()),
                    _ => None,
                })
                .or_else(|| {
                    // last resort: the program file's name (the folder name says little: "bin", "out")
                    (!is_script).then(|| main.map(|p| p.name.trim_end_matches(".exe").trim_end_matches(".EXE").to_string())).flatten()
                })
                .unwrap_or_else(|| std::path::Path::new(&key).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or(key.clone()));
        }
        let publisher = if !vi.company.is_empty() {
            vi.company.clone()
        } else if let Some(f) = &family {
            packages.iter().find(|p| &p.family == f).map(|p| p.publisher.clone()).unwrap_or_default()
        } else {
            String::new()
        };
        let ram = procs_here.iter().map(|p| p.private_ws).sum();
        let cpu_sum = pids.iter().filter_map(|p| cpu.get(p)).sum();
        let earliest = procs_here.iter().filter(|p| p.session == session || p.session == 0).map(|p| p.create_time).min();
        let with_windows = earliest.map(|t| t <= logon + 3 * 60 * 10_000_000).unwrap_or(false);
        let tray = procs_here.iter().any(|p| trays.contains(&p.path.to_ascii_lowercase()));
        let mut processes: Vec<(String, u64)> = procs_here.iter().map(|p| (p.name.clone(), p.private_ws)).collect();
        processes.sort_by(|a, b| b.1.cmp(&a.1));
        let background_denied = family
            .as_ref()
            .map(|f| reg::read_dword(Hive::Cu, &format!("{BG_ACCESS}\\{f}"), "Disabled") == Some(1))
            .unwrap_or(false);
        programs.push(Program {
            key,
            name,
            publisher,
            icon_path,
            class,
            entries,
            running: !pids.is_empty(),
            pids,
            processes,
            ram,
            cpu: cpu_sum,
            with_windows,
            tray,
            family,
            background_denied,
        });
    }
    programs.sort_by(|a, b| b.ram.cmp(&a.ram).then(a.name.cmp(&b.name)));
    windows_procs.sort_by(|a, b| b.1.cmp(&a.1));
    // add up same-named Windows processes (svchost x 90)
    let mut agg: Vec<(String, u64)> = vec![];
    for (n, r) in windows_procs {
        if let Some(x) = agg.iter_mut().find(|x| x.0.eq_ignore_ascii_case(&n)) {
            x.1 += r;
        } else {
            agg.push((n, r));
        }
    }
    agg.sort_by(|a, b| b.1.cmp(&a.1));
    agg.truncate(12);
    let (in_use, total) = procs::memory_in_use();
    Inventory { programs, windows_ram, windows_top: agg, ram_in_use: in_use, ram_total: total, logon_filetime: logon }
}

// ---------- changing ----------

/// Name of the delayed copy task for an entry (inside `\Afinador`).
pub fn delay_task_name(src: &Source) -> String {
    let raw = match src {
        Source::Run { name, .. } => format!("Run {name}"),
        Source::StartupFolder { file, .. } => format!("Startup {file}"),
        Source::Task { path } => format!("Task {}", path.rsplit('\\').next().unwrap_or(path)),
        Source::StoreTask { family, task } => format!("Store {family} {task}"),
        Source::Service { name } => format!("Service {name}"),
        _ => "x".into(),
    };
    let clean: String = raw.chars().map(|c| if c.is_alphanumeric() || " .-_".contains(c) { c } else { '_' }).collect();
    format!("Delay - {clean}")
}

fn source_key(src: &Source) -> String {
    serde_json::to_string(src).unwrap_or_default()
}

/// The Afinador switched this entry off (or delayed it) and keeps what to put back.
pub fn changed_by_us(store: &crate::backup::Store, e: &Entry) -> bool {
    store.startup.contains_key(&source_key(&e.source))
}

fn source_needs_admin(src: &Source) -> bool {
    match src {
        Source::Run { hive, .. } | Source::RunOnce { hive, .. } | Source::RunPolicy { hive, .. } => *hive == Hive::Lm,
        Source::StartupFolder { common, .. } => *common,
        Source::Task { .. } | Source::Service { .. } => true,
        Source::StoreTask { .. } | Source::BrowserBackground { .. } => false,
    }
}

/// Every change made from the background list, as "put it back" changes (for "undo everything").
pub fn restore_all_changes(store: &crate::backup::Store) -> Vec<Change> {
    store
        .startup
        .keys()
        .filter_map(|k| serde_json::from_str::<Source>(k).ok())
        .map(|source| Change {
            entry: Entry {
                needs_admin: source_needs_admin(&source),
                source,
                command: String::new(),
                target: String::new(),
                enabled: false,
                delayed_task: None,
                switchable: true,
            },
            action: Action::Restore,
        })
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    /// switch the automatic start off
    Disable,
    /// switch it off and start it `minutes` after sign-in instead
    Delay { minutes: u32 },
    /// put it back as it was
    Restore,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Change {
    pub entry: Entry,
    pub action: Action,
}

#[derive(Serialize, Deserialize)]
enum Saved {
    Approved { hive: Hive, sub: String, name: String, before: Option<Raw> },
    TaskEnabled { path: String, before: bool },
    Service { name: String, start: u32, delayed: bool },
    StoreState { path: String, before: Option<Raw> },
}

fn filetime_now() -> [u8; 8] {
    procs::now_filetime().to_le_bytes()
}

fn disabled_bytes() -> Raw {
    let mut b = vec![0x03, 0, 0, 0];
    b.extend_from_slice(&filetime_now());
    Raw { vtype: 3, bytes: b }
}

fn switch_off(e: &Entry) -> Result<Saved, String> {
    match &e.source {
        Source::Run { hive, wow32, name } => {
            let sub = approved_sub(*hive, *wow32).to_string();
            let path = format!("{APPROVED}\\{sub}");
            let before = reg::read(*hive, &path, name);
            reg::write(*hive, &path, name, &disabled_bytes()).map_err(|x| x.to_string())?;
            Ok(Saved::Approved { hive: *hive, sub, name: name.clone(), before })
        }
        Source::StartupFolder { common, file } => {
            let hive = if *common { Hive::Lm } else { Hive::Cu };
            let path = format!("{APPROVED}\\StartupFolder");
            let before = reg::read(hive, &path, file);
            reg::write(hive, &path, file, &disabled_bytes()).map_err(|x| x.to_string())?;
            Ok(Saved::Approved { hive, sub: "StartupFolder".into(), name: file.clone(), before })
        }
        Source::Task { path } => {
            let before = tasks::is_enabled(path).unwrap_or(true);
            tasks::set_enabled(path, false)?;
            Ok(Saved::TaskEnabled { path: path.clone(), before })
        }
        Source::Service { name } => {
            let (start, delayed) = svc::start_type(name).ok_or("service not found")?;
            svc::set_start(name, svc::MANUAL, false)?;
            Ok(Saved::Service { name: name.clone(), start, delayed })
        }
        Source::StoreTask { family, task } => {
            let path = format!("{APPMODEL}\\{family}\\{task}");
            let before = reg::read(Hive::Cu, &path, "State");
            reg::write(Hive::Cu, &path, "State", &Raw::dword(1)).map_err(|x| x.to_string())?;
            Ok(Saved::StoreState { path, before })
        }
        Source::BrowserBackground { .. } => Err("browser settings are changed in the browser itself".into()),
        Source::RunOnce { .. } | Source::RunPolicy { .. } => Err("this kind of entry cannot be switched off here".into()),
    }
}

fn put_back(s: &Saved) -> Result<(), String> {
    match s {
        Saved::Approved { hive, sub, name, before } => {
            reg::restore(*hive, &format!("{APPROVED}\\{sub}"), name, before).map_err(|x| x.to_string())
        }
        Saved::TaskEnabled { path, before } => tasks::set_enabled(path, *before),
        Saved::Service { name, start, delayed } => svc::set_start(name, *start, *delayed),
        Saved::StoreState { path, before } => reg::restore(Hive::Cu, path, "State", before).map_err(|x| x.to_string()),
    }
}

/// What "switched on" means for an entry when there is nothing saved (changed by something else before).
fn switch_on_default(e: &Entry) -> Result<(), String> {
    match &e.source {
        Source::Run { hive, wow32, name } => {
            reg::delete(*hive, &format!("{APPROVED}\\{}", approved_sub(*hive, *wow32)), name).map_err(|x| x.to_string())
        }
        Source::StartupFolder { common, file } => {
            let hive = if *common { Hive::Lm } else { Hive::Cu };
            reg::delete(hive, &format!("{APPROVED}\\StartupFolder"), file).map_err(|x| x.to_string())
        }
        Source::Task { path } => tasks::set_enabled(path, true),
        Source::Service { name } => svc::set_start(name, svc::AUTO, false),
        Source::StoreTask { family, task } => {
            reg::write(Hive::Cu, &format!("{APPMODEL}\\{family}\\{task}"), "State", &Raw::dword(2)).map_err(|x| x.to_string())
        }
        _ => Ok(()),
    }
}

/// The command to run for a delayed copy: program and arguments.
fn delayed_command(e: &Entry) -> Option<(String, String)> {
    match &e.source {
        Source::Run { .. } | Source::StartupFolder { .. } => {
            let (exe, args) = fileinfo::split_command(&e.command);
            Some((exe, args))
        }
        Source::Task { path } => {
            let t = tasks::list().into_iter().find(|t| &t.path == path)?;
            Some((t.command, t.arguments))
        }
        _ => None,
    }
}

/// Applies one change from the background list, saving what was there into the backup store.
pub fn apply(change: &Change, store: &mut crate::backup::Store) -> Result<(), String> {
    let key = source_key(&change.entry.source);
    match &change.action {
        Action::Disable | Action::Delay { .. } => {
            if !store.startup.contains_key(&key) {
                let saved = switch_off(&change.entry)?;
                store.startup.insert(key.clone(), crate::backup::Store::entry(serde_json::to_value(&saved).unwrap()));
                store.save()?;
            } else {
                switch_off(&change.entry)?;
            }
            if let Action::Delay { minutes } = change.action {
                let (exe, args) = delayed_command(&change.entry).ok_or("this entry cannot be delayed")?;
                let wd = std::path::Path::new(&exe).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                let name = delay_task_name(&change.entry.source);
                let user = crate::job::target_user();
                let path = tasks::create_logon_task(
                    &name,
                    &user,
                    &exe,
                    &args,
                    &format!("PT{}M", minutes.max(1)),
                    &wd,
                    "Started later by the Afinador (the original automatic start is switched off).",
                )?;
                let mut e = store.startup.get(&key).cloned().unwrap();
                if let serde_json::Value::Object(_) = e.saved {
                    e.saved = serde_json::json!({ "saved": e.saved, "delay_task": path });
                } else {
                    e.saved = serde_json::json!({ "saved": e.saved, "delay_task": path });
                }
                store.startup.insert(key, e);
                store.save()?;
            }
            Ok(())
        }
        Action::Restore => {
            let entry = store.startup.get(&key).cloned();
            match entry {
                Some(e) => {
                    let (saved, task) = match e.saved.get("delay_task") {
                        Some(t) => (e.saved.get("saved").cloned().unwrap_or_default(), t.as_str().map(|s| s.to_string())),
                        None => (e.saved.clone(), None),
                    };
                    if let Some(t) = task {
                        tasks::delete(&t)?;
                    }
                    let s: Saved = serde_json::from_value(saved).map_err(|x| x.to_string())?;
                    put_back(&s)?;
                }
                None => {
                    if let Some(t) = &change.entry.delayed_task {
                        tasks::delete(t)?;
                    }
                    switch_on_default(&change.entry)?;
                }
            }
            store.startup.remove(&key);
            store.save()
        }
    }
}

/// Lets a Store app run in the background again, or stops it (Settings > Apps > Advanced > Background).
pub fn set_background_permission(family: &str, allow: bool) -> Result<(), String> {
    let path = format!("{BG_ACCESS}\\{family}");
    if allow {
        reg::delete(Hive::Cu, &path, "Disabled").map_err(|e| e.to_string())?;
        reg::delete(Hive::Cu, &path, "DisabledByUser").map_err(|e| e.to_string())
    } else {
        reg::write(Hive::Cu, &path, "Disabled", &Raw::dword(1)).map_err(|e| e.to_string())?;
        reg::write(Hive::Cu, &path, "DisabledByUser", &Raw::dword(1)).map_err(|e| e.to_string())
    }
}

/// Closes a program now: asks its windows to close, waits, then ends what is left. Antivirus self-protection
/// refuses, which is reported as an error.
pub fn close_now(pids: &[u32]) -> Result<Txt, Txt> {
    crate::closewin::ask_close(pids);
    std::thread::sleep(std::time::Duration::from_millis(2500));
    let alive: HashSet<u32> = procs::snapshot().iter().map(|p| p.pid).collect();
    let mut denied = 0;
    for p in pids.iter().filter(|p| alive.contains(p)) {
        if procs::terminate(*p).is_err() {
            denied += 1;
        }
    }
    if denied > 0 {
        Err(Txt::new(
            format!("{denied} processo(s) recusaram fechar (proteção do próprio programa ou precisa de administrador)."),
            format!("{denied} process(es) refused to close (the program's own protection, or it needs admin)."),
        ))
    } else {
        Ok(Txt::new("Fechado.", "Closed."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        let r = vec!["c:\\program files (x86)".to_string(), "c:\\program files".to_string()];
        assert_eq!(program_key("C:\\Program Files (x86)\\Steam\\bin\\cef\\steamwebhelper.exe", &r), "c:\\program files (x86)\\steam");
        let k = program_key("C:\\Program Files\\WindowsApps\\AppleInc.iCloud_15.0.0.0_x64__nzyj5cx40ttqa\\iCloud\\iCloudHome.exe", &{
            let mut v = r.clone();
            v.insert(0, "c:\\program files\\windowsapps".into());
            v
        });
        assert_eq!(k, "pkg:appleinc.icloud");
        assert_eq!(program_key("D:\\SteamLibrary\\steamapps\\common\\wallpaper_engine\\wallpaper32.exe", &r), "d:\\steamlibrary\\steamapps\\common\\wallpaper_engine");
        assert_eq!(program_key("C:\\x\\_npx\\ab\\node_modules\\@scope\\pkg\\dist\\i.js", &r), "c:\\x\\_npx\\ab\\node_modules\\@scope\\pkg");
    }

    #[test]
    fn prints_inventory() {
        let inv = inventory(500);
        let mut v = inv.programs.clone();
        v.sort_by(|a, b| b.ram.cmp(&a.ram));
        for p in v.iter().take(40) {
            eprintln!(
                "{:>8} MB {:5.1}% {:?} auto={} win={} tray={} | {} | {} | {}",
                p.ram / 1048576, p.cpu, p.class, p.autostarts(), p.with_windows, p.tray, p.name, p.publisher,
                p.entries.iter().map(|e| format!("{:?}", e.source).chars().take(60).collect::<String>()).collect::<Vec<_>>().join(" ; ")
            );
        }
        eprintln!("windows {} MB, in use {} / {} MB, programs {}", inv.windows_ram / 1048576, inv.ram_in_use / 1048576, inv.ram_total / 1048576, inv.programs.len());
    }

    #[test]
    fn delay_name_is_safe() {
        let n = delay_task_name(&Source::Run { hive: Hive::Cu, wow32: false, name: "Steam: \"x\"".into() });
        assert!(!n.contains('"') && !n.contains(':'));
    }
}
