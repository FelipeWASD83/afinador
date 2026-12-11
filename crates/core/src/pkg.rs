//! Store apps through `Windows.Management.Deployment.PackageManager` (the API behind Remove-AppxPackage, called
//! directly: no PowerShell).

use windows::core::HSTRING;
use windows::ApplicationModel::Package;
use windows::Management::Deployment::{PackageManager, RemovalOptions};

#[derive(Clone, Debug)]
pub struct Pkg {
    pub name: String,
    pub family: String,
    pub full: String,
    pub display: String,
    pub publisher: String,
    pub location: String,
    pub framework: bool,
    /// part of Windows, cannot be removed
    pub system: bool,
}

fn manager() -> Result<PackageManager, String> {
    crate::tasks::com_init();
    PackageManager::new().map_err(|e| e.message())
}

fn to_pkg(p: &Package) -> Option<Pkg> {
    let id = p.Id().ok()?;
    let system = p
        .SignatureKind()
        .map(|k| k == windows::ApplicationModel::PackageSignatureKind::System)
        .unwrap_or(false);
    Some(Pkg {
        name: id.Name().ok()?.to_string(),
        family: id.FamilyName().ok()?.to_string(),
        full: id.FullName().ok()?.to_string(),
        display: p.DisplayName().map(|s| s.to_string()).unwrap_or_default(),
        publisher: p.PublisherDisplayName().map(|s| s.to_string()).unwrap_or_default(),
        location: p.InstalledPath().map(|s| s.to_string()).unwrap_or_default(),
        framework: p.IsFramework().unwrap_or(false),
        system,
    })
}

/// Packages installed for the current user (`sid` empty) or another user (needs admin).
pub fn installed(sid: &str) -> Vec<Pkg> {
    let Ok(m) = manager() else { return vec![] };
    let Ok(it) = m.FindPackagesByUserSecurityId(&HSTRING::from(sid)) else { return vec![] };
    let mut out = vec![];
    if let Ok(iter) = it.First() {
        while iter.HasCurrent().unwrap_or(false) {
            if let Ok(p) = iter.Current() {
                if let Some(x) = to_pkg(&p) {
                    out.push(x);
                }
            }
            if !iter.MoveNext().unwrap_or(false) {
                break;
            }
        }
    }
    out
}

/// Provisioned packages (what new accounts get). `None` without admin.
pub fn provisioned() -> Option<Vec<Pkg>> {
    let m = manager().ok()?;
    let v = m.FindProvisionedPackages().ok()?;
    let n = v.Size().ok()?;
    let mut out = vec![];
    for i in 0..n {
        if let Ok(p) = v.GetAt(i) {
            if let Some(x) = to_pkg(&p) {
                out.push(x);
            }
        }
    }
    Some(out)
}

/// Packages the Afinador never removes, whatever asks it to: the Store, Xbox and games, Edge and WebView2, the
/// small apps people use every day, codecs and runtimes. Prefix match, case ignored.
pub const NEVER_REMOVE: &[&str] = &[
    "Microsoft.WindowsStore",
    "Microsoft.StorePurchaseApp",
    "Microsoft.DesktopAppInstaller",
    "Microsoft.GamingApp",
    "Microsoft.GamingServices",
    "Microsoft.Xbox",
    "Microsoft.XboxIdentityProvider",
    "Microsoft.XboxGamingOverlay",
    "Microsoft.XboxSpeechToTextOverlay",
    "Microsoft.XboxGameCallableUI",
    "Microsoft.Xbox.TCUI",
    "Microsoft.WindowsCalculator",
    "Microsoft.Windows.Photos",
    "Microsoft.WindowsNotepad",
    "Microsoft.Paint",
    "Microsoft.ScreenSketch",
    "Microsoft.WindowsTerminal",
    "Microsoft.WindowsCamera",
    "Microsoft.MicrosoftEdge",
    "Microsoft.WebView2",
    "Microsoft.Win32WebViewHost",
    "Microsoft.ZuneMusic",
    "Microsoft.WindowsAlarms",
    "Microsoft.WindowsSoundRecorder",
    "Microsoft.MicrosoftStickyNotes",
    "Microsoft.WebMediaExtensions",
    "Microsoft.HEVCVideoExtension",
    "Microsoft.HEIFImageExtension",
    "Microsoft.VP9VideoExtensions",
    "Microsoft.WebpImageExtension",
    "Microsoft.RawImageExtension",
    "Microsoft.AV1VideoExtension",
    "Microsoft.MPEG2VideoExtension",
    "Microsoft.SecHealthUI",
    "Microsoft.UI.Xaml",
    "Microsoft.WindowsAppRuntime",
    "Microsoft.VCLibs",
    "Microsoft.NET.Native",
    "MicrosoftWindows.Client.WebExperience",
];

pub fn never_remove(package: &str) -> bool {
    let l = package.to_ascii_lowercase();
    NEVER_REMOVE.iter().any(|n| l.starts_with(&n.to_ascii_lowercase()))
}

/// Removes every installed copy of `package` (for all users) and takes it out of provisioning, so it does not come
/// back in a new account. Needs admin. Returns what was removed.
pub fn remove_everywhere(package: &str) -> Result<Vec<String>, String> {
    if never_remove(package) {
        return Err(format!("the Afinador never removes {package}"));
    }
    let m = manager()?;
    let mut done = vec![];
    let mut families: Vec<String> = vec![];
    let mut errors: Vec<String> = vec![];
    // every user's copy: FindPackages() lists packages for all users when elevated
    let all: Vec<Pkg> = match m.FindPackages() {
        Ok(it) => {
            let mut v = vec![];
            if let Ok(iter) = it.First() {
                while iter.HasCurrent().unwrap_or(false) {
                    if let Ok(p) = iter.Current() {
                        if let Some(x) = to_pkg(&p).filter(|x| x.name.eq_ignore_ascii_case(package)) {
                            v.push(x);
                        }
                    }
                    if !iter.MoveNext().unwrap_or(false) {
                        break;
                    }
                }
            }
            v
        }
        Err(_) => installed("").into_iter().filter(|p| p.name.eq_ignore_ascii_case(package)).collect(),
    };
    for p in all {
        if !families.contains(&p.family) {
            families.push(p.family.clone());
        }
        match m.RemovePackageWithOptionsAsync(&HSTRING::from(&p.full), RemovalOptions::RemoveForAllUsers) {
            Ok(op) => match op.join() {
                Ok(r) => {
                    let code = r.ExtendedErrorCode().map(|c| c.0).unwrap_or(0);
                    if code == 0 {
                        done.push(p.full.clone());
                    } else {
                        let msg = r.ErrorText().map(|s| s.to_string()).unwrap_or_default();
                        errors.push(format!("{}: 0x{code:08X} {msg}", p.full));
                    }
                }
                Err(e) => errors.push(format!("{}: {}", p.full, e.message())),
            },
            Err(e) => errors.push(format!("{}: {}", p.full, e.message())),
        }
    }
    if let Some(prov) = provisioned() {
        for p in prov.iter().filter(|p| p.name.eq_ignore_ascii_case(package)) {
            if !families.contains(&p.family) {
                families.push(p.family.clone());
            }
        }
    }
    for f in &families {
        if let Ok(op) = m.DeprovisionPackageForAllUsersAsync(&HSTRING::from(f)) {
            // "not provisioned" is fine
            let _ = op.join();
            done.push(format!("deprovision {f}"));
        }
    }
    if done.is_empty() && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(done)
}

/// Opens the Store page of an app (undo of a removal: the Store reinstalls it with one click). Without a product
/// id, opens a Store search for its name.
pub fn open_store_page(store_id: &str, name: &str) -> Result<(), String> {
    if store_id.is_empty() {
        let q: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_string() } else { format!("%{:02X}", c as u32 & 0xFF) }).collect();
        return crate::shell::open(&format!("ms-windows-store://search/?query={q}"));
    }
    crate::shell::open(&format!("ms-windows-store://pdp/?ProductId={store_id}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn guards() {
        assert!(super::never_remove("Microsoft.XboxGamingOverlay"));
        assert!(super::never_remove("Microsoft.MicrosoftEdge.Stable"));
        assert!(!super::never_remove("Clipchamp.Clipchamp"));
        assert!(super::remove_everywhere("Microsoft.WindowsStore").is_err());
    }

    #[test]
    fn lists_own_packages() {
        let v = super::installed("");
        assert!(v.iter().any(|p| p.name.starts_with("Microsoft.")));
    }
}
