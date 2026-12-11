//! The window's own settings, in `<data>\settings.json`.

use afinador_core::paths;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "auto" (follows Windows), "pt" or "en"
    pub language: String,
    /// create a restore point before applying items
    pub restore_point: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { language: "auto".into(), restore_point: true }
    }
}

impl Settings {
    pub fn load() -> Settings {
        std::fs::read(paths::file("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = paths::write_atomic(&paths::file("settings.json"), &serde_json::to_vec_pretty(self).unwrap_or_default());
    }

    pub fn english(&self) -> bool {
        match self.language.as_str() {
            "en" => true,
            "pt" => false,
            _ => !windows_is_portuguese(),
        }
    }
}

/// The display language of Windows is Portuguese (any country).
pub fn windows_is_portuguese() -> bool {
    // primary language id 0x16 = Portuguese
    let lang = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    lang & 0x3ff == 0x16
}
