//! Every running process with the memory the Task Manager shows ("private working set") and CPU, read in one
//! call to `NtQuerySystemInformation` (no handle per process, so protected antivirus processes count too).

use crate::fileinfo;
use std::collections::HashMap;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::*;

#[repr(C)]
#[allow(non_snake_case)]
struct UnicodeString {
    Length: u16,
    MaximumLength: u16,
    Buffer: *mut u16,
}

#[repr(C)]
#[allow(non_snake_case)]
struct SystemProcessInformation {
    NextEntryOffset: u32,
    NumberOfThreads: u32,
    WorkingSetPrivateSize: i64,
    HardFaultCount: u32,
    NumberOfThreadsHighWatermark: u32,
    CycleTime: u64,
    CreateTime: i64,
    UserTime: i64,
    KernelTime: i64,
    ImageName: UnicodeString,
    BasePriority: i32,
    UniqueProcessId: usize,
    InheritedFromUniqueProcessId: usize,
    HandleCount: u32,
    SessionId: u32,
    UniqueProcessKey: usize,
    PeakVirtualSize: usize,
    VirtualSize: usize,
    PageFaultCount: u32,
    PeakWorkingSetSize: usize,
    WorkingSetSize: usize,
    QuotaPeakPagedPoolUsage: usize,
    QuotaPagedPoolUsage: usize,
    QuotaPeakNonPagedPoolUsage: usize,
    QuotaNonPagedPoolUsage: usize,
    PagefileUsage: usize,
    PeakPagefileUsage: usize,
    PrivatePageCount: usize,
}

#[repr(C)]
#[allow(non_snake_case)]
struct SystemProcessIdInformation {
    ProcessId: usize,
    ImageName: UnicodeString,
}

#[link(name = "ntdll")]
extern "system" {
    fn NtQuerySystemInformation(class: u32, info: *mut core::ffi::c_void, len: u32, ret: *mut u32) -> i32;
}

const SYSTEM_PROCESS_INFORMATION: u32 = 5;
const SYSTEM_PROCESS_ID_INFORMATION: u32 = 88;

#[derive(Clone, Debug)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub session: u32,
    pub name: String,
    /// full path, empty when Windows would not say (the System and Idle pseudo-processes)
    pub path: String,
    /// private working set in bytes (the Task Manager "Memory" column)
    pub private_ws: u64,
    pub working_set: u64,
    /// FILETIME, 100 ns since 1601
    pub create_time: i64,
    /// user + kernel time, 100 ns
    pub cpu_time: i64,
}

fn raw_list() -> Vec<u8> {
    let mut size: u32 = 1 << 20;
    loop {
        let mut buf = vec![0u8; size as usize];
        let mut ret = 0u32;
        let st = unsafe { NtQuerySystemInformation(SYSTEM_PROCESS_INFORMATION, buf.as_mut_ptr() as *mut _, size, &mut ret) };
        if st == 0 {
            buf.truncate(ret.max(1) as usize);
            return buf;
        }
        // STATUS_INFO_LENGTH_MISMATCH
        if st as u32 == 0xC000_0004 {
            size = ret.max(size * 2) + 65536;
            continue;
        }
        return vec![];
    }
}

fn path_by_pid(pid: u32) -> String {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(h);
            if ok {
                return String::from_utf16_lossy(&buf[..len as usize]);
            }
        }
        // protected processes: ask the kernel for the image name, no handle needed
        let mut buf = vec![0u16; 1024];
        let mut info = SystemProcessIdInformation {
            ProcessId: pid as usize,
            ImageName: UnicodeString { Length: 0, MaximumLength: (buf.len() * 2) as u16, Buffer: buf.as_mut_ptr() },
        };
        let st = NtQuerySystemInformation(
            SYSTEM_PROCESS_ID_INFORMATION,
            &mut info as *mut _ as *mut _,
            std::mem::size_of::<SystemProcessIdInformation>() as u32,
            std::ptr::null_mut(),
        );
        if st == 0 && info.ImageName.Length > 0 {
            let s = String::from_utf16_lossy(&buf[..info.ImageName.Length as usize / 2]);
            return fileinfo::nt_to_dos(&s);
        }
    }
    String::new()
}

pub fn snapshot() -> Vec<Proc> {
    let buf = raw_list();
    let mut out = vec![];
    if buf.len() < std::mem::size_of::<SystemProcessInformation>() {
        return out;
    }
    let mut off = 0usize;
    loop {
        let p = unsafe { &*(buf.as_ptr().add(off) as *const SystemProcessInformation) };
        let name = if p.ImageName.Buffer.is_null() || p.ImageName.Length == 0 {
            if p.UniqueProcessId == 0 { "Idle".to_string() } else { "System".to_string() }
        } else {
            let s = unsafe { std::slice::from_raw_parts(p.ImageName.Buffer, p.ImageName.Length as usize / 2) };
            String::from_utf16_lossy(s)
        };
        let pid = p.UniqueProcessId as u32;
        out.push(Proc {
            pid,
            ppid: p.InheritedFromUniqueProcessId as u32,
            session: p.SessionId,
            name,
            path: String::new(),
            private_ws: p.WorkingSetPrivateSize.max(0) as u64,
            working_set: p.WorkingSetSize as u64,
            create_time: p.CreateTime,
            cpu_time: p.UserTime + p.KernelTime,
        });
        if p.NextEntryOffset == 0 {
            break;
        }
        off += p.NextEntryOffset as usize;
        if off + std::mem::size_of::<SystemProcessInformation>() > buf.len() {
            break;
        }
    }
    out
}

/// A snapshot with full paths filled in (slower: one query per process).
pub fn snapshot_with_paths() -> Vec<Proc> {
    let mut v = snapshot();
    for p in v.iter_mut() {
        if p.pid > 4 {
            p.path = path_by_pid(p.pid);
        }
    }
    v
}

/// CPU % per pid over `ms` milliseconds, as the Task Manager shows it (share of all logical processors).
pub fn cpu_percent(ms: u64) -> HashMap<u32, f32> {
    let a: HashMap<u32, (i64, i64)> = snapshot().into_iter().map(|p| (p.pid, (p.cpu_time, p.create_time))).collect();
    let t0 = std::time::Instant::now();
    std::thread::sleep(std::time::Duration::from_millis(ms));
    let b = snapshot();
    let wall = t0.elapsed().as_nanos() as f64 / 100.0; // in 100 ns units
    let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    let mut out = HashMap::new();
    for p in b {
        if let Some((t, ct)) = a.get(&p.pid) {
            if *ct == p.create_time {
                let d = (p.cpu_time - t).max(0) as f64;
                out.insert(p.pid, (d / wall / cpus * 100.0) as f32);
            }
        }
    }
    out
}

/// pid -> children
pub fn children_map(list: &[Proc]) -> HashMap<u32, Vec<u32>> {
    let created: HashMap<u32, i64> = list.iter().map(|p| (p.pid, p.create_time)).collect();
    let mut m: HashMap<u32, Vec<u32>> = HashMap::new();
    for p in list {
        // a parent id is only real if that parent started before the child (ids get reused)
        if let Some(pc) = created.get(&p.ppid) {
            if *pc <= p.create_time && p.ppid != p.pid {
                m.entry(p.ppid).or_default().push(p.pid);
            }
        }
    }
    m
}

/// When the current user signed in: the start of this session's Explorer, or the boot time when there is none.
pub fn logon_time(list: &[Proc]) -> i64 {
    let mine = current_session();
    list.iter()
        .filter(|p| p.session == mine && p.name.eq_ignore_ascii_case("explorer.exe"))
        .map(|p| p.create_time)
        .min()
        .unwrap_or_else(boot_time)
}

pub fn current_session() -> u32 {
    let mut s = 0u32;
    unsafe {
        let _ = windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(std::process::id(), &mut s);
    }
    s
}

pub fn boot_time() -> i64 {
    let now = now_filetime();
    let up = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() } as i64;
    now - up * 10_000
}

pub fn now_filetime() -> i64 {
    let ft = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
    ((ft.dwHighDateTime as i64) << 32) | ft.dwLowDateTime as i64
}

/// Memory in use right now, like the Task Manager "In use": total physical minus available.
pub fn memory_in_use() -> (u64, u64) {
    let mut m = windows::Win32::System::SystemInformation::MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<windows::Win32::System::SystemInformation::MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        let _ = windows::Win32::System::SystemInformation::GlobalMemoryStatusEx(&mut m);
    }
    (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys)
}

#[link(name = "ntdll")]
extern "system" {
    fn NtQueryInformationProcess(h: HANDLE, class: u32, info: *mut core::ffi::c_void, len: u32, ret: *mut u32) -> i32;
}

/// The command line a process was started with (`None` when the process refuses, as protected ones do).
pub fn command_line(pid: u32) -> Option<String> {
    const PROCESS_COMMAND_LINE_INFORMATION: u32 = 60;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut need = 0u32;
        let _ = NtQueryInformationProcess(h, PROCESS_COMMAND_LINE_INFORMATION, std::ptr::null_mut(), 0, &mut need);
        let mut out = None;
        if need > 0 && need < 1 << 20 {
            let mut buf = vec![0u8; need as usize + 16];
            let st = NtQueryInformationProcess(h, PROCESS_COMMAND_LINE_INFORMATION, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut need);
            if st == 0 {
                let us = &*(buf.as_ptr() as *const UnicodeString);
                if !us.Buffer.is_null() && us.Length > 0 {
                    let sl = std::slice::from_raw_parts(us.Buffer, us.Length as usize / 2);
                    out = Some(String::from_utf16_lossy(sl));
                }
            }
        }
        let _ = CloseHandle(h);
        out
    }
}

pub fn terminate(pid: u32) -> Result<(), String> {
    unsafe {
        let h: HANDLE = OpenProcess(PROCESS_TERMINATE, false, pid).map_err(|e| e.message())?;
        let r = TerminateProcess(h, 1).map_err(|e| e.message());
        let _ = CloseHandle(h);
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_own_command_line() {
        let c = command_line(std::process::id()).unwrap();
        assert!(c.to_ascii_lowercase().contains("afinador"));
    }

    #[test]
    fn lists_self() {
        let v = snapshot_with_paths();
        let me = std::process::id();
        let p = v.iter().find(|p| p.pid == me).expect("own process listed");
        assert!(p.private_ws > 0);
        assert!(p.path.to_ascii_lowercase().ends_with(".exe"));
    }
}
