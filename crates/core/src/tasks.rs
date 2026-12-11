//! Scheduled tasks through the Task Scheduler COM API (no `schtasks.exe`).
//! Tasks the Afinador creates live in the `\Afinador` folder.

use windows::core::BSTR;
use windows::Win32::System::Com::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;

pub const OUR_FOLDER: &str = "\\Afinador";

#[derive(Clone, Debug, Default)]
pub struct Task {
    /// full path like `\Microsoft\Windows\X\Y`
    pub path: String,
    pub name: String,
    pub enabled: bool,
    pub logon: bool,
    pub boot: bool,
    pub command: String,
    pub arguments: String,
    pub author: String,
    /// `<UserId>` of the principal, empty for "all users"/system
    pub user: String,
    /// delay of the logon trigger, like PT2M
    pub delay: String,
}

pub fn com_init() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

fn service() -> Result<ITaskService, String> {
    com_init();
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).map_err(|e| e.message())?;
        let v = VARIANT::default();
        s.Connect(&v, &v, &v, &v).map_err(|e| e.message())?;
        Ok(s)
    }
}

fn tag(xml: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let a = xml.find(&open)? + open.len();
    let b = xml[a..].find(&close)? + a;
    Some(unescape(&xml[a..b]))
}

fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The block of a trigger, `None` if the task has no such trigger or it is disabled.
fn trigger_block<'a>(xml: &'a str, kind: &str) -> Option<&'a str> {
    let open = format!("<{kind}");
    let a = xml.find(&open)?;
    let rest = &xml[a..];
    let end = rest.find(&format!("</{kind}>")).map(|e| e + kind.len() + 3).or_else(|| rest.find("/>").map(|e| e + 2))?;
    let block = &rest[..end];
    if block.contains("<Enabled>false</Enabled>") {
        return None;
    }
    Some(block)
}

pub fn parse(path: &str, enabled: bool, xml: &str) -> Task {
    let name = path.rsplit('\\').next().unwrap_or(path).to_string();
    let logon = trigger_block(xml, "LogonTrigger");
    let boot = trigger_block(xml, "BootTrigger");
    let delay = logon.and_then(|b| tag(b, "Delay")).or_else(|| boot.and_then(|b| tag(b, "Delay"))).unwrap_or_default();
    let exec = xml.find("<Exec>").map(|a| &xml[a..]).unwrap_or("");
    Task {
        path: path.to_string(),
        name,
        enabled,
        logon: logon.is_some(),
        boot: boot.is_some(),
        command: tag(exec, "Command").map(|c| crate::fileinfo::expand_env(c.trim_matches('"'))).unwrap_or_default(),
        arguments: tag(exec, "Arguments").unwrap_or_default(),
        author: tag(xml, "Author").unwrap_or_default(),
        user: tag(xml, "UserId").unwrap_or_default(),
        delay,
    }
}

fn walk(folder: &ITaskFolder, out: &mut Vec<Task>) {
    unsafe {
        if let Ok(tasks) = folder.GetTasks(TASK_ENUM_HIDDEN.0) {
            let n = tasks.Count().unwrap_or(0);
            for i in 1..=n {
                if let Ok(t) = tasks.get_Item(&VARIANT::from(i)) {
                    let path = t.Path().map(|b| b.to_string()).unwrap_or_default();
                    let enabled = t.Enabled().map(|b| b.as_bool()).unwrap_or(false);
                    let xml = t.Xml().map(|b| b.to_string()).unwrap_or_default();
                    out.push(parse(&path, enabled, &xml));
                }
            }
        }
        if let Ok(subs) = folder.GetFolders(0) {
            let n = subs.Count().unwrap_or(0);
            for i in 1..=n {
                if let Ok(f) = subs.get_Item(&VARIANT::from(i)) {
                    walk(&f, out);
                }
            }
        }
    }
}

/// Every task this account can see (without admin some system tasks are hidden from us, which is fine).
pub fn list() -> Vec<Task> {
    let mut out = vec![];
    if let Ok(s) = service() {
        unsafe {
            if let Ok(root) = s.GetFolder(&BSTR::from("\\")) {
                walk(&root, &mut out);
            }
        }
    }
    out
}

fn get(path: &str) -> Result<IRegisteredTask, String> {
    let s = service()?;
    unsafe {
        let root = s.GetFolder(&BSTR::from("\\")).map_err(|e| e.message())?;
        root.GetTask(&BSTR::from(path)).map_err(|e| format!("{path}: {}", e.message()))
    }
}

pub fn is_enabled(path: &str) -> Option<bool> {
    let t = get(path).ok()?;
    unsafe { t.Enabled().ok().map(|b| b.as_bool()) }
}

pub fn set_enabled(path: &str, on: bool) -> Result<(), String> {
    let t = get(path)?;
    unsafe { t.SetEnabled(on.into()).map_err(|e| format!("{path}: {}", e.message())) }
}

/// Starts a task now and waits (up to `wait`) until it is no longer running. Returns the last run result.
pub fn run_and_wait(path: &str, wait: std::time::Duration) -> Result<i32, String> {
    let t = get(path)?;
    unsafe {
        t.Run(&VARIANT::default()).map_err(|e| format!("{path}: {}", e.message()))?;
        let start = std::time::Instant::now();
        std::thread::sleep(std::time::Duration::from_millis(800));
        while start.elapsed() < wait {
            match t.State() {
                Ok(st) if st == TASK_STATE_RUNNING || st == TASK_STATE_QUEUED => std::thread::sleep(std::time::Duration::from_millis(1000)),
                _ => break,
            }
        }
        Ok(t.LastTaskResult().unwrap_or(0))
    }
}

pub fn exists(path: &str) -> bool {
    get(path).is_ok()
}

fn our_folder(s: &ITaskService) -> Result<ITaskFolder, String> {
    unsafe {
        match s.GetFolder(&BSTR::from(OUR_FOLDER)) {
            Ok(f) => Ok(f),
            Err(_) => {
                let root = s.GetFolder(&BSTR::from("\\")).map_err(|e| e.message())?;
                root.CreateFolder(&BSTR::from(OUR_FOLDER.trim_start_matches('\\')), &VARIANT::default())
                    .map_err(|e| e.message())
            }
        }
    }
}

/// Creates (or replaces) a task in `\Afinador` that runs `command args` when `user` signs in, `delay` later
/// (ISO 8601 like `PT2M`, empty for none). Runs only while that user is signed in, with their normal rights.
pub fn create_logon_task(name: &str, user: &str, command: &str, args: &str, delay: &str, workdir: &str, description: &str) -> Result<String, String> {
    let s = service()?;
    // creating the `\Afinador` folder needs admin; without it, the task goes to the root with a prefix
    let (folder, prefix) = match our_folder(&s) {
        Ok(f) => (f, String::new()),
        Err(_) => (unsafe { s.GetFolder(&BSTR::from("\\")).map_err(|e| e.message())? }, "Afinador - ".to_string()),
    };
    let name = format!("{prefix}{name}");
    let name = name.as_str();
    let delay_xml = if delay.is_empty() { String::new() } else { format!("<Delay>{delay}</Delay>") };
    let wd = if workdir.is_empty() { String::new() } else { format!("<WorkingDirectory>{}</WorkingDirectory>", escape(workdir)) };
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Author>Afinador</Author><Description>{desc}</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{user}</UserId>{delay_xml}</LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
    <StartWhenAvailable>false</StartWhenAvailable>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author"><Exec><Command>{cmd}</Command><Arguments>{args}</Arguments>{wd}</Exec></Actions>
</Task>"#,
        desc = escape(description),
        user = escape(user),
        cmd = escape(command),
        args = escape(args),
    );
    unsafe {
        folder
            .RegisterTask(
                &BSTR::from(name),
                &BSTR::from(xml),
                TASK_CREATE_OR_UPDATE.0,
                &VARIANT::from(user),
                &VARIANT::default(),
                TASK_LOGON_INTERACTIVE_TOKEN,
                &VARIANT::default(),
            )
            .map_err(|e| e.message())?;
    }
    Ok(if prefix.is_empty() { format!("{OUR_FOLDER}\\{name}") } else { format!("\\{name}") })
}

pub fn delete(path: &str) -> Result<(), String> {
    let s = service()?;
    let (parent, name) = match path.rfind('\\') {
        Some(0) => ("\\", &path[1..]),
        Some(i) => (&path[..i], &path[i + 1..]),
        None => ("\\", path),
    };
    unsafe {
        let f = s.GetFolder(&BSTR::from(parent)).map_err(|e| e.message())?;
        match f.DeleteTask(&BSTR::from(name), 0) {
            Ok(()) => Ok(()),
            Err(e) if e.code().0 as u32 == 0x8007_0002 => Ok(()),
            Err(e) => Err(format!("{path}: {}", e.message())),
        }
    }
}

pub fn is_ours(path: &str) -> bool {
    path.starts_with(&format!("{OUR_FOLDER}\\")) || path.starts_with("\\Afinador - ")
}

/// Our own tasks (to undo or clean up).
pub fn ours() -> Vec<Task> {
    list().into_iter().filter(|t| is_ours(&t.path)).collect()
}

/// The `DOMAIN\user` of whoever runs this process (for the task principal).
pub fn current_user() -> String {
    let d = std::env::var("USERDOMAIN").unwrap_or_default();
    let u = std::env::var("USERNAME").unwrap_or_default();
    if d.is_empty() {
        u
    } else {
        format!("{d}\\{u}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_logon_task() {
        let xml = r#"<Task><RegistrationInfo><Author>Acme</Author></RegistrationInfo><Triggers><LogonTrigger><Enabled>true</Enabled><Delay>PT30S</Delay></LogonTrigger></Triggers><Principals><Principal id="Author"><UserId>S-1-5-21-1</UserId></Principal></Principals><Actions><Exec><Command>"C:\Acme\a.exe"</Command><Arguments>--tray</Arguments></Exec></Actions></Task>"#;
        let t = parse("\\Acme Updater", true, xml);
        assert!(t.logon && !t.boot);
        assert_eq!(t.command, "C:\\Acme\\a.exe");
        assert_eq!(t.arguments, "--tray");
        assert_eq!(t.delay, "PT30S");
        assert_eq!(t.author, "Acme");
    }

    #[test]
    fn lists_tasks() {
        assert!(!list().is_empty());
    }
}
