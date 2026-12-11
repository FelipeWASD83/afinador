//! System restore points (System Protection). Creating one needs admin.

use crate::model::Txt;
use crate::reg::{self, Hive, Raw};
use windows::Win32::System::Restore::*;

const SR_KEY: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\SystemRestore";

/// Whether System Protection is on (for any drive). Windows sets `RPSessionInterval` to 1 when it is.
pub fn protection_on() -> bool {
    reg::read_dword(Hive::Lm, SR_KEY, "RPSessionInterval").unwrap_or(0) == 1
}

/// Creates a restore point. Windows normally refuses a second one within 24 h without saying so; the limit is
/// lifted for this one call (`SystemRestorePointCreationFrequency` = 0) and put back right after.
pub fn create(description: &str) -> Result<(), Txt> {
    let before = reg::read(Hive::Lm, SR_KEY, "SystemRestorePointCreationFrequency");
    let _ = reg::write(Hive::Lm, SR_KEY, "SystemRestorePointCreationFrequency", &Raw::dword(0));
    let r = create_inner(description);
    let _ = reg::restore(Hive::Lm, SR_KEY, "SystemRestorePointCreationFrequency", &before);
    r
}

fn create_inner(description: &str) -> Result<(), Txt> {
    unsafe {
        let mut desc = [0u16; 256];
        let w: Vec<u16> = description.encode_utf16().take(255).collect();
        desc[..w.len()].copy_from_slice(&w);
        let info = RESTOREPOINTINFOW {
            dwEventType: BEGIN_SYSTEM_CHANGE,
            dwRestorePtType: MODIFY_SETTINGS,
            llSequenceNumber: 0,
            szDescription: desc,
        };
        let mut st = STATEMGRSTATUS::default();
        if !SRSetRestorePointW(&info, &mut st).as_bool() {
            let code = st.nStatus.0;
            // 1058 ERROR_SERVICE_DISABLED: protection is off
            return Err(if code == 1058 {
                Txt::new("A Proteção do Sistema está desligada.", "System Protection is off.")
            } else {
                Txt::new(format!("O Windows não criou o ponto (erro {code})."), format!("Windows did not create the point (error {code})."))
            });
        }
        let mut end = RESTOREPOINTINFOW { dwEventType: END_SYSTEM_CHANGE, llSequenceNumber: st.llSequenceNumber, ..info };
        end.dwRestorePtType = MODIFY_SETTINGS;
        let mut st2 = STATEMGRSTATUS::default();
        let _ = SRSetRestorePointW(&end, &mut st2);
    }
    Ok(())
}

/// Turns System Protection on for the system drive (what the "Configure" button in System Protection does).
/// Uses the `SystemRestore.Enable` method of WMI. Needs admin.
pub fn enable_protection() -> Result<(), String> {
    use wmi::WMIConnection;
    #[derive(serde::Deserialize)]
    struct Out {
        #[serde(rename = "ReturnValue")]
        return_value: u32,
    }
    #[derive(serde::Serialize)]
    struct In {
        #[serde(rename = "Drive")]
        drive: String,
    }
    #[derive(serde::Deserialize)]
    #[serde(rename = "SystemRestore")]
    struct SystemRestore {}
    let con = WMIConnection::with_namespace_path("ROOT\\DEFAULT").map_err(|e| e.to_string())?;
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\";
    let out: Out = con.exec_class_method::<SystemRestore, _>("Enable", In { drive }).map_err(|e| e.to_string())?;
    if out.return_value != 0 {
        return Err(format!("SystemRestore.Enable returned {}", out.return_value));
    }
    Ok(())
}
