//! Diagnostics: things the Afinador only reads and explains (BIOS settings, hardware, antivirus). It never
//! changes any of these.

use crate::custom::{self, human, human_pt};
use crate::model::Txt;
use crate::reg::{self, Hive};
use serde::Serialize;
use std::collections::HashMap;
use wmi::{Variant, WMIConnection};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Level {
    Ok,
    Warn,
    Info,
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
pub struct Diag {
    pub id: &'static str,
    pub level: Level,
    pub title: Txt,
    pub text: Txt,
    /// a Windows page or file to open from the item (ms-settings:..., a folder)
    pub open: Option<String>,
}

fn d(id: &'static str, level: Level, title: Txt, text: Txt) -> Diag {
    Diag { id, level, title, text, open: None }
}

// ---------------------------------------------------------------- WMI helpers

type Row = HashMap<String, Variant>;

fn query(ns: &str, q: &str) -> Vec<Row> {
    let Ok(con) = WMIConnection::with_namespace_path(ns) else { return vec![] };
    con.raw_query::<Row>(q).unwrap_or_default()
}

fn vstr(r: &Row, k: &str) -> String {
    match r.get(k) {
        Some(Variant::String(s)) => s.clone(),
        Some(Variant::UI4(n)) => n.to_string(),
        Some(Variant::UI8(n)) => n.to_string(),
        Some(Variant::I4(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn vnum(r: &Row, k: &str) -> Option<u64> {
    match r.get(k)? {
        Variant::UI1(n) => Some(*n as u64),
        Variant::UI2(n) => Some(*n as u64),
        Variant::UI4(n) => Some(*n as u64),
        Variant::UI8(n) => Some(*n),
        Variant::I2(n) => Some(*n as u64),
        Variant::I4(n) => Some(*n as u64),
        Variant::I8(n) => Some(*n as u64),
        Variant::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn vbool(r: &Row, k: &str) -> Option<bool> {
    match r.get(k)? {
        Variant::Bool(b) => Some(*b),
        _ => None,
    }
}

// ---------------------------------------------------------------- antivirus

#[derive(Clone, Debug, Serialize)]
pub struct Antivirus {
    pub name: String,
    pub product_exe: String,
    pub reporting_exe: String,
    /// 0 on, 1 off, 2 snoozed, 3 expired (Security Center), None if unknown
    pub state: Option<i32>,
    pub defender: bool,
}

static AV_CACHE: std::sync::Mutex<Option<(std::time::Instant, Vec<Antivirus>)>> = std::sync::Mutex::new(None);

/// Antivirus products registered in Windows Security Center, with their state from the documented WSC API.
pub fn antivirus_products() -> Vec<Antivirus> {
    {
        let g = AV_CACHE.lock().unwrap();
        if let Some((t, v)) = g.as_ref() {
            if t.elapsed().as_secs() < 30 {
                return v.clone();
            }
        }
    }
    let mut out: Vec<Antivirus> = query("ROOT\\SecurityCenter2", "SELECT displayName, pathToSignedProductExe, pathToSignedReportingExe FROM AntiVirusProduct")
        .iter()
        .map(|r| {
            let name = vstr(r, "displayName");
            Antivirus {
                defender: name.to_ascii_lowercase().contains("defender"),
                name,
                product_exe: vstr(r, "pathToSignedProductExe"),
                reporting_exe: vstr(r, "pathToSignedReportingExe"),
                state: None,
            }
        })
        .collect();
    for (name, state) in wsc_states() {
        if let Some(a) = out.iter_mut().find(|a| a.name == name) {
            a.state = Some(state);
        }
    }
    *AV_CACHE.lock().unwrap() = Some((std::time::Instant::now(), out.clone()));
    out
}

fn wsc_states() -> Vec<(String, i32)> {
    use windows::Win32::System::Com::*;
    use windows::Win32::System::SecurityCenter::*;
    crate::tasks::com_init();
    let mut v = vec![];
    unsafe {
        let Ok(list) = CoCreateInstance::<_, IWSCProductList>(&WSCProductList, None, CLSCTX_INPROC_SERVER) else { return v };
        if list.Initialize(WSC_SECURITY_PROVIDER_ANTIVIRUS).is_err() {
            return v;
        }
        let n = list.Count().unwrap_or(0);
        for i in 0..n {
            if let Ok(p) = list.get_Item(i as u32) {
                let name = p.ProductName().map(|b| b.to_string()).unwrap_or_default();
                let st = p.ProductState().map(|s| s.0).unwrap_or(-1);
                v.push((name, st));
            }
        }
    }
    v
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct DefenderStatus {
    pub mode: String,
    pub realtime: Option<bool>,
}

pub fn defender_status() -> DefenderStatus {
    let rows = query("ROOT\\Microsoft\\Windows\\Defender", "SELECT AMRunningMode, RealTimeProtectionEnabled FROM MSFT_MpComputerStatus");
    match rows.first() {
        Some(r) => DefenderStatus { mode: vstr(r, "AMRunningMode"), realtime: vbool(r, "RealTimeProtectionEnabled") },
        None => DefenderStatus::default(),
    }
}

fn antivirus_diag() -> Diag {
    let avs = antivirus_products();
    let def = defender_status();
    let msmpeng: u64 = crate::procs::snapshot().iter().filter(|p| p.name.eq_ignore_ascii_case("MsMpEng.exe")).map(|p| p.private_ws).sum();
    let others_on: Vec<&Antivirus> = avs.iter().filter(|a| !a.defender && a.state == Some(0)).collect();
    let others_off: Vec<&Antivirus> = avs.iter().filter(|a| !a.defender && a.state.is_some() && a.state != Some(0)).collect();
    let def_active = def.mode.eq_ignore_ascii_case("Normal") && def.realtime == Some(true);
    let ram = if msmpeng > 0 { format!(" ({})", human(msmpeng)) } else { String::new() };
    let ram_pt = ram.replace('.', ",");
    let mut x = if !others_on.is_empty() && def_active {
        let n = others_on.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
        d(
            "antivirus",
            Level::Warn,
            Txt::new("Dois antivírus trabalhando", "Two antivirus programs working"),
            Txt::new(
                format!("{n} está ligado e o Defender também está em tempo real{ram_pt}. Normalmente o Windows desliga o Defender sozinho quando outro antivírus assume; se não desligou, confira na Segurança do Windows se a \"verificação periódica\" está ativa. O Afinador nunca mexe no Defender."),
                format!("{n} is on and Defender is also running in real time{ram}. Windows normally turns Defender off by itself when another antivirus takes over; if it didn't, check \"periodic scanning\" in Windows Security. The Afinador never touches Defender."),
            ),
        )
    } else if !others_on.is_empty() {
        let n = others_on.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
        d("antivirus", Level::Ok, Txt::new("Antivírus", "Antivirus"), Txt::new(
            format!("{n} protege o PC; o Defender está em modo {} (é o normal com outro antivírus).", if def.mode.is_empty() { "desconhecido".into() } else { def.mode.clone() }),
            format!("{n} protects the PC; Defender is in {} mode (normal with another antivirus).", if def.mode.is_empty() { "unknown".into() } else { def.mode.clone() }),
        ))
    } else if !others_off.is_empty() && def_active {
        let n = others_off.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
        d("antivirus", Level::Info, Txt::new("Antivírus", "Antivirus"), Txt::new(
            format!("{n} está instalado, mas o Windows diz que ele não está dando proteção em tempo real. Quem protege é o Defender{ram_pt}: a memória dele é o custo normal de um antivírus ativo, não dois antivírus brigando."),
            format!("{n} is installed, but Windows says it is not providing real-time protection. Defender is the one protecting{ram}: its memory is the normal cost of an active antivirus, not two antiviruses fighting."),
        ))
    } else if def_active {
        d("antivirus", Level::Ok, Txt::new("Antivírus", "Antivirus"), Txt::new(
            format!("O Defender protege o PC{ram_pt}."),
            format!("Defender protects the PC{ram}."),
        ))
    } else {
        d("antivirus", Level::Warn, Txt::new("Antivírus", "Antivirus"), Txt::new(
            "Não achei antivírus em tempo real ligado. Confira na Segurança do Windows.",
            "No real-time antivirus found on. Check Windows Security.",
        ))
    };
    x.open = Some("windowsdefender:".into());
    x
}

// ---------------------------------------------------------------- memory

#[derive(Clone, Debug, Serialize)]
pub struct Dimm {
    pub maker: String,
    pub part: String,
    pub gb: u64,
    pub speed: u64,
    pub configured: u64,
    pub slot: String,
    pub bank: String,
}

pub fn dimms() -> Vec<Dimm> {
    query("ROOT\\CIMV2", "SELECT Manufacturer, PartNumber, Capacity, Speed, ConfiguredClockSpeed, DeviceLocator, BankLabel FROM Win32_PhysicalMemory")
        .iter()
        .map(|r| Dimm {
            maker: vstr(r, "Manufacturer").trim().to_string(),
            part: vstr(r, "PartNumber").trim().to_string(),
            gb: vnum(r, "Capacity").unwrap_or(0) / (1024 * 1024 * 1024),
            speed: vnum(r, "Speed").unwrap_or(0),
            configured: vnum(r, "ConfiguredClockSpeed").unwrap_or(0),
            slot: vstr(r, "DeviceLocator"),
            bank: vstr(r, "BankLabel"),
        })
        .collect()
}

/// The kit's rated speed read from the part number when it carries it (Corsair CMH32GX5M2B6000C38 -> 6000,
/// G.Skill F5-6000J3038F16G -> 6000).
pub fn rated_from_part(part: &str) -> Option<u64> {
    let b = part.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_digit() && (i == 0 || !b[i - 1].is_ascii_digit()) {
            let mut j = i;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            if j - i == 4 {
                if let Ok(n) = part[i..j].parse::<u64>() {
                    if (3200..=10000).contains(&n) {
                        return Some(n);
                    }
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    None
}

fn channel_of(m: &Dimm) -> Option<String> {
    for s in [&m.slot, &m.bank] {
        let up = s.to_ascii_uppercase();
        if let Some(p) = up.find("CHANNEL") {
            let rest = up[p + 7..].trim_start_matches([' ', '-', '_']);
            if let Some(c) = rest.chars().next() {
                return Some(c.to_string());
            }
        }
    }
    None
}

fn memory_diags(out: &mut Vec<Diag>) {
    let v = dimms();
    if v.is_empty() {
        out.push(d("ram_xmp", Level::Unknown, Txt::new("Memória RAM", "RAM"), Txt::new("O Windows não informou os pentes.", "Windows did not report the modules.")));
        return;
    }
    let total: u64 = v.iter().map(|m| m.gb).sum();
    let conf = v.iter().map(|m| m.configured).min().unwrap_or(0);
    let base = v.iter().map(|m| m.speed).max().unwrap_or(0);
    let rated = v.iter().filter_map(|m| rated_from_part(&m.part)).max();
    let desc = format!("{} × {} GB {}", v.len(), v.first().map(|m| m.gb).unwrap_or(0), v.first().map(|m| m.maker.as_str()).unwrap_or(""));
    let (level, pt, en) = if conf > base && base > 0 {
        (Level::Ok, format!("{desc}, {total} GB a {conf} MT/s: o perfil XMP/EXPO está ligado (o padrão do pente é {base})."), format!("{desc}, {total} GB at {conf} MT/s: the XMP/EXPO profile is on (the module's base is {base})."))
    } else if let Some(r) = rated.filter(|r| *r > conf + 100) {
        (Level::Warn, format!("{desc} rodando a {conf} MT/s, mas o kit é de {r}. Ligue o XMP/EXPO no BIOS para ganhar desempenho de graça."), format!("{desc} running at {conf} MT/s, but the kit is rated {r}. Turn XMP/EXPO on in the BIOS for free performance."))
    } else {
        (Level::Info, format!("{desc} rodando a {conf} MT/s. Se o kit for mais rápido que isso, ligue o XMP/EXPO no BIOS."), format!("{desc} running at {conf} MT/s. If the kit is rated faster, turn XMP/EXPO on in the BIOS."))
    };
    out.push(d("ram_xmp", level, Txt::new("Velocidade da RAM (XMP/EXPO)", "RAM speed (XMP/EXPO)"), Txt::new(pt, en)));

    let chans: Vec<String> = v.iter().filter_map(channel_of).collect();
    let mut distinct = chans.clone();
    distinct.sort();
    distinct.dedup();
    let diag = if chans.len() != v.len() {
        d("ram_channels", Level::Unknown, Txt::new("Canais da RAM", "RAM channels"), Txt::new(
            "Não reconheci os canais pelo que a placa-mãe informa.",
            "Could not tell the channels from what the motherboard reports.",
        ))
    } else if v.len() >= 2 && distinct.len() == 1 {
        d("ram_channels", Level::Warn, Txt::new("Canais da RAM", "RAM channels"), Txt::new(
            "Os pentes estão no mesmo canal: a memória roda com metade da banda. Veja no manual da placa-mãe quais slots usar (geralmente A2 e B2).",
            "The modules share one channel: memory runs at half bandwidth. Check the motherboard manual for the right slots (usually A2 and B2).",
        ))
    } else if v.len() == 1 {
        d("ram_channels", Level::Warn, Txt::new("Canais da RAM", "RAM channels"), Txt::new(
            "Um pente só: canal único, metade da banda de memória. Dois pentes iguais em canais diferentes rendem mais em jogo.",
            "A single module: single channel, half the memory bandwidth. Two matching modules in different channels do better in games.",
        ))
    } else {
        d("ram_channels", Level::Ok, Txt::new("Canais da RAM", "RAM channels"), Txt::new(
            format!("{} canais em uso.", distinct.len()),
            format!("{} channels in use.", distinct.len()),
        ))
    };
    out.push(diag);
}

// ---------------------------------------------------------------- GPU devices (PCIe link, driver)

#[derive(Clone, Debug, Default, Serialize)]
pub struct GpuDevice {
    pub name: String,
    pub driver_version: String,
    /// unix seconds
    pub driver_date: Option<i64>,
    pub link: Option<(u32, u32, u32, u32)>,
}

pub fn gpu_devices() -> Vec<GpuDevice> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::*;
    use windows::Win32::Devices::Properties::DEVPROPTYPE;
    use windows::Win32::Foundation::DEVPROPKEY;
    let key = |f: u128, pid: u32| DEVPROPKEY { fmtid: windows::core::GUID::from_u128(f), pid };
    let drv = 0xa8b865dd_2e3d_4094_ad97_e593a70c75d6;
    let pci = 0x3ab22e31_8264_4b4e_9af5_a8d2d8e33e62;
    let mut out = vec![];
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(Some(&GUID_DEVCLASS_DISPLAY), windows::core::PCWSTR::null(), None, DIGCF_PRESENT) else { return out };
        let mut i = 0;
        loop {
            let mut data = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, i, &mut data).is_err() {
                break;
            }
            i += 1;
            let get = |k: &DEVPROPKEY| -> Option<Vec<u8>> {
                let mut t = DEVPROPTYPE::default();
                let mut need = 0u32;
                let _ = SetupDiGetDevicePropertyW(set, &data, k, &mut t, None, Some(&mut need), 0);
                if need == 0 {
                    return None;
                }
                let mut buf = vec![0u8; need as usize];
                SetupDiGetDevicePropertyW(set, &data, k, &mut t, Some(&mut buf), None, 0).ok()?;
                Some(buf)
            };
            let s = |b: Option<Vec<u8>>| -> String {
                b.map(|b| {
                    let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
                    String::from_utf16_lossy(&w)
                })
                .unwrap_or_default()
            };
            let u = |b: Option<Vec<u8>>| -> Option<u32> { b.filter(|b| b.len() >= 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) };
            let name = s(get(&key(drv, 4)));
            let version = s(get(&key(drv, 3)));
            let date = get(&key(drv, 2)).filter(|b| b.len() >= 8).map(|b| {
                let ft = i64::from_le_bytes(b[..8].try_into().unwrap());
                ft / 10_000_000 - 11_644_473_600
            });
            let link = match (u(get(&key(pci, 9))), u(get(&key(pci, 10))), u(get(&key(pci, 11))), u(get(&key(pci, 12)))) {
                (Some(cs), Some(cw), Some(ms), Some(mw)) => Some((cs, cw, ms, mw)),
                _ => None,
            };
            out.push(GpuDevice { name, driver_version: version, driver_date: date, link });
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out
}

fn gpu_diags(out: &mut Vec<Diag>) {
    let devs = gpu_devices();
    let main = custom::main_gpu();
    // the card games run on: matched by name with the DXGI adapter that has the most video memory
    let main_dev = main.as_ref().and_then(|g| devs.iter().find(|d| d.name == g.name)).or_else(|| devs.iter().find(|d| d.link.is_some()));
    let now = crate::backup::now() as i64;
    let real: Vec<String> = custom::gpus().iter().filter(|g| !g.software).map(|g| g.name.clone()).collect();
    for dev in devs.iter().filter(|d| real.contains(&d.name)) {
        if let Some(t) = dev.driver_date {
            let days = (now - t).max(0) / 86400;
            let is_main = main_dev.map(|m| m.name == dev.name).unwrap_or(false);
            let level = if days > 180 && is_main { Level::Warn } else { Level::Ok };
            out.push(Diag {
                id: "gpu_driver_age",
                level,
                title: Txt::new(format!("Driver de vídeo: {}", dev.name), format!("Video driver: {}", dev.name)),
                text: Txt::new(
                    format!("Versão {}, de {} dias atrás.{}", dev.driver_version, days, if level == Level::Warn { " Vale atualizar pelo site ou app do fabricante." } else { "" }),
                    format!("Version {}, {} days old.{}", dev.driver_version, days, if level == Level::Warn { " Worth updating from the maker's site or app." } else { "" }),
                ),
                open: None,
            });
        }
    }
    if let Some(dev) = main_dev {
        if let Some((cs, cw, ms, mw)) = dev.link {
            let level = if cw < mw { Level::Warn } else { Level::Ok };
            let (pt, en) = if cw < mw {
                (
                    format!("A placa está em x{cw}, mas aceita x{mw}. Confira se ela está no slot principal (o de cima, ligado ao processador) e se nada divide as linhas com ela."),
                    format!("The card runs at x{cw} but supports x{mw}. Check it is in the main slot (the top one, wired to the CPU) and that nothing shares its lanes."),
                )
            } else {
                (
                    format!("x{cw} de x{mw}, PCIe {cs} (máximo {ms}). A geração cai sozinha quando a placa está parada; isso é normal."),
                    format!("x{cw} of x{mw}, PCIe {cs} (max {ms}). The generation drops by itself when the card is idle; that is normal."),
                )
            };
            out.push(d("pcie_link", level, Txt::new("Ligação PCIe da placa de vídeo", "Graphics card PCIe link"), Txt::new(pt, en)));
        }
    }
    // Resizable BAR: NVIDIA's own tool reports the BAR1 window; 256 MB means off
    let smi = crate::fileinfo::expand_env("%SystemRoot%\\System32\\nvidia-smi.exe");
    if std::path::Path::new(&smi).exists() {
        let out_txt = std::process::Command::new(&smi).args(["-q", "-d", "MEMORY"]).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
        let bar1 = out_txt
            .split("BAR1 Memory Usage")
            .nth(1)
            .and_then(|s| s.lines().find(|l| l.trim_start().starts_with("Total")))
            .and_then(|l| l.split(':').nth(1))
            .and_then(|s| s.trim().split_whitespace().next())
            .and_then(|n| n.parse::<u64>().ok());
        let diag = match bar1 {
            Some(mb) if mb > 256 => d("resizable_bar", Level::Ok, Txt::new("Resizable BAR", "Resizable BAR"), Txt::new(
                format!("Ligado: o processador enxerga {mb} MB da memória da placa de uma vez."),
                format!("On: the CPU sees {mb} MB of the card's memory at once."),
            )),
            Some(mb) => d("resizable_bar", Level::Warn, Txt::new("Resizable BAR", "Resizable BAR"), Txt::new(
                format!("Desligado (janela de {mb} MB). Ligue \"Re-Size BAR\" e \"Above 4G Decoding\" no BIOS; alguns jogos ganham FPS."),
                format!("Off ({mb} MB window). Turn on \"Re-Size BAR\" and \"Above 4G Decoding\" in the BIOS; some games gain FPS."),
            )),
            None => d("resizable_bar", Level::Unknown, Txt::new("Resizable BAR", "Resizable BAR"), Txt::new("O nvidia-smi não respondeu.", "nvidia-smi did not answer.")),
        };
        out.push(diag);
    } else {
        out.push(d("resizable_bar", Level::Unknown, Txt::new("Resizable BAR", "Resizable BAR"), Txt::new(
            "Só sei conferir em placa NVIDIA. Veja no painel do fabricante da placa.",
            "I can only check it on NVIDIA cards. See your card maker's panel.",
        )));
    }
    let mut seen = std::collections::HashSet::new();
    for g in custom::gpus().iter().filter(|g| !g.software && seen.insert(g.name.clone())) {
        let (level, pt, en) = match g.hags {
            Some((true, true, _)) => (Level::Ok, "Ligado.", "On."),
            Some((true, false, _)) => (Level::Warn, "Desligado. O item \"Agendamento de GPU\" em Jogos liga.", "Off. The \"GPU scheduling\" item in Games turns it on."),
            Some((false, _, _)) => (Level::Info, "Esta placa não suporta.", "This card does not support it."),
            None => (Level::Unknown, "O driver não informou.", "The driver did not report it."),
        };
        out.push(d("hags_status", level, Txt::new(format!("Agendamento de GPU: {}", g.name), format!("GPU scheduling: {}", g.name)), Txt::new(pt, en)));
    }
}

// ---------------------------------------------------------------- displays

#[derive(Clone, Debug, Serialize)]
pub struct Display {
    pub monitor: String,
    pub adapter: String,
    pub width: u32,
    pub height: u32,
    pub hz: u32,
    pub max_hz: u32,
}

pub fn displays() -> Vec<Display> {
    use windows::Win32::Graphics::Gdi::*;
    let mut out = vec![];
    unsafe {
        let mut i = 0;
        loop {
            let mut dd = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
            if !EnumDisplayDevicesW(windows::core::PCWSTR::null(), i, &mut dd, 0).as_bool() {
                break;
            }
            i += 1;
            if (dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP).0 == 0 {
                continue;
            }
            let dev = windows::core::PCWSTR(dd.DeviceName.as_ptr());
            let adapter = String::from_utf16_lossy(&dd.DeviceString).trim_end_matches('\0').to_string();
            let mut mon = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
            let monitor = if EnumDisplayDevicesW(dev, 0, &mut mon, 0).as_bool() {
                String::from_utf16_lossy(&mon.DeviceString).trim_end_matches('\0').to_string()
            } else {
                String::new()
            };
            let mut cur = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
            if !EnumDisplaySettingsExW(dev, ENUM_CURRENT_SETTINGS, &mut cur, ENUM_DISPLAY_SETTINGS_FLAGS(0)).as_bool() {
                continue;
            }
            let mut max = cur.dmDisplayFrequency;
            let mut m = 0u32;
            loop {
                let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
                if !EnumDisplaySettingsExW(dev, ENUM_DISPLAY_SETTINGS_MODE(m), &mut dm, ENUM_DISPLAY_SETTINGS_FLAGS(0)).as_bool() {
                    break;
                }
                m += 1;
                if dm.dmPelsWidth == cur.dmPelsWidth && dm.dmPelsHeight == cur.dmPelsHeight && dm.dmDisplayFrequency > max {
                    max = dm.dmDisplayFrequency;
                }
            }
            out.push(Display { monitor, adapter, width: cur.dmPelsWidth, height: cur.dmPelsHeight, hz: cur.dmDisplayFrequency, max_hz: max });
        }
    }
    out
}

fn display_diags(out: &mut Vec<Diag>) {
    for s in displays() {
        let level = if s.hz + 1 < s.max_hz { Level::Warn } else { Level::Ok };
        let tail_pt = if level == Level::Warn { format!(" O monitor aceita {} Hz: troque em Configurações > Sistema > Tela > Tela avançada.", s.max_hz) } else { String::new() };
        let tail_en = if level == Level::Warn { format!(" The monitor supports {} Hz: change it in Settings > System > Display > Advanced display.", s.max_hz) } else { String::new() };
        let mut x = d(
            "display_refresh",
            level,
            Txt::new(format!("Tela {} × {}", s.width, s.height), format!("Display {} × {}", s.width, s.height)),
            Txt::new(
                format!("{} Hz (máximo {} Hz), ligada na {}.{tail_pt}", s.hz, s.max_hz, s.adapter),
                format!("{} Hz (max {} Hz), connected to the {}.{tail_en}", s.hz, s.max_hz, s.adapter),
            ),
        );
        if level == Level::Warn {
            x.open = Some("ms-settings:display-advanced".into());
        }
        out.push(x);
    }
}

// ---------------------------------------------------------------- disks

fn disk_diags(out: &mut Vec<Diag>) {
    use windows::Win32::Storage::FileSystem::*;
    unsafe {
        let mask = GetLogicalDrives();
        for i in 0..26u32 {
            if mask & (1 << i) == 0 {
                continue;
            }
            let root = format!("{}:\\", (b'A' + i as u8) as char);
            let h = windows::core::HSTRING::from(root.as_str());
            if GetDriveTypeW(&h) != 3 {
                continue; // fixed drives only
            }
            let (mut free, mut total) = (0u64, 0u64);
            if GetDiskFreeSpaceExW(&h, Some(&mut free), Some(&mut total), None).is_err() || total == 0 {
                continue;
            }
            let pct = free as f64 * 100.0 / total as f64;
            let level = if pct < 10.0 || free < 20 * 1024 * 1024 * 1024 { Level::Warn } else { Level::Ok };
            let mut x = d(
                "disk_free",
                level,
                Txt::new(format!("Disco {}", &root[..2]), format!("Drive {}", &root[..2])),
                Txt::new(
                    format!("{} livres de {} ({pct:.0}%).{}", human_pt(free), human_pt(total), if level == Level::Warn { " Disco quase cheio deixa o Windows e jogos mais lentos para gravar." } else { "" }),
                    format!("{} free of {} ({pct:.0}%).{}", human(free), human(total), if level == Level::Warn { " A nearly full drive slows Windows and game writes." } else { "" }),
                ),
            );
            if level == Level::Warn {
                x.open = Some("ms-settings:storagesense".into());
            }
            out.push(x);
        }
    }
}

// ---------------------------------------------------------------- system

fn build() -> (u32, u32) {
    let k = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let b = reg::read_string(Hive::Lm, k, "CurrentBuild").and_then(|s| s.parse().ok()).unwrap_or(0);
    let ubr = reg::read_dword(Hive::Lm, k, "UBR").unwrap_or(0);
    (b, ubr)
}

fn cpu_name() -> String {
    reg::read_string(Hive::Lm, "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString").unwrap_or_default().trim().to_string()
}

fn power_diag() -> Diag {
    let (b, ubr) = build();
    let cpu = cpu_name();
    let arrow = cpu.contains("Core(TM) Ultra") && (cpu.contains(" 2") || cpu.contains("Ultra 9 2") || cpu.contains("Ultra 7 2") || cpu.contains("Ultra 5 2"));
    let plan = custom::active_plan();
    let name = plan.as_ref().map(|p| p.1.clone()).unwrap_or_default();
    let guid = plan.as_ref().map(|p| p.0.clone()).unwrap_or_default();
    let fixed = b > 26100 || (b == 26100 && ubr >= 2314);
    let (level, pt, en) = if arrow && guid != custom::BALANCED {
        (
            Level::Info,
            format!("Plano ativo: {name}. No {cpu} com Windows {} a Intel recomenda o Equilibrado, e testes mostram o mesmo desempenho. Não é defeito; o item \"Plano Equilibrado\" em Jogos troca, e o teste de desempenho mostra se muda algo aqui.", if fixed { "atualizado" } else { "sem a correção de energia (build anterior a 26100.2314)" }),
            format!("Active plan: {name}. On the {cpu} with {} Windows, Intel recommends Balanced and tests show the same performance. Not a fault; the \"Balanced plan\" item in Games switches it, and the benchmark shows whether anything changes here.", if fixed { "an updated" } else { "a pre-fix (before build 26100.2314)" }),
        )
    } else {
        (Level::Ok, format!("Plano ativo: {name}."), format!("Active plan: {name}."))
    };
    let mut x = d("power_plan", level, Txt::new("Plano de energia", "Power plan"), Txt::new(pt, en));
    x.open = Some("ms-settings:powersleep".into());
    x
}

fn vbs_diag() -> Diag {
    let rows = query("ROOT\\Microsoft\\Windows\\DeviceGuard", "SELECT SecurityServicesRunning FROM Win32_DeviceGuard");
    let hvci = rows.first().and_then(|r| match r.get("SecurityServicesRunning") {
        Some(Variant::Array(a)) => Some(a.iter().any(|v| matches!(v, Variant::UI4(2) | Variant::I4(2)))),
        _ => None,
    });
    match hvci {
        Some(true) => d("vbs", Level::Info, Txt::new("Integridade de Memória", "Memory Integrity"), Txt::new(
            "Ligada. Custa uns poucos por cento de FPS, mas impede driver malicioso no núcleo do Windows. O Afinador não desliga (veja \"O que não fazemos\").",
            "On. It costs a few percent FPS, but it stops malicious drivers in the Windows kernel. The Afinador doesn't turn it off (see \"What we don't do\").",
        )),
        Some(false) => d("vbs", Level::Info, Txt::new("Integridade de Memória", "Memory Integrity"), Txt::new("Desligada.", "Off.")),
        None => d("vbs", Level::Unknown, Txt::new("Integridade de Memória", "Memory Integrity"), Txt::new("O Windows não informou.", "Windows did not report it.")),
    }
}

fn dnd_diag() -> Diag {
    let mut x = d("game_dnd", Level::Info, Txt::new("Não perturbe ao jogar", "Do not disturb while gaming"), Txt::new(
        "O Windows pode silenciar notificações sozinho durante jogos (Configurações > Sistema > Notificações > ligar o Não perturbe automaticamente > \"Ao jogar\"). Essa regra não tem formato documentado, então o Afinador só abre a página.",
        "Windows can silence notifications during games by itself (Settings > System > Notifications > Turn on do not disturb automatically > \"When playing a game\"). That rule has no documented format, so the Afinador only opens the page.",
    ));
    x.open = Some("ms-settings:notifications".into());
    x
}

fn shader_diag() -> Diag {
    let v = custom::shader_caches();
    let total: u64 = v.iter().map(|x| x.1).sum();
    d("shader_cache", Level::Info, Txt::new("Caches de shader (protegidos)", "Shader caches (protected)"), Txt::new(
        format!("{} em {} pasta(s). A limpeza nunca apaga: os jogos teriam que recompilar e engasgariam.", human_pt(total), v.len()),
        format!("{} in {} folder(s). Cleanup never deletes them: games would have to recompile and stutter.", human(total), v.len()),
    ))
}

/// Everything, in the order the screen shows it.
pub fn all() -> Vec<Diag> {
    let mut out = vec![];
    display_diags(&mut out);
    gpu_diags(&mut out);
    memory_diags(&mut out);
    out.push(power_diag());
    out.push(antivirus_diag());
    disk_diags(&mut out);
    out.push(vbs_diag());
    out.push(dnd_diag());
    out.push(shader_diag());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rated_speed_from_parts() {
        assert_eq!(rated_from_part("CMH32GX5M2B6000C38"), Some(6000));
        assert_eq!(rated_from_part("F5-6000J3038F16G"), Some(6000));
        assert_eq!(rated_from_part("KF560C36"), None);
    }

    #[test]
    fn prints_all() {
        for x in all() {
            eprintln!("{:?} {} | {}", x.level, x.title.pt, x.text.pt);
        }
    }
}
