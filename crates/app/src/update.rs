//! Updating from the GitHub releases (same model as the Acervo). The release carries
//! Afinador-<version>-win-x64.zip; its SHA-256 (GitHub's own "digest" of the asset, or a .sha256 file next to it)
//! is checked before anything else.
//!
//! The update is assisted: the Afinador downloads the package, checks it, saves it in the Downloads folder and
//! shows it in Explorer. The person unzips it and runs its install.ps1, which closes the Afinador and installs the
//! new version. The Afinador never unpacks or starts an exe itself: antivirus behaviour detection flagged exactly
//! that in the Acervo (an unsigned program unpacking and starting an exe, or replacing its own running exe), while
//! files that Explorer unpacks and PowerShell copies are treated as a normal install. The data folder
//! (%USERPROFILE%\.afinador, with the original values for every undo) is never touched.

use sha2::{Digest, Sha256};
use std::path::PathBuf;

const REPO: &str = "FelipeWASD83/afinador";

#[derive(Clone, Debug, Default)]
pub struct Available {
    pub latest: Option<String>,
    pub newer: bool,
    pub notes: Option<String>,
    zip_url: Option<String>,
    sha256: Option<String>,
}

pub enum Msg {
    Checked(Result<Available, String>),
    Downloaded(Result<PathBuf, String>),
}

#[derive(Default)]
pub struct State {
    pub checking: bool,
    pub downloading: bool,
    pub available: Option<Available>,
    pub error: Option<String>,
    pub saved: Option<PathBuf>,
}

impl State {
    pub fn newer(&self) -> bool {
        self.available.as_ref().is_some_and(|a| a.newer)
    }
    pub fn receive(&mut self, m: Msg) {
        match m {
            Msg::Checked(r) => {
                self.checking = false;
                match r {
                    Ok(a) => {
                        self.available = Some(a);
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            Msg::Downloaded(r) => {
                self.downloading = false;
                match r {
                    Ok(p) => {
                        self.saved = Some(p);
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        }
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        .user_agent(concat!("Afinador/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let mut it = s.trim().trim_start_matches(['v', 'V']).split('.').map(|p| p.parse::<u64>().ok());
    Some((it.next()??, it.next()??, it.next().flatten().unwrap_or(0)))
}

/// AFINADOR_UPDATE_FEED points to a local release JSON for the tests; normal use asks GitHub.
fn fetch(url_or_path: &str) -> Result<Vec<u8>, String> {
    if url_or_path.starts_with("https://") {
        agent()
            .get(url_or_path)
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| e.to_string())?
            .body_mut()
            .with_config()
            .limit(200 * 1024 * 1024)
            .read_to_vec()
            .map_err(|e| e.to_string())
    } else if std::env::var_os("AFINADOR_UPDATE_FEED").is_some() {
        std::fs::read(url_or_path).map_err(|e| e.to_string())
    } else {
        Err("only https downloads".into())
    }
}

pub fn check() -> Result<Available, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let feed = std::env::var("AFINADOR_UPDATE_FEED").unwrap_or_else(|_| format!("https://api.github.com/repos/{REPO}/releases/latest"));
    let bytes = match fetch(&feed) {
        Ok(b) => b,
        // no release published yet (or a private repository) answers 404: nothing to update to
        Err(e) if e.contains("404") => return Ok(Available::default()),
        Err(e) => return Err(e),
    };
    let rel: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let tag = rel["tag_name"].as_str().unwrap_or("").to_string();
    let latest = parse_version(&tag).map(|_| tag.trim_start_matches(['v', 'V']).to_string());
    let newer = matches!((parse_version(&tag), parse_version(&current)), (Some(a), Some(b)) if a > b);
    let assets = rel["assets"].as_array().cloned().unwrap_or_default();
    let zip = assets.iter().find(|a| a["name"].as_str().is_some_and(|n| n.starts_with("Afinador-") && n.ends_with("-win-x64.zip")));
    let zip_url = zip.and_then(|a| a["browser_download_url"].as_str()).map(str::to_string);
    let mut sha256 = zip.and_then(|a| a["digest"].as_str()).and_then(|d| d.strip_prefix("sha256:")).map(str::to_lowercase);
    if sha256.is_none() {
        let name = zip.and_then(|a| a["name"].as_str()).unwrap_or("");
        let side = assets.iter().find(|a| a["name"].as_str() == Some(&format!("{name}.sha256")));
        if let Some(u) = side.and_then(|a| a["browser_download_url"].as_str()) {
            sha256 = fetch(u).ok().and_then(|b| String::from_utf8(b).ok()).and_then(|t| t.split_whitespace().next().map(str::to_lowercase));
        }
    }
    let notes = rel["body"].as_str().map(str::to_string).filter(|s| !s.trim().is_empty());
    Ok(Available { latest, newer, notes, zip_url, sha256 })
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Names at the top of the package; it has to carry the app, the benchmark and the installer.
fn package_names(zip_bytes: &[u8]) -> Result<Vec<String>, String> {
    let z = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).map_err(|e| e.to_string())?;
    let names: Vec<String> = z.file_names().flatten().filter(|n| !n.contains('/') && !n.contains('\\')).map(|n| n.into_owned()).collect();
    for need in ["afinador.exe", "afinador-bench.exe", "install.ps1"] {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(need)) {
            return Err(format!("the package has no {need}"));
        }
    }
    Ok(names)
}

fn downloads_dir() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KNOWN_FOLDER_FLAG};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

/// Downloads and checks the newest release and saves it in the Downloads folder (AFINADOR_DOWNLOAD_DIR in tests).
pub fn download() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dev = exe.components().any(|c| c.as_os_str().eq_ignore_ascii_case("target"));
    if dev && std::env::var_os("AFINADOR_UPDATE_FEED").is_none() {
        return Err("this is a build from the source folder; update it with git".into());
    }
    let a = check()?;
    if !a.newer {
        return Err("already up to date".into());
    }
    let latest = a.latest.clone().ok_or("release without a version")?;
    let url = a.zip_url.ok_or("the release has no Windows package")?;
    let want = a.sha256.ok_or("the release has no SHA-256 to check the package")?;
    let bytes = fetch(&url)?;
    let got = sha256_hex(&bytes);
    if got != want {
        return Err(format!("package SHA-256 does not match ({got} instead of {want})"));
    }
    package_names(&bytes)?;
    let dir = std::env::var_os("AFINADOR_DOWNLOAD_DIR").map(PathBuf::from).or_else(downloads_dir).ok_or("Downloads folder not found")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("Afinador-{latest}-win-x64.zip"));
    afinador_core::paths::write_atomic(&file, &bytes).map_err(|e| format!("{}: {e}", file.display()))?;
    let _ = afinador_core::shell::reveal(&file.to_string_lossy());
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(parse_version("v1.2.10") > parse_version("1.2.9"));
        assert_eq!(parse_version("2.0"), Some((2, 0, 0)));
        assert_eq!(parse_version("beta"), None);
    }

    #[test]
    fn package_needs_app_bench_and_installer() {
        use std::io::Write;
        let make = |names: &[&str]| {
            let mut buf = std::io::Cursor::new(Vec::new());
            {
                let mut z = zip::ZipWriter::new(&mut buf);
                let o: zip::write::SimpleFileOptions = Default::default();
                for n in names {
                    z.start_file(*n, o).unwrap();
                    z.write_all(b"x").unwrap();
                }
                z.finish().unwrap();
            }
            buf.into_inner()
        };
        assert!(package_names(&make(&["../evil.exe", "afinador.exe"])).unwrap_err().contains("afinador-bench.exe"));
        assert_eq!(package_names(&make(&["afinador.exe", "afinador-bench.exe", "install.ps1", "LICENSE"])).unwrap().len(), 4);
    }
}
