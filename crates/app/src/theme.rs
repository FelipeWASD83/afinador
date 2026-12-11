//! The Desktop Glow look: true black, near-black surfaces, white ink, pill buttons, round corners. Quicksand for
//! titles (as in the ilha and the Gear Hub), Segoe UI for text, Segoe Fluent Icons for the symbols.

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle};
use std::sync::Arc;

pub const PAPER: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
pub const SURFACE: Color32 = Color32::from_rgb(0x0F, 0x0F, 0x11);
pub const SURFACE2: Color32 = Color32::from_rgb(0x18, 0x18, 0x1B);
pub const WELL: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x22);
pub const LINE: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x2F);
pub const INK: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF7);
pub const INK2: Color32 = Color32::from_rgb(0xA1, 0xA1, 0xA8);
pub const INK3: Color32 = Color32::from_rgb(0x6C, 0x6C, 0x74);
pub const GOOD: Color32 = Color32::from_rgb(0x30, 0xD1, 0x58);
pub const WARN: Color32 = Color32::from_rgb(0xFF, 0x9F, 0x0A);
pub const BAD: Color32 = Color32::from_rgb(0xFF, 0x45, 0x3A);
pub const INFO: Color32 = Color32::from_rgb(0x64, 0xD2, 0xFF);

pub const RADIUS_CARD: u8 = 22;

pub fn brand() -> FontFamily {
    FontFamily::Name("brand".into())
}
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}
pub fn icons() -> FontFamily {
    FontFamily::Name("icons".into())
}

/// Segoe Fluent Icons code points used by the window.
pub mod ic {
    pub const GAUGE: &str = "\u{EC4A}";
    pub const LIST: &str = "\u{EA37}";
    pub const DIAG: &str = "\u{E9D9}";
    pub const BLOCKED: &str = "\u{E733}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const CHECK: &str = "\u{E73E}";
    pub const WARNING: &str = "\u{E7BA}";
    pub const INFO: &str = "\u{E946}";
    pub const SHIELD: &str = "\u{EA18}";
    pub const REFRESH: &str = "\u{E72C}";
    pub const UNDO: &str = "\u{E7A7}";
    pub const OPEN: &str = "\u{E8A7}";
    pub const CLOCK: &str = "\u{E823}";
    pub const CLOSE: &str = "\u{E711}";
    pub const DOWN: &str = "\u{E70D}";
    pub const RIGHT: &str = "\u{E76C}";
    pub const CHIP: &str = "\u{EEA1}";
    pub const DOWNLOAD: &str = "\u{E896}";
    pub const SPEED: &str = "\u{E9F5}";
}

fn system_font(names: &[&str]) -> Option<Vec<u8>> {
    let dir = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    names.iter().find_map(|n| std::fs::read(format!("{dir}\\Fonts\\{n}")).ok())
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, data: Vec<u8>| {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(data)));
    };
    let have_text = system_font(&["segoeui.ttf"]).map(|d| add("segoe", d)).is_some();
    let have_bold = system_font(&["segoeuib.ttf"]).map(|d| add("segoe-bold", d)).is_some();
    let have_icons = system_font(&["SegoeIcons.ttf", "segmdl2.ttf"]).map(|d| add("icons", d)).is_some();
    add("quicksand", include_bytes!("../assets/Quicksand-Bold.ttf").to_vec());

    let defaults: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut prop = Vec::new();
    if have_text {
        prop.push("segoe".to_string());
    }
    prop.extend(defaults.iter().cloned());
    fonts.families.insert(FontFamily::Proportional, prop.clone());
    let mut b = Vec::new();
    if have_bold {
        b.push("segoe-bold".to_string());
    }
    b.extend(prop.iter().cloned());
    fonts.families.insert(bold(), b);
    let mut q = vec!["quicksand".to_string()];
    q.extend(prop.iter().cloned());
    fonts.families.insert(brand(), q);
    let mut i = Vec::new();
    if have_icons {
        i.push("icons".to_string());
    }
    i.extend(prop.iter().cloned());
    fonts.families.insert(icons(), i);
    ctx.set_fonts(fonts);

    ctx.global_style_mut(|s| {
        s.text_styles = [
            (TextStyle::Heading, FontId::new(30.0, brand())),
            (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.5, bold())),
            (TextStyle::Small, FontId::new(12.5, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(10.0, 8.0);
        s.spacing.button_padding = egui::vec2(18.0, 8.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.scroll.bar_width = 8.0;
        s.spacing.scroll.floating = true;
        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = PAPER;
        v.window_fill = SURFACE2;
        v.extreme_bg_color = WELL;
        v.faint_bg_color = SURFACE;
        v.override_text_color = Some(INK);
        v.window_corner_radius = CornerRadius::same(RADIUS_CARD);
        v.menu_corner_radius = CornerRadius::same(16);
        v.window_stroke = Stroke::new(1.0, LINE);
        v.selection.bg_fill = Color32::from_rgb(0x2C, 0x5B, 0x3A);
        v.selection.stroke = Stroke::new(1.0, INK);
        v.hyperlink_color = INFO;
        let pill = CornerRadius::same(255);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = pill;
            w.fg_stroke = Stroke::new(1.0, INK);
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, INK2);
        v.widgets.noninteractive.corner_radius = CornerRadius::same(12);
        v.widgets.inactive.bg_fill = WELL;
        v.widgets.inactive.weak_bg_fill = WELL;
        v.widgets.inactive.bg_stroke = Stroke::NONE;
        v.widgets.hovered.bg_fill = LINE;
        v.widgets.hovered.weak_bg_fill = LINE;
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.active.bg_fill = Color32::from_rgb(0x3A, 0x3A, 0x40);
        v.widgets.active.weak_bg_fill = Color32::from_rgb(0x3A, 0x3A, 0x40);
        v.widgets.open.bg_fill = LINE;
        v.widgets.open.weak_bg_fill = LINE;
    });
}

/// A dark title bar with a black caption, so the frame matches the window (Windows 11; ignored elsewhere).
pub fn dark_title_bar(hwnd: isize) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE};
    unsafe {
        let h = HWND(hwnd as *mut _);
        let on: i32 = 1;
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &on as *const _ as _, 4);
        let black: u32 = 0x0000_0000;
        let _ = DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR, &black as *const _ as _, 4);
    }
}
