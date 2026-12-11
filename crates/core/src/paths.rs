//! Where the Afinador keeps its data: `%USERPROFILE%\.afinador` (backups of every original value, measurement
//! history, settings). `AFINADOR_HOME` moves it, for tests. The elevated worker is handed the folder explicitly.

use std::path::PathBuf;
use std::sync::OnceLock;

static OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

pub fn set_data_dir(p: PathBuf) {
    let _ = OVERRIDE.set(p);
}

pub fn data_dir() -> PathBuf {
    let dir = if let Some(p) = OVERRIDE.get() {
        p.clone()
    } else if let Some(h) = std::env::var_os("AFINADOR_HOME") {
        PathBuf::from(h)
    } else {
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        home.join(".afinador")
    };
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// True when a test folder is in use: nothing outside it should be touched for real where avoidable.
pub fn is_sandboxed() -> bool {
    std::env::var_os("AFINADOR_HOME").is_some()
}

pub fn file(name: &str) -> PathBuf {
    data_dir().join(name)
}

/// Writes a file through a temporary name, so a crash never leaves half a JSON behind.
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}
