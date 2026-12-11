//! Windows services through the Service Control Manager (no `sc.exe`, no PowerShell).

use crate::reg::{self, Hive};
use windows::core::{PCWSTR, HSTRING};
use windows::Win32::System::Services::*;

pub const AUTO: u32 = 2;
pub const MANUAL: u32 = 3;
pub const DISABLED: u32 = 4;

#[derive(Clone, Debug)]
pub struct Info {
    pub name: String,
    pub display: String,
    /// 0 boot, 1 system, 2 automatic, 3 manual, 4 disabled
    pub start: u32,
    pub delayed: bool,
    pub running: bool,
    pub pid: u32,
    pub image: String,
    /// SERVICE_WIN32_OWN_PROCESS etc.
    pub kind: u32,
}

const SVC_KEY: &str = "SYSTEM\\CurrentControlSet\\Services";

/// Start type straight from the registry: readable without admin.
pub fn start_type(name: &str) -> Option<(u32, bool)> {
    let path = format!("{SVC_KEY}\\{name}");
    let start = reg::read_dword(Hive::Lm, &path, "Start")?;
    let delayed = reg::read_dword(Hive::Lm, &path, "DelayedAutostart").unwrap_or(0) == 1;
    Some((start, delayed))
}

pub fn exists(name: &str) -> bool {
    reg::key_exists(Hive::Lm, &format!("{SVC_KEY}\\{name}"))
}

struct Handle(SC_HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseServiceHandle(self.0);
        }
    }
}

fn manager(access: u32) -> Result<Handle, String> {
    unsafe { OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), access).map(Handle).map_err(|e| e.message()) }
}

fn open(name: &str, access: u32) -> Result<Handle, String> {
    let m = manager(SC_MANAGER_CONNECT)?;
    unsafe { OpenServiceW(m.0, &HSTRING::from(name), access).map(Handle).map_err(|e| format!("{name}: {}", e.message())) }
}

/// Changes the start type (and the "delayed" flag for automatic). Needs admin.
pub fn set_start(name: &str, start: u32, delayed: bool) -> Result<(), String> {
    let h = open(name, SERVICE_CHANGE_CONFIG | SERVICE_QUERY_CONFIG)?;
    unsafe {
        ChangeServiceConfigW(
            h.0,
            ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
            SERVICE_START_TYPE(start),
            SERVICE_ERROR(SERVICE_NO_CHANGE),
            PCWSTR::null(),
            PCWSTR::null(),
            None,
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
        )
        .map_err(|e| format!("{name}: {}", e.message()))?;
        if start == AUTO {
            let info = SERVICE_DELAYED_AUTO_START_INFO { fDelayedAutostart: delayed.into() };
            ChangeServiceConfig2W(h.0, SERVICE_CONFIG_DELAYED_AUTO_START_INFO, Some(&info as *const _ as *const _))
                .map_err(|e| format!("{name}: {}", e.message()))?;
        }
    }
    Ok(())
}

/// Asks a service to stop and waits up to `wait_ms` for it.
pub fn stop(name: &str, wait_ms: u64) -> Result<(), String> {
    let h = open(name, SERVICE_STOP | SERVICE_QUERY_STATUS)?;
    unsafe {
        let mut st = SERVICE_STATUS::default();
        if let Err(e) = ControlService(h.0, SERVICE_CONTROL_STOP, &mut st) {
            // 1062: not started
            if e.code().0 as u32 != 0x8007_0426 {
                return Err(format!("{name}: {}", e.message()));
            }
            return Ok(());
        }
        let t = std::time::Instant::now();
        while t.elapsed().as_millis() < wait_ms as u128 {
            if !is_running_handle(&h) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
    }
    Ok(())
}

/// Starts a service (no error when it is already running).
pub fn start(name: &str) -> Result<(), String> {
    let h = open(name, SERVICE_START)?;
    unsafe {
        match StartServiceW(h.0, None) {
            Ok(()) => Ok(()),
            // 1056: already running
            Err(e) if e.code().0 as u32 == 0x8007_0420 => Ok(()),
            Err(e) => Err(format!("{name}: {}", e.message())),
        }
    }
}

pub fn is_running(name: &str) -> bool {
    open(name, SERVICE_QUERY_STATUS).map(|h| is_running_handle(&h)).unwrap_or(false)
}

fn is_running_handle(h: &Handle) -> bool {
    unsafe {
        let mut buf = vec![0u8; std::mem::size_of::<SERVICE_STATUS_PROCESS>()];
        let mut need = 0u32;
        if QueryServiceStatusEx(h.0, SC_STATUS_PROCESS_INFO, Some(&mut buf), &mut need).is_ok() {
            let st = &*(buf.as_ptr() as *const SERVICE_STATUS_PROCESS);
            return st.dwCurrentState != SERVICE_STOPPED;
        }
    }
    false
}

/// Every Win32 service with its process id when running.
pub fn list() -> Vec<Info> {
    let mut out = vec![];
    let Ok(m) = manager(SC_MANAGER_ENUMERATE_SERVICE | SC_MANAGER_CONNECT) else { return out };
    unsafe {
        let mut need = 0u32;
        let mut count = 0u32;
        let mut resume = 0u32;
        let _ = EnumServicesStatusExW(
            m.0,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_STATE_ALL,
            None,
            &mut need,
            &mut count,
            Some(&mut resume),
            PCWSTR::null(),
        );
        if need == 0 {
            return out;
        }
        let mut buf = vec![0u8; need as usize + 4096];
        resume = 0;
        if EnumServicesStatusExW(
            m.0,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_STATE_ALL,
            Some(&mut buf),
            &mut need,
            &mut count,
            Some(&mut resume),
            PCWSTR::null(),
        )
        .is_err()
        {
            return out;
        }
        let arr = std::slice::from_raw_parts(buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, count as usize);
        for s in arr {
            let name = s.lpServiceName.to_string().unwrap_or_default();
            let display = s.lpDisplayName.to_string().unwrap_or_default();
            let (start, delayed) = start_type(&name).unwrap_or((3, false));
            let image = reg::read_string(Hive::Lm, &format!("{SVC_KEY}\\{name}"), "ImagePath").unwrap_or_default();
            out.push(Info {
                name,
                display,
                start,
                delayed,
                running: s.ServiceStatusProcess.dwCurrentState != SERVICE_STOPPED,
                pid: s.ServiceStatusProcess.dwProcessId,
                image: crate::fileinfo::expand_env(&image),
                kind: s.ServiceStatusProcess.dwServiceType.0,
            });
        }
    }
    out
}
